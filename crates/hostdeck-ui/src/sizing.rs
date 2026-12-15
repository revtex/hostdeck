//! Starting sizes: the main window takes most of the screen, and each dialog shown on it grows
//! with it, once, from the size it was made with, along with the width limits inside it
//! (`hostdeck_core::sizes`). Alerts size themselves and are left alone.

use adw::prelude::*;
use gtk::{gdk, gio};
use hostdeck_core::sizes::{self, BASE_WINDOW};

/// Marks a dialog already grown, so one shown again under a closed alert isn't grown twice.
const GROWN: &str = "hostdeck-grown";

/// The main window's starting size, from the first screen's size.
pub fn main_window() -> (i32, i32) {
    let screen = gdk::Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_downcast::<gdk::Monitor>()
        .map(|monitor| monitor.geometry());
    screen.map_or(BASE_WINDOW, |area| sizes::main_window((area.width(), area.height())))
}

/// How much bigger than the base the main window is now (1 when there is none yet), for
/// widths in panes built after their dialog showed.
pub fn growth() -> f64 {
    let app = gio::Application::default().and_downcast::<gtk::Application>();
    let window = app.and_then(|app| app.active_window());
    window.map_or(1.0, |window| sizes::growth((window.width(), window.height())))
}

/// `size` grown with the main window.
pub fn grown(size: i32) -> i32 {
    sizes::grown(size, growth())
}

/// The main window's split view, its sidebar widened as much as the window's starting size grew.
pub fn split_view(sidebar: &adw::ToolbarView, content: &adw::ToolbarView) -> adw::OverlaySplitView {
    let split = adw::OverlaySplitView::builder().sidebar(sidebar).content(content).build();
    let growth = sizes::growth(main_window());
    split.set_max_sidebar_width(split.max_sidebar_width() * growth);
    split.set_min_sidebar_width(split.min_sidebar_width() * growth);
    split
}

/// Grows each dialog shown on `window`, and the widths inside it, once.
pub fn follow_dialogs(window: &adw::ApplicationWindow) {
    window.connect_visible_dialog_notify(|window| {
        let Some(dialog) = window.visible_dialog() else { return };
        if dialog.is::<adw::AlertDialog>() || dialog.has_css_class(GROWN) {
            return;
        }
        dialog.add_css_class(GROWN);
        let size = (window.width(), window.height());
        grow(&dialog, size);
        grow_clamps(dialog.upcast_ref(), sizes::growth(size));
    });
}

/// Scales the sizes `dialog` sets; one it leaves to its contents (-1) stays so.
fn grow(dialog: &adw::Dialog, window: (i32, i32)) {
    let made = (dialog.content_width(), dialog.content_height());
    let base = (if made.0 > 0 { made.0 } else { 1 }, if made.1 > 0 { made.1 } else { 1 });
    let (width, height) = sizes::dialog(base, window);
    (made.0 > 0).then(|| dialog.set_content_width(width));
    (made.1 > 0).then(|| dialog.set_content_height(height));
}

/// Widens every width limit under `widget` (the ones libadwaita puts in preferences and
/// status pages too), so the contents fill the grown dialog as they filled the first one.
fn grow_clamps(widget: &gtk::Widget, factor: f64) {
    if let Some(clamp) = widget.downcast_ref::<adw::Clamp>() {
        clamp.set_maximum_size(sizes::grown(clamp.maximum_size(), factor));
        clamp.set_tightening_threshold(sizes::grown(clamp.tightening_threshold(), factor));
    }
    let children = std::iter::successors(widget.first_child(), |child| child.next_sibling());
    children.for_each(|child| grow_clamps(&child, factor));
}
