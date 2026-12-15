//! Remote desktop tabs (VNC, RDP): the remote screen in a picture that scales to the tab or shows
//! at its own size, a small toolbar, and a status card while connecting or after a drop.
//! The tab's widgets hold the pane; when the tab closes the pane is dropped, which ends the
//! session. Input lives in `desktop_input`, drawing in `desktop_draw`.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::glib;
use gtk::prelude::*;
use hostdeck_core::desktop::HeldKeys;
use hostdeck_session::desktop::{Framebuffer, Input};
use hostdeck_session::{Command, Event};
use tokio::sync::mpsc;

use crate::connect_prep;
use crate::items::protocol_icon;
use crate::state::Spec;
use crate::ui::Ui;
use crate::{desktop_draw, desktop_input, desktop_start, panes};

/// Seconds before an automatic reconnect.
const RECONNECT_DELAY: u32 = 5;

/// About the toolbar's height, for sizing a desktop before the tab is laid out.
const TOOLBAR_HEIGHT: i32 = 46;

/// One remote desktop tab.
pub struct Desktop {
    pub ui: Weak<Ui>,
    pub spec: Spec,
    pub picture: glib::WeakRef<gtk::Picture>,
    status: glib::WeakRef<gtk::Label>,
    again: glib::WeakRef<gtk::Button>,
    commands: RefCell<Option<mpsc::UnboundedSender<Command>>>,
    pub frame: RefCell<Framebuffer>,
    pub dirty: Cell<bool>,
    pub fit: Cell<bool>,
    pub keys: RefCell<HeldKeys>,
    pub buttons: Cell<u8>,
    pub pointer: Cell<(u16, u16)>,
    /// The last clipboard text from the server, so it isn't sent straight back.
    pub from_server: RefCell<String>,
    pub clipboard_watch: RefCell<Option<glib::SignalHandlerId>>,
    connected: Cell<bool>,
    /// The settings the session started with, variables filled in, for the command after.
    started: RefCell<Option<Spec>>,
    /// The tab closed.
    gone: Cell<bool>,
}

/// Opens `spec` in a new desktop tab and connects.
pub fn open(ui: &Rc<Ui>, spec: &Spec) {
    let (root, parts) = build();
    let desktop = Rc::new(Desktop::new(ui, spec, &parts));
    let page = ui.tabs.append(&panes::new_root(&root));
    page.set_title(&spec.title);
    page.set_icon(Some(&gtk::gio::ThemedIcon::new(protocol_icon(spec.protocol))));
    ui.tabs.set_selected_page(&page);
    desktop_draw::set_fit(&desktop, desktop.fit.get());
    desktop_input::attach(&desktop, &parts.picture);
    wire_buttons(&desktop, &parts);
    let held = desktop.clone();
    root.connect_destroy(move |_| held.close());
    desktop.connect();
    parts.picture.grab_focus();
}

/// The widgets of a tab.
struct Parts {
    picture: gtk::Picture,
    status: gtk::Label,
    again: gtk::Button,
    fit: gtk::ToggleButton,
    keys: gtk::Button,
}

fn build() -> (gtk::Box, Parts) {
    let picture =
        gtk::Picture::builder().focusable(true).can_shrink(true).hexpand(true).vexpand(true).build();
    let picture = crate::a11y::named(picture, "Remote desktop");
    let scroller = gtk::ScrolledWindow::builder().child(&picture).build();
    let status = gtk::Label::builder().wrap(true).justify(gtk::Justification::Center).build();
    let again =
        gtk::Button::builder().label("Connect Again").halign(gtk::Align::Center).visible(false).build();
    again.add_css_class("pill");
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    card.add_css_class("osd");
    card.add_css_class("desktop-status");
    card.append(&status);
    card.append(&again);
    let overlay = gtk::Overlay::builder().child(&scroller).build();
    overlay.add_overlay(&card);
    let (bar, fit, keys) = toolbar();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&bar);
    root.append(&overlay);
    (root, Parts { picture, status, again, fit, keys })
}

fn toolbar() -> (gtk::Box, gtk::ToggleButton, gtk::Button) {
    let fit = gtk::ToggleButton::builder()
        .icon_name("zoom-fit-best-symbolic")
        .tooltip_text("Scale to the Window")
        .build();
    let keys = gtk::Button::builder()
        .icon_name("input-keyboard-symbolic")
        .tooltip_text("Send Ctrl+Alt+Delete")
        .build();
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    bar.add_css_class("toolbar");
    bar.append(&fit);
    bar.append(&keys);
    (bar, fit, keys)
}

fn wire_buttons(desktop: &Rc<Desktop>, parts: &Parts) {
    parts.fit.set_active(desktop.fit.get());
    let weak = Rc::downgrade(desktop);
    parts.fit.connect_toggled(move |button| {
        weak.upgrade().inspect(|d| desktop_draw::set_fit(d, button.is_active()));
    });
    let weak = Rc::downgrade(desktop);
    parts.keys.connect_clicked(move |_| {
        weak.upgrade().inspect(|d| desktop_input::ctrl_alt_del(d));
    });
    let weak = Rc::downgrade(desktop);
    parts.again.connect_clicked(move |_| {
        weak.upgrade().inspect(|d| d.connect());
    });
}

