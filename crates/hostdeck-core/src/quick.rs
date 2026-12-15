//! Quick connect: turns what the user types in the bar into an unsaved connection.
//!
//! - `[user@]host[:port]` is SSH
//! - `ssh://`, `telnet://`, `mosh://`, `rdp://`, `vnc://` and `ftp://` pick the protocol
//! - `serial:/dev/ttyUSB0`, `docker:CONTAINER` and `k8s:POD` name a device or container
//! - `local` (or `shell`) is a local shell
//!
//! IPv6 addresses go in brackets: `[fe80::1]:22`.

use crate::model::{Connection, Protocol, Settings};

/// Why the text isn't a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickError {
    Empty,
    UnknownScheme(String),
    BadPort(String),
    NoHost,
}

impl std::fmt::Display for QuickError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QuickError::Empty => write!(f, "type a host, for example user@server or rdp://desktop"),
            QuickError::UnknownScheme(s) => write!(f, "Hostdeck doesn't know \u{201c}{s}://\u{201d}"),
            QuickError::BadPort(p) => write!(f, "\u{201c}{p}\u{201d} isn't a port number"),
            QuickError::NoHost => write!(f, "a host name is missing"),
        }
    }
}

/// `scheme://` prefixes and the protocol each picks.
const URL_SCHEMES: [(&str, Protocol); 6] = [
    ("ssh", Protocol::Ssh),
    ("telnet", Protocol::Telnet),
    ("mosh", Protocol::Mosh),
    ("rdp", Protocol::Rdp),
    ("vnc", Protocol::Vnc),
    ("ftp", Protocol::Ftp),
];

/// `prefix:` forms whose rest is a device or container name, not an address.
const TARGET_SCHEMES: [(&str, Protocol); 4] = [
    ("serial", Protocol::Serial),
    ("docker", Protocol::Docker),
    ("k8s", Protocol::Kubernetes),
    ("kubernetes", Protocol::Kubernetes),
];

/// Parses the quick-connect text.
pub fn parse(text: &str) -> Result<Connection, QuickError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(QuickError::Empty);
    }
    if matches!(text, "local" | "shell") {
        return Ok(Connection::new("Local shell", Protocol::Local));
    }
    if let Some(connection) = parse_target(text) {
        return connection;
    }
    let (protocol, rest) = split_scheme(text)?;
    let settings = parse_address(rest)?;
    let mut connection = Connection::new(text, protocol);
    connection.settings = settings;
    Ok(connection)
}

/// `serial:/dev/ttyUSB0` and the like, or `None` when the text isn't one of those forms.
fn parse_target(text: &str) -> Option<Result<Connection, QuickError>> {
    let (prefix, rest) = text.split_once(':')?;
    let (_, protocol) = TARGET_SCHEMES.iter().find(|(name, _)| name.eq_ignore_ascii_case(prefix))?;
    let target = rest.trim_start_matches("//");
    if target.is_empty() {
        return Some(Err(QuickError::NoHost));
    }
    let mut connection = Connection::new(text, *protocol);
    connection.settings.host = Some(target.to_string());
    Some(Ok(connection))
}

/// The protocol a `scheme://` prefix picks (SSH without one), and the rest of the text.
fn split_scheme(text: &str) -> Result<(Protocol, &str), QuickError> {
    let Some((scheme, rest)) = text.split_once("://") else {
        return Ok((Protocol::Ssh, text));
    };
    URL_SCHEMES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(scheme))
        .map(|(_, protocol)| (*protocol, rest))
        .ok_or_else(|| QuickError::UnknownScheme(scheme.to_string()))
}

/// `[user@]host[:port]`, with IPv6 hosts in brackets. A trailing `/` is ignored.
pub(crate) fn parse_address(text: &str) -> Result<Settings, QuickError> {
    let text = text.trim_end_matches('/');
    let (user, hostport) = match text.rsplit_once('@') {
        Some((user, rest)) => (Some(user.to_string()), rest),
        None => (None, text),
    };
    let (host, port) = split_port(hostport)?;
    if host.is_empty() {
        return Err(QuickError::NoHost);
    }
    Ok(Settings { host: Some(host.to_string()), port, user, ..Settings::default() })
}

fn split_port(text: &str) -> Result<(&str, Option<u16>), QuickError> {
    let (host, port) = match text.strip_prefix('[') {
        Some(inner) => match inner.split_once(']') {
            Some((host, rest)) => (host, rest.strip_prefix(':')),
            None => return Err(QuickError::NoHost),
        },
        None if text.matches(':').count() == 1 => {
            text.split_once(':').map_or((text, None), |(h, p)| (h, Some(p)))
        }
        None => (text, None),
    };
    let port = port.map(|p| p.parse::<u16>().map_err(|_| QuickError::BadPort(p.to_string()))).transpose()?;
    Ok((host, port))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str) -> (Protocol, Option<String>, Option<String>, Option<u16>) {
        let c = parse(text).unwrap();
        (c.protocol, c.settings.user, c.settings.host, c.settings.port)
    }

    #[test]
    fn bare_addresses_are_ssh() {
        assert_eq!(
            parts("root@web:2222"),
            (Protocol::Ssh, Some("root".into()), Some("web".into()), Some(2222))
        );
        assert_eq!(parts(" web "), (Protocol::Ssh, None, Some("web".into()), None));
    }

    #[test]
    fn schemes_pick_the_protocol() {
        assert_eq!(parts("RDP://desk/").0, Protocol::Rdp);
        assert_eq!(parts("vnc://pi:5901").3, Some(5901));
        assert_eq!(parse("gopher://x"), Err(QuickError::UnknownScheme("gopher".into())));
    }

    #[test]
    fn ipv6_needs_brackets_for_a_port() {
        assert_eq!(parts("[fe80::1]:22").2.as_deref(), Some("fe80::1"));
        assert_eq!(parts("fe80::1").2.as_deref(), Some("fe80::1"));
        assert_eq!(parse("[fe80::1"), Err(QuickError::NoHost));
    }

    #[test]
    fn devices_containers_and_local() {
        assert_eq!(parts("serial:/dev/ttyUSB0"), (Protocol::Serial, None, Some("/dev/ttyUSB0".into()), None));
        assert_eq!(parts("k8s:web-0").0, Protocol::Kubernetes);
        assert_eq!(parse("docker:"), Err(QuickError::NoHost));
        assert_eq!(parse("local").map(|c| c.protocol), Ok(Protocol::Local));
    }

    #[test]
    fn mistakes_are_explained() {
        assert_eq!(parse(""), Err(QuickError::Empty));
        assert_eq!(parse("web:http"), Err(QuickError::BadPort("http".into())));
        assert_eq!(parse("me@"), Err(QuickError::NoHost));
        assert!(QuickError::BadPort("x".into()).to_string().contains("port"));
    }
}
