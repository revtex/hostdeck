//! Terminal panes: a VTE terminal set up from the app settings, its colours, its copy and paste
//! keys, and starting a local shell in it.

use std::path::PathBuf;

use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use vte::prelude::*;

use hostdeck_core::app_settings::AppSettings;
use hostdeck_core::colours;
use hostdeck_core::naming;

use crate::launch;
use crate::state::Spec;

/// A new terminal with the user's font, scrollback and colours.
pub fn new_terminal(settings: &AppSettings) -> vte::Terminal {
    let terminal = vte::Terminal::builder()
        .hexpand(true)
        .vexpand(true)
        .audible_bell(false)
        .scroll_on_output(false)
        .scroll_on_keystroke(true)
        .build();
    terminal.set_clear_background(false);
    apply_settings(&terminal, settings);
    apply_colours(&terminal);
    add_clipboard_keys(&terminal);
    terminal
}

/// Font and scrollback; also used when the preferences change.
pub fn apply_settings(terminal: &vte::Terminal, settings: &AppSettings) {
    terminal.set_font(Some(&pango::FontDescription::from_string(&settings.font)));
    terminal.set_scrollback_lines(i64::from(settings.scrollback));
}

/// Text from the window's style (so it follows the theme), with the ANSI palette for a dark or
/// light background. The background itself is painted by CSS. Dark or light is judged from the
/// text colour, because a theme (such as Legion) may stay dark when the app asks for light.
pub fn apply_colours(terminal: &vte::Terminal) {
    let text = terminal.color();
    let dark = colours::is_light((text.red(), text.green(), text.blue()));
    let palette: Vec<gdk::RGBA> =
        colours::palette(dark).iter().map(|c| gdk::RGBA::parse(*c).unwrap_or(gdk::RGBA::BLACK)).collect();
    let refs: Vec<&gdk::RGBA> = palette.iter().collect();
    terminal.set_colors(Some(&text), Some(&gdk::RGBA::TRANSPARENT), &refs);
}

/// Ctrl+Shift+C and Ctrl+Shift+V, caught before the terminal sends them to the program.
fn add_clipboard_keys(terminal: &vte::Terminal) {
    let controller = gtk::ShortcutController::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    controller.add_shortcut(shortcut("<Control><Shift>c", copy));
    controller.add_shortcut(shortcut("<Control><Shift>v", paste));
    terminal.add_controller(controller);
}

fn shortcut(accel: &str, run: fn(&vte::Terminal)) -> gtk::Shortcut {
    let action = gtk::CallbackAction::new(move |widget, _| {
        widget.downcast_ref::<vte::Terminal>().map(run);
        glib::Propagation::Stop
    });
    gtk::Shortcut::new(gtk::ShortcutTrigger::parse_string(accel), Some(action))
}

pub fn copy(terminal: &vte::Terminal) {
    terminal.copy_clipboard_format(vte::Format::Text);
}

fn paste(terminal: &vte::Terminal) {
    terminal.paste_clipboard();
}

/// A program to run in a terminal: its arguments, extra environment variables and folder.
pub struct Program {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
    pub dir: PathBuf,
}

/// Starts the spec's local shell (or command) in the terminal. A failure is shown in it.
pub fn spawn_local(terminal: &vte::Terminal, spec: &Spec) {
    let shell = std::env::var("SHELL").ok();
    let argv = launch::local_argv(&spec.settings, shell.as_deref());
    let dir = launch::working_dir(&spec.settings, &naming::home());
    spawn(terminal, &Program { argv, env: Vec::new(), dir });
}

/// Starts a program in the terminal. A failure to start is shown in it.
pub fn spawn(terminal: &vte::Terminal, program: &Program) {
    let argv: Vec<&str> = program.argv.iter().map(String::as_str).collect();
    let env: Vec<String> = program.env.iter().map(|(name, value)| format!("{name}={value}")).collect();
    let env: Vec<&str> = env.iter().map(String::as_str).collect();
    let weak = terminal.downgrade();
    terminal.spawn_async(
        vte::PtyFlags::DEFAULT,
        program.dir.to_str(),
        &argv,
        &env,
        glib::SpawnFlags::DEFAULT,
        || {},
        -1,
        None::<&gio::Cancellable>,
        move |result| report_spawn(&weak, result),
    );
}

fn report_spawn(weak: &glib::WeakRef<vte::Terminal>, result: Result<glib::Pid, glib::Error>) {
    if let (Some(terminal), Err(e)) = (weak.upgrade(), result) {
        terminal.feed(format!("\r\nHostdeck couldn't start the program: {e}\r\n").as_bytes());
    }
}
