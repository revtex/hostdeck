//! Where typed keys go: to the pane's own session, or to every pane of its tab, or to every
//! terminal, when typing is shared (clusters, "MultiExec"). While a macro is recorded, the keys
//! are kept too. A tab that shares typing shows a keyboard on its tab.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_session::Command;

use crate::panes;
use crate::ui::{Ui, page_of};

#[derive(Default)]
pub struct Typing {
    /// Keys kept for the macro being recorded.
    pub recording: RefCell<Option<String>>,
    /// Typing goes to every terminal open.
    pub to_all: Cell<bool>,
    /// The tabs whose typing goes to all their panes, by their top widget.
    shared: RefCell<Vec<glib::WeakRef<gtk::Widget>>>,
}

impl Typing {
    fn is_shared(&self, root: &gtk::Widget) -> bool {
        self.shared.borrow().iter().any(|w| w.upgrade().as_ref() == Some(root))
    }

    /// Makes typing in the tab whose top widget is `root` go to all its panes, or not.
    pub fn share(&self, root: &gtk::Widget, on: bool) {
        let mut shared = self.shared.borrow_mut();
        shared.retain(|w| w.upgrade().is_some_and(|w| &w != root));
        if on {
            shared.push(root.downgrade());
        }
    }
}

/// Keys the user typed into `terminal`.
pub fn typed(ui: &Rc<Ui>, terminal: &vte::Terminal, text: &str) {
    if let Some(keys) = ui.typing.recording.borrow_mut().as_mut() {
        keys.push_str(text);
    }
    send(ui, terminal, text);
}

/// Types `text` where keys typed into `terminal` go.
pub fn send(ui: &Ui, terminal: &vte::Terminal, text: &str) {
    for target in targets(ui, terminal) {
        ui.sessions.send(target.widget_name().as_str(), Command::Input(text.as_bytes().to_vec()));
    }
}

fn targets(ui: &Ui, terminal: &vte::Terminal) -> Vec<vte::Terminal> {
    if ui.typing.to_all.get() {
        return ui.open_terminals();
    }
    match tab_root(terminal).filter(|root| ui.typing.is_shared(root)) {
        Some(root) => panes::terminals(&root),
        None => vec![terminal.clone()],
    }
}

/// The top widget of the tab `widget` is in.
fn tab_root(widget: &vte::Terminal) -> Option<gtk::Widget> {
    let view = widget.ancestor(adw::TabView::static_type()).and_downcast::<adw::TabView>()?;
    page_of(&view, widget.upcast_ref()).map(|page| page.child())
}

/// Shares typing among the panes of the selected tab, or stops it.
pub fn toggle_tab(ui: &Rc<Ui>) {
    if let Some(page) = ui.tabs.selected_page() {
        let on = !ui.typing.is_shared(&page.child());
        share_page(ui, &page, on);
        let note = if on {
            "Typing in this tab goes to all its panes"
        } else {
            "Typing in this tab goes to one pane"
        };
        ui.toast(note);
    }
}

/// Shares typing among the panes of `page`, or stops it, and marks the tab.
pub fn share_page(ui: &Ui, page: &adw::TabPage, on: bool) {
    ui.typing.share(&page.child(), on);
    let icon = on.then(|| gio::ThemedIcon::new("input-keyboard-symbolic"));
    page.set_indicator_icon(icon.as_ref());
    page.set_indicator_tooltip(if on { "Typing goes to every pane of this tab" } else { "" });
}

/// Sends typing to every terminal open, or stops it.
pub fn toggle_all(ui: &Rc<Ui>) {
    let on = !ui.typing.to_all.get();
    ui.typing.to_all.set(on);
    ui.toast(if on { "Typing goes to every terminal" } else { "Typing goes to one pane" });
}
