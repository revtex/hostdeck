//! The Files page of the sidebar: the folders of the SSH terminal last clicked in, over its own
//! connection (an SFTP channel beside the shell), or of an FTP connection opened from the
//! sidebar (`ftp_open`). It can follow an SSH terminal's folder when the remote shell reports it
//! (OSC 7). What can be done with files lives in `files_actions`.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::remote_path;
use hostdeck_session::files::Entry;
use hostdeck_ssh::Link;
use vte::prelude::*;

use crate::edit_remote::RemoteFile;
use crate::remote_files::RemoteFiles;
use crate::transfers::Transfers;
use crate::ui::Ui;

pub struct FilesView {
    pub widget: adw::ToolbarView,
    /// The `files` actions, there from the start so buttons and menus find them.
    pub actions: gio::SimpleActionGroup,
    pub transfers: Transfers,
    title: adw::WindowTitle,
    path: gtk::Entry,
    pub(crate) list: gtk::ListBox,
    stack: gtk::Stack,
    follow: gtk::ToggleButton,
    /// The source being browsed or connected to: a pane's name, or `ftp:` and a connection.
    wanted: RefCell<Option<String>>,
    /// The command to run once the FTP connection shown is let go.
    pub after: RefCell<Option<crate::connect_prep::After>>,
    current: RefCell<Option<Browsing>>,
    entries: RefCell<Vec<Entry>>,
    /// Remote files open in local apps.
    pub edits: RefCell<Vec<crate::edit_remote::Editing>>,
    edits_opened: Cell<u64>,
}

/// What the browser shows: a source's files, and the folder.
#[derive(Clone)]
pub struct Browsing {
    /// The pane's name, or `ftp:` and the connection.
    pub pane: String,
    pub files: Arc<RemoteFiles>,
    pub dir: String,
}

