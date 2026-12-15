//! Saving and forgetting secrets (in the keyring or the vault) from the window's thread. The
//! work runs in the background; a failure (or, for forgetting, the result) is shown as a toast.

use std::rc::Rc;

use gtk::glib;

use crate::ui::Ui;

/// A secret to save: its key, the label a keyring manager shows, and the value.
pub use hostdeck_secrets::Item as Saved;

/// Saves `secret`, first asking for the vault's master password if it is locked.
pub fn save(ui: &Rc<Ui>, secret: Saved) {
    let ui = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some(owner) = ui.upgrade() else { return };
        crate::vault_ui::ready(&owner).await;
        let background = owner.background.clone();
        drop(owner);
        let saved = background.save_secret(secret).await;
        if let (Err(e), Some(ui)) = (saved, ui.upgrade()) {
            ui.toast(&format!("Couldn't save the password: {e}"));
        }
    });
}

/// Forgets every secret in `keys`; `what` names them in the toast ("the password for web-1").
pub fn forget(ui: &Rc<Ui>, keys: Vec<String>, what: String) {
    let ui = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some(owner) = ui.upgrade() else { return };
        crate::vault_ui::ready(&owner).await;
        let background = owner.background.clone();
        drop(owner);
        let result = background.forget_secrets(keys).await;
        if let Some(ui) = ui.upgrade() {
            ui.toast(&forget_message(&what, result));
        }
    });
}

fn forget_message(what: &str, result: Result<(), String>) -> String {
    match result {
        Ok(()) => format!("Forgot {what}"),
        Err(e) => format!("Couldn't forget {what}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgetting_says_what_happened() {
        assert_eq!(forget_message("the password", Ok(())), "Forgot the password");
        assert_eq!(forget_message("it", Err("locked".into())), "Couldn't forget it: locked");
    }
}
