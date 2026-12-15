//! Hostdeck store: connections and app settings as readable TOML files in the config folder
//! (`~/.config/hostdeck`, or the test run's folder). Secrets are never written here.
//!
//! ```text
//! settings.toml      app settings
//! credentials.toml   credential profiles (names, users, key files; never passwords)
//! macros.toml        recorded macros
//! clusters.toml      connections opened together
//! templates.toml     starting points for new connections
//! connections/       the connection tree (see `layout`)
//! ```
//!
//! A shared folder (see `AppSettings::shared_folders`) is a directory elsewhere laid out like
//! `connections/`, with the folder's own `_folder.toml` at its top.

mod export;
mod files;
mod ids;
pub mod layout;
mod load;

use std::fmt;
use std::path::{Path, PathBuf};

use hostdeck_core::app_settings::AppSettings;
use hostdeck_core::automation::{Cluster, Macro};
use hostdeck_core::credentials::CredentialProfile;
use hostdeck_core::model::Connection;
use hostdeck_core::naming;
use hostdeck_core::tree::Tree;

pub use export::export_folder;
pub use ids::new_id;

/// A file that couldn't be written or read, and why.
#[derive(Debug)]
pub struct StoreError {
    pub path: PathBuf,
    pub message: String,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

impl std::error::Error for StoreError {}

fn error(path: &Path, message: impl fmt::Display) -> StoreError {
    StoreError { path: path.to_path_buf(), message: message.to_string() }
}

/// The tree read from disk, with a message for each file that had to be skipped.
#[derive(Debug, Default)]
pub struct LoadedTree {
    pub tree: Tree,
    pub problems: Vec<String>,
}

/// The files in one config folder.
#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
}

impl Default for Store {
    /// The user's config folder, or the test run's.
    fn default() -> Self {
        Store::at(naming::config_dir())
    }
}

impl Store {
    pub fn at(dir: PathBuf) -> Store {
        Store { dir }
    }

    fn connections_dir(&self) -> PathBuf {
        self.dir.join("connections")
    }

    fn settings_file(&self) -> PathBuf {
        self.dir.join("settings.toml")
    }

    fn credentials_file(&self) -> PathBuf {
        self.dir.join("credentials.toml")
    }

    fn macros_file(&self) -> PathBuf {
        self.dir.join("macros.toml")
    }

    fn clusters_file(&self) -> PathBuf {
        self.dir.join("clusters.toml")
    }

    fn templates_file(&self) -> PathBuf {
        self.dir.join("templates.toml")
    }

    /// Reads the macros, like [`Store::load_settings`]; each gets an id of its own.
    pub fn load_macros(&self) -> (Vec<Macro>, Option<String>) {
        let (file, problem) = read_toml::<MacrosFile>(&self.macros_file());
        let mut macros = file.macros;
        ids::ensure_each(macros.iter_mut().map(|m| &mut m.id));
        (macros, problem)
    }

    pub fn save_macros(&self, macros: &[Macro]) -> Result<(), StoreError> {
        write_toml(&self.macros_file(), &MacrosFile { macros: macros.to_vec() })
    }

    /// Reads the clusters, like [`Store::load_settings`]; each gets an id of its own.
    pub fn load_clusters(&self) -> (Vec<Cluster>, Option<String>) {
        let (file, problem) = read_toml::<ClustersFile>(&self.clusters_file());
        let mut clusters = file.cluster;
        ids::ensure_each(clusters.iter_mut().map(|c| &mut c.id));
        (clusters, problem)
    }

    pub fn save_clusters(&self, clusters: &[Cluster]) -> Result<(), StoreError> {
        write_toml(&self.clusters_file(), &ClustersFile { cluster: clusters.to_vec() })
    }

    /// Reads the templates for new connections, like [`Store::load_settings`]; each gets an id.
    pub fn load_templates(&self) -> (Vec<Connection>, Option<String>) {
        let (file, problem) = read_toml::<TemplatesFile>(&self.templates_file());
        let mut templates = file.template;
        ids::ensure_each(templates.iter_mut().map(|t| &mut t.id));
        (templates, problem)
    }

    pub fn save_templates(&self, templates: &[Connection]) -> Result<(), StoreError> {
        write_toml(&self.templates_file(), &TemplatesFile { template: templates.to_vec() })
    }

