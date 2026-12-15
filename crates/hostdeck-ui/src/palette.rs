//! The command palette (Ctrl+Shift+P): type to find any menu command, saved connection, macro,
//! cluster or template, then Enter to run it.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use hostdeck_core::search::words_match;

use crate::items::{Item, folder_label};
use crate::ui::Ui;

/// One thing the palette can run: what it shows, and the window action it activates.
struct Entry {
    title: String,
    detail: String,
    action: &'static str,
    target: Option<glib::Variant>,
}

/// The menu commands, by title and window action.
const COMMANDS: [(&str, &str); 25] = [
    ("New Local Terminal", "new-local"),
    ("New Connection\u{2026}", "new-connection"),
    ("New Folder\u{2026}", "new-folder"),
    ("Quick Connect", "quick-connect"),
    ("Search Connections", "search"),
    ("Show or Hide the Sidebar", "toggle-sidebar"),
    ("Split Right", "split-right"),
    ("Split Down", "split-down"),
    ("Close Pane", "close-pane"),
    ("Find in Terminal", "find"),
    ("Switch Between Sidebar and Tab", "switch-area"),
    ("Type into All Panes of This Tab", "type-to-tab"),
    ("Type into Every Terminal", "type-to-all"),
    ("Record a Macro (or Stop Recording)", "record-macro"),
    ("Manage Macros\u{2026}", "macros"),
    ("Manage Clusters\u{2026}", "clusters"),
    ("Manage Templates\u{2026}", "templates"),
    ("Tunnels", "tunnels"),
    ("Import SSH Config", "import-ssh"),
    ("Import Connections\u{2026}", "import"),
    ("SSH Keys", "ssh-keys"),
    ("Generate SSH Key\u{2026}", "generate-key"),
    ("Preferences", "preferences"),
    ("About Hostdeck", "about"),
    ("Reload Connections", "reload"),
];

pub fn show(ui: &Rc<Ui>) {
    let entries = Rc::new(entries(ui));
    // Filter at once, so Up, Down and Enter always act on what is shown.
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Type a command or a connection")
        .search_delay(0)
        .build();
    let search = crate::a11y::named(search, "Command or connection");
    let list =
        crate::a11y::named(gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build(), "Matches");
    entries.iter().for_each(|entry| list.append(&row(entry)));
    let dialog =
        adw::Dialog::builder().title("Command Palette").content_width(560).content_height(460).build();
    dialog.set_child(Some(&layout(&search, &list)));
    filter_as_typed(&search, &list, &entries);
    run_on_activate(ui, (&dialog, &list), &entries);
    keys(&search, &list);
    close_on_escape(&search, &dialog);
    dialog.present(Some(&ui.window));
    search.grab_focus();
    select_first(&list);
}

fn entries(ui: &Ui) -> Vec<Entry> {
    let command = |(title, action): &(&str, &'static str)| Entry {
        title: title.to_string(),
        detail: shortcut(ui, action),
        action,
        target: None,
    };
    let mut entries: Vec<Entry> = COMMANDS.iter().filter(|(_, a)| has_action(ui, a)).map(command).collect();
    entries.extend(saved(ui));
    entries
}

/// Saved connections, macros, clusters and templates.
fn saved(ui: &Ui) -> Vec<Entry> {
    let state = ui.state.borrow();
    let mut entries: Vec<Entry> =
        state.tree.connections().into_iter().map(|(path, c)| connection(&path, c)).collect();
    let macros = state.macros.iter().map(|m| (m.name.as_str(), m.id.as_str()));
    entries.extend(macros.map(named(("Play Macro", "play-macro"))));
    let clusters = state.clusters.iter().map(|c| (c.name.as_str(), c.id.as_str()));
    entries.extend(clusters.map(named(("Open Cluster", "open-cluster"))));
    let templates = state.templates.iter().map(|t| (t.name.as_str(), t.id.as_str()));
    entries.extend(templates.map(named(("New from Template", "new-from-template"))));
    entries
}

