//! The whole connection tree and the edits the UI makes to it. A folder is found by its path
//! (the names from the top down); a connection by its id.

use crate::model::{Connection, Folder, Settings};

/// Folder names from the top of the tree down; empty for the top itself.
pub type FolderPath = Vec<String>;

/// Why an edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeError {
    NoSuchFolder,
    NoSuchConnection,
    EmptyName,
    NameTaken(String),
    /// A folder can't move into itself or one of its own subfolders.
    IntoItself,
    /// A shared folder stays at the top level.
    SharedStays,
}

impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TreeError::NoSuchFolder => write!(f, "that folder no longer exists"),
            TreeError::NoSuchConnection => write!(f, "that connection no longer exists"),
            TreeError::EmptyName => write!(f, "a name is needed"),
            TreeError::NameTaken(name) => {
                write!(f, "this folder already has a folder called \u{201c}{name}\u{201d}")
            }
            TreeError::IntoItself => write!(f, "a folder can't go inside itself"),
            TreeError::SharedStays => write!(f, "a shared folder stays at the top level"),
        }
    }
}

/// Every connection, in folders. The top folder has no name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub root: Folder,
}

impl Tree {
    /// The folder at `path`.
    pub fn folder(&self, path: &[String]) -> Option<&Folder> {
        path.iter().try_fold(&self.root, |f, name| f.folders.iter().find(|c| &c.name == name))
    }

    fn folder_mut(&mut self, path: &[String]) -> Result<&mut Folder, TreeError> {
        let mut folder = &mut self.root;
        for name in path {
            folder = folder.folders.iter_mut().find(|c| &c.name == name).ok_or(TreeError::NoSuchFolder)?;
        }
        Ok(folder)
    }

    /// Every connection with the path of its folder, folder by folder from the top.
    pub fn connections(&self) -> Vec<(FolderPath, &Connection)> {
        let mut out = Vec::new();
        collect(&self.root, &mut Vec::new(), &mut out);
        out
    }

    /// Every folder's path, the top (empty path) first, then depth-first in name order.
    pub fn folder_paths(&self) -> Vec<FolderPath> {
        let mut out = vec![Vec::new()];
        collect_paths(&self.root, &mut Vec::new(), &mut out);
        out
    }

    /// The id of the connection called `text`: its whole path (`prod/web/web-1`), or its name
    /// alone; capitals and small letters alike. The first match wins.
    pub fn named(&self, text: &str) -> Option<String> {
        let text = text.trim().trim_matches('/').to_lowercase();
        let full = |(path, c): &(FolderPath, &Connection)| {
            path.iter().chain([&c.name]).map(|n| n.to_lowercase()).collect::<Vec<_>>().join("/")
        };
        let all = self.connections();
        let found = all.iter().find(|entry| full(entry) == text);
        found.or_else(|| all.iter().find(|(_, c)| c.name.to_lowercase() == text)).map(|(_, c)| c.id.clone())
    }

    /// The connection with this id, and its folder's path.
    pub fn find(&self, id: &str) -> Option<(FolderPath, &Connection)> {
        self.connections().into_iter().find(|(_, c)| c.id == id)
    }

    /// The settings a connection in `path` ends up with: its own, then each folder's from the
    /// nearest out to the top.
    pub fn resolve(&self, path: &[String], own: &Settings) -> Settings {
        (0..=path.len())
            .rev()
            .filter_map(|depth| self.folder(&path[..depth]))
            .fold(own.clone(), |acc, folder| acc.inherit(&folder.settings))
    }

    /// Adds a connection to the folder at `path`.
    pub fn add_connection(&mut self, path: &[String], connection: Connection) -> Result<(), TreeError> {
        check_name(&connection.name)?;
        let folder = self.folder_mut(path)?;
        folder.connections.push(connection);
        folder.sort();
        Ok(())
    }

    /// The connection with this id, to change in place.
    pub fn connection_mut(&mut self, id: &str) -> Option<&mut Connection> {
        let (path, _) = self.find(id)?;
        self.folder_mut(&path).ok()?.connections.iter_mut().find(|c| c.id == id)
    }

