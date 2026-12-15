//! Reads the connections directory back into a tree, with each shared directory as a folder at
//! the top. A file that can't be read is skipped and reported, so one bad file never hides the
//! rest.

use std::fs;
use std::path::Path;

use hostdeck_core::model::{Connection, Folder};

use crate::layout::{FOLDER_FILE, FolderFile};

/// What reading found: the tree, and a message for each file that was skipped.
#[derive(Debug, Default)]
pub struct Loaded {
    pub root: Folder,
    pub problems: Vec<String>,
}

/// Reads the folder at `dir` (missing means empty).
pub fn load(dir: &Path) -> Loaded {
    let mut loaded = Loaded::default();
    if dir.is_dir() {
        loaded.root = read_folder(dir, &mut loaded.problems);
        loaded.root.name = String::new();
        loaded.root.sort();
    }
    loaded
}

/// Adds the shared directory `dir` to the top of `loaded` as one folder, named by its
/// `_folder.toml` or its directory. A missing directory, or a name already taken, is reported.
pub fn mount(loaded: &mut Loaded, dir: &Path) {
    if !dir.is_dir() {
        return loaded.problems.push(format!("{}: the shared folder isn\u{2019}t there", dir.display()));
    }
    let mut folder = read_folder(dir, &mut loaded.problems);
    if loaded.root.folders.iter().any(|f| f.name == folder.name) {
        let why = format!("a folder named \u{201c}{}\u{201d} is already at the top", folder.name);
        return loaded.problems.push(format!("{}: {why}", dir.display()));
    }
    folder.sort();
    folder.shared = Some(dir.to_string_lossy().into_owned());
    loaded.root.folders.push(folder);
}

/// Whether the file at `path` is one Hostdeck wrote: a connection or a folder's settings.
pub fn is_ours(path: &Path) -> bool {
    let mut ignored = Vec::new();
    match path.file_name().is_some_and(|n| n == FOLDER_FILE) {
        true => read_toml::<FolderFile>(path, &mut ignored).is_some(),
        false => read_toml::<Connection>(path, &mut ignored).is_some(),
    }
}

fn read_folder(dir: &Path, problems: &mut Vec<String>) -> Folder {
    let mut folder = folder_header(dir, problems);
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            problems.push(format!("{}: {e}", dir.display()));
            return folder;
        }
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        add_entry(&mut folder, &path, problems);
    }
    folder
}

/// One directory entry: a subfolder, a connection file, or something to leave alone.
fn add_entry(folder: &mut Folder, path: &Path, problems: &mut Vec<String>) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name.starts_with('.') || name == FOLDER_FILE {
        return;
    }
    if path.is_dir() {
        folder.folders.push(read_folder(path, problems));
    } else if name.ends_with(".toml") {
        folder.connections.extend(read_toml::<Connection>(path, problems));
    }
}

/// The folder's name and settings from its `_folder.toml`, or its directory name.
fn folder_header(dir: &Path, problems: &mut Vec<String>) -> Folder {
    let file = dir.join(FOLDER_FILE);
    let header = if file.exists() { read_toml::<FolderFile>(&file, problems) } else { None };
    let dir_name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match header {
        Some(h) if !h.name.trim().is_empty() => {
            Folder { name: h.name, settings: h.settings, ..Folder::default() }
        }
        Some(h) => Folder { name: dir_name, settings: h.settings, ..Folder::default() },
        None => Folder::new(&dir_name),
    }
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path, problems: &mut Vec<String>) -> Option<T> {
    let parsed = fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|text| toml::from_str(&text).map_err(|e| e.message().to_string()));
    parsed.map_err(|e| problems.push(format!("{}: {e}", path.display()))).ok()
}