/// Makes an entry for a named thing (a macro, cluster or template) and its id.
fn named((kind, action): (&str, &'static str)) -> impl Fn((&str, &str)) -> Entry {
    move |(name, id)| Entry {
        title: format!("{kind}: {name}"),
        detail: String::new(),
        action,
        target: Some(id.to_variant()),
    }
}

fn connection(path: &[String], c: &hostdeck_core::model::Connection) -> Entry {
    Entry {
        title: format!("Open {}", c.name),
        detail: format!("{} \u{2022} {}", c.protocol.label(), folder_label(path)),
        action: "item-open",
        target: Some(Item::Connection(c.id.clone()).key().to_variant()),
    }
}

fn has_action(ui: &Ui, action: &str) -> bool {
    ui.window.lookup_action(action).is_some()
}

/// The action's keyboard shortcut, as the desktop writes it ("Shift+Ctrl+T").
fn shortcut(ui: &Ui, action: &str) -> String {
    let accels = ui.app.accels_for_action(&format!("win.{action}"));
    let Some((key, mods)) = accels.first().and_then(gtk::accelerator_parse) else {
        return String::new();
    };
    gtk::accelerator_get_label(key, mods).to_string()
}

fn row(entry: &Entry) -> adw::ActionRow {
    let row =
        adw::ActionRow::builder().title(glib::markup_escape_text(&entry.title)).activatable(true).build();
    if !entry.detail.is_empty() {
        row.set_subtitle(&glib::markup_escape_text(&entry.detail));
    }
    row
}

fn layout(search: &gtk::SearchEntry, list: &gtk::ListBox) -> gtk::Box {
    let scrolled = gtk::ScrolledWindow::builder().child(list).vexpand(true).build();
    list.set_adjustment(Some(&scrolled.vadjustment()));
    let content =
        gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(12).build();
    search.set_margin_start(12);
    search.set_margin_end(12);
    content.append(search);
    content.append(&scrolled);
    content
}

/// Hides the rows that don't match what is typed, and selects the first that does.
fn filter_as_typed(search: &gtk::SearchEntry, list: &gtk::ListBox, entries: &Rc<Vec<Entry>>) {
    let (typed, shown) = (search.clone(), entries.clone());
    list.set_filter_func(move |row| {
        let entry = &shown[row.index() as usize];
        words_match(&typed.text(), &format!("{} {}", entry.title, entry.detail))
    });
    let list = list.clone();
    search.connect_search_changed(move |_| {
        list.invalidate_filter();
        select_first(&list);
    });
}

fn select_first(list: &gtk::ListBox) {
    let first = (0..).map_while(|i| list.row_at_index(i)).find(|row| row.is_child_visible());
    list.select_row(first.as_ref());
}

/// Closes the palette and runs the chosen entry once the focus is back where it was.
fn run_on_activate(ui: &Rc<Ui>, (dialog, list): (&adw::Dialog, &gtk::ListBox), entries: &Rc<Vec<Entry>>) {
    let (weak, dialog, entries) = (Rc::downgrade(ui), dialog.clone(), entries.clone());
    list.connect_row_activated(move |_, row| {
        let entry = &entries[row.index() as usize];
        let (action, target) = (entry.action, entry.target.clone());
        dialog.close();
        let weak = weak.clone();
        glib::idle_add_local_once(move || {
            weak.upgrade().inspect(|ui| {
                gio::prelude::ActionGroupExt::activate_action(&ui.window, action, target.as_ref())
            });
        });
    });
}

/// Enter runs the selected row; Up and Down move through the visible ones.
fn keys(search: &gtk::SearchEntry, list: &gtk::ListBox) {
    let chosen = list.clone();
    search.connect_activate(move |_| {
        chosen.selected_row().inspect(|row| _ = row.activate());
    });
    // Before the text field, which would otherwise take Up and Down.
    let keys = gtk::EventControllerKey::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
    let list = list.clone();
    keys.connect_key_pressed(move |_, key, _, _| match key {
        gtk::gdk::Key::Down => step(&list, 1),
        gtk::gdk::Key::Up => step(&list, -1),
        _ => glib::Propagation::Proceed,
    });
    search.add_controller(keys);
}

/// The search field takes Escape for itself (to stop searching), so it closes the palette here.
fn close_on_escape(search: &gtk::SearchEntry, dialog: &adw::Dialog) {
    let dialog = dialog.downgrade();
    search.connect_stop_search(move |_| {
        dialog.upgrade().inspect(|d| _ = d.close());
    });
}

/// Selects the next visible row `by` places away.
fn step(list: &gtk::ListBox, by: i32) -> glib::Propagation {
    let visible: Vec<gtk::ListBoxRow> =
        (0..).map_while(|i| list.row_at_index(i)).filter(|row| row.is_child_visible()).collect();
    let now = list.selected_row().and_then(|s| visible.iter().position(|r| *r == s)).unwrap_or(0) as i32;
    if let Some(row) = visible.get((now + by).clamp(0, visible.len() as i32 - 1) as usize) {
        list.select_row(Some(row));
        scroll_to(list, row);
    }
    glib::Propagation::Stop
}

/// Scrolls the list so `row` shows, keeping the typing in the search field.
fn scroll_to(list: &gtk::ListBox, row: &gtk::ListBoxRow) {
    if let (Some(adjustment), Some(bounds)) = (list.adjustment(), row.compute_bounds(list)) {
        let top = f64::from(bounds.y());
        adjustment.clamp_page(top, top + f64::from(bounds.height()));
    }
}
