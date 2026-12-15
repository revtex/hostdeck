//! Translations between vnc-rs's events and Hostdeck's desktop messages. Pure, so tested
//! without a server.

use hostdeck_session::desktop::{Input, Rect, Update};
use vnc::{VncEvent, X11Event};

/// What a server event means for the window.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Show(Update),
    Nothing,
    /// The session failed.
    Failed(String),
}

/// The screen size the window was last told, so a same-size layout change sends nothing.
pub type Screen = (u16, u16);

/// Translates a server event; `screen` follows size changes.
pub fn from_server(event: VncEvent, screen: &mut Screen) -> Outcome {
    match event {
        VncEvent::SetResolution(size) => resized(screen, (size.width, size.height)),
        VncEvent::DesktopUpdate(update) => match update.layout {
            Some(layout) => resized(screen, (layout.width, layout.height)),
            None => Outcome::Nothing,
        },
        VncEvent::RawImage(rect, data) => Outcome::Show(Update::Pixels { rect: ours(rect), data }),
        VncEvent::JpegImage(rect, data) => Outcome::Show(Update::Jpeg { rect: ours(rect), data }),
        VncEvent::Copy(to, from) => Outcome::Show(Update::Copy { to: ours(to), from: ours(from) }),
        other => from_server_rest(other),
    }
}

fn from_server_rest(event: VncEvent) -> Outcome {
    match event {
        VncEvent::SetCursor(rect, data) => Outcome::Show(Update::Cursor { rect: ours(rect), data }),
        VncEvent::Bell => Outcome::Show(Update::Bell),
        VncEvent::Text(text) => Outcome::Show(Update::Clipboard(text)),
        VncEvent::Error(message) => Outcome::Failed(message),
        _ => Outcome::Nothing,
    }
}

fn resized(screen: &mut Screen, size: Screen) -> Outcome {
    if *screen == size {
        return Outcome::Nothing;
    }
    *screen = size;
    Outcome::Show(Update::Size { width: size.0, height: size.1 })
}

fn ours(rect: vnc::Rect) -> Rect {
    Rect { x: rect.x, y: rect.y, width: rect.width, height: rect.height }
}

/// The message for the server; keys and pointer are dropped when only watching.
pub fn to_server(input: Input, view_only: bool) -> Option<X11Event> {
    match input {
        Input::Clipboard(text) => Some(X11Event::CopyText(text)),
        _ if view_only => None,
        Input::Key { keysym, down, .. } => Some(X11Event::KeyEvent((keysym, down).into())),
        Input::Pointer { x, y, buttons } => Some(X11Event::PointerEvent((x, y, buttons).into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: u16, width: u16) -> vnc::Rect {
        vnc::Rect { x, y: 0, width, height: 1 }
    }

    #[test]
    fn sizes_are_sent_only_when_they_change() {
        let mut screen = (0, 0);
        let first = from_server(VncEvent::SetResolution((800, 600).into()), &mut screen);
        assert_eq!(first, Outcome::Show(Update::Size { width: 800, height: 600 }));
        let again = from_server(VncEvent::SetResolution((800, 600).into()), &mut screen);
        assert_eq!((again, screen), (Outcome::Nothing, (800, 600)));
    }

    #[test]
    fn pictures_and_text_pass_through() {
        let mut screen = (4, 1);
        let pixels = from_server(VncEvent::RawImage(rect(1, 1), vec![1, 2, 3, 0]), &mut screen);
        let expected = Rect { x: 1, y: 0, width: 1, height: 1 };
        assert_eq!(pixels, Outcome::Show(Update::Pixels { rect: expected, data: vec![1, 2, 3, 0] }));
        let copy = from_server(VncEvent::Copy(rect(2, 2), rect(0, 2)), &mut screen);
        assert!(matches!(copy, Outcome::Show(Update::Copy { .. })));
        let text = from_server(VncEvent::Text("hi".into()), &mut screen);
        assert_eq!(text, Outcome::Show(Update::Clipboard("hi".into())));
        let failed = from_server(VncEvent::Error("gone".into()), &mut screen);
        assert_eq!(failed, Outcome::Failed("gone".into()));
    }

    #[test]
    fn watching_only_sends_no_keys_or_pointer() {
        let key = Input::Key { code: 38, keysym: 0x61, down: true };
        assert!(matches!(to_server(key.clone(), false), Some(X11Event::KeyEvent(_))));
        assert!(to_server(key, true).is_none());
        assert!(to_server(Input::Pointer { x: 1, y: 2, buttons: 1 }, true).is_none());
        assert!(matches!(to_server(Input::Clipboard("x".into()), true), Some(X11Event::CopyText(_))));
    }
}
