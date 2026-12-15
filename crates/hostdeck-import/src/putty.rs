//! PuTTY's saved sessions, in two forms: the files in `~/.putty/sessions` (one per session,
//! named after it with `%XX` escapes, holding `Key=Value` lines), and a Windows registry
//! export (`.reg`) of `HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions`.
//!
//! SSH, Telnet and serial sessions are read: `HostName` (a `user@` in front of the host is
//! the user, as PuTTY reads it), `PortNumber`, `UserName`, `PublicKeyFile` (SSH), the proxy
//! when `ProxyMethod` is SOCKS 5 or HTTP (SSH), and `SerialLine`, `SerialSpeed`, the line
//! format and the flow control (serial). The numbers mean what PuTTY's `settings.c` and
//! `putty.h` say, and a missing serial setting takes PuTTY's default. PuTTY has no folders,
//! and its `Default Settings` aren't a session. PuTTY doesn't save login passwords; a saved
//! proxy password is reported, not imported.

use hostdeck_core::model::{Connection, Protocol, Settings};

use crate::ini::{self, Section};
use crate::text::address;
use crate::tree::{ImportedTree, secret_skipped};

/// The registry key whose sub-keys are the sessions.
const REGISTRY_KEY: &str = "HKEY_CURRENT_USER\\Software\\SimonTatham\\PuTTY\\Sessions\\";

/// PuTTY's defaults for new sessions, which aren't imported.
const DEFAULT_SETTINGS: &str = "Default Settings";

const PROTOCOLS: [(&str, Protocol); 3] =
    [("ssh", Protocol::Ssh), ("telnet", Protocol::Telnet), ("serial", Protocol::Serial)];

/// `SerialParity`: `SER_PAR_NONE`, `SER_PAR_ODD`, `SER_PAR_EVEN` (mark and space are left out).
const PARITY: [(&str, char); 3] = [("0", 'N'), ("1", 'O'), ("2", 'E')];

/// `SerialStopHalfbits`: stop bits in halves (1.5 is left out).
const STOP_BITS: [(&str, char); 2] = [("2", '1'), ("4", '2')];

/// `SerialFlowControl`: `SER_FLOW_NONE`, `SER_FLOW_XONXOFF`, `SER_FLOW_RTSCTS` (DSR/DTR is
/// left out), as Hostdeck's words.
const FLOW: [(&str, &str); 3] = [("0", "none"), ("1", "software"), ("2", "hardware")];

const LINE_FORMAT_NOTE: &str = "its line format isn't imported (Hostdeck has 5 to 8 data bits, no, odd or even parity, 1 or 2 stop bits)";

/// `ProxyMethod`: `PROXY_SOCKS5` and `PROXY_HTTP`, the ones Hostdeck has.
const PROXIES: [(&str, &str); 2] = [("2", "socks5"), ("3", "http")];

/// Whether the text is a registry export with PuTTY's sessions.
pub fn looks_like_registry(text: &str) -> bool {
    text.contains("SimonTatham\\PuTTY")
}

/// Whether the text is one of PuTTY's session files: it has `HostName=` and `Protocol=` lines.
pub fn looks_like_session(text: &str) -> bool {
    let has = |key: &str| text.lines().any(|line| line.trim_start().starts_with(key));
    has("HostName=") && has("Protocol=")
}

/// Reads a registry export, or else one session file, which `file_name` names.
pub fn parse(file_name: &str, text: &str) -> ImportedTree {
    let mut tree = ImportedTree::default();
    if looks_like_registry(text) {
        ini::parse(text).iter().filter_map(registry_session).for_each(|s| read_session(&s, &mut tree));
    } else if let Some(mut session) = ini::parse(text).into_iter().next() {
        let base = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
        session.name = unescape(base);
        read_session(&session, &mut tree);
    }
    tree
}

/// A registry section that is a session, with its keys and values made plain.
fn registry_session(section: &Section) -> Option<Section> {
    let name = section.name.strip_prefix(REGISTRY_KEY).filter(|name| !name.contains('\\'))?;
    let entries = section.entries.iter().filter_map(|(key, value)| {
        let key = key.strip_prefix('"')?.strip_suffix('"')?;
        Some((key.to_string(), registry_value(value)?))
    });
    Some(Section { name: unescape(name), entries: entries.collect() })
}

/// `"text"` with `\` escapes, or `dword:` and eight hex digits; other kinds aren't needed.
fn registry_value(value: &str) -> Option<String> {
    if let Some(hex) = value.strip_prefix("dword:") {
        return u32::from_str_radix(hex, 16).ok().map(|n| n.to_string());
    }
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut text = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        text.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
    }
    Some(text)
}

