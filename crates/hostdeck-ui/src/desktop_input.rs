//! Input for a remote desktop: keys by their keysyms (GDK key values are X keysyms), pointer
//! moves, buttons and the wheel mapped onto the remote screen, keys let go when the tab loses
//! focus, and the local clipboard's text sent when it changes.

use std::rc::Rc;

use gtk::glib::translate::IntoGlib;
use gtk::prelude::*;
use gtk::{gdk, glib};
use hostdeck_core::desktop::{self, CTRL_ALT_DEL};
use hostdeck_session::desktop::Input;

use crate::desktop_pane::Desktop;

/// Wires keys, pointer, wheel and focus on the picture.
pub fn attach(desktop: &Rc<Desktop>, picture: &gtk::Picture) {
    picture.add_controller(keys(desktop));
    picture.add_controller(buttons(desktop));
    picture.add_controller(motion(desktop));
    picture.add_controller(wheel(desktop));
    let focus = gtk::EventControllerFocus::new();
    let weak = Rc::downgrade(desktop);
    focus.connect_leave(move |_| {
        weak.upgrade().inspect(|d| let_go(d));
    });
    picture.add_controller(focus);
}

fn keys(desktop: &Rc<Desktop>) -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(desktop);
    keys.connect_key_pressed(move |_, key, code, _| {
        weak.upgrade().inspect(|d| key_down(d, (code, key.into_glib())));
        glib::Propagation::Stop
    });
    let weak = Rc::downgrade(desktop);
    keys.connect_key_released(move |_, key, code, _| {
        weak.upgrade().inspect(|d| key_up(d, (code, key.into_glib())));
    });
    keys
}

fn key_down(desktop: &Desktop, (code, keysym): (u32, u32)) {
    desktop.keys.borrow_mut().press((code, keysym));
    desktop.send(Input::Key { keysym, down: true });
}

fn key_up(desktop: &Desktop, (code, keysym): (u32, u32)) {
    let keysym = desktop.keys.borrow_mut().release((code, keysym));
    desktop.send(Input::Key { keysym, down: false });
}

/// Lets go of every held key, so none sticks on the remote side.
fn let_go(desktop: &Desktop) {
    let held = desktop.keys.borrow_mut().release_all();
    held.into_iter().for_each(|keysym| desktop.send(Input::Key { keysym, down: false }));
}

/// Presses and lets go of Ctrl+Alt+Delete.
pub fn ctrl_alt_del(desktop: &Desktop) {
    CTRL_ALT_DEL.iter().for_each(|&keysym| desktop.send(Input::Key { keysym, down: true }));
    CTRL_ALT_DEL.iter().rev().for_each(|&keysym| desktop.send(Input::Key { keysym, down: false }));
    focus(desktop);
}

fn buttons(desktop: &Rc<Desktop>) -> gtk::GestureClick {
    let click = gtk::GestureClick::builder().button(0).build();
    let weak = Rc::downgrade(desktop);
    click.connect_pressed(move |gesture, _, x, y| {
        weak.upgrade().inspect(|d| button(d, (gesture, (x, y), true)));
    });
    let weak = Rc::downgrade(desktop);
    click.connect_released(move |gesture, _, x, y| {
        weak.upgrade().inspect(|d| button(d, (gesture, (x, y), false)));
    });
    click
}

fn button(desktop: &Desktop, (gesture, at, down): (&gtk::GestureClick, (f64, f64), bool)) {
    let bit = desktop::button_bit(gesture.current_button());
    let held = desktop.buttons.get();
    desktop.buttons.set(if down { held | bit } else { held & !bit });
    if down {
        focus(desktop);
    }
    moved(desktop, at);
}

fn focus(desktop: &Desktop) {
    if let Some(picture) = desktop.picture.upgrade() {
        picture.grab_focus();
    }
}

fn motion(desktop: &Rc<Desktop>) -> gtk::EventControllerMotion {
    let motion = gtk::EventControllerMotion::new();
    let weak = Rc::downgrade(desktop);
    motion.connect_motion(move |_, x, y| {
        weak.upgrade().inspect(|d| moved(d, (x, y)));
    });
    motion
}

/// Sends the pointer's place on the remote screen and the buttons held.
fn moved(desktop: &Desktop, at: (f64, f64)) {
    let Some(picture) = desktop.picture.upgrade() else { return };
    let (x, y) = remote_point(desktop, &picture, at);
    desktop.pointer.set((x, y));
    desktop.send(Input::Pointer { x, y, buttons: desktop.buttons.get() });
}

fn remote_point(desktop: &Desktop, picture: &gtk::Picture, at: (f64, f64)) -> (u16, u16) {
    let screen = {
        let frame = desktop.frame.borrow();
        (frame.width, frame.height)
    };
    let area = (f64::from(picture.width()), f64::from(picture.height()));
    desktop::to_remote(desktop::place(area, screen, desktop.fit.get()), screen, at)
}

fn wheel(desktop: &Rc<Desktop>) -> gtk::EventControllerScroll {
    let flags = gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::DISCRETE;
    let wheel = gtk::EventControllerScroll::new(flags);
    let weak = Rc::downgrade(desktop);
    wheel.connect_scroll(move |_, dx, dy| {
        weak.upgrade().inspect(|d| scrolled(d, (dx, dy)));
        glib::Propagation::Stop
    });
    wheel
}

/// A wheel step is a press and release of its button where the pointer is.
fn scrolled(desktop: &Desktop, delta: (f64, f64)) {
    let ((x, y), held) = (desktop.pointer.get(), desktop.buttons.get());
    for bit in desktop::wheel_bits(delta) {
        desktop.send(Input::Pointer { x, y, buttons: held | bit });
        desktop.send(Input::Pointer { x, y, buttons: held });
    }
}

/// The screen is coming: hide the status, send the clipboard, and follow its changes.
pub fn connected(desktop: &Rc<Desktop>) {
    desktop.connected();
    let Some(clipboard) = gdk::Display::default().map(|display| display.clipboard()) else { return };
    send_clipboard(desktop, &clipboard);
    let weak = Rc::downgrade(desktop);
    let watch = clipboard.connect_changed(move |clipboard| {
        weak.upgrade().inspect(|d| send_clipboard(d, clipboard));
    });
    forget_clipboard(desktop);
    *desktop.clipboard_watch.borrow_mut() = Some(watch);
}

/// Sends the local clipboard's text, unless it came from the server.
fn send_clipboard(desktop: &Rc<Desktop>, clipboard: &gdk::Clipboard) {
    let (weak, clipboard) = (Rc::downgrade(desktop), clipboard.clone());
    glib::spawn_future_local(async move {
        let Ok(Some(text)) = clipboard.read_text_future().await else { return };
        let Some(desktop) = weak.upgrade() else { return };
        if text.as_str() != desktop.from_server.borrow().as_str() {
            desktop.send(Input::Clipboard(text.into()));
        }
    });
}

/// Stops following the local clipboard.
pub fn forget_clipboard(desktop: &Desktop) {
    let watch = desktop.clipboard_watch.borrow_mut().take();
    let clipboard = gdk::Display::default().map(|display| display.clipboard());
    if let (Some(watch), Some(clipboard)) = (watch, clipboard) {
        clipboard.disconnect(watch);
    }
}
