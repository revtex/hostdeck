//! What menu items, buttons and keys do: open, duplicate, delete, quick connect, import, forget
//! saved passwords.

use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::model::Folder;
use hostdeck_core::naming;
use hostdeck_core::quick;
use hostdeck_core::ssh_plan;
use hostdeck_core::tree::FolderPath;
use hostdeck_import::ssh_config;

use crate::items::Item;
use crate::keyring;
use crate::state::{local_spec, spec_for};
use crate::tabs;
use crate::ui::Ui;

/// The folder imported SSH hosts go in.
const SSH_FOLDER: &str = "SSH config";

pub fn open_saved(ui: &Rc<Ui>, id: &str) {
    let spec = ui.state.borrow().spec(id);
    if let Some(spec) = spec {
        tabs::open(ui, &spec);
        remember(ui, id);
    }
}

/// Puts the connection first in Recently Used.
fn remember(ui: &Rc<Ui>, id: &str) {
    if !ui.state.borrow_mut().settings.remember(id) {
        return;
    }
    if let Err(e) = ui.state.borrow().save_settings() {
        ui.toast(&format!("Couldn't save: {e}"));
    }
    ui.sidebar.refresh(ui);
}

/// Adds the connection to Favourites, or takes it out.
pub fn toggle_favourite(ui: &Rc<Ui>, id: &str) {
    let toggled = ui.state.borrow_mut().tree.connection_mut(id).map(|c| c.favourite = !c.favourite);
    if toggled.is_some() {
        ui.tree_changed();
    }
}

pub fn open_local(ui: &Rc<Ui>) {
    tabs::open(ui, &local_spec());
}

/// The folder new things go in: the selected folder, or the selected connection's folder.
pub fn target_folder(ui: &Ui) -> FolderPath {
    match ui.sidebar.selected() {
        Some(Item::Folder(path)) => path,
        Some(Item::Connection(id)) => ui.state.borrow().folder_of(&id),
        None => FolderPath::new(),
    }
}

/// Opens what the quick-connect bar holds, or says why it can't.
pub fn quick_connect(ui: &Rc<Ui>) {
    match quick::parse(&ui.quick.text()) {
        Ok(connection) => {
            let spec = spec_for(&connection, &connection.settings);
            tabs::open(ui, &spec);
            ui.quick.set_text("");
        }
        Err(e) => ui.toast(&capitalised(&e.to_string())),
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A copy of a connection, beside it, with " (copy)" after its name.
pub fn duplicate(ui: &Rc<Ui>, id: &str) {
    let found = ui.state.borrow().tree.find(id).map(|(path, c)| (path, c.clone()));
    let Some((path, mut copy)) = found else { return };
    copy.id.clear();
    copy.name = format!("{} (copy)", copy.name);
    let added = ui.state.borrow_mut().tree.add_connection(&path, copy);
    match added {
        Ok(()) => ui.tree_changed(),
        Err(e) => ui.toast(&e.to_string()),
    }
}

/// Asks, then deletes a connection or a folder with everything in it.
pub fn delete(ui: &Rc<Ui>, item: Item) {
    if let Item::Folder(path) = &item
        && crate::shared::ask_stop(ui, path)
    {
        return;
    }
    let Some(question) = delete_question(ui, &item) else { return };
    let dialog = adw::AlertDialog::new(Some(&question.0), Some(&question.1));
    dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("delete"), move |_, _| {
        weak.upgrade().inspect(|ui| remove(ui, &item));
    });
    dialog.present(Some(&ui.window));
}

fn delete_question(ui: &Ui, item: &Item) -> Option<(String, String)> {
    let state = ui.state.borrow();
    match item {
        Item::Connection(id) => {
            let (_, c) = state.tree.find(id)?;
            Some((
                format!("Delete \u{201c}{}\u{201d}?", c.name),
                "Its settings are removed. Open tabs stay open.".into(),
            ))
        }
        Item::Folder(path) => {
            let folder = state.tree.folder(path)?;
            let count = count_connections(folder);
            let body =
                format!("The folder and the {count} connection(s) in it are removed. Open tabs stay open.");
            Some((format!("Delete \u{201c}{}\u{201d}?", folder.name), body))
        }
    }
}

fn count_connections(folder: &Folder) -> usize {
    folder.connections.len() + folder.folders.iter().map(count_connections).sum::<usize>()
}

fn remove(ui: &Rc<Ui>, item: &Item) {
    let mut state = ui.state.borrow_mut();
    let result = match item {
        Item::Connection(id) => state.tree.remove_connection(id).map(|_| ()),
        Item::Folder(path) => state.tree.remove_folder(path).map(|_| ()),
    };
    drop(state);
    match result {
        Ok(()) => ui.tree_changed(),
        Err(e) => ui.toast(&e.to_string()),
    }
}

/// Forgets what the keyring holds for a connection: its own password and its key's passphrase.
/// A credential profile's password stays; it is forgotten from the profile.
pub fn forget_secrets(ui: &Rc<Ui>, item: Item) {
    let Item::Connection(id) = item else { return };
    let state = ui.state.borrow();
    let Some(spec) = state.spec(&id) else { return };
    let key_file = state.ssh_plan(&spec).ok().and_then(|plan| plan.target.identity_file);
    drop(state);
    let mut keys = vec![ssh_plan::connection_secret(&id)];
    keys.extend(key_file.as_deref().map(ssh_plan::passphrase_secret));
    keyring::forget(ui, keys, format!("the saved passwords for {}", spec.title));
}

/// Adds the hosts in `~/.ssh/config` to the "SSH config" folder, skipping names already there.
pub fn import_ssh(ui: &Rc<Ui>) {
    let path = naming::home().join(".ssh").join("config");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => return ui.toast(&format!("Couldn't read {}: {e}", path.display())),
    };
    let imported = ssh_config::parse(&text);
    let added = add_imported(ui, imported.connections);
    let skipped = imported.skipped.len();
    let note = if skipped > 0 { format!(", {skipped} line(s) skipped") } else { String::new() };
    ui.toast(&format!("Imported {added} host(s) from ~/.ssh/config{note}"));
    ui.tree_changed();
}

fn add_imported(ui: &Ui, connections: Vec<hostdeck_core::model::Connection>) -> usize {
    let mut state = ui.state.borrow_mut();
    let folder = vec![SSH_FOLDER.to_string()];
    if state.tree.folder(&folder).is_none() {
        let _ = state.tree.add_folder(&[], SSH_FOLDER);
    }
    let existing: Vec<String> = state
        .tree
        .folder(&folder)
        .map(|f| f.connections.iter().map(|c| c.name.clone()).collect())
        .unwrap_or_default();
    let fresh: Vec<_> = connections.into_iter().filter(|c| !existing.contains(&c.name)).collect();
    let count = fresh.len();
    for connection in fresh {
        let _ = state.tree.add_connection(&folder, connection);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_start_with_a_capital() {
        assert_eq!(capitalised("type a host"), "Type a host");
        assert_eq!(capitalised(""), "");
    }

    #[test]
    fn counts_connections_all_the_way_down() {
        use hostdeck_core::model::{Connection, Protocol};
        let mut inner = Folder::new("b");
        inner.connections = vec![Connection::new("x", Protocol::Ssh)];
        let mut outer = Folder::new("a");
        outer.connections = vec![Connection::new("y", Protocol::Ssh)];
        outer.folders = vec![inner];
        assert_eq!(count_connections(&outer), 2);
    }
}
