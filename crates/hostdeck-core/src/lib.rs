//! Hostdeck core: the pure logic every other crate shares. No GUI toolkit, no I/O, fully unit
//! tested.

pub mod app_settings;
pub mod automation;
pub mod colours;
pub mod credentials;
pub mod desktop;
pub mod exec;
pub mod freerdp;
pub mod ftp_plan;
pub mod key_art;
pub mod key_choices;
pub mod key_files;
pub mod key_usage;
pub mod keygen;
pub mod model;
pub mod mosh;
pub mod naming;
pub mod ports;
pub mod proxy;
pub mod quick;
pub mod rdp_hosts;
pub mod rdp_plan;
pub mod remote_path;
pub mod scancodes;
pub mod search;
pub mod sizes;
pub mod ssh_plan;
pub mod term_plan;
pub mod tree;
pub mod tunnel;
pub mod variables;
pub mod vnc_plan;
pub mod wake;