    /// Takes the connection with this id out of the tree.
    pub fn remove_connection(&mut self, id: &str) -> Result<Connection, TreeError> {
        let (path, _) = self.find(id).ok_or(TreeError::NoSuchConnection)?;
        let folder = self.folder_mut(&path)?;
        let index = folder.connections.iter().position(|c| c.id == id).ok_or(TreeError::NoSuchConnection)?;
        Ok(folder.connections.remove(index))
    }

    /// Replaces the connection with the same id, moving it to the folder at `path`.
    pub fn put_connection(&mut self, path: &[String], connection: Connection) -> Result<(), TreeError> {
        check_name(&connection.name)?;
        self.folder(path).ok_or(TreeError::NoSuchFolder)?;
        self.remove_connection(&connection.id)?;
        // The name and the folder were checked above, so this can't fail.
        self.add_connection(path, connection)
    }

    /// Adds an empty folder called `name` inside the folder at `parent`.
    pub fn add_folder(&mut self, parent: &[String], name: &str) -> Result<FolderPath, TreeError> {
        check_name(name)?;
        let folder = self.folder_mut(parent)?;
        check_free(folder, name)?;
        folder.folders.push(Folder::new(name));
        folder.sort();
        Ok([parent, &[name.to_string()]].concat())
    }

    /// Renames the folder at `path` and replaces its settings; returns its new path.
    pub fn update_folder(
        &mut self,
        path: &[String],
        name: &str,
        settings: Settings,
    ) -> Result<FolderPath, TreeError> {
        check_name(name)?;
        let (last, parent_path) = path.split_last().ok_or(TreeError::NoSuchFolder)?;
        let parent = self.folder_mut(parent_path)?;
        if name != last {
            check_free(parent, name)?;
        }
        let folder = parent.folders.iter_mut().find(|f| &f.name == last).ok_or(TreeError::NoSuchFolder)?;
        folder.name = name.to_string();
        folder.settings = settings;
        parent.sort();
        Ok([parent_path, &[name.to_string()]].concat())
    }

    /// Takes the folder at `path`, with everything in it, out of the tree.
    pub fn remove_folder(&mut self, path: &[String]) -> Result<Folder, TreeError> {
        let (last, parent_path) = path.split_last().ok_or(TreeError::NoSuchFolder)?;
        let parent = self.folder_mut(parent_path)?;
        let index = parent.folders.iter().position(|f| &f.name == last).ok_or(TreeError::NoSuchFolder)?;
        Ok(parent.folders.remove(index))
    }

    /// Moves the folder at `path` into the folder at `to`; returns its new path.
    pub fn move_folder(&mut self, path: &[String], to: &[String]) -> Result<FolderPath, TreeError> {
        if to.starts_with(path) {
            return Err(TreeError::IntoItself);
        }
        let name = path.last().ok_or(TreeError::NoSuchFolder)?;
        if self.folder(path).is_some_and(|f| f.shared.is_some()) {
            return Err(TreeError::SharedStays);
        }
        check_free(self.folder(to).ok_or(TreeError::NoSuchFolder)?, name)?;
        let folder = self.remove_folder(path)?;
        let target = self.folder_mut(to)?;
        target.folders.push(folder);
        target.sort();
        Ok([to, std::slice::from_ref(name)].concat())
    }
}

fn collect<'a>(folder: &'a Folder, path: &mut FolderPath, out: &mut Vec<(FolderPath, &'a Connection)>) {
    out.extend(folder.connections.iter().map(|c| (path.clone(), c)));
    for child in &folder.folders {
        path.push(child.name.clone());
        collect(child, path, out);
        path.pop();
    }
}

fn collect_paths(folder: &Folder, path: &mut FolderPath, out: &mut Vec<FolderPath>) {
    for child in &folder.folders {
        path.push(child.name.clone());
        out.push(path.clone());
        collect_paths(child, path, out);
        path.pop();
    }
}

fn check_name(name: &str) -> Result<(), TreeError> {
    if name.trim().is_empty() { Err(TreeError::EmptyName) } else { Ok(()) }
}

