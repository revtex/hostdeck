//! The SSH Keys window's detail pane for a key: its name, type and place; Copy to Server, Copy
//! Public Key and a menu (Convert, Change Passphrase, Show in Files, Move to Trash); what is
//! worth changing about it; its fingerprint, drawn as OpenSSH's randomart; the public key; and
//! the connections that use it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use hostdeck_core::key_art;
use hostdeck_core::key_files::Concern;
use hostdeck_ssh::KeyFile;

use crate::key_actions;
use crate::key_entries::Entry;
use crate::key_manager::{KeyManager, short};
use crate::ui::Ui;

/// The pane for `entry`: a key, or a key file that wasn't found.
pub fn page(manager: &Rc<KeyManager>, entry: &Rc<Entry>) -> gtk::Widget {
    let Some(key) = &entry.key else { return crate::key_pages::missing(manager, entry) };
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).build();
    body.append(&header(entry, key));
    body.insert_action_group("key", Some(&more_actions(manager, entry, key)));
    body.append(&buttons(manager, key));
    entry.concerns.iter().for_each(|concern| body.append(&concern_note(key, concern)));
    body.append(&fingerprint(manager, key));
    body.append(&crate::key_pages::used_by(manager, entry));
    scrolled(&body)
}

/// `body` in a scrolling, width-limited column.
pub fn scrolled(body: &gtk::Box) -> gtk::Widget {
    body.set_margin_top(24);
    body.set_margin_bottom(24);
    body.set_margin_start(18);
    body.set_margin_end(18);
    let clamp = adw::Clamp::builder().maximum_size(680).child(body).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build().upcast()
}

fn header(entry: &Entry, key: &KeyFile) -> gtk::Box {
    let (letters, class) = crate::key_row::badge(entry);
    let badge = gtk::Label::builder().label(letters).css_classes(["key-badge", "large", class]).build();
    badge.set_valign(gtk::Align::Start);
    let name = label(entry.name(), &["title-2"]);
    let about = [key.kind.as_str(), key.comment.as_str()].into_iter().filter(|t| !t.is_empty());
    let kind = label(&about.collect::<Vec<_>>().join(" \u{b7} "), &["dim-label"]);
    let place = label(&short(&key.path), &["caption", "dim-label"]);
    selectable(&place);
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
    [name, kind, place].iter().for_each(|part| text.append(part));
    let header = gtk::Box::builder().spacing(14).build();
    header.append(&badge);
    header.append(&text);
    header
}

/// Lets the mouse select `label`'s text without it taking the keyboard focus (which
/// selects all of it).
fn selectable(label: &gtk::Label) {
    label.set_selectable(true);
    label.set_focusable(false);
}

/// A left-aligned label that wraps, in `classes`.
pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).css_classes(classes).build();
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label
}

fn buttons(manager: &Rc<KeyManager>, key: &KeyFile) -> gtk::Box {
    let row = gtk::Box::builder().spacing(8).build();
    let send = gtk::Button::builder()
        .label("Copy to Server\u{2026}")
        .css_classes(["suggested-action", "pill"])
        .build();
    let line = key.public_line.clone();
    on_click(manager, &send, move |ui, _| crate::key_copy::copy_to_server(ui, &line));
    let copy = gtk::Button::builder().label("Copy Public Key").css_classes(["pill"]).build();
    let line = key.public_line.clone();
    on_click(manager, &copy, move |ui, _| key_actions::copy_public(ui, &line));
    let more = gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text("More Actions")
        .menu_model(&more_menu(key))
        .valign(gtk::Align::Center)
        .css_classes(["circular", "flat"])
        .build();
    [send.upcast_ref::<gtk::Widget>(), copy.upcast_ref(), more.upcast_ref()]
        .into_iter()
        .for_each(|b| row.append(b));
    row
}

fn more_menu(key: &KeyFile) -> gio::Menu {
    let menu = gio::Menu::new();
    match key.putty {
        true => menu.append(Some("Convert to OpenSSH Format\u{2026}"), Some("key.convert")),
        false => menu.append(Some("Change Passphrase\u{2026}"), Some("key.passphrase")),
    }
    menu.append(Some("Show in Files"), Some("key.show"));
    let danger = gio::Menu::new();
    danger.append(Some("Move to Trash\u{2026}"), Some("key.trash"));
    menu.append_section(None, &danger);
    menu
}

/// What the menu's items do, for this key.
fn more_actions(manager: &Rc<KeyManager>, entry: &Entry, key: &KeyFile) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let (path, encrypted, users) = (key.path.clone(), key.encrypted, entry.users.len());
    let choose = manager.refill_choosing();
    let with: [(&str, Box<dyn KeyAction>); 4] = [
        ("convert", Box::new(clone_run(&path, move |ui, p, _| key_actions::bring_in(ui, p, choose.clone())))),
        (
            "passphrase",
            Box::new(clone_run(&path, move |ui, p, done| {
                key_actions::change_passphrase(ui, (p, encrypted), done)
            })),
        ),
        ("show", Box::new(clone_run(&path, |ui, p, _| key_actions::show_in_files(ui, p)))),
        ("trash", Box::new(clone_run(&path, move |ui, p, done| key_actions::trash(ui, (p, users), done)))),
    ];
    for (name, run) in with {
        let action = gio::SimpleAction::new(name, None);
        let (ui, refill) = (manager.ui.clone(), manager.refill());
        action.connect_activate(move |_, _| {
            ui.upgrade().inspect(|ui| run(ui, refill.clone()));
        });
        group.add_action(&action);
    }
    group
}

