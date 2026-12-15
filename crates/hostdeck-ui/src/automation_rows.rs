//! The connection form's automation rows: commands run on this computer before connecting and
//! after disconnecting, a macro typed once connected, the session log, Wake-on-LAN, the
//! connection's variables, and its expect rules. Empty rows inherit from the folder.

use adw::prelude::*;
use hostdeck_core::automation::Macro;
use hostdeck_core::model::{Protocol, Settings};
use hostdeck_core::variables;
use hostdeck_core::wake;

use crate::expect_rows::ExpectRows;
use crate::form::{combo, entry, group, text};
use crate::settings_form::{choice_row, chosen};

const COMMANDS_NOTE: &str = "Run on this computer by the shell. HOSTDECK_NAME, HOSTDECK_HOST, HOSTDECK_USER and \
     HOSTDECK_PORT hold the connection\u{2019}s details. Connecting waits for the command before, and stops if it fails.";

const WAKE_NOTE: &str = "Before connecting, a magic packet wakes the computer with this network card, unless it \
     already answers; a direct connection then waits up to a minute for it.";

const VARIABLES_NOTE: &str = "One name = value per line, used as <V:name> in any setting. They add to the folder\u{2019}s \
     and Preferences\u{2019} variables, and win over them.";

pub struct AutomationRows {
    before: adw::EntryRow,
    after: adw::EntryRow,
    on_connect: adw::ComboRow,
    /// The macro id behind each choice of `on_connect`; the first is "none".
    macro_ids: Vec<Option<String>>,
    log: adw::ComboRow,
    wake_mac: adw::EntryRow,
    wake_broadcast: adw::EntryRow,
    variables: gtk::TextView,
    expect: ExpectRows,
}

impl AutomationRows {
    pub fn new(s: &Settings, macros: &[Macro]) -> AutomationRows {
        let (on_connect, macro_ids) = macro_row(s.macro_on_connect.as_deref(), macros);
        let variables =
            gtk::TextView::builder().monospace(true).height_request(80).top_margin(6).left_margin(6).build();
        variables.buffer().set_text(&variables::to_lines(&s.variables));
        AutomationRows {
            before: entry("Command Before Connecting", s.before_connect.as_deref()),
            after: entry("Command After Disconnecting", s.after_disconnect.as_deref()),
            on_connect,
            macro_ids,
            log: choice_row("Save the Session to a Log File", s.session_log),
            wake_mac: entry("MAC Address (such as 00:11:22:aa:bb:cc)", s.wake_mac.as_deref()),
            wake_broadcast: entry(
                "Broadcast Address (255.255.255.255:9 if empty)",
                s.wake_broadcast.as_deref(),
            ),
            variables,
            expect: ExpectRows::new(s.expect.as_deref()),
        }
    }

    /// The commands, Wake-on-LAN, variables and expect groups.
    pub fn groups(&self) -> [adw::PreferencesGroup; 4] {
        let rows = [
            self.before.upcast_ref(),
            self.after.upcast_ref(),
            self.on_connect.upcast_ref(),
            self.log.upcast_ref(),
        ];
        let commands = group("Automation", COMMANDS_NOTE, &rows);
        let wake =
            group("Wake-on-LAN", WAKE_NOTE, &[self.wake_mac.upcast_ref(), self.wake_broadcast.upcast_ref()]);
        let frame = gtk::Frame::builder().child(&self.variables).build();
        let variables = group("Variables", VARIABLES_NOTE, &[frame.upcast_ref()]);
        [commands, wake, variables, self.expect.group.clone()]
    }

    /// Shows the macro and log rows only for protocols with a terminal.
    pub fn show_for(&self, protocol: Protocol) {
        let terminal = crate::protocol_rows::uses(protocol, "terminal");
        self.on_connect.set_visible(terminal);
        self.log.set_visible(terminal);
    }

    /// Adds these rows' values to `settings`, or says what is wrong.
    pub fn read_into(&self, settings: &mut Settings) -> Result<(), String> {
        settings.before_connect = text(&self.before);
        settings.after_disconnect = text(&self.after);
        settings.macro_on_connect =
            self.macro_ids.get(self.on_connect.selected() as usize).cloned().flatten();
        settings.session_log = chosen(&self.log);
        self.read_wake(settings)?;
        let buffer = self.variables.buffer();
        settings.variables =
            variables::from_lines(&buffer.text(&buffer.start_iter(), &buffer.end_iter(), false))?;
        settings.expect = self.expect.read()?;
        Ok(())
    }
}

impl AutomationRows {
    /// The Wake-on-LAN rows, checked unless they use variables (checked when connecting).
    fn read_wake(&self, settings: &mut Settings) -> Result<(), String> {
        settings.wake_mac = text(&self.wake_mac);
        settings.wake_broadcast = text(&self.wake_broadcast);
        let plain = |t: &Option<String>| t.as_deref().filter(|t| !t.contains('<')).map(str::to_string);
        if let Some(mac) = plain(&settings.wake_mac) {
            wake::mac(&mac)?;
        }
        wake::broadcast(plain(&settings.wake_broadcast).as_deref())?;
        Ok(())
    }
}

/// The macro drop-down, with "none" first, and the id behind each choice.
fn macro_row(selected: Option<&str>, macros: &[Macro]) -> (adw::ComboRow, Vec<Option<String>>) {
    let mut labels = vec!["None (or the folder\u{2019}s)"];
    labels.extend(macros.iter().map(|m| m.name.as_str()));
    let mut ids = vec![None];
    ids.extend(macros.iter().map(|m| Some(m.id.clone())));
    let row = combo("Macro Once Connected", &labels);
    row.set_selected(ids.iter().position(|id| id.as_deref() == selected).unwrap_or(0) as u32);
    (row, ids)
}