impl Desktop {
    fn new(ui: &Rc<Ui>, spec: &Spec, parts: &Parts) -> Desktop {
        Desktop {
            ui: Rc::downgrade(ui),
            spec: spec.clone(),
            picture: parts.picture.downgrade(),
            status: parts.status.downgrade(),
            again: parts.again.downgrade(),
            commands: RefCell::default(),
            frame: RefCell::default(),
            dirty: Cell::new(false),
            fit: Cell::new(spec.settings.scale_to_window.unwrap_or(true)),
            keys: RefCell::default(),
            buttons: Cell::new(0),
            pointer: Cell::new((0, 0)),
            from_server: RefCell::default(),
            clipboard_watch: RefCell::default(),
            connected: Cell::new(false),
            started: RefCell::default(),
            gone: Cell::new(false),
        }
    }

    /// Starts (or restarts) the session, once its questions are answered and its command for
    /// before has run.
    fn connect(self: &Rc<Self>) {
        self.show(&format!("Connecting to {}\u{2026}", self.spec.title), false);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Some(desktop) = weak.upgrade() else { return };
            if let Err(why) = desktop.start().await {
                desktop.ended(&why);
            }
        });
    }

    async fn start(self: &Rc<Self>) -> Result<(), String> {
        let ui = self.ui.upgrade().ok_or("the window closed")?;
        let parent = self.picture.upgrade().ok_or("the tab closed")?;
        let ready = connect_prep::prepare(&ui, parent.upcast_ref(), &self.spec).await?;
        connect_prep::run_before(&ui, &ready.spec, |line| self.show(line, false)).await?;
        if self.gone.get() {
            return Ok(());
        }
        let session = desktop_start::start(&ui, (&ready.spec, self.space(&ui)))?;
        *self.commands.borrow_mut() = Some(session.commands);
        *self.started.borrow_mut() = Some(ready.spec);
        glib::spawn_future_local(crate::desktop_draw::follow(Rc::downgrade(self), session.events));
        Ok(())
    }

    /// Runs the connection's command for after, if its session started.
    fn finished(&self) {
        if let Some(spec) = self.started.borrow_mut().take() {
            connect_prep::run_after(&spec);
        }
    }

    /// The room the tab has for the desktop: the picture's, or before it is laid out, the
    /// tabs' less the toolbar.
    fn space(&self, ui: &Ui) -> (i32, i32) {
        let Some(picture) = self.picture.upgrade().filter(|p| p.width() > 0) else {
            return (ui.tabs.width(), ui.tabs.height() - TOOLBAR_HEIGHT);
        };
        (picture.width(), picture.height())
    }

    /// Sends input to the session, if it is up.
    pub fn send(&self, input: Input) {
        if let Some(commands) = self.commands.borrow().as_ref() {
            let _ = commands.send(Command::Desktop(input));
        }
    }

    /// A progress line, or (with `again`) why the session ended.
    pub fn show(&self, text: &str, again: bool) {
        if let (Some(status), Some(button)) = (self.status.upgrade(), self.again.upgrade()) {
            status.set_text(text);
            button.set_visible(again);
            status.parent().inspect(|card| card.set_visible(true));
        }
    }

    /// The screen is coming: hide the status card.
    pub fn connected(&self) {
        self.connected.set(true);
        self.status.upgrade().and_then(|s| s.parent()).inspect(|card| card.set_visible(false));
    }

    /// The session ended; `None` means the user closed it.
    pub fn closed(self: &Rc<Self>, reason: Option<String>) {
        let Some(reason) = reason else { return };
        self.ended(&reason);
        if self.connected.replace(false) && self.spec.settings.reconnect.unwrap_or(false) {
            self.show(
                &format!("{}\nReconnecting in {RECONNECT_DELAY} seconds\u{2026}", first_upper(&reason)),
                true,
            );
            let weak = Rc::downgrade(self);
            glib::timeout_add_seconds_local_once(RECONNECT_DELAY, move || {
                weak.upgrade().filter(|d| d.commands.borrow().is_none()).inspect(|d| d.connect());
            });
        }
    }

    fn ended(&self, reason: &str) {
        self.commands.borrow_mut().take();
        self.finished();
        self.show(&first_upper(reason), true);
    }

    /// Ends the session: the tab closed.
    fn close(&self) {
        self.gone.set(true);
        if let Some(commands) = self.commands.borrow_mut().take() {
            let _ = commands.send(Command::Close);
        }
        self.finished();
        desktop_input::forget_clipboard(self);
    }
}

fn first_upper(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// What the session's events mean for the pane, except the screen and the questions.
pub fn on_event(desktop: &Rc<Desktop>, event: Event) {
    match event {
        Event::Status(text) => desktop.show(&text, false),
        Event::Connected => desktop_input::connected(desktop),
        Event::SaveSecret { key, label, secret } => {
            if let Some(ui) = desktop.ui.upgrade() {
                crate::keyring::save(&ui, crate::keyring::Saved { key, label, value: secret });
            }
        }
        Event::Closed(reason) => desktop.closed(reason),
        _ => {}
    }
}
