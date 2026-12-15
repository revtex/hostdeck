//! The SSH Keys window's list pane: a search, filter buttons with counts, and the keys in
//! sections (In the SSH Folder, Elsewhere, Not Found). Rows are recycled as the list scrolls,
//! so hundreds of keys stay quick.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::key_entries::{Entry, FILTERS, Filter, counts};

/// The list and what it shows.
pub struct KeyList {
    /// Search and filters above the scrolling list.
    pub widget: gtk::Box,
    /// Focused when the window opens, so typing searches.
    pub search: gtk::SearchEntry,
    store: gio::ListStore,
    selection: gtk::SingleSelection,
    view: gtk::ListView,
    filter: gtk::CustomFilter,
    query: Rc<RefCell<(Filter, String)>>,
    chips: Vec<gtk::ToggleButton>,
    stack: gtk::Stack,
}

impl KeyList {
    pub fn new() -> KeyList {
        let query = Rc::new(RefCell::new((Filter::All, String::new())));
        let filter = entry_filter(&query);
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::new(Some(sections(&store, &filter)));
        let view = list_view(&selection);
        let stack = gtk::Stack::new();
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        stack.add_named(&scrolled, Some("list"));
        stack.add_named(&no_matches(), Some("none"));
        let chips = FILTERS.iter().map(|(_, label)| chip(label)).collect();
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let search =
            gtk::SearchEntry::builder().placeholder_text("Search keys, comments, connections").build();
        let search = crate::a11y::named(search, "Search keys");
        let list = KeyList { widget, search, store, selection, view, filter, query, chips, stack };
        list.lay_out();
        list
    }

    fn lay_out(&self) {
        let chips = adw::WrapBox::builder().child_spacing(6).line_spacing(6).build();
        chips.add_css_class("key-filters");
        self.chips.iter().for_each(|chip| chips.append(chip));
        self.chips.iter().skip(1).for_each(|chip| chip.set_group(self.chips.first()));
        self.chips[0].set_active(true);
        let top = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
        top.add_css_class("key-list-top");
        top.append(&self.search);
        top.append(&chips);
        self.widget.append(&top);
        self.widget.append(&self.stack);
        self.follow_search(&self.search);
    }

    /// Filters again as the search text or the chosen filter changes.
    fn follow_search(&self, search: &gtk::SearchEntry) {
        let (query, filter, stack, selection) =
            (self.query.clone(), self.filter.clone(), self.stack.clone(), self.selection.clone());
        let refilter = Rc::new(move |change: &dyn Fn(&mut (Filter, String))| {
            change(&mut query.borrow_mut());
            filter.changed(gtk::FilterChange::Different);
            stack.set_visible_child_name(if selection.n_items() == 0 { "none" } else { "list" });
        });
        let again = refilter.clone();
        search.connect_search_changed(move |search| again(&|q| q.1 = search.text().to_string()));
        for (chip, (chosen, _)) in self.chips.iter().zip(FILTERS) {
            let again = refilter.clone();
            chip.connect_toggled(move |chip| {
                chip.is_active().then(|| again(&|q| q.0 = chosen));
            });
        }
    }

    /// Shows `entries`, keeping the key at `keep` chosen when it is still there.
    pub fn set(&self, entries: &[Rc<Entry>], keep: Option<&str>) {
        let items: Vec<glib::BoxedAnyObject> =
            entries.iter().map(|e| glib::BoxedAnyObject::new(e.clone())).collect();
        self.store.splice(0, self.store.n_items(), &items);
        let numbers = counts(entries);
        for ((chip, (_, label)), count) in self.chips.iter().zip(FILTERS).zip(numbers) {
            chip.set_label(&format!("{label} {count}"));
        }
        self.stack.set_visible_child_name(if self.selection.n_items() == 0 { "none" } else { "list" });
        match keep {
            Some(path) => self.choose(path),
            None => self.to_top(),
        }
    }

    /// Scrolls back to the first section's title once the list is laid out (choosing the first
    /// key scrolls just past it).
    fn to_top(&self) {
        let Some(scrolled) = self.stack.child_by_name("list").and_downcast::<gtk::ScrolledWindow>() else {
            return;
        };
        glib::idle_add_local_once(move || scrolled.vadjustment().set_value(0.0));
    }

