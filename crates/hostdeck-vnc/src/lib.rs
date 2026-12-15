//! Hostdeck VNC: a VNC (RFB) session on a byte stream the caller opens, directly or through
//! SSH jump hosts. The window gets screen updates and sends keys, pointer and clipboard, all
//! through a [`hostdeck_session`] channel pair; the session runs on the tokio runtime the
//! caller passes in. Decoding is vnc-rs's; drawing is the window's.

mod convert;
mod login;
mod pace;
mod relay;

use std::future::Future;
use std::pin::Pin;

use hostdeck_core::vnc_plan::VncPlan;
use hostdeck_session::{Command, Event, Events, Remote, Session, Stream};

/// Opens the byte stream to the VNC server, asking its questions (SSH logins) through the
/// events; called again for each password try.
pub type Connect =
    Box<dyn Fn(Events) -> Pin<Box<dyn Future<Output = Result<Stream, String>> + Send>> + Send + Sync>;

/// Starts a VNC session for `plan`. `Event::Connected` means the screen is coming;
/// `Command::Close` ends it.
pub fn start(runtime: &tokio::runtime::Handle, (plan, connect): (VncPlan, Connect)) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    runtime.spawn(async move {
        let ended = run((&plan, &connect), &mut remote).await;
        remote.events.send(Event::Closed(ended.err()));
    });
    session
}

async fn run((plan, connect): (&VncPlan, &Connect), remote: &mut Remote) -> Result<(), String> {
    let vnc = tokio::select! {
        client = login::login(connect, (plan, &remote.events)) => client?,
        () = closed(&mut remote.commands) => return Ok(()),
    };
    remote.events.send(Event::Connected);
    relay::relay(&vnc, (remote, plan.view_only)).await
}

/// Waits for the user to close the pane while logging in.
async fn closed(commands: &mut tokio::sync::mpsc::UnboundedReceiver<Command>) {
    while let Some(command) = commands.recv().await {
        if command == Command::Close {
            return;
        }
    }
}
