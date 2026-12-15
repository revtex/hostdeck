//! Opening the connection: the first server directly or through the proxy, then each next one
//! through the one before (a `direct-tcpip` channel), logging in at every step.

use std::sync::Arc;
use std::time::Duration;

use hostdeck_core::ssh_plan::{Hop, SshPlan};
use hostdeck_session::Events;
use russh::client::{self, Handle};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::auth;
use crate::error::Failure;
use crate::host_keys::HostCheck;
use crate::proxy;

/// Keepalives that may go unanswered before the connection counts as lost.
const KEEPALIVE_MAX: usize = 3;

/// The logged-in target, and the jump hosts it runs through (kept open while it lives).
pub struct Connection {
    pub target: Handle<HostCheck>,
    _jumps: Vec<Handle<HostCheck>>,
}

/// Connects and logs in to every hop of `plan`.
pub async fn open(plan: &SshPlan, events: &Events) -> Result<Connection, Failure> {
    let config = Arc::new(config(plan.keepalive));
    let mut hops = plan.jumps.iter().chain(std::iter::once(&plan.target));
    let first = hops.next().unwrap_or(&plan.target);
    events.status(format!("Connecting to {}…", describe(first)));
    let stream = proxy::connect(plan.proxy.as_ref(), (&first.host, first.port))
        .await
        .map_err(|e| e.on(&first.label))?;
    let mut current = (handshake(config.clone(), stream, first, events).await?, first);
    let mut jumps = Vec::new();
    for hop in hops {
        events.status(format!("Connecting to {} through {}…", describe(hop), current.1.label));
        let next = through(&current.0, config.clone(), hop, events).await?;
        jumps.push(std::mem::replace(&mut current, (next, hop)).0);
    }
    Ok(Connection { target: current.0, _jumps: jumps })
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

/// Opens `hop` through the connection `via`.
async fn through(
    via: &Handle<HostCheck>,
    config: Arc<client::Config>,
    hop: &Hop,
    events: &Events,
) -> Result<Handle<HostCheck>, Failure> {
    let port = u32::from(hop.port);
    let channel = via.channel_open_direct_tcpip(hop.host.as_str(), port, "127.0.0.1", 0).await;
    let channel = channel.map_err(|e| Failure::from(e).on(&format!("reaching {}", hop.label)))?;
    handshake(config, channel.into_stream(), hop, events).await
}

/// The SSH handshake and login on an open stream.
async fn handshake<S>(
    config: Arc<client::Config>,
    stream: S,
    hop: &Hop,
    events: &Events,
) -> Result<Handle<HostCheck>, Failure>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let check = HostCheck { host: hop.host.clone(), port: hop.port, events: events.clone() };
    let mut session = client::connect_stream(config, stream, check).await.map_err(|e| e.on(&hop.label))?;
    auth::login(&mut session, hop, events).await.map_err(|e| e.on(&hop.label))?;
    Ok(session)
}
