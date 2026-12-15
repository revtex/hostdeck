//! Hostdeck session: the messages between a running connection and the window that shows it.
//! A session runs off the main thread; the two sides talk only over channels, so a slow host
//! never freezes the window. [`pair`] makes both ends.

use tokio::sync::{mpsc, oneshot};

/// From the window to the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Keys typed or text pasted.
    Input(Vec<u8>),
    /// The terminal's new size in characters.
    Resize { cols: u32, rows: u32 },
    /// The user closed the pane.
    Close,
}

/// From the session to the window.
#[derive(Debug)]
pub enum Event {
    /// A progress line, such as "Connecting to bastion…".
    Status(String),
    /// The login worked and the terminal is live.
    Connected,
    /// Bytes for the terminal.
    Output(Vec<u8>),
    /// Something only the user can answer. Dropping the sender counts as [`Answer::Cancel`].
    Ask(Question, oneshot::Sender<Answer>),
    /// A secret the user asked to keep worked, so it can be saved now.
    SaveSecret { key: String, label: String, secret: String },
    /// The session ended: `None` when the remote side finished normally, otherwise why not.
    Closed(Option<String>),
}

/// A question for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// A host not in the known-hosts file yet.
    UnknownHost { host: String, port: u16, algorithm: String, fingerprint: String },
    /// A password for `who`; `retry` when the last one (perhaps the saved one) didn't work.
    Password { who: String, key: String, retry: bool },
    /// The passphrase of a private key file.
    Passphrase { path: String, key: String, retry: bool },
    /// Server prompts (keyboard-interactive, such as one-time codes); `bool` is "show what is typed".
    Prompts { who: String, instructions: String, prompts: Vec<(String, bool)> },
}

/// The user's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Trust the host: `save` adds it to the known-hosts file.
    Trust {
        save: bool,
    },
    /// A password or passphrase; `save` keeps it in the keyring once it has worked.
    Secret {
        value: String,
        save: bool,
    },
    /// One reply per prompt.
    Replies(Vec<String>),
    Cancel,
}

/// The window's end.
pub struct Session {
    pub commands: mpsc::UnboundedSender<Command>,
    pub events: mpsc::UnboundedReceiver<Event>,
}

/// The session's end.
pub struct Remote {
    pub commands: mpsc::UnboundedReceiver<Command>,
    pub events: Events,
}

/// Sends events to the window; cheap to clone.
#[derive(Clone)]
pub struct Events(mpsc::UnboundedSender<Event>);

impl Events {
    /// Sends an event; a closed window is ignored, because the session notices it through
    /// its commands ending.
    pub fn send(&self, event: Event) {
        let _ = self.0.send(event);
    }

    pub fn status(&self, text: impl Into<String>) {
        self.send(Event::Status(text.into()));
    }

    /// Asks the user and waits for the answer.
    pub async fn ask(&self, question: Question) -> Answer {
        let (reply, answer) = oneshot::channel();
        self.send(Event::Ask(question, reply));
        answer.await.unwrap_or(Answer::Cancel)
    }
}

/// Both ends of a new session.
pub fn pair() -> (Session, Remote) {
    let (command_tx, command_rx) = mpsc::unbounded_channel();
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    (
        Session { commands: command_tx, events: event_rx },
        Remote { commands: command_rx, events: Events(event_tx) },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(future)
    }

    #[test]
    fn questions_get_answers_or_cancel() {
        let (mut session, remote) = pair();
        let asked = remote.events.clone();
        let answer = block_on(async move {
            let ask = tokio::spawn(async move {
                asked.ask(Question::Password { who: "h".into(), key: "k".into(), retry: false }).await
            });
            let Some(Event::Ask(_, reply)) = session.events.recv().await else { panic!("no question") };
            reply.send(Answer::Secret { value: "pw".into(), save: true }).unwrap();
            ask.await.unwrap()
        });
        assert_eq!(answer, Answer::Secret { value: "pw".into(), save: true });
    }

    #[test]
    fn a_closed_window_cancels() {
        let (session, remote) = pair();
        drop(session);
        let answer = block_on(remote.events.ask(Question::Passphrase {
            path: "/k".into(),
            key: "key:/k".into(),
            retry: false,
        }));
        assert_eq!(answer, Answer::Cancel);
    }

    #[test]
    fn commands_arrive_in_order() {
        let (session, mut remote) = pair();
        session.commands.send(Command::Input(b"ls\n".to_vec())).unwrap();
        session.commands.send(Command::Resize { cols: 80, rows: 24 }).unwrap();
        assert_eq!(remote.commands.try_recv().unwrap(), Command::Input(b"ls\n".to_vec()));
        assert_eq!(remote.commands.try_recv().unwrap(), Command::Resize { cols: 80, rows: 24 });
    }
}
