//! Import Connections…: files from Ásbrú, MobaXterm, Remmina or PuTTY, read by
//! `hostdeck-import`, each tool's connections added as a new folder at the top of the tree.
//! Saved passwords are never imported; what was left out is listed afterwards.

use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::model::Folder;
use hostdeck_core::tree::{Tree, TreeError};
use hostdeck_import::Format;

use crate::ui::Ui;

/// Files of one format, as `(file name, text)` pairs.
type Group = (Format, Vec<(String, String)>);

/// How many left-out lines the summary shows; the rest go to the terminal output.
const SHOWN_SKIPPED: usize = 12;

pub fn show(ui: &Rc<Ui>) {
    let dialog = gtk::FileDialog::builder().title("Import Connections").modal(true).build();
    let (weak, window) = (Rc::downgrade(ui), ui.window.clone());
    glib::spawn_future_local(async move {
        let Ok(chosen) = dialog.open_multiple_future(Some(&window)).await else { return };
        let paths: Vec<PathBuf> = chosen.iter::<gio::File>().filter_map(|f| f.ok()?.path()).collect();
        if let Some(ui) = weak.upgrade() {
            import_paths(&ui, &paths);
        }
    });
}

/// What one Import found, for the summary.
#[derive(Default)]
struct Outcome {
    /// One line per tool: how many connections went into which folder, or why it stopped.
    done: Vec<String>,
    /// What each tool's import left out, `NAME: why`.
    skipped: Vec<String>,
    /// Files no importer takes.
    unknown: Vec<String>,
}

fn import_paths(ui: &Rc<Ui>, paths: &[PathBuf]) {
    let (groups, unknown) = group(paths.iter().map(read).collect());
    let mut outcome = Outcome { unknown, ..Outcome::default() };
    for (format, files) in groups {
        add(ui, (format, &files), &mut outcome);
    }
    ui.tree_changed();
    report(ui, &outcome);
}

/// A file's name, and its text (or nothing when it can't be read).
fn read(path: &PathBuf) -> (String, Option<String>) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (name, std::fs::read(path).ok().map(|bytes| hostdeck_import::decode(&bytes)))
}

/// The files by the tool that wrote them, and the names of the ones no importer takes.
fn group(files: Vec<(String, Option<String>)>) -> (Vec<Group>, Vec<String>) {
    let (mut groups, mut unknown): (Vec<Group>, Vec<String>) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let Some((format, text)) = text.and_then(|t| Some((hostdeck_import::detect(&name, &t)?, t))) else {
            unknown.push(name);
            continue;
        };
        match groups.iter_mut().find(|(f, _)| *f == format) {
            Some((_, files)) => files.push((name, text)),
            None => groups.push((format, vec![(name, text)])),
        }
    }
    (groups, unknown)
}

/// Imports one tool's files into a new top-level folder, noting what happened in `outcome`.
fn add(ui: &Rc<Ui>, (format, files): (Format, &[(String, String)]), outcome: &mut Outcome) {
    let mut imported = hostdeck_import::import(format, files);
    let count = imported.connection_count();
    imported.root.name = free_name(&ui.state.borrow().tree, &format!("Imported from {}", format.label()));
    let folder = imported.root.name.clone();
    let line = match graft(&mut ui.state.borrow_mut().tree, &[], imported.root) {
        Ok(()) => format!("{count} connection(s) from {} into \u{201c}{folder}\u{201d}", format.label()),
        Err(e) => format!("The import from {} stopped: {e}", format.label()),
    };
    outcome.done.push(line);
    outcome.skipped.extend(imported.skipped);
}

/// `wanted`, or `wanted 2`, `wanted 3`… when a top-level folder has that name.
fn free_name(tree: &Tree, wanted: &str) -> String {
    let taken = |name: &String| tree.root.folders.iter().any(|f| f.name == *name);
    (1..)
        .map(|n| if n == 1 { wanted.to_string() } else { format!("{wanted} {n}") })
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// Adds `folder`, with everything in it, inside the folder at `parent`.
fn graft(tree: &mut Tree, parent: &[String], folder: Folder) -> Result<(), TreeError> {
    let path = tree.add_folder(parent, &folder.name)?;
    tree.update_folder(&path, &folder.name, folder.settings)?;
    for connection in folder.connections {
        tree.add_connection(&path, connection)?;
    }
    folder.folders.into_iter().try_for_each(|child| graft(tree, &path, child))
}

/// A toast when all went in, else one dialog that says what was imported and what wasn't.
fn report(ui: &Ui, outcome: &Outcome) {
    let done = match outcome.done.is_empty() {
        true => "Nothing was imported".to_string(),
        false => format!("Imported {}", outcome.done.join("; ")),
    };
    if outcome.skipped.is_empty() && outcome.unknown.is_empty() {
        return ui.toast(&done);
    }
    let command = hostdeck_core::naming::COMMAND;
    outcome.skipped.iter().for_each(|line| eprintln!("{command}: import: {line}"));
    let mut body = vec![format!("{done}.")];
    body.extend(not_taken(&outcome.unknown));
    body.extend((!outcome.skipped.is_empty()).then(|| left_out(&outcome.skipped)));
    let dialog = adw::AlertDialog::new(Some("Import Finished"), Some(&body.join("\n\n")));
    dialog.add_response("close", "Close");
    dialog.present(Some(&ui.window));
}

/// The line naming the files no importer takes, if any.
fn not_taken(unknown: &[String]) -> Option<String> {
    let names = unknown.join(", ");
    (!unknown.is_empty()).then(|| format!("Not from Ásbrú, MobaXterm, Remmina or PuTTY: {names}."))
}

/// The left-out lines as the dialog shows them.
fn left_out(skipped: &[String]) -> String {
    let mut lines: Vec<String> =
        skipped.iter().take(SHOWN_SKIPPED).map(|l| format!("\u{2022} {l}")).collect();
    if skipped.len() > SHOWN_SKIPPED {
        lines.push(format!(
            "\u{2026}and {} more, listed in the terminal output.",
            skipped.len() - SHOWN_SKIPPED
        ));
    }
    format!("Left out:\n{}", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_grouped_by_the_tool_that_wrote_them() {
        let files = vec![
            ("a.remmina".to_string(), Some("[remmina]\nname=a\nprotocol=SSH\nserver=a\n".to_string())),
            ("notes.txt".to_string(), Some("hello".to_string())),
            ("b.remmina".to_string(), Some("[remmina]\nname=b\nprotocol=VNC\nserver=b\n".to_string())),
            ("gone.remmina".to_string(), None),
        ];
        let (groups, unknown) = group(files);
        assert_eq!(groups.len(), 1);
        assert_eq!((groups[0].0, groups[0].1.len()), (Format::Remmina, 2));
        assert_eq!(unknown, ["notes.txt", "gone.remmina"]);
    }

    #[test]
    fn imported_folders_get_a_free_name_and_keep_their_insides() {
        let mut tree = Tree::default();
        tree.add_folder(&[], "Imported from PuTTY").unwrap();
        let name = free_name(&tree, "Imported from PuTTY");
        assert_eq!(name, "Imported from PuTTY 2");
        let mut folder = Folder::new(&name);
        folder.folders.push(Folder::new("lab"));
        graft(&mut tree, &[], folder).unwrap();
        assert!(tree.folder(&[name, "lab".to_string()]).is_some());
        let many: Vec<String> = (0..15).map(|n| n.to_string()).collect();
        assert!(left_out(&many).ends_with("and 3 more, listed in the terminal output."));
    }
}
