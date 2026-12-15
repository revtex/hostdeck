//! The terminal session: a PTY, the login shell (or the saved command), then bytes both ways
//! until either side ends it.

use hostdeck_session::{Command, Event, Remote};
use russh::ChannelMsg;
use russh::client::Msg;

use crate::chain::Connection;
use crate::error::Failure;
use crate::x11;

/// The terminal type the server is told about.
const TERM: &str = "xterm-256color";
/// The size used until the window says otherwise.
const DEFAULT_SIZE: (u32, u32) = (80, 24);

/// The shell to start: a login shell or a command, and what to forward to it.
pub struct Shell {
    /// Run this instead of a login shell.
    pub command: Option<String>,
    /// X11 forwarding: the made-up cookie (hex) and the screen.
    pub x11: Option<(String, u32)>,
    pub agent: bool,
}

/// How the session ended.
pub enum End {
    /// The remote program finished, or the user closed the pane.
    Finished,
    /// The connection went away.
    Lost,
}

/// What the window sent while the connection was being made.
struct Pending {
    size: (u32, u32),
    input: Vec<Vec<u8>>,
    closed: bool,
}

const X11_REFUSED: &str = "The server refused X11 forwarding: it may be switched off there \
                           (X11Forwarding), or xauth may be missing on it.";

/// Starts the shell or command and relays until the end.
pub async fn run(shell: &Shell, (connection, remote): (&Connection, &mut Remote)) -> Result<End, Failure> {
    let pending = drain(remote);
    if pending.closed {
        return Ok(End::Finished);
    }
    let channel = connection.target.channel_open_session().await?;
    let (cols, rows) = pending.size;
    channel.request_pty(false, TERM, cols, rows, 0, 0, &[]).await?;
    forwarding(&channel, shell).await?;
    match shell.command.as_deref() {
        Some(command) => channel.exec(false, command.as_bytes()).await?,
        None => channel.request_shell(false).await?,
    }
    remote.events.send(Event::Connected);
    for bytes in pending.input {
        channel.data_bytes(bytes).await?;
    }
    relay(channel, remote).await
}

/// Asks for X11 and agent forwarding. Only X11 asks for a reply, so a refusal on the channel
/// means X11 (see `from_server`).
async fn forwarding(channel: &russh::Channel<Msg>, shell: &Shell) -> Result<(), Failure> {
    if let Some((cookie, screen)) = &shell.x11 {
        channel.request_x11(true, false, x11::COOKIE_NAME, cookie.as_str(), *screen).await?;
    }
    if shell.agent {
        channel.agent_forward(false).await?;
    }
    Ok(())
}

fn drain(remote: &mut Remote) -> Pending {
    let mut pending = Pending { size: DEFAULT_SIZE, input: Vec::new(), closed: false };
    while let Ok(command) = remote.commands.try_recv() {
        match command {
            Command::Resize { cols, rows } => pending.size = (cols, rows),
            Command::Input(bytes) => pending.input.push(bytes),
            Command::Close => pending.closed = true,
            Command::Desktop(_) => {}
        }
    }
    pending
}

async fn relay(mut channel: russh::Channel<Msg>, remote: &mut Remote) -> Result<End, Failure> {
    loop {
        let end = tokio::select! {
            message = channel.wait() => from_server(message, remote),
            command = remote.commands.recv() => from_window(command, &channel).await?,
        };
        if let Some(end) = end {
            return Ok(end);
        }
    }
}

/// Passes the server's output on; `Some` when the session is over.
fn from_server(message: Option<ChannelMsg>, remote: &Remote) -> Option<End> {
    match message {
        Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
            remote.events.send(Event::Output(data.to_vec()));
            None
        }
        Some(ChannelMsg::Close) => Some(End::Finished),
        Some(ChannelMsg::Failure) => {
            remote.events.status(X11_REFUSED);
            None
        }
        Some(_) => None,
        None => Some(End::Lost),
    }
}

/// Passes keys and resizes on; `Some` when the user closed the pane.
async fn from_window(
    command: Option<Command>,
    channel: &russh::Channel<Msg>,
) -> Result<Option<End>, Failure> {
    match command {
        Some(Command::Input(bytes)) => channel.data_bytes(bytes).await?,
        Some(Command::Resize { cols, rows }) => channel.window_change(cols, rows, 0, 0).await?,
        Some(Command::Desktop(_)) => {}
        Some(Command::Close) | None => {
            let _ = channel.close().await;
            return Ok(Some(End::Finished));
        }
    }
    Ok(None)
}
