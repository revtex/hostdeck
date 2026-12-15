//! Manage Macros: the saved macros, each with its name, its keys (one line per Enter, control
//! keys written with a caret) and the pause after each Enter.

use std::rc::{Rc, Weak};

use adw::prelude::*;
use hostdeck_core::automation::{self, DEFAULT_PAUSE_MS, Macro};
use hostdeck_store::new_id;

use crate::form::{self, entry, group, text};
use crate::item_list::{self, Items, Row};
use crate::ui::Ui;

const KEYS_NOTE: &str = "One line per Enter. Control keys are written with a caret: ^C for Ctrl+C, ^[ for Escape, ^? for Backspace, ^^ for a caret.";

/// Shows the list of macros.
pub fn show(ui: &Rc<Ui>) {
    item_list::show(ui.window.upcast_ref(), ("Macros", "Add a Macro"), Rc::new(MacroList(Rc::downgrade(ui))));
}

struct MacroList(Weak<Ui>);

impl Items for MacroList {
    fn rows(&self) -> Vec<Row> {
        let Some(ui) = self.0.upgrade() else { return Vec::new() };
        let state = ui.state.borrow();
        state
            .macros
            .iter()
            .map(|m| Row { id: m.id.clone(), name: m.name.clone(), detail: summary(&m.keys) })
            .collect()
    }

    fn edit(&self, id: Option<&str>, done: Rc<dyn Fn()>) {
        let Some(ui) = self.0.upgrade() else { return };
        let found = id.and_then(|id| ui.state.borrow().macros.iter().find(|m| m.id == id).cloned());
        edit(&ui, found.unwrap_or_default(), done);
    }

    fn delete(&self, id: &str) {
        if let Some(ui) = self.0.upgrade() {
            ui.state.borrow_mut().macros.retain(|m| m.id != id);
            crate::macros::saved(&ui);
        }
    }
}

/// The first line of the keys, for the list.
fn summary(keys: &str) -> String {
    let text = automation::to_caret(keys);
    let lines = text.lines().count();
    let first = text.lines().next().unwrap_or_default().chars().take(40).collect::<String>();
    if lines > 1 { format!("{first} \u{2026} ({lines} lines)") } else { first }
}

fn edit(ui: &Rc<Ui>, current: Macro, done: Rc<dyn Fn()>) {
    let name = entry("Name", Some(&current.name));
    let pause = entry(&format!("Pause After Each Enter (milliseconds; {DEFAULT_PAUSE_MS} if empty)"), None);
    pause.set_text(&current.pause_ms.map(|p| p.to_string()).unwrap_or_default());
    let keys =
        gtk::TextView::builder().monospace(true).wrap_mode(gtk::WrapMode::Char).height_request(160).build();
    keys.buffer().set_text(&automation::to_caret(&current.keys));
    let keys = crate::a11y::named(keys, "Keys to type");
    let frame = gtk::Frame::builder().child(&keys).build();
    let page = adw::PreferencesPage::new();
    page.add(&group("Macro", "", &[name.upcast_ref(), pause.upcast_ref()]));
    page.add(&group("Keys", KEYS_NOTE, &[frame.upcast_ref()]));
    let weak = Rc::downgrade(ui);
    let title = if current.id.is_empty() { "New Macro" } else { "Edit Macro" };
    let dialog = form::dialog(title, &page, move || {
        let ui = weak.upgrade().ok_or("the window closed")?;
        let typed = automation::from_caret(&keys.buffer().text(
            &keys.buffer().start_iter(),
            &keys.buffer().end_iter(),
            false,
        ));
        let pause_ms = parse_pause(&pause.text())?;
        let name = text(&name).ok_or("the macro needs a name")?;
        store(&ui, Macro { id: current.id.clone(), name, keys: typed, pause_ms });
        done();
        Ok(())
    });
    dialog.present(Some(&ui.window));
}

fn parse_pause(text: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| format!("\u{201c}{text}\u{201d} isn\u{2019}t a number of milliseconds"))
}

fn store(ui: &Rc<Ui>, mut changed: Macro) {
    let mut state = ui.state.borrow_mut();
    match state.macros.iter_mut().find(|m| !changed.id.is_empty() && m.id == changed.id) {
        Some(existing) => *existing = changed,
        None => {
            changed.id = new_id();
            state.macros.push(changed);
        }
    }
    drop(state);
    crate::macros::saved(ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries_and_pauses() {
        assert_eq!(summary("ls\rpwd\r"), "ls \u{2026} (2 lines)");
        assert_eq!(summary("\u{3}"), "^C");
        assert_eq!(parse_pause(" "), Ok(None));
        assert_eq!(parse_pause("50"), Ok(Some(50)));
        assert!(parse_pause("soon").is_err());
    }
}
