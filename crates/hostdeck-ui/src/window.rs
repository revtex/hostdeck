//! Builds the main window from its parts and wires them together.
//!
//! ```text
//! ┌ sidebar ──────────┬ header: ☰  [quick connect]  ⊞ ⊟ ⋮ ┐
//! │ Connections   +   │ tab bar                           │
//! │ [search]          │ tabs (terminals in split panes)   │
//! │ folder tree       │                                   │
//! └───────────────────┴───────────────────────────────────┘
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use hostdeck_core::naming;

use crate::automation_menu::{self, Menus};
use crate::background::Background;
use crate::files_view::FilesView;
use crate::sidebar::Sidebar;
use crate::state::Loaded;
use crate::tabs::TabArea;
use crate::terminal_find::TerminalFind;
use crate::ui::{Parts, Ui};

/// A header-bar button: icon, tooltip, action.
struct HeaderButton {
    icon: &'static str,
    tooltip: &'static str,
    action: &'static str,
}

const START_BUTTONS: [HeaderButton; 2] = [
    HeaderButton {
        icon: "sidebar-show-symbolic",
        tooltip: "Show or Hide the Sidebar (F9)",
        action: "win.toggle-sidebar",
    },
    HeaderButton {
        icon: "tab-new-symbolic",
        tooltip: "New Local Terminal (Ctrl+Shift+T)",
        action: "win.new-local",
    },
];

const SPLIT_BUTTON: HeaderButton = HeaderButton {
    icon: "view-dual-symbolic",
    tooltip: "Split Right (Ctrl+Alt+R)",
    action: "win.split-right",
};

/// Creates the main window, shows it, and reports anything that couldn't be loaded.
pub fn build(app: &adw::Application, loaded: Loaded) -> Rc<Ui> {
    let ui = Ui::new(parts(app), Rc::new(RefCell::new(loaded.state)));
    Sidebar::connect(&ui);
    FilesView::connect(&ui);
    crate::actions::install(&ui);
    crate::focus_areas::add_function_keys(&ui);
    crate::terminal_find::connect(&ui);
    automation_menu::refresh(&ui);
    crate::templates::refresh(&ui);
    crate::tabs::allow_detach(&ui, &ui.tabs);
    crate::files_follow::follow_tabs(&ui, &ui.tabs);
    connect_quick(&ui);
    follow_style(&ui);
    crate::prefs::apply(&ui, &ui.state.borrow().settings.clone());
    ui.sidebar.refresh(&ui);
    report(&ui, &loaded.problems);
    ui.window.present();
    ui
}

fn parts(app: &adw::Application) -> Parts {
    let tabs = adw::TabView::new();
    let sidebar = Sidebar::build();
    let files = FilesView::build();
    let quick = quick_entry();
    let area = TabArea::new(&tabs);
    let menus = Menus::default();
    let find = TerminalFind::build();
    let split_view = crate::sizing::split_view(
        &sidebar_pages(&sidebar, &files),
        &content(&quick, (&area, &menus, &find.bar)),
    );
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&split_view));
    let window = main_window(app, &toasts);
    // Without threads the app can't do anything; this only fails if the system is out of them.
    let background = Background::new().expect("Hostdeck couldn't start its network threads");
    Parts {
        app: app.clone(),
        background,
        window,
        toasts,
        tabs,
        split_view,
        sidebar,
        files,
        quick,
        menus,
        find,
    }
}

fn quick_entry() -> gtk::Entry {
    let quick = gtk::Entry::builder()
        .placeholder_text("Quick connect: user@host, rdp://desktop, serial:/dev/ttyUSB0, local")
        .primary_icon_name("network-transmit-receive-symbolic")
        .width_chars(48)
        .build();
    crate::a11y::named(quick, "Quick connect")
}

fn main_window(app: &adw::Application, toasts: &adw::ToastOverlay) -> adw::ApplicationWindow {
    let (width, height) = crate::sizing::main_window();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(naming::DISPLAY_NAME)
        .default_width(width)
        .default_height(height)
        .content(toasts)
        .build();
    crate::sizing::follow_dialogs(&window);
    window
}

/// The sidebar's pages, Connections and Files, with a switcher at the bottom.
fn sidebar_pages(sidebar: &Sidebar, files: &FilesView) -> adw::ToolbarView {
    let stack = adw::ViewStack::new();
    stack.add_titled_with_icon(
        &sidebar.widget,
        Some("connections"),
        "Connections",
        "network-server-symbolic",
    );
    stack.add_titled_with_icon(&files.widget, Some("files"), "Files", "folder-remote-symbolic");
    let switcher = adw::InlineViewSwitcher::builder()
        .stack(&stack)
        .display_mode(adw::InlineViewSwitcherDisplayMode::Both)
        .margin_start(8)
        .margin_end(8)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    let view = adw::ToolbarView::new();
    view.set_content(Some(&stack));
    view.add_bottom_bar(&switcher);
    view
}

fn content(quick: &gtk::Entry, (area, menus, find): (&TabArea, &Menus, &gtk::SearchBar)) -> adw::ToolbarView {
    let header = adw::HeaderBar::builder().title_widget(quick).build();
    START_BUTTONS.iter().for_each(|b| header.pack_start(&icon_button(b)));
    header.pack_end(&main_menu(menus));
    header.pack_end(&icon_button(&SPLIT_BUTTON));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&area.bar);
    view.add_top_bar(find);
    view.set_content(Some(&area.stack));
    view
}

fn icon_button(button: &HeaderButton) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(button.icon)
        .tooltip_text(button.tooltip)
        .action_name(button.action)
        .build()
}

fn main_menu(menus: &Menus) -> gtk::MenuButton {
    let panes = gio::Menu::new();
    panes.append(Some("Split Right"), Some("win.split-right"));
    panes.append(Some("Split Down"), Some("win.split-down"));
    panes.append(Some("Close Pane"), Some("win.close-pane"));
    panes.append(Some("Find in Terminal"), Some("win.find"));
    let app = gio::Menu::new();
    app.append(Some("Command Palette"), Some("win.palette"));
    app.append(Some("Reload Connections"), Some("win.reload"));
    app.append(Some("Tunnels"), Some("win.tunnels"));
    app.append(Some("Import SSH Config"), Some("win.import-ssh"));
    app.append(Some("SSH Keys"), Some("win.ssh-keys"));
    app.append(Some("Preferences"), Some("win.preferences"));
    app.append(Some("About Hostdeck"), Some("win.about"));
    let menu = gio::Menu::new();
    menu.append_section(None, &panes);
    menu.append_section(None, &automation_menu::section(menus));
    menu.append_section(None, &app);
    gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .tooltip_text("Main Menu")
        .primary(true)
        .build()
}

fn connect_quick(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    ui.quick.connect_activate(move |_| {
        weak.upgrade().inspect(crate::commands::quick_connect);
    });
}

/// Re-colours every terminal when the window switches between light and dark.
fn follow_style(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    adw::StyleManager::default().connect_dark_notify(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.open_terminals().iter().for_each(crate::terminal::apply_colours);
        }
    });
}

/// Tells about files that couldn't be read: each on the terminal, a count in a toast.
pub fn report(ui: &Ui, problems: &[String]) {
    for problem in problems {
        eprintln!("{}: {problem}", naming::COMMAND);
    }
    if !problems.is_empty() {
        ui.toast(&format!(
            "{} file(s) couldn't be read and were skipped; details are in the terminal output.",
            problems.len()
        ));
    }
}
