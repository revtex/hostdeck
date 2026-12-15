//! Writing to disk: whole files replaced atomically, and files the tree no longer needs
//! removed. Only `.toml` files and emptied directories are ever removed, and nothing hidden
//! (such as a `.git` folder) is touched.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `text` to `path` through a temporary file beside it, so a crash never leaves half a
/// file. Does nothing when the file already holds exactly this text.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("toml.tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}

/// Every `.toml` file under `dir`, relative to it, skipping hidden entries.
pub fn toml_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    walk(dir, Path::new(""), &mut out)?;
    Ok(out)
}

fn walk(base: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let Ok(entries) = fs::read_dir(base.join(rel)) else { return Ok(()) };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let child = rel.join(&name);
        if name.starts_with('.') {
            continue;
        }
        if entry.file_type()?.is_dir() {
            walk(base, &child, out)?;
        } else if name.ends_with(".toml") {
            out.push(child);
        }
    }
    Ok(())
}

/// Removes the directories under `dir` that are now empty, deepest first.
pub fn remove_empty_dirs(dir: &Path) -> io::Result<()> {
    let Ok(entries) = fs::read_dir(dir) else { return Ok(()) };
    for entry in entries.filter_map(Result::ok) {
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if !hidden && entry.file_type()?.is_dir() {
            remove_empty_dirs(&entry.path())?;
            // Fails, harmlessly, when something is still inside.
            let _ = fs::remove_dir(entry.path());
        }
    }
    Ok(())
}
