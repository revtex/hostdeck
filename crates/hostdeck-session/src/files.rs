//! What every file session (SFTP, FTP) shares with the window: entries in a folder, a file to
//! copy, and the progress of a copy, which the window can also cancel.

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Bytes moved per read and write.
const CHUNK: usize = 64 * 1024;

/// The error a cancelled copy ends with.
pub const CANCELLED: &str = "Cancelled";

/// One thing in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub link: bool,
    pub size: u64,
    /// Seconds since 1970, when the server says.
    pub modified: Option<u32>,
    pub permissions: Option<u32>,
}

/// Folders first, then by name, ignoring case.
pub fn sort(entries: &mut [Entry]) {
    entries.sort_by_key(|e| (!e.dir, e.name.to_lowercase()));
}

/// One file to copy: where it is on the server and here, and its progress.
pub struct Transfer<'a> {
    pub remote: &'a str,
    pub local: &'a Path,
    pub progress: &'a Progress,
}

/// How far a transfer is, shared with the window; it can also be cancelled from there.
#[derive(Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    /// Bytes done and in all.
    pub fn bytes(&self) -> (u64, u64) {
        (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
    }

    pub fn set_total(&self, total: u64) {
        self.total.store(total, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Ordering::Relaxed) { Err(io::Error::other(CANCELLED)) } else { Ok(()) }
    }

    /// Copies everything, counting as it goes, until done or cancelled. `to` is flushed but left
    /// open, because some sessions need it back to finish the transfer.
    pub async fn copy<R, W>(&self, from: &mut R, to: &mut W) -> io::Result<()>
    where
        R: AsyncRead + Unpin + ?Sized,
        W: AsyncWrite + Unpin + ?Sized,
    {
        let mut buffer = vec![0u8; CHUNK];
        loop {
            self.check()?;
            let read = from.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            to.write_all(&buffer[..read]).await?;
            self.done.fetch_add(read as u64, Ordering::Relaxed);
        }
        to.flush().await
    }

    /// Copies `from` into the local file `local`. It is written beside it first and moved into
    /// place when whole, so a cancelled or failed download leaves nothing behind.
    pub async fn save<R>(&self, from: &mut R, local: &Path) -> io::Result<()>
    where
        R: AsyncRead + Unpin + ?Sized,
    {
        let mut partial = local.as_os_str().to_owned();
        partial.push(".hostdeck-part");
        let mut to = tokio::fs::File::create(&partial).await?;
        match self.copy(from, &mut to).await {
            Ok(()) => tokio::fs::rename(&partial, local).await,
            Err(error) => {
                let _ = tokio::fs::remove_file(&partial).await;
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, dir: bool) -> Entry {
        Entry { name: name.into(), dir, link: false, size: 0, modified: None, permissions: None }
    }

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(future)
    }

    #[test]
    fn folders_come_first() {
        let mut entries = vec![named("b", false), named("Z", true), named("a", false), named("c", true)];
        sort(&mut entries);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["c", "Z", "a", "b"]);
    }

    #[test]
    fn copies_count_bytes_and_stop_when_cancelled() {
        let progress = Progress::default();
        let mut out = Vec::new();
        block_on(progress.copy(&mut &[1u8; 100_000][..], &mut out)).unwrap();
        assert_eq!((out.len(), progress.bytes().0), (100_000, 100_000));
        progress.cancel();
        let error = block_on(progress.copy(&mut &[1u8; 10][..], &mut Vec::new())).unwrap_err();
        assert_eq!(error.to_string(), CANCELLED);
    }

    #[test]
    fn saves_appear_only_when_whole() {
        let dir = std::env::temp_dir().join(format!("hostdeck-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let local = dir.join("a.txt");
        let progress = Progress::default();
        block_on(progress.save(&mut &b"hello"[..], &local)).unwrap();
        assert_eq!(std::fs::read(&local).unwrap(), b"hello");
        progress.cancel();
        let other = dir.join("b.txt");
        assert!(block_on(progress.save(&mut &b"x"[..], &other)).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
