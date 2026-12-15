//! The rest of the SSH Keys window's detail pane: the connections that use a key (each opened
//! or edited from there), the page for a key file that wasn't found (use a matching key, or
//! choose one), the first-run page and the page when nothing is chosen.

use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::key_actions;
use crate::key_detail::{label, on_click, scrolled};
use crate::key_entries::{Entry, matching};
use crate::key_manager::{KeyManager, short};
use crate::ui::Ui;

/// "Used By", then a row for each connection that names the key.
pub fn used_by(manager: &Rc<KeyManager>, entry: &Entry) -> gtk::Box {
    let section = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
    section.append(&label("Used By", &["key-caption"]));
    if let Some(note) = usage_note(entry) {
        section.append(&label(&note, &["dim-label"]));
    }
    let Some(ui) = manager.ui.upgrade() else { return section };
    let rows: Vec<gtk::Box> = entry.users.iter().filter_map(|id| user_row(manager, &ui, id)).collect();
    if !rows.is_empty() {
        let list = gtk::ListBox::builder()
            .css_classes(["key-users"])
            .selection_mode(gtk::SelectionMode::None)
            .build();
        rows.iter().for_each(|row| list.append(row));
        section.append(&list);
    }
    section
}

fn usage_note(entry: &Entry) -> Option<String> {
    let plural = |n: usize| if n == 1 { "connection sets" } else { "connections set" };
    match (entry.users.len(), entry.tried_by) {
        (0, 0) => Some("No saved connection uses this key.".into()),
        (_, 0) => None,
        (_, tried) => {
            Some(format!("{tried} {} no key file and try this one, as OpenSSH does.", plural(tried)))
        }
    }
}

/// The connection `id` as "Folder / name", with Open and Edit.
fn user_row(manager: &Rc<KeyManager>, ui: &Ui, id: &str) -> Option<gtk::Box> {
    let state = ui.state.borrow();
    let (folder, connection) = state.tree.find(id)?;
    let place: Vec<&str> = folder.iter().map(String::as_str).chain([connection.name.as_str()]).collect();
    let row = gtk::Box::builder().spacing(8).build();
    let icon = gtk::Image::from_icon_name("utilities-terminal-symbolic");
    icon.add_css_class("dim-label");
    row.append(&icon);
    let name = gtk::Label::builder().label(place.join(" / ")).xalign(0.0).hexpand(true).build();
    name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    row.append(&name);
    let (open_id, edit_id, weak) = (id.to_string(), id.to_string(), Rc::downgrade(manager));
    let open = move |ui: &Rc<Ui>, _| {
        weak.upgrade().inspect(|manager| manager.close());
        crate::commands::open_saved(ui, &open_id);
    };
    row.append(&link(manager, ("Open", &format!("Open {}", connection.name)), open));
    let edit =
        move |ui: &Rc<Ui>, _| crate::editor::edit(ui, crate::editor::Target::Existing(edit_id.clone()));
    row.append(&link(manager, ("Edit", &format!("Edit {}", connection.name)), edit));
    Some(row)
}

/// A small flat text button; `name` tells screen readers which connection it is for.
fn link(
    manager: &Rc<KeyManager>,
    (text, name): (&str, &str),
    run: impl Fn(&Rc<Ui>, Rc<dyn Fn()>) + 'static,
) -> gtk::Button {
    let button = gtk::Button::builder().label(text).css_classes(["flat"]).valign(gtk::Align::Center).build();
    button.add_css_class("key-link");
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    on_click(manager, &button, run);
    button
}

/// A key file connections name that wasn't found: use a key that matches it, or choose one.
pub fn missing(manager: &Rc<KeyManager>, entry: &Rc<Entry>) -> gtk::Widget {
    let count = entry.users.len();
    let named =
        if count == 1 { "1 connection names it".to_string() } else { format!("{count} connections name it") };
    let text = format!("{}\n\n{} {named}.", entry.path, entry.problem);
    let page = adw::StatusPage::builder()
        .icon_name("dialog-question-symbolic")
        .title(entry.label())
        .description(glib::markup_escape_text(&text).as_str())
        .child(&missing_buttons(manager, entry))
        .build();
    page.add_css_class("compact");
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    body.append(&page);
    body.append(&used_by(manager, entry));
    scrolled(&body)
}

fn missing_buttons(manager: &Rc<KeyManager>, entry: &Entry) -> gtk::Box {
    let row = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
    let old = entry.path.clone();
    if let Some(found) = matching(&entry.path, &manager.entries.borrow()) {
        let (new, chosen) = (short(Path::new(&found.path)), found.path.clone());
        let button = pill(&format!("Use {}", found.name()), true);
        let (old, choose) = (old.clone(), manager.refill_choosing());
        on_click(manager, &button, move |ui, _| {
            let (choose, chosen) = (choose.clone(), chosen.clone());
            key_actions::repoint(ui, (&old, &new), Rc::new(move || choose(Path::new(&chosen))));
        });
        row.append(&button);
    }
    let choose = pill("Choose Key File\u{2026}", false);
    on_click(manager, &choose, move |ui, done| key_actions::choose_for(ui, &old, done));
    row.append(&choose);
    row
}

fn pill(text: &str, main: bool) -> gtk::Button {
    let button = gtk::Button::builder().label(text).css_classes(["pill"]).build();
    main.then(|| button.add_css_class("suggested-action"));
    button
}

/// The first run, with no keys and no connection naming one.
pub fn empty() -> gtk::Widget {
    let row = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
    let generate = pill("Generate Key\u{2026}", true);
    generate.set_action_name(Some("keys.generate"));
    let import = pill("Import Key File\u{2026}", false);
    import.set_action_name(Some("keys.import"));
    row.append(&generate);
    row.append(&import);
    adw::StatusPage::builder()
        .icon_name("dialog-password-symbolic")
        .title("Add Your First Key")
        .description("Generate a new key, or import one from PuTTY or another computer.")
        .child(&row)
        .build()
        .upcast()
}

/// Keys exist, but the search or filter hides them all.
pub fn nothing_chosen() -> gtk::Widget {
    adw::StatusPage::builder()
        .icon_name("dialog-password-symbolic")
        .title("No Key Chosen")
        .description("Choose a key from the list to see its details.")
        .build()
        .upcast()
}
