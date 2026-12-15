//! Hostdeck terminals over a plain byte stream: Telnet (the protocol is written here), serial
//! ports, and local programs on a pseudo-terminal; also Wake-on-LAN, sent before connecting.
//! Like SSH sessions, terminals talk to the window only through a [`hostdeck_session`] channel
//! pair and run on the tokio runtime the caller passes in.

mod pty;
mod serial;
mod telnet;
mod telnet_proto;
pub mod wake;

use hostdeck_core::term_plan::{SerialPlan, TelnetPlan};
use hostdeck_session::{Event, Session};

pub use pty::{PtyRun, start_pty};
pub use serial::ports as serial_ports;

/// Starts a Telnet terminal session. It ends with `Event::Closed(None)` when the server or the
/// user closes it, or with the reason it failed.
pub fn start_telnet(runtime: &tokio::runtime::Handle, plan: TelnetPlan) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    runtime.spawn(async move {
        let ended = telnet::run(&plan, &mut remote).await;
        remote.events.send(Event::Closed(ended.err()));
    });
    session
}

/// Starts a serial terminal session on one of the runtime's blocking threads.
pub fn start_serial(runtime: &tokio::runtime::Handle, plan: SerialPlan) -> Session {
    let (session, remote) = hostdeck_session::pair();
    runtime.spawn_blocking(move || serial::run(&plan, remote));
    session
}

/// A network error in words a person can act on.
fn explain(error: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    let plain = match error.kind() {
        ConnectionRefused => "nothing is accepting connections on that port",
        TimedOut => "the server didn't answer in time",
        HostUnreachable | NetworkUnreachable => "the server can't be reached from this network",
        ConnectionReset | BrokenPipe => "the connection was lost",
        _ => return error.to_string(),
    };
    plain.to_string()
}
