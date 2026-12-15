//! The settings rows the connection and folder dialogs share. An empty row (or "Folder's
//! setting") means "inherit from the folder".

use adw::prelude::*;

use hostdeck_core::credentials::CredentialProfile;
use hostdeck_core::model::Settings;
use hostdeck_core::proxy;

use crate::form::{combo, entry, group, parse_port, parse_seconds, text};

/// Yes/no choices that can inherit, in menu order.
const CHOICES: [(&str, Option<bool>); 3] =
    [("Folder\u{2019}s Setting", None), ("Yes", Some(true)), ("No", Some(false))];

pub struct SettingsForm {
    host: adw::EntryRow,
    port: adw::EntryRow,
    user: adw::EntryRow,
    credentials: adw::ComboRow,
    /// The profile id behind each choice of `credentials`; the first is "none".
    profile_ids: Vec<Option<String>>,
    identity_file: adw::EntryRow,
    jump: adw::EntryRow,
    proxy: adw::EntryRow,
    keepalive: adw::EntryRow,
    reconnect: adw::ComboRow,
    x11: adw::ComboRow,
    forward_agent: adw::ComboRow,
    command: adw::EntryRow,
    working_dir: adw::EntryRow,
}

impl SettingsForm {
    pub fn new(s: &Settings, profiles: &[CredentialProfile]) -> SettingsForm {
        let (credentials, profile_ids) = profile_row(s.credentials.as_deref(), profiles);
        SettingsForm {
            host: entry("Host", s.host.as_deref()),
            port: entry("Port", s.port.map(|p| p.to_string()).as_deref()),
            user: entry("User", s.user.as_deref()),
            identity_file: entry("Private Key File", s.identity_file.as_deref()),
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
            credentials,
            profile_ids,
        }
    }

    /// The groups to add to a page.
    pub fn groups(&self, note: &str) -> [adw::PreferencesGroup; 5] {
        let address =
            group("Address", note, &[self.host.upcast_ref(), self.port.upcast_ref(), self.user.upcast_ref()]);
        let login = group("Login", "", &[self.credentials.upcast_ref(), self.identity_file.upcast_ref()]);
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
        [address, login, route, program, forwarding]
    }

    /// The settings as typed, or what is wrong with them.
    pub fn read(&self) -> Result<Settings, String> {
        let proxy = text(&self.proxy);
        proxy::parse(proxy.as_deref().unwrap_or_default())?;
        Ok(Settings {
            host: text(&self.host),
            port: parse_port(&self.port.text())?,
            user: text(&self.user),
            identity_file: text(&self.identity_file),
            jump: text(&self.jump),
            command: text(&self.command),
            working_dir: text(&self.working_dir),
            proxy,
            credentials: self.profile_ids.get(self.credentials.selected() as usize).cloned().flatten(),
            keepalive: parse_seconds(&self.keepalive.text())?,
            reconnect: chosen(&self.reconnect),
            x11: chosen(&self.x11),
            forward_agent: chosen(&self.forward_agent),
        })
    }
}

/// The credential profile drop-down, with "none" first, and the id behind each choice.
fn profile_row(
    selected: Option<&str>,
    profiles: &[CredentialProfile],
) -> (adw::ComboRow, Vec<Option<String>>) {
    let mut labels = vec!["None (or the folder\u{2019}s)"];
    labels.extend(profiles.iter().map(|p| p.name.as_str()));
    let mut ids = vec![None];
    ids.extend(profiles.iter().map(|p| Some(p.id.clone())));
    let row = combo("Credential Profile", &labels);
    row.set_selected(ids.iter().position(|id| id.as_deref() == selected).unwrap_or(0) as u32);
    (row, ids)
}

fn choice_row(title: &str, value: Option<bool>) -> adw::ComboRow {
    let row = combo(title, &CHOICES.map(|(label, _)| label));
    row.set_selected(CHOICES.iter().position(|(_, v)| *v == value).unwrap_or(0) as u32);
    row
}

fn chosen(row: &adw::ComboRow) -> Option<bool> {
    CHOICES.get(row.selected() as usize).and_then(|(_, value)| *value)
}
