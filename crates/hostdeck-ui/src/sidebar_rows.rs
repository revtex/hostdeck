//! How a sidebar row looks (icon, name, address) and its right-click menu.

use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::items::{Group, Item, protocol_icon};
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
    // Centred, so a row with no second line has its name level with the icon.
    let labels =
        gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).build();
    labels.append(&title);
    labels.append(&subtitle);
    let content = gtk::Box::builder().spacing(8).margin_top(3).margin_bottom(3).build();
    content.append(&gtk::Image::new());
    content.append(&labels);
    let expander = gtk::TreeExpander::builder().child(&content).build();
    add_menu_gesture(&expander);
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

/// What a row shows: icon, name, second line, what the icon says in words (for screen
/// readers), and a mark its menu reads: [`SHARED`] for a shared folder, [`FAVOURITE`] for a
/// favourite connection (set as a style class on the row).
struct Look {
    icon: &'static str,
    title: String,
    subtitle: String,
    kind: String,
    mark: Option<&'static str>,
}

const SHARED: &str = "shared";
const FAVOURITE: &str = "favourite";

fn bind(ui: &Rc<Ui>, object: &glib::Object) {
    let Some(list_item) = object.downcast_ref::<gtk::ListItem>() else { return };
    let row = list_item.item().and_downcast::<gtk::TreeListRow>();
    let Some(expander) = list_item.child().and_downcast::<gtk::TreeExpander>() else { return };
    expander.set_list_row(row.as_ref());
    let key = row.and_then(|r| r.item()).and_downcast::<gtk::StringObject>().map(|s| s.string());
    let look = key.and_then(|key| match Group::from_key(&key) {
        Some(group) => Some(group_look(group)),
        None => Item::from_key(&key).and_then(|item| look(ui, &item)),
    });
    if let (Some(parts), Some(look)) = (parts(&expander), look) {
        show(&expander, parts, look);
    }
}

fn show(
    expander: &gtk::TreeExpander,
    (icon, title, subtitle): (gtk::Image, gtk::Label, gtk::Label),
    look: Look,
) {
    icon.set_icon_name(Some(look.icon));
    title.set_text(&look.title);
    subtitle.set_text(&look.subtitle);
    subtitle.set_visible(!look.subtitle.is_empty());
    expander.update_property(&[gtk::accessible::Property::Description(&look.kind)]);
    [SHARED, FAVOURITE].iter().for_each(|mark| expander.remove_css_class(mark));
    look.mark.inspect(|mark| expander.add_css_class(mark));
}

fn group_look(group: Group) -> Look {
    let (icon, title) = (group.icon(), group.title().to_string());
    Look { icon, title, subtitle: String::new(), kind: "List".into(), mark: None }
}

fn look(ui: &Rc<Ui>, item: &Item) -> Option<Look> {
    let state = ui.state.borrow();
    match item {
        Item::Folder(path) => {
            let folder = state.tree.folder(path)?;
            let (icon, subtitle, kind) = match &folder.shared {
                Some(dir) => ("folder-remote-symbolic", format!("Shared from {dir}"), "Shared folder"),
                None => ("folder-symbolic", String::new(), "Folder"),
            };
            let (title, kind, mark) =
                (folder.name.clone(), kind.to_string(), folder.shared.as_ref().map(|_| SHARED));
            Some(Look { icon, title, subtitle, kind, mark })
        }
        Item::Connection(id) => {
            let (path, c) = state.tree.find(id)?;
            let address = c.address(&state.tree.resolve(&path, &c.settings));
            let subtitle = if address.is_empty() { c.protocol.label().to_string() } else { address };
            let kind = format!("{} connection", c.protocol.label());
            Some(Look {
                icon: protocol_icon(c.protocol),
                title: c.name.clone(),
                subtitle,
                kind,
                mark: c.favourite.then_some(FAVOURITE),
            })
        }
    }
}

