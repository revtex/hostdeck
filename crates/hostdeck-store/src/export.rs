//! Exporting a folder: a copy of it, its subfolders and connections, written into a new
//! directory laid out as a shared folder is (its own `_folder.toml` included), so it can be
//! shared, copied into another Hostdeck's connections, or kept. Connection files never hold
//! secrets, so neither does an export.

use std::path::{Path, PathBuf};

use hostdeck_core::model::Folder;

use crate::{StoreError, error, files, layout};

/// Writes `folder` into a new directory in `parent`, named after it (`name-2` and so on when
/// that is taken), and returns the directory.
pub fn export_folder(folder: &Folder, parent: &Path) -> Result<PathBuf, StoreError> {
    let dir = free_dir(parent, &layout::slug(&folder.name));
    let plan = layout::plan_shared(folder).map_err(|e| error(&dir, e))?;
    for (rel, text) in &plan {
        let path = dir.join(rel);
        files::write_atomic(&path, text).map_err(|e| error(&path, e))?;
    }
    Ok(dir)
}

/// `parent/name`, or `parent/name-2`, `-3`… the first that doesn't exist yet.
fn free_dir(parent: &Path, name: &str) -> PathBuf {
    (1..)
        .map(|n| if n == 1 { name.to_string() } else { format!("{name}-{n}") })
        .map(|name| parent.join(name))
        .find(|dir| !dir.exists())
        .unwrap_or_else(|| parent.join(name))
}
