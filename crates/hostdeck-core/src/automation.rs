//! What the user sets up to automate terminals: expect rules, keyword highlights, macros and
//! clusters. Only the data and its plain checks; `hostdeck-automation` runs them.

use serde::{Deserialize, Serialize};

/// Watch a terminal's output for `pattern` (a regular expression) and type `send` when it
/// shows. Rules wait in turn, each for its own text, unless they `repeat`, which keeps them
/// waiting for every time it shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExpectRule {
    pub pattern: String,
    pub send: String,
    /// Press Enter after `send`.
    #[serde(skip_serializing_if = "is_true")]
    pub enter: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
}

impl Default for ExpectRule {
    fn default() -> Self {
        ExpectRule { pattern: String::new(), send: String::new(), enter: true, repeat: false }
    }
}

impl ExpectRule {
    /// What to type when the rule fires.
    pub fn keys(&self, send: &str) -> String {
        if self.enter { format!("{send}\r") } else { send.to_string() }
    }
}

fn is_true(value: &bool) -> bool {
    *value
}

/// A colour for highlighted words, as terminals name them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Colour {
    #[default]
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

impl Colour {
    pub const ALL: [Colour; 6] =
        [Colour::Red, Colour::Green, Colour::Yellow, Colour::Blue, Colour::Magenta, Colour::Cyan];

    pub fn label(self) -> &'static str {
        ["Red", "Green", "Yellow", "Blue", "Magenta", "Cyan"][self.index()]
    }

    /// Its place in [`Colour::ALL`], which is also its ANSI colour number less one.
    pub fn index(self) -> usize {
        Colour::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// Words in a terminal's output shown in a colour, such as `error` in red.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HighlightRule {
    /// A regular expression.
    pub pattern: String,
    pub colour: Colour,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// Match capitals and small letters alike.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ignore_case: bool,
}

/// Keys recorded once and typed again on request, with a pause after each Enter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Macro {
    pub id: String,
    pub name: String,
    /// What is typed, control keys included (Enter is `\r`).
    pub keys: String,
    /// Milliseconds to wait after each Enter, so slow devices keep up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause_ms: Option<u32>,
}

/// The pause after each Enter when a macro sets none.
pub const DEFAULT_PAUSE_MS: u32 = 300;

impl Macro {
    /// Its keys in the pieces typed one at a time: each ends at an Enter.
    pub fn pieces(&self) -> Vec<String> {
        self.keys.split_inclusive('\r').map(str::to_string).collect()
    }

    pub fn pause_ms(&self) -> u32 {
        self.pause_ms.unwrap_or(DEFAULT_PAUSE_MS)
    }
}

/// Connections opened together in one tab, where what is typed goes to every one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cluster {
    pub id: String,
    pub name: String,
    /// The connections' ids, in the order the panes open.
    pub connections: Vec<String>,
}

/// Seconds without output before the keep-alive text is typed, when a connection doesn't say.
pub const DEFAULT_KEEP_ALIVE: u32 = 60;
/// The shortest wait, so a slip can't flood the server.
pub const MIN_KEEP_ALIVE: u32 = 5;

/// The keep-alive keys (`text` in caret notation) and the seconds of quiet before each; none
/// without text, or with 0 seconds.
pub fn keep_alive(text: Option<&str>, seconds: Option<u32>) -> Option<(String, u32)> {
    let keys = from_caret(text.filter(|t| !t.is_empty())?);
    match seconds.unwrap_or(DEFAULT_KEEP_ALIVE) {
        0 => None,
        seconds => Some((keys, seconds.max(MIN_KEEP_ALIVE))),
    }
}

/// Control keys as people write them: `^C` for Ctrl+C, `^[` for Escape, `^?` for Backspace,
/// `^^` for a caret; Enter is a new line.
pub fn to_caret(keys: &str) -> String {
    keys.chars().map(caret_of).collect()
}

fn caret_of(c: char) -> String {
    match c {
        '\r' => "\n".into(),
        '^' => "^^".into(),
        '\u{7f}' => "^?".into(),
        c if (c as u32) < 0x20 => format!("^{}", char::from(c as u8 + 0x40)),
        c => c.to_string(),
    }
}

/// The keys [`to_caret`] wrote down. A caret before anything else stays a caret.
pub fn from_caret(text: &str) -> String {
    let mut keys = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('\n', _) => keys.push('\r'),
            ('^', Some(next)) if let Some(key) = control(next) => {
                keys.push(key);
                chars.next();
            }
            (c, _) => keys.push(c),
        }
    }
    keys
}

fn control(c: char) -> Option<char> {
    match c {
        '^' => Some('^'),
        '?' => Some('\u{7f}'),
        '@'..='_' => Some(char::from(c as u8 - 0x40)),
        'a'..='z' => Some(char::from(c as u8 - 0x60)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_press_enter_unless_told_not_to() {
        let rule = ExpectRule { send: "yes".into(), ..ExpectRule::default() };
        assert_eq!(rule.keys("yes"), "yes\r");
        assert_eq!(ExpectRule { enter: false, ..rule }.keys("y"), "y");
    }

    #[test]
    fn macros_type_up_to_each_enter() {
        let m = Macro { keys: "ls\rcd /tmp\rpwd".into(), ..Macro::default() };
        assert_eq!(m.pieces(), ["ls\r", "cd /tmp\r", "pwd"]);
        assert_eq!(m.pause_ms(), DEFAULT_PAUSE_MS);
    }

    #[test]
    fn control_keys_are_written_with_carets_both_ways() {
        let keys = "top\r\u{3}q^\u{1b}[A\u{7f}";
        let text = to_caret(keys);
        assert_eq!(text, "top\n^Cq^^^[[A^?");
        assert_eq!(from_caret(&text), keys);
        assert_eq!(from_caret("^c and ^ alone"), "\u{3} and ^ alone");
    }

    #[test]
    fn keep_alive_needs_text_and_waits_at_least_a_little() {
        assert_eq!(keep_alive(Some("^@"), None), Some(("\0".into(), DEFAULT_KEEP_ALIVE)));
        assert_eq!(keep_alive(Some(" ^?"), Some(1)), Some((" \u{7f}".into(), MIN_KEEP_ALIVE)));
        assert_eq!(keep_alive(Some("x"), Some(0)), None);
        assert_eq!(keep_alive(Some(""), Some(30)), None);
        assert_eq!(keep_alive(None, Some(30)), None);
    }

    #[test]
    fn colours_have_labels_in_ansi_order() {
        assert_eq!(Colour::Blue.label(), "Blue");
        assert_eq!(Colour::Blue.index(), 3);
    }
}
