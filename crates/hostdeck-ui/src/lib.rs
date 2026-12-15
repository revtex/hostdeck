//! Hostdeck UI: the GTK4/libadwaita window. The only crate besides the binary that uses GTK.

mod a11y;
mod about;
mod actions;
mod automation_menu;
mod automation_rows;
mod background;
mod cluster_editor;
mod clusters;
mod commands;
mod connect_prep;
mod desktop_draw;
mod desktop_input;
mod desktop_pane;
mod desktop_start;
mod edit_remote;
mod editor;
mod expect_rows;
mod files_actions;
mod files_follow;
mod files_rows;
mod files_view;
mod focus_areas;
mod folder_editor;
mod folder_export;
mod form;
mod ftp_open;
mod import_dialog;
mod item_list;
mod items;
mod keep_alive;
mod key_actions;
mod key_copy;
mod key_detail;
mod key_edit;
mod key_entries;
mod key_list;
mod key_manager;
mod key_pages;
mod key_picker;
mod key_row;
mod keygen_dialog;
mod keyring;
mod launch;
mod local_pty;
mod login_rows;
mod macro_editor;
mod macros;
mod palette;
mod pane_follow;
mod pane_output;
mod panes;
mod port_row;
mod prefs;
mod prefs_automation;
mod prefs_passwords;
mod profiles;
mod prompts;
mod protocol_rows;
mod remote_files;
mod remote_open;
mod session_pane;
mod session_start;
mod settings_form;
mod shared;
mod sidebar;
mod sidebar_rows;
mod sizing;
mod state;
mod tabs;
mod templates;
mod terminal;
mod terminal_find;
mod terminal_links;
mod transfers;
mod tunnel_form;
mod tunnel_manager;
mod tunnels;
mod typing;
mod ui;
mod vault_ui;
mod window;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::naming;
use hostdeck_store::Store;

pub use remote_open::Open;

/// Our own widget styles. Colours come only from libadwaita's variables, so the desktop theme
/// (Legion, through `~/.config/gtk-4.0/gtk.css`) or libadwaita's light/dark styles apply.
const STYLE: &str = include_str!("style.css");

/// Runs the app until its last window closes; `open` is a connection to open first.
pub fn run(open: Option<Open>) -> ExitCode {
    let app = adw::Application::builder().application_id(naming::app_id()).build();
    // Keeps the main window's context alive as long as the app runs.
    let keep: Rc<RefCell<Option<Rc<ui::Ui>>>> = Rc::default();
    app.connect_startup(|_| {
        // The installed icon, named by the app id like the menu entry, for the window.
        gtk::Window::set_default_icon_name(naming::APP_ID);
        load_css();
        edit_remote::clean_up_stale();
    });
    let held = keep.clone();
    app.connect_activate(move |app| activate(app, &held));
    remote_open::install(&app, keep);
    if let Some(open) = open {
        remote_open::send(&app, &open);
    }
    let status = app.run_with_args::<&str>(&[]);
    edit_remote::clean_up();
    if status == gtk::glib::ExitCode::SUCCESS { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn activate(app: &adw::Application, keep: &RefCell<Option<Rc<ui::Ui>>>) {
    if let Some(ui) = keep.borrow().as_ref() {
        ui.window.present();
        return;
    }
    let loaded = state::State::load(Store::default());
    keep.replace(Some(window::build(app, loaded)));
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(STYLE);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
