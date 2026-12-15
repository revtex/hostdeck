//! Variables in connection settings, written as Ásbrú writes them: `<V:name>` (the connection's,
//! its folders' or the global variable), `<ENV:NAME>` (this computer's environment),
//! `<ASK:question>` (asked when connecting) and `<HIDDEN:question>` (asked like a password, and
//! hidden in session logs). Other text in angle brackets is left alone.

use std::collections::{BTreeMap, HashMap};

use crate::model::Settings;

/// A question a setting asks when connecting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    /// Typed like a password.
    pub hidden: bool,
}

/// What variables stand for when a connection opens.
pub struct Values<'a> {
    pub variables: &'a BTreeMap<String, String>,
    /// Reads this computer's environment.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// The answers to the questions, by question.
    pub answers: &'a HashMap<String, String>,
}

enum Token<'a> {
    Var(&'a str),
    Env(&'a str),
    Ask(&'a str),
    Hidden(&'a str),
}

const KINDS: [&str; 4] = ["V", "ENV", "ASK", "HIDDEN"];

/// The next variable in `text`: where it starts, its length and what it is.
fn next_token(text: &str) -> Option<(usize, usize, Token<'_>)> {
    let mut from = 0;
    while let Some(start) = text[from..].find('<').map(|i| i + from) {
        if let Some((len, token)) = token_at(&text[start..]) {
            return Some((start, len, token));
        }
        from = start + 1;
    }
    None
}

/// The variable `text` starts with, and its length.
fn token_at(text: &str) -> Option<(usize, Token<'_>)> {
    let end = text.find('>')?;
    let (kind, name) = text[1..end].split_once(':')?;
    if !KINDS.contains(&kind) || name.is_empty() || name.contains('<') {
        return None;
    }
    let token = match kind {
        "V" => Token::Var(name),
        "ENV" => Token::Env(name),
        "ASK" => Token::Ask(name),
        _ => Token::Hidden(name),
    };
    Some((end + 1, token))
}

/// The questions in `text`, in order, each once.
pub fn questions(text: &str, found: &mut Vec<Question>) {
    let mut rest = text;
    while let Some((start, len, token)) = next_token(rest) {
        let question = match token {
            Token::Ask(q) => Some(Question { text: q.into(), hidden: false }),
            Token::Hidden(q) => Some(Question { text: q.into(), hidden: true }),
            _ => None,
        };
        question.filter(|q| !found.iter().any(|f| f.text == q.text)).inspect(|q| found.push(q.clone()));
        rest = &rest[start + len..];
    }
}

/// `text` with every variable replaced, or the first one that has no value.
pub fn expand(text: &str, values: &Values) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some((start, len, token)) = next_token(rest) {
        out.push_str(&rest[..start]);
        out.push_str(&value(&token, values)?);
        rest = &rest[start + len..];
    }
    out.push_str(rest);
    Ok(out)
}

fn value(token: &Token, values: &Values) -> Result<String, String> {
    let found = match token {
        Token::Var(name) => values.variables.get(*name).cloned(),
        Token::Env(name) => (values.env)(name),
        Token::Ask(q) | Token::Hidden(q) => values.answers.get(*q).cloned(),
    };
    found.ok_or_else(|| missing(token))
}

fn missing(token: &Token) -> String {
    match token {
        Token::Var(name) => format!("the variable \u{201c}{name}\u{201d} isn't set"),
        Token::Env(name) => format!("the environment variable \u{201c}{name}\u{201d} isn't set"),
        Token::Ask(q) | Token::Hidden(q) => format!("\u{201c}{q}\u{201d} wasn't answered"),
    }
}

/// The settings that may hold variables.
fn texts(s: &mut Settings) -> [&mut Option<String>; 15] {
    [
        &mut s.host,
        &mut s.user,
        &mut s.identity_file,
        &mut s.jump,
        &mut s.command,
        &mut s.working_dir,
        &mut s.proxy,
        &mut s.namespace,
        &mut s.kube_context,
        &mut s.container,
        &mut s.before_connect,
        &mut s.after_disconnect,
        &mut s.wake_mac,
        &mut s.wake_broadcast,
        &mut s.keep_alive_text,
    ]
}

/// The questions a connection's settings ask, its expect rules' replies included.
pub fn questions_in(settings: &Settings) -> Vec<Question> {
    let mut copy = settings.clone();
    let mut found = Vec::new();
    texts(&mut copy).iter().filter_map(|t| t.as_deref()).for_each(|t| questions(t, &mut found));
    settings.expect.iter().flatten().for_each(|rule| questions(&rule.send, &mut found));
    found
}

/// The settings with every variable replaced, expect rules' replies included.
pub fn expand_settings(settings: &Settings, values: &Values) -> Result<Settings, String> {
    let mut expanded = settings.clone();
    for text in texts(&mut expanded) {
        if let Some(value) = text.as_deref() {
            *text = Some(expand(value, values)?);
        }
    }
    for rule in expanded.expect.iter_mut().flatten() {
        rule.send = expand(&rule.send, values)?;
    }
    Ok(expanded)
}

/// The global variables with the connection's (and its folders') on top.
pub fn merged(global: &BTreeMap<String, String>, own: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut all = global.clone();
    all.extend(own.iter().map(|(k, v)| (k.clone(), v.clone())));
    all
}

/// Checks a variable name: letters, digits, `_`, `-` and `.`.
pub fn check_name(name: &str) -> Result<(), String> {
    let fine = |c: char| c.is_alphanumeric() || "_-.".contains(c);
    if name.is_empty() || !name.chars().all(fine) {
        return Err(format!(
            "\u{201c}{name}\u{201d} can\u{2019}t be a variable name: use letters, digits, _ - or ."
        ));
    }
    Ok(())
}

/// Variables as the forms show them: one `name = value` per line, in name order.
pub fn to_lines(variables: &BTreeMap<String, String>) -> String {
    variables.iter().map(|(name, value)| format!("{name} = {value}\n")).collect()
}

/// Reads `name = value` lines back; blank lines are skipped.
pub fn from_lines(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut variables = BTreeMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (name, value) = line
            .split_once('=')
            .ok_or_else(|| format!("\u{201c}{line}\u{201d} needs an = between the name and the value"))?;
        check_name(name.trim())?;
        variables.insert(name.trim().to_string(), value.trim().to_string());
    }
    Ok(variables)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(name: &str) -> Option<String> {
        (name == "HOME").then(|| "/u/me".to_string())
    }

    #[test]
    fn variables_are_replaced_and_other_brackets_kept() {
        let variables = BTreeMap::from([("site".to_string(), "lab".to_string())]);
        let answers = HashMap::from([("Port?".to_string(), "8080".to_string())]);
        let values = Values { variables: &variables, env: &env, answers: &answers };
        let text = "ssh <V:site>.example <ENV:HOME> <ASK:Port?> <b> <X:y> a<b";
        assert_eq!(expand(text, &values).unwrap(), "ssh lab.example /u/me 8080 <b> <X:y> a<b");
        assert!(expand("<V:none>", &values).unwrap_err().contains("none"));
        assert!(expand("<ENV:NOPE>", &values).is_err());
        assert!(expand("<HIDDEN:pw>", &values).unwrap_err().contains("answered"));
    }

    #[test]
    fn questions_are_found_once_each() {
        let mut found = Vec::new();
        questions("<ASK:Who?> <HIDDEN:Password> <ASK:Who?>", &mut found);
        questions("<V:x> <ASK:Where?>", &mut found);
        let texts: Vec<(&str, bool)> = found.iter().map(|q| (q.text.as_str(), q.hidden)).collect();
        assert_eq!(texts, [("Who?", false), ("Password", true), ("Where?", false)]);
    }

    #[test]
    fn settings_are_expanded_throughout() {
        let rule =
            crate::automation::ExpectRule { send: "<HIDDEN:Enable password>".into(), ..Default::default() };
        let settings = Settings {
            host: Some("<V:site>.lan".into()),
            before_connect: Some("wake <ASK:Which?>".into()),
            expect: Some(vec![rule]),
            ..Settings::default()
        };
        let asked: Vec<String> = questions_in(&settings).into_iter().map(|q| q.text).collect();
        assert_eq!(asked, ["Which?", "Enable password"]);
        let variables = BTreeMap::from([("site".to_string(), "lab".to_string())]);
        let answers = HashMap::from([
            ("Which?".to_string(), "pc".to_string()),
            ("Enable password".to_string(), "pw".to_string()),
        ]);
        let expanded =
            expand_settings(&settings, &Values { variables: &variables, env: &env, answers: &answers })
                .unwrap();
        assert_eq!(expanded.host.as_deref(), Some("lab.lan"));
        assert_eq!(expanded.before_connect.as_deref(), Some("wake pc"));
        assert_eq!(expanded.expect.unwrap()[0].send, "pw");
    }

    #[test]
    fn own_variables_win_over_global_ones() {
        let global = BTreeMap::from([("a".to_string(), "1".to_string()), ("b".to_string(), "2".to_string())]);
        let own = BTreeMap::from([("b".to_string(), "3".to_string())]);
        assert_eq!(merged(&global, &own)["b"], "3");
        assert_eq!(merged(&global, &own)["a"], "1");
        assert!(check_name("site-1.dc_2").is_ok() && check_name("a b").is_err() && check_name("").is_err());
    }

    #[test]
    fn variables_read_and_write_as_lines() {
        let variables = from_lines("site = lab\n\n  zone=a=b \n").unwrap();
        assert_eq!(variables["site"], "lab");
        assert_eq!(variables["zone"], "a=b");
        assert_eq!(to_lines(&variables), "site = lab\nzone = a=b\n");
        assert!(from_lines("no equals").is_err() && from_lines("a b = c").is_err());
    }
}
