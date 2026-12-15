//! Opening the connection: the first server directly or through the proxy, then each next one
//! through the one before (a `direct-tcpip` channel), logging in at every step.

use std::sync::Arc;
use std::time::Duration;

use hostdeck_core::ssh_plan::{Hop, SshPlan};
use hostdeck_session::Events;
use russh::client::{self, Handle};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::auth;
use crate::error::Failure;
use crate::host_keys::HostCheck;
use crate::incoming::Incoming;
use crate::proxy;

/// Keepalives that may go unanswered before the connection counts as lost.
const KEEPALIVE_MAX: usize = 3;

/// The logged-in target, and the jump hosts it runs through (kept open while it lives).
pub struct Connection {
    pub target: Handle<HostCheck>,
    /// The target's IP address, when it was reached directly (no proxy, no jump hosts).
    pub address: Option<std::net::IpAddr>,
    _jumps: Vec<Handle<HostCheck>>,
}

/// Connects and logs in to every hop of `plan`. Channels the target opens to us (X11, agent,
/// remote tunnels) come out of the receiver.
pub async fn open(
    plan: &SshPlan,
    events: &Events,
) -> Result<(Connection, UnboundedReceiver<Incoming>), Failure> {
    let (incoming, receiver) = mpsc::unbounded_channel();
    let dial = Dial { config: Arc::new(config(plan.keepalive)), events, incoming };
    let mut hops = plan.jumps.iter().chain(std::iter::once(&plan.target));
    let first = hops.next().unwrap_or(&plan.target);
    events.status(format!("Connecting to {}…", describe(first)));
    let stream = proxy::connect(plan.proxy.as_ref(), (&first.host, first.port))
        .await
        .map_err(|e| e.on(&first.label))?;
    let direct = if plan.proxy.is_none() && plan.jumps.is_empty() { stream.peer_addr().ok() } else { None };
    let mut current = (dial.handshake(stream, first).await?, first);
    let mut jumps = Vec::new();
    for hop in hops {
        events.status(format!("Connecting to {} through {}…", describe(hop), current.1.label));
        let next = dial.through(&current.0, hop).await?;
        jumps.push(std::mem::replace(&mut current, (next, hop)).0);
    }
    let address = direct.map(|peer| peer.ip());
    Ok((Connection { target: current.0, address, _jumps: jumps }, receiver))
}

fn config(keepalive: u32) -> client::Config {
    client::Config {
        keepalive_interval: (keepalive > 0).then(|| Duration::from_secs(keepalive.into())),
        keepalive_max: KEEPALIVE_MAX,
        nodelay: true,
        ..client::Config::default()
    }
}

fn describe(hop: &Hop) -> String {
    if hop.label == hop.host {
        format!("{}:{}", hop.host, hop.port)
    } else {
        format!("{} ({}:{})", hop.label, hop.host, hop.port)
    }
}

/// What every hop's handshake shares.
struct Dial<'a> {
    config: Arc<client::Config>,
    events: &'a Events,
    incoming: UnboundedSender<Incoming>,
}

impl Dial<'_> {
    /// Opens `hop` through the connection `via`.
    async fn through(&self, via: &Handle<HostCheck>, hop: &Hop) -> Result<Handle<HostCheck>, Failure> {
        let port = u32::from(hop.port);
        let channel = via.channel_open_direct_tcpip(hop.host.as_str(), port, "127.0.0.1", 0).await;
        let channel = channel.map_err(|e| Failure::from(e).on(&format!("reaching {}", hop.label)))?;
        self.handshake(channel.into_stream(), hop).await
    }

    /// The SSH handshake and login on an open stream.
    async fn handshake<S>(&self, stream: S, hop: &Hop) -> Result<Handle<HostCheck>, Failure>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let check = HostCheck {
            host: hop.host.clone(),
            port: hop.port,
            events: self.events.clone(),
            incoming: self.incoming.clone(),
        };
        let mut session =
            client::connect_stream(self.config.clone(), stream, check).await.map_err(|e| e.on(&hop.label))?;
        auth::login(&mut session, hop, self.events).await.map_err(|e| e.on(&hop.label))?;
        Ok(session)
    }
}
