//! The settings rows only some protocols use (the serial line, the Kubernetes pod, FTP's
//! encryption, the remote desktop's display), which settings each protocol uses, and the serial port picker. Like the other
//! rows, an empty row or "Folder's Setting" inherits.

use adw::prelude::*;
use gtk::{gio, glib};

use hostdeck_core::ftp_plan::{self, SECURITY_CHOICES};
use hostdeck_core::model::{Protocol, Settings};
use hostdeck_core::term_plan::{self, FLOW_CHOICES};

use crate::form::{combo, entry, group, text};
use crate::settings_form::{choice_row, chosen};

const INHERIT: &str = "Folder\u{2019}s Setting";

pub struct ProtocolRows {
    baud: adw::EntryRow,
    serial_format: adw::EntryRow,
    flow_control: adw::ComboRow,
    namespace: adw::EntryRow,
    kube_context: adw::EntryRow,
    container: adw::EntryRow,
    pub ftp_security: adw::ComboRow,
    scale_to_window: adw::ComboRow,
    view_only: adw::ComboRow,
    freerdp: adw::ComboRow,
}

impl ProtocolRows {
    pub fn new(s: &Settings) -> ProtocolRows {
        ProtocolRows {
            baud: entry("Speed (bits per second; 115200 if empty)", s.baud.map(|b| b.to_string()).as_deref()),
            serial_format: entry(
                "Line Format (data bits, parity, stop bits: 8N1)",
                s.serial_format.as_deref(),
            ),
            flow_control: word_row("Flow Control", (&FLOW_CHOICES, s.flow_control.as_deref())),
            namespace: entry("Namespace", s.namespace.as_deref()),
            kube_context: entry("Context (from your kubeconfig)", s.kube_context.as_deref()),
            container: entry("Container in the Pod", s.container.as_deref()),
            ftp_security: word_row("Encryption", (&SECURITY_CHOICES, s.ftp_security.as_deref())),
            scale_to_window: choice_row("Scale to the Window (Yes if unset)", s.scale_to_window),
            view_only: choice_row("View Only (keys and mouse aren\u{2019}t sent)", s.view_only),
            freerdp: choice_row("Open in FreeRDP\u{2019}s Own Window", s.open_in_freerdp),
        }
    }

    /// The serial, Kubernetes, FTP and remote desktop groups, in that order.
    pub fn groups(&self) -> [adw::PreferencesGroup; 4] {
        let serial_rows =
            [self.baud.upcast_ref(), self.serial_format.upcast_ref(), self.flow_control.upcast_ref()];
        let serial = group("Serial Line", "The device goes in Host, such as /dev/ttyUSB0.", &serial_rows);
        let pod_rows =
            [self.namespace.upcast_ref(), self.kube_context.upcast_ref(), self.container.upcast_ref()];
        let pod = group("Kubernetes", "The pod goes in Host.", &pod_rows);
        let ftp = group("FTP", "", &[self.ftp_security.upcast_ref()]);
        let desktop_rows =
            [self.scale_to_window.upcast_ref(), self.view_only.upcast_ref(), self.freerdp.upcast_ref()];
        let desktop = group("Remote Desktop", "", &desktop_rows);
        [serial, pod, ftp, desktop]
    }

    /// Adds these rows' values to `settings`, or says what is wrong.
    pub fn read_into(&self, settings: &mut Settings) -> Result<(), String> {
        settings.baud = parse_baud(&self.baud.text())?;
        settings.serial_format = text(&self.serial_format);
        if let Some(format) = settings.serial_format.as_deref() {
            term_plan::format(format)?;
        }
        settings.flow_control = chosen_word(&self.flow_control, &FLOW_CHOICES);
        settings.namespace = text(&self.namespace);
        settings.kube_context = text(&self.kube_context);
        settings.container = text(&self.container);
        settings.ftp_security = chosen_word(&self.ftp_security, &SECURITY_CHOICES);
        if let Some(security) = settings.ftp_security.as_deref() {
            ftp_plan::security(security)?;
        }
        settings.scale_to_window = chosen(&self.scale_to_window);
        settings.view_only = chosen(&self.view_only);
        settings.open_in_freerdp = chosen(&self.freerdp);
        Ok(())
    }

    /// Shows the rows within the groups that only some of the group's protocols use.
    pub fn show_for(&self, protocol: Protocol) {
        self.freerdp.set_visible(uses(protocol, "freerdp"));
    }
}

/// The settings form's groups, in order, by the names `uses` knows them by.
pub const SECTIONS: [&str; 13] = [
    "address",
    "login",
    "connection",
    "program",
    "forwarding",
    "serial",
    "kubernetes",
    "ftp",
    "desktop",
    "automation",
    "wake",
    "variables",
    "expect",
];

