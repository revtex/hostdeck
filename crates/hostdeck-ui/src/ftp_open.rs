//! Opening an FTP connection: it has no terminal, so it opens in the sidebar's Files page. The
//! login runs off the window's thread; its password question comes up as a dialog, and a
//! password the user asked to keep is saved once it has worked.

use std::rc::{Rc, Weak};
use std::sync::Arc;

use gtk::glib;
use gtk::prelude::*;
use hostdeck_core::ftp_plan::{self, FtpPlan};
use hostdeck_core::ssh_plan::Target;
use hostdeck_session::{Event, Events};
use tokio::sync::mpsc;

use crate::files_view::{self, Browsing, off_thread};
use crate::keyring::{self, Saved};
use crate::prompts::Asker;
use crate::remote_files::RemoteFiles;
use crate::state::Spec;
use crate::ui::Ui;

/// Connects to the FTP server of `spec` and shows its files.
pub fn open(ui: &Rc<Ui>, spec: &Spec) {
    let plan = {
        let state = ui.state.borrow();
        let target = Target { id: spec.id.as_deref(), name: &spec.title, settings: &spec.settings };
        ftp_plan::plan(&state.profiles, &target)
    };
    let plan = match plan {
        Ok(plan) => plan,
        Err(why) => return ui.toast(&format!("Can\u{2019}t open {}: {why}", spec.title)),
    };
    let source = format!("ftp:{}", spec.id.as_deref().unwrap_or(&spec.title));
    ui.files.want(&source, &spec.title);
    ui.split_view.set_show_sidebar(true);
    let (session, remote) = hostdeck_session::pair();
    glib::spawn_future_local(answer(Rc::downgrade(ui), session.events));
    glib::spawn_future_local(connect(Rc::downgrade(ui), (plan, remote.events, source)));
}

async fn connect(ui: Weak<Ui>, (plan, events, source): (FtpPlan, Events, String)) {
    let title = plan.label.clone();
    let job = async move {
        let files = hostdeck_ftp::open(&plan, &events).await?;
        let home = files.home().await?;
        Ok::<_, String>((files, home))
    };
    let Some((ui, opened)) = off_thread(&ui, job).await else { return };
    match opened {
        Ok((files, dir)) => {
            let files = Arc::new(RemoteFiles::Ftp(files));
            files_view::browse(&ui, (title, Browsing { pane: source, files, dir }));
        }
        Err(why) if ui.files.wants(&source) => {
            ui.files.pane_gone(&source);
            ui.toast(&format!("Can\u{2019}t open {title}: {why}"));
        }
        Err(_) => {}
    }
}

/// Answers the login's questions until it is done.
async fn answer(ui: Weak<Ui>, mut events: mpsc::UnboundedReceiver<Event>) {
    while let Some(event) = events.recv().await {
        let Some(ui) = ui.upgrade() else { return };
        match event {
            Event::Ask(question, reply) => {
                let parent = ui.window.clone().upcast();
                Asker { ui: ui.clone(), parent }.answer(question, reply).await;
            }
            Event::SaveSecret { key, label, secret } => {
                keyring::save(&ui, Saved { key, label, value: secret })
            }
            _ => {}
        }
    }
}
