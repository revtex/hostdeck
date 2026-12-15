//! The terminal session: a PTY, the login shell (or the saved command), then bytes both ways
//! until either side ends it.

use hostdeck_session::{Command, Event, Remote};
use russh::ChannelMsg;
use russh::client::Msg;

use crate::chain::Connection;
use crate::error::Failure;

/// The terminal type the server is told about.
const TERM: &str = "xterm-256color";
/// The size used until the window says otherwise.
const DEFAULT_SIZE: (u32, u32) = (80, 24);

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

/// Starts the shell or `command` and relays until the end.
pub async fn run(
    connection: &Connection,
    command: Option<&str>,
    remote: &mut Remote,
) -> Result<End, Failure> {
    let pending = drain(remote);
    if pending.closed {
        return Ok(End::Finished);
    }
    let channel = connection.target.channel_open_session().await?;
    let (cols, rows) = pending.size;
    channel.request_pty(false, TERM, cols, rows, 0, 0, &[]).await?;
    match command {
        Some(command) => channel.exec(false, command.as_bytes()).await?,
        None => channel.request_shell(false).await?,
    }
    remote.events.send(Event::Connected);
    for bytes in pending.input {
        channel.data_bytes(bytes).await?;
    }
    relay(channel, remote).await
}

fn drain(remote: &mut Remote) -> Pending {
    let mut pending = Pending { size: DEFAULT_SIZE, input: Vec::new(), closed: false };
    while let Ok(command) = remote.commands.try_recv() {
        match command {
            Command::Resize { cols, rows } => pending.size = (cols, rows),
            Command::Input(bytes) => pending.input.push(bytes),
            Command::Close => pending.closed = true,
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
        Some(Command::Close) | None => {
            let _ = channel.close().await;
            return Ok(Some(End::Finished));
        }
    }
    Ok(None)
}