/// A header button: icon, tooltip, action.
type Button = (&'static str, &'static str, &'static str);

const HEADER_BUTTONS: [Button; 3] = [
    ("view-refresh-symbolic", "Refresh", "files.refresh"),
    ("folder-new-symbolic", "New Folder", "files.new-folder"),
    ("document-send-symbolic", "Upload Files", "files.upload"),
];

const PATH_BUTTONS: [Button; 2] =
    [("go-up-symbolic", "Up One Folder", "files.up"), ("go-home-symbolic", "Home Folder", "files.home")];

fn path_entry() -> gtk::Entry {
    crate::a11y::named(gtk::Entry::builder().hexpand(true).placeholder_text("Folder").build(), "Folder")
}

impl FilesView {
    pub fn build() -> FilesView {
        let title = adw::WindowTitle::new("Files", "");
        let path = path_entry();
        let follow = follow_button();
        let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
        let stack = pages(&list);
        let transfers = Transfers::new();
        let (widget, actions) = (adw::ToolbarView::new(), gio::SimpleActionGroup::new());
        widget.insert_action_group("files", Some(&actions));
        widget.add_top_bar(&header(&title));
        widget.add_top_bar(&path_bar(&path, &follow));
        widget.set_content(Some(&stack));
        widget.add_bottom_bar(&transfers.widget);
        FilesView {
            widget,
            actions,
            transfers,
            title,
            path,
            list,
            stack,
            follow,
            wanted: RefCell::default(),
            after: RefCell::default(),
            current: RefCell::default(),
            entries: RefCell::default(),
            edits: RefCell::default(),
            edits_opened: Cell::new(0),
        }
    }

    /// Wires the path entry, the rows and the actions.
    pub fn connect(ui: &Rc<Ui>) {
        let weak = Rc::downgrade(ui);
        ui.files.path.connect_activate(move |entry| {
            weak.upgrade().inspect(|ui| go(ui, entry.text().trim().to_string()));
        });
        let weak = Rc::downgrade(ui);
        ui.files.list.connect_row_activated(move |_, row| {
            weak.upgrade().inspect(|ui| activated(ui, row.index()));
        });
        crate::files_actions::install(ui);
    }

    /// A number for the next file opened for editing.
    pub fn next_edit(&self) -> u64 {
        self.edits_opened.set(self.edits_opened.get() + 1);
        self.edits_opened.get()
    }

    pub fn browsing(&self) -> Option<Browsing> {
        self.current.borrow().clone()
    }

    /// The entry a row shows.
    pub fn entry(&self, index: i32) -> Option<Entry> {
        self.entries.borrow().get(usize::try_from(index).ok()?).cloned()
    }

    /// The entry called `name` in the folder shown.
    pub fn named(&self, name: &str) -> Option<Entry> {
        self.entries.borrow().iter().find(|e| e.name == name).cloned()
    }

    /// Starts connecting to `source`, and shows the page; until it is ready the header says so.
    pub fn want(&self, source: &str, title: &str) {
        self.wanted.replace(Some(source.to_string()));
        self.after.replace(None);
        self.title.set_subtitle(&format!("Connecting to {title}\u{2026}"));
        let stack = self.widget.ancestor(adw::ViewStack::static_type()).and_downcast::<adw::ViewStack>();
        stack.inspect(|s| s.set_visible_child(&self.widget));
    }

    /// Whether `source` is still the one wanted.
    pub fn wants(&self, source: &str) -> bool {
        self.wanted.borrow().as_deref() == Some(source)
    }

    /// The pane's connection ended or the pane closed: stop browsing it.
    pub fn pane_gone(&self, pane: &str) {
        if self.wanted.borrow().as_deref() == Some(pane) {
            self.wanted.replace(None);
            self.after.replace(None);
            self.current.replace(None);
            self.entries.replace(Vec::new());
            self.title.set_subtitle("");
            self.stack.set_visible_child_name("none");
        }
    }
}

fn follow_button() -> gtk::ToggleButton {
    gtk::ToggleButton::builder()
        .icon_name("find-location-symbolic")
        .tooltip_text("Follow the Terminal\u{2019}s Folder (when its shell reports it)")
        .build()
}

fn header(title: &adw::WindowTitle) -> adw::HeaderBar {
    let header = adw::HeaderBar::builder().title_widget(title).build();
    HEADER_BUTTONS.iter().for_each(|b| header.pack_end(&button(b)));
    header
}

fn button(&(icon, tooltip, action): &Button) -> gtk::Button {
    gtk::Button::builder().icon_name(icon).tooltip_text(tooltip).action_name(action).build()
}

fn path_bar(path: &gtk::Entry, follow: &gtk::ToggleButton) -> gtk::Box {
    let bar = gtk::Box::builder().spacing(4).margin_start(8).margin_end(8).margin_bottom(6).build();
    PATH_BUTTONS.iter().for_each(|b| bar.append(&button(b)));
    bar.append(path);
    bar.append(follow);
    bar
}

/// "none" when no session is browsed, else "list".
fn pages(list: &gtk::ListBox) -> gtk::Stack {
    let stack = gtk::Stack::new();
    stack.add_named(&no_session(), Some("none"));
    stack.add_named(&gtk::ScrolledWindow::builder().child(list).vexpand(true).build(), Some("list"));
    stack
}

fn no_session() -> adw::StatusPage {
    adw::StatusPage::builder()
        .icon_name("folder-remote-symbolic")
        .title("Nothing to Browse")
        .description("Click in a connected SSH terminal, or open an FTP connection, to browse files here.")
        .css_classes(["compact"])
        .build()
}

/// A terminal got the focus: browse its files, if it is a connected SSH pane.
pub fn pane_focused(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    let name = terminal.widget_name();
    if ui.files.wanted.borrow().as_deref() != Some(name.as_str()) {
        attach(ui, terminal);
    }
}

/// A pane's session connected: browse it if nothing else is browsed, or if it was before.
pub fn pane_connected(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    let wanted = ui.files.wanted.borrow().clone();
    if wanted.is_none_or(|w| w == terminal.widget_name().as_str()) {
        attach(ui, terminal);
    }
}

/// The pane's shell reported a new folder.
pub fn folder_changed(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    let shown = ui.files.current.borrow().as_ref().is_some_and(|c| c.pane == terminal.widget_name().as_str());
    let uri = terminal.current_directory_uri();
    if let (true, true, Some(dir)) =
        (shown, ui.files.follow.is_active(), uri.and_then(|u| remote_path::from_uri(&u)))
    {
        go(ui, dir);
    }
}

fn attach(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    let pane = terminal.widget_name().to_string();
    let Some(link) = ui.sessions.files_link(&pane).filter(Link::is_connected) else { return };
    ui.files.wanted.replace(Some(pane.clone()));
    let title = ui.spec_of(terminal).map(|s| s.title).unwrap_or_default();
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some((ui, opened)) = off_thread(&weak, opening(link)).await else { return };
        match opened {
            Ok((files, dir)) => {
                let files = Arc::new(RemoteFiles::Sftp(files));
                browse(&ui, (title, Browsing { pane, files, dir }));
            }
            Err(why) => ui.toast(&format!("Can\u{2019}t browse files: {why}")),
        }
    });
}

