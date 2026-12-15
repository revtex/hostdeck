//! What a sidebar row stands for, as a string key (GTK list models hold strings), and the icon
//! each protocol shows. Plain functions, tested without a display.

use hostdeck_core::model::{Folder, Protocol};
use hostdeck_core::tree::FolderPath;

/// Separates the parts of a key; never typed in a name.
const SEP: char = '\u{1f}';

/// A row: a folder by path, or a connection by id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Folder(FolderPath),
    Connection(String),
}

impl Item {
    pub fn key(&self) -> String {
        match self {
            Item::Folder(path) => std::iter::once("f")
                .chain(path.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(&SEP.to_string()),
            Item::Connection(id) => format!("c{SEP}{id}"),
        }
    }

    pub fn from_key(key: &str) -> Option<Item> {
        let mut parts = key.split(SEP);
        match parts.next()? {
            "f" => Some(Item::Folder(parts.map(String::from).collect())),
            "c" => parts.next().map(|id| Item::Connection(id.to_string())),
            _ => None,
        }
    }
}

/// The keys of a folder's contents: subfolders first, then connections, as the folder orders them.
pub fn child_keys(folder: &Folder, path: &[String]) -> Vec<String> {
    let folders = folder.folders.iter().map(|f| Item::Folder([path, std::slice::from_ref(&f.name)].concat()));
    let connections = folder.connections.iter().map(|c| Item::Connection(c.id.clone()));
    folders.chain(connections).map(|item| item.key()).collect()
}

/// How a folder is named in menus: its path, or "Top level".
pub fn folder_label(path: &[String]) -> String {
    if path.is_empty() { "Top level".to_string() } else { path.join(" / ") }
}

/// The symbolic icon for a protocol, in the order of [`Protocol::ALL`].
const ICONS: [&str; 10] = [
    "utilities-terminal-symbolic",
    "network-server-symbolic",
    "network-wired-symbolic",
    "media-removable-symbolic",
    "network-wireless-symbolic",
    "computer-symbolic",
    "video-display-symbolic",
    "folder-remote-symbolic",
    "package-x-generic-symbolic",
    "application-x-addon-symbolic",
];

pub fn protocol_icon(protocol: Protocol) -> &'static str {
    ICONS[protocol.index()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostdeck_core::model::Connection;

    #[test]
    fn keys_round_trip() {
        for item in [
            Item::Folder(vec![]),
            Item::Folder(vec!["a b".into(), "c/d".into()]),
            Item::Connection("123".into()),
        ] {
            assert_eq!(Item::from_key(&item.key()), Some(item));
        }
        assert_eq!(Item::from_key("x"), None);
        assert_eq!(Item::from_key("c"), None);
    }

    #[test]
    fn folders_come_before_connections() {
        let mut root = Folder::new("");
        root.folders = vec![Folder::new("f")];
        let mut c = Connection::new("c", Protocol::Ssh);
        c.id = "1".into();
        root.connections = vec![c];
        let keys: Vec<_> = child_keys(&root, &[]).iter().filter_map(|k| Item::from_key(k)).collect();
        assert_eq!(keys, vec![Item::Folder(vec!["f".into()]), Item::Connection("1".into())]);
    }

    #[test]
    fn folder_labels() {
        assert_eq!(folder_label(&[]), "Top level");
        assert_eq!(folder_label(&["a".into(), "b".into()]), "a / b");
    }

    #[test]
    fn every_protocol_has_an_icon() {
        assert!(Protocol::ALL.iter().all(|p| protocol_icon(*p).ends_with("-symbolic")));
    }
}
