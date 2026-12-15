//! The connection model: what a connection is, its settings, and the folders that hold them.
//! Storage (TOML files) and the UI both work on these types.

use serde::{Deserialize, Serialize};

use crate::tunnel::Tunnel;

/// How a connection talks to its host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    /// A shell on this computer.
    #[default]
    Local,
    Ssh,
    Telnet,
    Serial,
    Mosh,
    Rdp,
    Vnc,
    Ftp,
    Docker,
    Kubernetes,
}

impl Protocol {
    /// Every protocol, in the order menus show them.
    pub const ALL: [Protocol; 10] = [
        Protocol::Local,
        Protocol::Ssh,
        Protocol::Telnet,
        Protocol::Serial,
        Protocol::Mosh,
        Protocol::Rdp,
        Protocol::Vnc,
        Protocol::Ftp,
        Protocol::Docker,
        Protocol::Kubernetes,
    ];

    /// The name people see.
    pub fn label(self) -> &'static str {
        PROTOCOL_INFO[self.index()].0
    }

    /// The usual port, if the protocol uses one.
    pub fn default_port(self) -> Option<u16> {
        PROTOCOL_INFO[self.index()].1
    }

    /// Whether this version of Hostdeck can open it yet.
    pub fn is_available(self) -> bool {
        self != Protocol::Rdp
    }

    /// Its place in [`Protocol::ALL`].
    pub fn index(self) -> usize {
        Protocol::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }
}

/// Label and default port, in the order of [`Protocol::ALL`].
const PROTOCOL_INFO: [(&str, Option<u16>); 10] = [
    ("Local shell", None),
    ("SSH", Some(22)),
    ("Telnet", Some(23)),
    ("Serial", None),
    ("Mosh", Some(22)),
    ("RDP", Some(3389)),
    ("VNC", Some(5900)),
    ("FTP", Some(21)),
    ("Docker", None),
    ("Kubernetes", None),
];

/// Settings a connection can set itself or inherit from its folders. `None` means "inherit".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// A private key file (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity_file: Option<String>,
    /// A jump host, `[user@]host[:port]`, or several separated by commas (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jump: Option<String>,
    /// The program to run instead of the default shell (local), or in the container.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The folder to start in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<String>,
    /// A proxy to reach the host (or the first jump host) through: `socks5://host:port`,
    /// `http://host:port`, or `none` to ignore the default (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    /// The id of the credential profile that supplies the user, key and password (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credentials: Option<String>,
    /// Seconds of silence before a keepalive is sent; 0 turns keepalives off (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keepalive: Option<u32>,
    /// Connect again by itself when the connection drops (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reconnect: Option<bool>,
    /// Let remote programs open windows on this display (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x11: Option<bool>,
    /// Let the server use this computer's SSH agent (SSH).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward_agent: Option<bool>,
    /// Bits per second (serial).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baud: Option<u32>,
    /// Data bits, parity and stop bits, such as `8N1` (serial).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial_format: Option<String>,
    /// `none`, `hardware` (RTS/CTS) or `software` (XON/XOFF) (serial).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_control: Option<String>,
    /// The namespace of the pod (Kubernetes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// The kubeconfig context to use (Kubernetes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kube_context: Option<String>,
    /// The container in the pod (Kubernetes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// Encryption for FTP: `explicit` (the default), `implicit` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ftp_security: Option<String>,
    /// Watch only: keys and pointer aren't sent (VNC).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_only: Option<bool>,
    /// Scale the remote screen to the tab, rather than show it at its own size (VNC).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_to_window: Option<bool>,
}

impl Settings {
    /// These settings, with every unset value taken from `parent`.
    pub fn inherit(&self, parent: &Settings) -> Settings {
        Settings {
            host: self.host.clone().or_else(|| parent.host.clone()),
            port: self.port.or(parent.port),
            user: self.user.clone().or_else(|| parent.user.clone()),
            identity_file: self.identity_file.clone().or_else(|| parent.identity_file.clone()),
            jump: self.jump.clone().or_else(|| parent.jump.clone()),
            command: self.command.clone().or_else(|| parent.command.clone()),
            working_dir: self.working_dir.clone().or_else(|| parent.working_dir.clone()),
            proxy: self.proxy.clone().or_else(|| parent.proxy.clone()),
            credentials: self.credentials.clone().or_else(|| parent.credentials.clone()),
            keepalive: self.keepalive.or(parent.keepalive),
            reconnect: self.reconnect.or(parent.reconnect),
            x11: self.x11.or(parent.x11),
            forward_agent: self.forward_agent.or(parent.forward_agent),
            baud: self.baud.or(parent.baud),
            serial_format: self.serial_format.clone().or_else(|| parent.serial_format.clone()),
            flow_control: self.flow_control.clone().or_else(|| parent.flow_control.clone()),
            namespace: self.namespace.clone().or_else(|| parent.namespace.clone()),
            kube_context: self.kube_context.clone().or_else(|| parent.kube_context.clone()),
            container: self.container.clone().or_else(|| parent.container.clone()),
            ftp_security: self.ftp_security.clone().or_else(|| parent.ftp_security.clone()),
            view_only: self.view_only.or(parent.view_only),
            scale_to_window: self.scale_to_window.or(parent.scale_to_window),
        }
    }
}

