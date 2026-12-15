//! Finding connections as you type: every word of the query has to appear somewhere in the
//! connection's name, folders, address, protocol or tags, ignoring case.

use crate::model::Connection;
use crate::tree::{FolderPath, Tree};

/// The connections that match `query`, by name. An empty query matches nothing.
pub fn search<'a>(tree: &'a Tree, query: &str) -> Vec<(FolderPath, &'a Connection)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<_> = tree
        .connections()
        .into_iter()
        .filter(|(path, c)| {
            let text = haystack(tree, path, c);
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .collect();
    found.sort_by_key(|(_, c)| c.name.to_lowercase());
    found
}

/// Whether every word of `query` appears in `text`, ignoring case; an empty query matches all.
/// The command palette filters with this.
pub fn words_match(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    query.split_whitespace().all(|word| text.contains(&word.to_lowercase()))
}

/// Everything a query can match, lower-cased, in one string.
fn haystack(tree: &Tree, path: &[String], connection: &Connection) -> String {
    let settings = tree.resolve(path, &connection.settings);
    let parts = [
        connection.name.as_str(),
        connection.protocol.label(),
        &connection.address(&settings),
        &path.join(" "),
        &connection.tags.join(" "),
    ];
    parts.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_must_appear() {
        assert!(words_match("", "anything"));
        assert!(words_match("SPL ri", "Split Right"));
        assert!(!words_match("split up", "Split Right"));
    }
    use crate::model::{Protocol, Settings};

    fn tree() -> Tree {
        let mut tree = Tree::default();
        tree.add_folder(&[], "Prod").unwrap();
        let mut web = Connection::new("web-1", Protocol::Ssh);
        web.settings = Settings { host: Some("10.0.0.5".into()), ..Settings::default() };
        web.tags = vec!["nginx".into()];
        tree.add_connection(&["Prod".to_string()], web).unwrap();
        tree.add_connection(&[], Connection::new("Router console", Protocol::Serial)).unwrap();
        tree
    }

    fn names(tree: &Tree, query: &str) -> Vec<String> {
        search(tree, query).into_iter().map(|(_, c)| c.name.clone()).collect()
    }

    #[test]
    fn every_word_must_match_somewhere() {
        let tree = tree();
        assert_eq!(names(&tree, "prod web"), vec!["web-1"]);
        assert_eq!(names(&tree, "NGINX 10.0"), vec!["web-1"]);
        assert_eq!(names(&tree, "serial"), vec!["Router console"]);
        assert!(names(&tree, "prod serial").is_empty());
    }

    #[test]
    fn empty_query_finds_nothing() {
        assert!(names(&tree(), "  ").is_empty());
    }
}
