//! Terminals fed by a session (SSH, Mosh until its client takes over, Telnet, serial) or run by a
//! helper program (Docker, Kubernetes). Keys and size changes go to the session; its output,
//! questions and end come back. A dropped connection or a failed program leaves the pane open:
//! Enter connects again, or it reconnects by itself when the connection says so.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;
use hostdeck_session::{Command, Event, Handoff, Session};
use tokio::sync::mpsc;
use vte::prelude::*;

use crate::keyring::{self, Saved};
use crate::prompts::Asker;
use crate::session_start::{self, Started};
use crate::state::Spec;
use crate::terminal::{self, Program};
use crate::ui::Ui;

/// Seconds before an automatic reconnect.
const RECONNECT_DELAY: u32 = 5;

/// Each remote pane's session, by the terminal's widget name.
#[derive(Default)]
pub struct SessionPanes(RefCell<HashMap<String, Link>>);

enum Link {
    /// The session's commands, and for SSH its connection for the file browser.
    Live(mpsc::UnboundedSender<Command>, Option<hostdeck_ssh::Link>),
    /// A local program runs in the pane (Mosh's client, docker, kubectl); keys go to it.
    Program,
    Down,
}

impl SessionPanes {
    fn set(&self, terminal: &vte::Terminal, link: Link) {
        self.0.borrow_mut().insert(terminal.widget_name().to_string(), link);
    }

    fn send(&self, terminal: &vte::Terminal, command: Command) {
        if let Some(Link::Live(commands, _)) = self.0.borrow().get(terminal.widget_name().as_str()) {
            let _ = commands.send(command);
        }
    }

    /// The connection behind an SSH pane, for the file browser.
    pub fn files_link(&self, name: &str) -> Option<hostdeck_ssh::Link> {
        match self.0.borrow().get(name) {
            Some(Link::Live(_, link)) => link.clone(),
            _ => None,
        }
    }

    fn is_down(&self, terminal: &vte::Terminal) -> bool {
        matches!(self.0.borrow().get(terminal.widget_name().as_str()), Some(Link::Down))
    }

    /// Whether a helper program runs in the pane.
    pub fn runs_program(&self, name: &str) -> bool {
        matches!(self.0.borrow().get(name), Some(Link::Program))
    }

    /// Ends the pane's session, if it has one.
    pub fn close(&self, name: &str) {
        if let Some(Link::Live(commands, _)) = self.0.borrow_mut().remove(name) {
            let _ = commands.send(Command::Close);
        }
    }
}

/// Connects a new pane: keys and size are wired once, then the session starts.
pub fn open(ui: &Rc<Ui>, terminal: &vte::Terminal, spec: &Spec) {
    let weak = Rc::downgrade(ui);
    terminal.connect_commit(move |t, text, _| {
        weak.upgrade().inspect(|ui| typed(ui, t, text));
    });
    let weak = Rc::downgrade(ui);
    let last = Cell::new((0, 0));
    terminal.add_tick_callback(move |t, _| {
        weak.upgrade().inspect(|ui| resized(ui, t, &last));
        glib::ControlFlow::Continue
    });
    connect(ui, terminal, spec);
}

fn typed(ui: &Rc<Ui>, terminal: &vte::Terminal, text: &str) {
    if !ui.sessions.is_down(terminal) {
        ui.sessions.send(terminal, Command::Input(text.as_bytes().to_vec()));
    } else if text.contains('\r') {
        reconnect(ui, terminal);
    }
}

fn resized(ui: &Ui, terminal: &vte::Terminal, last: &Cell<(u32, u32)>) {
    let size = size_of(terminal);
    if size != last.get() {
        last.set(size);
        ui.sessions.send(terminal, Command::Resize { cols: size.0, rows: size.1 });
    }
}

fn size_of(terminal: &vte::Terminal) -> (u32, u32) {
    let count = |n: i64| u32::try_from(n).unwrap_or(1).max(1);
    (count(terminal.column_count()), count(terminal.row_count()))
}

fn reconnect(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    if let Some(spec) = ui.spec_of(terminal) {
        terminal.feed(b"\r\n");
        connect(ui, terminal, &spec);
    }
}

fn connect(ui: &Rc<Ui>, terminal: &vte::Terminal, spec: &Spec) {
    match session_start::start(ui, spec) {
        Ok(Started::Session { session, files, auto }) => follow(ui, terminal, (session, files, auto)),
        Ok(Started::Program(program)) => hand_off(ui, terminal, program),
        Err(problem) => ended(ui, terminal, &problem),
    }
}

