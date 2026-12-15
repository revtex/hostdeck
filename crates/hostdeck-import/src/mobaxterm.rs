//! MobaXterm's sessions: an exported `.mxtsessions` file, or the bookmark sections of
//! `MobaXterm.ini`.
//!
//! Each `[Bookmarks]` or `[Bookmarks_N]` section is a folder; `SubRep` is its path, with `\`
//! between folder names. Its other lines are sessions, `name=#icon#fields#…`, where the
//! fields are `%`-separated and the first one is the session type. MobaXterm doesn't document
//! the format, so only the fields these sources agree on are read:
//! - Ruzgfpegk's study of the format (MobaXterm 23.6):
//!   <https://gist.github.com/Ruzgfpegk/ab597838e4abbe8de30d7224afd062ea>: the folders, the
//!   escapes, and the SSH, RDP, VNC and SFTP fields;
//! - RustConn's importer, `rustconn-core/src/import/mobaxterm.rs` in
//!   <https://github.com/totoshko88/RustConn>: the type numbers, and the host, port and user of
//!   Telnet, FTP and Mosh sessions.
//!
//! Every session gets its host and port, and its user where it has one; SSH also its key file,
//! jump hosts and a SOCKS 5 or HTTP proxy, and SFTP (an SSH connection here, whose files page
//! does SFTP) its key file. Serial sessions keep only a standard speed: the sources disagree
//! on how the port is stored, and it is a Windows COM port anyway. MobaXterm keeps saved
//! passwords in its own encrypted store, which isn't read.

use hostdeck_core::model::{Connection, Protocol, Settings};

use crate::ini::{self, Section};
use crate::text::address;
use crate::tree::{ImportedTree, secret_skipped};

/// Where a session type keeps what is read; the host is field 1 and the port field 2.
#[derive(Clone, Copy)]
struct Layout {
    protocol: Protocol,
    user: Option<usize>,
    key_file: Option<usize>,
    /// The proxy type field; `0` is no proxy.
    proxy: Option<usize>,
}

const fn layout(protocol: Protocol, user: Option<usize>, key_file: Option<usize>) -> Layout {
    Layout { protocol, user, key_file, proxy: None }
}

const SSH: &str = "0";
const SFTP: &str = "7";
const SERIAL: &str = "8";

/// The session types Hostdeck has, by number (serial is read on its own).
const LAYOUTS: [(&str, Layout); 7] = [
    (SSH, Layout { proxy: Some(19), ..layout(Protocol::Ssh, Some(3), Some(14)) }),
    ("1", layout(Protocol::Telnet, None, None)),
    ("4", layout(Protocol::Rdp, Some(3), None)),
    ("5", Layout { proxy: Some(13), ..layout(Protocol::Vnc, None, None) }),
    ("6", layout(Protocol::Ftp, Some(3), None)),
    (SFTP, Layout { proxy: Some(10), ..layout(Protocol::Ssh, Some(3), Some(9)) }),
    ("12", layout(Protocol::Mosh, Some(3), None)),
];

/// The session types Hostdeck doesn't have, for the report.
const OTHER_TYPES: [(&str, &str); 8] = [
    ("2", "Rsh"),
    ("3", "XDMCP"),
    ("9", "file browser"),
    ("10", "shell"),
    ("11", "browser"),
    ("13", "AWS S3"),
    ("14", "WSL"),
    ("15", "other"),
];

/// Serial speeds that read the same whichever way the field is stored.
const SPEEDS: [u32; 10] = [1200, 2400, 4800, 9600, 19_200, 38_400, 57_600, 115_200, 230_400, 460_800];

/// What MobaXterm writes in place of characters that have a meaning in the file.
const ESCAPES: [(&str, &str); 7] = [
    ("__PERCENT__", "%"),
    ("__DIEZE__", "#"),
    ("__EQUAL__", "="),
    ("__PTVIRG__", ";"),
    ("__DBLQUO__", "\""),
    ("__PIPE__", "|"),
    ("_CurrentDrive_", "C:"),
];

/// Sections of `MobaXterm.ini` that hold saved passwords.
const SECRET_SECTIONS: [&str; 2] = ["Passwords", "Credentials"];

/// Whether the text has MobaXterm's bookmark sections.
pub fn looks_like(text: &str) -> bool {
    text.contains("[Bookmarks")
}

