//! A dialog that lists saved items (macros, clusters), each with Edit and Delete, and a button
//! to add one. The list is redrawn after every change.

use std::rc::Rc;

use adw::prelude::*;

/// One item as the list shows it.
pub struct Row {
    pub id: String,
    pub name: String,
    pub detail: String,
}

/// What the list works on.
pub trait Items {
    fn rows(&self) -> Vec<Row>;
    /// Opens the editor for the item `id`, or for a new one; `done` redraws the list.
    fn edit(&self, id: Option<&str>, done: Rc<dyn Fn()>);
    fn delete(&self, id: &str);
}

/// Shows the list over `parent`, titled `title`, with `add` on its add button.
pub fn show(parent: &gtk::Widget, (title, add): (&str, &str), items: Rc<dyn Items>) {
    let list =
        gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    let add_button =
        gtk::Button::builder().label(add).halign(gtk::Align::Center).css_classes(["pill"]).build();
    let content =
        gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_top(12).build();
    [list.upcast_ref::<gtk::Widget>(), add_button.upcast_ref()].iter().for_each(|w| content.append(*w));
    let clamp =
        adw::Clamp::builder().child(&content).margin_start(12).margin_end(12).margin_bottom(12).build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&gtk::ScrolledWindow::builder().child(&clamp).vexpand(true).build()));
    let dialog =
        adw::Dialog::builder().title(title).content_width(460).content_height(520).child(&view).build();
    let redraw: Rc<dyn Fn()> = {
        let (list, items) = (list.clone(), items.clone());
        Rc::new(move || fill(&list, &items))
    };
    redraw();
    add_button.connect_clicked(move |_| items.edit(None, redraw.clone()));
    dialog.present(Some(parent));
}

fn fill(list: &gtk::ListBox, items: &Rc<dyn Items>) {
    list.remove_all();
    let rows = items.rows();
    if rows.is_empty() {
        list.append(&adw::ActionRow::builder().title("None yet").build());
    }
    for row in rows {
        list.append(&action_row(row, (list, items)));
    }
}

fn action_row(row: Row, (list, items): (&gtk::ListBox, &Rc<dyn Items>)) -> adw::ActionRow {
    let widget = adw::ActionRow::builder().title(&row.name).subtitle(&row.detail).build();
    let edit = icon_button("document-edit-symbolic", "Edit");
    let delete = icon_button("user-trash-symbolic", "Delete");
    widget.add_suffix(&edit);
    widget.add_suffix(&delete);
    let (id, owner, view) = (row.id.clone(), items.clone(), list.clone());
    edit.connect_clicked(move |_| {
        let (view, again) = (view.clone(), owner.clone());
        owner.edit(Some(&id), Rc::new(move || fill(&view, &again)));
    });
    let (owner, view) = (items.clone(), list.clone());
    delete.connect_clicked(move |_| {
        owner.delete(&row.id);
        fill(&view, &owner);
    });
    widget
}

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build()
}
