//! Saved port forwards (tunnels) of an SSH connection: what listens where and where it leads.
//! Checking what the user typed and describing a tunnel in words live here; running one is
//! `hostdeck-ssh`'s job.

use serde::{Deserialize, Serialize};

use crate::model::Protocol;
use crate::tree::{Tree, TreeError};

/// Where a tunnel listens and which way the traffic goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TunnelKind {
    /// A port on this computer leads to a host the server can reach (`ssh -L`).
    #[default]
    Local,
    /// A port on the server leads to a host this computer can reach (`ssh -R`).
    Remote,
    /// A SOCKS proxy on this computer that reaches anything the server can (`ssh -D`).
    Dynamic,
}

impl TunnelKind {
    pub const ALL: [TunnelKind; 3] = [TunnelKind::Local, TunnelKind::Remote, TunnelKind::Dynamic];

    pub fn label(self) -> &'static str {
        match self {
            TunnelKind::Local => "Local port to remote host",
            TunnelKind::Remote => "Remote port to local host",
            TunnelKind::Dynamic => "SOCKS proxy",
        }
    }

    /// Whether the tunnel leads to one fixed host and port.
    pub fn has_target(self) -> bool {
        self != TunnelKind::Dynamic
    }
}

/// One saved tunnel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tunnel {
    /// Stable and unique; empty until the store gives it one.
    pub id: String,
    pub kind: TunnelKind,
    /// The address to listen on; `None` means only this computer (or the server's default).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listen_address: Option<String>,
    pub listen_port: u16,
    /// Where connections go, for local and remote tunnels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_port: Option<u16>,
}

/// Local listeners bind to this unless told otherwise, so nothing else on the network can use
/// them.
pub const LOOPBACK: &str = "127.0.0.1";

impl Tunnel {
    /// The address and port it listens on.
    pub fn listen(&self) -> (String, u16) {
        let address = match (&self.listen_address, self.kind) {
            (Some(address), _) => address.clone(),
            (None, TunnelKind::Remote) => String::new(),
            (None, _) => LOOPBACK.to_string(),
        };
        (address, self.listen_port)
    }

    /// `8080 → db:5432` or `SOCKS on 1080`, for lists.
    pub fn describe(&self) -> String {
        let listen = match &self.listen_address {
            Some(address) => format!("{address}:{}", self.listen_port),
            None => self.listen_port.to_string(),
        };
        let target = self.target_host.as_deref().unwrap_or_default();
        match self.kind {
            TunnelKind::Local => format!("{listen} \u{2192} {target}:{}", self.target_port.unwrap_or(0)),
            TunnelKind::Remote => {
                format!("server {listen} \u{2192} {target}:{}", self.target_port.unwrap_or(0))
            }
            TunnelKind::Dynamic => format!("SOCKS on {listen}"),
        }
    }
}

/// `port` or `address:port`, as typed into the "Listen on" field.
pub fn parse_listen(text: &str) -> Result<(Option<String>, u16), String> {
    let text = text.trim();
    match text.rsplit_once(':') {
        Some((address, port)) => Ok((Some(address.trim_matches(['[', ']']).to_string()), port_of(port)?)),
        None => Ok((None, port_of(text)?)),
    }
}

/// `host:port`, as typed into the "Leads to" field.
pub fn parse_target(text: &str) -> Result<(String, u16), String> {
    let text = text.trim();
    let Some((host, port)) = text.rsplit_once(':') else {
        return Err(format!("\u{201c}{text}\u{201d} needs a host and a port, like db.example.com:5432"));
    };
    let host = host.trim_matches(['[', ']']);
    if host.is_empty() {
        return Err("The tunnel needs a host to lead to".to_string());
    }
    Ok((host.to_string(), port_of(port)?))
}

fn port_of(text: &str) -> Result<u16, String> {
    if text.trim().is_empty() {
        return Err("The tunnel needs a port number".to_string());
    }
    match text.trim().parse::<u16>() {
        Ok(port) if port > 0 => Ok(port),
        _ => Err(format!("\u{201c}{}\u{201d} isn't a port number (1\u{2013}65535)", text.trim())),
    }
}

/// A saved tunnel and the connection it runs over (id and name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub owner: String,
    pub owner_name: String,
    pub tunnel: Tunnel,
}

