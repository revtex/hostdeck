//! The settings rows the connection and folder dialogs share, and the dialog frame they sit in
//! (Cancel and Save in the header). An empty row means "inherit from the folder".

use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::model::Settings;

pub struct SettingsForm {
    host: adw::EntryRow,
    port: adw::EntryRow,
    user: adw::EntryRow,
    identity_file: adw::EntryRow,
    jump: adw::EntryRow,
    command: adw::EntryRow,
    working_dir: adw::EntryRow,
}

impl SettingsForm {
    pub fn new(s: &Settings) -> SettingsForm {
        SettingsForm {
            host: entry("Host", s.host.as_deref()),
            port: entry("Port", s.port.map(|p| p.to_string()).as_deref()),
            user: entry("User", s.user.as_deref()),
            identity_file: entry("Private Key File", s.identity_file.as_deref()),
            jump: entry("Jump Hosts", s.jump.as_deref()),
            command: entry("Command", s.command.as_deref()),
            working_dir: entry("Start Folder", s.working_dir.as_deref()),
        }
    }

    /// The groups to add to a page: the address, then the rest.
    pub fn groups(&self, note: &str) -> [adw::PreferencesGroup; 2] {
        let address = group("Address", note, &[&self.host, &self.port, &self.user]);
        let more = group("More", "", &[&self.identity_file, &self.jump, &self.command, &self.working_dir]);
        [address, more]
    }

    /// The settings as typed, or what is wrong with them.
    pub fn read(&self) -> Result<Settings, String> {
        Ok(Settings {
            host: text(&self.host),
            port: parse_port(&self.port.text())?,
            user: text(&self.user),
            identity_file: text(&self.identity_file),
            jump: text(&self.jump),
            command: text(&self.command),
            working_dir: text(&self.working_dir),
        })
    }
}

pub fn entry(title: &str, value: Option<&str>) -> adw::EntryRow {
    let row = adw::EntryRow::builder().title(title).build();
    row.set_text(value.unwrap_or_default());
    row
}

pub fn group(title: &str, description: &str, rows: &[&adw::EntryRow]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).build();
    if !description.is_empty() {
        group.set_description(Some(description));
    }
    rows.iter().for_each(|row| group.add(*row));
    group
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
}
