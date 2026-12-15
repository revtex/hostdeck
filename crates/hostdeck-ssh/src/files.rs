//! The file browser's SFTP session, over the terminal's connection: listing folders, making,
//! renaming and removing things, and copying files both ways with progress and cancel.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use hostdeck_core::remote_path;
use russh_sftp::client::SftpSession;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::chain::Connection;
use crate::error::Failure;

/// Bytes moved per read and write.
const CHUNK: usize = 64 * 1024;

pub struct Files {
    sftp: SftpSession,
    /// Keeps the connection open while the browser uses it, even after the terminal closes.
    _connection: Arc<Connection>,
}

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

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn check(&self) -> Result<(), Failure> {
        if self.cancelled.load(Ordering::Relaxed) { Err("Cancelled".into()) } else { Ok(()) }
    }
}

pub async fn open(connection: Arc<Connection>) -> Result<Files, Failure> {
    let channel = connection.target.channel_open_session().await?;
    channel.request_subsystem(true, "sftp").await?;
    let sftp = SftpSession::new(channel.into_stream()).await.map_err(|e| Failure(format!("SFTP: {e}")))?;
    Ok(Files { sftp, _connection: connection })
}

impl Files {
    /// The folder the server starts in, usually the home folder.
    pub async fn home(&self) -> Result<String, Failure> {
        Ok(self.sftp.canonicalize(".").await?)
    }

    /// Folders first, then files, each by name.
    pub async fn list(&self, dir: &str) -> Result<Vec<Entry>, Failure> {
        let mut entries: Vec<Entry> = self.sftp.read_dir(dir).await?.map(|e| entry(&e)).collect();
        entries.retain(|e| e.name != "." && e.name != "..");
        sort(&mut entries);
        Ok(entries)
    }

    pub async fn make_dir(&self, path: &str) -> Result<(), Failure> {
        Ok(self.sftp.create_dir(path).await?)
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<(), Failure> {
        Ok(self.sftp.rename(from, to).await?)
    }

    /// Removes a file, or a folder with everything in it.
    pub async fn remove(&self, path: &str, dir: bool) -> Result<(), Failure> {
        if !dir {
            return Ok(self.sftp.remove_file(path).await?);
        }
        for entry in self.list(path).await? {
            let inner = remote_path::join(path, &entry.name);
            Box::pin(self.remove(&inner, entry.dir && !entry.link)).await?;
        }
        Ok(self.sftp.remove_dir(path).await?)
    }

    /// Copies a remote file to `local`. It is written beside it first and moved into place when
    /// whole, so a cancelled or failed download leaves nothing behind.
    pub async fn download(&self, job: &Transfer<'_>) -> Result<(), Failure> {
        let mut from = self.sftp.open(job.remote).await?;
        job.progress.total.store(from.metadata().await?.len(), Ordering::Relaxed);
        let mut partial = job.local.as_os_str().to_owned();
        partial.push(".hostdeck-part");
        let mut to = tokio::fs::File::create(&partial).await?;
        let copied = job.progress.copy(&mut from, &mut to).await;
        match copied {
            Ok(()) => Ok(tokio::fs::rename(&partial, job.local).await?),
            Err(failure) => {
                let _ = tokio::fs::remove_file(&partial).await;
                Err(failure)
            }
        }
    }

    /// Copies `local` to a remote file, replacing what is there.
    pub async fn upload(&self, job: &Transfer<'_>) -> Result<(), Failure> {
        let mut from = tokio::fs::File::open(job.local).await?;
        job.progress.total.store(from.metadata().await?.len(), Ordering::Relaxed);
        let mut to = self.sftp.create(job.remote).await?;
        job.progress.copy(&mut from, &mut to).await
    }
}

fn entry(found: &russh_sftp::client::fs::DirEntry) -> Entry {
    let meta = found.metadata();
    Entry {
        name: found.file_name(),
        dir: meta.is_dir(),
        link: meta.is_symlink(),
        size: meta.len(),
        modified: meta.mtime,
        permissions: meta.permissions,
    }
}

/// Folders first, then by name, ignoring case.
pub fn sort(entries: &mut [Entry]) {
    entries.sort_by_key(|e| (!e.dir, e.name.to_lowercase()));
}

impl Progress {
    /// Copies everything, counting as it goes, until done or cancelled.
    async fn copy<R, W>(&self, from: &mut R, to: &mut W) -> Result<(), Failure>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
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
        to.shutdown().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, dir: bool) -> Entry {
        Entry { name: name.into(), dir, link: false, size: 0, modified: None, permissions: None }
    }

    #[test]
    fn folders_come_first() {
        let mut entries = vec![named("b", false), named("Z", true), named("a", false), named("c", true)];
        sort(&mut entries);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["c", "Z", "a", "b"]);
    }

    #[tokio::test]
    async fn copies_count_bytes_and_stop_when_cancelled() {
        let progress = Progress::default();
        let mut out = Vec::new();
        progress.copy(&mut &[1u8; 100_000][..], &mut out).await.unwrap();
        assert_eq!((out.len(), progress.bytes().0), (100_000, 100_000));
        progress.cancel();
        assert!(progress.copy(&mut &[1u8; 10][..], &mut Vec::new()).await.is_err());
    }
}
