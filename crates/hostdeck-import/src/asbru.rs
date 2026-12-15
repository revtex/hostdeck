//! Ásbrú Connection Manager's connections: its `asbru.yml`, or a `.yml` it exported.
//!
//! The `environments` map (the top level, in an export) holds every node by its id. Groups
//! (`_is_group: 1`) become folders under the node their `parent` names; the top is
//! `__PAC__ROOT__` (`__PAC__EXPORTED__` in an export). A node whose parent isn't in the file
//! goes at the top, and is reported. Connections map by `method`, whose names are the ones in
//! Ásbrú's `lib/edit/PACMethod.pm`: SSH and SFTP become SSH connections (whose files page does
//! SFTP), and MOSH, Telnet, FTP (plain, as Ásbrú runs `ftp`), RDP (rdesktop or xfreerdp), VNC,
//! Serial (cu) and Generic Command (a local program, the command being in `ip`) their own.
//!
//! Read: `ip`, `port`, the user (`passphrase user` with public-key login, else `user`),
//! `public key` (with public-key login), the jump host (`use proxy: 3`; for SSH, RDP and VNC),
//! and for Serial (cu) the `-l` line and `-s` speed in `options`. Passwords and passphrases
//! are never imported; they, and proxies (`use proxy: 1`), are reported.

use hostdeck_core::model::{Connection, Protocol, Settings};
use yaml_rust2::yaml::Hash;
use yaml_rust2::{Yaml, YamlLoader};

use crate::text::address;
use crate::tree::{ImportedTree, secret_skipped};

/// The ids of the top of the tree: in `asbru.yml`, and in an export.
const ROOTS: [&str; 2] = ["__PAC__ROOT__", "__PAC__EXPORTED__"];

/// Ásbrú's own local shell, which isn't a saved connection.
const SHELL: &str = "__PAC_SHELL__";

/// Parents followed before a chain counts as broken (it loops).
const MAX_DEPTH: usize = 64;

const METHODS: [(&str, Protocol); 10] = [
    ("SSH", Protocol::Ssh),
    ("SFTP", Protocol::Ssh),
    ("MOSH", Protocol::Mosh),
    ("Telnet", Protocol::Telnet),
    ("FTP", Protocol::Ftp),
    ("RDP (rdesktop)", Protocol::Rdp),
    ("RDP (xfreerdp)", Protocol::Rdp),
    ("VNC", Protocol::Vnc),
    ("Serial (cu)", Protocol::Serial),
    ("Generic Command", Protocol::Local),
];

/// The protocols whose connections Hostdeck can make through SSH jump hosts.
const JUMPS: [Protocol; 3] = [Protocol::Ssh, Protocol::Rdp, Protocol::Vnc];

/// The settings that hold passwords and passphrases.
const SECRETS: [&str; 4] = ["pass", "passphrase", "jump pass", "proxy pass"];

/// Whether the text looks like Ásbrú's: it has an `environments` map or is an export.
pub fn looks_like(text: &str) -> bool {
    text.contains("environments:") || text.contains("__PAC__EXPORTED__")
}

/// Reads the text of `asbru.yml` or of an exported `.yml`.
pub fn parse(text: &str) -> ImportedTree {
    let mut tree = ImportedTree::default();
    match YamlLoader::load_from_str(text) {
        Ok(documents) => match documents.first().and_then(nodes) {
            Some(nodes) => read_nodes(nodes, &mut tree),
            None => tree.skip("The file has no Ásbrú connections".into()),
        },
        Err(error) => tree.skip(format!("The file isn't readable YAML: {error}")),
    }
    tree
}

/// The map of nodes by id: `environments`, or the top level of an export.
fn nodes(document: &Yaml) -> Option<&Hash> {
    let exported = |hash: &&Hash| hash.contains_key(&Yaml::String(ROOTS[1].into()));
    document["environments"].as_hash().or_else(|| document.as_hash().filter(exported))
}

fn read_nodes(nodes: &Hash, tree: &mut ImportedTree) {
    for (id, node) in nodes {
        if let Some(id) = id.as_str().filter(|id| !ROOTS.contains(id) && *id != SHELL) {
            read_node(nodes, (id, node), tree);
        }
    }
}

