//! Manage Clusters: the saved clusters, each a name and the connections it opens, picked from
//! the tree.

use std::rc::{Rc, Weak};

use adw::prelude::*;
use hostdeck_core::automation::Cluster;
use hostdeck_store::new_id;

use crate::form::{self, entry, group, text};
use crate::item_list::{self, Items, Row};
use crate::ui::Ui;

/// Shows the list of clusters.
pub fn show(ui: &Rc<Ui>) {
    item_list::show(
        ui.window.upcast_ref(),
        ("Clusters", "Add a Cluster"),
        Rc::new(ClusterList(Rc::downgrade(ui))),
    );
}

struct ClusterList(Weak<Ui>);

impl Items for ClusterList {
    fn rows(&self) -> Vec<Row> {
        let Some(ui) = self.0.upgrade() else { return Vec::new() };
        let state = ui.state.borrow();
        let detail = |c: &Cluster| format!("{} connection(s)", c.connections.len());
        state
            .clusters
            .iter()
            .map(|c| Row { id: c.id.clone(), name: c.name.clone(), detail: detail(c) })
            .collect()
    }

    fn edit(&self, id: Option<&str>, done: Rc<dyn Fn()>) {
        let Some(ui) = self.0.upgrade() else { return };
        let found = id.and_then(|id| ui.state.borrow().clusters.iter().find(|c| c.id == id).cloned());
        edit(&ui, found.unwrap_or_default(), done);
    }

    fn delete(&self, id: &str) {
        if let Some(ui) = self.0.upgrade() {
            ui.state.borrow_mut().clusters.retain(|c| c.id != id);
            saved(&ui);
        }
    }
}

/// A check box for each saved connection, ticked when it is in the cluster.
fn connection_rows(ui: &Ui, chosen: &[String]) -> Vec<(String, adw::ActionRow, gtk::CheckButton)> {
    let state = ui.state.borrow();
    let rows = state.tree.connections().into_iter().map(|(path, connection)| {
        let check = gtk::CheckButton::builder().active(chosen.contains(&connection.id)).build();
        let row = adw::ActionRow::builder()
            .title(&connection.name)
            .subtitle(path.join(" / "))
            .activatable_widget(&check)
            .build();
        row.add_prefix(&check);
        (connection.id.clone(), row, check)
    });
    rows.collect()
}

fn edit(ui: &Rc<Ui>, current: Cluster, done: Rc<dyn Fn()>) {
    let name = entry("Name", Some(&current.name));
    let rows = connection_rows(ui, &current.connections);
    let widgets: Vec<&gtk::Widget> = rows.iter().map(|(_, row, _)| row.upcast_ref()).collect();
    let page = adw::PreferencesPage::new();
    page.add(&group("Cluster", "", &[name.upcast_ref()]));
    page.add(&group("Connections", "They open in one tab, and typing goes to all of them.", &widgets));
    let weak = Rc::downgrade(ui);
    let title = if current.id.is_empty() { "New Cluster" } else { "Edit Cluster" };
    let dialog = form::dialog(title, &page, move || {
        let ui = weak.upgrade().ok_or("the window closed")?;
        let name = text(&name).ok_or("the cluster needs a name")?;
        let connections: Vec<String> =
            rows.iter().filter(|(_, _, c)| c.is_active()).map(|(id, _, _)| id.clone()).collect();
        if connections.is_empty() {
            return Err("pick at least one connection".into());
        }
        store(&ui, Cluster { id: current.id.clone(), name, connections });
        done();
        Ok(())
    });
    dialog.present(Some(&ui.window));
}

fn store(ui: &Rc<Ui>, mut changed: Cluster) {
    let mut state = ui.state.borrow_mut();
    match state.clusters.iter_mut().find(|c| !changed.id.is_empty() && c.id == changed.id) {
        Some(existing) => *existing = changed,
        None => {
            changed.id = new_id();
            state.clusters.push(changed);
        }
    }
    drop(state);
    saved(ui);
}

fn saved(ui: &Rc<Ui>) {
    if let Err(e) = ui.state.borrow().save_clusters() {
        ui.toast(&format!("Couldn\u{2019}t save the clusters: {e}"));
    }
    crate::automation_menu::refresh(ui);
}
