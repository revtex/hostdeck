//! The dialog for adding or changing a tunnel: which SSH connection it runs over, which way it
//! goes, where it listens and where it leads.

use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::tunnel::{self, Saved, Tunnel, TunnelKind};

use crate::form::{combo, entry, group};
use crate::ui::Ui;

struct TunnelForm {
    owner: adw::ComboRow,
    /// The connection id behind each choice of `owner`.
    owner_ids: Vec<String>,
    kind: adw::ComboRow,
    listen: adw::EntryRow,
    target: adw::EntryRow,
}

/// Opens the dialog for a new tunnel (`None`) or a saved one.
pub fn edit(ui: &Rc<Ui>, saved: Option<Saved>) {
    let owners = tunnel::owners(&ui.state.borrow().tree);
    if owners.is_empty() {
        return ui.toast("Save an SSH connection first: tunnels run over one.");
    }
    let form = Rc::new(TunnelForm::new(&owners, saved.as_ref()));
    let id = saved.map(|s| s.tunnel.id).unwrap_or_default();
    let title = if id.is_empty() { "New Tunnel" } else { "Edit Tunnel" };
    let (weak, f) = (Rc::downgrade(ui), form.clone());
    let dialog = crate::form::dialog(title, &form.page(), move || {
        let ui = weak.upgrade().ok_or("The window is gone")?;
        save(&ui, f.read(&id)?)
    });
    dialog.set_content_height(420);
    dialog.present(Some(&ui.window));
}

fn save(ui: &Rc<Ui>, (owner, tunnel): (String, Tunnel)) -> Result<(), String> {
    ui.tunnels.stop(&tunnel.id);
    tunnel::put(&mut ui.state.borrow_mut().tree, (&owner, tunnel)).map_err(|e| e.to_string())?;
    ui.tree_changed();
    ui.tunnels.changed();
    Ok(())
}

impl TunnelForm {
    fn new(owners: &[(String, String)], saved: Option<&Saved>) -> TunnelForm {
        let names: Vec<&str> = owners.iter().map(|(_, name)| name.as_str()).collect();
        let owner = combo("Over the Connection", &names);
        let owner_ids: Vec<String> = owners.iter().map(|(id, _)| id.clone()).collect();
        let tunnel = saved.map(|s| s.tunnel.clone()).unwrap_or_default();
        let at = saved.and_then(|s| owner_ids.iter().position(|id| *id == s.owner)).unwrap_or(0);
        owner.set_selected(at as u32);
        let kind = combo("Kind", &TunnelKind::ALL.map(TunnelKind::label));
        kind.set_selected(TunnelKind::ALL.iter().position(|k| *k == tunnel.kind).unwrap_or(0) as u32);
        let listen = entry("Listen On (port, or address:port)", listen_text(&tunnel).as_deref());
        let target = entry("Leads To (host:port)", target_text(&tunnel).as_deref());
        let form = TunnelForm { owner, owner_ids, kind, listen, target };
        form.follow_kind();
        form
    }

    fn page(self: &Rc<Self>) -> adw::PreferencesPage {
        let note = "Local: a port here reaches a host the server can reach. Remote: a port on the \
                    server reaches a host this computer can reach. SOCKS: programs here reach \
                    anything the server can.";
        let rows = [
            self.owner.upcast_ref(),
            self.kind.upcast_ref(),
            self.listen.upcast_ref(),
            self.target.upcast_ref(),
        ];
        let page = adw::PreferencesPage::new();
        page.add(&group("Tunnel", note, &rows));
        let form = Rc::downgrade(self);
        self.kind.connect_selected_notify(move |_| {
            form.upgrade().inspect(|f| f.follow_kind());
        });
        page
    }

    fn chosen_kind(&self) -> TunnelKind {
        TunnelKind::ALL.get(self.kind.selected() as usize).copied().unwrap_or_default()
    }

    /// SOCKS tunnels lead anywhere, so they have no target.
    fn follow_kind(&self) {
        self.target.set_visible(self.chosen_kind().has_target());
    }

    fn read(&self, id: &str) -> Result<(String, Tunnel), String> {
        let owner =
            self.owner_ids.get(self.owner.selected() as usize).cloned().ok_or("Choose a connection")?;
        let kind = self.chosen_kind();
        let (listen_address, listen_port) = tunnel::parse_listen(&self.listen.text())?;
        let (target_host, target_port) = match kind.has_target() {
            true => tunnel::parse_target(&self.target.text()).map(|(h, p)| (Some(h), Some(p)))?,
            false => (None, None),
        };
        let tunnel =
            Tunnel { id: id.to_string(), kind, listen_address, listen_port, target_host, target_port };
        Ok((owner, tunnel))
    }
}

fn listen_text(tunnel: &Tunnel) -> Option<String> {
    match (&tunnel.listen_address, tunnel.listen_port) {
        (_, 0) => None,
        (Some(address), port) if address.contains(':') => Some(format!("[{address}]:{port}")),
        (Some(address), port) => Some(format!("{address}:{port}")),
        (None, port) => Some(port.to_string()),
    }
}

fn target_text(tunnel: &Tunnel) -> Option<String> {
    let host = tunnel.target_host.as_deref()?;
    let port = tunnel.target_port?;
    Some(if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_tunnels_read_back_as_typed() {
        let tunnel = Tunnel {
            listen_port: 8080,
            target_host: Some("::1".into()),
            target_port: Some(80),
            ..Tunnel::default()
        };
        assert_eq!(listen_text(&tunnel).as_deref(), Some("8080"));
        assert_eq!(target_text(&tunnel).as_deref(), Some("[::1]:80"));
        assert_eq!(tunnel::parse_target(&target_text(&tunnel).unwrap()), Ok(("::1".into(), 80)));
        assert_eq!(listen_text(&Tunnel::default()), None);
    }
}
