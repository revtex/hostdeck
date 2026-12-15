//! Terminal panes and their sessions: SSH, Telnet, serial, or a local program (the shell, a
//! saved command, Docker's and Kubernetes' helpers, Mosh's client) on a pty Hostdeck reads.
//! Opening one first asks its questions, fills in its variables and runs its command for
//! before; then keys and size changes go to the session and its output comes back through
//! the pane's output pipeline. A dropped connection or a failed program leaves the pane open:
//! Enter connects again.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use hostdeck_session::{Command, Session};
use tokio::sync::mpsc;
use vte::prelude::*;

use crate::connect_prep;
use crate::local_pty;
use crate::pane_follow::{self, Following};
use crate::pane_output::PaneOutput;
use crate::session_start::{self, Started};
use crate::state::Spec;
use crate::ui::Ui;

/// Each pane's session, by the terminal's widget name.
#[derive(Default)]
pub struct SessionPanes(RefCell<HashMap<String, Link>>);

pub enum Link {
    /// Asking questions or running the command for before; keys are dropped.
    Starting,
    Live(Live),
    /// Ended; Enter connects again.
    Down,
}

pub struct Live {
    pub commands: mpsc::UnboundedSender<Command>,
    /// The SSH connection, for the file browser.
    pub files: Option<hostdeck_ssh::Link>,
    /// A local program's pty, to resize it.
    pub pty: Option<vte::Pty>,
}

/// Where a pane's session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Live,
    Down,
}

impl SessionPanes {
    pub fn set(&self, terminal: &vte::Terminal, link: Link) {
        self.0.borrow_mut().insert(terminal.widget_name().to_string(), link);
    }

    /// Sends a command to the session of the pane named `name`, if it has one running.
    pub fn send(&self, name: &str, command: Command) {
        if let Some(Link::Live(live)) = self.0.borrow().get(name) {
            let _ = live.commands.send(command);
        }
    }

    fn resize(&self, terminal: &vte::Terminal, (cols, rows): (u32, u32)) {
        if let Some(Link::Live(live)) = self.0.borrow().get(terminal.widget_name().as_str()) {
            let _ = live.commands.send(Command::Resize { cols, rows });
            live.pty.as_ref().map(|pty| pty.set_size(rows as i32, cols as i32));
        }
    }

    /// The connection behind an SSH pane, for the file browser.
    pub fn files_link(&self, name: &str) -> Option<hostdeck_ssh::Link> {
        match self.0.borrow().get(name) {
            Some(Link::Live(live)) => live.files.clone(),
            _ => None,
        }
    }

    pub fn phase(&self, name: &str) -> Option<Phase> {
        self.0.borrow().get(name).map(|link| match link {
            Link::Starting => Phase::Starting,
            Link::Live(_) => Phase::Live,
            Link::Down => Phase::Down,
        })
    }

    pub fn is_down(&self, terminal: &vte::Terminal) -> bool {
        self.phase(terminal.widget_name().as_str()) == Some(Phase::Down)
    }

    /// Ends the pane's session, if it has one.
    pub fn close(&self, name: &str) {
        if let Some(Link::Live(live)) = self.0.borrow_mut().remove(name) {
            let _ = live.commands.send(Command::Close);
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
    match ui.sessions.phase(terminal.widget_name().as_str()) {
        Some(Phase::Live) => crate::typing::typed(ui, terminal, text),
        Some(Phase::Down) if text.contains('\r') => reconnect(ui, terminal),
        _ => {}
    }
}

fn resized(ui: &Ui, terminal: &vte::Terminal, last: &Cell<(u32, u32)>) {
    let size = size_of(terminal);
    if size != last.get() {
        last.set(size);
        ui.sessions.resize(terminal, size);
    }
}

pub fn size_of(terminal: &vte::Terminal) -> (u32, u32) {
    let count = |n: i64| u32::try_from(n).unwrap_or(1).max(1);
    (count(terminal.column_count()), count(terminal.row_count()))
}

pub fn reconnect(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    if let Some(spec) = ui.spec_of(terminal) {
        terminal.feed(b"\r\n");
        connect(ui, terminal, &spec);
    }
}

fn connect(ui: &Rc<Ui>, terminal: &vte::Terminal, spec: &Spec) {
    ui.sessions.set(terminal, Link::Starting);
    let (weak, pane, spec) = (Rc::downgrade(ui), terminal.downgrade(), spec.clone());
    glib::spawn_future_local(async move {
        let (Some(ui), Some(terminal)) = (weak.upgrade(), pane.upgrade()) else { return };
        if let Err(problem) = start(&ui, &terminal, &spec).await {
            ended(&ui, &terminal, &problem);
        }
    });
}

/// Prepares the connection and starts its session, unless the pane closed meanwhile.
async fn start(ui: &Rc<Ui>, terminal: &vte::Terminal, spec: &Spec) -> Result<(), String> {
    let ready = connect_prep::prepare(ui, terminal.upcast_ref(), spec).await?;
    connect_prep::run_before(ui, &ready.spec, |line| terminal.feed(status_line(line).as_bytes())).await?;
    let (output, problem) = PaneOutput::new(ui, &ready)?;
    problem.inspect(|p| terminal.feed(status_line(p).as_bytes()));
    let (session, live, auto) = match session_start::start(ui, &ready.spec)? {
        Started::Session { session, files, auto } => (session, (files, None), auto),
        Started::Program(program) => {
            let running = local_pty::start(program, size_of(terminal)).await?;
            (running.session, (None, Some(running.pty)), false)
        }
    };
    if ui.sessions.phase(terminal.widget_name().as_str()) == Some(Phase::Starting) {
        follow(ui, terminal, (session, live), Following { ready, output, auto });
    }
    Ok(())
}

/// Registers a running session for the pane and follows its events.
pub fn follow(
    ui: &Rc<Ui>,
    terminal: &vte::Terminal,
    (session, (files, pty)): (Session, (Option<hostdeck_ssh::Link>, Option<vte::Pty>)),
    following: Following,
) {
    let size = size_of(terminal);
    let live = Live { commands: session.commands, files, pty };
    ui.sessions.set(terminal, Link::Live(live));
    ui.sessions.resize(terminal, size);
    pane_follow::start(ui, terminal, (session.events, following));
}

/// Shows why the session ended and leaves the pane waiting for Enter.
pub fn ended(ui: &Ui, terminal: &vte::Terminal, reason: &str) {
    ui.sessions.set(terminal, Link::Down);
    ui.files.pane_gone(terminal.widget_name().as_str());
    terminal.feed(ended_message(reason).as_bytes());
}

/// A dim progress line.
pub fn status_line(text: &str) -> String {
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
