//! A local program's pseudo-terminal as a session: what the program prints goes to the window
//! as output, and typed keys go to it. The window makes the pty and starts the program (VTE does
//! both); this side only reads and writes its end, each on a thread of its own. Size changes
//! and the program's end are the window's business: it owns the pty and watches the program.
//! When the window closes the session, both threads let go of the pty within a moment, so
//! closing the window's end hangs up the program.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hostdeck_session::{Command, Event, Events, Session};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tokio::sync::{mpsc, oneshot};

/// How long the reader waits for output before checking whether it should stop.
const WAIT: Timespec = Timespec { tv_sec: 0, tv_nsec: 100_000_000 };

/// A running pty session, with what the window needs to end it.
pub struct PtyRun {
    pub session: Session,
    /// For the window to send `Event::Closed` once the program has ended.
    pub events: Events,
    /// Fires when all the program printed has been read.
    pub drained: oneshot::Receiver<()>,
}

/// Starts relaying the pty whose controlling end is `fd`.
pub fn start_pty(fd: OwnedFd) -> Result<PtyRun, String> {
    let writer = fd.try_clone().map_err(|e| format!("the terminal couldn\u{2019}t be opened: {e}"))?;
    let (session, remote) = hostdeck_session::pair();
    let events = remote.events.clone();
    let (done, drained) = oneshot::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let reader = Reader { pty: File::from(fd), events: remote.events.clone(), stop: stop.clone() };
    std::thread::spawn(move || reader.run(done));
    std::thread::spawn(move || write_loop(File::from(writer), (remote.commands, &stop)));
    remote.events.send(Event::Connected);
    Ok(PtyRun { session, events, drained })
}

struct Reader {
    pty: File,
    events: Events,
    stop: Arc<AtomicBool>,
}

impl Reader {
    fn run(mut self, done: oneshot::Sender<()>) {
        let mut buffer = vec![0; 64 * 1024];
        while !self.stop.load(Ordering::Relaxed) {
            match self.read(&mut buffer) {
                Some(0) => {}
                Some(count) => self.events.send(Event::Output(buffer[..count].to_vec())),
                None => break,
            }
        }
        let _ = done.send(());
    }

    /// What the program printed in the next moment (maybe nothing); `None` once it is gone.
    fn read(&mut self, buffer: &mut [u8]) -> Option<usize> {
        let mut fds = [PollFd::new(&self.pty, PollFlags::IN)];
        if poll(&mut fds, Some(&WAIT)).ok()? == 0 {
            return Some(0);
        }
        match self.pty.read(buffer) {
            Ok(0) => None,
            Ok(count) => Some(count),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => Some(0),
            Err(_) => None,
        }
    }
}

/// Writes typed keys until the window closes the session, then tells the reader to stop.
fn write_loop(mut pty: File, (mut commands, stop): (mpsc::UnboundedReceiver<Command>, &AtomicBool)) {
    while let Some(command) = commands.blocking_recv() {
        match command {
            Command::Input(bytes) if pty.write_all(&bytes).is_ok() => {}
            Command::Resize { .. } | Command::Desktop(_) => {}
            _ => break,
        }
    }
    stop.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(future)
    }

    #[test]
    fn a_pipe_relays_both_ways_and_ends_when_closed() {
        let (read_end, write_end) = std::io::pipe().unwrap();
        let mut run = start_pty(OwnedFd::from(read_end)).unwrap();
        let mut writer = File::from(OwnedFd::from(write_end));
        writer.write_all(b"hello").unwrap();
        drop(writer);
        block_on(async {
            assert!(matches!(run.session.events.recv().await, Some(Event::Connected)));
            assert!(matches!(run.session.events.recv().await, Some(Event::Output(o)) if o == b"hello"));
            assert!(run.drained.await.is_ok());
        });
    }
}
