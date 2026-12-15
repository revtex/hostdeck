//! The vault's master password: asking for it when a saved password is needed and the vault is
//! locked, and setting a new one. Hostdeck never saves the master password.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::app_settings::PasswordStore;
use hostdeck_secrets::VaultStatus;
use tokio::sync::oneshot;

use crate::ui::Ui;

/// Shorter master passwords are refused.
const SHORTEST: usize = 8;

thread_local! {
    /// While the master password is being asked for, the others waiting for the answer.
    static WAITING: RefCell<Option<Vec<oneshot::Sender<()>>>> = const { RefCell::new(None) };
}

/// Asks for the master password if saved passwords go to the vault and it is locked. Many
/// connections starting at once share one question.
pub async fn ready(ui: &Rc<Ui>) {
    let store = ui.background.passwords();
    if store.choice() != PasswordStore::Vault || store.vault_status() != VaultStatus::Locked {
        return;
    }
    match wait_or_ask() {
        Some(asked) => _ = asked.await,
        None => {
            unlock(ui).await;
            WAITING.take().into_iter().flatten().for_each(|done| _ = done.send(()));
        }
    }
}

/// A wait for the question already showing, or `None` if this one is to ask it.
fn wait_or_ask() -> Option<oneshot::Receiver<()>> {
    WAITING.with_borrow_mut(|waiting| match waiting {
        Some(list) => {
            let (done, asked) = oneshot::channel();
            list.push(done);
            Some(asked)
        }
        None => {
            *waiting = Some(Vec::new());
            None
        }
    })
}

/// Asks for the master password until it opens the vault or the user gives up; whether the
/// vault is open.
pub async fn unlock(ui: &Rc<Ui>) -> bool {
    let mut problem = None;
    loop {
        let body =
            problem.take().unwrap_or("Saved passwords are in the vault. Its master password:".to_string());
        let Some(typed) = ask(ui, ("Unlock the Vault", "Unlock"), &body, 1).await else { return false };
        let store = ui.background.passwords();
        let typed = typed.into_iter().next().unwrap_or_default();
        match ui.background.run(async move { store.unlock_vault(typed).await }).await {
            Some(Ok(())) => return true,
            Some(Err(e)) => problem = Some(e),
            None => return false,
        }
    }
}

/// Asks for a new master password, twice; `None` if the user gave up.
pub async fn new_master(ui: &Rc<Ui>, heading: &str) -> Option<String> {
    let mut body =
        format!("At least {SHORTEST} characters. If you forget it, the passwords in the vault are lost.");
    loop {
        let typed = ask(ui, (heading, "Set"), &body, 2).await?;
        match check_new(&typed[0], &typed[1]) {
            Ok(()) => return typed.into_iter().next(),
            Err(why) => body = why,
        }
    }
}

/// Whether `first` and `again` make a master password.
fn check_new(first: &str, again: &str) -> Result<(), String> {
    if first != again {
        Err("The two passwords are different. Type them again:".into())
    } else if first.chars().count() < SHORTEST {
        Err(format!("That is too short: at least {SHORTEST} characters, please."))
    } else {
        Ok(())
    }
}

/// A dialog with `count` password rows; what was typed in them, or `None` if cancelled.
async fn ask(ui: &Rc<Ui>, (heading, verb): (&str, &str), body: &str, count: usize) -> Option<Vec<String>> {
    let titles = ["Master Password", "Again"];
    let rows: Vec<adw::PasswordEntryRow> = titles[..count]
        .iter()
        .map(|t| adw::PasswordEntryRow::builder().title(*t).activates_default(true).build())
        .collect();
    let list =
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    rows.iter().for_each(|row| list.append(row));
    let dialog = adw::AlertDialog::builder().heading(heading).body(body).extra_child(&list).build();
    dialog.add_responses(&[("cancel", "Cancel"), ("ok", verb)]);
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("cancel");
    let (answer, answered) = oneshot::channel();
    let answer = std::cell::Cell::new(Some(answer));
    dialog.connect_response(None, move |_, response| {
        answer.take().map(|a| a.send(response == "ok"));
    });
    dialog.present(Some(&ui.window));
    dialog.set_focus(Some(&rows[0]));
    answered.await.unwrap_or(false).then(|| rows.iter().map(|r| r.text().to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_passwords_are_checked() {
        assert!(check_new("long enough", "long enough").is_ok());
        assert!(check_new("long enough", "long enougH").unwrap_err().contains("different"));
        assert!(check_new("short", "short").unwrap_err().contains("too short"));
    }
}
