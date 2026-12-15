//! Pieces the connection, folder and profile dialogs share: rows, groups, checks, and the dialog
//! frame they sit in (Cancel and Save in the header).

use std::rc::Rc;

use adw::prelude::*;

pub fn entry(title: &str, value: Option<&str>) -> adw::EntryRow {
    let row = adw::EntryRow::builder().title(title).build();
    row.set_text(value.unwrap_or_default());
    row
}

pub fn group(title: &str, description: &str, rows: &[&gtk::Widget]) -> adw::PreferencesGroup {
    let group = titled(title, description);
    rows.iter().for_each(|row| group.add(*row));
    group
}

/// An empty group with a plain-text `description` (libadwaita reads descriptions as markup, so
/// `<V:name>` would otherwise vanish).
pub fn titled(title: &str, description: &str) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).build();
    if !description.is_empty() {
        group.set_description(Some(&gtk::glib::markup_escape_text(description)));
    }
    group
}

/// A drop-down row.
pub fn combo(title: &str, labels: &[&str]) -> adw::ComboRow {
    adw::ComboRow::builder().title(title).model(&gtk::StringList::new(labels)).build()
}

/// A drop-down of `labels` that can be searched by typing any part of a label, for long lists.
pub fn searchable_choice(title: &str, labels: &[&str]) -> adw::ComboRow {
    let text =
        gtk::PropertyExpression::new(gtk::StringObject::static_type(), None::<gtk::Expression>, "string");
    let choice = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(labels))
        .expression(&text)
        .enable_search(true)
        .search_match_mode(gtk::StringFilterMatchMode::Substring)
        .build();
    crate::a11y::name_search(&choice, &format!("Search {}", title.to_lowercase()));
    choice
}

/// Renames a drop-down's first choice, keeping what is chosen.
pub fn name_first(row: &adw::ComboRow, label: &str) {
    let Some(list) = row.model().and_downcast::<gtk::StringList>() else { return };
    if list.string(0).as_deref() == Some(label) {
        return;
    }
    let chosen = row.selected();
    list.splice(0, 1, &[label]);
    row.set_selected(chosen);
}

/// The row's text, trimmed; `None` when empty.
pub fn text(row: &adw::EntryRow) -> Option<String> {
    Some(row.text().trim().to_string()).filter(|t| !t.is_empty())
}

/// An empty port means "inherit"; anything else must be 1–65535.
pub fn parse_port(text: &str) -> Result<Option<u16>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u16>() {
        Ok(port) if port > 0 => Ok(Some(port)),
        _ => Err(format!("\u{201c}{text}\u{201d} isn't a port number (1\u{2013}65535)")),
    }
}

/// Empty means "inherit"; anything else must be a whole number of seconds.
pub fn parse_seconds(text: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<u32>().map(Some).map_err(|_| format!("\u{201c}{text}\u{201d} isn't a number of seconds"))
}

/// A dialog with Cancel and Save. `save` returns `Err(message)` to keep it open and show why.
pub fn dialog(
    title: &str,
    page: &adw::PreferencesPage,
    save: impl Fn() -> Result<(), String> + 'static,
) -> adw::Dialog {
    let cancel = gtk::Button::with_label("Cancel");
    let save_button = gtk::Button::builder().label("Save").css_classes(["suggested-action"]).build();
    let header =
        adw::HeaderBar::builder().show_start_title_buttons(false).show_end_title_buttons(false).build();
    header.pack_start(&cancel);
    header.pack_end(&save_button);
    let banner = adw::Banner::new("");
    let content = adw::ToolbarView::new();
    content.add_top_bar(&header);
    content.add_top_bar(&banner);
    content.set_content(Some(page));
    let dialog =
        adw::Dialog::builder().title(title).content_width(520).content_height(640).child(&content).build();
    let d = dialog.clone();
    cancel.connect_clicked(move |_| {
        d.close();
    });
    let d = dialog.clone();
    let save = Rc::new(save);
    save_button.connect_clicked(move |_| finish(&d, &banner, save.as_ref()));
    dialog
}

fn finish(dialog: &adw::Dialog, banner: &adw::Banner, save: &dyn Fn() -> Result<(), String>) {
    match save() {
        Ok(()) => {
            dialog.close();
        }
        Err(message) => {
            banner.set_title(&message);
            banner.set_revealed(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_are_checked() {
        assert_eq!(parse_port(" "), Ok(None));
        assert_eq!(parse_port("2222"), Ok(Some(2222)));
        assert!(parse_port("0").is_err());
        assert!(parse_port("70000").is_err());
        assert!(parse_port("ssh").is_err());
    }

    #[test]
    fn seconds_are_checked() {
        assert_eq!(parse_seconds(""), Ok(None));
        assert_eq!(parse_seconds(" 0 "), Ok(Some(0)));
        assert!(parse_seconds("-1").is_err());
    }
}
