//! What the window works on: the connection tree, credential profiles, the app settings, macros,
//! clusters and the store that keeps them on disk. Shared by the window's parts as `Rc<RefCell<State>>`.

use hostdeck_core::app_settings::AppSettings;
use hostdeck_core::automation::{Cluster, Macro};
use hostdeck_core::credentials::CredentialProfile;
use hostdeck_core::model::{Connection, Protocol, Settings};
use hostdeck_core::rdp_plan::{self, RdpPlan};
use hostdeck_core::ssh_plan::{self, Context, SshPlan, Target};
use hostdeck_core::tree::{FolderPath, Tree};
use hostdeck_core::vnc_plan::{self, VncPlan};
use hostdeck_store::Store;

pub struct State {
    pub store: Store,
    pub tree: Tree,
    pub settings: AppSettings,
    pub profiles: Vec<CredentialProfile>,
    pub macros: Vec<Macro>,
    pub clusters: Vec<Cluster>,
    /// Saved starting points for new connections.
    pub templates: Vec<Connection>,
}

/// The state as read at start-up, and what couldn't be read.
pub struct Loaded {
    pub state: State,
    pub problems: Vec<String>,
}

/// What a terminal pane runs, so a split can start the same thing again.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// The saved connection's id; `None` for quick connect and local shells.
    pub id: Option<String>,
    pub title: String,
    pub protocol: Protocol,
    /// The connection's settings with everything inherited filled in.
    pub settings: Settings,
}

impl Spec {
    /// The connection, as plans take it.
    pub fn target(&self) -> Target<'_> {
        Target { id: self.id.as_deref(), name: &self.title, settings: &self.settings }
    }
}

impl State {
    /// Reads everything from the store, with a message for whatever couldn't be read.
    pub fn load(store: Store) -> Loaded {
        let (settings, settings_problem) = store.load_settings();
        let loaded = store.load_tree(&settings.shared_folders);
        let (profiles, profiles_problem) = store.load_profiles();
        let (macros, macros_problem) = store.load_macros();
        let (clusters, clusters_problem) = store.load_clusters();
        let (templates, templates_problem) = store.load_templates();
        let mut problems = loaded.problems;
        let more = [settings_problem, profiles_problem, macros_problem, clusters_problem, templates_problem];
        problems.extend(more.into_iter().flatten());
        let tree = loaded.tree;
        Loaded { state: State { store, tree, settings, profiles, macros, clusters, templates }, problems }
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

    pub fn save_profiles(&self) -> Result<(), String> {
        self.store.save_profiles(&self.profiles).map_err(|e| e.to_string())
    }

    pub fn save_macros(&self) -> Result<(), String> {
        self.store.save_macros(&self.macros).map_err(|e| e.to_string())
    }

    pub fn save_clusters(&self) -> Result<(), String> {
        self.store.save_clusters(&self.clusters).map_err(|e| e.to_string())
    }

    pub fn save_templates(&self) -> Result<(), String> {
        self.store.save_templates(&self.templates).map_err(|e| e.to_string())
    }

    /// What an SSH pane has to do for `spec`, or what is missing.
    pub fn ssh_plan(&self, spec: &Spec) -> Result<SshPlan, String> {
        ssh_plan::plan(&self.context(), &spec.target())
    }

    /// What a VNC pane has to do for `spec`, or what is missing.
    pub fn vnc_plan(&self, spec: &Spec) -> Result<VncPlan, String> {
        vnc_plan::plan(&self.context(), &spec.target())
    }

    pub fn rdp_plan(&self, spec: &Spec) -> Result<RdpPlan, String> {
        rdp_plan::plan(&self.context(), &spec.target())
    }

    fn context(&self) -> Context<'_> {
        Context { tree: &self.tree, profiles: &self.profiles, default_proxy: self.settings.proxy.as_deref() }
    }

    /// The folder a connection is in, or the top.
    pub fn folder_of(&self, id: &str) -> FolderPath {
        self.tree.find(id).map(|(path, _)| path).unwrap_or_default()
    }
}

/// The spec for a connection whose settings are already resolved.
pub fn spec_for(connection: &Connection, settings: &Settings) -> Spec {
    Spec {
        id: Some(connection.id.clone()).filter(|id| !id.is_empty()),
        title: connection.name.clone(),
        protocol: connection.protocol,
        settings: settings.clone(),
    }
}

/// A local shell with no settings.
pub fn local_spec() -> Spec {
    Spec { id: None, title: "Local shell".into(), protocol: Protocol::Local, settings: Settings::default() }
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
        let store = Store::at("/nonexistent".into());
        let state = State {
            store,
            tree,
            settings: AppSettings::default(),
            profiles: Vec::new(),
            macros: Vec::new(),
            clusters: Vec::new(),
            templates: Vec::new(),
        };
        let spec = state.spec("1").unwrap();
        assert_eq!(spec.id.as_deref(), Some("1"));
        assert!(state.ssh_plan(&spec).unwrap_err().contains("no host"));
        assert_eq!((spec.title.as_str(), spec.settings.working_dir.as_deref()), ("shell", Some("/srv")));
        assert_eq!(state.folder_of("1"), folder);
        assert_eq!(state.folder_of("2"), FolderPath::new());
        assert!(state.spec("2").is_none());
        assert_eq!(local_spec().protocol, Protocol::Local);
    }
}
