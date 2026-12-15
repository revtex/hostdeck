//! Tabs: opening a connection in a new tab, splitting and closing panes, the empty view, and
//! tabs dragged out into windows of their own.

use std::rc::Rc;

use gtk::prelude::*;

use hostdeck_core::model::Protocol;

use crate::items::protocol_icon;
use crate::panes;
use crate::state::Spec;
use crate::terminal;
use crate::ui::Ui;

/// The tab bar and the area under it: the tabs, or a hint when none is open.
#[derive(Clone)]
pub struct TabArea {
    pub bar: adw::TabBar,
    pub stack: gtk::Stack,
}

impl TabArea {
    pub fn new(view: &adw::TabView) -> TabArea {
        let bar = adw::TabBar::builder().view(view).autohide(false).build();
        let stack = gtk::Stack::new();
        stack.add_named(&empty_page(), Some("empty"));
        stack.add_named(view, Some("tabs"));
        let area = TabArea { bar, stack };
        area.show_tabs_or_hint(view);
        let a = area.clone();
        view.connect_n_pages_notify(move |v| a.show_tabs_or_hint(v));
        area
    }

    fn show_tabs_or_hint(&self, view: &adw::TabView) {
        let any = view.n_pages() > 0;
        self.stack.set_visible_child_name(if any { "tabs" } else { "empty" });
        self.bar.set_visible(any);
    }
}

fn empty_page() -> adw::StatusPage {
    let button = gtk::Button::builder()
        .label("Open a Local Terminal")
        .action_name("win.new-local")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .build();
    adw::StatusPage::builder()
        .icon_name("network-server-symbolic")
        .title("No Open Connections")
        .description(
            "Open one from the sidebar, type an address in the quick-connect bar, or start a local terminal.",
        )
        .child(&button)
        .build()
}

/// Opens `spec` in a new tab of the main window, if this version can open it.
pub fn open(ui: &Rc<Ui>, spec: &Spec) {
    if !spec.protocol.is_available() {
        let label = spec.protocol.label();
        ui.toast(&format!(
            "{label} connections aren't supported yet; they come in a later version of Hostdeck."
        ));
        return;
    }
    match spec.protocol {
        Protocol::Ftp => return crate::ftp_open::open(ui, spec),
        Protocol::Vnc => return crate::desktop_pane::open(ui, spec),
        _ => {}
    }
    let terminal = ui.new_pane(spec);
    let page = ui.tabs.append(&panes::new_root(&terminal));
    page.set_title(&spec.title);
    page.set_icon(Some(&gtk::gio::ThemedIcon::new(protocol_icon(spec.protocol))));
    ui.tabs.set_selected_page(&page);
    start(ui, &terminal, spec);
    terminal.grab_focus();
}

/// A window that holds tabs: the main window, or one a tab was dragged out into.
#[derive(Clone)]
pub struct PaneHost {
    pub window: adw::ApplicationWindow,
    pub view: adw::TabView,
}

/// Runs `spec` in a new pane's terminal.
fn start(ui: &Rc<Ui>, terminal: &vte::Terminal, spec: &Spec) {
    match spec.protocol {
        Protocol::Local => terminal::spawn_local(terminal, spec),
        _ => crate::session_pane::open(ui, terminal, spec),
    }
}

impl PaneHost {
    /// The terminal with the keyboard focus, or the first one in the current tab.
    pub fn focused_terminal(&self) -> Option<vte::Terminal> {
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let focused = focus.and_then(|w| {
            w.downcast_ref::<vte::Terminal>()
                .cloned()
                .or_else(|| w.ancestor(vte::Terminal::static_type()).and_downcast())
        });
        focused.or_else(|| self.view.selected_page().and_then(|page| panes::first_terminal(&page.child())))
    }

    /// Splits the focused pane, starting the same connection again beside it.
    pub fn split(&self, ui: &Rc<Ui>, orientation: gtk::Orientation) {
        let Some(old) = self.focused_terminal() else { return };
        let Some(spec) = ui.spec_of(&old) else { return };
        let new = ui.new_pane(&spec);
        panes::split(old.upcast_ref(), new.upcast_ref(), orientation);
        start(ui, &new, &spec);
        new.grab_focus();
    }

    /// Closes the focused pane (and its tab, if it was the last one); a tab without terminals
    /// (a remote desktop) closes whole.
    pub fn close_focused(&self, ui: &Rc<Ui>) {
        match self.focused_terminal() {
            Some(terminal) => ui.close_pane(&terminal),
            None => self.view.selected_page().iter().for_each(|page| self.view.close_page(page)),
        }
    }
}

/// Lets tabs be dragged out of `view` into a new window.
pub fn allow_detach(ui: &Rc<Ui>, view: &adw::TabView) {
    let ui = Rc::downgrade(ui);
    view.connect_create_window(move |_| ui.upgrade().map(|ui| detached_window(&ui)));
}

/// A window for tabs dragged out of another. It closes when its last tab does.
fn detached_window(ui: &Rc<Ui>) -> adw::TabView {
    let view = adw::TabView::new();
    let area = TabArea::new(&view);
    let content = adw::ToolbarView::new();
    content.add_top_bar(&adw::HeaderBar::new());
    content.add_top_bar(&area.bar);
    content.set_content(Some(&area.stack));
    let window = adw::ApplicationWindow::builder()
        .application(&ui.app)
        .title(hostdeck_core::naming::DISPLAY_NAME)
        .default_width(900)
        .default_height(600)
        .content(&content)
        .build();
    crate::actions::add_pane_actions(ui, &PaneHost { window: window.clone(), view: view.clone() });
    allow_detach(ui, &view);
    let w = window.clone();
    view.connect_n_pages_notify(move |v| close_when_empty(v, &w));
    window.present();
    view
}

fn close_when_empty(view: &adw::TabView, window: &adw::ApplicationWindow) {
    if view.n_pages() == 0 {
        window.close();
    }
}
