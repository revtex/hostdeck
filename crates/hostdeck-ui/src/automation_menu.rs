//! The main menu's Macros and Clusters submenus, which list what is saved and change with it.

use adw::prelude::*;
use gtk::gio;

use crate::ui::Ui;

/// The submenus that list saved macros and clusters.
#[derive(Clone)]
pub struct Menus {
    pub macros: gio::Menu,
    pub clusters: gio::Menu,
}

impl Default for Menus {
    fn default() -> Self {
        Menus { macros: gio::Menu::new(), clusters: gio::Menu::new() }
    }
}

/// The menu section with typing, macros and clusters.
pub fn section(menus: &Menus) -> gio::Menu {
    let section = gio::Menu::new();
    section.append(Some("Type into All Panes of This Tab"), Some("win.type-to-tab"));
    section.append(Some("Type into Every Terminal"), Some("win.type-to-all"));
    section.append_submenu(Some("Macros"), &menus.macros);
    section.append_submenu(Some("Clusters"), &menus.clusters);
    section
}

/// Lists the saved macros and clusters again.
pub fn refresh(ui: &Ui) {
    let state = ui.state.borrow();
    let recording = ui.typing.recording.borrow().is_some();
    let macros = &ui.menus.macros;
    macros.remove_all();
    macros
        .append(Some(if recording { "Stop Recording" } else { "Record a Macro" }), Some("win.record-macro"));
    state.macros.iter().for_each(|m| macros.append_item(&target_item(&m.name, ("win.play-macro", &m.id))));
    macros.append(Some("Manage Macros\u{2026}"), Some("win.macros"));
    let clusters = &ui.menus.clusters;
    clusters.remove_all();
    state
        .clusters
        .iter()
        .for_each(|c| clusters.append_item(&target_item(&c.name, ("win.open-cluster", &c.id))));
    clusters.append(Some("Manage Clusters\u{2026}"), Some("win.clusters"));
}

/// The menu changes while a macro is recorded.
pub fn show_recording(ui: &Ui) {
    refresh(ui);
}

fn target_item(label: &str, (action, target): (&str, &str)) -> gio::MenuItem {
    let item = gio::MenuItem::new(Some(label), None);
    item.set_action_and_target_value(Some(action), Some(&target.to_variant()));
    item
}
