//! The result of the importers that keep the other tool's folders: a folder tree and a list
//! of what was left out.

use hostdeck_core::model::{Connection, Folder};

/// What a tree-shaped import found: the folders and connections, and what was left out.
#[derive(Debug, Default, PartialEq)]
pub struct ImportedTree {
    /// The top folder. Its name is empty; its sub-folders are the ones the tool had.
    pub root: Folder,
    /// One line for each thing not imported, saying which connection and why.
    pub skipped: Vec<String>,
}

impl ImportedTree {
    /// How many connections there are, in every folder.
    pub fn connection_count(&self) -> usize {
        count(&self.root)
    }

    /// Puts a connection in the folder at `path` (folder names from the top), making the
    /// folders that don't exist yet.
    pub(crate) fn add(&mut self, path: &[String], connection: Connection) {
        folder_at(&mut self.root, path).connections.push(connection);
    }

    /// Makes the folder at `path`, so that empty folders are kept too.
    pub(crate) fn add_folder(&mut self, path: &[String]) {
        folder_at(&mut self.root, path);
    }

    /// Notes something that wasn't imported.
    pub(crate) fn skip(&mut self, line: String) {
        self.skipped.push(line);
    }

    /// Adds another import: folders with the same name become one.
    pub(crate) fn merge(&mut self, other: ImportedTree) {
        merge_folder(&mut self.root, other.root);
        self.skipped.extend(other.skipped);
    }
}

/// The line that says a connection's saved passwords or passphrases were left out.
pub(crate) fn secret_skipped(name: &str) -> String {
    format!("{name}: its saved password isn't imported")
}

/// The folder at `path` under `root`, made if needed.
fn folder_at<'a>(root: &'a mut Folder, path: &[String]) -> &'a mut Folder {
    let Some((first, rest)) = path.split_first() else { return root };
    let index = match root.folders.iter().position(|f| f.name == *first) {
        Some(index) => index,
        None => {
            root.folders.push(Folder::new(first));
            root.folders.len() - 1
        }
    };
    folder_at(&mut root.folders[index], rest)
}

fn merge_folder(into: &mut Folder, from: Folder) {
    into.connections.extend(from.connections);
    for folder in from.folders {
        let name = [folder.name.clone()];
        merge_folder(folder_at(into, &name), folder);
    }
}

fn count(folder: &Folder) -> usize {
    folder.connections.len() + folder.folders.iter().map(count).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use hostdeck_core::model::Protocol;

    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn folders_are_made_once_and_merged_by_name() {
        let mut one = ImportedTree::default();
        one.add(&path(&["Work", "Web"]), Connection::new("a", Protocol::Ssh));
        let mut two = ImportedTree::default();
        two.add(&path(&["Work"]), Connection::new("b", Protocol::Ssh));
        two.add_folder(&path(&["Empty"]));
        two.skip("c: why".into());
        one.merge(two);
        let names: Vec<_> = one.root.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Work", "Empty"]);
        assert_eq!(one.root.folders[0].folders[0].connections[0].name, "a");
        assert_eq!(one.root.folders[0].connections[0].name, "b");
        assert_eq!((one.connection_count(), one.skipped.len()), (2, 1));
    }
}
