//! Hostdeck RDP: an RDP session on a byte stream the caller opens, directly or through SSH
//! jump hosts. TLS with Hostdeck's own certificate check, NLA or TLS login, then screen
//! updates, the pointer, keys and pointer input, and a text clipboard, all through a
//! [`hostdeck_session`] channel pair; the session runs on the tokio runtime the caller passes
//! in. The protocol and decoding are IronRDP's; drawing is the window's.

mod certificate;
mod clipboard;
mod config;
mod convert;
mod forward;
mod freerdp;
mod freerdp_log;
mod login;
mod reactivate;
mod relay;

use std::future::Future;
use std::pin::Pin;

pub use freerdp::start as start_in_freerdp;
use hostdeck_core::rdp_plan::RdpPlan;
pub use hostdeck_session::Connect;
use hostdeck_session::{Command, Event, Remote, Session};

/// Starts an RDP session for `plan`. `Event::Connected` means the screen is coming;
/// `Command::Close` ends it.
pub fn start(runtime: &tokio::runtime::Handle, (plan, connect): (RdpPlan, Connect)) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    runtime.spawn(async move {
        let ended = run((&plan, &connect), &mut remote).await;
        remote.events.send(Event::Closed(ended.err()));
    });
    session
}

async fn run((plan, connect): (&RdpPlan, &Connect), remote: &mut Remote) -> Result<(), String> {
    let notes = clipboard::Notes::default();
    let connected = tokio::select! {
        connected = login::login(connect, (plan, &remote.events, &notes)) => connected?,
        () = closed(&mut remote.commands) => return Ok(()),
    };
    remote.events.send(Event::Connected);
    relay::relay(connected, (remote, notes, plan.view_only)).await
}

/// A boxed future that can move between threads. rustc can't prove that of IronRDP's futures
/// when they are nested in others that borrow, so they are boxed as this where they are made.
pub(crate) type Sendable<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Waits for the user to close the pane while logging in.
pub(crate) async fn closed(commands: &mut tokio::sync::mpsc::UnboundedReceiver<Command>) {
    while let Some(command) = commands.recv().await {
        if command == Command::Close {
            return;
        }
    }
}
