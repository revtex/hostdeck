//! The key file drop-down in the connection, folder and profile dialogs: none, the keys
//! Hostdeck knows of (in the SSH folder, or named by other connections and profiles), and
//! "Other Key File…" to pick any file. A value typed by hand before stays as it was.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::credentials::{self, CredentialProfile, KeySource, key_source};
use hostdeck_core::key_choices::{KeyChoice, key_choices};
use hostdeck_core::model::Settings;
use hostdeck_core::{key_usage, naming};

use crate::form::name_first;
use crate::key_manager::short;
use crate::state::State;

/// The keys found in the SSH folder, and the key files connections and profiles name.
pub type Known = (Vec<KeyChoice>, Vec<KeyChoice>);

const OTHER: &str = "Other Key File\u{2026}";

/// What is saved behind each choice; the first is "none", and "Other" has none.
type Values = Rc<RefCell<Vec<Option<String>>>>;

/// The keys Hostdeck knows of, read now.
pub fn known(state: &State) -> Known {
    let found = hostdeck_ssh::list_keys(&naming::ssh_dir()).into_iter().map(|key| {
        let name = key.path.file_name().unwrap_or_default().to_string_lossy();
        KeyChoice::new(&short(&key.path), &format!("{name} ({})", key.kind))
    });
    let uses = key_usage::key_uses(&state.tree, &state.profiles, &expand);
    let used =
        uses.by_file.keys().map(|file| KeyChoice::new(&short(Path::new(file)), &elsewhere(Path::new(file))));
    (found.collect(), used.collect())
}

/// "prod.pem (in ~/work)", or "(not found in …)" for a file that isn't there.
fn elsewhere(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let folder = path.parent().map(short).unwrap_or_default();
    match path.exists() {
        true => format!("{name} (in {folder})"),
        false => format!("{name} (not found in {folder})"),
    }
}

fn expand(path: &str) -> String {
    naming::expand_home(path).to_string_lossy().into_owned()
}

#[derive(Clone)]
pub struct KeyPicker {
    pub row: adw::ComboRow,
    values: Values,
}

impl KeyPicker {
    /// A row titled `title`, with `none` as its first choice and `current` chosen.
    pub fn new((title, none): (&str, &str), current: Option<&str>, known: &Known) -> KeyPicker {
        let (choices, at) = key_choices(known.clone(), current, &expand);
        let mut labels = vec![none];
        labels.extend(choices.iter().map(|choice| choice.label.as_str()));
        labels.push(OTHER);
        let row = crate::form::searchable_choice(title, &labels);
        row.set_selected(at.map_or(0, |at| at + 1) as u32);
        let values = std::iter::once(None).chain(choices.iter().map(|choice| Some(choice.value.clone())));
        let picker = KeyPicker { row, values: Rc::new(RefCell::new(values.collect())) };
        picker.follow_other();
        picker
    }

    /// The key file chosen, as it will be saved; `None` for none.
    pub fn value(&self) -> Option<String> {
        self.values.borrow().get(self.row.selected() as usize).cloned().flatten()
    }

    /// Choosing "Other Key File…" asks for a file; cancelling goes back to the choice before.
    fn follow_other(&self) {
        let (before, values) = (Rc::new(Cell::new(self.row.selected())), self.values.clone());
        // Only "Other" itself asks: no choice at all (while a label is replaced) is skipped.
        self.row.connect_selected_notify(move |row| match row.selected() as usize {
            chosen if chosen < values.borrow().len() => before.set(chosen as u32),
            chosen if chosen == values.borrow().len() => ask_file(row, before.get(), values.clone()),
            _ => {}
        });
    }
}