/// Reads the text of a `.mxtsessions` file or of `MobaXterm.ini`.
pub fn parse(text: &str) -> ImportedTree {
    let mut tree = ImportedTree::default();
    for section in ini::parse(text) {
        if is_folder(&section.name) {
            read_folder(&section, &mut tree);
        } else if SECRET_SECTIONS.contains(&section.name.as_str()) && !section.entries.is_empty() {
            tree.skip("MobaXterm's saved passwords aren't imported".into());
        }
    }
    tree
}

fn is_folder(name: &str) -> bool {
    name == "Bookmarks" || name.strip_prefix("Bookmarks_").is_some_and(|n| n.parse::<u32>().is_ok())
}

fn read_folder(section: &Section, tree: &mut ImportedTree) {
    let subrep = section.entries.iter().find(|(key, _)| key == "SubRep").map(|(_, v)| v.as_str());
    let path: Vec<String> =
        subrep.unwrap_or_default().split('\\').filter(|n| !n.trim().is_empty()).map(unescape).collect();
    tree.add_folder(&path);
    for (key, value) in section.entries.iter().filter(|(key, _)| key != "SubRep" && key != "ImgNum") {
        let read = session(&unescape(key), value);
        read.notes.into_iter().for_each(|line| tree.skip(line));
        if let Some(connection) = read.connection {
            tree.add(&path, connection);
        }
    }
}

fn unescape(text: &str) -> String {
    ESCAPES.iter().fold(text.trim().to_string(), |text, (escape, plain)| text.replace(escape, plain))
}

/// One session line read: the connection if there is one, and what was left out.
struct Read {
    connection: Option<Connection>,
    notes: Vec<String>,
}

fn session(name: &str, value: &str) -> Read {
    let group = value.split('#').nth(2).unwrap_or_default();
    let fields: Vec<String> = group.split('%').map(unescape).collect();
    match connection(name, &fields) {
        Ok(connection) => Read { notes: notes(&connection, &fields), connection: Some(connection) },
        Err(why) => Read { connection: None, notes: vec![format!("{name}: {why}")] },
    }
}

/// A field that isn't empty.
fn field(fields: &[String], index: usize) -> Option<&str> {
    fields.get(index).map(String::as_str).filter(|f| !f.is_empty())
}

fn connection(name: &str, fields: &[String]) -> Result<Connection, String> {
    let kind = field(fields, 0).ok_or("it isn't a MobaXterm session")?;
    if kind == SERIAL {
        return Ok(serial(name, fields));
    }
    let layout = layout_of(kind).ok_or_else(|| unsupported(kind))?;
    let mut connection = Connection::new(name, layout.protocol);
    connection.settings = Settings {
        host: Some(field(fields, 1).ok_or("it has no host")?.to_string()),
        port: port(fields)?,
        user: layout.user.and_then(|i| field(fields, i)).filter(|u| *u != "<default>").map(String::from),
        identity_file: layout.key_file.and_then(|i| field(fields, i)).map(String::from),
        jump: jump(fields).filter(|_| kind == SSH),
        proxy: proxy(fields).filter(|_| kind == SSH),
        ..Settings::default()
    };
    Ok(connection)
}

fn layout_of(kind: &str) -> Option<Layout> {
    LAYOUTS.iter().find(|(number, _)| *number == kind).map(|(_, layout)| *layout)
}

fn unsupported(kind: &str) -> String {
    match OTHER_TYPES.iter().find(|(number, _)| *number == kind) {
        Some((_, label)) => format!("MobaXterm's {label} sessions aren't supported"),
        None => format!("MobaXterm's session type {kind} isn't known"),
    }
}

fn port(fields: &[String]) -> Result<Option<u16>, String> {
    let port = field(fields, 2);
    port.map(|p| p.parse::<u16>().map_err(|_| format!("its port {p} isn't a port number"))).transpose()
}

/// The SSH gateways (fields 8, 9 and 10: hosts, ports and users, `|` between gateways).
fn jump(fields: &[String]) -> Option<String> {
    let list = |index: usize| -> Vec<&str> { field(fields, index).unwrap_or_default().split('|').collect() };
    let (hosts, ports, users) = (list(8), list(9), list(10));
    let jumps: Vec<String> = (0..hosts.len())
        .filter(|i| !hosts[*i].is_empty())
        .map(|i| address(nth(&users, i), hosts[i], nth(&ports, i)))
        .collect();
    (!jumps.is_empty()).then(|| jumps.join(","))
}

