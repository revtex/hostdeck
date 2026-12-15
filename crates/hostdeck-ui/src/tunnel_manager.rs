//! The tunnel manager (main menu, Tunnels): every saved tunnel with its connection and status,
//! a switch to start and stop it, and buttons to add, edit and delete tunnels.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use hostdeck_core::tunnel::{self, Saved};

use crate::ui::Ui;

pub fn show(ui: &Rc<Ui>) {
    let list =
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    let content = adw::ToolbarView::new();
    content.add_top_bar(&header(ui));
    content.set_content(Some(&page(&list)));
    let dialog = adw::Dialog::builder()
        .title("Tunnels")
        .content_width(560)
        .content_height(480)
        .child(&content)
        .build();
    let shown = Rc::new(Shown { list, rows: RefCell::default() });
    let (weak, s) = (Rc::downgrade(ui), shown.clone());
    ui.tunnels.on_change(Some(Rc::new(move || {
        weak.upgrade().inspect(|ui| s.update(ui));
    })));
    let weak = Rc::downgrade(ui);
    dialog.connect_closed(move |_| {
        weak.upgrade().inspect(|ui| ui.tunnels.on_change(None));
    });
    shown.update(ui);
    dialog.present(Some(&ui.window));
}

/// The header, with the button for a new tunnel.
fn header(ui: &Rc<Ui>) -> adw::HeaderBar {
    let add = gtk::Button::builder().icon_name("list-add-symbolic").tooltip_text("Add Tunnel").build();
    let weak = Rc::downgrade(ui);
    add.connect_clicked(move |_| {
        weak.upgrade().inspect(|ui| crate::tunnel_form::edit(ui, None));
    });
    let header = adw::HeaderBar::new();
    header.pack_start(&add);
    header
}

fn page(list: &gtk::ListBox) -> gtk::ScrolledWindow {
    let note = gtk::Label::builder()
        .label("Each tunnel runs on its own connection while it is switched on.")
        .wrap(true)
        .xalign(0.0)
        .css_classes(["dim-label"])
        .build();
    let column =
        gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).margin_top(12).build();
    column.append(list);
    column.append(&note);
    let clamp = adw::Clamp::builder().child(&column).margin_start(12).margin_end(12).build();
    gtk::ScrolledWindow::builder().child(&clamp).vexpand(true).build()
}

/// The manager's list and the tunnel, row and switch of each line.
struct Shown {
    list: gtk::ListBox,
    rows: RefCell<Vec<(Saved, adw::ActionRow, gtk::Switch)>>,
}

impl Shown {
    /// Rebuilds the rows when tunnels were added, changed or deleted; otherwise updates their
    /// status in place, so a switch being flipped isn't replaced under the pointer.
    fn update(&self, ui: &Rc<Ui>) {
        let saved = tunnel::all(&ui.state.borrow().tree);
        if self.rows.borrow().iter().map(|(s, ..)| s).eq(saved.iter()) {
            self.rows.borrow().iter().for_each(|(saved, row, switch)| show_status(ui, (saved, row, switch)));
        } else {
            self.fill(ui, saved);
        }
    }

    fn fill(&self, ui: &Rc<Ui>, saved: Vec<Saved>) {
        self.list.remove_all();
        if saved.is_empty() {
            let hint = adw::ActionRow::builder()
                .title("No tunnels yet")
                .subtitle("Add one with the + button. Tunnels run over saved SSH connections.")
                .build();
            self.list.append(&hint);
        }
        let rows: Vec<_> = saved.into_iter().map(|s| row(ui, s)).collect();
        rows.iter().for_each(|(_, row, _)| self.list.append(row));
        self.rows.replace(rows);
    }
}

fn row(ui: &Rc<Ui>, saved: Saved) -> (Saved, adw::ActionRow, gtk::Switch) {
    let row =
        adw::ActionRow::builder().title(gtk::glib::markup_escape_text(&saved.tunnel.describe())).build();
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
    let switch = crate::a11y::named(switch, &format!("Run {}", saved.tunnel.describe()));
    show_status(ui, (&saved, &row, &switch));
    let (weak, s) = (Rc::downgrade(ui), saved.clone());
    switch.connect_active_notify(move |switch| {
        weak.upgrade().inspect(|ui| switched(ui, (&s, switch.is_active())));
    });
    row.add_suffix(&switch);
    row.add_suffix(&icon_button(ui, (&EDIT, saved.clone())));
    row.add_suffix(&icon_button(ui, (&DELETE, saved.clone())));
    (saved, row, switch)
}

fn show_status(ui: &Ui, (saved, row, switch): (&Saved, &adw::ActionRow, &gtk::Switch)) {
    let status = ui.tunnels.status(&saved.tunnel.id);
    row.set_subtitle(&gtk::glib::markup_escape_text(&format!(
        "{} \u{00b7} {}",
        saved.owner_name,
        status.text()
    )));
    switch.set_active(status.is_on());
}

/// Starts or stops the tunnel, unless it already is where the switch says.
fn switched(ui: &Rc<Ui>, (saved, on): (&Saved, bool)) {
    if ui.tunnels.status(&saved.tunnel.id).is_on() == on {
        return;
    }
    if on {
        crate::tunnels::start(ui, saved);
    } else {
        ui.tunnels.stop(&saved.tunnel.id);
    }
}

/// A row's button: icon, tooltip, and what it does with the row's tunnel.
struct RowButton {
    icon: &'static str,
    tooltip: &'static str,
    run: fn(&Rc<Ui>, &Saved),
}

const EDIT: RowButton = RowButton { icon: "document-edit-symbolic", tooltip: "Edit", run: edit };
const DELETE: RowButton = RowButton { icon: "user-trash-symbolic", tooltip: "Delete", run: ask_delete };

fn icon_button(ui: &Rc<Ui>, (&RowButton { icon, tooltip, run }, saved): (&RowButton, Saved)) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let weak = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        weak.upgrade().inspect(|ui| run(ui, &saved));
    });
    button
}

fn edit(ui: &Rc<Ui>, saved: &Saved) {
    crate::tunnel_form::edit(ui, Some(saved.clone()));
}

fn ask_delete(ui: &Rc<Ui>, saved: &Saved) {
    let dialog = adw::AlertDialog::new(
        Some("Delete Tunnel?"),
        Some(&format!("{} on {} will be stopped and deleted.", saved.tunnel.describe(), saved.owner_name)),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    let (weak, id) = (Rc::downgrade(ui), saved.tunnel.id.clone());
    dialog.connect_response(Some("delete"), move |_, _| {
        weak.upgrade().inspect(|ui| delete(ui, &id));
    });
    dialog.present(Some(&ui.window));
}

fn delete(ui: &Rc<Ui>, id: &str) {
    ui.tunnels.stop(id);
    tunnel::remove(&mut ui.state.borrow_mut().tree, id);
    ui.tree_changed();
    ui.tunnels.changed();
}
