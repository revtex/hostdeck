//! Reaching the first server directly or through a proxy: SOCKS5 (no login) or HTTP CONNECT.

use std::time::Duration;

use hostdeck_core::proxy::{Proxy, ProxyKind};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::error::Failure;

/// How long to wait for a TCP connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// The most an HTTP proxy's reply header may be.
const MAX_HTTP_HEAD: usize = 8 * 1024;

/// A TCP connection to `host:port`, through `proxy` if there is one.
pub async fn connect(proxy: Option<&Proxy>, (host, port): (&str, u16)) -> Result<TcpStream, Failure> {
    let Some(proxy) = proxy else { return tcp(host, port).await };
    let mut stream = tcp(&proxy.host, proxy.port).await.map_err(|e| e.on("proxy"))?;
    match proxy.kind {
        ProxyKind::Socks5 => socks5(&mut stream, (host, port)).await?,
        ProxyKind::Http => http_connect(&mut stream, (host, port)).await?,
    }
    Ok(stream)
}

async fn tcp(host: &str, port: u16) -> Result<TcpStream, Failure> {
    let connecting = TcpStream::connect((host, port));
    let stream = tokio::time::timeout(CONNECT_TIMEOUT, connecting)
        .await
        .map_err(|_| Failure(format!("{host}:{port} didn't answer")))?
        .map_err(|e| Failure(format!("{host}:{port}: {e}")))?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

/// The SOCKS5 handshake (RFC 1928), asking the proxy to resolve the name.
async fn socks5<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    (host, port): (&str, u16),
) -> Result<(), Failure> {
    stream.write_all(&[5, 1, 0]).await?;
    let mut choice = [0u8; 2];
    stream.read_exact(&mut choice).await?;
    if choice != [5, 0] {
        return Err("the SOCKS proxy wants a login, which Hostdeck doesn't support yet".into());
    }
    stream.write_all(&socks5_request(host, port)?).await?;
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).await?;
    if head[1] != 0 {
        return Err(Failure(format!(
            "the SOCKS proxy couldn't reach {host}:{port} ({})",
            socks5_error(head[1])
        )));
    }
    skip_bound_address(stream, head[3]).await
}

fn socks5_request(host: &str, port: u16) -> Result<Vec<u8>, Failure> {
    let name = host.as_bytes();
    let length =
        u8::try_from(name.len()).map_err(|_| Failure::from("the host name is too long for SOCKS"))?;
    let mut request = vec![5, 1, 0, 3, length];
    request.extend_from_slice(name);
    request.extend_from_slice(&port.to_be_bytes());
    Ok(request)
}

/// Reads past the address the proxy reports, which Hostdeck doesn't need.
async fn skip_bound_address<S: AsyncRead + Unpin>(stream: &mut S, kind: u8) -> Result<(), Failure> {
    let length = match kind {
        1 => 4,
        4 => 16,
        3 => usize::from(stream.read_u8().await?),
        _ => return Err("the SOCKS proxy sent a reply Hostdeck doesn't understand".into()),
    };
    let mut rest = vec![0u8; length + 2];
    stream.read_exact(&mut rest).await?;
    Ok(())
}

fn socks5_error(code: u8) -> &'static str {
    const REASONS: [&str; 9] = [
        "succeeded",
        "general failure",
        "not allowed by its rules",
        "network unreachable",
        "host unreachable",
        "connection refused",
        "time to live expired",
        "command not supported",
        "address type not supported",
    ];
    REASONS.get(usize::from(code)).copied().unwrap_or("unknown error")
}

/// The HTTP CONNECT handshake.
async fn http_connect<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    (host, port): (&str, u16),
) -> Result<(), Failure> {
    let target = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    stream.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").as_bytes()).await?;
    let head = read_head(stream).await?;
    let status = head.lines().next().unwrap_or_default().trim().to_string();
    match status.split_whitespace().nth(1) {
        Some("200") => Ok(()),
        _ => Err(Failure(format!("the HTTP proxy refused: {status}"))),
    }
}

/// The reply up to the blank line, read a byte at a time so nothing after it is lost.
async fn read_head<S: AsyncRead + Unpin>(stream: &mut S) -> Result<String, Failure> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > MAX_HTTP_HEAD {
            return Err("the HTTP proxy's reply is too long".into());
        }
        head.push(stream.read_u8().await?);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `client` against a fake proxy that, for each step, expects some bytes and replies.
    fn talk<F, Fut>(steps: Vec<(Vec<u8>, Vec<u8>)>, client: F) -> Result<(), Failure>
    where
        F: FnOnce(tokio::io::DuplexStream) -> Fut,
        Fut: std::future::Future<Output = Result<(), Failure>>,
    {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let (ours, mut theirs) = tokio::io::duplex(1024);
            let server = tokio::spawn(async move {
                for (expected, reply) in steps {
                    let mut got = vec![0u8; expected.len()];
                    theirs.read_exact(&mut got).await.unwrap();
                    assert_eq!(got, expected);
                    theirs.write_all(&reply).await.unwrap();
                }
            });
            let result = client(ours).await;
            server.await.unwrap();
            result
        })
    }

    fn socks_steps(reply: [u8; 10]) -> Vec<(Vec<u8>, Vec<u8>)> {
        let mut request = vec![5, 1, 0, 3, 4];
        request.extend_from_slice(b"host");
        request.extend_from_slice(&22u16.to_be_bytes());
        vec![(vec![5, 1, 0], vec![5, 0]), (request, reply.to_vec())]
    }

    #[test]
    fn socks5_succeeds_and_fails_clearly() {
        let ok = socks_steps([5, 0, 0, 1, 127, 0, 0, 1, 0, 22]);
        assert!(talk(ok, |mut s| async move { socks5(&mut s, ("host", 22)).await }).is_ok());
        let refused = socks_steps([5, 5, 0, 1, 0, 0, 0, 0, 0, 0]);
        let error = talk(refused, |mut s| async move { socks5(&mut s, ("host", 22)).await });
        assert!(error.unwrap_err().0.contains("connection refused"));
    }

    #[test]
    fn http_connect_reads_the_status() {
        let request = b"CONNECT host:22 HTTP/1.1\r\nHost: host:22\r\n\r\n".to_vec();
        let ok = vec![(request.clone(), b"HTTP/1.1 200 Connection established\r\n\r\n".to_vec())];
        assert!(talk(ok, |mut s| async move { http_connect(&mut s, ("host", 22)).await }).is_ok());
        let denied = vec![(request, b"HTTP/1.1 403 Forbidden\r\n\r\n".to_vec())];
        let error = talk(denied, |mut s| async move { http_connect(&mut s, ("host", 22)).await });
        assert!(error.unwrap_err().0.contains("403"));
    }

    #[test]
    fn long_names_are_refused() {
        assert!(socks5_request(&"x".repeat(300), 22).is_err());
        assert_eq!(socks5_error(99), "unknown error");
    }
}
