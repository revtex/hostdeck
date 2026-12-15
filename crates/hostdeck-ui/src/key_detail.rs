//! The SSH Keys window's detail pane for a key: its name, type and comment beside Copy to
//! Server and a menu (Convert, Change Passphrase, Show in Files, Move to Trash); tags for its
//! passphrase, format and strength; what is worth changing about it; its fingerprint, drawn as
//! OpenSSH's randomart; the public key; and the connections that use it.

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
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(14).build();
    body.insert_action_group("key", Some(&more_actions(manager, entry, key)));
    body.append(&header((manager, entry), key));
    body.append(&tags(entry, key));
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
    let clamp = adw::Clamp::builder().maximum_size(crate::sizing::grown(680)).child(body).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build().upcast()
}

/// The badge, the name with its type and comment, then Copy to Server and the menu.
fn header((manager, entry): (&Rc<KeyManager>, &Entry), key: &KeyFile) -> gtk::Box {
    let (letters, class) = crate::key_row::badge(entry);
    let badge = gtk::Label::builder().label(letters).css_classes(["key-badge", "large", class]).build();
    badge.set_valign(gtk::Align::Center);
    let name = label(&entry.label(), &["title-3"]);
    name.set_tooltip_text(Some(&short(&key.path)));
    let about = [key.kind.as_str(), key.comment.as_str()].into_iter().filter(|t| !t.is_empty());
    let kind = label(&about.collect::<Vec<_>>().join(" \u{b7} "), &["dim-label"]);
    let text = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
    text.set_valign(gtk::Align::Center);
    text.append(&name);
    text.append(&kind);
    let header = gtk::Box::builder().spacing(14).build();
    header.append(&badge);
    header.append(&text);
    header.append(&buttons(manager, key));
    header
}

/// "Passphrase" or "No passphrase", "PuTTY format", and "Strong" unless the type or size is weak.
fn tags(entry: &Entry, key: &KeyFile) -> gtk::Box {
    let mut found = vec![match key.encrypted {
        true => ("Passphrase", "channel-secure-symbolic", "good"),
        false => ("No passphrase", "channel-insecure-symbolic", "bad"),
    }];
    key.putty.then(|| found.push(("PuTTY format", "", "plain")));
    let weak = entry.concerns.iter().any(|c| matches!(c, Concern::ShortRsa(_) | Concern::Dsa));
    (!weak).then(|| found.push(("Strong", "", "plain")));
    let row = gtk::Box::builder().spacing(6).build();
    found.into_iter().for_each(|tag| row.append(&tag_pill(tag)));
    row
}

fn tag_pill((text, icon, class): (&str, &str, &str)) -> gtk::Box {
    let pill = gtk::Box::builder().spacing(4).css_classes(["key-tag", class]).build();
    (!icon.is_empty()).then(|| pill.append(&gtk::Image::from_icon_name(icon)));
    pill.append(&gtk::Label::new(Some(text)));
    pill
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
    let row = gtk::Box::builder().spacing(6).valign(gtk::Align::Center).build();
    let icon = adw::ButtonContent::builder()
        .label("Copy to Server\u{2026}")
        .icon_name("network-server-symbolic")
        .build();
    let send = gtk::Button::builder().child(&icon).css_classes(["suggested-action"]).build();
    let line = key.public_line.clone();
    on_click(manager, &send, move |ui, _| crate::key_copy::copy_to_server(ui, &line));
    let more = gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text("More Actions")
        .menu_model(&more_menu(key))
        .build();
    row.append(&send);
    row.append(&more);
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
    text.set_valign(gtk::Align::Start);
    text.append(&label("Fingerprint", &["key-caption"]));
    let print = label(&key.fingerprint, &["monospace"]);
    selectable(&print);
    text.append(&print);
    let public = label("Public Key", &["key-caption"]);
    public.set_margin_top(6);
    text.append(&public);
    text.append(&public_line(manager, key));
    let row = gtk::Box::builder().spacing(16).margin_top(4).build();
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

/// OpenSSH's randomart for the fingerprint, as a grid of rounded cells: darker cells were
/// crossed more often, and the accent colour marks where the walk started and ended.
fn randomart(digest: &[u8]) -> gtk::DrawingArea {
    let field = key_art::randomart(digest);
    let (width, height) = (key_art::WIDTH as f64 * STEP - GAP, key_art::HEIGHT as f64 * STEP - GAP);
    let area = gtk::DrawingArea::builder()
        .content_width(width as i32)
        .content_height(height as i32)
        .valign(gtk::Align::Start)
        .build();
    area.add_css_class("key-art");
    area.update_property(&[gtk::accessible::Property::Label("Fingerprint picture")]);
    area.set_draw_func(move |area, cairo, _, _| draw(area, cairo, &field));
    area
}

/// A cell and the gap after it, in pixels.
const STEP: f64 = 9.0;
const GAP: f64 = 2.0;

fn draw(
    area: &gtk::DrawingArea,
    cairo: &gtk::cairo::Context,
    field: &[[u8; key_art::WIDTH]; key_art::HEIGHT],
) {
    let (ink, accent) = (area.color(), adw::StyleManager::default().accent_color_rgba());
    let cells =
        field.iter().enumerate().flat_map(|(y, row)| row.iter().enumerate().map(move |(x, v)| (x, y, *v)));
    for (x, y, value) in cells {
        let colour = match value {
            v if v >= key_art::START => accent,
            v => ink.with_alpha(0.07 + 0.78 * f32::from(v) / f32::from(key_art::MOST)),
        };
        cairo.set_source_rgba(
            colour.red().into(),
            colour.green().into(),
            colour.blue().into(),
            colour.alpha().into(),
        );
        rounded(cairo, (x as f64 * STEP, y as f64 * STEP), STEP - GAP);
        let _ = cairo.fill();
    }
}

/// A square with corners rounded by 2 pixels.
fn rounded(cairo: &gtk::cairo::Context, (x, y): (f64, f64), size: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let radius = 2.0;
    cairo.new_sub_path();
    cairo.arc(x + size - radius, y + radius, radius, -FRAC_PI_2, 0.0);
    cairo.arc(x + size - radius, y + size - radius, radius, 0.0, FRAC_PI_2);
    cairo.arc(x + radius, y + size - radius, radius, FRAC_PI_2, PI);
    cairo.arc(x + radius, y + radius, radius, PI, 3.0 * FRAC_PI_2);
    cairo.close_path();
}
