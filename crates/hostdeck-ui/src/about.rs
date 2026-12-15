//! The About dialog.

use adw::prelude::*;

use hostdeck_core::naming;

use crate::ui::Ui;

pub fn show(ui: &std::rc::Rc<Ui>) {
    let about = adw::AboutDialog::builder()
        .application_name(naming::DISPLAY_NAME)
        // The installed icon is named by the app id, not the command.
        .application_icon(naming::APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments("A connection manager for Linux: SSH, RDP, VNC, Telnet, serial and more, in tabs.")
        .website(env!("CARGO_PKG_REPOSITORY"))
        .issue_url(format!("{}/issues", env!("CARGO_PKG_REPOSITORY")))
        .license_type(gtk::License::Gpl30)
        .build();
    about.present(Some(&ui.window));
}
