//! The Preferences "Passwords" group: whether saved passwords go to the keyring or the vault,
//! moving them when that changes, and the vault's master password.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::app_settings::PasswordStore;
use hostdeck_core::naming;
use hostdeck_secrets::VaultStatus;

use crate::ui::Ui;
use crate::vault_ui;

pub fn group(ui: &Rc<Ui>, chosen: PasswordStore) -> adw::PreferencesGroup {
    let note = format!(
        "The vault is {}, encrypted with age and a master password that Hostdeck never saves.",
        naming::vault_file().display()
    );
    let group = crate::form::titled("Passwords", &note);
    let master = master_row(ui);
    master.set_visible(chosen == PasswordStore::Vault);
    group.add(&store_row(ui, chosen, &master));
    group.add(&master);
    group
}

fn store_row(ui: &Rc<Ui>, chosen: PasswordStore, master: &adw::ActionRow) -> adw::ComboRow {
    let labels: Vec<&str> = PasswordStore::ALL.iter().map(|s| s.label()).collect();
    let row = adw::ComboRow::builder()
        .title("Keep Saved Passwords In")
        .model(&gtk::StringList::new(&labels))
        .selected(index(chosen))
        .build();
    let (weak, master) = (Rc::downgrade(ui), master.clone());
    row.connect_selected_notify(move |row| {
        let Some(ui) = weak.upgrade() else { return };
        let to = PasswordStore::ALL[row.selected() as usize];
        if to != ui.state.borrow().settings.passwords {
            glib::spawn_future_local(switch(ui, (row.clone(), master.clone()), to));
        }
    });
    row
}

fn index(store: PasswordStore) -> u32 {
    PasswordStore::ALL.iter().position(|s| *s == store).unwrap_or(0) as u32
}

/// Opens (or makes) the vault, moves every saved password across, and saves the choice; puts
/// the row back if any of that doesn't happen.
async fn switch(ui: Rc<Ui>, (row, master): (adw::ComboRow, adw::ActionRow), to: PasswordStore) {
    let moved = match open_vault(&ui, to).await {
        true => moving(&ui, &row, to).await,
        false => None,
    };
    let Some(count) = moved else {
        row.set_selected(index(ui.state.borrow().settings.passwords));
        return;
    };
    crate::prefs::change(&ui, |s| s.passwords = to);
    master.set_visible(to == PasswordStore::Vault);
    ui.toast(&moved_message(count, to));
}

/// Makes sure the vault is open when it is needed: to move passwords into it, or out of it
/// when it has a file. Whether to go on.
async fn open_vault(ui: &Rc<Ui>, to: PasswordStore) -> bool {
    match (ui.background.passwords().vault_status(), to) {
        (VaultStatus::Open, _) | (VaultStatus::Missing, PasswordStore::Keyring) => true,
        (VaultStatus::Locked, _) => vault_ui::unlock(ui).await,
        (VaultStatus::Missing, PasswordStore::Vault) => create(ui).await,
    }
}

async fn create(ui: &Rc<Ui>) -> bool {
    let Some(master) = vault_ui::new_master(ui, "Set the Vault\u{2019}s Master Password").await else {
        return false;
    };
    let store = ui.background.passwords();
    done(ui, ui.background.run(async move { store.create_vault(master).await }).await).is_some()
}

/// Moves the saved passwords, saying so on `row` meanwhile (each vault save takes a second).
async fn moving(ui: &Rc<Ui>, row: &adw::ComboRow, to: PasswordStore) -> Option<usize> {
    row.set_sensitive(false);
    row.set_subtitle("Moving saved passwords\u{2026}");
    let store = ui.background.passwords();
    let moved = done(ui, ui.background.run(async move { store.move_to(to).await }).await);
    row.set_subtitle("");
    row.set_sensitive(true);
    moved
}

/// The result of background work, or `None` after saying why it failed.
fn done<T>(ui: &Ui, result: Option<Result<T, String>>) -> Option<T> {
    match result.unwrap_or_else(|| Err("Hostdeck\u{2019}s background work stopped.".into())) {
        Ok(value) => Some(value),
        Err(e) => {
            ui.toast(&e);
            None
        }
    }
}

fn moved_message(count: usize, to: PasswordStore) -> String {
    match count {
        0 => format!("Passwords will be saved in the {}", to.name()),
        1 => format!("Moved 1 saved password into the {}", to.name()),
        n => format!("Moved {n} saved passwords into the {}", to.name()),
    }
}

/// The vault's master password: change it, or lock the vault now.
fn master_row(ui: &Rc<Ui>) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title("Master Password").build();
    let change = gtk::Button::builder().label("Change\u{2026}").valign(gtk::Align::Center).build();
    let lock = gtk::Button::builder().label("Lock").valign(gtk::Align::Center).build();
    let weak = Rc::downgrade(ui);
    change.connect_clicked(move |_| {
        weak.upgrade().inspect(|ui| _ = glib::spawn_future_local(change_master(ui.clone())));
    });
    let weak = Rc::downgrade(ui);
    lock.connect_clicked(move |_| {
        weak.upgrade().inspect(|ui| lock_vault(ui));
    });
    row.add_suffix(&change);
    row.add_suffix(&lock);
    row
}

async fn change_master(ui: Rc<Ui>) {
    if !open_vault(&ui, PasswordStore::Vault).await {
        return;
    }
    let Some(master) = vault_ui::new_master(&ui, "New Master Password").await else { return };
    let store = ui.background.passwords();
    if done(&ui, ui.background.run(async move { store.change_master(master).await }).await).is_some() {
        ui.toast("The vault has a new master password");
    }
}

fn lock_vault(ui: &Ui) {
    ui.background.passwords().lock_vault();
    ui.toast("The vault is locked until a saved password is needed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_are_counted_in_words() {
        assert_eq!(moved_message(0, PasswordStore::Vault), "Passwords will be saved in the vault");
        assert_eq!(moved_message(1, PasswordStore::Keyring), "Moved 1 saved password into the keyring");
        assert_eq!(moved_message(3, PasswordStore::Vault), "Moved 3 saved passwords into the vault");
    }
}
