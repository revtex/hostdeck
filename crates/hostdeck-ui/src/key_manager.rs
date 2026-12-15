//! SSH Keys (main menu): a two-pane window. The list pane finds keys by name, comment or
//! connection and filters them; the detail pane shows the chosen key (or a key file that
//! wasn't found) with what it can do. A narrow window shows one pane at a time.

use std::cell::RefCell;
use std::path::Path;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::gio;
use hostdeck_core::naming;

use crate::key_entries::{self, Entry};
use crate::key_list::KeyList;
use crate::ui::Ui;

/// The open window.
pub struct KeyManager {
    pub ui: Weak<Ui>,
    pub dialog: adw::Dialog,
    list: KeyList,
    split: adw::NavigationSplitView,
    content: adw::NavigationPage,
    detail: adw::ToolbarView,
    /// What the list shows, for finding a key that matches a missing one.
    pub entries: RefCell<Vec<Rc<Entry>>>,
}

pub fn show(ui: &Rc<Ui>) {
    let manager = build(ui);
    manager.fill(None);
    *ui.dialog_toasts.borrow_mut() = manager.dialog.child().and_downcast();
    // The window keeps itself until it closes; its buttons reach it weakly.
    let keep = RefCell::new(Some(manager.clone()));
    let weak_ui = Rc::downgrade(ui);
    manager.dialog.connect_closed(move |_| {
        keep.take();
        if let Some(ui) = weak_ui.upgrade() {
            ui.dialog_toasts.take();
        }
    });
    manager.dialog.present(Some(&ui.window));
    manager.dialog.set_focus(Some(&manager.list.search));
}

fn build(ui: &Rc<Ui>) -> Rc<KeyManager> {
    let list = KeyList::new();
    let content = adw::NavigationPage::builder().title("Key").tag("key").build();
    let detail = adw::ToolbarView::new();
    content.set_child(Some(&detail));
    let sidebar = adw::NavigationPage::builder().title("SSH Keys").tag("keys").child(&list.widget).build();
    sidebar.add_css_class("key-sidebar");
    let split = adw::NavigationSplitView::builder().sidebar(&sidebar).content(&content).build();
    split.set_min_sidebar_width(f64::from(crate::sizing::grown(260)));
    split.set_max_sidebar_width(f64::from(crate::sizing::grown(300)));
    let dialog = window(&split);
    let manager = Rc::new(KeyManager {
        ui: Rc::downgrade(ui),
        dialog,
        list,
        split,
        content,
        detail,
        entries: RefCell::default(),
    });
    wire(&manager);
    manager
}

fn window(split: &adw::NavigationSplitView) -> adw::Dialog {
    let frame = adw::ToolbarView::new();
    frame.add_top_bar(&header(split));
    frame.set_content(Some(split));
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&frame));
    let dialog = adw::Dialog::builder()
        .title("SSH Keys")
        .content_width(960)
        .content_height(640)
        .width_request(360)
        .height_request(420)
        .child(&toasts)
        .build();
    let narrow = adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        620.0,
        adw::LengthUnit::Sp,
    );
    let breakpoint = adw::Breakpoint::new(narrow);
    breakpoint.add_setter(split, "collapsed", Some(&true.to_value()));
    dialog.add_breakpoint(breakpoint);
    dialog
}

/// One bar across both panes: the title, Generate and Import, and (in a narrow window, on a
/// key's page) Back.
fn header(split: &adw::NavigationSplitView) -> adw::HeaderBar {
    let header = adw::HeaderBar::new();
    let title = gtk::Box::builder().spacing(8).build();
    title.append(&gtk::Image::from_icon_name("dialog-password-symbolic"));
    title.append(&gtk::Label::builder().label("SSH Keys").css_classes(["title"]).build());
    header.set_title_widget(Some(&title));
    header.pack_start(&back_button(split));
    let add = [
        ("Import\u{2026}", "document-open-symbolic", "keys.import"),
        ("Generate\u{2026}", "list-add-symbolic", "keys.generate"),
    ];
    for (label, icon, action) in add {
        let content = adw::ButtonContent::builder().label(label).icon_name(icon).build();
        header.pack_end(&gtk::Button::builder().child(&content).action_name(action).build());
    }
    header
}

