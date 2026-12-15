//! Links in terminals: web addresses in the output, and links programs mark themselves (OSC 8),
//! show a hand pointer, and Ctrl+click opens them with the desktop's browser.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio};
use vte::prelude::*;

use crate::ui::Ui;

/// PCRE2's multi-line flag, which VTE needs on every pattern it matches.
const PCRE2_MULTILINE: u32 = 0x0000_0400;

pub fn add(ui: &Rc<Ui>, terminal: &vte::Terminal) {
    terminal.set_allow_hyperlink(true);
    if let Ok(regex) = vte::Regex::for_match(hostdeck_automation::LINK_PATTERN, PCRE2_MULTILINE) {
        let tag = terminal.match_add_regex(&regex, 0);
        terminal.match_set_cursor_name(tag, "pointer");
    }
    // Before the terminal's own clicks, which would start a selection.
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_PRIMARY)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let ui = Rc::downgrade(ui);
    click.connect_pressed(move |gesture, _, x, y| {
        ui.upgrade().inspect(|ui| open_at(ui, gesture, (x, y)));
    });
    terminal.add_controller(click);
}

fn open_at(ui: &Rc<Ui>, gesture: &gtk::GestureClick, (x, y): (f64, f64)) {
    if !gesture.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) {
        return;
    }
    let Some(terminal) = gesture.widget().and_downcast::<vte::Terminal>() else { return };
    let Some(link) = terminal.check_hyperlink_at(x, y).or_else(|| terminal.check_match_at(x, y).0) else {
        return;
    };
    gesture.set_state(gtk::EventSequenceState::Claimed);
    let weak = Rc::downgrade(ui);
    gtk::UriLauncher::new(&link).launch(Some(&ui.window), gio::Cancellable::NONE, move |done| {
        if let (Err(e), Some(ui)) = (done, weak.upgrade()) {
            ui.toast(&format!("Couldn\u{2019}t open the link: {e}"));
        }
    });
}
