//! Splits a terminal's output into text and escape sequences (colours, cursor moves, titles),
//! across the chunks it arrives in. An escape sequence cut off at the end of a chunk is held
//! until the rest comes.

/// A piece of output.
#[derive(Debug, PartialEq, Eq)]
pub enum Piece {
    /// Text and plain control characters (new lines, tabs, backspace, bell).
    Text(Vec<u8>),
    /// One whole escape sequence.
    Escape(Vec<u8>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Ground,
    /// After ESC.
    Escape,
    /// In `ESC [ …`, which ends at a byte from `@` to `~`.
    Csi,
    /// In a string (`ESC ]`, `ESC P`, …), which ends at BEL or `ESC \`.
    Text,
    /// After ESC inside a string.
    TextEscape,
    /// After `ESC (` and friends, which take one more byte.
    Charset,
}

const ESC: u8 = 0x1b;

#[derive(Default)]
pub struct Scanner {
    state: State,
    /// The escape sequence being read.
    escape: Vec<u8>,
}

impl Scanner {
    /// The pieces in `bytes`, after what earlier chunks left unfinished.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut text = Vec::new();
        for &byte in bytes {
            if self.state == State::Ground && byte != ESC {
                text.push(byte);
                continue;
            }
            if !text.is_empty() {
                pieces.push(Piece::Text(std::mem::take(&mut text)));
            }
            self.escape.push(byte);
            self.state = self.next(byte);
            if self.state == State::Ground {
                pieces.push(Piece::Escape(std::mem::take(&mut self.escape)));
            }
        }
        if !text.is_empty() {
            pieces.push(Piece::Text(text));
        }
        pieces
    }

    fn next(&self, byte: u8) -> State {
        match self.state {
            State::Ground => State::Escape,
            State::Escape => after_escape(byte),
            State::Csi => in_csi(byte),
            State::Text => in_text(byte),
            State::TextEscape if byte == b'\\' => State::Ground,
            State::TextEscape => State::Text,
            State::Charset => State::Ground,
        }
    }
}

fn in_csi(byte: u8) -> State {
    if (0x40..=0x7e).contains(&byte) { State::Ground } else { State::Csi }
}

fn in_text(byte: u8) -> State {
    match byte {
        0x07 => State::Ground,
        ESC => State::TextEscape,
        _ => State::Text,
    }
}

fn after_escape(byte: u8) -> State {
    match byte {
        b'[' => State::Csi,
        b']' | b'P' | b'X' | b'^' | b'_' => State::Text,
        b'(' | b')' | b'*' | b'+' | b'#' | b'%' => State::Charset,
        _ => State::Ground,
    }
}

/// Whether an escape sequence sets colours or styles (`ESC [ … m`), and if so whether it
/// resets them all.
pub fn style(escape: &[u8]) -> Option<bool> {
    let params = escape.strip_prefix(b"\x1b[")?.strip_suffix(b"m")?;
    params
        .iter()
        .all(|b| b.is_ascii_digit() || *b == b';' || *b == b':')
        .then(|| params.is_empty() || params.split(|b| *b == b';').all(|p| p.iter().all(|d| *d == b'0')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Piece {
        Piece::Text(s.as_bytes().to_vec())
    }

    fn escape(s: &str) -> Piece {
        Piece::Escape(s.as_bytes().to_vec())
    }

    #[test]
    fn text_and_escapes_are_split() {
        let mut scanner = Scanner::default();
        let pieces = scanner.feed(b"a\x1b[1;31mred\x1b]0;title\x07\x1b(Bz\r\n");
        assert_eq!(
            pieces,
            [
                text("a"),
                escape("\x1b[1;31m"),
                text("red"),
                escape("\x1b]0;title\x07"),
                escape("\x1b(B"),
                text("z\r\n")
            ]
        );
    }

    #[test]
    fn an_escape_cut_off_waits_for_the_rest() {
        let mut scanner = Scanner::default();
        assert_eq!(scanner.feed(b"ok\x1b[3"), [text("ok")]);
        assert_eq!(scanner.feed(b"2mgo\x1bP1$r\x1b"), [escape("\x1b[32m"), text("go")]);
        assert_eq!(scanner.feed(b"\\!"), [escape("\x1bP1$r\x1b\\"), text("!")]);
    }

    #[test]
    fn styles_and_resets_are_told_apart() {
        assert_eq!(style(b"\x1b[0m"), Some(true));
        assert_eq!(style(b"\x1b[m"), Some(true));
        assert_eq!(style(b"\x1b[1;32m"), Some(false));
        assert_eq!(style(b"\x1b[2J"), None);
        assert_eq!(style(b"\x1b[?25m"), None);
    }
}
