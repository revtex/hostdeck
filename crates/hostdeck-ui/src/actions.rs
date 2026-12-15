//! The window's actions (what menus, buttons and keys trigger) and their keyboard shortcuts.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::commands;
use crate::editor;
use crate::folder_editor;
use crate::items::Item;
use crate::tabs::PaneHost;
use crate::ui::Ui;

type Simple = fn(&Rc<Ui>);
type OnItem = fn(&Rc<Ui>, Item);
type OnId = fn(&Rc<Ui>, &str);
/// An action's name and what it does.
type Entry<F> = (&'static str, F);

/// Actions that need nothing but the window.
const SIMPLE: [Entry<Simple>; 23] = [
    ("new-local", commands::open_local),
    ("new-connection", |ui| editor::edit(ui, editor::Target::New(commands::target_folder(ui)))),
    ("new-folder", |ui| folder_editor::edit(ui, folder_editor::Target::New(commands::target_folder(ui)))),
    ("import-ssh", commands::import_ssh),
    ("quick-connect", |ui| {
        ui.quick.grab_focus();
    }),
    ("search", |ui| {
        ui.split_view.set_show_sidebar(true);
        ui.sidebar.search.grab_focus();
    }),
    ("toggle-sidebar", |ui| ui.split_view.set_show_sidebar(!ui.split_view.shows_sidebar())),
    ("switch-area", crate::focus_areas::switch),
    ("find", crate::terminal_find::open),
    ("preferences", crate::prefs::show),
    ("tunnels", crate::tunnel_manager::show),
    ("about", crate::about::show),
    ("generate-key", crate::keygen_dialog::show),
    ("ssh-keys", crate::key_manager::show),
    ("templates", crate::templates::show),
    ("palette", crate::palette::show),
    ("reload", crate::shared::reload),
    ("import", crate::import_dialog::show),
    ("record-macro", crate::macros::toggle_recording),
    ("macros", crate::macro_editor::show),
    ("clusters", crate::cluster_editor::show),
    ("type-to-tab", crate::typing::toggle_tab),
    ("type-to-all", crate::typing::toggle_all),
];

/// Actions on a saved macro or cluster, given by id as the action's string target.
const ON_ID: [Entry<OnId>; 3] = [
    ("play-macro", crate::macros::play_in_focus),
    ("open-cluster", crate::clusters::open),
    ("new-from-template", crate::templates::new_from),
];

/// Actions on one sidebar item, given as the action's string target.
const ON_ITEM: [Entry<OnItem>; 10] = [
    ("item-open", open_item),
    ("item-edit", edit_item),
    ("item-duplicate", |ui, item| {
        if let Item::Connection(id) = item {
            commands::duplicate(ui, &id);
        }
    }),
    ("item-delete", commands::delete),
    ("item-save-template", |ui, item| {
        if let Item::Connection(id) = item {
            crate::templates::save_as(ui, &id);
        }
    }),
    ("item-forget-secrets", commands::forget_secrets),
    ("item-favourite", |ui, item| {
        if let Item::Connection(id) = item {
            commands::toggle_favourite(ui, &id);
        }
    }),
    ("item-new-connection", |ui, item| {
        if let Item::Folder(path) = item {
            editor::edit(ui, editor::Target::New(path));
        }
    }),
    ("item-export", |ui, item| {
        if let Item::Folder(path) = item {
            crate::folder_export::ask(ui, path);
        }
    }),
    ("item-new-folder", |ui, item| {
        if let Item::Folder(path) = item {
            folder_editor::edit(ui, folder_editor::Target::New(path));
        }
    }),
];

/// Keyboard shortcuts. Terminals get Ctrl+Shift and Ctrl+Alt combinations, which programs in
/// them don't need; plain F6 and F9 are added in `focus_areas`, outside terminals only.
const ACCELS: [(&str, &str); 13] = [
    ("win.new-local", "<Control><Shift>t"),
    ("win.new-connection", "<Control><Shift>n"),
    ("win.quick-connect", "<Control><Shift>l"),
    ("win.search", "<Control><Shift>f"),
    ("win.toggle-sidebar", "<Control>F9"),
    ("win.switch-area", "<Control>F6"),
    ("win.find", "<Control><Shift>g"),
    ("win.split-right", "<Control><Alt>r"),
    ("win.split-down", "<Control><Alt>d"),
    ("win.close-pane", "<Control><Shift>w"),
    ("win.preferences", "<Control>comma"),
    ("win.palette", "<Control><Shift>p"),
    ("app.quit", "<Control><Shift>q"),
];

/// Adds every action to the main window and the app, and sets the shortcuts.
pub fn install(ui: &Rc<Ui>) {
    for (name, run) in SIMPLE {
        let weak = Rc::downgrade(ui);
        ui.window.add_action(&action(name, move || {
            weak.upgrade().inspect(run);
        }));
    }
    for entry in &ON_ITEM {
        add_item_action(ui, entry);
    }
    for &(name, run) in &ON_ID {
        let weak = Rc::downgrade(ui);
        ui.window.add_action(&string_action(name, move |id| {
            weak.upgrade().inspect(|ui| run(ui, id));
        }));
    }
    add_pane_actions(ui, &PaneHost { window: ui.window.clone(), view: ui.tabs.clone() });
    let quit = gio::SimpleAction::new("quit", None);
    let app = ui.app.clone();
    quit.connect_activate(move |_, _| app.quit());
    ui.app.add_action(&quit);
    for (action, accel) in ACCELS {
        ui.app.set_accels_for_action(action, &[accel]);
    }
}

/// Split and close for the panes of one window's tabs.
pub fn add_pane_actions(ui: &Rc<Ui>, host: &PaneHost) {
    let panes = [
        ("split-right", Some(gtk::Orientation::Horizontal)),
        ("split-down", Some(gtk::Orientation::Vertical)),
        ("close-pane", None),
    ];
    for (name, orientation) in panes {
        let (weak, h) = (Rc::downgrade(ui), host.clone());
        host.window.add_action(&action(name, move || {
            weak.upgrade().inspect(|ui| pane_action(ui, &h, orientation));
        }));
    }
}

fn pane_action(ui: &Rc<Ui>, host: &PaneHost, orientation: Option<gtk::Orientation>) {
    match orientation {
        Some(o) => host.split(ui, o),
        None => host.close_focused(ui),
    }
}

/// An action without a parameter.
fn action(name: &str, run: impl Fn() + 'static) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| run());
    action
}

/// An action with a string target.
fn string_action(name: &str, run: impl Fn(&str) + 'static) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
    action.connect_activate(move |_, param| {
        if let Some(target) = param.and_then(|p| p.str()) {
            run(target);
        }
    });
    action
}

/// An action whose string target says which sidebar item it is for.
fn add_item_action(ui: &Rc<Ui>, &(name, run): &Entry<OnItem>) {
    let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
    let weak = Rc::downgrade(ui);
    action.connect_activate(move |_, param| {
        let item = param.and_then(|p| p.str()).and_then(Item::from_key);
        if let (Some(ui), Some(item)) = (weak.upgrade(), item) {
            run(&ui, item);
        }
    });
    ui.window.add_action(&action);
}

fn open_item(ui: &Rc<Ui>, item: Item) {
    if let Item::Connection(id) = item {
        commands::open_saved(ui, &id);
    }
}

fn edit_item(ui: &Rc<Ui>, item: Item) {
    match item {
        Item::Connection(id) => editor::edit(ui, editor::Target::Existing(id)),
        Item::Folder(path) => folder_editor::edit(ui, folder_editor::Target::Existing(path)),
    }
}
