//! The file browser's SFTP session, over the terminal's connection: listing folders, making,
//! renaming and removing things, and copying files both ways with progress and cancel.

use std::sync::Arc;

use hostdeck_core::remote_path;
use hostdeck_session::files::{Entry, Transfer, sort};
use russh_sftp::client::SftpSession;
use tokio::io::AsyncWriteExt;

use crate::chain::Connection;
use crate::error::Failure;

pub struct Files {
    sftp: SftpSession,
    /// Keeps the connection open while the browser uses it, even after the terminal closes.
    _connection: Arc<Connection>,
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

    /// Copies a remote file to `local`; it appears there only when whole.
    pub async fn download(&self, job: &Transfer<'_>) -> Result<(), Failure> {
        let mut from = self.sftp.open(job.remote).await?;
        job.progress.set_total(from.metadata().await?.len());
        Ok(job.progress.save(&mut from, job.local).await?)
    }

    /// Copies `local` to a remote file, replacing what is there.
    pub async fn upload(&self, job: &Transfer<'_>) -> Result<(), Failure> {
        let mut from = tokio::fs::File::open(job.local).await?;
        job.progress.set_total(from.metadata().await?.len());
        let mut to = self.sftp.create(job.remote).await?;
        job.progress.copy(&mut from, &mut to).await?;
        Ok(to.shutdown().await?)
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
