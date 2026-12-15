//! Names for screen readers. GTK names a button from its label or tooltip, and a row from its
//! title, but a bare text field or drop-down has no name unless it is given one: placeholder
//! text isn't read out as a name.

use gtk::prelude::*;

/// `widget`, named `name` for screen readers.
pub fn named<W: IsA<gtk::Accessible>>(widget: W, name: &str) -> W {
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
    widget
}
