//! Between IronRDP and the window: changed parts of the screen and the pointer's picture out;
//! keys (as scancodes), pointer moves, buttons and the wheel in. No I/O, so it is tested
//! without a server.

use hostdeck_core::scancodes;
use hostdeck_session::desktop::{BYTES_PER_PIXEL, Input, Rect, Update};
use ironrdp::graphics::pointer::DecodedPointer;
use ironrdp::input::{MouseButton, MousePosition, Operation, Scancode, WheelRotations};
use ironrdp::pdu::geometry::InclusiveRectangle;
use ironrdp::session::image::DecodedImage;

/// The window's button bits and the buttons they are.
const BUTTONS: [(u8, MouseButton); 3] =
    [(1, MouseButton::Left), (2, MouseButton::Middle), (4, MouseButton::Right)];

/// The window's wheel bits: a step up, down, left or right, as RDP wheel turns.
const WHEELS: [(u8, bool, i16); 4] = [(8, true, 120), (16, true, -120), (32, false, -120), (64, false, 120)];

/// The pixels of a changed area of `image` (which holds blue, green, red, unused, like the
/// window's framebuffer), clipped to the screen.
pub fn pixels(image: &DecodedImage, area: &InclusiveRectangle) -> Option<Update> {
    let right = area.right.min(image.width().checked_sub(1)?);
    let bottom = area.bottom.min(image.height().checked_sub(1)?);
    if area.left > right || area.top > bottom {
        return None;
    }
    let (left, stride) = (usize::from(area.left) * BYTES_PER_PIXEL, image.stride());
    let row_length = (usize::from(right) + 1) * BYTES_PER_PIXEL - left;
    let rows = usize::from(area.top)..=usize::from(bottom);
    let data = rows.flat_map(|row| &image.data()[row * stride + left..][..row_length]).copied().collect();
    let rect =
        Rect { x: area.left, y: area.top, width: right - area.left + 1, height: bottom - area.top + 1 };
    Some(Update::Pixels { rect, data })
}

/// The pointer's picture (red, green, blue, alpha from IronRDP) as the window takes it: blue,
/// green, red, alpha, with the hot spot in the rectangle's corner.
pub fn pointer(pointer: &DecodedPointer) -> Update {
    let rect =
        Rect { x: pointer.hotspot_x, y: pointer.hotspot_y, width: pointer.width, height: pointer.height };
    let data = pointer.bitmap_data.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]).collect();
    Update::Cursor { rect, data }
}

/// The input operations for the window's input; `held` keeps the pointer buttons between
/// calls, as the window sends which are down rather than what changed.
pub fn operations(input: &Input, held: &mut u8) -> Vec<Operation> {
    match *input {
        Input::Key { code, down, .. } => key(code, down).into_iter().collect(),
        Input::Pointer { x, y, buttons } => pointer_operations((x, y), (buttons, held)),
        Input::Clipboard(_) => Vec::new(),
    }
}

fn key(code: u32, down: bool) -> Option<Operation> {
    let scancode = Scancode::from_u16(scancodes::scancode(code)?);
    Some(if down { Operation::KeyPressed(scancode) } else { Operation::KeyReleased(scancode) })
}

fn pointer_operations((x, y): (u16, u16), (buttons, held): (u8, &mut u8)) -> Vec<Operation> {
    let mut operations = vec![Operation::MouseMove(MousePosition { x, y })];
    let changed = buttons ^ *held;
    for (bit, button) in BUTTONS.into_iter().filter(|(bit, _)| changed & bit != 0) {
        let down = buttons & bit != 0;
        operations.push(if down {
            Operation::MouseButtonPressed(button)
        } else {
            Operation::MouseButtonReleased(button)
        });
    }
    let turned = WHEELS.into_iter().filter(|(bit, _, _)| buttons & bit != 0 && *held & bit == 0);
    operations.extend(turned.map(|(_, is_vertical, rotation_units)| {
        Operation::WheelRotations(WheelRotations { is_vertical, rotation_units })
    }));
    *held = buttons;
    operations
}

#[cfg(test)]
mod tests {
    use super::*;
    use ironrdp::graphics::image_processing::PixelFormat;

    #[test]
    fn changed_areas_are_cut_out_and_clipped() {
        let image = DecodedImage::new(PixelFormat::BgrX32, 4, 2);
        let area = InclusiveRectangle { left: 2, top: 1, right: 9, bottom: 9 };
        let Some(Update::Pixels { rect, data }) = pixels(&image, &area) else { panic!("no pixels") };
        assert_eq!(rect, Rect { x: 2, y: 1, width: 2, height: 1 });
        assert_eq!(data.len(), 8);
        assert!(pixels(&image, &InclusiveRectangle { left: 5, top: 0, right: 6, bottom: 1 }).is_none());
    }

    #[test]
    fn pointers_become_blue_first() {
        let decoded =
            DecodedPointer { width: 1, height: 1, hotspot_x: 0, hotspot_y: 0, bitmap_data: vec![1, 2, 3, 4] };
        let Update::Cursor { data, .. } = pointer(&decoded) else { panic!("no cursor") };
        assert_eq!(data, vec![3, 2, 1, 4]);
    }

    #[test]
    fn keys_go_as_scancodes() {
        let held = &mut 0;
        let press = operations(&Input::Key { code: 38, keysym: 0x61, down: true }, held);
        assert!(matches!(press[..], [Operation::KeyPressed(s)] if s.as_u16() == 0x1E));
        let delete = operations(&Input::Key { code: 119, keysym: 0xffff, down: false }, held);
        assert!(matches!(delete[..], [Operation::KeyReleased(s)] if s.as_u16() == 0xE053));
        assert!(operations(&Input::Key { code: 127, keysym: 0, down: true }, held).is_empty());
    }

    #[test]
    fn buttons_and_wheels_change_with_the_bits() {
        let held = &mut 0;
        assert_eq!(operations(&Input::Pointer { x: 1, y: 2, buttons: 1 }, held).len(), 2);
        let wheel = operations(&Input::Pointer { x: 1, y: 2, buttons: 1 | 16 }, held);
        assert!(matches!(
            wheel[1],
            Operation::WheelRotations(WheelRotations { is_vertical: true, rotation_units: -120 })
        ));
        let released = operations(&Input::Pointer { x: 1, y: 2, buttons: 0 }, held);
        assert!(matches!(released[1], Operation::MouseButtonReleased(MouseButton::Left)));
        assert_eq!((released.len(), *held), (2, 0));
    }
}
