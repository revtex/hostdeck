//! Proxy addresses: `socks5://host:port` or `http://host:port` (HTTP CONNECT). `none` (or
//! nothing) means connect directly.

/// How the proxy is spoken to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyKind {
    Socks5,
    Http,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proxy {
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
}

/// Schemes, the kind each picks, and its usual port.
const SCHEMES: [(&str, ProxyKind, u16); 4] = [
    ("socks5", ProxyKind::Socks5, 1080),
    ("socks5h", ProxyKind::Socks5, 1080),
    ("socks", ProxyKind::Socks5, 1080),
    ("http", ProxyKind::Http, 8080),
];

/// Parses a proxy address. `Ok(None)` means no proxy; the error is a message for people.
pub fn parse(text: &str) -> Result<Option<Proxy>, String> {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    let bad =
        || format!("\u{201c}{text}\u{201d} isn't a proxy address (socks5://host:port or http://host:port)");
    let (scheme, rest) = text.split_once("://").ok_or_else(bad)?;
    let (_, kind, default_port) =
        SCHEMES.iter().find(|(s, ..)| s.eq_ignore_ascii_case(scheme)).ok_or_else(bad)?;
    let address = crate::quick::parse_address(rest).map_err(|_| bad())?;
    if address.user.is_some() {
        return Err("proxy logins aren't supported yet".to_string());
    }
    Ok(Some(Proxy {
        kind: *kind,
        host: address.host.unwrap_or_default(),
        port: address.port.unwrap_or(*default_port),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemes_and_default_ports() {
        let socks = parse("socks5://127.0.0.1:9050").unwrap().unwrap();
        assert_eq!((socks.kind, socks.host.as_str(), socks.port), (ProxyKind::Socks5, "127.0.0.1", 9050));
        let http = parse("HTTP://proxy.lan/").unwrap().unwrap();
        assert_eq!((http.kind, http.port), (ProxyKind::Http, 8080));
    }

    #[test]
    fn none_and_mistakes() {
        assert_eq!(parse(" none "), Ok(None));
        assert_eq!(parse(""), Ok(None));
        assert!(parse("ftp://x").is_err());
        assert!(parse("proxy:3128").is_err());
        assert!(parse("socks5://u@p:1").is_err());
    }
}
