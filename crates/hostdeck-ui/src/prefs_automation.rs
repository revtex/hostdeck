//! The preferences' Automation page: variables every connection can use, the words shown in
//! colour in every terminal, and the folder session logs go to. Each group saves with its own
//! Apply button, once what it holds is checked.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::app_settings::AppSettings;
use hostdeck_core::automation::{Colour, HighlightRule};
use hostdeck_core::{naming, variables};

use crate::prefs::change;
use crate::ui::Ui;

pub fn page(ui: &Rc<Ui>, settings: &AppSettings) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Automation").icon_name("system-run-symbolic").build();
    page.add(&variables_group(ui, settings));
    page.add(&HighlightRows::group(ui, &settings.highlights));
    page.add(&log_group(ui, settings));
    page
}

fn apply_button() -> gtk::Button {
    gtk::Button::builder().label("Apply").halign(gtk::Align::End).css_classes(["suggested-action"]).build()
}

fn variables_group(ui: &Rc<Ui>, settings: &AppSettings) -> adw::PreferencesGroup {
    let view =
        gtk::TextView::builder().monospace(true).height_request(100).top_margin(6).left_margin(6).build();
    view.buffer().set_text(&variables::to_lines(&settings.variables));
    let view = crate::a11y::named(view, "Variables");
    let apply = apply_button();
    let weak = Rc::downgrade(ui);
    let text = view.clone();
    apply.connect_clicked(move |_| {
        let buffer = text.buffer();
        let typed = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        let Some(ui) = weak.upgrade() else { return };
        match variables::from_lines(&typed) {
            Ok(found) => change(&ui, |s| s.variables = found),
            Err(e) => ui.toast(&e),
        }
    });
    let note = "One name = value per line, used as <V:name> in any connection\u{2019}s settings. A folder\u{2019}s or connection\u{2019}s own variables win.";
    let group = crate::form::titled("Variables", note);
    group.add(&gtk::Frame::builder().child(&view).build());
    group.add(&apply);
    group
}

fn log_group(ui: &Rc<Ui>, settings: &AppSettings) -> adw::PreferencesGroup {
    let row = adw::EntryRow::builder().title("Log Folder").show_apply_button(true).build();
    row.set_text(settings.log_folder.as_deref().unwrap_or_default());
    let weak = Rc::downgrade(ui);
    row.connect_apply(move |row| {
        let folder = Some(row.text().trim().to_string()).filter(|t| !t.is_empty());
        weak.upgrade().inspect(|ui| change(ui, |s| s.log_folder = folder));
    });
    let note = format!(
        "Where sessions set to keep a log write it, as plain text with known passwords masked. Empty means {}.",
        naming::default_log_dir().display()
    );
    let group = crate::form::titled("Session Logs", &note);
    group.add(&row);
    group
}

/// One highlight rule's widgets.
struct RuleRow {
    row: gtk::Box,
    pattern: gtk::Entry,
    colour: gtk::DropDown,
    bold: gtk::CheckButton,
    ignore_case: gtk::CheckButton,
}

#[derive(Clone)]
struct HighlightRows {
    list: gtk::Box,
    rows: Rc<RefCell<Vec<RuleRow>>>,
}

impl HighlightRows {
    fn group(ui: &Rc<Ui>, rules: &[HighlightRule]) -> adw::PreferencesGroup {
        let rows = HighlightRows {
            list: gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build(),
            rows: Rc::default(),
        };
        rules.iter().for_each(|rule| rows.add(rule));
        let add = gtk::Button::builder().label("Add Rule").build();
        let adding = rows.clone();
        add.connect_clicked(move |_| adding.add(&HighlightRule::default()));
        let apply = apply_button();
        let (weak, saving) = (Rc::downgrade(ui), rows.clone());
        apply.connect_clicked(move |_| {
            weak.upgrade().inspect(|ui| saving.save(ui));
        });
        let buttons = gtk::Box::builder().spacing(6).build();
        buttons.append(&add);
        buttons.append(&gtk::Box::builder().hexpand(true).build());
        buttons.append(&apply);
        let note = "Text in any terminal that matches a regular expression is shown in its colour, such as error|failed in red. Sessions use changes from their next connection.";
        let group = crate::form::titled("Highlighting", note);
        group.add(&rows.list);
        group.add(&buttons);
        group
    }

    fn add(&self, rule: &HighlightRule) {
        let rule_row = rule_row(rule);
        let delete = gtk::Button::builder()
            .icon_name("user-trash-symbolic")
            .tooltip_text("Delete Rule")
            .css_classes(["flat"])
            .build();
        rule_row.row.append(&delete);
        let (rows, list, widget) = (self.rows.clone(), self.list.clone(), rule_row.row.clone());
        delete.connect_clicked(move |_| {
            list.remove(&widget);
            rows.borrow_mut().retain(|r| r.row != widget);
        });
        self.list.append(&rule_row.row);
        self.rows.borrow_mut().push(rule_row);
    }

    /// Checks every pattern, then saves the rules; sessions use them from their next connection.
    fn save(&self, ui: &Rc<Ui>) {
        let rules: Vec<HighlightRule> =
            self.rows.borrow().iter().map(read_row).filter(|r| !r.pattern.is_empty()).collect();
        match rules.iter().try_for_each(|r| hostdeck_automation::pattern(&r.pattern, r.ignore_case).map(drop))
        {
            Ok(()) => change(ui, |s| s.highlights = rules),
            Err(e) => ui.toast(&e),
        }
    }
}

fn rule_row(rule: &HighlightRule) -> RuleRow {
    let pattern =
        gtk::Entry::builder().placeholder_text("Text to match").text(&rule.pattern).hexpand(true).build();
    let pattern = crate::a11y::named(pattern, "Text to match");
    let colour = crate::a11y::named(gtk::DropDown::from_strings(&Colour::ALL.map(Colour::label)), "Colour");
    colour.set_selected(rule.colour.index() as u32);
    let bold = gtk::CheckButton::builder().label("Bold").active(rule.bold).build();
    let ignore_case = gtk::CheckButton::builder().label("Any Case").active(rule.ignore_case).build();
    let row = gtk::Box::builder().spacing(6).build();
    [pattern.upcast_ref::<gtk::Widget>(), colour.upcast_ref(), bold.upcast_ref(), ignore_case.upcast_ref()]
        .iter()
        .for_each(|w| row.append(*w));
    RuleRow { row, pattern, colour, bold, ignore_case }
}

fn read_row(row: &RuleRow) -> HighlightRule {
    HighlightRule {
        pattern: row.pattern.text().trim().to_string(),
        colour: Colour::ALL.get(row.colour.selected() as usize).copied().unwrap_or_default(),
        bold: row.bold.is_active(),
        ignore_case: row.ignore_case.is_active(),
    }
}
