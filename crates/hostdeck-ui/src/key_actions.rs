//! What the SSH Keys window's buttons do: generate, import or convert a key (a PuTTY key
//! becomes an OpenSSH copy with the same passphrase), copy a public key, point connections at
//! a key, show it in Files. Each refills the window when done. Changing a passphrase and
//! moving a key to the Trash are in `key_edit`; Copy to Server is in `key_copy`.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::key_files::{converted_name, free_name};
use hostdeck_core::{key_usage, naming};

use crate::key_manager::short;
use crate::ui::Ui;

pub use crate::key_edit::{change_passphrase, trash};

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
        bring_in(&ui, &path, Rc::new(move |_: &Path| done()));
    });
}

/// Saves a copy of the key `from` in the SSH folder under a free name; a PuTTY key is
/// converted, after asking for its passphrase if it has one. `done` gets the new file.
pub fn bring_in(ui: &Rc<Ui>, from: &Path, done: Rc<dyn Fn(&Path)>) {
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

fn ask_passphrase(ui: &Rc<Ui>, (from, to): (PathBuf, PathBuf), done: Rc<dyn Fn(&Path)>) {
    let entry = adw::PasswordEntryRow::builder().title("Passphrase").activates_default(true).build();
    let heading = format!("Passphrase for {}", from.file_name().unwrap_or_default().to_string_lossy());
    let body = format!("The OpenSSH copy, {}, keeps the same passphrase.", short(&to));
    let dialog = alert((&heading, &body), (&[entry.upcast_ref()], ("convert", "Convert")));
    let (weak, focus) = (Rc::downgrade(ui), entry.clone());
    dialog.connect_response(Some("convert"), move |_, _| {
        let passphrase = Some(entry.text().to_string());
        weak.upgrade().inspect(|ui| save(ui, (from.clone(), to.clone(), passphrase), done.clone()));
    });
    dialog.present(Some(&ui.window));
    dialog.set_focus(Some(&focus));
}

/// Writes the key off the window's thread (a passphrase takes a moment), then says where.
fn save(ui: &Rc<Ui>, (from, to, passphrase): (PathBuf, PathBuf, Option<String>), done: Rc<dyn Fn(&Path)>) {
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
        done(&to);
    });
}

pub fn copy_public(ui: &Rc<Ui>, line: &str) {
    ui.window.clipboard().set_text(line);
    ui.toast("Public key copied");
}

/// Points the connections, folders and credential profiles that name the key file `old`
/// (expanded) at `new`.
pub fn repoint(ui: &Rc<Ui>, (old, new): (&str, &str), done: Rc<dyn Fn()>) {
    let expand = |path: &str| naming::expand_home(path).to_string_lossy().into_owned();
    let changed = {
        let state = &mut *ui.state.borrow_mut();
        key_usage::repoint((&mut state.tree.root, &mut state.profiles), (old, new), &expand)
    };
    ui.tree_changed();
    if let Err(why) = ui.state.borrow().save_profiles() {
        ui.toast(&format!("Couldn\u{2019}t save the credential profiles: {why}"));
    }
    let name = hostdeck_core::key_files::file_name(new);
    ui.toast(&format!("Now using {name} in {changed} place{}", if changed == 1 { "" } else { "s" }));
    done();
}

/// Asks for a key file to use instead of the missing `old`, then uses it.
pub fn choose_for(ui: &Rc<Ui>, old: &str, done: Rc<dyn Fn()>) {
    let dialog = gtk::FileDialog::builder().title("Choose a Key File").modal(true).build();
    dialog.set_initial_folder(Some(&gio::File::for_path(naming::ssh_dir())));
    let (weak, window, old) = (Rc::downgrade(ui), ui.window.clone(), old.to_string());
    glib::spawn_future_local(async move {
        let Ok(chosen) = dialog.open_future(Some(&window)).await else { return };
        let (Some(ui), Some(path)) = (weak.upgrade(), chosen.path()) else { return };
        repoint(&ui, (&old, &short(&path)), done);
    });
}

/// Opens the folder that holds `path` in the file manager.
pub fn show_in_files(ui: &Rc<Ui>, path: &Path) {
    let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
    let weak = Rc::downgrade(ui);
    launcher.open_containing_folder(Some(&ui.window), None::<&gio::Cancellable>, move |result| {
        if let (Err(why), Some(ui)) = (result, weak.upgrade()) {
            ui.toast(&format!("Couldn\u{2019}t show the key in Files: {}", why.message()));
        }
    });
}

/// A question with `rows` in it, Cancel, and the `(id, label)` answer as the default.
pub fn alert(
    (heading, body): (&str, &str),
    (rows, (id, label)): (&[&gtk::Widget], (&str, &str)),
) -> adw::AlertDialog {
    let list =
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    rows.iter().for_each(|row| list.append(*row));
    let dialog = adw::AlertDialog::builder().heading(heading).body(body).extra_child(&list).build();
    dialog.add_responses(&[("cancel", "Cancel"), (id, label)]);
    dialog.set_response_appearance(id, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(id));
    dialog.set_close_response("cancel");
    dialog
}
