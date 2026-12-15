//! The transfer queue under the file browser: one row per download or upload, with a progress
//! bar and Cancel. Finished rows go away by themselves; failed ones stay until closed.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use hostdeck_ssh::{Files, Progress, Transfer};

use crate::ui::Ui;

/// How often the bars are redrawn.
const TICK: Duration = Duration::from_millis(200);
/// How long a finished row stays.
const DONE_FOR: u32 = 4;

/// Which way a file goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Down,
    Up,
}

/// One file to copy.
pub struct Job {
    pub files: Arc<Files>,
    pub remote: String,
    pub local: PathBuf,
    pub way: Way,
}

pub struct Transfers {
    pub widget: gtk::ListBox,
}

impl Transfers {
    pub fn new() -> Transfers {
        let widget = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).visible(false).build();
        widget.add_css_class("transfers");
        Transfers { widget }
    }

    fn add(&self, row: &gtk::ListBoxRow) {
        self.widget.append(row);
        self.widget.set_visible(true);
    }
}

/// A queue row's widgets.
struct Row {
    row: gtk::ListBoxRow,
    label: gtk::Label,
    bar: gtk::ProgressBar,
    button: gtk::Button,
}

/// Starts copying a file, shown as a row; `Ok` once it is all there.
pub async fn run(ui: &Rc<Ui>, job: Job) -> Result<(), String> {
    let progress = Arc::new(Progress::default());
    let row = Row::new(&job);
    ui.files.transfers.add(&row.row);
    let p = progress.clone();
    row.button.connect_clicked(move |_| p.cancel());
    let copy = copying(job, progress.clone());
    let handle = ui.background.handle().spawn(copy);
    while !handle.is_finished() {
        glib::timeout_future(TICK).await;
        show(&row.bar, progress.bytes());
    }
    let result = handle.await.unwrap_or_else(|e| Err(e.to_string()));
    row.finished(&ui.files.transfers.widget, &result);
    result
}

async fn copying(job: Job, progress: Arc<Progress>) -> Result<(), String> {
    let done = match job.way {
        Way::Down => job.files.download(&job.transfer(&progress)).await,
        Way::Up => job.files.upload(&job.transfer(&progress)).await,
    };
    done.map_err(|failure| failure.0)
}

impl Job {
    fn transfer<'a>(&'a self, progress: &'a Progress) -> Transfer<'a> {
        Transfer { remote: &self.remote, local: &self.local, progress }
    }
}

impl Row {
    fn new(job: &Job) -> Row {
        let name = hostdeck_core::remote_path::name(&job.remote);
        let verb = if job.way == Way::Down { "Downloading" } else { "Uploading" };
        let label =
            gtk::Label::builder().label(format!("{verb} {name}")).xalign(0.0).ellipsize(pango()).build();
        let bar = gtk::ProgressBar::new();
        let button = gtk::Button::builder().icon_name("process-stop-symbolic").tooltip_text("Cancel").build();
        button.add_css_class("flat");
        let text =
            gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).build();
        text.append(&label);
        text.append(&bar);
        let line = gtk::Box::builder()
            .spacing(6)
            .margin_start(8)
            .margin_end(4)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        line.append(&text);
        line.append(&button);
        let row = gtk::ListBoxRow::builder().child(&line).activatable(false).build();
        Row { row, label, bar, button }
    }

    /// Shows how it ended: a finished row goes soon, a failed one stays until closed.
    fn finished(self, list: &gtk::ListBox, result: &Result<(), String>) {
        let (list, Row { row, label, bar, button }) = (list.clone(), self);
        match result {
            Ok(()) => {
                bar.set_fraction(1.0);
                button.set_sensitive(false);
                glib::timeout_add_seconds_local_once(DONE_FOR, move || remove(&list, &row));
            }
            Err(why) => {
                label.set_label(&format!("{}: {why}", label.label()));
                label.set_tooltip_text(Some(&label.label()));
                button.set_icon_name("window-close-symbolic");
                button.set_tooltip_text(Some("Remove"));
                button.connect_clicked(move |_| remove(&list, &row));
            }
        }
    }
}

fn pango() -> gtk::pango::EllipsizeMode {
    gtk::pango::EllipsizeMode::Middle
}

fn show(bar: &gtk::ProgressBar, (done, total): (u64, u64)) {
    if total > 0 {
        bar.set_fraction(done as f64 / total as f64);
    } else {
        bar.pulse();
    }
}

fn remove(list: &gtk::ListBox, row: &gtk::ListBoxRow) {
    list.remove(row);
    list.set_visible(list.first_child().is_some());
}