/// Adds a group's folder, or a connection to its folder.
fn read_node(nodes: &Hash, (id, node): (&str, &Yaml), tree: &mut ImportedTree) {
    let name = text(&node["name"]).unwrap_or_else(|| id.to_string());
    let mut path = folder_path(nodes, node).unwrap_or_else(|| {
        tree.skip(format!("{name}: its folder isn't in the file, so it goes at the top"));
        Vec::new()
    });
    if is_group(node) {
        path.push(name);
        tree.add_folder(&path);
    } else {
        add_connection(tree, &path, (&name, node));
    }
}

fn add_connection(tree: &mut ImportedTree, path: &[String], (name, node): (&str, &Yaml)) {
    match connection(name, node) {
        Ok(connection) => {
            notes(node, &connection).into_iter().for_each(|line| tree.skip(line));
            tree.add(path, connection);
        }
        Err(why) => tree.skip(format!("{name}: {why}")),
    }
}

/// A scalar as text, if it isn't empty.
fn text(value: &Yaml) -> Option<String> {
    let text = match value {
        Yaml::String(text) | Yaml::Real(text) => text.clone(),
        Yaml::Integer(number) => number.to_string(),
        _ => return None,
    };
    Some(text).filter(|t| !t.trim().is_empty())
}

fn is_group(node: &Yaml) -> bool {
    matches!(&node["_is_group"], Yaml::Integer(1) | Yaml::Boolean(true))
        || node["_is_group"].as_str() == Some("1")
}

/// The names of the groups above a node, from the top; `None` if the chain is broken.
fn folder_path(nodes: &Hash, node: &Yaml) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut parent = text(&node["parent"])?;
    for _ in 0..MAX_DEPTH {
        if ROOTS.contains(&parent.as_str()) {
            path.reverse();
            return Some(path);
        }
        let group = nodes.get(&Yaml::String(parent.clone()))?;
        path.push(text(&group["name"]).unwrap_or_else(|| parent.clone()));
        parent = text(&group["parent"])?;
    }
    None
}

fn connection(name: &str, node: &Yaml) -> Result<Connection, String> {
    let method = text(&node["method"]).ok_or("it doesn't say its method")?;
    let protocol = METHODS.iter().find(|(m, _)| m.eq_ignore_ascii_case(&method)).map(|(_, p)| *p);
    let protocol = protocol.ok_or_else(|| format!("Ásbrú's {method} connections aren't supported"))?;
    let mut connection = Connection::new(name, protocol);
    connection.settings = match protocol {
        Protocol::Serial => serial(node)?,
        Protocol::Local => {
            Settings { command: Some(text(&node["ip"]).ok_or("it has no command")?), ..Settings::default() }
        }
        _ => network(node, protocol)?,
    };
    Ok(connection)
}

fn network(node: &Yaml, protocol: Protocol) -> Result<Settings, String> {
    let public_key = text(&node["auth type"]).as_deref() == Some("publickey");
    let key_user = if public_key { text(&node["passphrase user"]) } else { None };
    let key_file = if public_key { text(&node["public key"]) } else { None };
    Ok(Settings {
        host: Some(text(&node["ip"]).ok_or("it has no host")?),
        port: port(&node["port"])?,
        user: key_user.or_else(|| text(&node["user"])),
        identity_file: key_file.filter(|_| matches!(protocol, Protocol::Ssh | Protocol::Mosh)),
        jump: jump(node).filter(|_| JUMPS.contains(&protocol)),
        ftp_security: (protocol == Protocol::Ftp).then(|| "none".to_string()),
        ..Settings::default()
    })
}

fn port(value: &Yaml) -> Result<Option<u16>, String> {
    let port = text(value);
    port.map(|p| p.trim().parse::<u16>().map_err(|_| format!("its port {p} isn't a port number"))).transpose()
}

/// The jump host, when the connection is set to use its own (`use proxy: 3`).
fn jump(node: &Yaml) -> Option<String> {
    if text(&node["use proxy"]).as_deref() != Some("3") {
        return None;
    }
    let host = text(&node["jump ip"])?;
    let (user, port) = (text(&node["jump user"]), text(&node["jump port"]));
    Some(address(&user.unwrap_or_default(), &host, &port.unwrap_or_default()))
}

/// `cu`'s options: the line after `-l` and the speed after `-s`.
fn serial(node: &Yaml) -> Result<Settings, String> {
    let options = text(&node["options"]).unwrap_or_default();
    let words: Vec<&str> = options.split_whitespace().collect();
    let after = |flags: [&str; 2]| words.windows(2).find(|w| flags.contains(&w[0])).map(|w| w[1]);
    let device = after(["-l", "--line"]).ok_or("its serial line isn't set")?;
    let speed = after(["-s", "--speed"]);
    let baud = speed.map(|s| s.parse::<u32>().map_err(|_| format!("its speed {s} isn't a number")));
    Ok(Settings { host: Some(device.to_string()), baud: baud.transpose()?, ..Settings::default() })
}

