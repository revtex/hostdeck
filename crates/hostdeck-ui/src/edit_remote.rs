//! Editing a remote file in place: it is downloaded into a private folder in the cache, opened
//! in the desktop's app for it, and uploaded again each time that app saves it. The copies are
//! removed when Hostdeck quits.

use std::cell::Cell;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::{naming, remote_path};
use hostdeck_session::files::{Progress, Transfer};

use crate::remote_files::RemoteFiles;

use crate::files_view::off_thread;
use crate::transfers::{self, Job, Way};
use crate::ui::Ui;

/// Saves often come as several changes; upload once they settle.
const SETTLE: Duration = Duration::from_millis(600);

/// A file being edited; dropping it stops watching.
pub struct Editing {
    _monitor: gio::FileMonitor,
}

/// Where this run keeps its copies.
pub fn edit_dir() -> PathBuf {
    naming::cache_dir().join("edit").join(std::process::id().to_string())
}

/// Removes this run's copies.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(edit_dir());
}

/// Removes copies left by runs that ended without cleaning up (a crash), so remote files
/// don't stay on this computer. Each run's folder is named after its process id.
pub fn clean_up_stale() {
    let Ok(runs) = std::fs::read_dir(naming::cache_dir().join("edit")) else { return };
    for run in runs.flatten() {
        let pid = run.file_name().to_string_lossy().parse::<u32>().ok();
        if pid.is_some_and(|pid| !Path::new("/proc").join(pid.to_string()).exists()) {
            let _ = std::fs::remove_dir_all(run.path());
        }
    }
}

/// A file on a server, reached through the browser's SFTP session.
pub struct RemoteFile {
    pub files: Arc<RemoteFiles>,
    pub path: String,
}

/// Downloads the file, opens it, and watches it for saves.
pub fn open(ui: &Rc<Ui>, RemoteFile { files, path: remote }: RemoteFile) {
    let local = match local_copy(ui, &remote) {
        Ok(local) => local,
        Err(e) => return ui.toast(&format!("Can\u{2019}t make a local copy: {e}")),
    };
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let job = Job { files: files.clone(), remote: remote.clone(), local: local.clone(), way: Way::Down };
        if transfers::run(&ui, job).await.is_ok() {
            launch(&ui, &local);
            watch(&ui, Watched { files, remote, local });
        }
    });
}

/// A fresh, private folder for each file opened, so names never clash.
fn local_copy(ui: &Ui, remote: &str) -> std::io::Result<PathBuf> {
    let dir = edit_dir().join(ui.files.next_edit().to_string());
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
    Ok(dir.join(remote_path::name(remote)))
}

fn launch(ui: &Ui, local: &Path) {
    let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(local)));
    let toasts = ui.toasts.clone();
    launcher.launch(Some(&ui.window), gio::Cancellable::NONE, move |done| {
        if let Err(e) = done {
            toasts.add_toast(adw::Toast::new(&format!("Couldn\u{2019}t open the file: {e}")));
        }
    });
}

/// What a watch uploads, and where to.
#[derive(Clone)]
struct Watched {
    files: Arc<RemoteFiles>,
    remote: String,
    local: PathBuf,
}

/// Watches the copy's folder, since editors often save by writing a new file and renaming it.
fn watch(ui: &Rc<Ui>, watched: Watched) {
    let Some(dir) = watched.local.parent() else { return };
    let flags = gio::FileMonitorFlags::WATCH_MOVES;
    let monitor = match gio::File::for_path(dir).monitor_directory(flags, gio::Cancellable::NONE) {
        Ok(monitor) => monitor,
        Err(e) => return ui.toast(&format!("Changes won\u{2019}t be uploaded: {e}")),
    };
    let pending: Rc<Cell<bool>> = Rc::default();
    let weak = Rc::downgrade(ui);
    monitor.connect_changed(move |_, file, other, event| {
        if saved(&watched.local, (file, other, event)) && !pending.replace(true) {
            let (weak, watched, pending) = (weak.clone(), watched.clone(), pending.clone());
            glib::timeout_add_local_once(SETTLE, move || {
                pending.set(false);
                weak.upgrade().inspect(|ui| upload(ui, watched));
            });
        }
    });
    ui.files.edits.borrow_mut().push(Editing { _monitor: monitor });
}

/// Whether the event means the copy was written.
fn saved(
    local: &Path,
    (file, other, event): (&gio::File, Option<&gio::File>, gio::FileMonitorEvent),
) -> bool {
    let is_ours = |f: Option<&gio::File>| f.and_then(gio::File::path).is_some_and(|p| p == local);
    match event {
        gio::FileMonitorEvent::ChangesDoneHint | gio::FileMonitorEvent::MovedIn => is_ours(Some(file)),
        gio::FileMonitorEvent::Renamed => is_ours(other),
        _ => false,
    }
}

fn upload(ui: &Rc<Ui>, watched: Watched) {
    let name = remote_path::name(&watched.remote).to_string();
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let job = async move {
            let progress = Progress::default();
            let transfer = Transfer { remote: &watched.remote, local: &watched.local, progress: &progress };
            watched.files.upload(&transfer).await
        };
        match off_thread(&weak, job).await {
            Some((ui, Ok(()))) => ui.toast(&format!("Saved {name} on the server")),
            Some((ui, Err(why))) => ui.toast(&format!("Couldn\u{2019}t save {name} on the server: {why}")),
            None => {}
        }
    });
}