fn follow(
    ui: &Rc<Ui>,
    terminal: &vte::Terminal,
    (session, files, auto): (Session, Option<hostdeck_ssh::Link>, bool),
) {
    let (cols, rows) = size_of(terminal);
    let _ = session.commands.send(Command::Resize { cols, rows });
    ui.sessions.set(terminal, Link::Live(session.commands, files));
    let follower = Follower { ui: Rc::downgrade(ui), terminal: terminal.downgrade(), auto, connected: false };
    glib::spawn_future_local(follower.follow(session.events));
}

/// Runs a local program in the pane: Mosh's client, or a container's helper.
fn hand_off(ui: &Ui, terminal: &vte::Terminal, handoff: Handoff) {
    ui.sessions.set(terminal, Link::Program);
    let program = Program { argv: handoff.argv, env: handoff.env, dir: session_start::helper_dir() };
    terminal::spawn(terminal, &program);
}

/// The pane's helper program ended with a failure: say so and wait for Enter.
pub fn program_failed(ui: &Ui, terminal: &vte::Terminal, how: &str) {
    ended(ui, terminal, how);
}

/// Shows why the session ended and leaves the pane waiting for Enter.
fn ended(ui: &Ui, terminal: &vte::Terminal, reason: &str) {
    ui.sessions.set(terminal, Link::Down);
    ui.files.pane_gone(terminal.widget_name().as_str());
    terminal.feed(ended_message(reason).as_bytes());
}

/// Carries a session's events to its pane.
struct Follower {
    ui: Weak<Ui>,
    terminal: glib::WeakRef<vte::Terminal>,
    /// Reconnect by itself after a drop.
    auto: bool,
    /// The session got as far as a shell.
    connected: bool,
}

impl Follower {
    async fn follow(mut self, mut events: mpsc::UnboundedReceiver<Event>) {
        while let Some(event) = events.recv().await {
            let (Some(ui), Some(terminal)) = (self.ui.upgrade(), self.terminal.upgrade()) else { return };
            match event {
                Event::Status(text) => terminal.feed(status_line(&text).as_bytes()),
                Event::Connected => {
                    self.connected = true;
                    crate::files_view::pane_connected(&ui, &terminal);
                }
                Event::Output(bytes) => terminal.feed(&bytes),
                Event::Ask(question, reply) => {
                    Asker { parent: terminal.upcast(), ui }.answer(question, reply).await
                }
                Event::SaveSecret { key, label, secret } => {
                    keyring::save(&ui, Saved { key, label, value: secret })
                }
                Event::Handoff(handoff) => return hand_off(&ui, &terminal, handoff),
                Event::Closed(reason) => return self.closed(reason),
                Event::Desktop(_) => {}
            }
        }
    }

    fn closed(&self, reason: Option<String>) {
        let (Some(ui), Some(terminal)) = (self.ui.upgrade(), self.terminal.upgrade()) else { return };
        let Some(reason) = reason else { return ui.close_pane(&terminal) };
        ended(&ui, &terminal, &reason);
        if self.auto && self.connected {
            terminal.feed(format!("Reconnecting in {RECONNECT_DELAY} seconds\u{2026}\r\n").as_bytes());
            let (ui, terminal) = (self.ui.clone(), self.terminal.clone());
            glib::timeout_add_seconds_local_once(RECONNECT_DELAY, move || {
                if let (Some(ui), Some(terminal)) = (ui.upgrade(), terminal.upgrade())
                    && ui.sessions.is_down(&terminal)
                {
                    reconnect(&ui, &terminal);
                }
            });
        }
    }
}

/// A dim progress line.
fn status_line(text: &str) -> String {
    format!("\x1b[2m{text}\x1b[0m\r\n")
}

/// Why the session ended, in bold red, and what to do next.
fn ended_message(reason: &str) -> String {
    let mut chars = reason.chars();
    let reason: String = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
    format!("\r\n\x1b[1;31m{reason}\x1b[0m\r\nPress Enter to connect again.\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_styled() {
        assert_eq!(status_line("hi"), "\x1b[2mhi\x1b[0m\r\n");
        let ended = ended_message("the connection was lost");
        assert!(ended.contains("The connection was lost") && ended.contains("Press Enter"));
    }
}
