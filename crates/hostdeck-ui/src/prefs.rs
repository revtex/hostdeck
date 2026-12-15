//! The preferences dialog: light or dark, terminal font, scrollback, copy on select. Every
//! change is saved and applied to open terminals at once.

use std::rc::Rc;

use adw::prelude::*;
use gtk::pango;

use hostdeck_core::app_settings::{AppSettings, MAX_SCROLLBACK, MIN_SCROLLBACK, Style};

use crate::terminal;
use crate::ui::Ui;

pub fn show(ui: &Rc<Ui>) {
    let settings = ui.state.borrow().settings.clone();
    let page = adw::PreferencesPage::new();
    page.add(&look_group(ui, &settings));
    page.add(&terminal_group(ui, &settings));
    let dialog = adw::PreferencesDialog::new();
    dialog.add(&page);
    dialog.present(Some(&ui.window));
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
fn change(ui: &Rc<Ui>, edit: impl FnOnce(&mut AppSettings)) {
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
    adw::StyleManager::default().set_color_scheme(match settings.style {
        Style::System => adw::ColorScheme::Default,
        Style::Light => adw::ColorScheme::ForceLight,
        Style::Dark => adw::ColorScheme::ForceDark,
    });
    for t in ui.open_terminals() {
        terminal::apply_settings(&t, settings);
    }
}
