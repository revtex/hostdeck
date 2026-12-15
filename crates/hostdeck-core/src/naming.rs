//! Every name the app goes by, in one place, and the test-run switch. A rename touches this
//! file and the docs, nothing else.

use std::ffi::OsString;
use std::path::PathBuf;

pub const DISPLAY_NAME: &str = "Hostdeck";
pub const COMMAND: &str = "hostdeck";
pub const APP_ID: &str = "io.github.revtex.Hostdeck";
const TEST_APP_ID: &str = "io.github.revtex.Hostdeck.Test";
/// Set to an absolute scratch folder, it makes a test run: settings, cache and output live
/// there, the app id differs, and nothing on the desktop is changed.
pub const TEST_DIR_VAR: &str = "HOSTDECK_CONFIG_DIR";

/// The test run's folder, if this is a test run.
pub fn test_dir() -> Option<PathBuf> {
    absolute(std::env::var_os(TEST_DIR_VAR))
}

/// The application id: a test run gets its own, so it never talks to the installed copy.
pub fn app_id() -> &'static str {
    if test_dir().is_some() { TEST_APP_ID } else { APP_ID }
}

/// Where settings live.
pub fn config_dir() -> PathBuf {
    test_dir().unwrap_or_else(|| xdg("XDG_CONFIG_HOME", ".config").join(COMMAND))
}

/// Where cached and scratch files live.
pub fn cache_dir() -> PathBuf {
    match test_dir() {
        Some(dir) => dir.join("cache"),
        None => xdg("XDG_CACHE_HOME", ".cache").join(COMMAND),
    }
}

/// `path` with a leading `~/` replaced by the home folder.
pub fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if path == "~" => home(),
        None => PathBuf::from(path),
    }
}

/// The SSH known-hosts file Hostdeck checks and adds to: OpenSSH's own, so both agree on
/// which hosts are trusted. A test run uses one in its own folder.
pub fn known_hosts() -> PathBuf {
    match test_dir() {
        Some(dir) => dir.join("known_hosts"),
        None => home().join(".ssh").join("known_hosts"),
    }
}

/// The vault: saved passwords encrypted with the master password, in the settings folder.
pub fn vault_file() -> PathBuf {
    config_dir().join("vault.age")
}

/// Where new SSH keys go unless the user picks another folder: `~/.ssh`, or one in the test
/// folder during a test run.
pub fn ssh_dir() -> PathBuf {
    match test_dir() {
        Some(dir) => dir.join("ssh"),
        None => home().join(".ssh"),
    }
}

/// The RDP server certificates the user trusts (`rdp_hosts`), in Hostdeck's settings folder.
pub fn known_rdp_hosts() -> PathBuf {
    config_dir().join("known_rdp_hosts")
}

/// Where session logs go unless the user picks a folder.
pub fn default_log_dir() -> PathBuf {
    match test_dir() {
        Some(dir) => dir.join("logs"),
        None => xdg("XDG_DATA_HOME", ".local/share").join(COMMAND).join("logs"),
    }
}

/// The private folder FreeRDP writes its log to while Hostdeck runs it.
pub fn freerdp_logs() -> PathBuf {
    cache_dir().join("freerdp")
}

/// An XDG base folder: `var` when it is absolute, otherwise `~/<fallback>`.
fn xdg(var: &str, fallback: &str) -> PathBuf {
    absolute(std::env::var_os(var)).unwrap_or_else(|| home().join(fallback))
}

/// The home folder (`/tmp` if `HOME` is unset or relative).
pub fn home() -> PathBuf {
    absolute(std::env::var_os("HOME")).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// `value` as a path, if it is set and absolute; empty and relative values count as unset.
fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    let path = PathBuf::from(value?);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_absolute_paths_count() {
        assert_eq!(absolute(None), None);
        assert_eq!(absolute(Some("".into())), None);
        assert_eq!(absolute(Some("scratch".into())), None);
        assert_eq!(absolute(Some("/tmp/x".into())), Some(PathBuf::from("/tmp/x")));
    }

    #[test]
    fn tilde_means_home() {
        assert_eq!(expand_home("~/.ssh/k"), home().join(".ssh/k"));
        assert_eq!(expand_home("~"), home());
        assert_eq!(expand_home("/etc/k"), PathBuf::from("/etc/k"));
    }

    #[test]
    fn names_agree() {
        assert!(APP_ID.starts_with("io.github."));
        assert!(TEST_APP_ID.starts_with(APP_ID));
        assert!(TEST_DIR_VAR.ends_with("_CONFIG_DIR"));
    }
}
