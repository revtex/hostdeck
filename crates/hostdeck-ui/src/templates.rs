//! Templates: saved starting points for new connections. A connection is saved as one from its
//! right-click menu; New from Template (the + menu) opens the connection dialog filled from it;
//! Manage Templates lists, edits and deletes them.

use std::rc::Rc;

use gtk::gio;
use gtk::prelude::*;
use hostdeck_core::model::Connection;
use hostdeck_store::new_id;

use crate::editor::{self, Target};
use crate::item_list::{self, Items, Row};
use crate::ui::Ui;

/// Saves a copy of the connection `id` as a template.
pub fn save_as(ui: &Rc<Ui>, id: &str) {
    let found = ui.state.borrow().tree.find(id).map(|(_, c)| c.clone());
    let Some(mut template) = found else { return };
    template.id = new_id();
    let name = template.name.clone();
    if put(ui, template).is_ok() {
        ui.toast(&format!("Saved \u{201c}{name}\u{201d} as a template"));
    }
}

/// Adds `template`, or replaces the one with its id, and saves; a failure is shown.
pub fn put(ui: &Rc<Ui>, mut template: Connection) -> Result<(), String> {
    if template.id.is_empty() {
        template.id = new_id();
    }
    let mut state = ui.state.borrow_mut();
    match state.templates.iter_mut().find(|t| t.id == template.id) {
        Some(old) => *old = template,
        None => state.templates.push(template),
    }
    state.templates.sort_by_key(|t| t.name.to_lowercase());
    let saved = state.save_templates();
    drop(state);
    refresh(ui);
    saved.inspect_err(|e| ui.toast(&format!("Couldn\u{2019}t save the templates: {e}")))
}

/// Opens the connection dialog filled from the template `id`.
pub fn new_from(ui: &Rc<Ui>, id: &str) {
    editor::edit(ui, Target::FromTemplate(crate::commands::target_folder(ui), id.to_string()));
}

/// Lists the templates in the + menu's New from Template submenu.
pub fn refresh(ui: &Ui) {
    let menu = &ui.sidebar.templates;
    menu.remove_all();
    let state = ui.state.borrow();
    if state.templates.is_empty() {
        menu.append(Some("Save a connection as one from its menu"), None);
    }
    for template in &state.templates {
        let item = gio::MenuItem::new(Some(&template.name), None);
        item.set_action_and_target_value(Some("win.new-from-template"), Some(&template.id.to_variant()));
        menu.append_item(&item);
    }
    menu.append(Some("Manage Templates\u{2026}"), Some("win.templates"));
}

/// Manage Templates.
pub fn show(ui: &Rc<Ui>) {
    let items: Rc<dyn Items> = Rc::new(TemplateList(Rc::downgrade(ui)));
    item_list::show(ui.window.upcast_ref(), ("Templates", "Add Template"), items);
}

struct TemplateList(std::rc::Weak<Ui>);

impl Items for TemplateList {
    fn rows(&self) -> Vec<Row> {
        let Some(ui) = self.0.upgrade() else { return Vec::new() };
        let state = ui.state.borrow();
        state.templates.iter().map(row).collect()
    }

    fn edit(&self, id: Option<&str>, done: Rc<dyn Fn()>) {
        if let Some(ui) = self.0.upgrade() {
            editor::edit(&ui, Target::Template(id.map(str::to_string), done));
        }
    }

    fn delete(&self, id: &str) {
        let Some(ui) = self.0.upgrade() else { return };
        ui.state.borrow_mut().templates.retain(|t| t.id != id);
        let saved = ui.state.borrow().save_templates();
        refresh(&ui);
        if let Err(e) = saved {
            ui.toast(&format!("Couldn\u{2019}t save the templates: {e}"));
        }
    }
}

fn row(template: &Connection) -> Row {
    let host = template.settings.host.as_deref().map(|h| format!(", {h}")).unwrap_or_default();
    Row {
        id: template.id.clone(),
        name: template.name.clone(),
        detail: format!("{}{host}", template.protocol.label()),
    }
}