/// Right-click (or long press) opens the row's menu.
fn add_menu_gesture(expander: &gtk::TreeExpander) {
    let gesture = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).build();
    let widget = expander.downgrade();
    gesture.connect_pressed(move |_, _, x, y| {
        widget.upgrade().inspect(|widget| show_menu(widget, (x, y)));
    });
    expander.add_controller(gesture);
}

/// Shift+F10 and the Menu key open the focused row's menu, as a right-click does.
pub fn add_menu_key(list: &gtk::ListView) {
    let action = gtk::CallbackAction::new(|list, _| {
        let row = list.focus_child().and_then(|row| row.first_child()).and_downcast::<gtk::TreeExpander>();
        match row {
            Some(row) => show_menu(&row, (f64::from(row.width()) / 2.0, f64::from(row.height()) / 2.0)),
            None => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    let controller = gtk::ShortcutController::new();
    controller.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("<Shift>F10|Menu"),
        Some(action),
    ));
    list.add_controller(controller);
}

fn show_menu(expander: &gtk::TreeExpander, at: (f64, f64)) {
    let Some(item) = item_of(expander.list_row().map(|row| row.upcast())) else { return };
    let mark = [SHARED, FAVOURITE].into_iter().find(|mark| expander.has_css_class(mark));
    // Attached to the sidebar, outside the list: the list and its scrolled window send arrow
    // keys to the rows, not to a menu attached to them (and the row may go while it's open).
    let Some(parent) = expander.ancestor(adw::ToolbarView::static_type()) else { return };
    let Some(point) = expander.compute_point(&parent, &gtk::graphene::Point::new(at.0 as f32, at.1 as f32))
    else {
        return;
    };
    let popover = gtk::PopoverMenu::from_model(Some(&menu_for(&item, mark)));
    popover.set_parent(&parent);
    popover.set_has_arrow(false);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(point.x() as i32, point.y() as i32, 1, 1)));
    popover.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    popover.popup();
}

/// The right-click menu of a connection, a folder, and a shared folder.
const CONNECTION_MENU: [(&str, &str); 6] = [
    ("Open", "item-open"),
    ("Edit…", "item-edit"),
    ("Duplicate", "item-duplicate"),
    ("Save as Template", "item-save-template"),
    ("Forget Saved Passwords", "item-forget-secrets"),
    ("Delete…", "item-delete"),
];
const FOLDER_MENU: [(&str, &str); 5] = [
    ("New Connection Here…", "item-new-connection"),
    ("New Folder Here…", "item-new-folder"),
    ("Edit Folder…", "item-edit"),
    ("Export…", "item-export"),
    ("Delete Folder…", "item-delete"),
];
const SHARED_MENU: [(&str, &str); 5] = [
    ("New Connection Here…", "item-new-connection"),
    ("New Folder Here…", "item-new-folder"),
    ("Edit Folder…", "item-edit"),
    ("Export…", "item-export"),
    ("Stop Sharing…", "item-delete"),
];

fn menu_for(item: &Item, mark: Option<&str>) -> gio::Menu {
    let key = item.key();
    let entries: Vec<(&str, &str)> = match item {
        Item::Connection(_) => {
            let favourite =
                if mark == Some(FAVOURITE) { "Remove from Favourites" } else { "Add to Favourites" };
            let mut entries = CONNECTION_MENU.to_vec();
            entries.insert(1, (favourite, "item-favourite"));
            entries
        }
        Item::Folder(_) if mark == Some(SHARED) => SHARED_MENU.to_vec(),
        Item::Folder(_) => FOLDER_MENU.to_vec(),
    };
    let menu = gio::Menu::new();
    for (label, action) in &entries {
        let entry = gio::MenuItem::new(Some(label), None);
        entry.set_action_and_target_value(Some(&format!("win.{action}")), Some(&key.to_variant()));
        menu.append_item(&entry);
    }
    menu
}
