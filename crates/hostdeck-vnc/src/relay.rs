//! The running session: server events become screen updates for the window, the window's keys,
//! pointer and clipboard go to the server, and a steady tick asks for what changed, one request
//! at a time.

use std::time::{Duration, Instant};

use hostdeck_session::desktop::Update;
use hostdeck_session::{Command, Event, Remote};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Interval, MissedTickBehavior};
use vnc::{VncClient, VncError, VncEvent, X11Event};

use crate::convert::{self, Outcome, Screen};
use crate::pace::Pacer;

/// How often to ask the server for changes, at most (25 a second).
const REFRESH: Duration = Duration::from_millis(40);

/// One thing that happened.
enum Step {
    Server(Result<VncEvent, VncError>),
    Window(Option<Command>),
    Tick,
}

/// What to do next.
enum Next {
    Send(X11Event),
    Wait,
    End(Result<(), String>),
}

/// What the session keeps track of.
struct Running {
    screen: Screen,
    pacer: Pacer,
}

/// Runs until the user closes the pane (`Ok`) or the connection fails.
pub async fn relay(vnc: &VncClient, (remote, view_only): (&mut Remote, bool)) -> Result<(), String> {
    let mut tick = tokio::time::interval(REFRESH);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut running = Running { screen: (0, 0), pacer: Pacer::waiting(Instant::now()) };
    loop {
        let next = match wait(vnc, (&mut remote.commands, &mut tick)).await {
            Step::Server(event) => server(event, (remote, &mut running)),
            Step::Window(command) => window(command, view_only),
            Step::Tick if running.pacer.ask(Instant::now()) => Next::Send(X11Event::Refresh),
            Step::Tick => Next::Wait,
        };
        match next {
            Next::Send(message) => vnc.input(message).await.map_err(|e| e.to_string())?,
            Next::Wait => {}
            Next::End(ended) => return close(vnc, ended).await,
        }
    }
}

/// Waits for the next server event, window command or tick.
async fn wait(vnc: &VncClient, (commands, tick): (&mut UnboundedReceiver<Command>, &mut Interval)) -> Step {
    tokio::select! {
        event = vnc.recv_event() => Step::Server(event),
        command = commands.recv() => Step::Window(command),
        _ = tick.tick() => Step::Tick,
    }
}

fn server(event: Result<VncEvent, VncError>, (remote, running): (&Remote, &mut Running)) -> Next {
    let Ok(event) = event else { return Next::End(Err("the server closed the connection".into())) };
    match convert::from_server(event, &mut running.screen) {
        Outcome::Show(update) => {
            if !matches!(update, Update::Bell | Update::Clipboard(_)) {
                running.pacer.answered();
            }
            remote.events.send(Event::Desktop(update));
        }
        Outcome::Nothing => {}
        Outcome::Failed(message) => return Next::End(Err(message)),
    }
    Next::Wait
}
fn window(command: Option<Command>, view_only: bool) -> Next {
    match command {
        Some(Command::Desktop(input)) => convert::to_server(input, view_only).map_or(Next::Wait, Next::Send),
        Some(Command::Close) | None => Next::End(Ok(())),
        Some(_) => Next::Wait,
    }
}

async fn close(vnc: &VncClient, ended: Result<(), String>) -> Result<(), String> {
    let _ = vnc.close().await;
    ended
}
