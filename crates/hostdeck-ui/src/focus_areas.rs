//! F6 moves the keyboard between the window's two areas: the sidebar (connections or files)
//! and the open tab (its terminal or remote desktop). Terminals keep Tab for themselves, so
//! without this the keyboard could not leave one.
//!
//! Plain F6 and F9 (show or hide the sidebar) belong to the program while a terminal or a
//! remote desktop has the keyboard (htop's Kill, Midnight Commander's Move and menu);
//! Ctrl+F6 and Ctrl+F9 work everywhere.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::panes;
use crate::ui::Ui;

/// Plain F6 and F9, before any widget sees them, unless a session has the keyboard.
pub fn add_function_keys(ui: &Rc<Ui>) {
    let controller = gtk::ShortcutController::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    for (key, action) in [("F6", "win.switch-area"), ("F9", "win.toggle-sidebar")] {
        let run = gtk::CallbackAction::new(move |widget, _| outside_sessions(widget, action));
        controller.add_shortcut(gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string(key), Some(run)));
    }
    ui.window.add_controller(controller);
}

/// Runs `action` unless a terminal or a remote desktop has the keyboard.
fn outside_sessions(window: &gtk::Widget, action: &str) -> glib::Propagation {
    let focus = window.root().and_then(|root| gtk::prelude::RootExt::focus(&root));
    let in_session = focus.is_some_and(|f| f.is::<vte::Terminal>() || f.is::<gtk::Picture>());
    if in_session {
        return glib::Propagation::Proceed;
    }
    _ = window.activate_action(action, None);
    glib::Propagation::Stop
}

/// Moves the focus to the area it isn't in.
pub fn switch(ui: &Rc<Ui>) {
    let focus = gtk::prelude::GtkWindowExt::focus(&ui.window);
    let in_sidebar = match (focus, ui.split_view.sidebar()) {
        (Some(focus), Some(sidebar)) => focus.is_ancestor(&sidebar),
        _ => false,
    };
    // With no tab open, the sidebar is the only area.
    if !(in_sidebar && focus_tab(ui)) {
        focus_sidebar(ui);
    }
}

/// Focuses the open tab's terminal, or the first thing in it that takes the keyboard.
fn focus_tab(ui: &Ui) -> bool {
    let Some(page) = ui.tabs.selected_page() else { return false };
    match panes::first_terminal(&page.child()) {
        Some(terminal) => terminal.grab_focus(),
        None => page.child().child_focus(gtk::DirectionType::TabForward),
    }
}

fn focus_sidebar(ui: &Ui) {
    ui.split_view.set_show_sidebar(true);
    if !ui.sidebar.focus_list() {
        ui.split_view.sidebar().inspect(|s| _ = s.child_focus(gtk::DirectionType::TabForward));
    }
}
