//! The SOCKS5 server end of a dynamic tunnel (RFC 1928): no login, CONNECT only. It reads where
//! a program wants to go; the tunnel then opens that through the server and answers.

use std::net::{Ipv4Addr, Ipv6Addr};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::error::Failure;

const VERSION: u8 = 5;
const NO_LOGIN: u8 = 0;
const NO_METHOD: u8 = 0xFF;
const CONNECT: u8 = 1;
const SUCCEEDED: u8 = 0;
const REFUSED: u8 = 5;
const NOT_SUPPORTED: u8 = 7;

/// Reads the greeting and request; the host and port the program wants.
pub async fn accept<S>(stream: &mut S) -> Result<(String, u16), Failure>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    greet(stream).await?;
    request(stream).await
}

/// Agrees on "no login", the only method offered.
async fn greet<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S) -> Result<(), Failure> {
    let [version, count] = read::<2, _>(stream).await?;
    let mut methods = vec![0u8; usize::from(count)];
    stream.read_exact(&mut methods).await?;
    let usable = version == VERSION && methods.contains(&NO_LOGIN);
    stream.write_all(&[VERSION, if usable { NO_LOGIN } else { NO_METHOD }]).await?;
    if !usable {
        return Err("a program asked the SOCKS tunnel for a login it doesn't offer".into());
    }
    Ok(())
}

async fn request<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S) -> Result<(String, u16), Failure> {
    let [_, command, _, kind] = read::<4, _>(stream).await?;
    if command != CONNECT {
        answer(stream, NOT_SUPPORTED).await?;
        return Err("a program asked the SOCKS tunnel for something other than a connection".into());
    }
    let host = address(stream, kind).await?;
    Ok((host, u16::from_be_bytes(read::<2, _>(stream).await?)))
}

/// Tells the program whether the connection was made.
pub async fn reply<S>(stream: &mut S, connected: bool) -> Result<(), Failure>
where
    S: AsyncWrite + Unpin,
{
    answer(stream, if connected { SUCCEEDED } else { REFUSED }).await
}

async fn answer<S: AsyncWrite + Unpin>(stream: &mut S, code: u8) -> Result<(), Failure> {
    stream.write_all(&[VERSION, code, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    Ok(())
}

async fn address<S: AsyncRead + Unpin>(stream: &mut S, kind: u8) -> Result<String, Failure> {
    match kind {
        1 => Ok(Ipv4Addr::from(read::<4, _>(stream).await?).to_string()),
        3 => {
            let [len] = read::<1, _>(stream).await?;
            let mut name = vec![0u8; usize::from(len)];
            stream.read_exact(&mut name).await?;
            String::from_utf8(name).map_err(|_| "a program sent the SOCKS tunnel a garbled host name".into())
        }
        4 => Ok(Ipv6Addr::from(read::<16, _>(stream).await?).to_string()),
        _ => Err("a program sent the SOCKS tunnel an unknown kind of address".into()),
    }
}

async fn read<const N: usize, S: AsyncRead + Unpin>(stream: &mut S) -> Result<[u8; N], Failure> {
    let mut bytes = [0u8; N];
    stream.read_exact(&mut bytes).await?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn ask(request: &[u8]) -> (Result<(String, u16), Failure>, Vec<u8>) {
        let (mut client, mut server) = tokio::io::duplex(256);
        client.write_all(request).await.unwrap();
        let result = accept(&mut server).await;
        drop(server);
        let mut answer = Vec::new();
        client.read_to_end(&mut answer).await.unwrap();
        (result, answer)
    }

    #[tokio::test]
    async fn requests_by_name_and_address_are_read() {
        let (found, answer) = ask(&[5, 1, 0, 5, 1, 0, 3, 2, b'd', b'b', 0x15, 0x38]).await;
        assert_eq!(found.unwrap(), ("db".to_string(), 5432));
        assert_eq!(answer, [5, 0]);
        let (found, _) = ask(&[5, 1, 0, 5, 1, 0, 1, 10, 0, 0, 7, 0, 80]).await;
        assert_eq!(found.unwrap(), ("10.0.0.7".to_string(), 80));
    }

    #[tokio::test]
    async fn logins_and_other_commands_are_refused() {
        let (found, answer) = ask(&[5, 1, 2]).await;
        assert!(found.is_err());
        assert_eq!(answer, [5, 0xFF]);
        let (found, answer) = ask(&[5, 1, 0, 5, 2, 0, 1, 1, 2, 3, 4, 0, 80]).await;
        assert!(found.is_err());
        assert_eq!(answer[2..4], [5, 7]);
    }

    #[tokio::test]
    async fn replies_say_whether_it_worked() {
        let mut out = Vec::new();
        reply(&mut out, false).await.unwrap();
        assert_eq!(out[..2], [5, 5]);
    }
}
