//! Running one saved tunnel on its own connection: a local or SOCKS listener here whose
//! connections go through the server, or a port on the server whose connections come back here.
//! It runs until the window stops it or the connection drops.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_core::tunnel::{Tunnel, TunnelKind};
use hostdeck_session::{Command, Event, Remote};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::chain::{self, Connection};
use crate::error::Failure;
use crate::incoming::{self, Routes};
use crate::socks_server;

/// How often to look whether the connection is still there.
const CHECK_EVERY: Duration = Duration::from_secs(2);

/// A saved tunnel and the connection it runs over.
pub struct Forward {
    pub plan: SshPlan,
    pub tunnel: Tunnel,
}

/// Connects, starts the tunnel, and holds it until it is stopped. `Err` says why it ended early.
pub async fn run(forward: &Forward, remote: &mut Remote) -> Result<(), Failure> {
    let (connection, incoming) = chain::open(&forward.plan, &remote.events).await?;
    let connection = Arc::new(connection);
    let (_listening, routes) = start(&connection, &forward.tunnel).await?;
    tokio::spawn(routes.serve(incoming, remote.events.clone()));
    remote.events.send(Event::Connected);
    hold(&connection, remote).await
}

/// A running listener; dropping it stops listening.
struct Listening(Option<JoinHandle<()>>);

impl Drop for Listening {
    fn drop(&mut self) {
        self.0.take().inspect(JoinHandle::abort);
    }
}

/// Starts listening; the routes say where the server's connections go (remote tunnels).
async fn start(connection: &Arc<Connection>, tunnel: &Tunnel) -> Result<(Listening, Routes), Failure> {
    let (address, port) = tunnel.listen();
    let routes = Routes::default();
    if tunnel.kind == TunnelKind::Remote {
        let bound = connection.target.tcpip_forward(address.as_str(), u32::from(port)).await;
        let bound = bound
            .map_err(|e| Failure(format!("The server won't listen on port {port}: {}", Failure::from(e))))?;
        routes.add_port(if port == 0 { bound } else { u32::from(port) }, target(tunnel));
        return Ok((Listening(None), routes));
    }
    let listener = TcpListener::bind((address.as_str(), port))
        .await
        .map_err(|e| Failure(format!("Can't listen on {address}:{port}: {}", Failure::from(e))))?;
    let route = Arc::new(Route {
        connection: connection.clone(),
        target: tunnel.kind.has_target().then(|| target(tunnel)),
    });
    Ok((Listening(Some(tokio::spawn(accept(listener, route)))), routes))
}

fn target(tunnel: &Tunnel) -> (String, u16) {
    (tunnel.target_host.clone().unwrap_or_default(), tunnel.target_port.unwrap_or_default())
}

/// Where a listener's connections go: a fixed place, or wherever SOCKS asks (`None`).
struct Route {
    connection: Arc<Connection>,
    target: Option<(String, u16)>,
}

async fn accept(listener: TcpListener, route: Arc<Route>) {
    while let Ok((socket, peer)) = listener.accept().await {
        let route = route.clone();
        tokio::spawn(async move {
            // One program's failed connection doesn't concern the tunnel or the others.
            let _ = route.through(socket, peer).await;
        });
    }
}

impl Route {
    /// Takes one program's connection through the server.
    async fn through(&self, mut socket: TcpStream, peer: SocketAddr) -> Result<(), Failure> {
        let (host, port) = match &self.target {
            Some(target) => target.clone(),
            None => socks_server::accept(&mut socket).await?,
        };
        let origin = (peer.ip().to_string(), u32::from(peer.port()));
        let channel =
            self.connection.target.channel_open_direct_tcpip(host, u32::from(port), origin.0, origin.1).await;
        if self.target.is_none() {
            socks_server::reply(&mut socket, channel.is_ok()).await?;
        }
        incoming::pipe(channel?, socket).await
    }
}

/// Waits until the window stops the tunnel (`Ok`) or the connection drops (`Err`).
async fn hold(connection: &Connection, remote: &mut Remote) -> Result<(), Failure> {
    loop {
        tokio::select! {
            command = remote.commands.recv() => {
                if matches!(command, Some(Command::Close) | None) {
                    return Ok(());
                }
            }
            () = tokio::time::sleep(CHECK_EVERY) => {
                if connection.target.is_closed() {
                    return Err("the connection was lost".into());
                }
            }
        }
    }
}
