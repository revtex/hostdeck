//! The files page's source: SFTP over an SSH terminal's connection, or an FTP session. Both do
//! the same things; this hands each call to the one in use and gives errors as plain text.

use hostdeck_session::files::{Entry, Transfer};

pub enum RemoteFiles {
    Sftp(hostdeck_ssh::Files),
    Ftp(hostdeck_ftp::Files),
}

impl RemoteFiles {
    /// The folder the server starts in.
    pub async fn home(&self) -> Result<String, String> {
        match self {
            RemoteFiles::Sftp(files) => files.home().await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.home().await,
        }
    }

    /// Folders first, then files, each by name.
    pub async fn list(&self, dir: &str) -> Result<Vec<Entry>, String> {
        match self {
            RemoteFiles::Sftp(files) => files.list(dir).await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.list(dir).await,
        }
    }

    pub async fn make_dir(&self, path: &str) -> Result<(), String> {
        match self {
            RemoteFiles::Sftp(files) => files.make_dir(path).await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.make_dir(path).await,
        }
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        match self {
            RemoteFiles::Sftp(files) => files.rename(from, to).await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.rename(from, to).await,
        }
    }

    /// Removes a file, or a folder with everything in it.
    pub async fn remove(&self, path: &str, dir: bool) -> Result<(), String> {
        match self {
            RemoteFiles::Sftp(files) => files.remove(path, dir).await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.remove(path, dir).await,
        }
    }

    pub async fn download(&self, job: &Transfer<'_>) -> Result<(), String> {
        match self {
            RemoteFiles::Sftp(files) => files.download(job).await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.download(job).await,
        }
    }

    pub async fn upload(&self, job: &Transfer<'_>) -> Result<(), String> {
        match self {
            RemoteFiles::Sftp(files) => files.upload(job).await.map_err(|f| f.0),
            RemoteFiles::Ftp(files) => files.upload(job).await,
        }
    }
}
