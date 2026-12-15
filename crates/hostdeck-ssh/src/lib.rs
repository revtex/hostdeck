//! Hostdeck SSH: the built-in SSH client (`russh`). It connects directly, through a proxy or
//! through jump hosts, checks host keys and logs in. On that connection it runs a terminal
//! (with X11 and agent forwarding when asked), an SFTP file browser, a saved tunnel, the
//! start of a Mosh session, a public key copied to the server, or a byte stream to another
//! host for VNC. Sessions
//! talk to the window only through a [`hostdeck_session`] channel pair, and everything runs on
//! the tokio runtime the caller passes in, never on the window's thread.

mod auth;
mod chain;
mod copy_key;
mod error;
mod files;
mod forward;
mod handler;
mod host_keys;
mod incoming;
mod key_files;
mod keygen;
mod keys;
mod link;
mod mosh;
mod proxy;
mod shell;
mod socks_server;
mod stream;
mod x11;

use std::sync::Arc;

use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_session::{Event, Events, Remote, Session};

pub use error::Failure;
pub use files::Files;
pub use forward::Forward;
pub use key_files::{KeyFile, change_passphrase, import_key, list_keys, read_key};
pub use keygen::{NewKey, generate as generate_key};
pub use keys::DEFAULT_KEYS;
pub use link::Link;
pub use stream::{Route, open_stream};

use incoming::Routes;
use shell::Shell;

/// Starts an SSH terminal session for `plan` on `runtime`. The link reaches its connection
/// while it is up, for the file browser.
pub fn start(runtime: &tokio::runtime::Handle, plan: SshPlan) -> (Session, Link) {
    let (session, remote) = hostdeck_session::pair();
    let link = Link::default();
    runtime.spawn(run(Terminal { plan, link: link.clone() }, remote));
    (session, link)
}

/// Starts a saved tunnel on its own connection. `Event::Connected` means it is listening;
/// `Command::Close` stops it.
pub fn start_tunnel(runtime: &tokio::runtime::Handle, forward: Forward) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    runtime.spawn(async move {
        let ended = forward::run(&forward, &mut remote).await;
        remote.events.send(Event::Closed(ended.err().map(|f| f.0)));
    });
    session
}

/// Starts Mosh: logs in, starts `mosh-server` on the host, and ends with `Event::Handoff`,
/// the local `mosh-client` to run in the pane, or with `Event::Closed` and why it failed.
pub fn start_mosh(runtime: &tokio::runtime::Handle, plan: SshPlan) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    runtime.spawn(async move {
        let event = match mosh::run(&plan, &mut remote).await {
            Ok(handoff) => Event::Handoff(handoff),
            Err(failure) => Event::Closed(Some(failure.0)),
        };
        remote.events.send(event);
    });
    session
}

/// Copies the public key `line` to the server `plan` logs in to. Ends with `Event::Status`
/// saying what the server did, then `Event::Closed(None)`; or `Event::Closed` with why not.
pub fn start_copy_key(runtime: &tokio::runtime::Handle, (plan, line): (SshPlan, String)) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    runtime.spawn(async move {
        let ended = match copy_key::run(&plan, &line, &mut remote).await {
            Ok(copied) => {
                remote.events.status(copied.text());
                None
            }
            Err(failure) => Some(failure.0),
        };
        remote.events.send(Event::Closed(ended));
    });
    session
}

/// A terminal session to run, and the link the file browser reaches it by.
struct Terminal {
    plan: SshPlan,
    link: Link,
}

async fn run(terminal: Terminal, mut remote: Remote) {
    let outcome = match chain::open(&terminal.plan, &remote.events).await {
        Ok((connection, incoming)) => {
            let (routes, shell) = forwarding(&terminal.plan, &remote.events);
            tokio::spawn(routes.serve(incoming, remote.events.clone()));
            let connection = Arc::new(connection);
            terminal.link.set(Some(connection.clone()));
            let outcome = shell::run(&shell, (&connection, &mut remote)).await;
            terminal.link.set(None);
            outcome
        }
        Err(failure) => Err(failure),
    };
    let reason = match outcome {
        Ok(shell::End::Finished) => None,
        Ok(shell::End::Lost) => Some("the connection was lost".to_string()),
        Err(failure) => Some(failure.0),
    };
    remote.events.send(Event::Closed(reason));
}

/// What the terminal forwards, as far as this computer allows; what it can't is a status line.
fn forwarding(plan: &SshPlan, events: &Events) -> (Routes, Shell) {
    let x11 = match plan.x11.then(x11::Forwarding::from_env) {
        Some(Ok(forwarding)) => Some(Arc::new(forwarding)),
        Some(Err(why)) => {
            events.status(format!("X11 isn't forwarded: {why}."));
            None
        }
        None => None,
    };
    let agent = plan.forward_agent && std::env::var_os("SSH_AUTH_SOCK").is_some();
    if plan.forward_agent && !agent {
        events.status("The agent isn't forwarded: no SSH agent is running here.");
    }
    let shell = Shell { command: plan.command.clone(), x11: x11.as_ref().map(|f| f.request()), agent };
    (Routes { x11, agent, ..Routes::default() }, shell)
}
