//! The sidebar: the folder tree of saved connections, the search box above it, and hints when
//! there is nothing to show. Rows are drawn by `sidebar_rows`.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};

use hostdeck_core::search::search;

use crate::items::{Group, Item, child_keys};
use crate::state::State;
use crate::ui::Ui;

pub struct Sidebar {
    pub widget: adw::ToolbarView,
    pub search: gtk::SearchEntry,
    list: gtk::ListView,
    stack: gtk::Stack,
    model: RefCell<Option<gtk::TreeListModel>>,
    /// Until the first refresh, top-level folders start open.
    first: Cell<bool>,
    /// The folders left open in the tree, kept while search results are shown.
    open: RefCell<HashSet<String>>,
    /// Whether the rows are the tree (not search results).
    showing_tree: Cell<bool>,
    /// The groups (Favourites, Recently Used) the tree showed last; one that appears starts open.
    groups: RefCell<HashSet<String>>,
    /// The + menu's New from Template submenu, filled by `templates::refresh`.
    pub templates: gio::Menu,
}

impl Sidebar {
    /// The widgets; `connect` wires them up once the window's context exists.
    pub fn build() -> Sidebar {
        let search = gtk::SearchEntry::builder().placeholder_text("Search connections").hexpand(true).build();
        let search = crate::a11y::named(search, "Search connections");
        let list =
            gtk::ListView::builder().single_click_activate(false).css_classes(["navigation-sidebar"]).build();
        let list = crate::a11y::named(list, "Connections");
        crate::sidebar_rows::add_menu_key(&list);
        let stack = pages(&list);
        let widget = adw::ToolbarView::new();
        let templates = gio::Menu::new();
        widget.add_top_bar(&header(&templates));
        widget.add_top_bar(&search_bar(&search));
        widget.set_content(Some(&stack));
        Sidebar {
            widget,
            search,
            list,
            stack,
            model: RefCell::default(),
            first: Cell::new(true),
            open: RefCell::default(),
            templates,
            showing_tree: Cell::new(true),
            groups: RefCell::default(),
        }
    }

    /// Draws rows, opens connections on activation, and filters as the user types.
    pub fn connect(ui: &Rc<Ui>) {
        let sidebar = &ui.sidebar;
        sidebar.list.set_factory(Some(&crate::sidebar_rows::factory(ui)));
        let weak = Rc::downgrade(ui);
        sidebar.list.connect_activate(move |_, position| {
            weak.upgrade().inspect(|ui| activate(ui, position));
        });
        let weak = Rc::downgrade(ui);
        sidebar.search.connect_search_changed(move |_| {
            weak.upgrade().inspect(|ui| ui.sidebar.refresh(ui));
        });
    }

    /// Rebuilds the rows from the tree (or the search results), keeping open folders open.
    pub fn refresh(&self, ui: &Rc<Ui>) {
        if self.showing_tree.get() {
            self.open.replace(self.open_folders());
        }
        let query = self.search.text().to_string();
        let state = ui.state.borrow();
        let keys = root_keys(&state, &query);
        let page = match (keys.is_empty(), query.trim().is_empty()) {
            (false, _) => "list",
            (true, true) => "empty",
            (true, false) => "none",
        };
        drop(state);
        let model = tree_model(&ui.state, &keys);
        let selection =
            gtk::SingleSelection::builder().model(&model).autoselect(false).can_unselect(true).build();
        self.list.set_model(Some(&selection));
        self.showing_tree.set(query.trim().is_empty());
        if self.showing_tree.get() {
            self.reopen(&model, &self.open.borrow());
        }
        self.model.replace(Some(model));
        self.stack.set_visible_child_name(page);
    }

    /// Focuses the connection list when it shows, at its selected row; false when it doesn't
    /// show (the Files page, or no connections).
    pub fn focus_list(&self) -> bool {
        self.list.is_drawable() && self.list.grab_focus()
    }

    /// The item of the selected row.
    pub fn selected(&self) -> Option<Item> {
        let selection = self.list.model().and_downcast::<gtk::SingleSelection>()?;
        item_of(selection.selected_item())
    }

    fn open_folders(&self) -> HashSet<String> {
        let model = self.model.borrow();
        let Some(model) = model.as_ref() else { return HashSet::new() };
        (0..model.n_items())
            .filter_map(|i| model.row(i))
            .filter(gtk::TreeListRow::is_expanded)
            .filter_map(|row| row.item().and_downcast::<gtk::StringObject>().map(|s| s.string().to_string()))
            .collect()
    }

