//! The FTP side of the file browser: the same operations as SFTP's `Files`. FTP does one thing
//! at a time per connection, so each operation holds the connection until it is done.

use std::time::UNIX_EPOCH;

use hostdeck_core::remote_path;
use hostdeck_session::files::{Entry, Transfer, sort};
use suppaftp::list::{File, ListParser};
use tokio::sync::Mutex;

use crate::connect::Stream;
use crate::describe;

pub struct Files {
    ftp: Mutex<Stream>,
    /// The server lists folders with MLSD, which is precise, rather than LIST.
    machine_lists: bool,
}

impl Files {
    pub(crate) async fn new(mut ftp: Stream) -> Result<Files, String> {
        let features = ftp.feat().await.unwrap_or_default();
        let machine_lists = features.keys().any(|name| name.eq_ignore_ascii_case("MLST"));
        Ok(Files { ftp: Mutex::new(ftp), machine_lists })
    }

    /// The folder the server starts in.
    pub async fn home(&self) -> Result<String, String> {
        self.ftp.lock().await.pwd().await.map_err(|e| describe(&e))
    }

    /// Folders first, then files, each by name.
    pub async fn list(&self, dir: &str) -> Result<Vec<Entry>, String> {
        let mut ftp = self.ftp.lock().await;
        let lines = if self.machine_lists { ftp.mlsd(Some(dir)).await } else { ftp.list(Some(dir)).await };
        drop(ftp);
        let lines = lines.map_err(|e| describe(&e))?;
        let mut entries: Vec<Entry> = lines.iter().filter_map(|l| parse(l, self.machine_lists)).collect();
        entries.retain(|e| e.name != "." && e.name != "..");
        sort(&mut entries);
        Ok(entries)
    }

    pub async fn make_dir(&self, path: &str) -> Result<(), String> {
        self.ftp.lock().await.mkdir(path).await.map_err(|e| describe(&e))
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        self.ftp.lock().await.rename(from, to).await.map_err(|e| describe(&e))
    }

    /// Removes a file, or a folder with everything in it.
    pub async fn remove(&self, path: &str, dir: bool) -> Result<(), String> {
        if !dir {
            return self.ftp.lock().await.rm(path).await.map_err(|e| describe(&e));
        }
        for entry in self.list(path).await? {
            let inner = remote_path::join(path, &entry.name);
            Box::pin(self.remove(&inner, entry.dir && !entry.link)).await?;
        }
        self.ftp.lock().await.rmdir(path).await.map_err(|e| describe(&e))
    }

    /// Copies a remote file to `local`; it appears there only when whole.
    pub async fn download(&self, job: &Transfer<'_>) -> Result<(), String> {
        let mut ftp = self.ftp.lock().await;
        if let Ok(size) = ftp.size(job.remote).await {
            job.progress.set_total(size as u64);
        }
        let mut stream = ftp.retr_as_stream(job.remote).await.map_err(|e| describe(&e))?;
        job.progress.save(&mut stream, job.local).await.map_err(|e| e.to_string())?;
        stream.finish().await.map_err(|e| describe(&e))
    }

    /// Copies `local` to a remote file, replacing what is there.
    pub async fn upload(&self, job: &Transfer<'_>) -> Result<(), String> {
        let mut from = tokio::fs::File::open(job.local).await.map_err(|e| e.to_string())?;
        job.progress.set_total(from.metadata().await.map_err(|e| e.to_string())?.len());
        let mut ftp = self.ftp.lock().await;
        let mut stream = ftp.put_with_stream(job.remote).await.map_err(|e| describe(&e))?;
        job.progress.copy(&mut from, &mut stream).await.map_err(|e| e.to_string())?;
        stream.finish().await.map_err(|e| describe(&e))
    }
}

/// One line of a folder listing: MLSD's form, or whichever form the server's LIST uses (Unix
/// or Windows).
fn parse(line: &str, machine: bool) -> Option<Entry> {
    let file = if machine {
        ListParser::parse_mlsd(line)
    } else {
        ListParser::parse_posix(line).or_else(|_| ListParser::parse_dos(line))
    };
    file.ok().map(|f| entry(&f))
}

fn entry(file: &File) -> Entry {
    let modified =
        file.modified().duration_since(UNIX_EPOCH).ok().and_then(|d| u32::try_from(d.as_secs()).ok());
    Entry {
        name: file.name().to_string(),
        dir: file.is_directory(),
        link: file.is_symlink(),
        size: file.size() as u64,
        modified: modified.filter(|m| *m > 0),
        permissions: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listings_in_every_form_parse() {
        let mlsd = parse("type=dir;modify=20261214120000;perm=el; docs", true).unwrap();
        assert_eq!((mlsd.name.as_str(), mlsd.dir), ("docs", true));
        assert!(mlsd.modified.is_some());
        let posix = parse("-rw-r--r-- 1 user group 1234 Nov 5 13:46 notes.txt", false).unwrap();
        assert_eq!((posix.name.as_str(), posix.dir, posix.size), ("notes.txt", false, 1234));
        let dos = parse("10-19-20  03:19PM       <DIR>          pub", false).unwrap();
        assert!(dos.dir);
        assert!(parse("total 12", false).is_none());
    }
}
