//! The folder dialog: name, where it sits, and the settings everything inside inherits.

use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::model::Settings;
use hostdeck_core::tree::{FolderPath, Tree, TreeError};

use crate::form;
use crate::items::folder_label;
use crate::settings_form::{Context, SettingsForm};
use crate::ui::Ui;

/// Which folder the dialog edits.
pub enum Target {
    /// A new one inside this folder.
    New(FolderPath),
    /// The folder at this path.
    Existing(FolderPath),
}

struct Fields {
    /// The folder's path before the edit; `None` for a new folder.
    path: Option<FolderPath>,
    name: adw::EntryRow,
    parent: adw::ComboRow,
    parents: Vec<FolderPath>,
    form: SettingsForm,
}

pub fn edit(ui: &Rc<Ui>, target: Target) {
    let Some(fields) = fields(ui, &target) else { return };
    let fields = Rc::new(fields);
    let page = adw::PreferencesPage::new();
    let general = adw::PreferencesGroup::new();
    general.add(&fields.name);
    general.add(&fields.parent);
    page.add(&general);
    follow_parent(ui, &fields);
    for group in fields.form.groups("Connections in this folder use these unless they set their own.") {
        page.add(&group);
    }
    let title = if fields.path.is_some() { "Edit Folder" } else { "New Folder" };
    let weak = Rc::downgrade(ui);
    let f = fields.clone();
    let dialog = form::dialog(title, &page, move || weak.upgrade().map_or(Ok(()), |ui| save(&ui, &f)));
    dialog.present(Some(&ui.window));
    fields.name.grab_focus();
}

/// Keeps the form's inherited settings those of the folder it will sit in.
fn follow_parent(ui: &Rc<Ui>, fields: &Rc<Fields>) {
    let (weak_ui, weak) = (Rc::downgrade(ui), Rc::downgrade(fields));
    fields.parent.connect_selected_notify(move |row| {
        let (Some(ui), Some(fields)) = (weak_ui.upgrade(), weak.upgrade()) else { return };
        let parent = fields.parents.get(row.selected() as usize).cloned().unwrap_or_default();
        fields.form.set_inherited(ui.state.borrow().tree.resolve(&parent, &Settings::default()));
    });
}

fn fields(ui: &Ui, target: &Target) -> Option<Fields> {
    let state = ui.state.borrow();
    let (path, parent, name, settings) = match target {
        Target::New(parent) => (None, parent.clone(), String::new(), Settings::default()),
        Target::Existing(path) => {
            let folder = state.tree.folder(path)?;
            let parent = path[..path.len().saturating_sub(1)].to_vec();
            (Some(path.clone()), parent, folder.name.clone(), folder.settings.clone())
        }
    };
    let parents = possible_parents(&state.tree, path.as_deref());
    let labels: Vec<String> = parents.iter().map(|p| folder_label(p)).collect();
    let parent_row = adw::ComboRow::builder()
        .title("Inside")
        .model(&gtk::StringList::new(&labels.iter().map(String::as_str).collect::<Vec<_>>()))
        .build();
    parent_row.set_selected(parents.iter().position(|p| *p == parent).unwrap_or(0) as u32);
    let name = form::entry("Name", Some(&name));
    Some(Fields {
        path,
        name,
        parent: parent_row,
        parents,
        form: SettingsForm::new(&settings, &Context::of(&state, &parent)),
    })
}

/// Every folder this one could sit in: not itself, nor anything inside it.
pub fn possible_parents(tree: &Tree, folder: Option<&[String]>) -> Vec<FolderPath> {
    let paths = tree.folder_paths();
    match folder {
        Some(own) => paths.into_iter().filter(|p| !p.starts_with(own)).collect(),
        None => paths,
    }
}

fn save(ui: &Rc<Ui>, fields: &Fields) -> Result<(), String> {
    let settings = fields.form.read()?;
    let name = fields.name.text().trim().to_string();
    let parent = fields.parents.get(fields.parent.selected() as usize).cloned().unwrap_or_default();
    let result = apply(&mut ui.state.borrow_mut().tree, fields.path.as_deref(), &parent, (&name, settings));
    result.map_err(|e| e.to_string())?;
    ui.tree_changed();
    Ok(())
}

/// Creates the folder, or moves, renames and updates it.
fn apply(
    tree: &mut Tree,
    path: Option<&[String]>,
    parent: &[String],
    (name, settings): (&str, Settings),
) -> Result<(), TreeError> {
    let path = match path {
        None => tree.add_folder(parent, name)?,
        Some(path) if path[..path.len() - 1] != *parent => tree.move_folder(path, parent)?,
        Some(path) => path.to_vec(),
    };
    tree.update_folder(&path, name, settings).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(names: &[&str]) -> FolderPath {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_folder_cant_sit_inside_itself() {
        let mut tree = Tree::default();
        tree.add_folder(&[], "a").unwrap();
        tree.add_folder(&p(&["a"]), "b").unwrap();
        tree.add_folder(&[], "c").unwrap();
        assert_eq!(possible_parents(&tree, Some(&p(&["a"]))), vec![p(&[]), p(&["c"])]);
        assert_eq!(possible_parents(&tree, None).len(), 4);
    }

    #[test]
    fn apply_creates_moves_and_renames() {
        let mut tree = Tree::default();
        apply(&mut tree, None, &[], ("a", Settings::default())).unwrap();
        apply(&mut tree, None, &[], ("b", Settings::default())).unwrap();
        let user = Settings { user: Some("ops".into()), ..Settings::default() };
        apply(&mut tree, Some(&p(&["a"])), &p(&["b"]), ("a2", user)).unwrap();
        let moved = tree.folder(&p(&["b", "a2"])).unwrap();
        assert_eq!(moved.settings.user.as_deref(), Some("ops"));
        assert!(apply(&mut tree, None, &[], ("b", Settings::default())).is_err());
    }
}
