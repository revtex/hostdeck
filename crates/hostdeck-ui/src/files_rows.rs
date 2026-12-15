//! The file browser's rows: an icon, the name, size and date, and a menu of what can be done
//! with the file (actions in the `files` group, with the name as their target).

use gtk::prelude::*;
use gtk::{gio, glib};
use hostdeck_session::files::Entry;

use adw::prelude::*;

/// Menu label and action, for files and for folders.
const FILE_MENU: [(&str, &str); 4] = [
    ("Open", "files.open"),
    ("Download\u{2026}", "files.download"),
    ("Rename\u{2026}", "files.rename"),
    ("Delete", "files.delete"),
];
const FOLDER_MENU: [(&str, &str); 2] = [("Rename\u{2026}", "files.rename"), ("Delete", "files.delete")];

pub fn row(entry: &Entry) -> adw::ActionRow {
    let row =
        adw::ActionRow::builder().title(glib::markup_escape_text(&entry.name)).activatable(true).build();
    row.set_subtitle(&describe(entry));
    row.add_prefix(&gtk::Image::from_icon_name(icon(entry)));
    row.add_suffix(&menu(entry));
    row
}

fn icon(entry: &Entry) -> &'static str {
    match (entry.dir, entry.link) {
        (true, _) => "folder-symbolic",
        (false, true) => "emblem-symbolic-link-symbolic",
        (false, false) => "text-x-generic-symbolic",
    }
}

/// "Folder" or "Link" (said in words too, for screen readers), the size (files only) and the
/// date, as shown under the name.
pub fn describe(entry: &Entry) -> String {
    let kind = match (entry.dir, entry.link) {
        (true, _) => Some("Folder".to_string()),
        (false, true) => Some("Link".to_string()),
        (false, false) => None,
    };
    let size = (!entry.dir).then(|| glib::format_size(entry.size).to_string());
    let date = entry.modified.and_then(|t| glib::DateTime::from_unix_local(t.into()).ok());
    let date = date.and_then(|d| d.format("%Y-%m-%d %H:%M").ok()).map(|d| d.to_string());
    [kind, size, date].into_iter().flatten().collect::<Vec<_>>().join(" \u{00b7} ")
}

fn menu(entry: &Entry) -> gtk::MenuButton {
    let items: &[(&str, &str)] = if entry.dir { &FOLDER_MENU } else { &FILE_MENU };
    let model = gio::Menu::new();
    for (label, action) in items {
        let item = gio::MenuItem::new(Some(label), None);
        item.set_action_and_target_value(Some(action), Some(&entry.name.to_variant()));
        model.append_item(&item);
    }
    let button = gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .menu_model(&model)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .tooltip_text("More")
        .build();
    crate::a11y::named(button, &format!("More for {}", entry.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_links_say_so_and_folders_show_no_size() {
        let entry =
            Entry { name: "a".into(), dir: true, link: false, size: 4096, modified: None, permissions: None };
        assert_eq!(describe(&entry), "Folder");
        let file = Entry { dir: false, size: 2000, ..entry };
        assert_eq!(describe(&file), "2.0\u{a0}kB");
        let link = Entry { link: true, ..file };
        assert_eq!(describe(&link), "Link \u{b7} 2.0\u{a0}kB");
    }
}
