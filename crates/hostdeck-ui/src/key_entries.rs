//! What the SSH Keys window lists: the keys in the SSH folder, the key files connections use
//! from other folders, and those they name that can't be found or read; each with the
//! connections that log in with it and what is worth changing about it.

use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;

use hostdeck_core::key_files::{self, Concern, concerns, file_name};
use hostdeck_core::key_usage::{self, KeyUses};
use hostdeck_core::naming;
use hostdeck_ssh::KeyFile;

use crate::key_manager::short;
use crate::ui::Ui;

/// The list's sections, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// In the SSH folder.
    Here,
    /// Used by connections from another folder.
    Elsewhere,
    /// Named by connections, but not there or not a key.
    Missing,
}

impl Group {
    pub fn title(self) -> String {
        match self {
            Group::Here => format!("In {}", short(&naming::ssh_dir())),
            Group::Elsewhere => "Elsewhere".into(),
            Group::Missing => "Not on This Computer".into(),
        }
    }
}

/// The filters above the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Attention,
    Putty,
    Unused,
}

pub const FILTERS: [(Filter, &str); 4] = [
    (Filter::All, "All"),
    (Filter::Attention, "Needs Attention"),
    (Filter::Putty, "PuTTY"),
    (Filter::Unused, "Unused"),
];

/// One line of the list.
pub struct Entry {
    pub group: Group,
    /// The file, with the home folder expanded; for a missing one, as connections write it.
    pub path: String,
    pub key: Option<KeyFile>,
    /// Why a missing one can't be used.
    pub problem: String,
    /// The connections that name this key file (ids).
    pub users: Vec<String>,
    /// For a default key (`id_ed25519` and so on): the connections that set none and try it.
    pub tried_by: usize,
    pub concerns: Vec<Concern>,
    /// Lowercase text the search looks in: name, comment, connection names.
    haystack: String,
}

impl Entry {
    pub fn name(&self) -> &str {
        file_name(&self.path)
    }

    /// What the list and the page call it: the file name in the SSH folder, else its path.
    pub fn label(&self) -> String {
        match self.group {
            Group::Here => self.name().to_string(),
            _ => short(Path::new(&self.path)),
        }
    }

    pub fn needs_attention(&self) -> bool {
        self.key.is_none() || self.concerns.iter().any(Concern::is_serious)
    }

    pub fn is_unused(&self) -> bool {
        self.key.is_some() && self.users.is_empty() && self.tried_by == 0
    }

    pub fn is_putty(&self) -> bool {
        self.key.as_ref().map_or(self.path.to_lowercase().ends_with(".ppk"), |key| key.putty)
    }

    pub fn shows(&self, filter: Filter, search: &str) -> bool {
        let kept = match filter {
            Filter::All => true,
            Filter::Attention => self.needs_attention(),
            Filter::Putty => self.is_putty(),
            Filter::Unused => self.is_unused(),
        };
        kept && self.haystack.contains(&search.to_lowercase())
    }
}

/// Everything the window lists, by section and then file name.
pub fn gather(ui: &Ui) -> Vec<Entry> {
    let (uses, names) = usage(ui);
    let dir = naming::ssh_dir();
    let mut entries: Vec<Entry> =
        hostdeck_ssh::list_keys(&dir).into_iter().map(|key| here(key, &uses)).collect();
    let listed: BTreeSet<String> = entries.iter().map(|e| e.path.clone()).collect();
    let others = uses.by_file.iter().filter(|(path, _)| !listed.contains(*path));
    entries.extend(others.map(|(path, users)| elsewhere(path, users.clone())));
    entries.iter_mut().for_each(|entry| entry.haystack = haystack(entry, &names));
    entries.sort_by_key(|entry| (entry.group, entry.name().to_lowercase()));
    entries
}

/// Which connections use which key file, and every connection's name by id.
fn usage(ui: &Ui) -> (KeyUses, Vec<(String, String)>) {
    let state = ui.state.borrow();
    let expand = |path: &str| naming::expand_home(path).to_string_lossy().into_owned();
    let uses = key_usage::key_uses(&state.tree, &state.profiles, &expand);
    let names = state.tree.connections().into_iter().map(|(_, c)| (c.id.clone(), c.name.to_lowercase()));
    (uses, names.collect())
}

fn here(key: KeyFile, uses: &KeyUses) -> Entry {
    let path = key.path.to_string_lossy().into_owned();
    let default = hostdeck_ssh::DEFAULT_KEYS.contains(&file_name(&path));
    let mut entry = with_key(Group::Here, key);
    entry.users = uses.of(&path).to_vec();
    entry.tried_by = if default { uses.keyless.len() } else { 0 };
    entry
}

fn elsewhere(path: &str, users: Vec<String>) -> Entry {
    let found = hostdeck_ssh::read_key(Path::new(path));
    let mut entry = match found {
        Ok(key) => with_key(Group::Elsewhere, key),
        Err(why) => missing(path, why),
    };
    entry.users = users;
    entry
}

fn with_key(group: Group, key: KeyFile) -> Entry {
    let concerns = concerns(&key.algorithm, key.bits, (key.encrypted, key.putty));
    let path = key.path.to_string_lossy().into_owned();
    Entry { group, path, key: Some(key), concerns, ..empty() }
}

fn missing(path: &str, why: String) -> Entry {
    let problem = match Path::new(path).exists() {
        true => format!("It can\u{2019}t be used: {why}."),
        false => "It isn\u{2019}t on this computer.".to_string(),
    };
    Entry { group: Group::Missing, path: path.to_string(), problem, ..empty() }
}

fn empty() -> Entry {
    Entry {
        group: Group::Here,
        path: String::new(),
        key: None,
        problem: String::new(),
        users: Vec::new(),
        tried_by: 0,
        concerns: Vec::new(),
        haystack: String::new(),
    }
}

fn haystack(entry: &Entry, names: &[(String, String)]) -> String {
    let comment = entry.key.as_ref().map(|key| key.comment.to_lowercase()).unwrap_or_default();
    let used = names.iter().filter(|(id, _)| entry.users.contains(id)).map(|(_, name)| name.as_str());
    let mut text = vec![entry.name().to_lowercase(), comment];
    text.extend(used.map(str::to_string));
    text.join("\n")
}

/// How many entries each filter keeps.
pub fn counts(entries: &[Rc<Entry>]) -> [usize; 4] {
    FILTERS.map(|(filter, _)| entries.iter().filter(|entry| entry.shows(filter, "")).count())
}

/// The local key a missing key file most likely is: one with the same name (or the PuTTY
/// name it was converted from), in OpenSSH's format first.
pub fn matching<'a>(path: &str, entries: &'a [Rc<Entry>]) -> Option<&'a Rc<Entry>> {
    let named = |entry: &&Rc<Entry>| entry.key.is_some() && key_files::names_key(path, entry.name());
    let mut candidates: Vec<&Rc<Entry>> = entries.iter().filter(named).collect();
    candidates.sort_by_key(|entry| entry.is_putty());
    candidates.first().copied().filter(|_| !file_name(path).is_empty())
}
