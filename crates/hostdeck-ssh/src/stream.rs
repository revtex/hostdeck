//! A byte stream to a host for another protocol (VNC): a TCP connection, through the proxy when
//! there is one, or a `direct-tcpip` channel from the last of a chain of SSH hosts. The SSH
//! connections stay open as long as the stream does.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use hostdeck_core::proxy::Proxy;
use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_session::{Events, Stream};
use russh::ChannelStream;
use russh::client::Msg;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::chain::{self, Connection};
use crate::error::Failure;
use crate::proxy;

/// How to reach the host: through an SSH gateway, or directly (perhaps through a proxy).
pub enum Route<'a> {
    Gateway(&'a SshPlan),
    Direct(Option<&'a Proxy>),
}

/// Opens a stream to `host` and `port`. Gateway logins ask their questions through `events`.
pub async fn open_stream(
    route: Route<'_>,
    (host, port): (&str, u16),
    events: &Events,
) -> Result<Stream, Failure> {
    let plan = match route {
        Route::Direct(proxy) => return Ok(Box::new(proxy::connect(proxy, (host, port)).await?)),
        Route::Gateway(plan) => plan,
    };
    let (connection, _incoming) = chain::open(plan, events).await?;
    events.status(format!("Reaching {host}:{port} through {}\u{2026}", plan.target.label));
    let channel = connection.target.channel_open_direct_tcpip(host, u32::from(port), "127.0.0.1", 0).await;
    let channel = channel.map_err(|e| Failure::from(e).on(&format!("reaching {host}:{port}")))?;
    Ok(Box::new(Tunnelled { stream: Box::pin(channel.into_stream()), _connection: connection }))
}

/// A channel's stream, with the connections that carry it.
struct Tunnelled {
    stream: Pin<Box<ChannelStream<Msg>>>,
    _connection: Connection,
}

impl AsyncRead for Tunnelled {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        self.get_mut().stream.as_mut().poll_read(cx, buf)
    }
}

impl AsyncWrite for Tunnelled {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        self.get_mut().stream.as_mut().poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().stream.as_mut().poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().stream.as_mut().poll_shutdown(cx)
    }
}