/// A session name with PuTTY's `%XX` escapes undone.
fn unescape(name: &str) -> String {
    let mut out = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        match (first, hex_byte(tail)) {
            (b'%', Some(byte)) => {
                out.push(byte);
                rest = &tail[2..];
            }
            _ => {
                out.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The byte that two hex digits at the start of `bytes` stand for.
fn hex_byte(bytes: &[u8]) -> Option<u8> {
    let pair = bytes.get(..2).filter(|p| p.iter().all(u8::is_ascii_hexdigit))?;
    u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()
}

fn read_session(session: &Section, tree: &mut ImportedTree) {
    if session.name == DEFAULT_SETTINGS {
        return;
    }
    let mut reader = Reader { session, notes: Vec::new() };
    match reader.connection() {
        Ok(connection) => tree.add(&[], connection),
        Err(why) => reader.notes = vec![format!("{}: {why}", session.name)],
    }
    reader.notes.into_iter().for_each(|line| tree.skip(line));
}

/// Reads one session, noting what it leaves out.
struct Reader<'a> {
    session: &'a Section,
    notes: Vec<String>,
}

impl Reader<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.session.get(key)
    }

    fn note(&mut self, why: &str) {
        self.notes.push(format!("{}: {why}", self.session.name));
    }

    fn connection(&mut self) -> Result<Connection, String> {
        let protocol = self.get("Protocol").ok_or("it doesn't say its protocol")?;
        let protocol = lookup(&PROTOCOLS, protocol)
            .ok_or_else(|| format!("PuTTY's {protocol} sessions aren't supported"))?;
        let mut connection = Connection::new(&self.session.name, protocol);
        connection.settings = match protocol {
            Protocol::Serial => self.serial()?,
            _ => self.network(protocol)?,
        };
        self.proxy_notes(&connection.settings);
        Ok(connection)
    }

    fn network(&self, protocol: Protocol) -> Result<Settings, String> {
        let (user, host) = split_user(self.get("HostName").unwrap_or_default());
        if host.is_empty() {
            return Err("it has no host name".into());
        }
        let mut settings = Settings {
            host: Some(host.to_string()),
            port: self.port()?,
            user: self.get("UserName").or(user).map(String::from),
            ..Settings::default()
        };
        if protocol == Protocol::Ssh {
            settings.identity_file = self.get("PublicKeyFile").map(String::from);
            settings.proxy = self.proxy();
        }
        Ok(settings)
    }

    fn number(&self, key: &str) -> Result<Option<u32>, String> {
        let value = self.get(key);
        value.map(|v| v.parse::<u32>().map_err(|_| format!("its {key} {v} isn't a number"))).transpose()
    }

    fn port(&self) -> Result<Option<u16>, String> {
        let port = self.number("PortNumber")?.filter(|p| *p != 0);
        port.map(|p| u16::try_from(p).map_err(|_| format!("its port {p} is too big"))).transpose()
    }

    /// The proxy URL for SOCKS 5 and HTTP proxies.
    fn proxy(&self) -> Option<String> {
        let scheme = lookup(&PROXIES, self.get("ProxyMethod")?)?;
        let host = self.get("ProxyHost")?;
        Some(format!("{scheme}://{}", address("", host, self.get("ProxyPort").unwrap_or_default())))
    }

    fn proxy_notes(&mut self, settings: &Settings) {
        if self.get("ProxyPassword").is_some() {
            self.notes.push(secret_skipped(&self.session.name));
        }
        if self.get("ProxyMethod").is_some_and(|m| m != "0") && settings.proxy.is_none() {
            self.note("its proxy isn't imported (Hostdeck has SOCKS 5 and HTTP proxies for SSH)");
        }
    }

    fn serial(&mut self) -> Result<Settings, String> {
        let device = self.get("SerialLine").ok_or("it has no serial line")?.to_string();
        Ok(Settings {
            host: Some(device),
            baud: self.number("SerialSpeed")?,
            serial_format: self.line_format(),
            flow_control: self.flow(),
            ..Settings::default()
        })
    }

    /// Data bits, parity and stop bits, such as `8N1`.
    fn line_format(&mut self) -> Option<String> {
        let data = self.get("SerialDataBits").unwrap_or("8");
        let parity = lookup(&PARITY, self.get("SerialParity").unwrap_or("0"));
        let stop = lookup(&STOP_BITS, self.get("SerialStopHalfbits").unwrap_or("2"));
        match (data, parity, stop) {
            ("5" | "6" | "7" | "8", Some(parity), Some(stop)) => Some(format!("{data}{parity}{stop}")),
            _ => {
                self.note(LINE_FORMAT_NOTE);
                None
            }
        }
    }

    fn flow(&mut self) -> Option<String> {
        let flow = lookup(&FLOW, self.get("SerialFlowControl").unwrap_or("1"));
        if flow.is_none() {
            self.note("its flow control isn't imported (Hostdeck has none, RTS/CTS and XON/XOFF)");
        }
        flow.map(String::from)
    }
}

/// `user@host` as PuTTY reads it: the user is before the last `@`.
fn split_user(text: &str) -> (Option<&str>, &str) {
    match text.rsplit_once('@') {
        Some((user, host)) => (Some(user).filter(|u| !u.is_empty()), host),
        None => (None, text),
    }
}

fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    table.iter().find(|(k, _)| *k == key).map(|(_, value)| *value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGISTRY: &str = r#"Windows Registry Editor Version 5.00

[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions]

[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\Default%20Settings]
"HostName"=""
"Protocol"="ssh"

[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\web%201]
"HostName"="web1.example.com"
"PortNumber"=dword:000008ae
"Protocol"="ssh"
"UserName"="deploy"
"PublicKeyFile"="C:\\Users\\me\\.ssh\\web \"1\".ppk"
"ProxyMethod"=dword:00000002
"ProxyHost"="fe80::9"
"ProxyPort"=dword:00000438
"ProxyPassword"="hunter2"

[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\switch]
"HostName"="admin@10.0.0.2"
"PortNumber"=dword:00000017
"Protocol"="telnet"
"ProxyMethod"=dword:00000005
"Colour0"=hex:01,02

[HKEY_CURRENT_USER\Software\SimonTatham\PuTTY\Sessions\old]
"HostName"="old"
"Protocol"="rlogin"
"#;

    fn names(tree: &ImportedTree) -> Vec<&str> {
        tree.root.connections.iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn registry_sessions_are_read() {
        let tree = parse("putty.reg", REGISTRY);
        assert_eq!(names(&tree), ["web 1", "switch"]);
        assert!(tree.root.folders.is_empty());
        let web = &tree.root.connections[0];
        let s = &web.settings;
        assert_eq!(
            (web.protocol, s.host.as_deref(), s.port),
            (Protocol::Ssh, Some("web1.example.com"), Some(2222))
        );
        assert_eq!(s.user.as_deref(), Some("deploy"));
        assert_eq!(s.identity_file.as_deref(), Some("C:\\Users\\me\\.ssh\\web \"1\".ppk"));
        assert_eq!(s.proxy.as_deref(), Some("socks5://[fe80::9]:1080"));
        let switch = &tree.root.connections[1];
        let s = &switch.settings;
        assert_eq!(
            (switch.protocol, s.host.as_deref(), s.port),
            (Protocol::Telnet, Some("10.0.0.2"), Some(23))
        );
        assert_eq!((s.user.as_deref(), s.proxy.as_deref()), (Some("admin"), None));
        assert_eq!(
            tree.skipped,
            [
                "web 1: its saved password isn't imported",
                "switch: its proxy isn't imported (Hostdeck has SOCKS 5 and HTTP proxies for SSH)",
                "old: PuTTY's rlogin sessions aren't supported",
            ]
        );
    }

    #[test]
    fn session_files_are_named_by_their_file() {
        let text =
            "HostName=db\nPortNumber=22\nProtocol=ssh\nProxyMethod=3\nProxyHost=proxy\nProxyPort=8080\n";
        let tree = parse("/u/me/.putty/sessions/db%20%28main%29", text);
        assert_eq!(names(&tree), ["db (main)"]);
        assert_eq!(tree.root.connections[0].settings.proxy.as_deref(), Some("http://proxy:8080"));
        assert!(tree.skipped.is_empty());
        assert!(parse("Default%20Settings", "HostName=\nProtocol=ssh\n").skipped.is_empty());
    }

    #[test]
    fn serial_sessions_keep_their_line() {
        let text = "Protocol=serial\nSerialLine=/dev/ttyUSB0\nSerialSpeed=115200\nSerialDataBits=7\n\
            SerialStopHalfbits=4\nSerialParity=2\nSerialFlowControl=2\n";
        let tree = parse("console", text);
        let s = &tree.root.connections[0].settings;
        assert_eq!((s.host.as_deref(), s.baud), (Some("/dev/ttyUSB0"), Some(115_200)));
        assert_eq!((s.serial_format.as_deref(), s.flow_control.as_deref()), (Some("7E2"), Some("hardware")));
        let defaults = parse("plain", "Protocol=serial\nSerialLine=/dev/ttyS0\n");
        let s = &defaults.root.connections[0].settings;
        assert_eq!((s.serial_format.as_deref(), s.flow_control.as_deref()), (Some("8N1"), Some("software")));
        let odd = parse("odd", "Protocol=serial\nSerialLine=COM1\nSerialParity=3\nSerialFlowControl=3\n");
        assert_eq!(odd.root.connections.len(), 1);
        assert_eq!(odd.skipped.len(), 2);
    }

    #[test]
    fn broken_sessions_are_reported() {
        let cases = [
            ("HostName=a\n", "x: it doesn't say its protocol"),
            ("Protocol=ssh\nHostName=me@\n", "x: it has no host name"),
            ("Protocol=ssh\nHostName=a\nPortNumber=lots\n", "x: its PortNumber lots isn't a number"),
            ("Protocol=ssh\nHostName=a\nPortNumber=70000\n", "x: its port 70000 is too big"),
            ("Protocol=serial\n", "x: it has no serial line"),
            ("\u{0}%%=[\n[x", "x: it doesn't say its protocol"),
        ];
        for (text, why) in cases {
            let tree = parse("x", text);
            assert_eq!((tree.connection_count(), tree.skipped.as_slice()), (0, [why.to_string()].as_slice()));
        }
        assert_eq!(unescape("50%%2541%zz%4"), "50%%41%zz%4");
        assert!(parse("x.reg", "SimonTatham\\PuTTY\n[x]\n\"y\"=dword:zz").skipped.is_empty());
    }
}
