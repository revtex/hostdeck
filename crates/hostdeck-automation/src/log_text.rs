//! Session logs as plain text: escape sequences dropped, a line redrawn after a carriage
//! return (a progress bar) kept only as it ended, backspaces applied, and every known secret
//! replaced by stars.

use crate::visible::Visible;

/// What a secret becomes in the log.
pub const MASK: &str = "********";

/// Secrets shorter than this aren't masked: they would hide ordinary words.
const SHORTEST_SECRET: usize = 4;

#[derive(Default)]
pub struct LogText {
    visible: Visible,
    /// The line being written.
    line: String,
    /// The line was ended by a carriage return; text after it starts the line again.
    returned: bool,
    secrets: Vec<String>,
}

impl LogText {
    /// Adds a secret to hide from now on, such as a password an expect rule types.
    pub fn hide(&mut self, secret: &str) {
        if secret.chars().count() >= SHORTEST_SECRET && !self.secrets.iter().any(|s| s == secret) {
            self.secrets.push(secret.to_string());
        }
    }

    /// The whole lines in `bytes`, each ending in a new line, ready to write.
    pub fn feed(&mut self, bytes: &[u8]) -> String {
        let mut done = String::new();
        for c in self.visible.feed(bytes).chars() {
            self.take(c, &mut done);
        }
        done
    }

    /// What is left of the last line, when the session ends.
    pub fn finish(&mut self) -> String {
        let line = std::mem::take(&mut self.line);
        if line.is_empty() { line } else { self.masked(line) + "\n" }
    }

    fn take(&mut self, c: char, done: &mut String) {
        match c {
            '\n' => {
                self.returned = false;
                let line = std::mem::take(&mut self.line);
                done.push_str(&self.masked(line));
                done.push('\n');
            }
            '\r' => self.returned = true,
            '\u{8}' => {
                self.line.pop();
            }
            c => self.push(c),
        }
    }

    fn push(&mut self, c: char) {
        if std::mem::take(&mut self.returned) {
            self.line.clear();
        }
        self.line.push(c);
    }

    fn masked(&self, line: String) -> String {
        self.secrets.iter().fold(line, |line, secret| line.replace(secret.as_str(), MASK))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_out_whole_and_plain() {
        let mut log = LogText::default();
        assert_eq!(log.feed(b"\x1b[32mhello\x1b[0m\r\nwor"), "hello\n");
        assert_eq!(log.feed(b"ld\r\n"), "world\n");
        assert_eq!(log.feed(b"tail"), "");
        assert_eq!(log.finish(), "tail\n");
        assert_eq!(log.finish(), "");
    }

    #[test]
    fn redrawn_lines_keep_their_last_state_and_backspaces_apply() {
        let mut log = LogText::default();
        assert_eq!(log.feed(b" 10%\r 50%\r100%\r\n"), "100%\n");
        assert_eq!(log.feed(b"lsx\x08 -l\r\n"), "ls -l\n");
    }

    #[test]
    fn secrets_are_masked() {
        let mut log = LogText::default();
        log.hide("hunter22");
        log.hide("ab");
        assert_eq!(log.feed(b"pw is hunter22, ab\n"), "pw is ********, ab\n");
    }
}
