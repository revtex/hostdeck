//! The preferences dialog: light or dark, terminal font, scrollback, copy on select; on a
//! second page the default proxy, where passwords are kept, the credential profiles and the
//! shared folders; on a third the automation settings. Every change is saved and applied at
//! once.

use std::rc::Rc;

use adw::prelude::*;
use gtk::pango;

use hostdeck_core::app_settings::{AppSettings, MAX_SCROLLBACK, MIN_SCROLLBACK, Style};
use hostdeck_core::proxy;

use crate::profiles;
use crate::terminal;
use crate::ui::Ui;

pub fn show(ui: &Rc<Ui>) {
    let settings = ui.state.borrow().settings.clone();
    let general =
        adw::PreferencesPage::builder().title("General").icon_name("preferences-system-symbolic").build();
    general.add(&look_group(ui, &settings));
    general.add(&terminal_group(ui, &settings));
    let connections =
        adw::PreferencesPage::builder().title("Connections").icon_name("network-server-symbolic").build();
    connections.add(&network_group(ui, &settings));
    connections.add(&crate::prefs_passwords::group(ui, settings.passwords));
    connections.add(&profiles::group(ui));
    connections.add(&crate::shared::group(ui));
    let dialog = adw::PreferencesDialog::new();
    dialog.add(&general);
    dialog.add(&connections);
    dialog.add(&crate::prefs_automation::page(ui, &settings));
    dialog.present(Some(&ui.window));
}

fn network_group(ui: &Rc<Ui>, settings: &AppSettings) -> adw::PreferencesGroup {
    let row = adw::EntryRow::builder().title("Default Proxy").show_apply_button(true).build();
    row.set_text(settings.proxy.as_deref().unwrap_or_default());
    let weak = Rc::downgrade(ui);
    row.connect_apply(move |row| {
        weak.upgrade().inspect(|ui| set_proxy(ui, row));
    });
    let note =
        "For SSH connections that set no proxy: socks5://host:port or http://host:port. Empty means none.";
    let group = adw::PreferencesGroup::builder().title("Network").description(note).build();
    group.add(&row);
    group
}

/// Checks the typed proxy and saves it, or marks the row and says what is wrong.
fn set_proxy(ui: &Rc<Ui>, row: &adw::EntryRow) {
    let text = row.text().trim().to_string();
    match proxy::parse(&text) {
        Ok(_) => {
            row.remove_css_class("error");
            change(ui, |s| s.proxy = Some(text).filter(|t| !t.is_empty()));
        }
        Err(e) => {
            row.add_css_class("error");
            ui.toast(&e);
        }
    }
}

fn look_group(ui: &Rc<Ui>, settings: &AppSettings) -> adw::PreferencesGroup {
    let labels = Style::ALL.map(Style::label);
    let style = adw::ComboRow::builder().title("Style").model(&gtk::StringList::new(&labels)).build();
    style.set_selected(Style::ALL.iter().position(|s| *s == settings.style).unwrap_or(0) as u32);
    let weak = Rc::downgrade(ui);
    style.connect_selected_notify(move |row| {
        let style = Style::ALL.get(row.selected() as usize).copied().unwrap_or_default();
        weak.upgrade().inspect(|ui| change(ui, |s| s.style = style));
    });
    let group = adw::PreferencesGroup::builder().title("Appearance").build();
    group.add(&style);
    group
}

fn terminal_group(ui: &Rc<Ui>, settings: &AppSettings) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Terminal").build();
    group.add(&font_row(ui, settings));
    group.add(&scrollback_row(ui, settings));
    group.add(&copy_row(ui, settings));
    group
}

fn font_row(ui: &Rc<Ui>, settings: &AppSettings) -> adw::ActionRow {
    let dialog = gtk::FontDialog::builder().title("Terminal Font").build();
    let button = gtk::FontDialogButton::builder()
        .dialog(&dialog)
        .level(gtk::FontLevel::Font)
        .font_desc(&pango::FontDescription::from_string(&settings.font))
        .valign(gtk::Align::Center)
        .build();
    let button = crate::a11y::named(button, "Terminal font");
    let weak = Rc::downgrade(ui);
    button.connect_font_desc_notify(move |b| {
        let font = b.font_desc().map(|d| d.to_string()).unwrap_or_default();
        weak.upgrade().inspect(|ui| change(ui, |s| s.font = font));
    });
    let row = adw::ActionRow::builder().title("Font").build();
    row.add_suffix(&button);
    row
}

fn scrollback_row(ui: &Rc<Ui>, settings: &AppSettings) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(f64::from(MIN_SCROLLBACK), f64::from(MAX_SCROLLBACK), 1000.0);
    row.set_title("Scrollback Lines");
    row.set_value(f64::from(settings.scrollback));
    let weak = Rc::downgrade(ui);
    row.connect_value_notify(move |r| {
        let lines = r.value() as u32;
        weak.upgrade().inspect(|ui| change(ui, |s| s.scrollback = lines));
    });
    row
}

fn copy_row(ui: &Rc<Ui>, settings: &AppSettings) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title("Copy on Select").active(settings.copy_on_select).build();
    let weak = Rc::downgrade(ui);
    row.connect_active_notify(move |r| {
        let on = r.is_active();
        weak.upgrade().inspect(|ui| change(ui, |s| s.copy_on_select = on));
    });
    row
}

/// Changes a setting, saves, and applies it everywhere.
pub fn change(ui: &Rc<Ui>, edit: impl FnOnce(&mut AppSettings)) {
    let mut state = ui.state.borrow_mut();
    edit(&mut state.settings);
    state.settings = state.settings.clone().sanitised();
    let saved = state.save_settings();
    let settings = state.settings.clone();
    drop(state);
    if let Err(e) = saved {
        ui.toast(&format!("Couldn't save the preferences: {e}"));
    }
    apply(ui, &settings);
}

/// Puts the settings into effect: the colour scheme and every open terminal.
pub fn apply(ui: &Ui, settings: &AppSettings) {
    ui.background.passwords().set_choice(settings.passwords);
    adw::StyleManager::default().set_color_scheme(match settings.style {
        Style::System => adw::ColorScheme::Default,
        Style::Light => adw::ColorScheme::ForceLight,
        Style::Dark => adw::ColorScheme::ForceDark,
    });
    for t in ui.open_terminals() {
        terminal::apply_settings(&t, settings);
    }
}
