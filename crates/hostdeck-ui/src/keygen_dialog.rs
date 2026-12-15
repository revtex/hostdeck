//! Generate SSH Key: the type, comment, passphrase and file of a new key, then its public key
//! to copy to servers.

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::keygen::{self, KeyKind};
use hostdeck_core::naming;
use hostdeck_ssh::NewKey;

use crate::ui::Ui;

/// The dialog's rows.
#[derive(Clone)]
struct Form {
    kind: adw::ComboRow,
    comment: adw::EntryRow,
    passphrase: adw::PasswordEntryRow,
    again: adw::PasswordEntryRow,
    file: adw::EntryRow,
}

pub fn show(ui: &Rc<Ui>) {
    show_then(ui, None);
}

/// The dialog; `done` runs once a key is made (the SSH Keys window refills its list).
pub fn show_then(ui: &Rc<Ui>, done: Option<Rc<dyn Fn()>>) {
    let form = Form::new();
    let dialog = adw::AlertDialog::builder()
        .heading("Generate SSH Key")
        .body("Leave the passphrase empty for a key that needs none.")
        .extra_child(&form.list())
        .build();
    dialog.add_responses(&[("cancel", "Cancel"), ("generate", "Generate")]);
    dialog.set_response_appearance("generate", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("generate"));
    dialog.set_close_response("cancel");
    form.watch(&dialog);
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("generate"), move |_, _| {
        weak.upgrade().inspect(|ui| start(ui, (&form, done.clone())));
    });
    dialog.present(Some(&ui.window));
}

impl Form {
    fn new() -> Form {
        let labels: Vec<&str> = KeyKind::ALL.iter().map(|k| k.label()).collect();
        let password = |title| adw::PasswordEntryRow::builder().title(title).activates_default(true).build();
        let form = Form {
            kind: adw::ComboRow::builder().title("Type").model(&gtk::StringList::new(&labels)).build(),
            comment: adw::EntryRow::builder().title("Comment").text(default_comment()).build(),
            passphrase: password("Passphrase"),
            again: password("Passphrase Again"),
            file: adw::EntryRow::builder().title("Save As").build(),
        };
        form.file.set_text(&default_file(form.chosen()).to_string_lossy());
        form
    }

    fn list(&self) -> gtk::ListBox {
        let list = gtk::ListBox::builder()
            .css_classes(["boxed-list"])
            .selection_mode(gtk::SelectionMode::None)
            .build();
        let rows: [&gtk::Widget; 5] = [
            self.kind.upcast_ref(),
            self.comment.upcast_ref(),
            self.passphrase.upcast_ref(),
            self.again.upcast_ref(),
            self.file.upcast_ref(),
        ];
        rows.into_iter().for_each(|row| list.append(row));
        list
    }

    fn chosen(&self) -> KeyKind {
        KeyKind::ALL.get(self.kind.selected() as usize).copied().unwrap_or(KeyKind::Ed25519)
    }

    /// Keeps Generate off while the passphrases differ or no file is named, and moves the
    /// file to the new type's usual name when the type changes.
    fn watch(&self, dialog: &adw::AlertDialog) {
        let (form, shown) = (self.clone(), dialog.clone());
        let check = move || {
            let differ = keygen::passphrase(&form.passphrase.text(), &form.again.text()).is_err();
            mark(&form.again, differ);
            shown.set_response_enabled("generate", !differ && !form.file.text().trim().is_empty());
        };
        let check = Rc::new(check);
        for row in [&self.passphrase, &self.again] {
            let check = check.clone();
            row.connect_changed(move |_| check());
        }
        self.file.connect_changed(move |_| check());
        let form = self.clone();
        self.kind.connect_selected_notify(move |_| {
            form.file.set_text(&default_file(form.chosen()).to_string_lossy());
        });
    }

    fn key(&self) -> NewKey {
        NewKey {
            kind: self.chosen(),
            comment: self.comment.text().trim().to_string(),
            passphrase: Some(self.passphrase.text().to_string()).filter(|p| !p.is_empty()),
            path: naming::expand_home(self.file.text().trim()),
        }
    }
}

fn mark(row: &adw::PasswordEntryRow, wrong: bool) {
    if wrong {
        row.add_css_class("error");
    } else {
        row.remove_css_class("error");
    }
}

fn default_comment() -> String {
    format!("{}@{}", glib::user_name().to_string_lossy(), glib::host_name())
}

fn default_file(kind: KeyKind) -> PathBuf {
    keygen::free_path(&naming::ssh_dir(), kind, |p| p.exists())
}

/// Makes the key off the window's thread (RSA takes a few seconds), then shows it.
fn start(ui: &Rc<Ui>, (form, done): (&Form, Option<Rc<dyn Fn()>>)) {
    let key = form.key();
    if key.kind == KeyKind::Rsa4096 {
        ui.toast("Making the RSA key; this takes a few seconds\u{2026}");
    }
    let ui = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some(background) = ui.upgrade().map(|ui| ui.background.clone()) else { return };
        let job = async move { tokio::task::spawn_blocking(move || made(&key)).await };
        let result = background.run(job).await.and_then(Result::ok);
        let Some(ui) = ui.upgrade() else { return };
        match result.unwrap_or_else(|| Err("Making the key stopped unexpectedly.".into())) {
            Ok((path, line)) => {
                show_public(&ui, &path, &line);
                done.inspect(|done| done());
            }
            Err(e) => ui.toast(&e),
        }
    });
}

fn made(key: &NewKey) -> Result<(PathBuf, String), String> {
    hostdeck_ssh::generate_key(key).map(|line| (key.path.clone(), line))
}

/// The new key's public line, to copy into a server's `~/.ssh/authorized_keys`.
fn show_public(ui: &Ui, path: &std::path::Path, line: &str) {
    let body = format!(
        "Saved as {}. Add this line to ~/.ssh/authorized_keys on the servers it is for:",
        path.display()
    );
    let text =
        gtk::Label::builder().label(line).selectable(true).wrap(true).css_classes(["monospace"]).build();
    let dialog = adw::AlertDialog::builder().heading("New Key Made").body(body).extra_child(&text).build();
    dialog.add_responses(&[("close", "Close"), ("copy", "Copy Public Key")]);
    dialog.set_response_appearance("copy", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("close");
    let line = line.to_string();
    dialog.connect_response(Some("copy"), move |dialog, _| dialog.clipboard().set_text(&line));
    dialog.present(Some(&ui.window));
}
