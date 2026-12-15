//! Keyword highlighting: words in a session's output that match a rule are wrapped in its
//! colour, and the colours the program had set come back after each one. Words cut in two by
//! the chunks output arrives in, or by cursor moves, stay as they are.

use hostdeck_core::automation::HighlightRule;
use regex::bytes::Regex;

use crate::scan::{self, Piece, Scanner};

/// The most kept of the styles the program set, so they can be put back.
const STYLE_LIMIT: usize = 256;

struct Rule {
    pattern: Regex,
    /// The escape sequence that turns the colour on.
    on: Vec<u8>,
}

pub struct Highlighter {
    rules: Vec<Rule>,
    scanner: Scanner,
    /// The style escapes the program sent since its last reset.
    style: Vec<u8>,
}

impl Highlighter {
    /// The rules ready to run, or the first bad pattern.
    pub fn new(rules: &[HighlightRule]) -> Result<Highlighter, String> {
        let rules = rules.iter().filter(|r| !r.pattern.is_empty()).map(compile).collect::<Result<_, _>>()?;
        Ok(Highlighter { rules, scanner: Scanner::default(), style: Vec::new() })
    }

    /// Whether there is anything to highlight.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The output with matching words in colour.
    pub fn apply(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        for piece in self.scanner.feed(bytes) {
            match piece {
                Piece::Text(text) => self.colour(&text, &mut out),
                Piece::Escape(escape) => {
                    self.note_style(&escape);
                    out.extend(escape);
                }
            }
        }
        out
    }

    fn note_style(&mut self, escape: &[u8]) {
        match scan::style(escape) {
            Some(true) => self.style.clear(),
            Some(false) if self.style.len() + escape.len() <= STYLE_LIMIT => self.style.extend(escape),
            Some(false) => self.style = escape.to_vec(),
            None => {}
        }
    }

    fn colour(&self, text: &[u8], out: &mut Vec<u8>) {
        let mut at = 0;
        while let Some((start, end, rule)) = self.next_match(text, at) {
            out.extend(&text[at..start]);
            out.extend(&rule.on);
            out.extend(&text[start..end]);
            out.extend(b"\x1b[0m");
            out.extend(&self.style);
            at = end;
        }
        out.extend(&text[at..]);
    }

    /// The first match from `at` on, of any rule; the first rule wins a tie.
    fn next_match(&self, text: &[u8], at: usize) -> Option<(usize, usize, &Rule)> {
        let found = self.rules.iter().filter_map(|rule| {
            let m = rule.pattern.find_at(text, at).filter(|m| !m.is_empty())?;
            Some((m.start(), m.end(), rule))
        });
        found.min_by_key(|(start, _, _)| *start)
    }
}

fn compile(rule: &HighlightRule) -> Result<Rule, String> {
    let checked = crate::expect::pattern(&rule.pattern, rule.ignore_case)?;
    let pattern = regex::bytes::RegexBuilder::new(checked.as_str())
        .case_insensitive(rule.ignore_case)
        .size_limit(1 << 20)
        .build()
        .map_err(|e| e.to_string())?;
    let bold = if rule.bold { "1;" } else { "" };
    let on = format!("\x1b[{bold}{}m", 31 + rule.colour.index()).into_bytes();
    Ok(Rule { pattern, on })
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostdeck_core::automation::Colour;

    fn rule(pattern: &str, colour: Colour) -> HighlightRule {
        HighlightRule { pattern: pattern.into(), colour, ..HighlightRule::default() }
    }

    #[test]
    fn words_are_coloured_and_the_style_comes_back() {
        let mut h = Highlighter::new(&[rule("error", Colour::Red), rule("ok", Colour::Green)]).unwrap();
        let out = h.apply(b"\x1b[1mboot ok, error\x1b[0m!");
        assert_eq!(
            out,
            b"\x1b[1mboot \x1b[32mok\x1b[0m\x1b[1m, \x1b[31merror\x1b[0m\x1b[1m\x1b[0m!".to_vec()
        );
        assert_eq!(h.apply(b"error"), b"\x1b[31merror\x1b[0m".to_vec());
    }

    #[test]
    fn case_and_bold_are_followed() {
        let loud = HighlightRule { bold: true, ignore_case: true, ..rule("fail", Colour::Yellow) };
        let mut h = Highlighter::new(&[loud]).unwrap();
        assert_eq!(h.apply(b"FAIL"), b"\x1b[1;33mFAIL\x1b[0m".to_vec());
        assert!(Highlighter::new(&[rule("[", Colour::Red)]).is_err());
        assert!(Highlighter::new(&[rule("", Colour::Red)]).unwrap().is_empty());
    }

    #[test]
    fn escapes_are_never_touched() {
        let mut h = Highlighter::new(&[rule("31", Colour::Blue)]).unwrap();
        assert_eq!(h.apply(b"\x1b[31m"), b"\x1b[31m".to_vec());
    }
}
