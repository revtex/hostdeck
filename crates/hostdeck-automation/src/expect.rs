//! Expect rules at work: the text a session shows is matched against the rules, and the
//! replies to type come back. Rules that don't repeat wait in turn; repeating ones always wait.

use hostdeck_core::automation::ExpectRule;
use regex::Regex;

/// How much recent text is kept for matching.
const KEPT: usize = 4096;

struct Armed {
    pattern: Regex,
    keys: String,
    repeat: bool,
}

pub struct Expecter {
    rules: Vec<Armed>,
    /// The rule that waits its turn: the first one-off rule not yet matched.
    turn: usize,
    /// Text shown since the last match.
    seen: String,
}

/// A compiled regular expression, or why it isn't one.
pub fn pattern(text: &str, ignore_case: bool) -> Result<Regex, String> {
    regex::RegexBuilder::new(text).case_insensitive(ignore_case).size_limit(1 << 20).build().map_err(|e| {
        format!("\u{201c}{text}\u{201d} isn\u{2019}t a pattern Hostdeck can use: {}", reason(&e))
    })
}

/// The regex crate's reason, without the drawing of where it is: its last line, less `error: `.
fn reason(error: &regex::Error) -> String {
    let text = error.to_string();
    let last = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default();
    last.trim().trim_start_matches("error: ").to_string()
}

impl Expecter {
    /// The rules ready to run, their replies already filled in; or the first bad pattern.
    pub fn new(rules: &[ExpectRule]) -> Result<Expecter, String> {
        let armed = rules.iter().filter(|r| !r.pattern.is_empty()).map(arm).collect::<Result<Vec<_>, _>>()?;
        let mut expecter = Expecter { rules: armed, turn: 0, seen: String::new() };
        expecter.skip_to_one_off(0);
        Ok(expecter)
    }

    /// Takes in what the session showed; gives the replies to type, in order.
    pub fn feed(&mut self, text: &str) -> Vec<String> {
        self.seen.push_str(text);
        self.trim();
        let mut replies = Vec::new();
        while let Some((index, end)) = self.first_match() {
            replies.push(self.rules[index].keys.clone());
            self.seen.drain(..end);
            if index == self.turn {
                self.skip_to_one_off(index + 1);
            }
        }
        replies
    }

    /// The rule whose text shows first, of those waiting, and where its match ends.
    fn first_match(&self) -> Option<(usize, usize)> {
        let waiting = self.rules.iter().enumerate().filter(|(i, rule)| rule.repeat || *i == self.turn);
        waiting
            .filter_map(|(i, rule)| rule.pattern.find(&self.seen).map(|m| (i, m.end())))
            .min_by_key(|(_, end)| *end)
    }

    fn skip_to_one_off(&mut self, from: usize) {
        self.turn = (from..self.rules.len()).find(|i| !self.rules[*i].repeat).unwrap_or(usize::MAX);
    }

    fn trim(&mut self) {
        if self.seen.len() > KEPT {
            let cut = (self.seen.len() - KEPT..self.seen.len()).find(|i| self.seen.is_char_boundary(*i));
            self.seen.drain(..cut.unwrap_or(0));
        }
    }
}

fn arm(rule: &ExpectRule) -> Result<Armed, String> {
    Ok(Armed { pattern: pattern(&rule.pattern, false)?, keys: rule.keys(&rule.send), repeat: rule.repeat })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(pattern: &str, send: &str, repeat: bool) -> ExpectRule {
        ExpectRule { pattern: pattern.into(), send: send.into(), repeat, ..ExpectRule::default() }
    }

    #[test]
    fn one_off_rules_fire_in_turn() {
        let mut e =
            Expecter::new(&[rule("login: $", "admin", false), rule("(?i)password:", "pw", false)]).unwrap();
        assert!(e.feed("Password: ").is_empty(), "the login comes first");
        assert_eq!(e.feed("\r\nlogin: "), ["admin\r"]);
        assert_eq!(e.feed("Pass"), Vec::<String>::new());
        assert_eq!(e.feed("word: "), ["pw\r"]);
        assert!(e.feed("login: Password:").is_empty(), "each fires once");
    }

    #[test]
    fn repeating_rules_fire_each_time() {
        let enter = ExpectRule { enter: false, ..rule("--More--", " ", true) };
        let mut e = Expecter::new(&[enter, rule(r"#\s*$", "exit", false)]).unwrap();
        assert_eq!(e.feed("a\r\n--More--b\r\n--More--"), [" ", " "]);
        assert_eq!(e.feed("router# "), ["exit\r"]);
        assert_eq!(e.feed("--More--"), [" "]);
    }

    #[test]
    fn bad_patterns_are_reported_and_empty_ones_skipped() {
        let problem = Expecter::new(&[rule("(", "x", false)]).err().unwrap();
        assert!(problem.ends_with("use: unclosed group") && !problem.contains('\n'), "{problem}");
        let mut e = Expecter::new(&[rule("", "x", false), rule("ok", "y", false)]).unwrap();
        assert_eq!(e.feed("ok"), ["y\r"]);
    }

    #[test]
    fn old_text_is_let_go() {
        let mut e = Expecter::new(&[rule("^start", "x", false)]).unwrap();
        e.feed(&"\u{e9}".repeat(3000));
        assert!(e.seen.len() <= KEPT);
    }
}
