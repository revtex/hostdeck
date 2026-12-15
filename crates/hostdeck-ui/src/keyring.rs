//! Saving and forgetting keyring secrets from the window's thread. The work runs in the
//! background; a failure (or, for forgetting, the result) is shown as a toast.

use std::rc::Rc;

use gtk::glib;

use crate::ui::Ui;

/// A secret to save: its key, the label the keyring shows, and the value.
pub struct Saved {
    pub key: String,
    pub label: String,
    pub value: String,
}

pub fn save(ui: &Rc<Ui>, secret: Saved) {
    let ui = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some(background) = ui.upgrade().map(|ui| ui.background.clone()) else { return };
        let saved = background.save_secret(secret.key, secret.label, secret.value).await;
        if let (Err(e), Some(ui)) = (saved, ui.upgrade()) {
            ui.toast(&format!("Couldn't save the password: {e}"));
        }
    });
}

/// Forgets every secret in `keys`; `what` names them in the toast ("the password for web-1").
pub fn forget(ui: &Rc<Ui>, keys: Vec<String>, what: String) {
    let ui = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some(background) = ui.upgrade().map(|ui| ui.background.clone()) else { return };
        let mut result = Ok(());
        for key in keys {
            result = result.and(background.forget_secret(key).await);
        }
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
