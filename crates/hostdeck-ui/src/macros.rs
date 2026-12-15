//! Macros: what the user types is recorded, saved under a name, and typed again on request
//! (into the focused pane, or when a connection opens), with a pause after each Enter so slow
//! devices keep up. Typed again, a macro goes where typing goes, so a shared tab gets it in
//! every pane.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::automation::Macro;
use hostdeck_store::new_id;

use crate::ui::Ui;

/// Starts recording, or stops and asks for a name to save the macro under.
pub fn toggle_recording(ui: &Rc<Ui>) {
    let recorded = ui.typing.recording.borrow_mut().take();
    match recorded {
        None => {
            ui.typing.recording.replace(Some(String::new()));
            ui.toast("Recording a macro: what you type now is kept. Stop it from the menu.");
        }
        Some(keys) if keys.is_empty() => ui.toast("Nothing was typed, so no macro was saved"),
        Some(keys) => ask_name(ui, keys),
    }
    crate::automation_menu::show_recording(ui);
}

fn ask_name(ui: &Rc<Ui>, keys: String) {
    let dialog = adw::AlertDialog::new(Some("Save Macro"), Some("What should the macro be called?"));
    let name = adw::EntryRow::builder().title("Name").activates_default(true).build();
    let list = gtk::ListBox::builder().css_classes(["boxed-list"]).build();
    list.append(&name);
    dialog.set_extra_child(Some(&list));
    dialog.add_responses(&[("cancel", "Discard"), ("save", "Save")]);
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("save"));
    let (weak, entry) = (Rc::downgrade(ui), name.clone());
    dialog.connect_response(None, move |_, response| {
        if let (Some(ui), "save") = (weak.upgrade(), response) {
            save_new(&ui, name.text().trim(), &keys);
        }
    });
    dialog.present(Some(&ui.window));
    dialog.set_focus(Some(&entry));
}

fn save_new(ui: &Rc<Ui>, name: &str, keys: &str) {
    let name = if name.is_empty() { "Macro" } else { name };
    let made = Macro { id: new_id(), name: name.to_string(), keys: keys.to_string(), pause_ms: None };
    ui.state.borrow_mut().macros.push(made);
    saved(ui);
}

/// Saves the macros and refreshes the menu; a failure is shown.
pub fn saved(ui: &Rc<Ui>) {
    if let Err(e) = ui.state.borrow().save_macros() {
        ui.toast(&format!("Couldn\u{2019}t save the macros: {e}"));
    }
    crate::automation_menu::refresh(ui);
}

/// Types the macro `id` into the focused pane.
pub fn play_in_focus(ui: &Rc<Ui>, id: &str) {
    let host = crate::tabs::PaneHost { window: ui.window.clone(), view: ui.tabs.clone() };
    match host.focused_terminal() {
        Some(terminal) => play_by_id(ui, &terminal, id),
        None => ui.toast("Open a terminal to type the macro into"),
    }
}

/// Types the macro `id` into `terminal`, if it still exists.
pub fn play_by_id(ui: &Rc<Ui>, terminal: &vte::Terminal, id: &str) {
    let found = ui.state.borrow().macros.iter().find(|m| m.id == id).cloned();
    match found {
        Some(m) => play(ui, terminal, m),
        None => ui.toast("That macro no longer exists"),
    }
}

fn play(ui: &Rc<Ui>, terminal: &vte::Terminal, m: Macro) {
    let (weak, pane) = (Rc::downgrade(ui), terminal.downgrade());
    glib::spawn_future_local(async move {
        let pause = Duration::from_millis(u64::from(m.pause_ms()));
        for (i, piece) in m.pieces().iter().enumerate() {
            if i > 0 {
                glib::timeout_future(pause).await;
            }
            let (Some(ui), Some(terminal)) = (weak.upgrade(), pane.upgrade()) else { return };
            crate::typing::send(&ui, &terminal, piece);
        }
    });
}
