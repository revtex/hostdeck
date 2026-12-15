//! How a sidebar row looks (icon, name, address) and its right-click menu.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::items::{Item, protocol_icon};
use crate::sidebar::item_of;
use crate::ui::Ui;

/// The row factory: builds a row once, then fills it for whichever item it shows.
pub fn factory(ui: &Rc<Ui>) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, object| setup(object));
    let ui = Rc::downgrade(ui);
    factory.connect_bind(move |_, object| {
        ui.upgrade().inspect(|ui| bind(ui, object));
    });
    factory
}

fn setup(object: &glib::Object) {
    let Some(list_item) = object.downcast_ref::<gtk::ListItem>() else { return };
    let title = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    let subtitle = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["dim-label", "caption"])
        .build();
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 0);
    labels.append(&title);
    labels.append(&subtitle);
    let content = gtk::Box::builder().spacing(8).margin_top(3).margin_bottom(3).build();
    content.append(&gtk::Image::new());
    content.append(&labels);
    let expander = gtk::TreeExpander::builder().child(&content).build();
    add_menu_gesture(&expander, list_item);
    list_item.set_child(Some(&expander));
}

/// The row's widgets, as `setup` built them.
fn parts(expander: &gtk::TreeExpander) -> Option<(gtk::Image, gtk::Label, gtk::Label)> {
    let content = expander.child()?;
    let icon = content.first_child()?.downcast::<gtk::Image>().ok()?;
    let labels = icon.next_sibling()?;
    let title = labels.first_child()?.downcast::<gtk::Label>().ok()?;
    let subtitle = title.next_sibling()?.downcast::<gtk::Label>().ok()?;
    Some((icon, title, subtitle))
}

/// What a row shows: icon, name, second line, and whether it is a shared folder (marked with
/// the `shared` style class, which its menu reads).
struct Look {
    icon: &'static str,
    title: String,
    subtitle: String,
    shared: bool,
}

fn bind(ui: &Rc<Ui>, object: &glib::Object) {
    let Some(list_item) = object.downcast_ref::<gtk::ListItem>() else { return };
    let row = list_item.item().and_downcast::<gtk::TreeListRow>();
    let Some(expander) = list_item.child().and_downcast::<gtk::TreeExpander>() else { return };
    expander.set_list_row(row.as_ref());
    let look = item_of(row.map(|r| r.upcast())).and_then(|item| look(ui, &item));
    if let (Some((icon, title, subtitle)), Some(look)) = (parts(&expander), look) {
        icon.set_icon_name(Some(look.icon));
        title.set_text(&look.title);
        subtitle.set_text(&look.subtitle);
        subtitle.set_visible(!look.subtitle.is_empty());
        match look.shared {
            true => expander.add_css_class("shared"),
            false => expander.remove_css_class("shared"),
        }
    }
}

fn look(ui: &Rc<Ui>, item: &Item) -> Option<Look> {
    let state = ui.state.borrow();
    match item {
        Item::Folder(path) => {
            let folder = state.tree.folder(path)?;
            let (icon, subtitle) = match &folder.shared {
                Some(dir) => ("folder-remote-symbolic", format!("Shared from {dir}")),
                None => ("folder-symbolic", String::new()),
            };
            Some(Look { icon, title: folder.name.clone(), subtitle, shared: folder.shared.is_some() })
        }
        Item::Connection(id) => {
            let (path, c) = state.tree.find(id)?;
            let address = c.address(&state.tree.resolve(&path, &c.settings));
            let subtitle = if address.is_empty() { c.protocol.label().to_string() } else { address };
            Some(Look { icon: protocol_icon(c.protocol), title: c.name.clone(), subtitle, shared: false })
        }
    }
}

/// Right-click (or long press) opens the row's menu.
fn add_menu_gesture(expander: &gtk::TreeExpander, list_item: &gtk::ListItem) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
    let item = list_item.downgrade();
    let widget = expander.downgrade();
    gesture.connect_pressed(move |_, _, x, y| {
        if let (Some(item), Some(widget)) = (item.upgrade(), widget.upgrade()) {
            show_menu(&item, widget.upcast_ref(), (x, y));
        }
    });
    expander.add_controller(gesture);
}

fn show_menu(list_item: &gtk::ListItem, widget: &gtk::Widget, at: (f64, f64)) {
    let Some(item) = item_of(list_item.item()) else { return };
    let popover = gtk::PopoverMenu::from_model(Some(&menu_for(&item, widget.has_css_class("shared"))));
    popover.set_parent(widget);
    popover.set_has_arrow(false);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(at.0 as i32, at.1 as i32, 1, 1)));
    popover.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    popover.popup();
}

/// The right-click menu: actions on the window, each told which item it is for.
/// The right-click menu of a connection, a folder, and a shared folder.
const CONNECTION_MENU: [(&str, &str); 6] = [
    ("Open", "item-open"),
    ("Edit…", "item-edit"),
    ("Duplicate", "item-duplicate"),
    ("Save as Template", "item-save-template"),
    ("Forget Saved Passwords", "item-forget-secrets"),
    ("Delete…", "item-delete"),
];
const FOLDER_MENU: [(&str, &str); 4] = [
    ("New Connection Here…", "item-new-connection"),
    ("New Folder Here…", "item-new-folder"),
    ("Edit Folder…", "item-edit"),
    ("Delete Folder…", "item-delete"),
];
const SHARED_MENU: [(&str, &str); 4] = [
    ("New Connection Here…", "item-new-connection"),
    ("New Folder Here…", "item-new-folder"),
    ("Edit Folder…", "item-edit"),
    ("Stop Sharing…", "item-delete"),
];

fn menu_for(item: &Item, shared: bool) -> gio::Menu {
    let key = item.key();
    let entries: &[(&str, &str)] = match item {
        Item::Connection(_) => &CONNECTION_MENU,
        Item::Folder(_) if shared => &SHARED_MENU,
        Item::Folder(_) => &FOLDER_MENU,
    };
    let menu = gio::Menu::new();
    for (label, action) in entries {
        let entry = gio::MenuItem::new(Some(label), None);
        entry.set_action_and_target_value(Some(&format!("win.{action}")), Some(&key.to_variant()));
        menu.append_item(&entry);
    }
    menu
}