fn check_free(parent: &Folder, name: &str) -> Result<(), TreeError> {
    match parent.folders.iter().any(|f| f.name == name) {
        true => Err(TreeError::NameTaken(name.to_string())),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    fn path(names: &[&str]) -> FolderPath {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn conn(id: &str, name: &str) -> Connection {
        Connection { id: id.into(), ..Connection::new(name, Protocol::Ssh) }
    }

    fn sample() -> Tree {
        let mut tree = Tree::default();
        tree.add_folder(&[], "prod").unwrap();
        tree.add_folder(&path(&["prod"]), "web").unwrap();
        tree.add_connection(&path(&["prod", "web"]), conn("1", "web-1")).unwrap();
        tree.add_connection(&[], conn("2", "laptop")).unwrap();
        tree
    }

    #[test]
    fn finds_connections_and_folders() {
        let tree = sample();
        assert_eq!(
            tree.find("1").map(|(p, c)| (p, c.name.clone())),
            Some((path(&["prod", "web"]), "web-1".into()))
        );
        assert!(tree.find("9").is_none());
        assert_eq!(tree.named("Prod/Web/web-1").as_deref(), Some("1"));
        assert_eq!(tree.named("WEB-1").as_deref(), Some("1"));
        assert_eq!(tree.named("/laptop").as_deref(), Some("2"));
        assert!(tree.named("web").is_none());
        assert_eq!(tree.connections().len(), 2);
        assert_eq!(tree.folder_paths(), vec![path(&[]), path(&["prod"]), path(&["prod", "web"])]);
    }

    #[test]
    fn settings_come_from_the_nearest_folder_first() {
        let mut tree = sample();
        let top = Settings { user: Some("ops".into()), port: Some(22), ..Settings::default() };
        tree.update_folder(&path(&["prod"]), "prod", top).unwrap();
        let near = Settings { port: Some(2222), ..Settings::default() };
        tree.update_folder(&path(&["prod", "web"]), "web", near).unwrap();
        let resolved = tree.resolve(&path(&["prod", "web"]), &Settings::default());
        assert_eq!((resolved.user.as_deref(), resolved.port), (Some("ops"), Some(2222)));
    }

    #[test]
    fn put_moves_and_replaces() {
        let mut tree = sample();
        tree.put_connection(&path(&["prod"]), conn("2", "laptop-2")).unwrap();
        assert_eq!(
            tree.find("2").map(|(p, c)| (p, c.name.clone())),
            Some((path(&["prod"]), "laptop-2".into()))
        );
        assert_eq!(tree.put_connection(&path(&["nope"]), conn("2", "x")), Err(TreeError::NoSuchFolder));
        assert_eq!(tree.put_connection(&[], conn("9", "x")), Err(TreeError::NoSuchConnection));
        assert_eq!(tree.put_connection(&[], conn("2", " ")), Err(TreeError::EmptyName));
    }

    #[test]
    fn folders_keep_unique_names() {
        let mut tree = sample();
        assert_eq!(tree.add_folder(&[], "prod"), Err(TreeError::NameTaken("prod".into())));
        assert_eq!(tree.add_folder(&[], ""), Err(TreeError::EmptyName));
        tree.add_folder(&[], "test").unwrap();
        let renamed = tree.update_folder(&path(&["test"]), "prod", Settings::default());
        assert_eq!(renamed, Err(TreeError::NameTaken("prod".into())));
    }

    #[test]
    fn folders_move_but_not_into_themselves() {
        let mut tree = sample();
        tree.add_folder(&[], "old").unwrap();
        assert_eq!(tree.move_folder(&path(&["prod"]), &path(&["prod", "web"])), Err(TreeError::IntoItself));
        assert_eq!(tree.move_folder(&path(&["prod"]), &path(&["old"])), Ok(path(&["old", "prod"])));
        assert!(tree.find("1").is_some_and(|(p, _)| p == path(&["old", "prod", "web"])));
        tree.add_folder(&[], "team").unwrap();
        tree.folder_mut(&path(&["team"])).unwrap().shared = Some("/srv/team".into());
        assert_eq!(tree.move_folder(&path(&["team"]), &path(&["old"])), Err(TreeError::SharedStays));
    }

    #[test]
    fn removing_takes_things_out() {
        let mut tree = sample();
        assert_eq!(tree.remove_connection("2").map(|c| c.name), Ok("laptop".into()));
        assert_eq!(tree.remove_folder(&path(&["prod"])).map(|f| f.folders.len()), Ok(1));
        assert!(tree.connections().is_empty());
        assert_eq!(tree.remove_folder(&[]), Err(TreeError::NoSuchFolder));
        assert_eq!(
            TreeError::NameTaken("a".into()).to_string(),
            "this folder already has a folder called \u{201c}a\u{201d}"
        );
    }
}