    /// Opens again the folders that were open; on the first refresh, the top-level ones; and
    /// groups that weren't there before.
    fn reopen(&self, model: &gtk::TreeListModel, open: &HashSet<String>) {
        let first = self.first.replace(false);
        let before = self.groups.take();
        let mut i = 0;
        while let Some(row) = model.row(i) {
            let key = row.item().and_downcast::<gtk::StringObject>().map(|s| s.string().to_string());
            let group = key.as_deref().is_some_and(|k| Group::from_key(k).is_some());
            let new_group = group && key.as_ref().is_some_and(|k| !before.contains(k));
            if new_group || key.as_ref().is_some_and(|k| open.contains(k) || (first && row.depth() == 0)) {
                row.set_expanded(true);
            }
            if group {
                self.groups.borrow_mut().extend(key);
            }
            i += 1;
        }
    }
}

/// The keys of the top rows: the groups that have something in them and the top folder's
/// contents, or the search results.
fn root_keys(state: &State, query: &str) -> Vec<String> {
    if query.trim().is_empty() {
        let groups =
            Group::ALL.into_iter().filter(|g| !g.child_keys(&state.tree, &state.settings.recent).is_empty());
        return groups.map(Group::key).chain(child_keys(&state.tree.root, &[])).collect();
    }
    search(&state.tree, query).iter().map(|(_, c)| Item::Connection(c.id.clone()).key()).collect()
}

fn tree_model(state: &Rc<RefCell<State>>, keys: &[String]) -> gtk::TreeListModel {
    let root = gio::ListStore::new::<gtk::StringObject>();
    root.extend_from_slice(&string_objects(keys));
    let state = Rc::downgrade(state);
    gtk::TreeListModel::new(root, false, false, move |object| {
        state.upgrade().and_then(|s| children(&s, object))
    })
}

fn string_objects(keys: &[String]) -> Vec<gtk::StringObject> {
    keys.iter().map(|k| gtk::StringObject::new(k)).collect()
}

/// A folder's or a group's rows, as a model GTK can expand; `None` for connections.
fn children(state: &RefCell<State>, object: &glib::Object) -> Option<gio::ListModel> {
    let key = object.downcast_ref::<gtk::StringObject>()?.string();
    let state = state.borrow();
    let keys = match (Group::from_key(&key), Item::from_key(&key)) {
        (Some(group), _) => group.child_keys(&state.tree, &state.settings.recent),
        (None, Some(Item::Folder(path))) => child_keys(state.tree.folder(&path)?, &path),
        _ => return None,
    };
    let store = gio::ListStore::new::<gtk::StringObject>();
    store.extend_from_slice(&string_objects(&keys));
    Some(store.upcast())
}

/// The item a row (a `TreeListRow` of a `StringObject`) stands for.
pub fn item_of(object: Option<glib::Object>) -> Option<Item> {
    let row = object.and_downcast::<gtk::TreeListRow>()?;
    Item::from_key(&row.item().and_downcast::<gtk::StringObject>()?.string())
}

/// A row was double-clicked or had Enter pressed: open the connection, or open/close the folder.
fn activate(ui: &Rc<Ui>, position: u32) {
    let model = ui.sidebar.model.borrow().clone();
    let Some(row) = model.and_then(|m| m.row(position)) else { return };
    match item_of(Some(row.clone().upcast())) {
        Some(Item::Connection(id)) => crate::commands::open_saved(ui, &id),
        // A folder or a group.
        _ => row.set_expanded(!row.is_expanded()),
    }
}

/// The list, and what shows instead when there is nothing in it.
fn pages(list: &gtk::ListView) -> gtk::Stack {
    let stack = gtk::Stack::new();
    stack.add_named(&gtk::ScrolledWindow::builder().child(list).vexpand(true).build(), Some("list"));
    stack.add_named(
        &hint("No Saved Connections", "Add one with the + button, or import your SSH config."),
        Some("empty"),
    );
    stack.add_named(
        &hint("No Matches", "Try other words: names, hosts, users, folders and tags all count."),
        Some("none"),
    );
    stack
}

fn header(templates: &gio::Menu) -> adw::HeaderBar {
    let menu = gio::Menu::new();
    menu.append(Some("New Connection…"), Some("win.new-connection"));
    menu.append_submenu(Some("New from Template"), templates);
    menu.append(Some("New Folder…"), Some("win.new-folder"));
    menu.append(Some("Import SSH Config"), Some("win.import-ssh"));
    menu.append(Some("Import Connections…"), Some("win.import"));
    let add = gtk::MenuButton::builder()
        .icon_name("list-add-symbolic")
        .menu_model(&menu)
        .tooltip_text("Add")
        .build();
    let header = adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("Connections", "")).build();
    header.pack_end(&add);
    header
}

fn search_bar(search: &gtk::SearchEntry) -> gtk::Box {
    let bar = gtk::Box::builder().margin_start(8).margin_end(8).margin_bottom(6).build();
    bar.append(search);
    bar
}

fn hint(title: &str, description: &str) -> adw::StatusPage {
    adw::StatusPage::builder().title(title).description(description).css_classes(["compact"]).build()
}
