//! Changing a key's passphrase (setting, changing or removing it, off the window's thread)
//! and moving a key and its `.pub` to the Trash, each after asking.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::keygen::public_path;
use hostdeck_core::ssh_plan::passphrase_secret;

use crate::key_actions::alert;
use crate::ui::Ui;

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn password(title: &str) -> adw::PasswordEntryRow {
    adw::PasswordEntryRow::builder().title(title).activates_default(true).build()
}

/// Asks for the current passphrase (when there is one) and the new one twice, then changes it.
pub fn change_passphrase(ui: &Rc<Ui>, (path, encrypted): (&PathBuf, bool), done: Rc<dyn Fn()>) {
    let (current, new, again) =
        (password("Current Passphrase"), password("New Passphrase"), password("New Passphrase Again"));
    let mut rows: Vec<&gtk::Widget> = vec![new.upcast_ref(), again.upcast_ref()];
    encrypted.then(|| rows.insert(0, current.upcast_ref()));
    let heading = format!("Passphrase for {}", name_of(path));
    let body =
        "Leave the new passphrase empty to remove it; then anyone who copies the file can use the key.";
    let dialog = alert((&heading, body), (&rows, ("change", "Change")));
    let focus: gtk::Widget = if encrypted { current.clone().upcast() } else { new.clone().upcast() };
    let (weak, path) = (Rc::downgrade(ui), path.clone());
    dialog.connect_response(Some("change"), move |_, _| {
        let Some(ui) = weak.upgrade() else { return };
        if new.text() != again.text() {
            return ui.toast("The new passphrases don\u{2019}t match: nothing changed");
        }
        let old = encrypted.then(|| current.text().to_string());
        let wanted = Some(new.text().to_string()).filter(|text| !text.is_empty());
        run_change(&ui, (path.clone(), old, wanted), done.clone());
    });
    dialog.present(Some(&ui.window));
    dialog.set_focus(Some(&focus));
}

/// Rewrites the key off the window's thread (a passphrase takes a moment), then forgets any
/// passphrase saved for it, which no longer opens it.
fn run_change(ui: &Rc<Ui>, (path, old, new): (PathBuf, Option<String>, Option<String>), done: Rc<dyn Fn()>) {
    let (weak, background) = (Rc::downgrade(ui), ui.background.clone());
    let said = if new.is_some() { "Passphrase changed" } else { "Passphrase removed" };
    glib::spawn_future_local(async move {
        let target = path.clone();
        let job = move || hostdeck_ssh::change_passphrase(&target, (old.as_deref(), new.as_deref()));
        let result =
            background.run(async move { tokio::task::spawn_blocking(job).await }).await.and_then(Result::ok);
        let Some(ui) = weak.upgrade() else { return };
        match result.unwrap_or_else(|| Err("Changing the passphrase stopped unexpectedly".into())) {
            Ok(()) => {
                ui.toast(said);
                let _ = background.forget_secrets(vec![passphrase_secret(&path.to_string_lossy())]).await;
            }
            Err(why) => ui.toast(&why),
        }
        done();
    });
}

/// Asks, then moves the key at `path` and its `.pub` to the Trash; `users` connections use it.
pub fn trash(ui: &Rc<Ui>, (path, users): (&PathBuf, usize), done: Rc<dyn Fn()>) {
    let name = name_of(path);
    let heading = format!("Move {name} to the Trash?");
    let body =
        format!("{}{}", "Its public key goes too. You can restore both from the Trash.", stranded(users));
    let dialog = adw::AlertDialog::builder().heading(&heading).body(&body).build();
    dialog.add_responses(&[("cancel", "Cancel"), ("trash", "Move to Trash")]);
    dialog.set_response_appearance("trash", adw::ResponseAppearance::Destructive);
    dialog.set_close_response("cancel");
    let (weak, path) = (Rc::downgrade(ui), path.clone());
    dialog.connect_response(Some("trash"), move |_, _| {
        let Some(ui) = weak.upgrade() else { return };
        match move_to_trash(&path) {
            Ok(()) => ui.toast(&format!("Moved {} to the Trash", name_of(&path))),
            Err(why) => ui.toast(&format!("Couldn\u{2019}t move the key to the Trash: {why}")),
        }
        done();
    });
    dialog.present(Some(&ui.window));
}

fn stranded(users: usize) -> String {
    match users {
        0 => String::new(),
        1 => " One connection uses this key and won\u{2019}t log in with it any more.".into(),
        n => format!(" {n} connections use this key and won\u{2019}t log in with it any more."),
    }
}

fn move_to_trash(path: &Path) -> Result<(), String> {
    let send = |p: &Path| {
        gio::File::for_path(p).trash(None::<&gio::Cancellable>).map_err(|e| e.message().to_string())
    };
    send(path)?;
    let public = public_path(path);
    if public.exists() { send(&public) } else { Ok(()) }
}