/// Shows a source that has just connected, if it is still the one wanted.
pub fn browse(ui: &Rc<Ui>, (title, browsing): (String, Browsing)) {
    if !ui.files.wants(&browsing.pane) {
        return;
    }
    ui.files.title.set_subtitle(&title);
    let dir = browsing.dir.clone();
    ui.files.current.replace(Some(browsing));
    go(ui, dir);
}

async fn opening(link: Link) -> Result<(hostdeck_ssh::Files, String), String> {
    let files = link.files().await.map_err(|f| f.0)?;
    let home = files.home().await.map_err(|f| f.0)?;
    Ok((files, home))
}

/// Runs `job` off the window's thread, then hands back the window with the result.
pub async fn off_thread<T: Send + 'static>(
    ui: &Weak<Ui>,
    job: impl Future<Output = T> + Send + 'static,
) -> Option<(Rc<Ui>, T)> {
    let background = ui.upgrade()?.background.clone();
    let result = background.run(job).await?;
    Some((ui.upgrade()?, result))
}

/// Shows the folder `dir`.
pub fn go(ui: &Rc<Ui>, dir: String) {
    let Some(browsing) = ui.files.browsing() else { return };
    let files = browsing.files.clone();
    let listing = dir.clone();
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let job = async move { files.list(&listing).await };
        let Some((ui, listed)) = off_thread(&weak, job).await else { return };
        match listed {
            Ok(entries) => show(&ui, (Browsing { dir, ..browsing }, entries)),
            Err(why) => {
                ui.files.path.set_text(&browsing.dir);
                ui.toast(&format!("Can\u{2019}t open {dir}: {why}"));
            }
        }
    });
}

/// Lists the folder shown again.
pub fn reload(ui: &Rc<Ui>) {
    if let Some(browsing) = ui.files.browsing() {
        go(ui, browsing.dir);
    }
}

/// Shows a folder's entries, if the browser still shows that pane.
fn show(ui: &Ui, (listed, entries): (Browsing, Vec<Entry>)) {
    let view = &ui.files;
    let mut current = view.current.borrow_mut();
    let Some(browsing) = current.as_mut().filter(|c| c.pane == listed.pane) else { return };
    view.path.set_text(&listed.dir);
    browsing.dir = listed.dir;
    view.list.remove_all();
    entries.iter().for_each(|entry| view.list.append(&crate::files_rows::row(entry)));
    view.entries.replace(entries);
    view.stack.set_visible_child_name("list");
}

fn activated(ui: &Rc<Ui>, index: i32) {
    let (Some(entry), Some(browsing)) = (ui.files.entry(index), ui.files.browsing()) else { return };
    let path = remote_path::join(&browsing.dir, &entry.name);
    if entry.dir || entry.link {
        go(ui, path);
    } else {
        crate::edit_remote::open(ui, RemoteFile { files: browsing.files, path });
    }
}
