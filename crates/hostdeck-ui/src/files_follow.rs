//! Keeps the Files page on the server of the tab in use: it changes when another tab is shown,
//! another pane gets the focus, or the pane in use connects. Each pane's folder is remembered,
//! so coming back to a tab shows it where it was left. An FTP connection has no tab: it stays
//! until a connected SSH pane is used.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gtk::glib;
use gtk::prelude::*;
use hostdeck_core::remote_path;
use hostdeck_ssh::Link;
use vte::prelude::*;

use crate::files_view::{Browsing, browse, go, off_thread};
use crate::remote_files::RemoteFiles;
use crate::ui::Ui;

#[derive(Default)]
pub struct Following {
    /// The pane in use; none in a tab without terminals, and after opening an FTP connection.
    active: RefCell<Option<String>>,
    /// The panes used so far, the latest last, to pick one when a split tab is shown.
    used: RefCell<Vec<String>>,
    /// Where each connected pane was browsed last.
    kept: RefCell<HashMap<String, Browsing>>,
}

impl Following {
    fn use_pane(&self, pane: &str) {
        let mut used = self.used.borrow_mut();
        used.retain(|p| p != pane);
        used.push(pane.to_string());
        self.active.replace(Some(pane.to_string()));
    }

    /// No pane is in use now.
    pub fn rest(&self) {
        self.active.replace(None);
    }

    fn is_active(&self, pane: &str) -> bool {
        self.active.borrow().as_deref() == Some(pane)
    }

    /// Remembers the folder shown for the pane in use.
    pub fn keep(&self, shown: &Browsing) {
        if self.is_active(&shown.pane) {
            self.kept.borrow_mut().insert(shown.pane.clone(), shown.clone());
        }
    }

    /// The pane's connection ended, and its files with it.
    pub fn ended(&self, pane: &str) {
        self.kept.borrow_mut().remove(pane);
    }

    /// The pane closed.
    pub fn closed(&self, pane: &str) {
        self.ended(pane);
        self.used.borrow_mut().retain(|p| p != pane);
    }
}

/// The index in `panes` of the one used last, or of the first if none was.
fn latest(used: &[String], panes: &[String]) -> usize {
    used.iter().rev().find_map(|u| panes.iter().position(|p| p == u)).unwrap_or(0)
}

/// Follows the tab shown in `view`, the main window's or a detached one's.
pub fn follow_tabs(ui: &Rc<Ui>, view: &adw::TabView) {
    let weak = Rc::downgrade(ui);
    view.connect_selected_page_notify(move |view| {
        if let (Some(ui), Some(page)) = (weak.upgrade(), view.selected_page()) {
            tab_shown(&ui, &page);
        }
    });
}

fn tab_shown(ui: &Rc<Ui>, page: &adw::TabPage) {
    let terminals = crate::panes::terminals(&page.child());
    let names: Vec<String> = terminals.iter().map(|t| t.widget_name().to_string()).collect();
    let index = latest(&ui.files.following.used.borrow(), &names);
    match terminals.get(index) {
        Some(terminal) => pane_used(ui, terminal),
        None => {
            ui.files.following.rest();
            ui.files.leave_pane();
        }
    }
}

/// A terminal got the focus or its tab was shown: browse its files, if it has any.
pub fn pane_used(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    let pane = terminal.widget_name();
    ui.files.following.use_pane(&pane);
    if ui.files.wants(&pane) {
        return;
    }
    match ui.sessions.files_link(&pane).filter(Link::is_connected) {
        Some(link) => attach(ui, terminal, link),
        None => ui.files.leave_pane(),
    }
}

/// A pane's session connected: browse it if it is the one in use.
pub fn pane_connected(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    if ui.files.following.is_active(&terminal.widget_name()) {
        pane_used(ui, terminal);
    }
}

/// The pane's shell reported a new folder.
pub fn folder_changed(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    let shown = ui.files.browsing().is_some_and(|b| b.pane == terminal.widget_name().as_str());
    if let (true, Some(dir)) = (shown, reported(ui, terminal)) {
        go(ui, dir);
    }
}

/// The folder the pane's shell is in, if the page should follow it and the shell says.
fn reported(ui: &Ui, terminal: &vte::Terminal) -> Option<String> {
    let uri = terminal.current_directory_uri().filter(|_| ui.files.follows_shell())?;
    remote_path::from_uri(&uri)
}

fn attach(ui: &Rc<Ui>, terminal: &vte::Terminal, link: Link) {
    let pane = terminal.widget_name().to_string();
    let title = ui.spec_of(terminal).map(|s| s.title).unwrap_or_default();
    ui.files.switch_to(&pane, &title);
    let reported = reported(ui, terminal);
    let kept = ui.files.following.kept.borrow().get(&pane).cloned();
    if let Some(kept) = kept {
        let dir = reported.unwrap_or(kept.dir);
        return browse(ui, (title, Browsing { dir, ..kept }));
    }
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let Some((ui, opened)) = off_thread(&weak, opening(link)).await else { return };
        match opened {
            Ok((files, home)) => {
                let files = Arc::new(RemoteFiles::Sftp(files));
                browse(&ui, (title, Browsing { pane, files, dir: reported.unwrap_or(home) }));
            }
            Err(why) => {
                ui.files.pane_gone(&pane);
                ui.toast(&format!("Can\u{2019}t browse files: {why}"));
            }
        }
    });
}

async fn opening(link: Link) -> Result<(hostdeck_ssh::Files, String), String> {
    let files = link.files().await.map_err(|f| f.0)?;
    let home = files.home().await.map_err(|f| f.0)?;
    Ok((files, home))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_split_tab_shows_the_pane_used_last() {
        let panes = names(&["pane-1", "pane-2", "pane-3"]);
        assert_eq!(latest(&names(&["pane-3", "pane-2", "pane-9"]), &panes), 1);
        assert_eq!(latest(&names(&["pane-9"]), &panes), 0);
        assert_eq!(latest(&[], &[]), 0);
    }

    #[test]
    fn using_a_pane_again_moves_it_last() {
        let following = Following::default();
        ["a", "b", "a"].iter().for_each(|p| following.use_pane(p));
        assert_eq!(*following.used.borrow(), names(&["b", "a"]));
        assert!(following.is_active("a") && !following.is_active("b"));
        following.closed("a");
        assert_eq!(*following.used.borrow(), names(&["b"]));
        following.rest();
        assert!(!following.is_active("a"));
    }
}
