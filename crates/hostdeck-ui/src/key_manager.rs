//! SSH Keys (main menu): the private keys in the SSH folder with their type, fingerprint and
//! comment, each with Copy Public Key, Copy to Server and (for PuTTY keys) Convert; Generate
//! and Import above them; and the key files connections name that aren't on this computer
//! (imported PuTTY and MobaXterm sessions), each pointed at a matching key in one click.

use std::path::Path;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use hostdeck_core::key_files::{self, file_name, names_key};
use hostdeck_core::naming;
use hostdeck_ssh::KeyFile;

use crate::key_actions;
use crate::ui::Ui;

/// The open window's lists, refilled after every change.
pub struct KeyManager {
    keys: gtk::ListBox,
    missing: gtk::ListBox,
    missing_group: adw::PreferencesGroup,
}

pub fn show(ui: &Rc<Ui>) {
    let (page, manager) = build(ui);
    let dialog = adw::PreferencesDialog::builder().title("SSH Keys").search_enabled(false).build();
    dialog.add(&page);
    fill(ui, &manager);
    // The buttons reach the lists weakly; the open dialog keeps them.
    dialog.connect_closed(move |_| {
        let _ = &manager;
    });
    dialog.present(Some(&ui.window));
}

fn build(ui: &Rc<Ui>) -> (adw::PreferencesPage, Rc<KeyManager>) {
    let list = || {
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build()
    };
    let manager = Rc::new(KeyManager {
        keys: list(),
        missing: list(),
        missing_group: crate::form::titled(
            "Key Files Not on This Computer",
            "Connections and folders name these key files, but they aren\u{2019}t here (often Windows paths from \
             imported sessions). Import the key, then use it for them.",
        ),
    });
    let keys_group = crate::form::titled("Keys", &keys_note());
    keys_group.set_header_suffix(Some(&header_buttons(ui, &manager)));
    keys_group.add(&manager.keys);
    manager.missing_group.add(&manager.missing);
    let page = adw::PreferencesPage::new();
    page.add(&keys_group);
    page.add(&manager.missing_group);
    (page, manager)
}

fn keys_note() -> String {
    format!(
        "Private keys in {}. Copy to Server adds a key to a saved connection\u{2019}s server, so it logs in with \
         the key from then on.",
        short(&naming::ssh_dir())
    )
}

/// Generate and Import, above the key list.
fn header_buttons(ui: &Rc<Ui>, manager: &Rc<KeyManager>) -> gtk::Box {
    let buttons = gtk::Box::builder().spacing(6).build();
    let actions: [(&str, Action); 2] =
        [("Generate\u{2026}", key_actions::generate), ("Import\u{2026}", key_actions::import)];
    for (label, run) in actions {
        let button =
            gtk::Button::builder().label(label).css_classes(["flat"]).valign(gtk::Align::Center).build();
        let manager = Rc::downgrade(manager);
        on_click(ui, &button, move |ui| run(ui, refill(ui, &manager)));
        buttons.append(&button);
    }
    buttons
}

/// Something the window does, then refills its lists through the callback.
pub type Action = fn(&Rc<Ui>, Rc<dyn Fn()>);

/// Runs `run` when `button` is clicked, while the window is still there.
fn on_click(ui: &Rc<Ui>, button: &gtk::Button, run: impl Fn(&Rc<Ui>) + 'static) {
    let ui = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        ui.upgrade().inspect(|ui| run(ui));
    });
}

/// Fills both lists from the SSH folder and the connections.
pub fn fill(ui: &Rc<Ui>, manager: &Rc<KeyManager>) {
    let keys = hostdeck_ssh::list_keys(&naming::ssh_dir());
    manager.keys.remove_all();
    if keys.is_empty() {
        manager
            .keys
            .append(&placeholder("No keys yet: generate one, or import one from PuTTY or another computer"));
    }
    keys.iter().for_each(|key| manager.keys.append(&key_row(ui, manager, key)));
    fill_missing(ui, manager, &keys);
}

fn placeholder(text: &str) -> adw::ActionRow {
    adw::ActionRow::builder().title(text).use_markup(false).css_classes(["dim-label"]).build()
}

