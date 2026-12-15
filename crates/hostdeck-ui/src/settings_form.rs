//! The settings rows the connection and folder dialogs share. An empty row (or "Folder's
//! setting") means "inherit from the folder". A connection's dialog shows only the groups its
//! protocol uses; a folder's shows them all.

use std::rc::Rc;

use adw::prelude::*;

use hostdeck_core::automation::Macro;
use hostdeck_core::credentials::CredentialProfile;
use hostdeck_core::model::{Protocol, Settings};
use hostdeck_core::proxy;

use crate::automation_rows::AutomationRows;
use crate::form::{combo, entry, group, parse_seconds, text};
use crate::key_picker::Known;
use crate::login_rows::LoginRows;
use crate::port_row::PortRow;
use crate::protocol_rows::{self, ProtocolRows};
use crate::state::State;

/// Yes/no choices that can inherit, in menu order.
const CHOICES: [(&str, Option<bool>); 3] =
    [("Folder\u{2019}s Setting", None), ("Yes", Some(true)), ("No", Some(false))];

pub struct SettingsForm {
    host: adw::EntryRow,
    port: Rc<PortRow>,
    /// Credential profile, user name and key file.
    login: Rc<LoginRows>,
    jump: adw::EntryRow,
    proxy: adw::EntryRow,
    keepalive: adw::EntryRow,
    reconnect: adw::ComboRow,
    x11: adw::ComboRow,
    forward_agent: adw::ComboRow,
    command: adw::EntryRow,
    working_dir: adw::EntryRow,
    /// Serial, Kubernetes and FTP rows.
    extra: ProtocolRows,
    /// Commands before and after, macro, log, variables, expect rules.
    automation: AutomationRows,
    /// Lists the serial ports found, for the host row.
    ports: gtk::MenuButton,
}

/// What the form offers and inherits: profiles, macros, known keys, and the folders' settings.
pub struct Context<'a> {
    pub profiles: &'a [CredentialProfile],
    pub macros: &'a [Macro],
    pub keys: Known,
    pub inherited: Settings,
}

impl Context<'_> {
    /// The context inside the folder at `folder`.
    pub fn of<'a>(state: &'a State, folder: &[String]) -> Context<'a> {
        Context {
            profiles: &state.profiles,
            macros: &state.macros,
            keys: crate::key_picker::known(state),
            inherited: state.tree.resolve(folder, &Settings::default()),
        }
    }
}

impl SettingsForm {
    pub fn new(s: &Settings, context: &Context) -> SettingsForm {
        let extra = ProtocolRows::new(s);
        SettingsForm {
            host: entry("Host", s.host.as_deref()),
            port: PortRow::new(s.port, (&context.inherited, &extra.ftp_security)),
            login: LoginRows::new(s, context),
            jump: entry("Jump Hosts (names or user@host, comma-separated)", s.jump.as_deref()),
            proxy: entry("Proxy (socks5://host:port, http://host:port or none)", s.proxy.as_deref()),
            keepalive: entry("Keepalive Seconds (0 for off)", s.keepalive.map(|k| k.to_string()).as_deref()),
            reconnect: choice_row("Reconnect When Dropped", s.reconnect),
            x11: choice_row("Forward X11 (remote windows open here)", s.x11),
            forward_agent: choice_row(
                "Forward Agent (logins from the server use your keys)",
                s.forward_agent,
            ),
            command: entry("Command", s.command.as_deref()),
            working_dir: entry("Start Folder", s.working_dir.as_deref()),
            extra,
            automation: AutomationRows::new(s, context.macros),
            ports: protocol_rows::port_picker(),
        }
    }

    /// Uses `settings` as what the folders around it set, after a move to another folder.
    pub fn set_inherited(&self, settings: Settings) {
        self.port.set_inherited(settings.clone());
        self.login.set_inherited(settings);
    }

    /// The groups to add to a page, each named after its section.
    pub fn groups(&self, note: &str) -> Vec<adw::PreferencesGroup> {
        self.host.add_suffix(&self.ports);
        protocol_rows::fill_from(&self.ports, &self.host);
        let mut groups = self.common_groups(note).to_vec();
        groups.extend(self.extra.groups());
        groups.extend(self.automation.groups());
        groups.iter().zip(protocol_rows::SECTIONS).for_each(|(g, name)| g.set_widget_name(name));
        groups
    }

    /// Shows the groups and rows `protocol` uses, and names the host row for it.
    pub fn show_for(&self, groups: &[adw::PreferencesGroup], protocol: Protocol) {
        for group in groups {
            group.set_visible(protocol_rows::uses(protocol, &group.widget_name()));
        }
        self.host.set_title(protocol_rows::host_title(protocol));
        self.port.show_for(protocol);
        self.port.row.set_visible(protocol_rows::uses(protocol, "port"));
        self.login.show_for(protocol);
        self.ports.set_visible(protocol == Protocol::Serial);
        self.extra.show_for(protocol);
        self.automation.show_for(protocol);
    }

    fn common_groups(&self, note: &str) -> [adw::PreferencesGroup; 5] {
        let address = group("Address", note, &[self.host.upcast_ref(), self.port.row.upcast_ref()]);
        let rows = [
            self.jump.upcast_ref(),
            self.proxy.upcast_ref(),
            self.keepalive.upcast_ref(),
            self.reconnect.upcast_ref(),
        ];
        let route = group("Connection", "", &rows);
        let program = group("Program", "", &[self.command.upcast_ref(), self.working_dir.upcast_ref()]);
        let note = "Forward only to servers you trust: their administrators can use what you forward.";
        let forwarding =
            group("Forwarding (SSH)", note, &[self.x11.upcast_ref(), self.forward_agent.upcast_ref()]);
        [address, self.login.group(), route, program, forwarding]
    }

    /// The settings as typed, or what is wrong with them.
    pub fn read(&self) -> Result<Settings, String> {
        let proxy = text(&self.proxy);
        proxy::parse(proxy.as_deref().unwrap_or_default())?;
        let mut settings = Settings {
            host: text(&self.host),
            port: self.port.read()?,
            jump: text(&self.jump),
            command: text(&self.command),
            working_dir: text(&self.working_dir),
            proxy,
            keepalive: parse_seconds(&self.keepalive.text())?,
            reconnect: chosen(&self.reconnect),
            x11: chosen(&self.x11),
            forward_agent: chosen(&self.forward_agent),
            ..self.login.read()
        };
        self.extra.read_into(&mut settings)?;
        self.automation.read_into(&mut settings)?;
        Ok(settings)
    }
}

pub fn choice_row(title: &str, value: Option<bool>) -> adw::ComboRow {
    let row = combo(title, &CHOICES.map(|(label, _)| label));
    row.set_selected(CHOICES.iter().position(|(_, v)| *v == value).unwrap_or(0) as u32);
    row
}

pub fn chosen(row: &adw::ComboRow) -> Option<bool> {
    CHOICES.get(row.selected() as usize).and_then(|(_, value)| *value)
}
