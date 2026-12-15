//! OpenSSH client config (`~/.ssh/config`) to SSH connections.
//!
//! Each name on a `Host` line becomes a connection, unless it is a pattern (`*`, `?`, `!`).
//! `HostName`, `User`, `Port`, `IdentityFile` and `ProxyJump` are read; other keywords are
//! left to SSH itself. `Match` blocks and `Include` are skipped, because their meaning depends
//! on the moment of connecting.

use hostdeck_core::model::{Connection, Protocol, Settings};

/// What the import found: the connections, and lines it couldn't use, with their numbers.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub connections: Vec<Connection>,
    pub skipped: Vec<(usize, String)>,
}

/// The block being read: the host names it applies to and the settings so far.
#[derive(Default)]
struct Block {
    names: Vec<String>,
    settings: Settings,
    /// Inside a `Match` block, whose lines are skipped.
    matching: bool,
}

/// One keyword line: its number (from 1), keyword (lower case) and value.
struct Line {
    number: usize,
    key: String,
    value: String,
}

/// Reads the text of an ssh_config file.
pub fn parse(text: &str) -> Imported {
    let mut imported = Imported::default();
    let mut block = Block::default();
    for (index, raw) in text.lines().enumerate() {
        let Some((key, value)) = split_line(raw) else { continue };
        let line = Line { number: index + 1, key, value };
        match line.key.as_str() {
            "host" => {
                finish(&mut block, &mut imported);
                block.names = host_names(&line.value);
            }
            "match" => {
                finish(&mut block, &mut imported);
                block.matching = true;
            }
            _ if block.matching => {}
            _ => apply(&mut block.settings, &line, &mut imported.skipped),
        }
    }
    finish(&mut block, &mut imported);
    imported
}

/// The keyword (lower case) and value of a line, or `None` for blanks and comments.
/// Both `Key Value` and `Key=Value` are allowed, and the value may be quoted.
fn split_line(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let split = line.find(|c: char| c.is_whitespace() || c == '=')?;
    let (key, rest) = line.split_at(split);
    let value = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '=').trim();
    Some((key.to_lowercase(), unquote(value).to_string()))
}

fn unquote(value: &str) -> &str {
    value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value)
}

/// The plain names on a `Host` line; patterns and negations are dropped.
fn host_names(value: &str) -> Vec<String> {
    value
        .split_whitespace()
        .map(unquote)
        .filter(|name| !name.contains(['*', '?', '!']))
        .map(String::from)
        .collect()
}

/// Sets the one setting a line gives. The first value wins, as in SSH itself.
fn apply(settings: &mut Settings, line: &Line, skipped: &mut Vec<(usize, String)>) {
    let value = line.value.as_str();
    match line.key.as_str() {
        "hostname" => keep_first(&mut settings.host, value),
        "user" => keep_first(&mut settings.user, value),
        "identityfile" => keep_first(&mut settings.identity_file, value),
        "proxyjump" if !value.eq_ignore_ascii_case("none") => keep_first(&mut settings.jump, value),
        "port" => match value.parse::<u16>() {
            Ok(port) => {
                settings.port.get_or_insert(port);
            }
            Err(_) => skipped.push((line.number, format!("Port {value}: not a port number"))),
        },
        "include" => skipped.push((line.number, format!("Include {value}: included files aren't read"))),
        _ => {}
    }
}

fn keep_first(slot: &mut Option<String>, value: &str) {
    slot.get_or_insert_with(|| value.to_string());
}

/// Turns the finished block into one connection per host name.
fn finish(block: &mut Block, imported: &mut Imported) {
    let block = std::mem::take(block);
    for name in block.names {
        let mut connection = Connection::new(&name, Protocol::Ssh);
        connection.settings = block.settings.clone();
        connection.settings.host.get_or_insert(name);
        imported.connections.push(connection);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# Work
Host web-1 web-2
    HostName 10.0.0.5
    User deploy
    Port 2222
    IdentityFile "~/.ssh/work key"
    ProxyJump bastion

Host bastion
  HostName=bastion.example.net
  Port=22
  Port=2200

Host *
    User nobody

Match host secret
    User root

Host pi
    Include other.conf
    Port nope
"#;

    #[test]
    fn hosts_become_connections() {
        let imported = parse(SAMPLE);
        let names: Vec<_> = imported.connections.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["web-1", "web-2", "bastion", "pi"]);
        let web = &imported.connections[1].settings;
        assert_eq!(web.host.as_deref(), Some("10.0.0.5"));
        assert_eq!((web.user.as_deref(), web.port), (Some("deploy"), Some(2222)));
        assert_eq!(web.identity_file.as_deref(), Some("~/.ssh/work key"));
        assert_eq!(web.jump.as_deref(), Some("bastion"));
    }

    #[test]
    fn first_value_wins_and_name_is_the_default_host() {
        let imported = parse(SAMPLE);
        assert_eq!(imported.connections[2].settings.port, Some(22));
        assert_eq!(imported.connections[3].settings.host.as_deref(), Some("pi"));
        assert_eq!(imported.connections[3].settings.user, None);
    }

    #[test]
    fn unusable_lines_are_reported() {
        let skipped: Vec<_> = parse(SAMPLE).skipped.into_iter().map(|(line, _)| line).collect();
        assert_eq!(skipped, [22, 23]);
    }

    #[test]
    fn empty_text_imports_nothing() {
        assert_eq!(parse("\n# nothing\n"), Imported::default());
    }
}
