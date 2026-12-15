//! Clusters: saved sets of connections opened together in one tab, in a grid of panes, where
//! what is typed goes to every pane. Remote desktops and file browsers have no terminal, so a
//! cluster skips them.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use hostdeck_core::model::Protocol;

use crate::panes;

/// How long the main menu takes to close and hand the focus back.
const MENU_CLOSING: Duration = Duration::from_millis(250);
use crate::state::Spec;
use crate::ui::Ui;

/// Opens the cluster `id` in a new tab.
pub fn open(ui: &Rc<Ui>, id: &str) {
    let Some(cluster) = ui.state.borrow().clusters.iter().find(|c| c.id == id).cloned() else {
        return ui.toast("That cluster no longer exists");
    };
    let specs = terminal_specs(ui, &cluster.connections);
    if specs.is_empty() {
        return ui.toast("None of the cluster\u{2019}s connections opens in a terminal");
    }
    let terminals: Vec<vte::Terminal> = specs.iter().map(|spec| ui.new_pane(spec)).collect();
    let page = ui.tabs.append(&panes::new_root(&terminals[0]));
    page.set_title(&cluster.name);
    page.set_icon(Some(&gtk::gio::ThemedIcon::new("view-grid-symbolic")));
    lay_out(&terminals);
    ui.tabs.set_selected_page(&page);
    crate::typing::share_page(ui, &page, true);
    terminals.iter().zip(&specs).for_each(|(terminal, spec)| crate::session_pane::open(ui, terminal, spec));
    focus_later(&terminals[0]);
}

/// The saved connections `ids` that open in a terminal.
fn terminal_specs(ui: &Ui, ids: &[String]) -> Vec<Spec> {
    let state = ui.state.borrow();
    ids.iter().filter_map(|id| state.spec(id)).filter(|s| has_terminal(s.protocol)).collect()
}

/// Opened from the menu, which gives the focus back to the old tab as it closes, a moment after
/// the action runs: focus `terminal` once it has.
fn focus_later(terminal: &vte::Terminal) {
    let weak = terminal.downgrade();
    gtk::glib::timeout_add_local_once(MENU_CLOSING, move || {
        weak.upgrade().inspect(|t| {
            t.grab_focus();
        });
    });
}

fn has_terminal(protocol: Protocol) -> bool {
    !matches!(protocol, Protocol::Rdp | Protocol::Vnc | Protocol::Ftp)
}

/// Puts the panes in a grid: columns side by side, each split top to bottom.
fn lay_out(terminals: &[vte::Terminal]) {
    let per_column = grid_columns(terminals.len());
    let columns: Vec<&[vte::Terminal]> = terminals.chunks(terminals.len().div_ceil(per_column)).collect();
    for pair in columns.windows(2) {
        panes::split(pair[0][0].upcast_ref(), pair[1][0].upcast_ref(), gtk::Orientation::Horizontal);
    }
    for column in &columns {
        for pair in column.windows(2) {
            panes::split(pair[0].upcast_ref(), pair[1].upcast_ref(), gtk::Orientation::Vertical);
        }
    }
}

/// How many columns `count` panes take: about as many as rows.
fn grid_columns(count: usize) -> usize {
    (1..=count).find(|c| c * c >= count).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grids_are_about_square() {
        let columns: Vec<usize> = (1..=10).map(grid_columns).collect();
        assert_eq!(columns, [1, 2, 2, 2, 3, 3, 3, 3, 3, 4]);
        assert!(!has_terminal(Protocol::Rdp) && has_terminal(Protocol::Local));
    }
}