    /// Reads the connection tree, with the `shared` directories as folders at the top.
    /// Connections without an id, or with a copied one, get a new id.
    pub fn load_tree(&self, shared: &[String]) -> LoadedTree {
        let mut loaded = load::load(&self.connections_dir());
        shared.iter().for_each(|dir| load::mount(&mut loaded, Path::new(dir)));
        loaded.root.sort();
        let mut tree = Tree { root: loaded.root };
        ids::ensure_ids(&mut tree.root);
        LoadedTree { tree, problems: loaded.problems }
    }

    /// Writes the tree, each shared folder to its own directory: changed files are replaced,
    /// and connection and folder files it no longer needs are removed. Connections without an
    /// id get one first.
    pub fn save_tree(&self, tree: &mut Tree) -> Result<(), StoreError> {
        ids::ensure_ids(&mut tree.root);
        let dir = self.connections_dir();
        save_dir(&dir, layout::plan(&tree.root).map_err(|e| error(&dir, e))?)?;
        for folder in &tree.root.folders {
            if let Some(shared) = folder.shared.as_deref().map(Path::new) {
                save_dir(shared, layout::plan_shared(folder).map_err(|e| error(shared, e))?)?;
            }
        }
        Ok(())
    }

    /// Reads the app settings; defaults when there is no file yet. A file that can't be read
    /// gives the defaults and the reason.
    pub fn load_settings(&self) -> (AppSettings, Option<String>) {
        let (settings, problem) = read_toml::<AppSettings>(&self.settings_file());
        (settings.sanitised(), problem)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), StoreError> {
        write_toml(&self.settings_file(), settings)
    }

    /// Reads the credential profiles, like [`Store::load_settings`]. Profiles without an id,
    /// or with a copied one, get a new id.
    pub fn load_profiles(&self) -> (Vec<CredentialProfile>, Option<String>) {
        let (file, problem) = read_toml::<CredentialsFile>(&self.credentials_file());
        let mut profiles = file.profile;
        ids::ensure_profile_ids(&mut profiles);
        (profiles, problem)
    }

    pub fn save_profiles(&self, profiles: &[CredentialProfile]) -> Result<(), StoreError> {
        write_toml(&self.credentials_file(), &CredentialsFile { profile: profiles.to_vec() })
    }
}

/// `credentials.toml`: a list of `[[profile]]` tables.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CredentialsFile {
    profile: Vec<CredentialProfile>,
}

/// `macros.toml`: a list of `[[macro]]` tables.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct MacrosFile {
    #[serde(rename = "macro")]
    macros: Vec<Macro>,
}

/// `clusters.toml`: a list of `[[cluster]]` tables.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ClustersFile {
    cluster: Vec<Cluster>,
}

/// `templates.toml`: a list of `[[template]]` tables, each a connection.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct TemplatesFile {
    template: Vec<Connection>,
}

/// Writes `plan` into `dir`, then removes the connection and folder files it doesn't hold.
/// Other files, even `.toml` ones, are left alone.
fn save_dir(dir: &Path, plan: layout::Plan) -> Result<(), StoreError> {
    for (rel, text) in &plan {
        let path = dir.join(rel);
        files::write_atomic(&path, text).map_err(|e| error(&path, e))?;
    }
    let existing = files::toml_files(dir).map_err(|e| error(dir, e))?;
    for path in existing.iter().filter(|rel| !plan.contains_key(*rel)).map(|rel| dir.join(rel)) {
        if load::is_ours(&path) {
            std::fs::remove_file(&path).map_err(|e| error(&path, e))?;
        }
    }
    files::remove_empty_dirs(dir).map_err(|e| error(dir, e))
}

/// Reads a TOML file; the default when it doesn't exist, and the default plus the reason when
/// it can't be read.
fn read_toml<T: Default + serde::de::DeserializeOwned>(path: &Path) -> (T, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => match toml::from_str::<T>(&text) {
            Ok(value) => (value, None),
            Err(e) => (T::default(), Some(error(path, e.message()).to_string())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (T::default(), None),
        Err(e) => (T::default(), Some(error(path, e).to_string())),
    }
}

fn write_toml<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    let text = toml::to_string(value).map_err(|e| error(path, e))?;
    files::write_atomic(path, &text).map_err(|e| error(path, e))
}

#[cfg(test)]
mod tests;
