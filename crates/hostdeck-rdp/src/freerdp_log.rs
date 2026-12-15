//! FreeRDP's log file for one run, in Hostdeck's private folder for them: read as FreeRDP
//! writes it, and deleted when the run is over (or given up).

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use hostdeck_core::naming;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

/// One run's log.
pub struct LogFile {
    pub folder: PathBuf,
    pub name: String,
    /// How far it has been read.
    read: u64,
    /// The start of a line not yet finished.
    partial: String,
}

impl LogFile {
    /// A log named `name`, in the private folder, which is made if needed.
    pub fn new(name: String) -> Result<LogFile, String> {
        let folder = naming::freerdp_logs();
        let made = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)));
        made.map_err(|e| format!("Hostdeck couldn't make {}: {e}", folder.display()))?;
        Ok(LogFile { folder, name, read: 0, partial: String::new() })
    }

    /// The lines written since the last call.
    pub async fn new_lines(&mut self) -> Vec<String> {
        let mut text = String::new();
        let Ok(mut file) = tokio::fs::File::open(self.folder.join(&self.name)).await else {
            return Vec::new();
        };
        if file.seek(std::io::SeekFrom::Start(self.read)).await.is_err() {
            return Vec::new();
        }
        let Ok(count) = file.read_to_string(&mut text).await else { return Vec::new() };
        self.read += count as u64;
        let text = std::mem::take(&mut self.partial) + &text;
        let (done, rest) = text.rsplit_once('\n').unwrap_or(("", &text));
        self.partial = rest.to_string();
        done.lines().map(str::to_string).collect()
    }
}

impl Drop for LogFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.folder.join(&self.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lines_come_whole_and_once() {
        let folder = std::env::temp_dir().join(format!("hostdeck-log-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut log =
            LogFile { folder: folder.clone(), name: "a.log".into(), read: 0, partial: String::new() };
        let path = folder.join("a.log");
        std::fs::write(&path, "one\ntw").unwrap();
        assert_eq!(log.new_lines().await, ["one"]);
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        assert_eq!(log.new_lines().await, ["two", "three"]);
        assert!(log.new_lines().await.is_empty());
        drop(log);
        assert!(!path.exists());
        std::fs::remove_dir(&folder).unwrap();
    }
}
