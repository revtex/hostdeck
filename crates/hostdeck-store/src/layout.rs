//! How the tree maps onto files, without touching the disk: one TOML file per connection, one
//! directory per folder, and the folder's own name and settings in `_folder.toml` inside it.
//!
//! ```text
//! connections/
//!   laptop.toml
//!   prod/
//!     _folder.toml
//!     web-1.toml
//! ```

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use hostdeck_core::model::{Connection, Folder, Settings};
use serde::{Deserialize, Serialize};

/// The file in each folder's directory that holds the folder's name and settings.
pub const FOLDER_FILE: &str = "_folder.toml";

/// What `_folder.toml` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FolderFile {
    pub name: String,
    pub settings: Settings,
}

/// Every file the tree needs, by path relative to the connections directory, with its text.
pub type Plan = BTreeMap<PathBuf, String>;

/// The files for a tree whose top folder is `root`.
pub fn plan(root: &Folder) -> Result<Plan, toml::ser::Error> {
    let mut plan = Plan::new();
    add_folder(root, Path::new(""), &mut plan)?;
    Ok(plan)
}

/// The files for a shared folder, relative to its own directory, its `_folder.toml` included.
pub fn plan_shared(folder: &Folder) -> Result<Plan, toml::ser::Error> {
    let mut plan = Plan::new();
    add_folder(folder, Path::new(""), &mut plan)?;
    let file = FolderFile { name: folder.name.clone(), settings: folder.settings.clone() };
    plan.insert(PathBuf::from(FOLDER_FILE), toml::to_string(&file)?);
    Ok(plan)
}

/// Adds the files for `folder` in `dir`; shared folders are left out, as they have their own.
fn add_folder(folder: &Folder, dir: &Path, plan: &mut Plan) -> Result<(), toml::ser::Error> {
    let mut used = HashSet::from([FOLDER_FILE.trim_end_matches(".toml").to_string()]);
    if !dir.as_os_str().is_empty() {
        let file = FolderFile { name: folder.name.clone(), settings: folder.settings.clone() };
        plan.insert(dir.join(FOLDER_FILE), toml::to_string(&file)?);
    }
    for connection in &folder.connections {
        let stem = unique(&slug(&connection.name), &mut used);
        plan.insert(dir.join(format!("{stem}.toml")), connection_text(connection)?);
    }
    for child in folder.folders.iter().filter(|f| f.shared.is_none()) {
        let name = unique(&slug(&child.name), &mut used);
        add_folder(child, &dir.join(name), plan)?;
    }
    Ok(())
}

/// A connection's file contents.
pub fn connection_text(connection: &Connection) -> Result<String, toml::ser::Error> {
    toml::to_string(connection)
}

/// A file or directory name for `name`: letters, digits, `-`, `_` and `.` kept (lower-cased),
/// anything else turned into `-`, never hidden, never empty.
pub fn slug(name: &str) -> String {
    let mapped: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' })
        .flat_map(char::to_lowercase)
        .collect();
    let trimmed = mapped.trim_start_matches('.').trim_matches('-');
    if trimmed.is_empty() { "unnamed".to_string() } else { trimmed.to_string() }
}

/// `stem`, or `stem-2`, `stem-3`… if it is taken in this directory. Records the result.
fn unique(stem: &str, used: &mut HashSet<String>) -> String {
    let name = (1..)
        .map(|n| if n == 1 { stem.to_string() } else { format!("{stem}-{n}") })
        .find(|candidate| !used.contains(candidate))
        .unwrap_or_default();
    used.insert(name.clone());
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostdeck_core::model::Protocol;

    fn tree() -> Folder {
        let mut prod = Folder::new("Prod / EU");
        prod.settings.user = Some("ops".into());
        prod.connections =
            vec![Connection::new("web 1", Protocol::Ssh), Connection::new("Web-1", Protocol::Ssh)];
        let mut root = Folder::new("");
        root.folders = vec![prod];
        root.connections = vec![Connection::new("_folder", Protocol::Local)];
        root
    }

    #[test]
    fn slugs_are_safe_file_names() {
        assert_eq!(slug("Web Server #1"), "web-server--1");
        assert_eq!(slug("..hidden"), "hidden");
        assert_eq!(slug(" / "), "unnamed");
        assert_eq!(slug("Ünïcode"), "ünïcode");
    }

    #[test]
    fn plan_has_a_file_per_connection_and_folder() {
        let plan = plan(&tree()).unwrap();
        let paths: Vec<_> = plan.keys().map(|p| p.to_string_lossy().into_owned()).collect();
        assert_eq!(
            paths,
            ["_folder-2.toml", "prod---eu/_folder.toml", "prod---eu/web-1-2.toml", "prod---eu/web-1.toml"]
        );
        assert!(plan[Path::new("prod---eu/_folder.toml")].contains("name = \"Prod / EU\""));
        assert!(plan[Path::new("prod---eu/_folder.toml")].contains("user = \"ops\""));
    }

    #[test]
    fn connection_text_round_trips() {
        let mut c = Connection::new("db", Protocol::Ssh);
        c.id = "abc".into();
        c.settings.port = Some(2222);
        let text = connection_text(&c).unwrap();
        assert_eq!(toml::from_str::<Connection>(&text).unwrap(), c);
        assert!(!text.contains("favourite"));
    }
}
