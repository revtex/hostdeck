//! What can be done in the file browser, as actions in its `files` group: moving between
//! folders, new folders, renaming, deleting, and copying files both ways (buttons, row menus,
//! and local files dropped on the list).

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use crate::remote_files::RemoteFiles;
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use hostdeck_core::remote_path;

use crate::files_view::{self, Browsing, off_thread};
use crate::transfers::{self, Job, Way};
use crate::ui::Ui;

type Simple = fn(&Rc<Ui>);
type Named = fn(&Rc<Ui>, String);
/// What to do with a name the user typed.
type OnName = dyn Fn(&Rc<Ui>, String);

const SIMPLE: [(&str, Simple); 5] = [
    ("up", up),
    ("home", home),
    ("refresh", files_view::reload),
    ("new-folder", new_folder),
    ("upload", pick_uploads),
];

/// Actions on one row; the target is the name.
const NAMED: [(&str, Named); 4] =
    [("open", open), ("download", download), ("rename", rename), ("delete", delete)];

pub fn install(ui: &Rc<Ui>) {
    let group = &ui.files.actions;
    for (name, run) in SIMPLE {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(ui);
        action.connect_activate(move |_, _| {
            weak.upgrade().inspect(run);
        });
        group.add_action(&action);
    }
    NAMED.iter().for_each(|&(name, run)| group.add_action(&named(ui, &(name, run))));
    accept_drops(ui);
}

fn named(ui: &Rc<Ui>, &(name, run): &(&str, Named)) -> gio::SimpleAction {
    let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
    let weak = Rc::downgrade(ui);
    action.connect_activate(move |_, target| {
        let name = target.and_then(|t| t.str()).map(str::to_string);
        if let (Some(ui), Some(name)) = (weak.upgrade(), name) {
            run(&ui, name);
        }
    });
    action
}

fn up(ui: &Rc<Ui>) {
    if let Some(browsing) = ui.files.browsing() {
        files_view::go(ui, remote_path::parent(&browsing.dir));
    }
}

fn home(ui: &Rc<Ui>) {
    let Some(browsing) = ui.files.browsing() else { return };
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let files = browsing.files.clone();
        let job = async move { files.home().await };
        match off_thread(&weak, job).await {
            Some((ui, Ok(dir))) => files_view::go_in(&ui, browsing, dir),
            Some((ui, Err(why))) => ui.toast(&why),
            None => {}
        }
    });
}

/// Runs a change in the folder `at`, then lists the folder shown again; a failure is a toast. A
/// change asked about first is made where the question was asked, wherever the page is by then.
fn change<F, Fut>(ui: &Rc<Ui>, at: Browsing, job: F)
where
    F: FnOnce(Arc<RemoteFiles>, String) -> Fut,
    Fut: Future<Output = Result<(), String>> + Send + 'static,
{
    let work = job(at.files, at.dir);
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some((ui, done)) = off_thread(&weak, work).await else { return };
        if let Err(why) = done {
            ui.toast(&why);
        }
        files_view::reload(&ui);
    });
}

fn new_folder(ui: &Rc<Ui>) {
    let Some(at) = ui.files.browsing() else { return };
    let then = move |ui: &Rc<Ui>, name: String| {
        change(ui, at.clone(), move |files, dir| async move {
            files.make_dir(&remote_path::join(&dir, &name)).await
        });
    };
    ask_name(
        ui,
        NameAsk { heading: "New Folder", verb: "Create", start: String::new(), then: Box::new(then) },
    );
}

fn rename(ui: &Rc<Ui>, old: String) {
    let Some(at) = ui.files.browsing() else { return };
    let start = old.clone();
    let then = move |ui: &Rc<Ui>, new: String| {
        let old = old.clone();
        change(ui, at.clone(), move |files, dir| async move {
            files.rename(&remote_path::join(&dir, &old), &remote_path::join(&dir, &new)).await
        });
    };
    ask_name(ui, NameAsk { heading: "Rename", verb: "Rename", start, then: Box::new(then) });
}

fn delete(ui: &Rc<Ui>, name: String) {
    let (Some(entry), Some(at)) = (ui.files.named(&name), ui.files.browsing()) else { return };
    let what = if entry.dir { "the folder and everything in it" } else { "the file" };
    let dialog = adw::AlertDialog::new(
        Some(&format!("Delete \u{201c}{name}\u{201d}?")),
        Some(&format!("This deletes {what} on {}. It can\u{2019}t be undone.", ui.files.source_name())),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("delete"), move |_, _| {
        let (name, folder, at) = (name.clone(), entry.dir && !entry.link, at.clone());
        weak.upgrade().inspect(|ui| {
            change(ui, at, move |files, dir| async move {
                files.remove(&remote_path::join(&dir, &name), folder).await
            })
        });
    });
    dialog.present(Some(&ui.window));
}

