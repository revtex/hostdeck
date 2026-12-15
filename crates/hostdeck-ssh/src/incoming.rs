//! Channels the server opens to us: X11 windows, agent requests, and connections to a remote
//! tunnel's port. Each is joined to the right place on this computer and relayed both ways.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use hostdeck_session::Events;
use russh::Channel;
use russh::client::Msg;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpStream, UnixStream};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::error::Failure;
use crate::x11;

/// A channel the server opened.
pub enum Incoming {
    /// Someone connected to a remote tunnel's `port` on the server.
    Forwarded { channel: Channel<Msg>, port: u32 },
    /// A remote program opened a window.
    X11(Channel<Msg>),
    /// A remote program asked the agent for a key.
    Agent(Channel<Msg>),
}

/// What this connection lets the server reach. Anything else is closed at once.
#[derive(Clone, Default)]
pub struct Routes {
    pub x11: Option<Arc<x11::Forwarding>>,
    pub agent: bool,
    /// Remote tunnels: the port on the server, and where its connections go here.
    pub ports: Arc<Mutex<HashMap<u32, (String, u16)>>>,
}

impl Routes {
    pub fn add_port(&self, port: u32, target: (String, u16)) {
        if let Ok(mut ports) = self.ports.lock() {
            ports.insert(port, target);
        }
    }

    fn target(&self, port: u32) -> Option<(String, u16)> {
        self.ports.lock().ok()?.get(&port).cloned()
    }

    /// Handles every channel the server opens until the connection ends. Problems are shown
    /// as status lines; one failed channel never ends the session.
    pub async fn serve(self, mut incoming: UnboundedReceiver<Incoming>, events: Events) {
        while let Some(item) = incoming.recv().await {
            let (routes, events) = (self.clone(), events.clone());
            tokio::spawn(async move {
                if let Err(failure) = handle(item, &routes).await {
                    events.status(failure.0);
                }
            });
        }
    }
}

async fn handle(item: Incoming, routes: &Routes) -> Result<(), Failure> {
    match item {
        Incoming::X11(channel) => match &routes.x11 {
            Some(forwarding) => x11::relay(channel, forwarding).await,
            None => Ok(()),
        },
        Incoming::Agent(channel) if routes.agent => agent(channel).await,
        Incoming::Forwarded { channel, port } => match routes.target(port) {
            Some(target) => forwarded(channel, target).await,
            None => Ok(()),
        },
        Incoming::Agent(_) => Ok(()),
    }
}

async fn agent(channel: Channel<Msg>) -> Result<(), Failure> {
    let path = std::env::var_os("SSH_AUTH_SOCK").ok_or("Agent forwarding: no SSH agent is running here")?;
    let socket = UnixStream::connect(path).await.map_err(|e| Failure(format!("Agent forwarding: {e}")))?;
    pipe(channel, socket).await
}

async fn forwarded(channel: Channel<Msg>, (host, port): (String, u16)) -> Result<(), Failure> {
    let socket = TcpStream::connect((host.as_str(), port))
        .await
        .map_err(|e| Failure(format!("Tunnel to {host}:{port}: {}", Failure::from(e))))?;
    pipe(channel, socket).await
}

/// Copies both ways until either side closes.
pub async fn pipe<S>(channel: Channel<Msg>, mut other: S) -> Result<(), Failure>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut stream = channel.into_stream();
    // A reset on either side is the normal way for many programs to hang up.
    let _ = tokio::io::copy_bidirectional(&mut stream, &mut other).await;
    Ok(())
}