fn nth<'a>(list: &[&'a str], index: usize) -> &'a str {
    list.get(index).copied().unwrap_or_default()
}

/// The SSH proxy (fields 19, 20 and 21: type, host and port) if it is SOCKS 5 or HTTP.
fn proxy(fields: &[String]) -> Option<String> {
    let scheme = match field(fields, 19)? {
        "2" => "socks5",
        "3" => "http",
        _ => return None,
    };
    let host = field(fields, 20)?;
    Some(format!("{scheme}://{}", address("", host, field(fields, 21).unwrap_or_default())))
}

fn serial(name: &str, fields: &[String]) -> Connection {
    let mut connection = Connection::new(name, Protocol::Serial);
    let speed = field(fields, 2).and_then(|s| s.parse::<u32>().ok());
    connection.settings.baud = speed.filter(|s| SPEEDS.contains(s));
    connection
}

/// Whether the session has a proxy that wasn't imported.
fn proxy_dropped(connection: &Connection, fields: &[String]) -> bool {
    let layout = field(fields, 0).and_then(layout_of);
    let proxy_type = layout.and_then(|layout| field(fields, layout.proxy?));
    proxy_type.is_some_and(|t| t != "0") && connection.settings.proxy.is_none()
}

/// What an imported session leaves out.
fn notes(connection: &Connection, fields: &[String]) -> Vec<String> {
    let name = &connection.name;
    let mut notes = Vec::new();
    if field(fields, 0) == Some(SERIAL) {
        notes.push(format!("{name}: its serial port isn't imported, so set the device by hand"));
    }
    if field(fields, 0) == Some(SFTP) && field(fields, 14).is_some() {
        notes.push(secret_skipped(name));
    }
    if proxy_dropped(connection, fields) {
        notes.push(format!(
            "{name}: its proxy isn't imported (Hostdeck has SOCKS 5 and HTTP proxies for SSH)"
        ));
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session value as MobaXterm writes it, with the given fields set and the rest empty.
    fn line(icon: &str, set: &[(usize, &str)]) -> String {
        let mut fields = vec![String::new(); 35];
        for (index, value) in set {
            fields[*index] = value.to_string();
        }
        format!(" #{icon}#{}#MobaFont%10%0#0# #-1", fields.join("%"))
    }

    fn sample() -> String {
        let ssh = line(
            "109",
            &[
                (0, "0"),
                (1, "web1"),
                (2, "2222"),
                (3, "deploy"),
                (8, "gw1__PIPE__fe80::2"),
                (9, "22__PIPE__2200"),
            ],
        );
        let key = line(
            "109",
            &[(0, "0"), (1, "db"), (3, "<default>"), (10, "ops"), (14, "_CurrentDrive_\\keys\\db.ppk")],
        );
        let proxied = line("109", &[(0, "0"), (1, "p"), (19, "2"), (20, "socks"), (21, "1080")]);
        let sftp =
            line("140", &[(0, "7"), (1, "files"), (2, "22"), (3, "me"), (9, "/k"), (10, "3"), (14, "x")]);
        format!(
            "[Bookmarks]\r\nSubRep=\r\nImgNum=42\r\nweb 1={ssh}\r\nkey={key}\r\nproxied={proxied}\r\n\
             [Bookmarks_1]\r\nSubRep=Lab\\Desks\r\nImgNum=41\r\n\
             desk=#91#4%10.0.0.9%3390%CORP\\ann%0%0%0%0%%%0%\r\n\
             vnc=#128#5%fe80::5%5901%-1%0%%%%%%0%0%%1%proxy%1080\r\n\
             tel=#98#1%switch%23%%%\r\nftp=#130#6%ftp.example.com%21%anon\r\nmosh=#145#12%m%22%me\r\n\
             sftp={sftp}\r\n\
             [Bookmarks_2]\r\nSubRep=Empty\r\nImgNum=41\r\n\
             [Bookmarks_3]\r\nSubRep=Other\r\nImgNum=41\r\n\
             com=#131#8%2%115200%3%0%0%0\r\nodd=#131#8%1%7\r\nwsl=#151#14%\r\nnew=#1#99%x\r\nbad=nothing\r\n\
             nohost=#109#0%%22\r\nport=#109#0%h%ssh\r\n\
             [Passwords]\r\nweb1=encrypted\r\n"
        )
    }

    #[test]
    fn folders_come_from_subrep() {
        let tree = parse(&sample());
        let names: Vec<_> = tree.root.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Lab", "Empty", "Other"]);
        assert_eq!(tree.root.folders[0].folders[0].name, "Desks");
        assert_eq!(tree.root.connections.len(), 3);
        assert_eq!(tree.root.folders[0].folders[0].connections.len(), 6);
        assert!(tree.root.folders[1].connections.is_empty());
    }

    #[test]
    fn ssh_sessions_keep_users_keys_jumps_and_proxies() {
        let tree = parse(&sample());
        let web = &tree.root.connections[0];
        let s = &web.settings;
        assert_eq!((web.name.as_str(), web.protocol), ("web 1", Protocol::Ssh));
        assert_eq!(
            (s.host.as_deref(), s.port, s.user.as_deref()),
            (Some("web1"), Some(2222), Some("deploy"))
        );
        assert_eq!(s.jump.as_deref(), Some("gw1:22,[fe80::2]:2200"));
        let key = &tree.root.connections[1].settings;
        assert_eq!((key.user.as_deref(), key.port), (None, None));
        assert_eq!(key.identity_file.as_deref(), Some("C:\\keys\\db.ppk"));
        assert_eq!(key.jump, None);
        assert_eq!(tree.root.connections[2].settings.proxy.as_deref(), Some("socks5://socks:1080"));
    }

    #[test]
    fn each_type_maps_to_its_protocol() {
        let tree = parse(&sample());
        let desks = &tree.root.folders[0].folders[0].connections;
        let summary: Vec<_> = desks
            .iter()
            .map(|c| (c.protocol, c.settings.host.as_deref(), c.settings.port, c.settings.user.as_deref()))
            .collect();
        assert_eq!(
            summary,
            [
                (Protocol::Rdp, Some("10.0.0.9"), Some(3390), Some("CORP\\ann")),
                (Protocol::Vnc, Some("fe80::5"), Some(5901), None),
                (Protocol::Telnet, Some("switch"), Some(23), None),
                (Protocol::Ftp, Some("ftp.example.com"), Some(21), Some("anon")),
                (Protocol::Mosh, Some("m"), Some(22), Some("me")),
                (Protocol::Ssh, Some("files"), Some(22), Some("me")),
            ]
        );
        assert_eq!(desks[5].settings.identity_file.as_deref(), Some("/k"));
        let serial = &tree.root.folders[2].connections;
        assert_eq!((serial[0].protocol, serial[0].settings.baud), (Protocol::Serial, Some(115_200)));
        assert_eq!((serial[1].settings.baud, serial[1].settings.host.as_deref()), (None, None));
    }

    #[test]
    fn what_isnt_imported_is_reported() {
        let tree = parse(&sample());
        assert_eq!(
            tree.skipped,
            [
                "vnc: its proxy isn't imported (Hostdeck has SOCKS 5 and HTTP proxies for SSH)",
                "sftp: its saved password isn't imported",
                "sftp: its proxy isn't imported (Hostdeck has SOCKS 5 and HTTP proxies for SSH)",
                "com: its serial port isn't imported, so set the device by hand",
                "odd: its serial port isn't imported, so set the device by hand",
                "wsl: MobaXterm's WSL sessions aren't supported",
                "new: MobaXterm's session type 99 isn't known",
                "bad: it isn't a MobaXterm session",
                "nohost: it has no host",
                "port: its port ssh isn't a port number",
                "MobaXterm's saved passwords aren't imported",
            ]
        );
    }

    #[test]
    fn garbage_imports_nothing() {
        for text in
            ["", "[Bookmarks", "[Bookmarks]\n=#\n%=%#%#%\n", "[Bookmarks_x]\na=#1#0%h\n", "\u{0}\u{FFFD}"]
        {
            assert_eq!(parse(text).connection_count(), 0, "{text:?}");
        }
    }
}
