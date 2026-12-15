//! The text a terminal's output shows, without escape sequences or odd control characters,
//! decoded as UTF-8 across chunks.

use crate::scan::{Piece, Scanner};

#[derive(Default)]
pub struct Visible {
    scanner: Scanner,
    /// The start of a character cut off at the end of the last chunk.
    partial: Vec<u8>,
}

impl Visible {
    /// The text in `bytes`: letters, new lines, carriage returns, tabs and backspaces.
    pub fn feed(&mut self, bytes: &[u8]) -> String {
        let mut kept = std::mem::take(&mut self.partial);
        for piece in self.scanner.feed(bytes) {
            if let Piece::Text(text) = piece {
                kept.extend(text.into_iter().filter(|b| shown(*b)));
            }
        }
        self.decode(kept)
    }

    fn decode(&mut self, mut bytes: Vec<u8>) -> String {
        let cut = match std::str::from_utf8(&bytes) {
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            _ => bytes.len(),
        };
        self.partial = bytes.split_off(cut);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

fn shown(byte: u8) -> bool {
    byte >= 0x20 && byte != 0x7f || matches!(byte, b'\n' | b'\r' | b'\t' | 0x08)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_text_is_kept() {
        let mut visible = Visible::default();
        assert_eq!(visible.feed(b"\x1b[1mPass\x07word:\x1b[0m \r\n"), "Password: \r\n");
    }

    #[test]
    fn characters_cut_in_two_come_whole() {
        let mut visible = Visible::default();
        let bytes = "caf\u{e9}!".as_bytes();
        assert_eq!(visible.feed(&bytes[..4]), "caf");
        assert_eq!(visible.feed(&bytes[4..]), "\u{e9}!");
        assert_eq!(visible.feed(b"\xff."), "\u{fffd}.");
    }
}