fn ask_file(row: &adw::ComboRow, before: u32, values: Values) {
    let dialog = gtk::FileDialog::builder().title("Choose a Key File").modal(true).build();
    dialog.set_initial_folder(Some(&gio::File::for_path(naming::ssh_dir())));
    let (row, window) = (row.clone(), row.root().and_downcast::<gtk::Window>());
    glib::spawn_future_local(async move {
        row.set_selected(before);
        let Ok(file) = dialog.open_future(window.as_ref()).await else { return };
        file.path().inspect(|path| add(&row, &values, &short(path)));
    });
}

/// Chooses `value`, adding it before "Other" when it isn't listed yet.
fn add(row: &adw::ComboRow, values: &Values, value: &str) {
    let listed =
        values.borrow().iter().position(|v| v.as_deref().is_some_and(|v| expand(v) == expand(value)));
    let at = listed.unwrap_or_else(|| {
        let at = values.borrow().len();
        row.model().and_downcast::<gtk::StringList>().inspect(|list| list.splice(at as u32, 0, &[value]));
        values.borrow_mut().push(Some(value.to_string()));
        at
    });
    row.set_selected(at as u32);
}

/// The line under a connection's or folder's key row that says which key a login will use
/// when the row sets none: a folder's, the credential profile's, or the defaults. It also
/// names the profile row's first choice after the profile a folder gives.
pub struct KeyNote {
    pub picker: KeyPicker,
    /// The profile row and the profile id behind each of its choices.
    pub profile: (adw::ComboRow, Vec<Option<String>>),
    pub profiles: Vec<CredentialProfile>,
    /// What the folders around it set, merged.
    pub inherited: RefCell<Settings>,
}

impl KeyNote {
    /// Shows the note now and whenever the key or the profile changes.
    pub fn follow(note: KeyNote) -> Rc<KeyNote> {
        let note = Rc::new(note);
        for row in [&note.picker.row, &note.profile.0] {
            let weak = Rc::downgrade(&note);
            row.connect_selected_notify(move |_| _ = weak.upgrade().map(|note| note.show()));
        }
        // One line, shortened in the middle, so a long path doesn't squeeze the choice.
        note.picker.row.set_subtitle_lines(1);
        note.show();
        note
    }

    /// Names the first choice after the key it leaves to others, and says which key a login
    /// will use while it is chosen.
    pub fn show(&self) {
        let (row, ids) = &self.profile;
        name_first(row, &profile_label(&self.inherited.borrow(), &self.profiles));
        let credentials = ids.get(row.selected() as usize).cloned().flatten();
        let none = Settings { credentials, ..Settings::default() };
        let left_to_others = key_source((&none, &self.inherited.borrow()), &self.profiles);
        name_first(&self.picker.row, first_label(&left_to_others));
        let own = Settings { identity_file: self.picker.value(), ..none };
        let source = key_source((&own, &self.inherited.borrow()), &self.profiles);
        self.picker.row.set_subtitle(&note_text(&source));
    }
}

/// The profile row's first choice: the profile the folders give, if any.
fn profile_label(inherited: &Settings, profiles: &[CredentialProfile]) -> String {
    let given = credentials::find(profiles, inherited);
    given.map_or("None".into(), |profile| format!("{} (the folder\u{2019}s)", profile.name))
}

/// The key row's first choice: whose key a login uses when the row sets none.
fn first_label(source: &KeySource) -> &'static str {
    match source {
        KeySource::Folder(_) => "Folder\u{2019}s key",
        KeySource::Profile { .. } => "Profile\u{2019}s key",
        KeySource::Own | KeySource::Default => "Default keys",
    }
}

/// A key file as the note shows it: home as `~`.
fn shown(file: &str) -> String {
    short(Path::new(&expand(file)))
}

fn note_text(source: &KeySource) -> String {
    match source {
        KeySource::Own => String::new(),
        KeySource::Folder(file) => format!("Inherited from a folder: {}", shown(file)),
        KeySource::Profile { name, file } => format!("From profile \u{201c}{name}\u{201d}: {}", shown(file)),
        KeySource::Default => "Not set: logins try your SSH agent, then the default keys".into(),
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
}
