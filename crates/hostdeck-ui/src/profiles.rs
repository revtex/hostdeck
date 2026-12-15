//! Credential profiles in the preferences: the list (add, edit, delete) and the dialog for one
//! profile. A profile's password goes to the keyring under the profile's id, never to a file.

use crate::key_picker::{KeyPicker, Known};
use std::rc::{Rc, Weak};

use adw::prelude::*;

use hostdeck_core::credentials::CredentialProfile;
use hostdeck_core::ssh_plan;

use crate::form;
use crate::keyring::{self, Saved};
use crate::ui::Ui;

/// The preferences group listing every profile.
pub fn group(ui: &Rc<Ui>) -> adw::PreferencesGroup {
    let list = List {
        ui: Rc::downgrade(ui),
        rows: gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build(),
    };
    let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text("Add Profile").build();
    add.add_css_class("flat");
    let group = adw::PreferencesGroup::builder()
        .title("Credential Profiles")
        .description("A user name, key and password that many connections share. Pick one under Login when editing a connection or folder.")
        .header_suffix(&add)
        .build();
    group.add(&list.rows);
    list.fill();
    add.connect_clicked(move |_| list.edit(None));
    group
}

/// The list of profiles and the window it belongs to; every change redraws it.
#[derive(Clone)]
struct List {
    ui: Weak<Ui>,
    rows: gtk::ListBox,
}

impl List {
    fn fill(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        self.rows.remove_all();
        let profiles = ui.state.borrow().profiles.clone();
        if profiles.is_empty() {
            self.rows.append(
                &adw::ActionRow::builder().title("No profiles yet").css_classes(["dim-label"]).build(),
            );
        }
        for profile in profiles {
            self.rows.append(&self.row(&profile));
        }
    }

    fn row(&self, profile: &CredentialProfile) -> adw::ActionRow {
        let row = adw::ActionRow::builder()
            .title(&profile.name)
            .subtitle(summary(profile))
            .activatable(true)
            .build();
        row.set_use_markup(false);
        let delete =
            gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text("Delete Profile").build();
        delete.set_valign(gtk::Align::Center);
        delete.add_css_class("flat");
        row.add_suffix(&delete);
        let (list, id) = (self.clone(), profile.id.clone());
        row.connect_activated(move |_| list.edit(Some(&id)));
        let (list, id) = (self.clone(), profile.id.clone());
        delete.connect_clicked(move |_| list.ask_delete(&id));
        row
    }

    fn ask_delete(&self, id: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        let name = ui
            .state
            .borrow()
            .profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let alert = adw::AlertDialog::new(
            Some(&format!("Delete \u{201c}{name}\u{201d}?")),
            Some(
                "Connections using it will no longer get its user name, key or password. Its saved password is removed too.",
            ),
        );
        alert.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
        alert.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        alert.set_close_response("cancel");
        let (list, id) = (self.clone(), id.to_string());
        alert.connect_response(Some("delete"), move |_, _| list.delete(&id));
        alert.present(Some(&self.rows));
    }

    fn delete(&self, id: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        let saved = {
            let mut state = ui.state.borrow_mut();
            state.profiles.retain(|p| p.id != id);
            state.save_profiles()
        };
        if let Err(e) = saved {
            ui.toast(&format!("Couldn't save the profiles: {e}"));
        }
        keyring::forget(&ui, vec![ssh_plan::profile_secret(id)], "the profile's password".into());
        self.fill();
    }

    /// The dialog for a new profile (`id` is `None`) or an existing one.
    fn edit(&self, id: Option<&str>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let existing = id.and_then(|id| ui.state.borrow().profiles.iter().find(|p| p.id == id).cloned());
        let title = if existing.is_some() { "Edit Profile" } else { "New Profile" };
        let profile = existing
            .unwrap_or_else(|| CredentialProfile { id: hostdeck_store::new_id(), ..Default::default() });
        let form = Rc::new(ProfileForm::new(&profile, &crate::key_picker::known(&ui.state.borrow())));
        let page = form.page(&ui, id.map(|_| profile.id.as_str()));
        let list = self.clone();
        let dialog = form::dialog(title, &page, move || {
            let ui = list.ui.upgrade().ok_or("The window was closed")?;
            save(&ui, form.read(profile.clone())?)?;
            list.fill();
            Ok(())
        });
        dialog.present(Some(&self.rows));
    }
}