/// Something the menu does, given the window's refill.
trait KeyAction: Fn(&Rc<Ui>, Rc<dyn Fn()>) {}
impl<F: Fn(&Rc<Ui>, Rc<dyn Fn()>)> KeyAction for F {}

/// `run` with its own copy of the key's path.
fn clone_run(
    path: &Path,
    run: impl Fn(&Rc<Ui>, &PathBuf, Rc<dyn Fn()>) + 'static,
) -> impl Fn(&Rc<Ui>, Rc<dyn Fn()>) + 'static {
    let path = path.to_path_buf();
    move |ui, done| run(ui, &path, done)
}

/// Runs `run` with the window's refill when `button` is clicked, while the window is open.
pub fn on_click(
    manager: &Rc<KeyManager>,
    button: &gtk::Button,
    run: impl Fn(&Rc<Ui>, Rc<dyn Fn()>) + 'static,
) {
    let (ui, refill) = (manager.ui.clone(), manager.refill());
    button.connect_clicked(move |_| {
        ui.upgrade().inspect(|ui| run(ui, refill.clone()));
    });
}

/// A note about something worth changing, with a button that does it when there is one.
fn concern_note(key: &KeyFile, concern: &Concern) -> gtk::Box {
    let note = gtk::Box::builder().spacing(10).css_classes(["key-concern"]).build();
    note.add_css_class(if concern.is_serious() { "serious" } else { "tidy" });
    note.append(&gtk::Image::from_icon_name("dialog-warning-symbolic"));
    let text = label(&concern.text(), &[]);
    text.set_hexpand(true);
    note.append(&text);
    let fix = match concern {
        Concern::NoPassphrase if !key.putty => Some(("Set Passphrase\u{2026}", "key.passphrase")),
        Concern::Putty => Some(("Convert\u{2026}", "key.convert")),
        _ => None,
    };
    if let Some((fix, action)) = fix {
        let button = gtk::Button::builder().label(fix).valign(gtk::Align::Center).action_name(action).build();
        note.append(&button);
    }
    note
}

/// The randomart beside the fingerprint and the public key.
fn fingerprint(manager: &Rc<KeyManager>, key: &KeyFile) -> gtk::Box {
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).hexpand(true).build();
    text.append(&label("Fingerprint", &["caption-heading", "dim-label"]));
    let print = label(&key.fingerprint, &["monospace"]);
    selectable(&print);
    text.append(&print);
    text.append(&label("Public Key", &["caption-heading", "dim-label"]));
    text.append(&public_line(manager, key));
    let row = gtk::Box::builder().spacing(18).build();
    row.append(&randomart(&key.digest));
    row.append(&text);
    row
}

fn public_line(manager: &Rc<KeyManager>, key: &KeyFile) -> gtk::Box {
    let line = gtk::Label::builder()
        .label(&key.public_line)
        .xalign(0.0)
        .hexpand(true)
        .selectable(true)
        .focusable(false)
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .css_classes(["monospace", "key-public"])
        .build();
    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text("Copy Public Key")
        .css_classes(["flat"])
        .build();
    let text = key.public_line.clone();
    on_click(manager, &copy, move |ui, _| key_actions::copy_public(ui, &text));
    let row = gtk::Box::builder().spacing(6).build();
    row.append(&line);
    row.append(&copy);
    row
}

/// OpenSSH's randomart for the fingerprint: darker cells were crossed more often, and the
/// accent colour marks where the walk started and ended.
fn randomart(digest: &[u8]) -> gtk::DrawingArea {
    const CELL: i32 = 8;
    let field = key_art::randomart(digest);
    let (width, height) = (key_art::WIDTH as i32 * CELL, key_art::HEIGHT as i32 * CELL);
    let area = gtk::DrawingArea::builder()
        .content_width(width)
        .content_height(height)
        .valign(gtk::Align::Start)
        .build();
    area.add_css_class("key-art");
    area.update_property(&[gtk::accessible::Property::Label("Fingerprint picture")]);
    area.set_draw_func(move |area, cairo, _, _| draw(area, cairo, &field));
    area
}

fn draw(
    area: &gtk::DrawingArea,
    cairo: &gtk::cairo::Context,
    field: &[[u8; key_art::WIDTH]; key_art::HEIGHT],
) {
    let (ink, accent) = (area.color(), adw::StyleManager::default().accent_color_rgba());
    let cells =
        field.iter().enumerate().flat_map(|(y, row)| row.iter().enumerate().map(move |(x, v)| (x, y, *v)));
    for (x, y, value) in cells.filter(|(_, _, value)| *value > 0) {
        let marked = value >= key_art::START;
        let colour = if marked {
            accent
        } else {
            ink.with_alpha(0.12 + 0.7 * f32::from(value) / f32::from(key_art::MOST))
        };
        cairo.set_source_rgba(
            colour.red().into(),
            colour.green().into(),
            colour.blue().into(),
            colour.alpha().into(),
        );
        cairo.rectangle(x as f64 * 8.0 + 1.0, y as f64 * 8.0 + 1.0, 6.0, 6.0);
        let _ = cairo.fill();
    }
}
