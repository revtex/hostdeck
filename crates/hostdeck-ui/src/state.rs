//! What the window works on: the connection tree, the app settings and the store that keeps
//! them on disk. Shared by the window's parts as `Rc<RefCell<State>>`.

use hostdeck_core::app_settings::AppSettings;
use hostdeck_core::model::{Connection, Protocol, Settings};
use hostdeck_core::tree::{FolderPath, Tree};
use hostdeck_store::Store;

pub struct State {
    pub store: Store,
    pub tree: Tree,
    pub settings: AppSettings,
}

/// The state as read at start-up, and what couldn't be read.
pub struct Loaded {
    pub state: State,
    pub problems: Vec<String>,
}

/// What a terminal pane runs, so a split can start the same thing again.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub title: String,
    pub protocol: Protocol,
    /// The connection's settings with everything inherited filled in.
    pub settings: Settings,
}

impl State {
    /// Reads everything from the store, with a message for whatever couldn't be read.
    pub fn load(store: Store) -> Loaded {
        let loaded = store.load_tree();
        let (settings, settings_problem) = store.load_settings();
        let mut problems = loaded.problems;
        problems.extend(settings_problem);
        Loaded { state: State { store, tree: loaded.tree, settings }, problems }
    }

    /// The spec for opening a saved connection.
    pub fn spec(&self, id: &str) -> Option<Spec> {
        let (path, connection) = self.tree.find(id)?;
        Some(spec_for(connection, &self.tree.resolve(&path, &connection.settings)))
    }

    /// Saves the tree, so the change is on disk before anything else happens.
    pub fn save_tree(&mut self) -> Result<(), String> {
        self.store.save_tree(&mut self.tree).map_err(|e| e.to_string())
    }

    pub fn save_settings(&self) -> Result<(), String> {
        self.store.save_settings(&self.settings).map_err(|e| e.to_string())
    }

    /// The folder a connection is in, or the top.
    pub fn folder_of(&self, id: &str) -> FolderPath {
        self.tree.find(id).map(|(path, _)| path).unwrap_or_default()
    }
}

/// The spec for a connection whose settings are already resolved.
pub fn spec_for(connection: &Connection, settings: &Settings) -> Spec {
    Spec { title: connection.name.clone(), protocol: connection.protocol, settings: settings.clone() }
}

/// A local shell with no settings.
pub fn local_spec() -> Spec {
    Spec { title: "Local shell".into(), protocol: Protocol::Local, settings: Settings::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_fills_in_inherited_settings() {
        let mut tree = Tree::default();
        tree.add_folder(&[], "work").unwrap();
        let folder = vec!["work".to_string()];
        let dir = Settings { working_dir: Some("/srv".into()), ..Settings::default() };
        tree.update_folder(&folder, "work", dir).unwrap();
        let mut c = Connection::new("shell", Protocol::Local);
        c.id = "1".into();
        tree.add_connection(&folder, c).unwrap();
        let state = State { store: Store::at("/nonexistent".into()), tree, settings: AppSettings::default() };
        let spec = state.spec("1").unwrap();
        assert_eq!((spec.title.as_str(), spec.settings.working_dir.as_deref()), ("shell", Some("/srv")));
        assert_eq!(state.folder_of("1"), folder);
        assert_eq!(state.folder_of("2"), FolderPath::new());
        assert!(state.spec("2").is_none());
        assert_eq!(local_spec().protocol, Protocol::Local);
    }
}
