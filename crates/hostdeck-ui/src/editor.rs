//! The connection dialog: name, protocol, folder, tags, and the settings form. It also edits
//! templates, which have no folder.

use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::model::{Connection, Protocol};
use hostdeck_core::tree::FolderPath;

use crate::form;
use crate::items::folder_label;
use crate::settings_form::{Context, SettingsForm};
use crate::ui::Ui;

/// Which connection the dialog edits.
pub enum Target {
    /// A new one, to go in this folder.
    New(FolderPath),
    /// The saved one with this id.
    Existing(String),
    /// A new one filled from the template with this id, to go in this folder.
    FromTemplate(FolderPath, String),
    /// A template: a new one, or the saved one with this id. `done` runs once it is saved.
    Template(Option<String>, Rc<dyn Fn()>),
}

struct Fields {
    base: Connection,
    /// Set when the dialog edits a template: what to run once it is saved.
    template: Option<Rc<dyn Fn()>>,
    name: adw::EntryRow,
    protocol: adw::ComboRow,
    folder: adw::ComboRow,
    folders: Vec<FolderPath>,
    tags: adw::EntryRow,
    form: SettingsForm,
}

pub fn edit(ui: &Rc<Ui>, target: Target) {
    let Some((base, folder)) = starting_point(ui, &target) else { return };
    let title = title(&target);
    let mut fields = fields(ui, base, &folder);
    if let Target::Template(_, done) = target {
        fields.template = Some(done);
        fields.folder.set_visible(false);
    }
    let fields = Rc::new(fields);
    let page = adw::PreferencesPage::new();
    page.add(&general_group(&fields));
    let groups = fields.form.groups("Leave a row empty to use the folder's setting.");
    groups.iter().for_each(|group| page.add(group));
    follow_protocol(&fields, groups);
    follow_folder(ui, &fields);
    let weak = Rc::downgrade(ui);
    let f = fields.clone();
    let dialog = form::dialog(title, &page, move || weak.upgrade().map_or(Ok(()), |ui| save(&ui, &f)));
    dialog.present(Some(&ui.window));
    fields.name.grab_focus();
}

/// Shows only the settings the chosen protocol uses, now and when it changes.
fn follow_protocol(fields: &Rc<Fields>, groups: Vec<adw::PreferencesGroup>) {
    let show = move |fields: &Fields| fields.form.show_for(&groups, chosen_protocol(fields));
    show(fields);
    let weak = Rc::downgrade(fields);
    fields.protocol.connect_selected_notify(move |_| {
        weak.upgrade().inspect(|fields| show(fields));
    });
}

fn chosen_protocol(fields: &Fields) -> Protocol {
    Protocol::ALL.get(fields.protocol.selected() as usize).copied().unwrap_or_default()
}

fn title(target: &Target) -> &'static str {
    match target {
        Target::New(_) | Target::FromTemplate(..) => "New Connection",
        Target::Existing(_) => "Edit Connection",
        Target::Template(None, _) => "New Template",
        Target::Template(Some(_), _) => "Edit Template",
    }
}

fn starting_point(ui: &Ui, target: &Target) -> Option<(Connection, FolderPath)> {
    let state = ui.state.borrow();
    let template = |id: &str| state.templates.iter().find(|t| t.id == id).cloned();
    match target {
        Target::New(_) | Target::Template(None, _) => {
            Some((Connection::new("", Protocol::Local), folder_or_top(target)))
        }
        Target::Existing(id) => state.tree.find(id).map(|(path, c)| (c.clone(), path)),
        Target::FromTemplate(folder, id) => {
            template(id).map(|t| (Connection { id: String::new(), name: String::new(), ..t }, folder.clone()))
        }
        Target::Template(Some(id), _) => template(id).map(|t| (t, FolderPath::new())),
    }
}

fn folder_or_top(target: &Target) -> FolderPath {
    match target {
        Target::New(folder) => folder.clone(),
        _ => FolderPath::new(),
    }
}

fn fields(ui: &Ui, base: Connection, folder: &FolderPath) -> Fields {
    let folders = ui.state.borrow().tree.folder_paths();
    let folder_names: Vec<String> = folders.iter().map(|p| folder_label(p)).collect();
    let folder_row = form::combo("Folder", &folder_names.iter().map(String::as_str).collect::<Vec<_>>());
    folder_row.set_selected(folders.iter().position(|p| p == folder).unwrap_or(0) as u32);
    let protocol = form::combo("Protocol", &Protocol::ALL.map(Protocol::label));
    protocol.set_selected(base.protocol.index() as u32);
    Fields {
        name: form::entry("Name", Some(&base.name)),
        tags: form::entry("Tags (comma-separated)", Some(&base.tags.join(", "))),
        form: SettingsForm::new(&base.settings, &Context::of(&ui.state.borrow(), folder)),
        protocol,
        folder: folder_row,
        folders,
        base,
        template: None,
    }
}

/// Keeps the form's inherited settings those of the folder chosen.
fn follow_folder(ui: &Rc<Ui>, fields: &Rc<Fields>) {
    let (weak_ui, weak) = (Rc::downgrade(ui), Rc::downgrade(fields));
    fields.folder.connect_selected_notify(move |row| {
        let (Some(ui), Some(fields)) = (weak_ui.upgrade(), weak.upgrade()) else { return };
        let folder = fields.folders.get(row.selected() as usize).cloned().unwrap_or_default();
        let inherited = ui.state.borrow().tree.resolve(&folder, &Default::default());
        fields.form.set_inherited(inherited);
    });
}

fn general_group(fields: &Fields) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    group.add(&fields.name);
    group.add(&fields.protocol);
    group.add(&fields.folder);
    group.add(&fields.tags);
    group
}

/// The connection as typed, and the folder it goes in.
fn read(fields: &Fields) -> Result<(FolderPath, Connection), String> {
    let mut connection = fields.base.clone();
    connection.name = fields.name.text().trim().to_string();
    connection.protocol = chosen_protocol(fields);
    connection.tags = split_tags(&fields.tags.text());
    connection.settings = fields.form.read()?;
    let folder = fields.folders.get(fields.folder.selected() as usize).cloned().unwrap_or_default();
    Ok((folder, connection))
}

fn save(ui: &Rc<Ui>, fields: &Fields) -> Result<(), String> {
    let (folder, connection) = read(fields)?;
    if let Some(done) = &fields.template {
        crate::templates::put(ui, connection)?;
        done();
        return Ok(());
    }
    let mut state = ui.state.borrow_mut();
    let result = if connection.id.is_empty() {
        state.tree.add_connection(&folder, connection)
    } else {
        state.tree.put_connection(&folder, connection)
    };
    drop(state);
    result.map_err(|e| e.to_string())?;
    ui.tree_changed();
    Ok(())
}

/// Tags from comma-separated text: trimmed, no empties, no repeats.
pub fn split_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_trimmed_and_unique() {
        assert_eq!(split_tags(" prod, web ,,prod"), ["prod", "web"]);
        assert!(split_tags("  ").is_empty());
    }
}
