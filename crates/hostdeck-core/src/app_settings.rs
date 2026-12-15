//! The app's own preferences (not connections): look, terminal font and scrollback, where
//! passwords are kept, global variables, keyword highlights and where session logs go.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::automation::HighlightRule;

/// Light, dark, or whatever the desktop uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    System,
    Light,
    Dark,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::System, Style::Light, Style::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Style::System => "Follow the desktop",
            Style::Light => "Light",
            Style::Dark => "Dark",
        }
    }
}

/// Where saved passwords and passphrases are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasswordStore {
    /// The desktop's keyring (Secret Service).
    #[default]
    Keyring,
    /// Hostdeck's own file, encrypted with a master password.
    Vault,
}

impl PasswordStore {
    pub const ALL: [PasswordStore; 2] = [PasswordStore::Keyring, PasswordStore::Vault];

    pub fn label(self) -> &'static str {
        match self {
            PasswordStore::Keyring => "Desktop keyring",
            PasswordStore::Vault => "Hostdeck vault",
        }
    }

    /// What it is called in sentences: "Save in the keyring".
    pub fn name(self) -> &'static str {
        match self {
            PasswordStore::Keyring => "keyring",
            PasswordStore::Vault => "vault",
        }
    }
}

/// Lines kept above the screen: at least this many…
pub const MIN_SCROLLBACK: u32 = 100;
/// …and at most this many.
pub const MAX_SCROLLBACK: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppSettings {
    pub style: Style,
    /// A Pango font description, such as "Monospace 11".
    pub font: String,
    pub scrollback: u32,
    /// Copy text to the clipboard as soon as it is selected.
    pub copy_on_select: bool,
    #[serde(skip_serializing_if = "is_keyring")]
    pub passwords: PasswordStore,
    /// The proxy SSH connections use unless they set their own (see `Settings::proxy`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// The folder session logs are written to; Hostdeck's data folder when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_folder: Option<String>,
    /// Values for `<V:name>` that every connection sees, below its own.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    /// Words shown in colour in every terminal's output.
    #[serde(rename = "highlight", skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<HighlightRule>,
    /// Directories of connection files shared with others (a git repository or a synced
    /// folder); each shows as a folder at the top of the tree.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shared_folders: Vec<String>,
    /// The ids of the connections opened last, newest first (at most [`RECENT`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<String>,
}

/// How many recently used connections are remembered.
pub const RECENT: usize = 8;

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            style: Style::System,
            font: "Monospace 11".into(),
            scrollback: 10_000,
            copy_on_select: false,
            passwords: PasswordStore::Keyring,
            proxy: None,
            log_folder: None,
            variables: BTreeMap::new(),
            highlights: Vec::new(),
            shared_folders: Vec::new(),
            recent: Vec::new(),
        }
    }
}

fn is_keyring(store: &PasswordStore) -> bool {
    *store == PasswordStore::Keyring
}

impl AppSettings {
    /// The same settings with every value in its allowed range.
    pub fn sanitised(mut self) -> AppSettings {
        self.scrollback = self.scrollback.clamp(MIN_SCROLLBACK, MAX_SCROLLBACK);
        if self.font.trim().is_empty() {
            self.font = AppSettings::default().font;
        }
        self
    }

    /// Puts `id` first in the recently used list; true if the list changed.
    pub fn remember(&mut self, id: &str) -> bool {
        if self.recent.first().is_some_and(|first| first == id) {
            return false;
        }
        self.recent.retain(|other| other != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(RECENT);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitised_keeps_values_in_range() {
        let s = AppSettings { scrollback: 5, font: " ".into(), ..AppSettings::default() }.sanitised();
        assert_eq!((s.scrollback, s.font.as_str()), (MIN_SCROLLBACK, "Monospace 11"));
        assert_eq!(
            AppSettings { scrollback: u32::MAX, ..AppSettings::default() }.sanitised().scrollback,
            MAX_SCROLLBACK
        );
    }

    #[test]
    fn recent_is_newest_first_without_repeats() {
        let mut s = AppSettings::default();
        (0..10).for_each(|i| _ = s.remember(&i.to_string()));
        assert_eq!(s.recent.len(), RECENT);
        assert_eq!(s.recent[0], "9");
        assert!(s.remember("5"));
        assert_eq!(&s.recent[..3], ["5", "9", "8"]);
        assert_eq!(s.recent.iter().filter(|id| *id == "5").count(), 1);
        assert!(!s.remember("5"));
    }

    #[test]
    fn styles_have_labels() {
        assert!(Style::ALL.iter().all(|s| !s.label().is_empty()));
        assert!(PasswordStore::ALL.iter().all(|s| !s.label().is_empty() && !s.name().is_empty()));
    }
}
