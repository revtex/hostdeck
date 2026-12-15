//! Copy to Server (SSH Keys): asks which saved SSH connection's server gets a key, then logs
//! in as that connection does on its own session (questions answered as for tunnels) and adds
//! the key to the server's `authorized_keys` once.

use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::model::Protocol;
use hostdeck_session::Event;
use tokio::sync::mpsc;

use crate::key_actions::alert;
use crate::keyring::{self, Saved as Secret};
use crate::prompts::Asker;
use crate::ui::Ui;

/// Asks which saved SSH connection's server gets the key, then copies it there.
pub fn copy_to_server(ui: &Rc<Ui>, line: &str) {
    let targets = ssh_connections(ui);
    if targets.is_empty() {
        return ui.toast("Save an SSH connection first: the key is copied over its login");
    }
    let labels: Vec<&str> = targets.iter().map(|(_, label)| label.as_str()).collect();
    let choice = searchable_choice("Connection", &labels);
    let body = "Logs in as the connection does (it may ask for the password one last time) and adds the key to \
                ~/.ssh/authorized_keys there.";
    let dialog = alert(("Copy to Server", body), (&[choice.upcast_ref()], ("copy", "Copy")));
    let (weak, line) = (Rc::downgrade(ui), line.to_string());
    dialog.connect_response(Some("copy"), move |_, _| {
        let target = targets.get(choice.selected() as usize).cloned();
        if let (Some(ui), Some(target)) = (weak.upgrade(), target) {
            send(&ui, target, line.clone());
        }
    });
    dialog.present(Some(&ui.window));
}

/// A drop-down of `labels` that can be searched by typing, for long lists.
pub fn searchable_choice(title: &str, labels: &[&str]) -> adw::ComboRow {
    let text =
        gtk::PropertyExpression::new(gtk::StringObject::static_type(), None::<gtk::Expression>, "string");
    let choice = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(labels))
        .expression(&text)
        .enable_search(true)
        .build();
    crate::a11y::name_search(&choice, &format!("Search {}", title.to_lowercase()));
    choice
}

/// Every saved SSH connection: its id, and its folders and name.
fn ssh_connections(ui: &Ui) -> Vec<(String, String)> {
    let state = ui.state.borrow();
    let ssh = state.tree.connections().into_iter().filter(|(_, c)| c.protocol == Protocol::Ssh);
    ssh.map(|(path, c)| {
        (c.id.clone(), [path.join("/"), c.name.clone()].join("/").trim_start_matches('/').into())
    })
    .collect()
}

fn send(ui: &Rc<Ui>, (id, label): (String, String), line: String) {
    let plan = {
        let state = ui.state.borrow();
        let spec = state.spec(&id).ok_or_else(|| "the connection no longer exists".to_string());
        spec.and_then(|spec| state.ssh_plan(&spec))
    };
    match plan {
        Ok(plan) => {
            let session = hostdeck_ssh::start_copy_key(ui.background.handle(), (plan, line));
            ui.toast(&format!("Copying the key to {label}\u{2026}"));
            glib::spawn_future_local(follow(Rc::downgrade(ui), (label, session.events)));
        }
        Err(why) => ui.toast(&format!("Couldn\u{2019}t copy the key to {label}: {why}")),
    }
}

/// Answers the login's questions, then says how it went.
async fn follow(ui: Weak<Ui>, (label, mut events): (String, mpsc::UnboundedReceiver<Event>)) {
    let mut said = String::new();
    while let Some(event) = events.recv().await {
        let Some(ui) = ui.upgrade() else { return };
        match event {
            Event::Ask(question, reply) => {
                let parent = ui.window.clone().upcast();
                Asker { ui: ui.clone(), parent }.answer(question, reply).await;
            }
            Event::SaveSecret { key, label, secret } => {
                keyring::save(&ui, Secret { key, label, value: secret })
            }
            Event::Status(text) => said = text,
            Event::Closed(None) => return ui.toast(&format!("{label}: {said}")),
            Event::Closed(Some(why)) => {
                return ui.toast(&format!("Couldn\u{2019}t copy the key to {label}: {why}"));
            }
            Event::Connected | Event::Output(_) | Event::Handoff(_) | Event::Desktop(_) => {}
        }
    }
}
