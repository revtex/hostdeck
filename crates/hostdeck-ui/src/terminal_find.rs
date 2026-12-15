//! Find in a terminal's scrollback: a bar under the tabs that searches the terminal that had
//! the keyboard when it opened. Enter finds the next match up (older output), Shift+Enter the
//! next one down; case counts only when the text has a capital letter.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use vte::prelude::*;

use crate::tabs::PaneHost;
use crate::ui::Ui;

const PCRE2_CASELESS: u32 = 0x0000_0008;
/// VTE needs it on every pattern.
const PCRE2_MULTILINE: u32 = 0x0000_0400;

pub struct TerminalFind {
    pub bar: gtk::SearchBar,
    entry: gtk::SearchEntry,
    up: gtk::Button,
    down: gtk::Button,
    target: RefCell<glib::WeakRef<vte::Terminal>>,
}

impl TerminalFind {
    pub fn build() -> TerminalFind {
        let entry = gtk::SearchEntry::builder().placeholder_text("Find in terminal").width_chars(30).build();
        let entry = crate::a11y::named(entry, "Find in terminal");
        let button = |icon, tip| gtk::Button::builder().icon_name(icon).tooltip_text(tip).build();
        let up = button("go-up-symbolic", "Find Above (Enter)");
        let down = button("go-down-symbolic", "Find Below (Shift+Enter)");
        let row = gtk::Box::builder().spacing(6).build();
        [entry.upcast_ref::<gtk::Widget>(), up.upcast_ref(), down.upcast_ref()]
            .iter()
            .for_each(|w| row.append(*w));
        let bar = gtk::SearchBar::builder().child(&row).show_close_button(true).build();
        bar.connect_entry(&entry);
        TerminalFind { bar, entry, up, down, target: RefCell::default() }
    }
}

/// Searches as the user types, steps with Enter, Shift+Enter and the buttons, and lets the
/// terminal go when the bar closes.
pub fn connect(ui: &Rc<Ui>) {
    let find = &ui.find;
    on(ui, |run| find.entry.connect_search_changed(move |_| run()), |f| step(f, true, true));
    on(ui, |run| find.entry.connect_activate(move |_| run()), |f| step(f, true, false));
    on(ui, |run| find.up.connect_clicked(move |_| run()), |f| step(f, true, false));
    on(ui, |run| find.down.connect_clicked(move |_| run()), |f| step(f, false, false));
    on(ui, |run| find.entry.connect_stop_search(move |_| run()), |f| f.bar.set_search_mode(false));
    on(ui, |run| find.bar.connect_search_mode_enabled_notify(move |_| run()), let_go);
    shift_enter(ui);
}

/// Connects `signal` (given a callback) to `act` on the find bar of `ui`.
fn on<S>(ui: &Rc<Ui>, signal: impl FnOnce(Box<dyn Fn()>) -> S, act: fn(&TerminalFind)) {
    let weak = Rc::downgrade(ui);
    signal(Box::new(move || {
        weak.upgrade().inspect(|ui| act(&ui.find));
    }));
}

fn shift_enter(ui: &Rc<Ui>) {
    let keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(ui);
    keys.connect_key_pressed(move |_, key, _, state| {
        let shifted = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        if !(shifted && matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter)) {
            return glib::Propagation::Proceed;
        }
        weak.upgrade().inspect(|ui| step(&ui.find, false, false));
        glib::Propagation::Stop
    });
    ui.find.entry.add_controller(keys);
}

/// Opens the bar on the focused terminal.
pub fn open(ui: &Rc<Ui>) {
    let host = PaneHost { window: ui.window.clone(), view: ui.tabs.clone() };
    let Some(terminal) = host.focused_terminal() else {
        return ui.toast("Open a terminal to search in it");
    };
    ui.find.target.replace(terminal.downgrade());
    ui.find.bar.set_search_mode(true);
    ui.find.entry.grab_focus();
    ui.find.entry.select_region(0, -1);
    step(&ui.find, true, true);
}

/// Searches for the typed text, up or down; `fresh` sets the pattern first.
fn step(find: &TerminalFind, up: bool, fresh: bool) {
    let Some(terminal) = find.target.borrow().upgrade() else { return };
    let text = find.entry.text();
    if fresh {
        set_pattern(&terminal, &text);
    }
    let found =
        text.is_empty() || if up { terminal.search_find_previous() } else { terminal.search_find_next() };
    match found {
        true => find.entry.remove_css_class("error"),
        false => find.entry.add_css_class("error"),
    }
}

fn set_pattern(terminal: &vte::Terminal, text: &str) {
    let case = if hostdeck_automation::ignores_case(text) { PCRE2_CASELESS } else { 0 };
    let regex = (!text.is_empty())
        .then(|| vte::Regex::for_search(&hostdeck_automation::literal(text), PCRE2_MULTILINE | case).ok())
        .flatten();
    terminal.search_set_regex(regex.as_ref(), 0);
    terminal.search_set_wrap_around(true);
    terminal.unselect_all();
}

/// When the bar closes: no more matches marked, and the keyboard back in the terminal.
fn let_go(find: &TerminalFind) {
    if find.bar.is_search_mode() {
        return;
    }
    if let Some(terminal) = find.target.replace(glib::WeakRef::new()).upgrade() {
        terminal.search_set_regex(None, 0);
        terminal.unselect_all();
        terminal.grab_focus();
    }
}