/// Back to the list, shown only when the window is narrow and shows a key.
fn back_button(split: &adw::NavigationSplitView) -> gtk::Button {
    let back =
        gtk::Button::builder().icon_name("go-previous-symbolic").tooltip_text("Back").visible(false).build();
    let weak = split.downgrade();
    back.connect_clicked(move |_| {
        weak.upgrade().inspect(|split| split.set_show_content(false));
    });
    let follow = back.downgrade();
    let update = move |split: &adw::NavigationSplitView| {
        follow.upgrade().inspect(|back| back.set_visible(split.is_collapsed() && split.shows_content()));
    };
    let again = update.clone();
    split.connect_collapsed_notify(update);
    split.connect_show_content_notify(again);
    back
}

/// The add menu's actions, and the detail pane following the list.
fn wire(manager: &Rc<KeyManager>) {
    let actions = gio::SimpleActionGroup::new();
    let add: [(&str, Action); 2] =
        [("generate", crate::key_actions::generate), ("import", crate::key_actions::import)];
    for (name, run) in add {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(manager);
        action.connect_activate(move |_, _| run_on(&weak, run));
        actions.add_action(&action);
    }
    manager.dialog.insert_action_group("keys", Some(&actions));
    // Escape clears the search, then closes the window, as it would without the search.
    let dialog = manager.dialog.downgrade();
    manager.list.search.connect_stop_search(move |search| match search.text().is_empty() {
        true => _ = dialog.upgrade().map(|dialog| dialog.close()),
        false => search.set_text(""),
    });
    let weak = Rc::downgrade(manager);
    manager.list.connect_chosen(move |entry| {
        weak.upgrade().inspect(|manager| manager.show_entry(entry));
    });
    let split = manager.split.downgrade();
    manager.list.connect_opened(move || {
        split.upgrade().filter(|split| split.is_collapsed()).inspect(|split| split.set_show_content(true));
    });
}

/// Something the window does, then refills it through the callback.
pub type Action = fn(&Rc<Ui>, Rc<dyn Fn()>);

fn run_on(manager: &Weak<KeyManager>, run: Action) {
    if let Some(manager) = manager.upgrade() {
        manager.ui.upgrade().inspect(|ui| run(ui, manager.refill()));
    }
}

impl KeyManager {
    /// Reads the keys and connections again, keeping the chosen key (or `choose`) chosen.
    pub fn fill(self: &Rc<Self>, choose: Option<&str>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let kept = self.list.selected().map(|entry| entry.path.clone());
        let entries: Vec<Rc<Entry>> = key_entries::gather(&ui).into_iter().map(Rc::new).collect();
        *self.entries.borrow_mut() = entries.clone();
        self.list.set(&entries, choose.or(kept.as_deref()));
        self.show_entry(self.list.selected());
    }

    /// A callback that refills the window while it is open.
    pub fn refill(self: &Rc<Self>) -> Rc<dyn Fn()> {
        let weak = Rc::downgrade(self);
        Rc::new(move || {
            weak.upgrade().inspect(|manager| manager.fill(None));
        })
    }

    /// Like [`refill`](Self::refill), then chooses the key at the path it is given.
    pub fn refill_choosing(self: &Rc<Self>) -> Rc<dyn Fn(&Path)> {
        let weak = Rc::downgrade(self);
        Rc::new(move |path: &Path| {
            weak.upgrade().inspect(|manager| manager.fill(Some(&path.to_string_lossy())));
        })
    }

    fn show_entry(self: &Rc<Self>, entry: Option<Rc<Entry>>) {
        let none = self.entries.borrow().is_empty();
        let (title, page) = match entry {
            Some(entry) => (entry.label(), crate::key_detail::page(self, &entry)),
            None if none => (String::new(), crate::key_pages::empty()),
            None => (String::new(), crate::key_pages::nothing_chosen()),
        };
        self.content.set_title(&title);
        self.detail.set_content(Some(&page));
    }

    pub fn close(&self) {
        self.dialog.close();
    }
}

/// `path` with the home folder written `~`, as connection settings keep it.
pub fn short(path: &Path) -> String {
    match path.strip_prefix(naming::home()) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}
