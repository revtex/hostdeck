//! Remmina's connection files (`~/.local/share/remmina/*.remmina`), one connection each.
//!
//! The `[remmina]` section is read: `name` (else the file name), `group` (the folder; `/`
//! separates sub-folders), `protocol`, `server` (`host`, `host:port`, `[IPv6]:port`, or a
//! bare IPv6 address), `username` (`ssh_username` in SSH files from before Remmina 1.4),
//! `domain` (RDP: the user becomes `DOMAIN\user`) and `ssh_privatekey` (SSH). SFTP becomes an
//! SSH connection, whose files page does SFTP. VNC ports under 100 are display numbers, which
//! Hostdeck reads the same way. Saved passwords and SSH tunnels are reported, not imported.

use std::path::Path;

use hostdeck_core::model::{Connection, Protocol, Settings};

use crate::ini::{self, Section};
use crate::tree::{ImportedTree, secret_skipped};

/// Remmina's protocol names (plugin names) that Hostdeck has.
const PROTOCOLS: [(&str, Protocol); 5] = [
    ("SSH", Protocol::Ssh),
    ("SFTP", Protocol::Ssh),
    ("RDP", Protocol::Rdp),
    ("VNC", Protocol::Vnc),
    ("GVNC", Protocol::Vnc),
];

/// Whether the text is a Remmina file: it has a `[remmina]` section.
pub fn looks_like(text: &str) -> bool {
    text.lines().any(|line| line.trim() == "[remmina]")
}

/// Reads one `.remmina` file; `file_name` names the connection if the file doesn't.
pub fn parse(file_name: &str, text: &str) -> ImportedTree {
    let mut tree = ImportedTree::default();
    let sections = ini::parse(text);
    let Some(section) = sections.iter().find(|s| s.name == "remmina") else {
        tree.skip(format!("{file_name}: it has no [remmina] section"));
        return tree;
    };
    let name = section.get("name").map_or_else(|| file_stem(file_name), String::from);
    match connection(&name, section) {
        Ok(connection) => {
            report(section, &mut tree, &name);
            tree.add(&folder_path(section), connection);
        }
        Err(why) => tree.skip(format!("{name}: {why}")),
    }
    tree
}

fn file_stem(file_name: &str) -> String {
    Path::new(file_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn connection(name: &str, section: &Section) -> Result<Connection, String> {
    let protocol = protocol(section)?;
    let (host, port) = split_server(section.get("server").ok_or("it has no server")?)?;
    let mut connection = Connection::new(name, protocol);
    connection.settings =
        Settings { host: Some(host), port, user: user(section, protocol), ..Settings::default() };
    if protocol == Protocol::Ssh {
        connection.settings.identity_file = section.get("ssh_privatekey").map(String::from);
    }
    Ok(connection)
}

fn protocol(section: &Section) -> Result<Protocol, String> {
    let kind = section.get("protocol").ok_or("it doesn't say its protocol")?;
    PROTOCOLS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(kind))
        .map(|(_, protocol)| *protocol)
        .ok_or_else(|| format!("Remmina's {kind} connections aren't supported"))
}

/// `host`, `host:port` or `[IPv6]:port`; with two colons or more and no brackets, it is all
/// an IPv6 address, as Remmina reads it.
fn split_server(server: &str) -> Result<(String, Option<u16>), String> {
    let (host, port_text) = match server.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map(|(host, after)| (host, after.strip_prefix(':'))),
        None => Some(match server.split_once(':') {
            Some((host, port)) if !port.contains(':') => (host, Some(port)),
            _ => (server, None),
        }),
    }
    .ok_or_else(|| format!("its server {server} is cut off"))?;
    if host.is_empty() {
        return Err("it has no server".into());
    }
    let port = port_text.filter(|p| !p.is_empty()).map(|p| p.parse::<u16>()).transpose();
    Ok((host.to_string(), port.map_err(|_| format!("its server {server} has no valid port"))?))
}

fn user(section: &Section, protocol: Protocol) -> Option<String> {
    let old_ssh_user = || section.get("ssh_username").filter(|_| protocol == Protocol::Ssh);
    let user = section.get("username").or_else(old_ssh_user)?;
    match section.get("domain") {
        Some(domain) if protocol == Protocol::Rdp => Some(format!("{domain}\\{user}")),
        _ => Some(user.to_string()),
    }
}

