//! One row of the SSH Keys list (a type badge, the file name, its type and how many
//! connections use it, a lock for a passphrase and a mark when it needs attention) and the
//! section titles between them.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use hostdeck_core::key_files::Concern;

use crate::key_entries::Entry;

/// The row's parts, found again by position when it is reused.
struct Parts {
    badge: gtk::Widget,
    name: gtk::Widget,
    meta: gtk::Widget,
    lock: gtk::Widget,
    alert: gtk::Widget,
}

pub fn setup(item: &glib::Object) {
    let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
    let badge = gtk::Label::builder().css_classes(["key-badge"]).valign(gtk::Align::Center).build();
    let name = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::Middle).build();
    let meta = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    meta.add_css_class("caption");
    meta.add_css_class("dim-label");
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
    text.append(&name);
    text.append(&meta);
    let lock =
        gtk::Image::builder().icon_name("channel-secure-symbolic").tooltip_text("Has a passphrase").build();
    lock.add_css_class("dim-label");
    let alert =
        gtk::Image::builder().icon_name("dialog-warning-symbolic").tooltip_text("Needs attention").build();
    alert.add_css_class("warning");
    let row = gtk::Box::builder().spacing(10).css_classes(["key-row"]).build();
    [badge.upcast_ref::<gtk::Widget>(), text.upcast_ref(), lock.upcast_ref(), alert.upcast_ref()]
        .into_iter()
        .for_each(|part| row.append(part));
    item.set_child(Some(&row));
}

fn parts(row: &gtk::Widget) -> Option<Parts> {
    let [badge, text, lock, alert] = <[gtk::Widget; 4]>::try_from(children(row)).ok()?;
    let [name, meta] = <[gtk::Widget; 2]>::try_from(children(&text)).ok()?;
    Some(Parts { badge, name, meta, lock, alert })
}

fn children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    std::iter::successors(widget.first_child(), |child| child.next_sibling()).collect()
}

pub fn bind(item: &glib::Object) {
    let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
    let (Some(row), Some(entry)) = (item.child(), entry_of(item.item())) else { return };
    let Some(parts) = parts(&row) else { return };
    let (text, class) = badge(&entry);
    parts.badge.set_property("label", text);
    parts.badge.set_css_classes(&["key-badge", class]);
    parts.name.set_property("label", entry.name());
    parts.meta.set_property("label", meta(&entry));
    parts.lock.set_visible(entry.key.as_ref().is_some_and(|key| key.encrypted));
    parts.alert.set_visible(entry.needs_attention());
    let warning = if entry.needs_attention() { ", needs attention" } else { "" };
    item.set_accessible_label(&format!("{}, {}{warning}", entry.name(), meta(&entry)));
}

fn entry_of(object: Option<glib::Object>) -> Option<Rc<Entry>> {
    let object = object.and_downcast::<glib::BoxedAnyObject>()?;
    let entry = object.borrow::<Rc<Entry>>().clone();
    Some(entry)
}

/// The badge's letters and its colour class: new key types, weak ones, missing files.
pub fn badge(entry: &Entry) -> (&'static str, &'static str) {
    let Some(key) = &entry.key else { return ("?", "missing") };
    let weak = entry.concerns.iter().any(|c| matches!(c, Concern::ShortRsa(_) | Concern::Dsa));
    let algorithm = key.algorithm.as_str();
    let modern = algorithm == "ssh-ed25519" || algorithm.starts_with("sk-");
    (
        letters(algorithm),
        if weak {
            "weak"
        } else if modern {
            "modern"
        } else {
            "plain"
        },
    )
}

fn letters(algorithm: &str) -> &'static str {
    match algorithm {
        "ssh-ed25519" => "ED",
        "ssh-rsa" => "RSA",
        "ssh-dss" => "DSA",
        a if a.starts_with("ecdsa") => "EC",
        a if a.starts_with("sk-") => "SK",
        _ => "KEY",
    }
}

/// "Ed25519 · used by 6", "RSA 2048 · not used", "Not found · used by 3".
fn meta(entry: &Entry) -> String {
    let kind = entry.key.as_ref().map_or("Not found".to_string(), |key| key.kind.clone());
    format!("{kind} \u{b7} {}", usage(entry))
}

/// How many connections use the key, in a few words.
pub fn usage(entry: &Entry) -> String {
    match (entry.users.len(), entry.tried_by) {
        (0, 0) => "not used".to_string(),
        (0, tried) => format!("tried by {tried}"),
        (used, _) => format!("used by {used}"),
    }
}

pub fn setup_header(header: &glib::Object) {
    let Some(header) = header.downcast_ref::<gtk::ListHeader>() else { return };
    let title =
        gtk::Label::builder().xalign(0.0).css_classes(["heading", "dim-label", "key-section"]).build();
    header.set_child(Some(&title));
}

pub fn bind_header(header: &glib::Object) {
    let Some(header) = header.downcast_ref::<gtk::ListHeader>() else { return };
    let title = header.child().and_downcast::<gtk::Label>();
    if let (Some(title), Some(entry)) = (title, entry_of(header.item())) {
        title.set_label(entry.group.title());
    }
}
