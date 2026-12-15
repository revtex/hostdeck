//! The Login rows of the connection and folder dialogs: credential profile, user name and key
//! file. Each row left unset says what a login uses instead and where that comes from (a
//! folder, the profile or the defaults), following the other rows and the folder.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::credentials::{self, CredentialProfile, Source, key_source, user_source};
use hostdeck_core::model::{Protocol, Settings};

use crate::form::{combo, entry, group, name_first, text};
use crate::key_picker::{KeyPicker, shown};
use crate::protocol_rows::uses;
use crate::settings_form::Context;

/// The first choice of the profile and key rows, until `show` names what it inherits.
const NONE: &str = "None";

pub struct LoginRows {
    profile: adw::ComboRow,
    /// The profile id behind each choice of `profile`; the first is "none".
    profile_ids: Vec<Option<String>>,
    user: adw::EntryRow,
    key: KeyPicker,
    profiles: Vec<CredentialProfile>,
    /// What the folders around it set, merged.
    inherited: RefCell<Settings>,
    /// The connection's protocol; `None` in a folder's dialog.
    protocol: Cell<Option<Protocol>>,
}

impl LoginRows {
    pub fn new(s: &Settings, context: &Context) -> Rc<LoginRows> {
        let (profile, profile_ids) = profile_row(s.credentials.as_deref(), context.profiles);
        let rows = Rc::new(LoginRows {
            profile,
            profile_ids,
            user: entry("User", s.user.as_deref()),
            key: KeyPicker::new(("Private Key File", NONE), s.identity_file.as_deref(), &context.keys),
            profiles: context.profiles.to_vec(),
            inherited: RefCell::new(context.inherited.clone()),
            protocol: Cell::new(None),
        });
        // Names go in the title, and may hold characters markup would trip on.
        rows.user.set_use_markup(false);
        // One line, shortened at the end, so a long path doesn't squeeze the choice.
        rows.key.row.set_subtitle_lines(1);
        rows.follow();
        rows.show();
        rows
    }

    pub fn group(&self) -> adw::PreferencesGroup {
        group("Login", "", &[self.profile.upcast_ref(), self.user.upcast_ref(), self.key.row.upcast_ref()])
    }

    /// Shows the rows `protocol` uses.
    pub fn show_for(&self, protocol: Protocol) {
        self.protocol.set(Some(protocol));
        self.user.set_visible(uses(protocol, "user"));
        self.profile.set_visible(uses(protocol, "profile"));
        self.key.row.set_visible(uses(protocol, "profile"));
        self.show();
    }

    pub fn set_inherited(&self, settings: Settings) {
        self.inherited.replace(settings);
        self.show();
    }

    /// These rows' settings, and no others.
    pub fn read(&self) -> Settings {
        Settings {
            credentials: self.profile_ids.get(self.profile.selected() as usize).cloned().flatten(),
            user: text(&self.user),
            identity_file: self.key.value(),
            ..Settings::default()
        }
    }

    fn follow(self: &Rc<Self>) {
        for row in [&self.profile, &self.key.row] {
            let weak = Rc::downgrade(self);
            row.connect_selected_notify(move |_| _ = weak.upgrade().map(|rows| rows.show()));
        }
        let weak = Rc::downgrade(self);
        self.user.connect_changed(move |_| _ = weak.upgrade().map(|rows| rows.show()));
    }

    /// Says in each row what a login uses when the row is left unset.
    fn show(&self) {
        let inherited = self.inherited.borrow();
        name_first(&self.profile, &profile_label(&inherited, &self.profiles));
        let own = self.read();
        let no_key = Settings { identity_file: None, ..own.clone() };
        name_first(&self.key.row, key_label(&key_source((&no_key, &inherited), &self.profiles)));
        self.key.row.set_subtitle(&key_note(&key_source((&own, &inherited), &self.profiles)));
        // A protocol that doesn't use profiles (Docker) takes no user name from one.
        let with_profile = self.protocol.get().is_none_or(|protocol| uses(protocol, "profile"));
        let profiles = if with_profile { self.profiles.as_slice() } else { &[] };
        self.user.set_title(&user_title(&user_source((&own, &inherited), profiles)));
    }
}

/// The credential profile drop-down, with "none" first, and the id behind each choice.
fn profile_row(
    selected: Option<&str>,
    profiles: &[CredentialProfile],
) -> (adw::ComboRow, Vec<Option<String>>) {
    let mut labels = vec![NONE];
    labels.extend(profiles.iter().map(|p| p.name.as_str()));
    let mut ids = vec![None];
    ids.extend(profiles.iter().map(|p| Some(p.id.clone())));
    let row = combo("Credential Profile", &labels);
    row.set_selected(ids.iter().position(|id| id.as_deref() == selected).unwrap_or(0) as u32);
    (row, ids)
}

/// The profile row's first choice: the profile the folders give, if any.
fn profile_label(inherited: &Settings, profiles: &[CredentialProfile]) -> String {
    let given = credentials::find(profiles, inherited);
    given.map_or(NONE.into(), |profile| format!("{} (the folder\u{2019}s)", profile.name))
}

/// The user row's title, with the name a login uses while the row is empty.
fn user_title(source: &Source) -> String {
    match source {
        Source::Folder(user) => format!("User ({user}, from the folder)"),
        Source::Profile { value, .. } => format!("User ({value}, from the profile)"),
        Source::Own | Source::Default => "User".into(),
    }
}

/// The key row's first choice: whose key a login uses when the row sets none.
fn key_label(source: &Source) -> &'static str {
    match source {
        Source::Folder(_) => "Folder\u{2019}s key",
        Source::Profile { .. } => "Profile\u{2019}s key",
        Source::Own | Source::Default => "Default keys",
    }
}

/// The line under the key row: which key a login uses when the row sets none.
fn key_note(source: &Source) -> String {
    match source {
        Source::Own => String::new(),
        Source::Folder(file) => format!("Inherited from a folder: {}", shown(file)),
        Source::Profile { name, value } => format!("From profile \u{201c}{name}\u{201d}: {}", shown(value)),
        Source::Default => "Not set: logins try your SSH agent, then the default keys".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_row_names_the_folders_profile() {
        let profiles = [CredentialProfile { id: "p1".into(), ..CredentialProfile::new("Ops") }];
        let from = |id: Option<&str>| Settings { credentials: id.map(Into::into), ..Settings::default() };
        assert_eq!(profile_label(&from(Some("p1")), &profiles), "Ops (the folder\u{2019}s)");
        assert_eq!(profile_label(&from(Some("gone")), &profiles), "None");
        assert_eq!(profile_label(&from(None), &profiles), "None");
    }

    #[test]
    fn an_empty_user_row_names_the_user_a_login_uses() {
        let profile = Source::Profile { name: "Ops".into(), value: "deploy".into() };
        assert_eq!(user_title(&profile), "User (deploy, from the profile)");
        assert_eq!(user_title(&Source::Folder("web".into())), "User (web, from the folder)");
        assert_eq!(user_title(&Source::Own), "User");
    }
}
