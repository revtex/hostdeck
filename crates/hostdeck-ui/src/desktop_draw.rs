//! Drawing a remote desktop: the session's screen updates go into the framebuffer, and shortly
//! after a change (once per [`FRAME`], however many updates came) the picture gets a new texture. Also the remote pointer's picture,
//! the bell, the remote clipboard and the scaling switch.

use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, glib};
use hostdeck_session::Event;
use hostdeck_session::desktop::{BYTES_PER_PIXEL, Framebuffer, Rect, Update};
use tokio::sync::mpsc;

use crate::desktop_pane::{self, Desktop};
use crate::prompts::Asker;

/// How long after a change the picture is redrawn: updates in between are drawn together.
const FRAME: Duration = Duration::from_millis(15);

/// Schedules a redraw, unless one is already coming. A timer rather than the frame clock,
/// which can sit still while nothing else on the window changes.
fn changed(desktop: &Rc<Desktop>) {
    if !desktop.dirty.replace(true) {
        let weak = Rc::downgrade(desktop);
        glib::timeout_add_local_once(FRAME, move || {
            weak.upgrade().inspect(|d| redraw(d));
        });
    }
}

fn redraw(desktop: &Desktop) {
    desktop.dirty.set(false);
    if let Some(picture) = desktop.picture.upgrade() {
        picture.set_paintable(texture(&desktop.frame.borrow()).as_ref());
    }
}

fn texture(frame: &Framebuffer) -> Option<gdk::Texture> {
    if frame.width == 0 || frame.height == 0 {
        return None;
    }
    let bytes = glib::Bytes::from(&frame.pixels[..]);
    let (width, height) = (i32::from(frame.width), i32::from(frame.height));
    let format = gdk::MemoryFormat::B8g8r8x8;
    Some(gdk::MemoryTexture::new(width, height, format, &bytes, frame.stride()).upcast())
}

/// Scales the screen to the tab, or shows it at its own size with scroll bars.
pub fn set_fit(desktop: &Desktop, fit: bool) {
    desktop.fit.set(fit);
    if let Some(picture) = desktop.picture.upgrade() {
        picture.set_can_shrink(fit);
        picture.set_content_fit(if fit { gtk::ContentFit::Contain } else { gtk::ContentFit::ScaleDown });
    }
}

/// Carries a session's events to its tab until the session ends or the tab is gone.
pub async fn follow(desktop: Weak<Desktop>, mut events: mpsc::UnboundedReceiver<Event>) {
    while let Some(event) = events.recv().await {
        let Some(desktop) = desktop.upgrade() else { return };
        match event {
            Event::Desktop(update) => self::update(&desktop, update),
            Event::Ask(question, reply) => ask(&desktop, question, reply).await,
            Event::Closed(reason) => return desktop_pane::on_event(&desktop, Event::Closed(reason)),
            other => desktop_pane::on_event(&desktop, other),
        }
    }
}

async fn ask(
    desktop: &Desktop,
    question: hostdeck_session::Question,
    reply: tokio::sync::oneshot::Sender<hostdeck_session::Answer>,
) {
    let Some(ui) = desktop.ui.upgrade() else { return };
    let parent = desktop.picture.upgrade().map_or_else(|| ui.window.clone().upcast(), |p| p.upcast());
    Asker { ui, parent }.answer(question, reply).await;
}

fn update(desktop: &Rc<Desktop>, update: Update) {
    match update {
        Update::Jpeg { rect, data } => self::jpeg(desktop, (rect, &data)),
        Update::Cursor { rect, data } => cursor(desktop, (rect, &data)),
        Update::DefaultCursor => desktop.picture.upgrade().iter().for_each(|p| p.set_cursor(None)),
        Update::Bell => desktop.picture.upgrade().iter().for_each(|p| p.error_bell()),
        Update::Clipboard(text) => clipboard(desktop, text),
        other => {
            if desktop.frame.borrow_mut().apply(&other) {
                changed(desktop);
            }
        }
    }
}

/// Decodes a JPEG rectangle (Tight encoding) and draws it.
fn jpeg(desktop: &Rc<Desktop>, (rect, data): (Rect, &[u8])) {
    let Ok(picture) = gdk::Texture::from_bytes(&glib::Bytes::from(data)) else { return };
    let stride = usize::from(rect.width) * BYTES_PER_PIXEL;
    let mut pixels = vec![0; stride * usize::from(rect.height)];
    if picture.width() == i32::from(rect.width) && picture.height() == i32::from(rect.height) {
        picture.download(&mut pixels, stride);
        update(desktop, Update::Pixels { rect, data: pixels });
    }
}

/// Shows the remote pointer's picture as the pointer over the screen.
fn cursor(desktop: &Desktop, (rect, data): (Rect, &[u8])) {
    let Some(picture) = desktop.picture.upgrade() else { return };
    if rect.width == 0 || rect.height == 0 {
        return picture.set_cursor_from_name(Some("none"));
    }
    let stride = usize::from(rect.width) * BYTES_PER_PIXEL;
    let bytes = glib::Bytes::from(data);
    let (width, height) = (i32::from(rect.width), i32::from(rect.height));
    let texture = gdk::MemoryTexture::new(width, height, gdk::MemoryFormat::B8g8r8a8, &bytes, stride);
    let cursor = gdk::Cursor::from_texture(&texture, i32::from(rect.x), i32::from(rect.y), None);
    picture.set_cursor(Some(&cursor));
}

/// The remote clipboard changed: copy its text here.
fn clipboard(desktop: &Desktop, text: String) {
    if let Some(picture) = desktop.picture.upgrade() {
        picture.clipboard().set_text(&text);
    }
    *desktop.from_server.borrow_mut() = text;
}