fn key_row(ui: &Rc<Ui>, manager: &Rc<KeyManager>, key: &KeyFile) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(key.path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())
        .subtitle(describe(key))
        .subtitle_lines(2)
        .use_markup(false)
        .build();
    let line = key.public_line.clone();
    let copy = move |ui: &Rc<Ui>| key_actions::copy_public(ui, &line);
    row.add_suffix(&button(ui, ("edit-copy-symbolic", "Copy Public Key"), copy));
    let line = key.public_line.clone();
    let send = move |ui: &Rc<Ui>| key_actions::copy_to_server(ui, &line);
    row.add_suffix(&button(ui, ("network-server-symbolic", "Copy to Server\u{2026}"), send));
    if key.putty {
        let (path, manager) = (key.path.clone(), Rc::downgrade(manager));
        let convert = move |ui: &Rc<Ui>| key_actions::bring_in(ui, &path, refill(ui, &manager));
        row.add_suffix(&button(
            ui,
            ("document-save-as-symbolic", "Convert to OpenSSH Format\u{2026}"),
            convert,
        ));
    }
    row
}

/// "Ed25519 · needs a passphrase · PuTTY format · me@host", then the fingerprint.
fn describe(key: &KeyFile) -> String {
    let mut parts = vec![key.kind.clone()];
    key.encrypted.then(|| parts.push("needs a passphrase".into()));
    key.putty.then(|| parts.push("PuTTY format".into()));
    (!key.comment.is_empty()).then(|| parts.push(key.comment.clone()));
    format!("{}\n{}", parts.join(" \u{b7} "), key.fingerprint)
}

fn refill(ui: &Rc<Ui>, manager: &Weak<KeyManager>) -> Rc<dyn Fn()> {
    let (ui, manager) = (Rc::downgrade(ui), manager.clone());
    Rc::new(move || {
        if let (Some(ui), Some(manager)) = (ui.upgrade(), manager.upgrade()) {
            fill(&ui, &manager);
        }
    })
}

/// A flat icon button whose tooltip is also its name for screen readers.
fn button(ui: &Rc<Ui>, (icon, tooltip): (&str, &str), run: impl Fn(&Rc<Ui>) + 'static) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .build();
    on_click(ui, &button, run);
    button
}

fn fill_missing(ui: &Rc<Ui>, manager: &Rc<KeyManager>, keys: &[KeyFile]) {
    let missing = {
        let state = ui.state.borrow();
        key_files::missing_keys(&state.tree.root, &|path| naming::expand_home(path).exists())
    };
    manager.missing.remove_all();
    manager.missing_group.set_visible(!missing.is_empty());
    for (path, count) in missing {
        manager.missing.append(&missing_row((ui, manager), (&path, count), keys));
    }
}

fn missing_row(
    (ui, manager): (&Rc<Ui>, &Rc<KeyManager>),
    (path, count): (&str, usize),
    keys: &[KeyFile],
) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(path).use_markup(false).build();
    let named = if count == 1 { "Named once".to_string() } else { format!("Named {count} times") };
    let Some(key) = matching(path, keys) else {
        row.set_subtitle(&format!("{named} \u{b7} import a key file by this name to use it"));
        return row;
    };
    let new = short(&key.path);
    row.set_subtitle(&format!("{named} \u{b7} {new} matches"));
    let use_button =
        gtk::Button::builder().label("Use").css_classes(["flat"]).valign(gtk::Align::Center).build();
    use_button.update_property(&[gtk::accessible::Property::Label(&format!("Use {new} instead of {path}"))]);
    let (old, manager) = (path.to_string(), Rc::downgrade(manager));
    on_click(ui, &use_button, move |ui| key_actions::repoint(ui, (&old, &new), refill(ui, &manager)));
    row.add_suffix(&use_button);
    row
}

/// The local key a missing key file most likely is: one in OpenSSH's format first.
fn matching<'a>(path: &str, keys: &'a [KeyFile]) -> Option<&'a KeyFile> {
    let named = |key: &&KeyFile| names_key(path, &key.path.file_name().unwrap_or_default().to_string_lossy());
    let mut candidates: Vec<&KeyFile> = keys.iter().filter(named).collect();
    candidates.sort_by_key(|key| key.putty);
    candidates.first().copied().filter(|_| !file_name(path).is_empty())
}

/// `path` with the home folder written `~`, as connection settings keep it.
pub fn short(path: &Path) -> String {
    match path.strip_prefix(naming::home()) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}
