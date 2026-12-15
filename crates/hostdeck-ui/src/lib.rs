//! Hostdeck UI: the GTK4/libadwaita window. The only crate besides the binary that uses GTK.

mod about;
mod actions;
mod background;
mod commands;
mod desktop_draw;
mod desktop_input;
mod desktop_pane;
mod desktop_start;
mod edit_remote;
mod editor;
mod files_actions;
mod files_rows;
mod files_view;
mod folder_editor;
mod form;
mod ftp_open;
mod items;
mod keyring;
mod launch;
mod panes;
mod prefs;
mod profiles;
mod prompts;
mod protocol_rows;
mod remote_files;
mod session_pane;
mod session_start;
mod settings_form;
mod sidebar;
mod sidebar_rows;
mod state;
mod tabs;
mod terminal;
mod transfers;
mod tunnel_form;
mod tunnel_manager;
mod tunnels;
mod ui;
mod window;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::naming;
use hostdeck_store::Store;

/// Our own widget styles. Colours come only from libadwaita's variables, so the desktop theme
/// (Legion, through `~/.config/gtk-4.0/gtk.css`) or libadwaita's light/dark styles apply.
const STYLE: &str = include_str!("style.css");

/// Runs the app until its last window closes.
pub fn run() -> ExitCode {
    let app = adw::Application::builder().application_id(naming::app_id()).build();
    // Keeps the main window's context alive as long as the app runs.
    let keep: Rc<RefCell<Option<Rc<ui::Ui>>>> = Rc::default();
    app.connect_startup(|_| {
        load_css();
        edit_remote::clean_up_stale();
    });
    app.connect_activate(move |app| activate(app, &keep));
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
