//! `hostdeck connect NAME [--macro MACRO]`: opens a saved connection, and types a saved macro
//! once it is up. The app action does it; when Hostdeck is already running, GApplication passes
//! the action to the running copy over D-Bus, so the connection opens in its window.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use crate::ui::Ui;

const ACTION: &str = "open-connection";

/// What the command line asked to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    /// A saved connection's name, or its path (`Folder/Name`).
    pub connection: String,
    pub macro_name: Option<String>,
}

/// Adds the action to `app`; it builds the window first if there is none.
pub fn install(app: &adw::Application, keep: Rc<RefCell<Option<Rc<Ui>>>>) {
    let action = gio::SimpleAction::new(ACTION, Some(&<(String, String)>::static_variant_type()));
    let weak = app.downgrade();
    action.connect_activate(move |_, param| {
        let (Some(app), Some((connection, name))) = (weak.upgrade(), param.and_then(|p| p.get())) else {
            return;
        };
        app.activate();
        let ui = keep.borrow().clone();
        let open = Open { connection, macro_name: Some(name).filter(|n: &String| !n.is_empty()) };
        ui.inspect(|ui| open_named(ui, &open));
    });
    app.add_action(&action);
}

/// Asks the running copy, or this one once it is up, to open `open`.
pub fn send(app: &adw::Application, open: &Open) {
    match app.register(None::<&gio::Cancellable>) {
        Ok(_) => {
            let target = (open.connection.as_str(), open.macro_name.as_deref().unwrap_or_default());
            app.activate_action(ACTION, Some(&target.to_variant()));
        }
        Err(e) => eprintln!("{}: {e}", hostdeck_core::naming::COMMAND),
    }
}

fn open_named(ui: &Rc<Ui>, open: &Open) {
    let found = {
        let state = ui.state.borrow();
        state.tree.named(&open.connection).and_then(|id| state.spec(&id))
    };
    let Some(mut spec) = found else {
        return ui.toast(&format!("No saved connection is called \u{201c}{}\u{201d}", open.connection));
    };
    if let Some(name) = open.macro_name.as_deref() {
        let id =
            ui.state.borrow().macros.iter().find(|m| m.name.eq_ignore_ascii_case(name)).map(|m| m.id.clone());
        match id {
            Some(id) => spec.settings.macro_on_connect = Some(id),
            None => ui.toast(&format!("No macro is called \u{201c}{name}\u{201d}")),
        }
    }
    crate::tabs::open(ui, &spec);
}
