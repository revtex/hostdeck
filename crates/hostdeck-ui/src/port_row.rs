//! The port row of the connection and folder dialogs. In a connection's it is filled in with
//! the port used when none is set (the folder's, or the protocol's usual one) and follows the
//! protocol, the folder and FTP's encryption until another port is typed. A folder's stays
//! empty: it has no protocol.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::ftp_plan::SECURITY_CHOICES;
use hostdeck_core::model::{Protocol, Settings};
use hostdeck_core::ports;

use crate::form::{entry, parse_port};
use crate::protocol_rows::chosen_word;

pub struct PortRow {
    pub row: adw::EntryRow,
    /// The port saved before the edit.
    before: Option<u16>,
    /// FTP's encryption row, which its usual port depends on.
    ftp_security: adw::ComboRow,
    /// What the folders around it set, merged.
    inherited: RefCell<Settings>,
    /// The connection's protocol; `None` in a folder's dialog.
    protocol: Cell<Option<Protocol>>,
    /// The port last filled in.
    filled: Cell<Option<u16>>,
}

impl PortRow {
    pub fn new(before: Option<u16>, (inherited, ftp_security): (&Settings, &adw::ComboRow)) -> Rc<PortRow> {
        let port = Rc::new(PortRow {
            row: entry("Port", before.map(|p| p.to_string()).as_deref()),
            before,
            ftp_security: ftp_security.clone(),
            inherited: RefCell::new(inherited.clone()),
            protocol: Cell::new(None),
            filled: Cell::new(None),
        });
        let weak = Rc::downgrade(&port);
        ftp_security.connect_selected_notify(move |_| _ = weak.upgrade().map(|port| port.fill()));
        port
    }

    pub fn show_for(&self, protocol: Protocol) {
        self.protocol.set(Some(protocol));
        self.fill();
    }

    pub fn set_inherited(&self, settings: Settings) {
        self.inherited.replace(settings);
        self.fill();
    }

    /// The port to save, or what is wrong with it.
    pub fn read(&self) -> Result<Option<u16>, String> {
        Ok(ports::to_save(parse_port(&self.row.text())?, self.filled.get(), self.before))
    }

    /// Fills in the usual port, unless another one was typed.
    fn fill(&self) {
        let Some(protocol) = self.protocol.get() else { return };
        let usual = ports::usual(protocol, &self.around());
        let typed = parse_port(&self.row.text());
        if typed == Ok(None) || typed == Ok(self.filled.get()) {
            self.row.set_text(&usual.map(|port| port.to_string()).unwrap_or_default());
        }
        self.filled.set(usual);
    }

    /// The folders' settings, with the encryption chosen here.
    fn around(&self) -> Settings {
        let inherited = self.inherited.borrow().clone();
        let chosen = chosen_word(&self.ftp_security, &SECURITY_CHOICES);
        Settings { ftp_security: chosen.or(inherited.ftp_security.clone()), ..inherited }
    }
}
