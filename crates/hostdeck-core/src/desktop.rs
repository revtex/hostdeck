//! Showing a remote desktop in a tab: where its picture goes (scaled to fit, or at its own
//! size, centred either way), which remote pixel a pointer position is over, the pointer
//! button bits remote desktops use, and the keys held down.

/// Where the remote screen is drawn in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub scale: f64,
    pub left: f64,
    pub top: f64,
}

/// Places a `screen`-sized picture in an `area`-sized view: scaled to fit (keeping its shape)
/// when `fit`, otherwise at its own size; centred when there is room.
pub fn place(area: (f64, f64), screen: (u16, u16), fit: bool) -> Placement {
    let (width, height) = (f64::from(screen.0.max(1)), f64::from(screen.1.max(1)));
    let scale = if fit { (area.0 / width).min(area.1 / height).max(f64::MIN_POSITIVE) } else { 1.0 };
    Placement {
        scale,
        left: ((area.0 - width * scale) / 2.0).max(0.0),
        top: ((area.1 - height * scale) / 2.0).max(0.0),
    }
}

/// The remote pixel under `point` (view coordinates), kept on the screen.
pub fn to_remote(placement: Placement, screen: (u16, u16), point: (f64, f64)) -> (u16, u16) {
    let axis = |at: f64, offset: f64, size: u16| {
        let pixel = ((at - offset) / placement.scale).floor();
        pixel.clamp(0.0, f64::from(size.saturating_sub(1))) as u16
    };
    (axis(point.0, placement.left, screen.0), axis(point.1, placement.top, screen.1))
}

/// The bit for a pointer button (1 left, 2 middle, 3 right); other buttons have none.
pub fn button_bit(button: u32) -> u8 {
    match button {
        1 => 1,
        2 => 2,
        3 => 4,
        _ => 0,
    }
}

/// The wheel button bits for a scroll: up, down, left, right, by the sign of each axis.
pub fn wheel_bits((dx, dy): (f64, f64)) -> Vec<u8> {
    let mut bits = Vec::new();
    if dy < 0.0 {
        bits.push(8);
    } else if dy > 0.0 {
        bits.push(16);
    }
    if dx < 0.0 {
        bits.push(32);
    } else if dx > 0.0 {
        bits.push(64);
    }
    bits
}

/// Left Control, left Alt and Delete as (XKB key code, keysym), pressed in that order and let
/// go in reverse.
pub const CTRL_ALT_DEL: [(u32, u32); 3] = [(37, 0xffe3), (64, 0xffe9), (119, 0xffff)];

/// Keys held down: each hardware key code with the keysym it went down as. A key is let go as
/// what it was pressed as, even if Shift changed in between, so no key sticks on the remote side.
#[derive(Debug, Default)]
pub struct HeldKeys(Vec<(u32, u32)>);

impl HeldKeys {
    /// Notes a key going down (again, when it repeats).
    pub fn press(&mut self, (code, keysym): (u32, u32)) {
        if !self.0.iter().any(|(held, _)| *held == code) {
            self.0.push((code, keysym));
        }
    }

    /// The key code and keysym to let go for a key coming up.
    pub fn release(&mut self, (code, keysym): (u32, u32)) -> (u32, u32) {
        match self.0.iter().position(|(held, _)| *held == code) {
            Some(index) => self.0.remove(index),
            None => (code, keysym),
        }
    }

    /// Every held key, last pressed first, for letting all go (the view lost focus).
    pub fn release_all(&mut self) -> Vec<(u32, u32)> {
        self.0.drain(..).rev().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitting_keeps_the_shape_and_centres() {
        let placed = place((800.0, 800.0), (1600, 800), true);
        assert_eq!(placed, Placement { scale: 0.5, left: 0.0, top: 200.0 });
        let actual = place((800.0, 800.0), (400, 200), false);
        assert_eq!(actual, Placement { scale: 1.0, left: 200.0, top: 300.0 });
        assert_eq!(place((100.0, 100.0), (400, 400), false).left, 0.0);
    }

    #[test]
    fn pointer_positions_map_to_remote_pixels() {
        let placed = place((800.0, 800.0), (1600, 800), true);
        assert_eq!(to_remote(placed, (1600, 800), (400.0, 400.0)), (800, 400));
        assert_eq!(to_remote(placed, (1600, 800), (-5.0, 10.0)), (0, 0));
        assert_eq!(to_remote(placed, (1600, 800), (900.0, 900.0)), (1599, 799));
    }

    #[test]
    fn keys_are_let_go_as_they_were_pressed() {
        let mut held = HeldKeys::default();
        held.press((38, 0x41));
        held.press((38, 0x41));
        held.press((50, 0xffe1));
        assert_eq!(held.release((38, 0x61)), (38, 0x41));
        assert_eq!(held.release((38, 0x61)), (38, 0x61));
        held.press((64, 0xffe9));
        assert_eq!(held.release_all(), vec![(64, 0xffe9), (50, 0xffe1)]);
        assert!(held.release_all().is_empty());
    }

    #[test]
    fn buttons_and_wheels_have_their_bits() {
        assert_eq!((button_bit(1), button_bit(3), button_bit(8)), (1, 4, 0));
        assert_eq!(wheel_bits((0.0, -1.0)), vec![8]);
        assert_eq!(wheel_bits((2.0, 1.0)), vec![16, 64]);
        assert!(wheel_bits((0.0, 0.0)).is_empty());
    }
}
