//! What the SSH Keys window's buttons do: generate, import or convert a key (a PuTTY key
//! becomes an OpenSSH copy with the same passphrase), copy a public key, copy it to a saved
//! connection's server, and point connections at a key. Each refills the window when done.

use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::key_files::{converted_name, free_name};
use hostdeck_core::model::Protocol;
use hostdeck_core::naming;
use hostdeck_session::Event;
use tokio::sync::mpsc;

use crate::key_manager::short;
use crate::keyring::{self, Saved as Secret};
use crate::prompts::Asker;
use crate::ui::Ui;

pub fn generate(ui: &Rc<Ui>, done: Rc<dyn Fn()>) {
    crate::keygen_dialog::show_then(ui, Some(done));
}

/// Asks for a key file anywhere, then brings it into the SSH folder.
pub fn import(ui: &Rc<Ui>, done: Rc<dyn Fn()>) {
    let dialog = gtk::FileDialog::builder().title("Import a Key File").modal(true).build();
    dialog.set_initial_folder(Some(&gtk::gio::File::for_path(naming::home())));
    let (weak, window) = (Rc::downgrade(ui), ui.window.clone());
    glib::spawn_future_local(async move {
        let Ok(chosen) = dialog.open_future(Some(&window)).await else { return };
        let (Some(ui), Some(path)) = (weak.upgrade(), chosen.path()) else { return };
        bring_in(&ui, &path, done);
    });
}

/// Saves a copy of the key `from` in the SSH folder under a free name; a PuTTY key is
/// converted, after asking for its passphrase if it has one.
pub fn bring_in(ui: &Rc<Ui>, from: &Path, done: Rc<dyn Fn()>) {
    let key = match hostdeck_ssh::read_key(from) {
        Ok(key) => key,
        Err(why) => return ui.toast(&format!("Couldn\u{2019}t import {}: {why}", from.display())),
    };
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = if key.putty { converted_name(&name) } else { name };
    let to = free_path(&name);
    match key.putty && key.encrypted {
        true => ask_passphrase(ui, (from.to_path_buf(), to), done),
        false => save(ui, (from.to_path_buf(), to, None), done),
    }
}

/// `name` in the SSH folder, or `name-2` and so on when it or its `.pub` is taken.
fn free_path(name: &str) -> PathBuf {
    let dir = naming::ssh_dir();
    let taken = |n: &str| dir.join(n).exists() || dir.join(format!("{n}.pub")).exists();
    dir.join(free_name(name, taken))
}

fn ask_passphrase(ui: &Rc<Ui>, (from, to): (PathBuf, PathBuf), done: Rc<dyn Fn()>) {
    let entry = adw::PasswordEntryRow::builder().title("Passphrase").activates_default(true).build();
    let heading = format!("Passphrase for {}", from.file_name().unwrap_or_default().to_string_lossy());
    let body = format!("The OpenSSH copy, {}, keeps the same passphrase.", short(&to));
    let dialog = alert((&heading, &body), (entry.upcast_ref(), ("convert", "Convert")));
    let (weak, focus) = (Rc::downgrade(ui), entry.clone());
    dialog.connect_response(Some("convert"), move |_, _| {
        let passphrase = Some(entry.text().to_string());
        weak.upgrade().inspect(|ui| save(ui, (from.clone(), to.clone(), passphrase), done.clone()));
    });
    dialog.present(Some(&ui.window));
    dialog.set_focus(Some(&focus));
}

/// Writes the key off the window's thread (a passphrase takes a moment), then says where.
fn save(ui: &Rc<Ui>, (from, to, passphrase): (PathBuf, PathBuf, Option<String>), done: Rc<dyn Fn()>) {
    let (weak, background) = (Rc::downgrade(ui), ui.background.clone());
    glib::spawn_future_local(async move {
        let target = to.clone();
        let job = move || hostdeck_ssh::import_key((&from, &target), passphrase.as_deref());
        let result =
            background.run(async move { tokio::task::spawn_blocking(job).await }).await.and_then(Result::ok);
        let Some(ui) = weak.upgrade() else { return };
        match result.unwrap_or_else(|| Err("Importing the key stopped unexpectedly".into())) {
            Ok(_) => ui.toast(&format!("Saved as {}", short(&to))),
            Err(why) => ui.toast(&why),
        }
        done();
    });
}

pub fn copy_public(ui: &Rc<Ui>, line: &str) {
    ui.window.clipboard().set_text(line);
    ui.toast("Public key copied");
}

/// Points the settings that name the missing key file `old` at `new`.
pub fn repoint(ui: &Rc<Ui>, (old, new): (&str, &str), done: Rc<dyn Fn()>) {
    let changed = hostdeck_core::key_files::repoint(&mut ui.state.borrow_mut().tree.root, (old, new));
    ui.tree_changed();
    let name = hostdeck_core::key_files::file_name(new);
    ui.toast(&format!("Now using {name} in {changed} place{}", if changed == 1 { "" } else { "s" }));
    done();
}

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
    let dialog = alert(("Copy to Server", body), (choice.upcast_ref(), ("copy", "Copy")));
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
fn searchable_choice(title: &str, labels: &[&str]) -> adw::ComboRow {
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

/// A question with one row in it, Cancel, and the `(id, label)` answer as the default.
fn alert(
    (heading, body): (&str, &str),
    (row, (id, label)): (&gtk::Widget, (&str, &str)),
) -> adw::AlertDialog {
    let list =
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    list.append(row);
    let dialog = adw::AlertDialog::builder().heading(heading).body(body).extra_child(&list).build();
    dialog.add_responses(&[("cancel", "Cancel"), (id, label)]);
    dialog.set_response_appearance(id, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(id));
    dialog.set_close_response("cancel");
    dialog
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