/// The group, split into folder names.
fn folder_path(section: &Section) -> Vec<String> {
    let group = section.get("group").unwrap_or_default();
    group.split('/').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

/// Notes the saved passwords and the SSH tunnel that aren't imported.
fn report(section: &Section, tree: &mut ImportedTree, name: &str) {
    if section.entries.iter().any(|(key, value)| is_secret(key) && !value.is_empty()) {
        tree.skip(secret_skipped(name));
    }
    if section.get("ssh_tunnel_enabled") == Some("1") {
        tree.skip(format!("{name}: its SSH tunnel isn't imported"));
    }
}

fn is_secret(key: &str) -> bool {
    key == "password" || key.ends_with("_password") || key.ends_with("_passphrase")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(tree: &ImportedTree) -> &Connection {
        let mut folder = &tree.root;
        while let Some(inner) = folder.folders.first() {
            folder = inner;
        }
        &folder.connections[0]
    }

    const SSH: &str = "[remmina]\nname=Web 1\ngroup=Work/Web\nprotocol=SSH\nserver=web1.example.com:2222\n\
        username=deploy\nssh_privatekey=/u/me/.ssh/id_ed25519\nssh_passphrase=.\npassword=\n\
        disablepasswordstoring=0\n";

    #[test]
    fn ssh_connections_keep_their_folders_and_key() {
        let tree = parse("web1.remmina", SSH);
        assert_eq!(tree.root.folders[0].name, "Work");
        assert_eq!(tree.root.folders[0].folders[0].name, "Web");
        let web = only(&tree);
        assert_eq!((web.name.as_str(), web.protocol), ("Web 1", Protocol::Ssh));
        let s = &web.settings;
        assert_eq!(
            (s.host.as_deref(), s.port, s.user.as_deref()),
            (Some("web1.example.com"), Some(2222), Some("deploy"))
        );
        assert_eq!(s.identity_file.as_deref(), Some("/u/me/.ssh/id_ed25519"));
        assert_eq!(tree.skipped, ["Web 1: its saved password isn't imported"]);
    }

    #[test]
    fn rdp_users_take_the_domain_and_ipv6_works() {
        let text = "[remmina]\nname=desk\nprotocol=RDP\nserver=[fe80::1]:3390\nusername=ann\ndomain=CORP\n\
            password=c2VjcmV0\nssh_tunnel_enabled=1\nssh_tunnel_server=gw\n";
        let tree = parse("desk.remmina", text);
        let s = &only(&tree).settings;
        assert_eq!(
            (s.host.as_deref(), s.port, s.user.as_deref()),
            (Some("fe80::1"), Some(3390), Some("CORP\\ann"))
        );
        assert_eq!(
            tree.skipped,
            ["desk: its saved password isn't imported", "desk: its SSH tunnel isn't imported"]
        );
    }

    #[test]
    fn vnc_sftp_and_old_ssh_files() {
        let vnc = parse("1.remmina", "[remmina]\nprotocol=VNC\nserver=::1\n");
        let vnc = only(&vnc);
        assert_eq!((vnc.name.as_str(), vnc.protocol), ("1", Protocol::Vnc));
        assert_eq!((vnc.settings.host.as_deref(), vnc.settings.port), (Some("::1"), None));
        let sftp = parse("f.remmina", "[remmina]\nname=f\nprotocol=SFTP\nserver=files:22\n");
        assert_eq!(only(&sftp).protocol, Protocol::Ssh);
        let old = parse("o.remmina", "[remmina]\nname=o\nprotocol=SSH\nserver=o\nssh_username=root\n");
        assert_eq!(only(&old).settings.user.as_deref(), Some("root"));
    }

    #[test]
    fn unsupported_and_broken_files_are_reported() {
        let cases = [
            (
                "[remmina]\nname=s\nprotocol=SPICE\nserver=s\n",
                "s: Remmina's SPICE connections aren't supported",
            ),
            ("[remmina]\nname=n\nprotocol=SSH\n", "n: it has no server"),
            ("[remmina]\nname=p\nprotocol=SSH\nserver=h:http\n", "p: its server h:http has no valid port"),
            ("[remmina]\nname=b\nprotocol=RDP\nserver=[::1\n", "b: its server [::1 is cut off"),
            ("[remmina]\nname=e\nserver=e\n", "e: it doesn't say its protocol"),
            ("\u{0}garbage = [ ]\n[", "x.remmina: it has no [remmina] section"),
        ];
        for (text, why) in cases {
            let tree = parse("x.remmina", text);
            assert_eq!((tree.connection_count(), tree.skipped.as_slice()), (0, [why.to_string()].as_slice()));
        }
    }
}
