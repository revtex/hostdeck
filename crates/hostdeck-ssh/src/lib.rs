//! Hostdeck SSH: the built-in SSH client (`russh`). It connects directly, through a proxy or
//! through jump hosts, checks host keys, logs in, and runs a terminal session that talks to the
//! window only through a [`hostdeck_session`] channel pair. Everything runs on the tokio runtime
//! the caller passes in, never on the window's thread.

mod auth;
mod chain;
mod error;
mod host_keys;
mod keys;
mod proxy;
mod shell;

use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_session::{Event, Remote, Session};

pub use error::Failure;

/// Starts an SSH terminal session for `plan` on `runtime`.
pub fn start(runtime: &tokio::runtime::Handle, plan: SshPlan) -> Session {
    let (session, remote) = hostdeck_session::pair();
    runtime.spawn(run(plan, remote));
    session
}

async fn run(plan: SshPlan, mut remote: Remote) {
    let outcome = match chain::open(&plan, &remote.events).await {
        Ok(connection) => shell::run(&connection, plan.command.as_deref(), &mut remote).await,
        Err(failure) => Err(failure),
    };
    let reason = match outcome {
        Ok(shell::End::Finished) => None,
        Ok(shell::End::Lost) => Some("the connection was lost".to_string()),
        Err(failure) => Some(failure.0),
    };
    remote.events.send(Event::Closed(reason));
}
