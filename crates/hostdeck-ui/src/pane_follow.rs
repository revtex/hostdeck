//! Carries a session's events to its pane: output through the pipeline (with expect replies
//! typed back), questions as dialogs, a macro once it is up, Mosh's hand-over to its client, and
//! the end. When it ends, for whatever reason, the session log is closed and the connection's
//! command for after runs.

use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;
use hostdeck_session::{Command, Event, Handoff};
use tokio::sync::mpsc;
use vte::prelude::*;

use crate::connect_prep::{self, Ready};
use crate::keep_alive::Quiet;
use crate::keyring::{self, Saved};
use crate::local_pty::{self, Program};
use crate::pane_output::PaneOutput;
use crate::prompts::Asker;
use crate::session_pane::{self, Phase};
use crate::ui::Ui;

/// Seconds before an automatic reconnect.
const RECONNECT_DELAY: u32 = 5;

/// What a pane follows its session with.
pub struct Following {
    pub ready: Ready,
    pub output: PaneOutput,
    /// Reconnect by itself after a drop.
    pub auto: bool,
}

struct Follower {
    ui: Weak<Ui>,
    terminal: glib::WeakRef<vte::Terminal>,
    following: Following,
    /// The session got as far as a shell.
    connected: bool,
    /// When it last printed, for the keep-alive text (if the connection has one).
    quiet: Option<Quiet>,
}

enum Flow {
    Next,
    Switch(mpsc::UnboundedReceiver<Event>),
    Stop,
}

/// Follows `events` until the session ends.
pub fn start(
    ui: &Rc<Ui>,
    terminal: &vte::Terminal,
    (events, following): (mpsc::UnboundedReceiver<Event>, Following),
) {
    let follower = Follower {
        ui: Rc::downgrade(ui),
        terminal: terminal.downgrade(),
        following,
        connected: false,
        quiet: None,
    };
    glib::spawn_future_local(follower.follow(events));
}

impl Follower {
    async fn follow(mut self, mut events: mpsc::UnboundedReceiver<Event>) {
        while let Some(event) = events.recv().await {
            match self.handle(event).await {
                Flow::Next => {}
                Flow::Switch(next) => events = next,
                Flow::Stop => return,
            }
        }
    }

    async fn handle(&mut self, event: Event) -> Flow {
        let (Some(ui), Some(terminal)) = (self.ui.upgrade(), self.terminal.upgrade()) else {
            return Flow::Stop;
        };
        match event {
            Event::Status(text) => terminal.feed(session_pane::status_line(&text).as_bytes()),
            Event::Connected => self.connected(&ui, &terminal),
            Event::Output(bytes) => self.output(&ui, &terminal, &bytes),
            Event::Ask(question, reply) => {
                Asker { parent: terminal.upcast(), ui }.answer(question, reply).await
            }
            Event::SaveSecret { key, label, secret } => {
                keyring::save(&ui, Saved { key, label, value: secret })
            }
            Event::Handoff(handoff) => return self.hand_off(&ui, &terminal, handoff).await,
            Event::Closed(reason) => {
                self.closed(&ui, &terminal, reason);
                return Flow::Stop;
            }
            Event::Desktop(_) => {}
        }
        Flow::Next
    }

    fn connected(&mut self, ui: &Rc<Ui>, terminal: &vte::Terminal) {
        self.connected = true;
        self.quiet = crate::keep_alive::start(ui, terminal, &self.following.ready.spec.settings);
        crate::files_follow::pane_connected(ui, terminal);
        if let Some(id) = self.following.ready.spec.settings.macro_on_connect.as_deref() {
            crate::macros::play_by_id(ui, terminal, id);
        }
    }

    fn output(&mut self, ui: &Ui, terminal: &vte::Terminal, bytes: &[u8]) {
        self.quiet.as_ref().inspect(|quiet| quiet.heard());
        let (shown, replies) = self.following.output.take(bytes);
        terminal.feed(&shown);
        for reply in replies {
            ui.sessions.send(terminal.widget_name().as_str(), Command::Input(reply.into_bytes()));
        }
    }

    /// Runs Mosh's client in the pane, and follows it from here on.
    async fn hand_off(&mut self, ui: &Rc<Ui>, terminal: &vte::Terminal, handoff: Handoff) -> Flow {
        let program = Program {
            argv: handoff.argv,
            env: handoff.env,
            dir: crate::session_start::helper_dir(),
            reported_as: Some(self.following.ready.spec.protocol.label().to_string()),
        };
        match local_pty::start(program, session_pane::size_of(terminal)).await {
            Ok(running) if ui.sessions.phase(terminal.widget_name().as_str()) == Some(Phase::Live) => {
                let link = session_pane::Live {
                    commands: running.session.commands,
                    files: None,
                    pty: Some(running.pty),
                };
                ui.sessions.set(terminal, session_pane::Link::Live(link));
                Flow::Switch(running.session.events)
            }
            Ok(_) => Flow::Stop,
            Err(problem) => {
                session_pane::ended(ui, terminal, &problem);
                Flow::Stop
            }
        }
    }

    fn closed(&self, ui: &Rc<Ui>, terminal: &vte::Terminal, reason: Option<String>) {
        let Some(reason) = reason else { return ui.close_pane(terminal) };
        session_pane::ended(ui, terminal, &reason);
        if self.following.auto && self.connected {
            terminal.feed(format!("Reconnecting in {RECONNECT_DELAY} seconds\u{2026}\r\n").as_bytes());
            let (ui, terminal) = (self.ui.clone(), self.terminal.clone());
            glib::timeout_add_seconds_local_once(RECONNECT_DELAY, move || {
                if let (Some(ui), Some(terminal)) = (ui.upgrade(), terminal.upgrade())
                    && ui.sessions.is_down(&terminal)
                {
                    session_pane::reconnect(&ui, &terminal);
                }
            });
        }
    }
}

impl Drop for Follower {
    /// The session is over: the log is finished and the command for after runs.
    fn drop(&mut self) {
        self.following.output.finish();
        connect_prep::run_after(&self.following.ready.spec);
    }
}