/// A question for a name: the dialog's heading and button, the starting text, and what to do
/// with a valid answer.
struct NameAsk {
    heading: &'static str,
    verb: &'static str,
    start: String,
    then: Box<OnName>,
}

fn ask_name(ui: &Rc<Ui>, NameAsk { heading, verb, start, then }: NameAsk) {
    let entry = gtk::Entry::builder().text(start).activates_default(true).build();
    let entry = crate::a11y::named(entry, heading);
    let dialog = adw::AlertDialog::builder().heading(heading).extra_child(&entry).build();
    dialog.add_responses(&[("cancel", "Cancel"), ("ok", verb)]);
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("ok"));
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("ok"), move |_, _| {
        let Some(ui) = weak.upgrade() else { return };
        match remote_path::check_name(&entry.text()) {
            Ok(name) => then(&ui, name.to_string()),
            Err(why) => ui.toast(&why),
        }
    });
    dialog.present(Some(&ui.window));
}

fn open(ui: &Rc<Ui>, name: String) {
    if let Some(browsing) = ui.files.browsing() {
        let path = remote_path::join(&browsing.dir, &name);
        crate::edit_remote::open(ui, crate::edit_remote::RemoteFile { files: browsing.files, path });
    }
}

/// Asks where to save the file (GTK asks before replacing one), then downloads it.
fn download(ui: &Rc<Ui>, name: String) {
    let Some(at) = ui.files.browsing() else { return };
    let dialog = gtk::FileDialog::builder()
        .title("Download")
        .initial_name(name.as_str())
        .initial_folder(&local_folder())
        .modal(true)
        .build();
    let weak = Rc::downgrade(ui);
    dialog.save(Some(&ui.window), gio::Cancellable::NONE, move |chosen| {
        let (Some(ui), Some(local)) = (weak.upgrade(), chosen.ok().and_then(|f| f.path())) else { return };
        copy(&ui, at, (name, local, Way::Down));
    });
}

fn pick_uploads(ui: &Rc<Ui>) {
    let Some(at) = ui.files.browsing() else { return };
    let dialog =
        gtk::FileDialog::builder().title("Upload Files").initial_folder(&local_folder()).modal(true).build();
    let weak = Rc::downgrade(ui);
    dialog.open_multiple(Some(&ui.window), gio::Cancellable::NONE, move |chosen| {
        let (Some(ui), Ok(chosen)) = (weak.upgrade(), chosen) else { return };
        chosen.iter::<gio::File>().flatten().filter_map(|f| f.path()).for_each(|p| upload(&ui, &at, p));
    });
}

/// Where file dialogs start: the Downloads folder, or home.
fn local_folder() -> gio::File {
    let folder = glib::user_special_dir(glib::UserDirectory::Downloads).unwrap_or_else(glib::home_dir);
    gio::File::for_path(folder)
}

/// Local files dropped on the list are uploaded to the folder shown.
fn accept_drops(ui: &Rc<Ui>) {
    let target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let weak = Rc::downgrade(ui);
    target.connect_drop(move |_, value, _, _| {
        let (Some(ui), Ok(list)) = (weak.upgrade(), value.get::<gdk::FileList>()) else { return false };
        let Some(at) = ui.files.browsing() else { return false };
        list.files().iter().filter_map(gio::File::path).for_each(|p| upload(&ui, &at, p));
        true
    });
    ui.files.list.add_controller(target);
}

fn upload(ui: &Rc<Ui>, at: &Browsing, local: PathBuf) {
    if local.is_dir() {
        return ui.toast("Folders can\u{2019}t be uploaded yet; upload the files in them.");
    }
    let name = local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    copy(ui, at.clone(), (name, local, Way::Up));
}

/// Copies a file of the folder `at`, by name, to or from `local`; uploads refresh the list.
fn copy(ui: &Rc<Ui>, at: Browsing, (name, local, way): (String, PathBuf, Way)) {
    let remote = remote_path::join(&at.dir, &name);
    let job = Job { files: at.files, remote, local, way };
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        if transfers::run(&ui, job).await.is_ok() && way == Way::Up {
            files_view::reload(&ui);
        }
    });
}
