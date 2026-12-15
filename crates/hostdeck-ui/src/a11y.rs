//! Names for screen readers. GTK names a button from its label or tooltip, and a row from its
//! title, but a bare text field or drop-down has no name unless it is given one: placeholder
//! text isn't read out as a name.

use gtk::prelude::*;

/// `widget`, named `name` for screen readers.
pub fn named<W: IsA<gtk::Accessible>>(widget: W, name: &str) -> W {
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
    widget
}

/// Names the search field a searchable drop-down (`adw::ComboRow` with search on) keeps in its
/// popup, which libadwaita leaves without a name.
pub fn name_search(widget: &impl IsA<gtk::Widget>, name: &str) {
    let mut child = widget.as_ref().first_child();
    while let Some(widget) = child {
        match widget.downcast_ref::<gtk::SearchEntry>() {
            Some(entry) => {
                named(entry.clone(), name);
            }
            None => name_search(&widget, name),
        }
        child = widget.next_sibling();
    }
}
