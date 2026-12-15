//! How a local terminal starts: the program, its arguments and its folder. Plain functions,
//! tested without a display.

use std::path::{Path, PathBuf};

use hostdeck_core::model::Settings;

/// The argument list for a local shell: the user's shell, or `shell -c COMMAND`.
pub fn local_argv(settings: &Settings, shell: Option<&str>) -> Vec<String> {
    let shell = shell.filter(|s| Path::new(s).is_absolute()).unwrap_or("/bin/sh").to_string();
    match settings.command.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(command) => vec![shell, "-c".into(), command.to_string()],
        None => vec![shell],
    }
}

/// The folder to start in: the setting with `~` expanded, or the home folder.
pub fn working_dir(settings: &Settings, home: &Path) -> PathBuf {
    match settings.working_dir.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some("~") => home.to_path_buf(),
        Some(dir) => match dir.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => PathBuf::from(dir),
        },
        None => home.to_path_buf(),
    }
}

/// How a helper program ended, from the wait status the terminal reports.
pub fn ended_text(label: &str, status: i32) -> String {
    match status & 0x7f {
        0 => format!("{label} ended with exit status {}", (status >> 8) & 0xff),
        signal => format!("{label} was stopped by signal {signal}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(command: Option<&str>, dir: Option<&str>) -> Settings {
        Settings {
            command: command.map(String::from),
            working_dir: dir.map(String::from),
            ..Settings::default()
        }
    }

    #[test]
    fn argv_uses_the_shell_or_a_command() {
        assert_eq!(local_argv(&with(None, None), Some("/bin/zsh")), ["/bin/zsh"]);
        assert_eq!(local_argv(&with(Some("htop"), None), Some("/bin/zsh")), ["/bin/zsh", "-c", "htop"]);
        assert_eq!(local_argv(&with(Some("  "), None), None), ["/bin/sh"]);
        assert_eq!(local_argv(&with(None, None), Some("zsh")), ["/bin/sh"]);
    }

    #[test]
    fn endings_are_described() {
        assert_eq!(ended_text("Docker", 1 << 8), "Docker ended with exit status 1");
        assert_eq!(ended_text("Mosh", 9), "Mosh was stopped by signal 9");
    }

    #[test]
    fn working_dir_expands_home() {
        let home = Path::new("/srv/someone");
        assert_eq!(working_dir(&with(None, Some("~/src")), home), PathBuf::from("/srv/someone/src"));
        assert_eq!(working_dir(&with(None, Some("~")), home), PathBuf::from("/srv/someone"));
        assert_eq!(working_dir(&with(None, Some("/srv")), home), PathBuf::from("/srv"));
        assert_eq!(working_dir(&with(None, None), home), PathBuf::from("/srv/someone"));
    }
}