/// What an imported connection leaves out: saved passwords, and proxies or jump hosts that
/// Hostdeck can't use for it.
fn notes(node: &Yaml, connection: &Connection) -> Vec<String> {
    let name = &connection.name;
    let mut notes = Vec::new();
    if SECRETS.iter().any(|key| text(&node[*key]).is_some()) {
        notes.push(secret_skipped(name));
    }
    match text(&node["use proxy"]).as_deref() {
        Some("1") => notes.push(format!("{name}: its proxy isn't imported")),
        Some("3") if connection.settings.jump.is_none() => {
            notes.push(format!("{name}: its jump host isn't imported"));
        }
        _ => {}
    }
    notes
}

#[cfg(test)]
mod tests {
    use hostdeck_core::model::Folder;

    use super::*;

    const SAMPLE: &str = r#"---
config version: 1
defaults:
  pass: ''
environments:
  __PAC__ROOT__:
    _is_group: 1
    children:
      g-work: 1
    name: __PAC__ROOT__
  __PAC_SHELL__:
    name: PACShell
    parent: __PAC__ROOT__
    ip: bash
  g-work:
    _is_group: 1
    name: Work
    parent: __PAC__ROOT__
  g-web:
    _is_group: '1'
    name: Web
    parent: g-work
  g-empty:
    _is_group: 1
    name: Empty
    parent: __PAC__ROOT__
  c-web1:
    _is_group: 0
    name: web-1
    parent: g-web
    method: SSH
    ip: 10.0.0.5
    port: 2222
    auth type: userpass
    user: deploy
    pass: s3cret
    use proxy: 0
  c-key:
    _is_group: 0
    name: keyed
    parent: g-work
    method: SSH
    ip: db.example.com
    port: '22'
    auth type: publickey
    user: ''
    passphrase user: admin
    public key: /u/me/.ssh/id_ed25519
    passphrase: ''
    use proxy: 3
    jump ip: bastion
    jump port: 2200
    jump user: hop
  c-desk:
    _is_group: 0
    name: desk
    parent: g-work
    method: RDP (xfreerdp)
    ip: fe80::10
    port: 3389
    user: ann
  c-vnc:
    name: screen
    parent: g-work
    method: VNC
    ip: vnc.lan
    port: 5901
    use proxy: 1
    proxy ip: socks.lan
  c-misc:
    name: misc
    parent: __PAC__ROOT__
    method: FTP
    ip: ftp.lan
    port: 21
    user: anon
"#;

