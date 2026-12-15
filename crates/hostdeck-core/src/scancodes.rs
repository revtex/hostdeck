//! Keyboard scancodes for RDP, which sends keys as PC (set 1) scancodes rather than symbols:
//! the remote side applies its own keyboard layout. GDK gives XKB key codes, which are Linux
//! input codes plus 8; for the main block of keys the input code is the scancode itself.

/// The offset of XKB key codes from Linux input codes.
const XKB_OFFSET: u32 = 8;

/// The prefix that marks an extended (two-byte, `E0`) scancode.
pub const EXTENDED: u16 = 0xE000;

/// Linux input codes outside the main block, with their scancodes.
const OTHERS: [(u32, u16); 30] = [
    (89, 0x73),             // KEY_RO
    (92, 0x79),             // KEY_HENKAN
    (93, 0x70),             // KEY_KATAKANAHIRAGANA
    (94, 0x7B),             // KEY_MUHENKAN
    (96, EXTENDED | 0x1C),  // keypad Enter
    (97, EXTENDED | 0x1D),  // right Control
    (98, EXTENDED | 0x35),  // keypad /
    (99, EXTENDED | 0x37),  // Print Screen
    (100, EXTENDED | 0x38), // right Alt (AltGr)
    (102, EXTENDED | 0x47), // Home
    (103, EXTENDED | 0x48), // Up
    (104, EXTENDED | 0x49), // Page Up
    (105, EXTENDED | 0x4B), // Left
    (106, EXTENDED | 0x4D), // Right
    (107, EXTENDED | 0x4F), // End
    (108, EXTENDED | 0x50), // Down
    (109, EXTENDED | 0x51), // Page Down
    (110, EXTENDED | 0x52), // Insert
    (111, EXTENDED | 0x53), // Delete
    (113, EXTENDED | 0x20), // Mute
    (114, EXTENDED | 0x2E), // Volume Down
    (115, EXTENDED | 0x30), // Volume Up
    (117, 0x59),            // keypad =
    (121, 0x7E),            // keypad , (Brazilian)
    (122, 0x72),            // Hangul
    (123, 0x71),            // Hanja
    (124, 0x7D),            // Yen
    (125, EXTENDED | 0x5B), // left Super
    (126, EXTENDED | 0x5C), // right Super
    (127, EXTENDED | 0x5D), // Menu
];

/// The scancode for an XKB key code, `EXTENDED` set for two-byte ones; `None` for keys RDP
/// has no scancode for.
pub fn scancode(xkb_code: u32) -> Option<u16> {
    let input = xkb_code.checked_sub(XKB_OFFSET)?;
    match input {
        1..=88 => u16::try_from(input).ok(),
        _ => OTHERS.iter().find(|(code, _)| *code == input).map(|(_, scancode)| *scancode),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_block_keys_are_their_input_codes() {
        assert_eq!(scancode(9), Some(0x01)); // Escape
        assert_eq!(scancode(38), Some(0x1E)); // A
        assert_eq!(scancode(37), Some(0x1D)); // left Control
        assert_eq!(scancode(96), Some(0x58)); // F12
    }

    #[test]
    fn extended_and_missing_keys() {
        assert_eq!(scancode(119), Some(0xE053)); // Delete
        assert_eq!(scancode(108), Some(0xE038)); // AltGr
        assert_eq!(scancode(133), Some(0xE05B)); // Super
        assert_eq!(scancode(127), None); // Pause has no plain scancode
        assert_eq!(scancode(3), None);
    }
}
