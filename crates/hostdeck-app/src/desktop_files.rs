//! The desktop files in `data/` carry the names from `naming.rs`: the menu entry and the icon
//! are named by the app id (Wayland matches windows to entries by it), the entry starts the
//! command and names the X11 window class, which GTK takes from the command's name.

use hostdeck_core::naming::{APP_ID, COMMAND, DISPLAY_NAME};
use std::path::PathBuf;

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data").join(name)
}

#[test]
fn the_menu_entry_uses_the_names() {
    let entry = std::fs::read_to_string(data(&format!("{APP_ID}.desktop"))).unwrap();
    let lines: Vec<&str> = entry.lines().collect();
    for want in [
        format!("Name={DISPLAY_NAME}"),
        format!("Exec={COMMAND}"),
        format!("Icon={APP_ID}"),
        format!("StartupWMClass={COMMAND}"),
    ] {
        assert!(lines.contains(&want.as_str()), "the menu entry needs {want}");
    }
}

#[test]
fn the_icon_is_named_by_the_app_id() {
    assert!(data(&format!("icons/{APP_ID}.svg")).is_file());
}

#[test]
fn install_sh_uses_the_app_id() {
    let script = std::fs::read_to_string(data("../install.sh")).unwrap();
    assert!(script.lines().any(|line| line == format!("id={APP_ID}")));
}