    fn names(folder: &Folder) -> Vec<&str> {
        folder.connections.iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn groups_become_folders() {
        let tree = parse(SAMPLE);
        let folders: Vec<_> = tree.root.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(folders, ["Work", "Empty"]);
        let work = &tree.root.folders[0];
        assert_eq!(names(work), ["keyed", "desk", "screen"]);
        assert_eq!(names(&work.folders[0]), ["web-1"]);
        assert_eq!(names(&tree.root), ["misc"]);
    }

    #[test]
    fn connections_keep_their_route() {
        let tree = parse(SAMPLE);
        let web = &tree.root.folders[0].folders[0].connections[0];
        let s = &web.settings;
        assert_eq!((web.protocol, s.host.as_deref(), s.port), (Protocol::Ssh, Some("10.0.0.5"), Some(2222)));
        assert_eq!(
            (s.user.as_deref(), s.identity_file.as_deref(), s.jump.as_deref()),
            (Some("deploy"), None, None)
        );
        let work = &tree.root.folders[0].connections;
        let s = &work[0].settings;
        assert_eq!((s.user.as_deref(), s.port), (Some("admin"), Some(22)));
        assert_eq!(s.identity_file.as_deref(), Some("/u/me/.ssh/id_ed25519"));
        assert_eq!(s.jump.as_deref(), Some("hop@bastion:2200"));
        let desk = &work[1];
        assert_eq!((desk.protocol, desk.settings.host.as_deref()), (Protocol::Rdp, Some("fe80::10")));
        assert_eq!((work[2].protocol, work[2].settings.proxy.as_deref()), (Protocol::Vnc, None));
        let ftp = &tree.root.connections[0].settings;
        assert_eq!((ftp.user.as_deref(), ftp.ftp_security.as_deref()), (Some("anon"), Some("none")));
    }

    #[test]
    fn secrets_and_proxies_are_reported() {
        assert_eq!(
            parse(SAMPLE).skipped,
            ["web-1: its saved password isn't imported", "screen: its proxy isn't imported"]
        );
    }

    #[test]
    fn every_method_is_mapped_or_reported() {
        let text = r#"
environments:
  a: {name: sftp, parent: __PAC__ROOT__, method: SFTP, ip: files}
  b: {name: mosh, parent: __PAC__ROOT__, method: MOSH, ip: m, use proxy: 3, jump ip: j}
  c: {name: tel, parent: __PAC__ROOT__, method: Telnet, ip: switch, port: 23}
  d: {name: rd, parent: __PAC__ROOT__, method: RDP (rdesktop), ip: w}
  e: {name: tty, parent: __PAC__ROOT__, method: Serial (cu), options: ' -l /dev/ttyUSB0 -s 9600'}
  f: {name: cmd, parent: __PAC__ROOT__, method: Generic Command, ip: htop}
  g: {name: ibm, parent: __PAC__ROOT__, method: IBM 3270/5250, ip: mainframe}
  h: {name: rtty, parent: __PAC__ROOT__, method: Serial (remote-tty), ip: r}
  i: {name: lost, parent: nowhere, method: SSH, ip: l}
  j: {name: loop, parent: k, method: SSH, ip: x}
  k: {name: k, _is_group: 1, parent: j}
  l: {name: nohost, parent: __PAC__ROOT__, method: SSH}
  m: {name: noline, parent: __PAC__ROOT__, method: Serial (cu), options: '-s 9600'}
  n: {name: badport, parent: __PAC__ROOT__, method: SSH, ip: b, port: ssh}
  o: {name: nomethod, parent: __PAC__ROOT__, ip: n}
"#;
        let tree = parse(text);
        let summary: Vec<_> = tree.root.connections.iter().map(|c| (c.name.as_str(), c.protocol)).collect();
        assert_eq!(
            summary,
            [
                ("sftp", Protocol::Ssh),
                ("mosh", Protocol::Mosh),
                ("tel", Protocol::Telnet),
                ("rd", Protocol::Rdp),
                ("tty", Protocol::Serial),
                ("cmd", Protocol::Local),
                ("lost", Protocol::Ssh),
                ("loop", Protocol::Ssh),
            ]
        );
        let tty = &tree.root.connections[4].settings;
        assert_eq!((tty.host.as_deref(), tty.baud), (Some("/dev/ttyUSB0"), Some(9600)));
        assert_eq!(tree.root.connections[5].settings.command.as_deref(), Some("htop"));
        assert_eq!(
            tree.skipped,
            [
                "mosh: its jump host isn't imported",
                "ibm: Ásbrú's IBM 3270/5250 connections aren't supported",
                "rtty: Ásbrú's Serial (remote-tty) connections aren't supported",
                "lost: its folder isn't in the file, so it goes at the top",
                "loop: its folder isn't in the file, so it goes at the top",
                "k: its folder isn't in the file, so it goes at the top",
                "nohost: it has no host",
                "noline: its serial line isn't set",
                "badport: its port ssh isn't a port number",
                "nomethod: it doesn't say its method",
            ]
        );
    }

    #[test]
    fn exports_have_their_nodes_at_the_top() {
        let text = "---\n__PAC__EXPORTED__:\n  children:\n    x: 1\nx:\n  name: web\n  parent: __PAC__EXPORTED__\n  \
            method: SSH\n  ip: web\n  _is_group: 0\n";
        let tree = parse(text);
        assert_eq!(names(&tree.root), ["web"]);
        assert!(tree.skipped.is_empty());
    }

    #[test]
    fn other_text_is_reported_not_imported() {
        let bad = parse("environments: [unclosed");
        assert_eq!(bad.connection_count(), 0);
        assert!(bad.skipped[0].starts_with("The file isn't readable YAML"));
        for text in
            ["", "just text", "- a\n- b\n", "environments: 3\n", "environments:\n  x: [1, 2]\n  y: 7\n"]
        {
            let tree = parse(text);
            assert_eq!(tree.connection_count(), 0, "{text:?}");
        }
    }
}
