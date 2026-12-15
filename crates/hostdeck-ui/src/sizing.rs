//! Starting sizes: the main window takes most of the screen, and each dialog shown on it grows
//! with it, once, from the size it was made with (`hostdeck_core::sizes`). Alerts size
//! themselves and are left alone.

use adw::prelude::*;
use gtk::gdk;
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

/// Grows each dialog shown on `window` to its size.
pub fn follow_dialogs(window: &adw::ApplicationWindow) {
    window.connect_visible_dialog_notify(|window| {
        let Some(dialog) = window.visible_dialog() else { return };
        if dialog.is::<adw::AlertDialog>() || dialog.has_css_class(GROWN) {
            return;
        }
        dialog.add_css_class(GROWN);
        grow(&dialog, (window.width(), window.height()));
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
