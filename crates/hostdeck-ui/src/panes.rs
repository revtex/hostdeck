//! Split panes inside a tab. A tab's child is a box holding one pane, which is either a
//! terminal or a `gtk::Paned` of two panes, nested as deep as the user splits.

use gtk::prelude::*;

/// The box that is a tab's child; it holds the tab's top pane.
pub fn new_root(pane: &impl IsA<gtk::Widget>) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("pane-root");
    root.append(pane);
    root
}

/// Puts `new` beside `old`, splitting the space `old` had in half.
pub fn split(old: &gtk::Widget, new: &gtk::Widget, orientation: gtk::Orientation) {
    let Some(parent) = old.parent() else { return };
    let size = if orientation == gtk::Orientation::Horizontal { old.width() } else { old.height() };
    let paned = gtk::Paned::builder()
        .orientation(orientation)
        .wide_handle(true)
        .shrink_start_child(false)
        .shrink_end_child(false)
        .build();
    // A pane not shown yet has no size; GTK then shares the space by the panes' own sizes.
    if size > 0 {
        paned.set_position(size / 2);
    }
    replace(&parent, old, paned.upcast_ref());
    paned.set_start_child(Some(old));
    paned.set_end_child(Some(new));
}

/// Takes a pane out; its neighbour fills the space. Returns `true` when it was the tab's last
/// pane, so the tab should close.
pub fn remove(pane: &gtk::Widget) -> bool {
    let Some(parent) = pane.parent() else { return false };
    let Some(paned) = parent.downcast_ref::<gtk::Paned>() else { return true };
    let sibling =
        if paned.start_child().as_ref() == Some(pane) { paned.end_child() } else { paned.start_child() };
    paned.set_start_child(None::<&gtk::Widget>);
    paned.set_end_child(None::<&gtk::Widget>);
    if let (Some(grand), Some(sibling)) = (paned.parent(), sibling) {
        replace(&grand, paned.upcast_ref(), &sibling);
        if let Some(terminal) = first_terminal(&sibling) {
            terminal.grab_focus();
        }
    }
    false
}

/// Swaps `new` in where `old` is, in a paned or in the root box.
fn replace(parent: &gtk::Widget, old: &gtk::Widget, new: &gtk::Widget) {
    if let Some(paned) = parent.downcast_ref::<gtk::Paned>() {
        if paned.start_child().as_ref() == Some(old) {
            paned.set_start_child(Some(new));
        } else {
            paned.set_end_child(Some(new));
        }
    } else if let Some(root) = parent.downcast_ref::<gtk::Box>() {
        root.insert_child_after(new, Some(old));
        root.remove(old);
    }
}

/// The first terminal in a pane, depth first.
pub fn first_terminal(widget: &gtk::Widget) -> Option<vte::Terminal> {
    if let Some(terminal) = widget.downcast_ref::<vte::Terminal>() {
        return Some(terminal.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = first_terminal(&current) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// Every terminal in a pane, depth first.
pub fn terminals(widget: &gtk::Widget) -> Vec<vte::Terminal> {
    if let Some(terminal) = widget.downcast_ref::<vte::Terminal>() {
        return vec![terminal.clone()];
    }
    let mut found = Vec::new();
    let mut child = widget.first_child();
    while let Some(current) = child {
        found.extend(terminals(&current));
        child = current.next_sibling();
    }
    found
}