    /// Chooses the key at `path`, if the list shows it.
    pub fn choose(&self, path: &str) {
        let found =
            (0..self.selection.n_items()).find(|&i| item(&self.selection, i).is_some_and(|e| e.path == path));
        if let Some(position) = found {
            self.selection.set_selected(position);
            self.view.scroll_to(position, gtk::ListScrollFlags::FOCUS, None);
        }
    }

    pub fn selected(&self) -> Option<Rc<Entry>> {
        item(&self.selection, self.selection.selected())
    }

    /// Runs `run` with the chosen key whenever the choice changes.
    pub fn connect_chosen(&self, run: impl Fn(Option<Rc<Entry>>) + 'static) {
        self.selection
            .connect_selected_item_notify(move |selection| run(item(selection, selection.selected())));
    }

    /// Runs `run` when a row is clicked or activated, to show its details in a narrow window.
    pub fn connect_opened(&self, run: impl Fn() + 'static) {
        let run = Rc::new(run);
        let again = run.clone();
        self.view.connect_activate(move |_, _| again());
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, _, _| run());
        self.view.add_controller(click);
    }
}

fn item(model: &impl IsA<gio::ListModel>, position: u32) -> Option<Rc<Entry>> {
    let object = model.item(position).and_downcast::<glib::BoxedAnyObject>()?;
    let entry = object.borrow::<Rc<Entry>>().clone();
    Some(entry)
}

fn entry_filter(query: &Rc<RefCell<(Filter, String)>>) -> gtk::CustomFilter {
    let query = query.clone();
    gtk::CustomFilter::new(move |object| {
        let Some(object) = object.downcast_ref::<glib::BoxedAnyObject>() else { return false };
        let (filter, search) = &*query.borrow();
        object.borrow::<Rc<Entry>>().shows(*filter, search)
    })
}

/// The filtered keys in sections by group, by name in each. (GTK only works out sections
/// when the model has a sorter too.)
fn sections(store: &gio::ListStore, filter: &gtk::CustomFilter) -> gtk::SortListModel {
    let filtered = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
    let by_group = gtk::CustomSorter::new(|a, b| group_of(a).cmp(&group_of(b)).into());
    let by_name = gtk::CustomSorter::new(|a, b| name_of(a).cmp(&name_of(b)).into());
    let sorted = gtk::SortListModel::new(Some(filtered), Some(by_name));
    sorted.set_section_sorter(Some(&by_group));
    sorted
}

fn name_of(object: &glib::Object) -> Option<String> {
    let object = object.downcast_ref::<glib::BoxedAnyObject>()?;
    Some(object.borrow::<Rc<Entry>>().name().to_lowercase())
}

fn group_of(object: &glib::Object) -> Option<crate::key_entries::Group> {
    let object = object.downcast_ref::<glib::BoxedAnyObject>()?;
    Some(object.borrow::<Rc<Entry>>().group)
}

fn list_view(selection: &gtk::SingleSelection) -> gtk::ListView {
    let rows = gtk::SignalListItemFactory::new();
    rows.connect_setup(|_, item| crate::key_row::setup(item));
    rows.connect_bind(|_, item| crate::key_row::bind(item));
    let headers = gtk::SignalListItemFactory::new();
    headers.connect_setup(|_, header| crate::key_row::setup_header(header));
    headers.connect_bind(|_, header| crate::key_row::bind_header(header));
    let view = gtk::ListView::builder().model(selection).factory(&rows).header_factory(&headers).build();
    view.add_css_class("navigation-sidebar");
    crate::a11y::named(view, "SSH keys")
}

/// One filter button, a small pill.
fn chip(label: &str) -> gtk::ToggleButton {
    let chip = gtk::ToggleButton::builder().label(label).build();
    chip.add_css_class("key-filter");
    chip
}

fn no_matches() -> adw::StatusPage {
    let page = adw::StatusPage::builder()
        .icon_name("edit-find-symbolic")
        .title("No Keys Match")
        .description("Try other words, or another filter.")
        .build();
    page.add_css_class("compact");
    page
}
