//! Text the user looks for in a terminal: what they typed in the find bar, as a pattern, and
//! web links in the output. The patterns are for PCRE2, VTE's regex engine, written in the part
//! of its syntax the `regex` crate shares, so they are tested here.

/// Web addresses (http, https, ftp) in terminal output, without the punctuation that usually
/// follows one in a sentence.
pub const LINK_PATTERN: &str = r#"\b(?:https?|ftp)://[^\s<>"'`]*[^\s<>"'`.,;:!?)\]}]"#;

/// What the user typed, matched as plain text.
pub fn literal(text: &str) -> String {
    regex::escape(text)
}

/// Smart case: text without capital letters matches either case.
pub fn ignores_case(text: &str) -> bool {
    !text.chars().any(char::is_uppercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Option<String> {
        let re = regex::Regex::new(LINK_PATTERN).unwrap();
        re.find(text).map(|m| m.as_str().to_string())
    }

    #[test]
    fn links_leave_out_trailing_punctuation() {
        assert_eq!(link("see https://example.com/a?b=1."), Some("https://example.com/a?b=1".into()));
        assert_eq!(link("(http://x.org/path/)"), Some("http://x.org/path/".into()));
        assert_eq!(link("<ftp://mirror.example/pub>"), Some("ftp://mirror.example/pub".into()));
        assert_eq!(link("'https://a.b/c', next"), Some("https://a.b/c".into()));
        assert_eq!(link("http://"), None);
        assert_eq!(link("mailto:me@example.com notahttp://x"), None);
    }

    #[test]
    fn typed_text_is_literal() {
        let re = regex::Regex::new(&literal("a.b (c)*")).unwrap();
        assert!(re.is_match("x a.b (c)* y"));
        assert!(!re.is_match("axb (c)"));
    }

    #[test]
    fn smart_case() {
        assert!(ignores_case("error: 404"));
        assert!(!ignores_case("Error"));
    }
}