/// The row's subtitle: the user and key the profile gives.
fn summary(profile: &CredentialProfile) -> String {
    let parts: Vec<&str> =
        [profile.user.as_deref(), profile.identity_file.as_deref()].into_iter().flatten().collect();
    if parts.is_empty() { "Password only".to_string() } else { parts.join(" \u{b7} ") }
}

/// Stores the profile, and its password in the keyring when one was typed.
fn save(ui: &Rc<Ui>, (profile, password): (CredentialProfile, Option<String>)) -> Result<(), String> {
    let key = ssh_plan::profile_secret(&profile.id);
    let label = format!("Hostdeck: password for profile {}", profile.name);
    {
        let mut state = ui.state.borrow_mut();
        match state.profiles.iter_mut().find(|p| p.id == profile.id) {
            Some(old) => *old = profile,
            None => state.profiles.push(profile),
        }
        state.save_profiles()?;
    }
    if let Some(value) = password {
        keyring::save(ui, Saved { key, label, value });
    }
    Ok(())
}

fn forget_row(ui: &Rc<Ui>, id: &str) -> adw::ButtonRow {
    let row = adw::ButtonRow::builder().title("Forget Saved Password").build();
    let (weak, key) = (Rc::downgrade(ui), ssh_plan::profile_secret(id));
    row.connect_activated(move |_| {
        weak.upgrade().inspect(|ui| keyring::forget(ui, vec![key.clone()], "the profile's password".into()));
    });
    row
}

struct ProfileForm {
    name: adw::EntryRow,
    user: adw::EntryRow,
    key: KeyPicker,
    password: adw::PasswordEntryRow,
}

impl ProfileForm {
    fn new(profile: &CredentialProfile, keys: &Known) -> ProfileForm {
        ProfileForm {
            name: form::entry("Name", Some(&profile.name)),
            user: form::entry("User Name", profile.user.as_deref()),
            key: KeyPicker::new(
                ("Key File", "None (the default keys)"),
                profile.identity_file.as_deref(),
                keys,
            ),
            password: adw::PasswordEntryRow::builder()
                .title("New Password (empty keeps the saved one)")
                .build(),
        }
    }

    /// The dialog's rows; a saved profile (`id`) also gets a button to forget its password.
    fn page(&self, ui: &Rc<Ui>, id: Option<&str>) -> adw::PreferencesPage {
        let page = adw::PreferencesPage::new();
        page.add(&form::group(
            "Profile",
            "",
            &[self.name.upcast_ref(), self.user.upcast_ref(), self.key.row.upcast_ref()],
        ));
        let note = "Saved in the keyring or the vault (see Passwords), never in Hostdeck's connection files.";
        let password = form::group("Password", note, &[self.password.upcast_ref()]);
        id.inspect(|id| password.add(&forget_row(ui, id)));
        page.add(&password);
        page
    }

    /// The edited profile and the new password, if one was typed.
    fn read(&self, profile: CredentialProfile) -> Result<(CredentialProfile, Option<String>), String> {
        let name = form::text(&self.name).ok_or("The profile needs a name")?;
        let password = Some(self.password.text().to_string()).filter(|p| !p.is_empty());
        let user = form::text(&self.user);
        Ok((CredentialProfile { name, user, identity_file: self.key.value(), ..profile }, password))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_summarise_profiles() {
        let mut profile = CredentialProfile::new("ops");
        assert_eq!(summary(&profile), "Password only");
        profile.user = Some("deploy".into());
        profile.identity_file = Some("~/.ssh/ops".into());
        assert_eq!(summary(&profile), "deploy \u{b7} ~/.ssh/ops");
    }
}
