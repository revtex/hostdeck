//! The window's shared context: its main widgets, the state, and the open terminals. Every part
//! of the window holds an `Rc<Ui>` and calls these methods.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use vte::prelude::*;

use crate::automation_menu::Menus;
use crate::background::Background;
use crate::files_follow;
use crate::files_view::FilesView;
use crate::session_pane::SessionPanes;
use crate::sidebar::Sidebar;
use crate::state::{Spec, State};
use crate::terminal;
use crate::terminal_find::TerminalFind;
use crate::tunnels::Tunnels;
use crate::typing::Typing;

pub struct Ui {
    pub app: adw::Application,
    pub state: Rc<RefCell<State>>,
    pub window: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    /// Where toasts go while a dialog with its own (SSH Keys) is open.
    pub dialog_toasts: RefCell<Option<adw::ToastOverlay>>,
    pub tabs: adw::TabView,
    pub split_view: adw::OverlaySplitView,
    pub sidebar: Sidebar,
    /// The Files page of the sidebar.
    pub files: FilesView,
    pub quick: gtk::Entry,
    /// The runtime sessions run on, and the keyring.
    pub background: Rc<Background>,
    /// The remote panes' sessions.
    pub sessions: SessionPanes,
    /// The tunnels running.
    pub tunnels: Tunnels,
    /// Where typed keys go, and the macro being recorded.
    pub typing: Typing,
    /// The menus that list macros and clusters.
    pub menus: Menus,
    pub find: TerminalFind,
    /// Every terminal opened, so settings and colour changes reach them all.
    terminals: RefCell<Vec<glib::WeakRef<vte::Terminal>>>,
    /// What each terminal runs, by its widget name, so a split can run it again.
    specs: RefCell<HashMap<String, Spec>>,
    next_pane: Cell<u64>,
}

/// The widgets `Ui` is made from, built before the context exists.
pub struct Parts {
    pub app: adw::Application,
    pub background: Background,
    pub window: adw::ApplicationWindow,
    pub toasts: adw::ToastOverlay,
    pub tabs: adw::TabView,
    pub split_view: adw::OverlaySplitView,
    pub sidebar: Sidebar,
    pub files: FilesView,
    pub quick: gtk::Entry,
    pub menus: Menus,
    pub find: TerminalFind,
}

impl Ui {
    pub fn new(parts: Parts, state: Rc<RefCell<State>>) -> Rc<Ui> {
        Rc::new(Ui {
            app: parts.app,
            state,
            window: parts.window,
            toasts: parts.toasts,
            tabs: parts.tabs,
            split_view: parts.split_view,
            sidebar: parts.sidebar,
            files: parts.files,
            quick: parts.quick,
            background: Rc::new(parts.background),
            sessions: SessionPanes::default(),
            tunnels: Tunnels::default(),
            typing: Typing::default(),
            menus: parts.menus,
            find: parts.find,
            dialog_toasts: RefCell::default(),
            terminals: RefCell::default(),
            specs: RefCell::default(),
            next_pane: Cell::new(1),
        })
    }

    /// Shows `message` briefly: on the Preferences dialog or SSH Keys while one is open, else on
    /// the window.
    pub fn toast(&self, message: &str) {
        let toast = adw::Toast::new(message);
        toast.set_timeout(5);
        let prefs = self.window.visible_dialog().and_downcast::<adw::PreferencesDialog>();
        let own = self.dialog_toasts.borrow().clone();
        match (prefs, own) {
            (Some(prefs), _) => prefs.add_toast(toast),
            (None, Some(overlay)) => overlay.add_toast(toast),
            (None, None) => self.toasts.add_toast(toast),
        }
    }

    /// Saves the tree and redraws the sidebar; a failure is shown.
    pub fn tree_changed(self: &Rc<Self>) {
        if let Err(e) = self.state.borrow_mut().save_tree() {
            self.toast(&format!("Couldn't save: {e}"));
        }
        self.sidebar.refresh(self);
    }

    /// A terminal for `spec`, remembered so it can be split and restyled later.
    pub fn new_pane(self: &Rc<Self>, spec: &Spec) -> vte::Terminal {
        let terminal = terminal::new_terminal(&self.state.borrow().settings);
        // Screen readers tell panes apart by the connection's name.
        let terminal = crate::a11y::named(terminal, &format!("{} terminal", spec.title));
        crate::terminal_links::add(self, &terminal);
        let name = format!("pane-{}", self.next_pane.get());
        self.next_pane.set(self.next_pane.get() + 1);
        terminal.set_widget_name(&name);
        self.specs.borrow_mut().insert(name, spec.clone());
        self.terminals.borrow_mut().retain(|w| w.upgrade().is_some());
        self.terminals.borrow_mut().push(terminal.downgrade());
        self.connect_pane(&terminal);
        terminal
    }

    fn connect_pane(self: &Rc<Self>, terminal: &vte::Terminal) {
        let ui = Rc::downgrade(self);
        terminal.connect_selection_changed(move |t| {
            ui.upgrade().inspect(|ui| ui.selection_changed(t));
        });
        let ui = Rc::downgrade(self);
        terminal.connect_current_directory_uri_changed(move |t| {
            ui.upgrade().inspect(|ui| files_follow::folder_changed(ui, t));
        });
        let focus = gtk::EventControllerFocus::new();
        let (ui, t) = (Rc::downgrade(self), terminal.downgrade());
        focus.connect_enter(move |_| {
            if let (Some(ui), Some(t)) = (ui.upgrade(), t.upgrade()) {
                files_follow::pane_used(&ui, &t);
            }
        });
        terminal.add_controller(focus);
        let ui = Rc::downgrade(self);
        terminal.connect_destroy(move |t| {
            ui.upgrade().inspect(|ui| ui.forget_pane(t.widget_name().as_str()));
        });
    }

    /// Drops what the window knew about a pane, and ends its session if it has one.
    fn forget_pane(&self, name: &str) {
        self.specs.borrow_mut().remove(name);
        self.sessions.close(name);
        self.files.pane_gone(name);
        self.files.following.closed(name);
    }

    fn selection_changed(&self, terminal: &vte::Terminal) {
        if self.state.borrow().settings.copy_on_select && terminal.has_selection() {
            terminal::copy(terminal);
        }
    }

    /// What a pane runs.
    pub fn spec_of(&self, terminal: &vte::Terminal) -> Option<Spec> {
        self.specs.borrow().get(terminal.widget_name().as_str()).cloned()
    }

    /// Closes a pane, and its tab if it was the last one there.
    pub fn close_pane(&self, terminal: &vte::Terminal) {
        self.forget_pane(terminal.widget_name().as_str());
        let tab_view = terminal.ancestor(adw::TabView::static_type()).and_downcast::<adw::TabView>();
        let page = tab_view.as_ref().and_then(|view| page_of(view, terminal.upcast_ref()));
        if crate::panes::remove(terminal.upcast_ref())
            && let (Some(view), Some(page)) = (tab_view, page)
        {
            view.close_page(&page);
        }
    }

    /// Every terminal still open, in any window.
    pub fn open_terminals(&self) -> Vec<vte::Terminal> {
        self.terminals.borrow().iter().filter_map(glib::WeakRef::upgrade).collect()
    }
}

/// The tab page that holds `widget`.
pub fn page_of(view: &adw::TabView, widget: &gtk::Widget) -> Option<adw::TabPage> {
    let pages = view.pages();
    (0..pages.n_items())
        .filter_map(|i| pages.item(i).and_downcast::<adw::TabPage>())
        .find(|page| widget.is_ancestor(&page.child()))
}
