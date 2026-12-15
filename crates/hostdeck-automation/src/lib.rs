//! Hostdeck automation: what users set up to automate terminals, run over the text sessions
//! print. Pure state machines with no I/O: the window feeds them output and acts on what they
//! give back.

mod expect;
mod highlight;
mod log_text;
mod scan;
mod visible;

pub use expect::{Expecter, pattern};
pub use highlight::Highlighter;
pub use log_text::{LogText, MASK};
pub use visible::Visible;
