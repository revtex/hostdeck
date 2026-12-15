//! Which connections use which key file: through their own settings, their folders' and their
//! credential profile, as a login would; and pointing those that name a key file that isn't on
//! this computer (such as a Windows path from imported sessions) at another one.

use std::collections::BTreeMap;

use crate::credentials::{self, CredentialProfile};
use crate::model::{Folder, Protocol, Settings};
use crate::tree::Tree;

/// Turns a key file path as written (`~/.ssh/web`) into the file it means.
pub type Expand<'a> = &'a dyn Fn(&str) -> String;

/// The SSH connections by the key file they log in with.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct KeyUses {
    /// Connection ids by key file (expanded), in tree order.
    pub by_file: BTreeMap<String, Vec<String>>,
    /// Connections that set no key file, so they try the agent and the default keys.
    pub keyless: Vec<String>,
}

impl KeyUses {
    /// The connections that log in with the key file `path` (expanded).
    pub fn of(&self, path: &str) -> &[String] {
        self.by_file.get(path).map(Vec::as_slice).unwrap_or_default()
    }
}

/// Whether connections of `protocol` log in over SSH with a key file.
pub fn uses_keys(protocol: Protocol) -> bool {
    matches!(protocol, Protocol::Ssh | Protocol::Mosh)
}

/// Every SSH connection's key file, as it logs in.
pub fn key_uses(tree: &Tree, profiles: &[CredentialProfile], expand: Expand) -> KeyUses {
    let mut uses = KeyUses::default();
    for (path, connection) in tree.connections().into_iter().filter(|(_, c)| uses_keys(c.protocol)) {
        let settings = credentials::apply(&tree.resolve(&path, &connection.settings), profiles);
        match settings.identity_file.as_deref() {
            Some(file) => uses.by_file.entry(expand(file)).or_default().push(connection.id.clone()),
            None => uses.keyless.push(connection.id.clone()),
        }
    }
    uses
}

/// Points every connection, folder and profile that names the key file `old` (expanded) at
/// `new`; how many settings it changed.
pub fn repoint(
    (root, profiles): (&mut Folder, &mut [CredentialProfile]),
    (old, new): (&str, &str),
    expand: Expand,
) -> usize {
    let mut changed = 0;
    let mut swap = |file: &mut Option<String>| {
        if file.as_deref().is_some_and(|f| expand(f) == old) {
            *file = Some(new.to_string());
            changed += 1;
        }
    };
    visit(root, &mut |settings| swap(&mut settings.identity_file));
    profiles.iter_mut().for_each(|profile| swap(&mut profile.identity_file));
    changed
}

fn visit(folder: &mut Folder, each: &mut dyn FnMut(&mut Settings)) {
    each(&mut folder.settings);
    folder.connections.iter_mut().for_each(|c| each(&mut c.settings));
    folder.folders.iter_mut().for_each(|f| visit(f, each));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Connection;

    fn expand(path: &str) -> String {
        path.replace('~', "/h")
    }

    fn conn(name: &str, protocol: Protocol) -> Connection {
        Connection { id: name.to_string(), ..Connection::new(name, protocol) }
    }

    fn sample() -> (Tree, Vec<CredentialProfile>) {
        let mut tree = Tree::default();
        tree.add_folder(&[], "Office").unwrap();
        tree.root.folders[0].settings.identity_file = Some(r"C:\keys\db.ppk".into());
        let office = ["Office".to_string()];
        tree.add_connection(&office, conn("db", Protocol::Ssh)).unwrap();
        let mut own = conn("web", Protocol::Ssh);
        own.settings.identity_file = Some("~/.ssh/web".into());
        tree.add_connection(&office, own).unwrap();
        let mut profiled = conn("ops", Protocol::Mosh);
        profiled.settings.credentials = Some("p1".into());
        tree.add_connection(&[], profiled).unwrap();
        tree.add_connection(&[], conn("plain", Protocol::Ssh)).unwrap();
        tree.add_connection(&[], conn("desk", Protocol::Rdp)).unwrap();
        let profile = CredentialProfile {
            id: "p1".into(),
            identity_file: Some("/h/.ssh/web".into()),
            ..Default::default()
        };
        (tree, vec![profile])
    }

    fn names(tree: &Tree, ids: &[String]) -> Vec<String> {
        ids.iter().filter_map(|id| tree.find(id)).map(|(_, c)| c.name.clone()).collect()
    }

    #[test]
    fn connections_use_their_folders_and_profiles_keys() {
        let (tree, profiles) = sample();
        let uses = key_uses(&tree, &profiles, &expand);
        assert_eq!(names(&tree, uses.of(r"C:\keys\db.ppk")), ["db"]);
        assert_eq!(names(&tree, uses.of("/h/.ssh/web")), ["ops", "web"]);
        assert_eq!(names(&tree, &uses.keyless), ["plain"]);
        assert!(uses.of("/nowhere").is_empty());
    }

    #[test]
    fn a_missing_key_is_replaced_everywhere_it_is_named() {
        let (mut tree, mut profiles) = sample();
        let changed = repoint((&mut tree.root, &mut profiles), (r"C:\keys\db.ppk", "~/.ssh/db"), &expand);
        assert_eq!(changed, 1);
        assert_eq!(repoint((&mut tree.root, &mut profiles), ("/h/.ssh/web", "~/.ssh/new"), &expand), 2);
        let uses = key_uses(&tree, &profiles, &expand);
        assert_eq!(names(&tree, uses.of("/h/.ssh/new")), ["ops", "web"]);
        assert_eq!(names(&tree, uses.of("/h/.ssh/db")), ["db"]);
    }
}
