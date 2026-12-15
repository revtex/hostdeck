//! Running saved tunnels: each on its own SSH connection, started and stopped from the tunnel
//! manager. Questions (host keys, passwords) are asked over the main window. Why a tunnel last
//! stopped by itself is kept to show in the manager.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;
use hostdeck_core::tunnel::Saved;
use hostdeck_session::{Command, Event};
use hostdeck_ssh::Forward;
use tokio::sync::mpsc;

use crate::keyring::{self, Saved as Secret};
use crate::prompts::Asker;
use crate::ui::Ui;

/// Where a tunnel stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Stopped,
    Starting,
    Running,
    /// It stopped by itself, for this reason.
    Failed(String),
}

impl Status {
    pub fn text(&self) -> String {
        match self {
            Status::Stopped => "Stopped".into(),
            Status::Starting => "Connecting\u{2026}".into(),
            Status::Running => "Running".into(),
            Status::Failed(why) => format!("Stopped: {why}"),
        }
    }

    /// Whether its switch is on.
    pub fn is_on(&self) -> bool {
        matches!(self, Status::Starting | Status::Running)
    }
}

/// The running tunnels by id, and what to redraw when one changes.
#[derive(Default)]
pub struct Tunnels {
    running: RefCell<HashMap<String, (mpsc::UnboundedSender<Command>, bool)>>,
    failed: RefCell<HashMap<String, String>>,
    redraw: RefCell<Option<Rc<dyn Fn()>>>,
}

impl Tunnels {
    pub fn status(&self, id: &str) -> Status {
        match (self.running.borrow().get(id), self.failed.borrow().get(id)) {
            (Some((_, true)), _) => Status::Running,
            (Some((_, false)), _) => Status::Starting,
            (None, Some(why)) => Status::Failed(why.clone()),
            (None, None) => Status::Stopped,
        }
    }

    /// What to call when a tunnel's status changes (the open manager); `None` when it closes.
    pub fn on_change(&self, redraw: Option<Rc<dyn Fn()>>) {
        self.redraw.replace(redraw);
    }

    /// Redraws the open manager.
    pub fn changed(&self) {
        let redraw = self.redraw.borrow().clone();
        redraw.inspect(|redraw| redraw());
    }

    /// Stops the tunnel; it reports back when it has.
    pub fn stop(&self, id: &str) {
        if let Some((commands, _)) = self.running.borrow().get(id) {
            let _ = commands.send(Command::Close);
        }
    }

    fn ended(&self, ui: &Ui, (id, reason): (&str, Option<String>)) {
        self.running.borrow_mut().remove(id);
        if let Some(why) = reason {
            ui.toast(&format!("A tunnel stopped: {why}"));
            self.failed.borrow_mut().insert(id.to_string(), why);
        }
        self.changed();
    }
}

/// Starts a saved tunnel over its connection.
pub fn start(ui: &Rc<Ui>, saved: &Saved) {
    let id = saved.tunnel.id.clone();
    let tunnels = &ui.tunnels;
    tunnels.failed.borrow_mut().remove(&id);
    let plan = {
        let state = ui.state.borrow();
        let spec = state.spec(&saved.owner).ok_or_else(|| "its connection no longer exists".to_string());
        spec.and_then(|spec| state.ssh_plan(&spec))
    };
    match plan {
        Ok(plan) => {
            let session = hostdeck_ssh::start_tunnel(
                ui.background.handle(),
                Forward { plan, tunnel: saved.tunnel.clone() },
            );
            tunnels.running.borrow_mut().insert(id.clone(), (session.commands, false));
            glib::spawn_future_local(follow(Rc::downgrade(ui), (id, session.events)));
        }
        Err(why) => {
            tunnels.failed.borrow_mut().insert(id, why);
        }
    }
    tunnels.changed();
}

async fn follow(ui: Weak<Ui>, (id, mut events): (String, mpsc::UnboundedReceiver<Event>)) {
    while let Some(event) = events.recv().await {
        let Some(ui) = ui.upgrade() else { return };
        match event {
            Event::Connected => up(&ui, &id),
            Event::Ask(question, reply) => {
                let parent = ui.window.clone().upcast();
                Asker { ui: ui.clone(), parent }.answer(question, reply).await;
            }
            Event::SaveSecret { key, label, secret } => {
                keyring::save(&ui, Secret { key, label, value: secret })
            }
            Event::Closed(reason) => return ui.tunnels.ended(&ui, (&id, reason)),
            Event::Status(_) | Event::Output(_) | Event::Handoff(_) | Event::Desktop(_) => {}
        }
    }
}

fn up(ui: &Ui, id: &str) {
    if let Some(running) = ui.tunnels.running.borrow_mut().get_mut(id) {
        running.1 = true;
    }
    ui.tunnels.changed();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_read_well() {
        assert_eq!(Status::Failed("no route".into()).text(), "Stopped: no route");
        assert!(Status::Starting.is_on() && !Status::Failed(String::new()).is_on());
    }
}