/// Every saved tunnel, by connection name and then as saved.
pub fn all(tree: &Tree) -> Vec<Saved> {
    let mut found: Vec<Saved> = tree
        .connections()
        .into_iter()
        .flat_map(|(_, c)| {
            c.tunnels.iter().map(|t| Saved {
                owner: c.id.clone(),
                owner_name: c.name.clone(),
                tunnel: t.clone(),
            })
        })
        .collect();
    found.sort_by_key(|s| s.owner_name.to_lowercase());
    found
}

/// The SSH connections a tunnel can run over: (id, name), by name.
pub fn owners(tree: &Tree) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = tree
        .connections()
        .into_iter()
        .filter(|(_, c)| c.protocol == Protocol::Ssh && !c.id.is_empty())
        .map(|(_, c)| (c.id.clone(), c.name.clone()))
        .collect();
    found.sort_by_key(|(_, name)| name.to_lowercase());
    found
}

/// Saves `tunnel` on the connection `owner`, replacing the one with its id wherever it was.
pub fn put(tree: &mut Tree, (owner, tunnel): (&str, Tunnel)) -> Result<(), TreeError> {
    tree.find(owner).ok_or(TreeError::NoSuchConnection)?;
    if !tunnel.id.is_empty() {
        remove(tree, &tunnel.id);
    }
    let connection = tree.connection_mut(owner).ok_or(TreeError::NoSuchConnection)?;
    connection.tunnels.push(tunnel);
    Ok(())
}

/// Removes the tunnel with this id, wherever it is.
pub fn remove(tree: &mut Tree, id: &str) {
    let owners: Vec<String> = all(tree).into_iter().filter(|s| s.tunnel.id == id).map(|s| s.owner).collect();
    for owner in owners {
        if let Some(connection) = tree.connection_mut(&owner) {
            connection.tunnels.retain(|t| t.id != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Connection;

    fn ssh(id: &str, name: &str) -> Connection {
        let mut c = Connection::new(name, Protocol::Ssh);
        c.id = id.into();
        c
    }

    #[test]
    fn tunnels_are_saved_moved_and_removed() {
        let mut tree = Tree::default();
        tree.add_connection(&[], ssh("1", "web")).unwrap();
        tree.add_connection(&[], ssh("2", "app")).unwrap();
        tree.add_connection(&[], Connection::new("shell", Protocol::Local)).unwrap();
        assert_eq!(owners(&tree), [("2".to_string(), "app".to_string()), ("1".into(), "web".into())]);
        let tunnel = Tunnel { id: "t".into(), listen_port: 8080, ..Tunnel::default() };
        put(&mut tree, ("1", tunnel.clone())).unwrap();
        put(&mut tree, ("2", tunnel)).unwrap();
        let saved = all(&tree);
        assert_eq!((saved.len(), saved[0].owner.as_str()), (1, "2"));
        remove(&mut tree, "t");
        assert!(all(&tree).is_empty());
        assert!(put(&mut tree, ("9", Tunnel::default())).is_err());
    }

    #[test]
    fn listen_and_target_are_parsed() {
        assert_eq!(parse_listen("8080"), Ok((None, 8080)));
        assert_eq!(parse_listen("0.0.0.0:80"), Ok((Some("0.0.0.0".into()), 80)));
        assert_eq!(parse_listen("[::1]:80"), Ok((Some("::1".into()), 80)));
        assert!(parse_listen("http").is_err());
        assert_eq!(parse_listen(" "), Err("The tunnel needs a port number".to_string()));
        assert_eq!(parse_target("db:5432"), Ok(("db".into(), 5432)));
        assert!(parse_target("db").is_err());
        assert!(parse_target(":22").is_err());
        assert!(parse_target("db:0").is_err());
    }

    #[test]
    fn tunnels_listen_on_loopback_and_describe_themselves() {
        let local = Tunnel {
            listen_port: 8080,
            target_host: Some("db".into()),
            target_port: Some(5432),
            ..Tunnel::default()
        };
        assert_eq!(local.listen(), (LOOPBACK.to_string(), 8080));
        assert_eq!(local.describe(), "8080 \u{2192} db:5432");
        let remote = Tunnel { kind: TunnelKind::Remote, ..local.clone() };
        assert_eq!(remote.listen(), (String::new(), 8080));
        assert!(remote.describe().starts_with("server 8080"));
        let socks = Tunnel { kind: TunnelKind::Dynamic, listen_port: 1080, ..Tunnel::default() };
        assert_eq!(socks.describe(), "SOCKS on 1080");
        assert!(!TunnelKind::Dynamic.has_target() && TunnelKind::Local.has_target());
    }
}
