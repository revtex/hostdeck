//! The keep-alive text: typed into a session that has printed nothing for a while, for servers
//! and firewalls that drop quiet connections. One check a second while the session is up.

use std::cell::Cell;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk::glib;
use gtk::prelude::*;
use hostdeck_core::automation;
use hostdeck_core::model::Settings;
use hostdeck_session::Command;

use crate::ui::Ui;

/// When the session last printed something. Held by the pane's follower: the checks stop once
/// it is dropped, when the session ends.
pub struct Quiet(Rc<Cell<Instant>>);

impl Quiet {
    pub fn heard(&self) {
        self.0.set(Instant::now());
    }
}

/// Starts the checks, if `settings` ask for a keep-alive.
pub fn start(ui: &Rc<Ui>, terminal: &vte::Terminal, settings: &Settings) -> Option<Quiet> {
    let text = settings.keep_alive_text.as_deref();
    let (keys, seconds) = automation::keep_alive(text, settings.keep_alive_seconds)?;
    let last = Rc::new(Cell::new(Instant::now()));
    let check = Check {
        ui: Rc::downgrade(ui),
        pane: terminal.widget_name().to_string(),
        last: Rc::downgrade(&last),
        keys: keys.into_bytes(),
        wait: Duration::from_secs(seconds.into()),
    };
    glib::timeout_add_seconds_local(1, move || check.tick());
    Some(Quiet(last))
}

struct Check {
    ui: Weak<Ui>,
    pane: String,
    last: Weak<Cell<Instant>>,
    keys: Vec<u8>,
    wait: Duration,
}

impl Check {
    fn tick(&self) -> glib::ControlFlow {
        let (Some(ui), Some(last)) = (self.ui.upgrade(), self.last.upgrade()) else {
            return glib::ControlFlow::Break;
        };
        if last.get().elapsed() >= self.wait {
            ui.sessions.send(&self.pane, Command::Input(self.keys.clone()));
            last.set(Instant::now());
        }
        glib::ControlFlow::Continue
    }
}
