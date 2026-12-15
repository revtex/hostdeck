//! The expect rules editor in the connection form: one row per rule, with what to look for in
//! the output (a regular expression), what to type back, whether Enter follows, and whether the
//! rule stays armed after it fires. Rules are tried in order, each once unless it repeats.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::automation::ExpectRule;

use crate::form::group;

/// One rule's widgets.
struct RuleRow {
    row: gtk::Box,
    pattern: gtk::Entry,
    send: gtk::Entry,
    enter: gtk::CheckButton,
    repeat: gtk::CheckButton,
}

/// The rules group and the rows in it.
#[derive(Clone)]
pub struct ExpectRows {
    pub group: adw::PreferencesGroup,
    list: gtk::Box,
    rows: Rc<RefCell<Vec<RuleRow>>>,
    /// The connection's rules replace its folder's; this says whether it has its own.
    own: gtk::Switch,
}

const NOTE: &str = "When the output matches, the reply is typed. Rules fire once each, in order, unless they repeat. \
     <V:name>, <ASK:question> and <HIDDEN:question> work in replies.";

impl ExpectRows {
    pub fn new(rules: Option<&[ExpectRule]>) -> ExpectRows {
        let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
        let add = gtk::Button::builder().label("Add Rule").halign(gtk::Align::Start).build();
        let own = gtk::Switch::builder().active(rules.is_some()).valign(gtk::Align::Center).build();
        let own_row = adw::ActionRow::builder()
            .title("Own Rules (instead of the folder\u{2019}s)")
            .activatable_widget(&own)
            .build();
        own_row.add_suffix(&own);
        let group = group("Expect Rules", NOTE, &[own_row.upcast_ref(), list.upcast_ref(), add.upcast_ref()]);
        let rows = ExpectRows { group, list, rows: Rc::default(), own: own.clone() };
        rules.into_iter().flatten().for_each(|rule| rows.add(rule));
        own.bind_property("active", &rows.list, "sensitive").sync_create().build();
        own.bind_property("active", &add, "sensitive").sync_create().build();
        let adding = rows.clone();
        add.connect_clicked(move |_| adding.add(&ExpectRule::default()));
        rows
    }

    fn add(&self, rule: &ExpectRule) {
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

    /// The rules as typed (`None` when the folder's apply), or what is wrong with them.
    pub fn read(&self) -> Result<Option<Vec<ExpectRule>>, String> {
        if !self.own.is_active() {
            return Ok(None);
        }
        let rules: Vec<ExpectRule> =
            self.rows.borrow().iter().map(read_row).filter(|r| !r.pattern.is_empty()).collect();
        for rule in &rules {
            hostdeck_automation::pattern(&rule.pattern, false)?;
        }
        Ok(Some(rules))
    }
}

fn rule_row(rule: &ExpectRule) -> RuleRow {
    let pattern = entry("Output to match", &rule.pattern);
    let send = entry("Reply", &rule.send);
    let enter = gtk::CheckButton::builder()
        .label("Enter")
        .active(rule.enter)
        .tooltip_text("Press Enter after the reply")
        .build();
    let repeat = gtk::CheckButton::builder()
        .label("Repeat")
        .active(rule.repeat)
        .tooltip_text("Fire every time it matches")
        .build();
    let row = gtk::Box::builder().spacing(6).build();
    [pattern.upcast_ref::<gtk::Widget>(), send.upcast_ref(), enter.upcast_ref(), repeat.upcast_ref()]
        .iter()
        .for_each(|w| row.append(*w));
    RuleRow { row, pattern, send, enter, repeat }
}

fn read_row(row: &RuleRow) -> ExpectRule {
    ExpectRule {
        pattern: row.pattern.text().trim().to_string(),
        send: row.send.text().to_string(),
        enter: row.enter.is_active(),
        repeat: row.repeat.is_active(),
    }
}

/// A text field whose placeholder is also its name for screen readers.
fn entry(name: &str, text: &str) -> gtk::Entry {
    let entry = gtk::Entry::builder().placeholder_text(name).text(text).hexpand(true).build();
    crate::a11y::named(entry, name)
}
