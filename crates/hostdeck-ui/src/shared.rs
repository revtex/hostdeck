//! Shared folders: directories of connection files kept elsewhere (a git repository or a synced
//! folder, never a cloud service of ours) that show as folders at the top of the sidebar.
//! Preferences adds and removes them; deleting one in the sidebar stops sharing it and leaves
//! its files alone; Reload Connections reads everything again after the files changed on disk.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::naming;
use hostdeck_core::tree::FolderPath;

use crate::form;
use crate::ui::Ui;

const NOTE: &str = "Each is a folder of connection files that others can share too, through git or a \
     synced folder. It shows at the top of the sidebar; Reload Connections picks up their changes.";

/// The Preferences group listing the shared folders, with a button to add one.
pub fn group(ui: &Rc<Ui>) -> adw::PreferencesGroup {
    let group = form::titled("Shared Folders", NOTE);
    let list =
        gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    let add = gtk::Button::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("Add a Shared Folder")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    group.set_header_suffix(Some(&add));
    group.add(&list);
    fill(ui, &list);
    let (weak, shown) = (Rc::downgrade(ui), list.clone());
    add.connect_clicked(move |_| {
        weak.upgrade().inspect(|ui| choose(ui, &shown));
    });
    group
}

fn fill(ui: &Rc<Ui>, list: &gtk::ListBox) {
    list.remove_all();
    let dirs = ui.state.borrow().settings.shared_folders.clone();
    if dirs.is_empty() {
        list.append(&adw::ActionRow::builder().title("None yet").build());
    }
    dirs.iter().for_each(|dir| list.append(&row(ui, list, dir)));
}

fn row(ui: &Rc<Ui>, list: &gtk::ListBox, dir: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(glib::markup_escape_text(dir)).build();
    let remove = gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Stop Sharing (the files stay)")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    row.add_suffix(&remove);
    let (weak, list, dir) = (Rc::downgrade(ui), list.clone(), dir.to_string());
    remove.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            stop_sharing(&ui, &dir);
            fill(&ui, &list);
        }
    });
    row
}

/// Asks for a directory, then shares it.
fn choose(ui: &Rc<Ui>, list: &gtk::ListBox) {
    let dialog = gtk::FileDialog::builder().title("Add a Shared Folder").modal(true).build();
    let (weak, list, window) = (Rc::downgrade(ui), list.clone(), ui.window.clone());
    glib::spawn_future_local(async move {
        let Ok(chosen) = dialog.select_folder_future(Some(&window)).await else { return };
        let (Some(ui), Some(path)) = (weak.upgrade(), chosen.path()) else { return };
        match add(&ui, &path.to_string_lossy()) {
            Ok(()) => fill(&ui, &list),
            Err(why) => ui.toast(&why),
        }
    });
}

/// Shares `dir`, unless it is shared already or inside Hostdeck's own files.
fn add(ui: &Rc<Ui>, dir: &str) -> Result<(), String> {
    if std::path::Path::new(dir).starts_with(naming::config_dir()) {
        return Err("A shared folder can\u{2019}t be inside Hostdeck\u{2019}s own settings folder".into());
    }
    if ui.state.borrow().settings.shared_folders.iter().any(|d| d == dir) {
        return Err("That folder is shared already".into());
    }
    crate::prefs::change(ui, |s| s.shared_folders.push(dir.to_string()));
    reload(ui);
    Ok(())
}

fn stop_sharing(ui: &Rc<Ui>, dir: &str) {
    crate::prefs::change(ui, |s| s.shared_folders.retain(|d| d != dir));
    reload(ui);
}

/// Reads the connection tree again from disk, shared folders included.
pub fn reload(ui: &Rc<Ui>) {
    let mut state = ui.state.borrow_mut();
    let loaded = state.store.load_tree(&state.settings.shared_folders);
    state.tree = loaded.tree;
    drop(state);
    ui.sidebar.refresh(ui);
    crate::window::report(ui, &loaded.problems);
}

/// When the folder at `path` is a shared one, asks whether to stop sharing it (instead of
/// deleting it) and returns true.
pub fn ask_stop(ui: &Rc<Ui>, path: &FolderPath) -> bool {
    let found = ui.state.borrow().tree.folder(path).and_then(|f| Some((f.name.clone(), f.shared.clone()?)));
    let Some((name, dir)) = found else { return false };
    let body =
        format!("It leaves the sidebar. Its files stay in {dir}, and it can be added again in Preferences.");
    let dialog = adw::AlertDialog::new(Some(&format!("Stop Sharing \u{201c}{name}\u{201d}?")), Some(&body));
    dialog.add_responses(&[("cancel", "Cancel"), ("stop", "Stop Sharing")]);
    dialog.set_default_response(Some("cancel"));
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("stop"), move |_, _| {
        weak.upgrade().inspect(|ui| stop_sharing(ui, &dir));
    });
    dialog.present(Some(&ui.window));
    true
}