/// The protocols that use each section, or the "port", "user", "profile" (with the key),
/// "freerdp" or "terminal" rows; other sections are for every protocol.
const USED_BY: [(&str, &[Protocol]); 16] = {
    use Protocol::*;
    [
        ("address", &[Ssh, Mosh, Telnet, Serial, Ftp, Docker, Kubernetes, Rdp, Vnc]),
        ("port", &[Ssh, Mosh, Telnet, Ftp, Rdp, Vnc]),
        ("user", &[Ssh, Mosh, Ftp, Docker, Rdp]),
        ("profile", &[Ssh, Mosh, Ftp, Rdp, Vnc]),
        ("login", &[Ssh, Mosh, Ftp, Docker, Rdp, Vnc]),
        ("connection", &[Ssh, Mosh, Telnet, Serial, Rdp, Vnc]),
        ("program", &[Local, Ssh, Docker, Kubernetes]),
        ("forwarding", &[Ssh]),
        ("serial", &[Serial]),
        ("kubernetes", &[Kubernetes]),
        ("ftp", &[Ftp]),
        ("desktop", &[Rdp, Vnc]),
        ("freerdp", &[Rdp]),
        ("wake", &[Ssh, Mosh, Telnet, Ftp, Rdp, Vnc]),
        ("expect", &[Local, Ssh, Mosh, Telnet, Serial, Docker, Kubernetes]),
        ("terminal", &[Local, Ssh, Mosh, Telnet, Serial, Docker, Kubernetes]),
    ]
};

/// Whether `protocol` uses a settings section, or the "port", "user", "profile" or "freerdp" row.
pub fn uses(protocol: Protocol, section: &str) -> bool {
    USED_BY.iter().find(|(name, _)| *name == section).is_none_or(|(_, users)| users.contains(&protocol))
}

/// What the host row holds for `protocol`.
pub fn host_title(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::Serial => "Device (such as /dev/ttyUSB0)",
        Protocol::Docker => "Container (name or id)",
        Protocol::Kubernetes => "Pod",
        _ => "Host",
    }
}

/// A button beside the host row that lists the serial ports found when opened.
pub fn port_picker() -> gtk::MenuButton {
    gtk::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text("Serial Ports Found")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .visible(false)
        .build()
}

/// Fills the picker each time it opens; choosing a port puts it in `host`.
pub fn fill_from(picker: &gtk::MenuButton, host: &adw::EntryRow) {
    let host = host.clone();
    picker.set_create_popup_func(move |picker| {
        let menu = gio::Menu::new();
        let ports = hostdeck_term::serial_ports();
        if ports.is_empty() {
            menu.append(Some("No serial ports found"), None);
        }
        ports.iter().for_each(|port| menu.append(Some(port), Some(&format!("port.pick('{port}')"))));
        picker.set_menu_model(Some(&menu));
        picker.insert_action_group("port", Some(&pick_group(&host)));
    });
}

fn pick_group(host: &adw::EntryRow) -> gio::SimpleActionGroup {
    let group = gio::SimpleActionGroup::new();
    let pick = gio::SimpleAction::new("pick", Some(glib::VariantTy::STRING));
    let host = host.clone();
    pick.connect_activate(move |_, port| {
        port.and_then(|p| p.str()).inspect(|p| host.set_text(p));
    });
    group.add_action(&pick);
    group
}

/// A drop-down of saved words, with "Folder's Setting" first.
fn word_row(title: &str, (choices, value): (&[(&str, &str)], Option<&str>)) -> adw::ComboRow {
    let mut labels = vec![INHERIT];
    labels.extend(choices.iter().map(|(_, label)| *label));
    let row = combo(title, &labels);
    let index = value.and_then(|v| choices.iter().position(|(word, _)| word.eq_ignore_ascii_case(v)));
    row.set_selected(index.map_or(0, |i| i as u32 + 1));
    row
}

pub fn chosen_word(row: &adw::ComboRow, choices: &[(&str, &str)]) -> Option<String> {
    let index = (row.selected() as usize).checked_sub(1)?;
    choices.get(index).map(|(word, _)| word.to_string())
}

/// Empty means "inherit"; anything else must be a positive whole number.
pub fn parse_baud(text: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u32>() {
        Ok(baud) if baud > 0 => Ok(Some(baud)),
        _ => Err(format!("\u{201c}{text}\u{201d} isn't a speed in bits per second")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocols_use_their_own_rows() {
        assert!(uses(Protocol::Serial, "serial") && !uses(Protocol::Serial, "port"));
        assert!(uses(Protocol::Ftp, "login") && !uses(Protocol::Ftp, "program"));
        assert!(!uses(Protocol::Local, "address") && uses(Protocol::Docker, "user"));
        assert!(
            uses(Protocol::Vnc, "desktop")
                && uses(Protocol::Vnc, "connection")
                && !uses(Protocol::Vnc, "user")
                && !uses(Protocol::Vnc, "freerdp")
        );
        assert!(uses(Protocol::Rdp, "connection") && uses(Protocol::Rdp, "freerdp"));
        assert!(
            SECTIONS
                .iter()
                .all(|s| uses(Protocol::Ssh, s) || ["serial", "kubernetes", "ftp", "desktop"].contains(s))
        );
        assert!(
            uses(Protocol::Rdp, "variables")
                && !uses(Protocol::Rdp, "expect")
                && uses(Protocol::Telnet, "terminal")
        );
        assert!(uses(Protocol::Docker, "user") && !uses(Protocol::Docker, "profile"));
    }

    #[test]
    fn speeds_are_checked() {
        assert_eq!(parse_baud(" "), Ok(None));
        assert_eq!(parse_baud("9600"), Ok(Some(9600)));
        assert!(parse_baud("0").is_err() && parse_baud("fast").is_err());
    }
}
