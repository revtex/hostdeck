//! Export… on a folder: asks where, then writes a copy of the folder there as a directory of
//! connection files (see `hostdeck_store::export_folder`).

use std::path::Path;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use hostdeck_core::naming;
use hostdeck_core::tree::FolderPath;

use crate::ui::Ui;

pub fn ask(ui: &Rc<Ui>, path: FolderPath) {
    let Some(name) = path.last().cloned() else { return };
    let title = format!("Export \u{201c}{name}\u{201d} Into");
    let dialog = gtk::FileDialog::builder().title(title).accept_label("Export").modal(true).build();
    let (weak, window) = (Rc::downgrade(ui), ui.window.clone());
    glib::spawn_future_local(async move {
        let Ok(chosen) = dialog.select_folder_future(Some(&window)).await else { return };
        let (Some(ui), Some(dir)) = (weak.upgrade(), chosen.path()) else { return };
        ui.toast(&export(&ui, &path, &dir).unwrap_or_else(|why| why));
    });
}

/// Writes the export into `dir`; what to tell the user either way.
fn export(ui: &Ui, path: &FolderPath, dir: &Path) -> Result<String, String> {
    if dir.starts_with(naming::config_dir()) {
        return Err("Choose a folder outside Hostdeck\u{2019}s own settings folder".into());
    }
    let folder = ui.state.borrow().tree.folder(path).cloned().ok_or("That folder is gone")?;
    let written =
        hostdeck_store::export_folder(&folder, dir).map_err(|e| format!("Couldn\u{2019}t export: {e}"))?;
    Ok(format!("Exported to {}", written.display()))
}