/// One saved connection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Connection {
    /// Stable and unique; empty until the store gives it one.
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub favourite: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub settings: Settings,
    /// Port forwards that run over this connection (SSH), started from the tunnel manager.
    #[serde(rename = "tunnel", skip_serializing_if = "Vec::is_empty")]
    pub tunnels: Vec<Tunnel>,
}

impl Connection {
    /// A new, unsaved connection.
    pub fn new(name: &str, protocol: Protocol) -> Connection {
        Connection { name: name.to_string(), protocol, ..Connection::default() }
    }

    /// `user@host:port` as far as it is known, for second lines and tooltips.
    pub fn address(&self, settings: &Settings) -> String {
        let host = settings.host.as_deref().unwrap_or_default();
        let user = settings.user.as_deref().map(|u| format!("{u}@")).unwrap_or_default();
        let port = settings
            .port
            .filter(|p| Some(*p) != self.protocol.default_port())
            .map(|p| format!(":{p}"))
            .unwrap_or_default();
        format!("{user}{host}{port}")
    }
}

/// A folder of connections and other folders. Its settings pass down to everything inside.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub settings: Settings,
    pub folders: Vec<Folder>,
    pub connections: Vec<Connection>,
}

impl Folder {
    /// A new, empty folder.
    pub fn new(name: &str) -> Folder {
        Folder { name: name.to_string(), ..Folder::default() }
    }

    /// Sorts folders and connections by name (case-insensitive), all the way down.
    pub fn sort(&mut self) {
        self.folders.sort_by_key(|f| f.name.to_lowercase());
        self.connections.sort_by_key(|c| c.name.to_lowercase());
        self.folders.iter_mut().for_each(Folder::sort);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_host(host: &str) -> Settings {
        Settings { host: Some(host.into()), ..Settings::default() }
    }

    #[test]
    fn own_values_win_and_gaps_are_inherited() {
        let own = Settings { user: Some("me".into()), ..with_host("a") };
        let parent = Settings { port: Some(2222), ..with_host("b") };
        let merged = own.inherit(&parent);
        assert_eq!(merged.host.as_deref(), Some("a"));
        assert_eq!(merged.user.as_deref(), Some("me"));
        assert_eq!(merged.port, Some(2222));
    }

    #[test]
    fn protocols_have_labels_ports_and_indexes() {
        assert_eq!(Protocol::Ssh.label(), "SSH");
        assert_eq!(Protocol::Rdp.default_port(), Some(3389));
        assert_eq!(Protocol::Local.default_port(), None);
        assert!(Protocol::ALL.iter().enumerate().all(|(i, p)| p.index() == i));
        assert!(Protocol::Local.is_available() && Protocol::Telnet.is_available());
        assert!(!Protocol::Rdp.is_available() && Protocol::Vnc.is_available());
    }

    #[test]
    fn address_leaves_out_what_is_unknown_or_usual() {
        let c = Connection::new("x", Protocol::Ssh);
        let s = Settings { user: Some("root".into()), port: Some(22), ..with_host("h") };
        assert_eq!(c.address(&s), "root@h");
        assert_eq!(c.address(&Settings { port: Some(2200), ..with_host("h") }), "h:2200");
        assert_eq!(c.address(&Settings::default()), "");
    }

    #[test]
    fn sort_orders_by_name_ignoring_case() {
        let mut f = Folder::new("root");
        f.connections = vec![Connection::new("b", Protocol::Ssh), Connection::new("A", Protocol::Ssh)];
        f.folders = vec![Folder::new("z"), Folder::new("Y")];
        f.sort();
        assert_eq!(f.connections[0].name, "A");
        assert_eq!(f.folders[0].name, "Y");
    }
}
