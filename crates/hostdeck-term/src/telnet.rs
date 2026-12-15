//! A Telnet terminal session: TCP to the server, the protocol from `telnet_proto`, and the
//! bytes relayed to and from the window until either side ends it.

use std::time::Duration;

use hostdeck_core::term_plan::TelnetPlan;
use hostdeck_session::{Command, Event, Remote};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::OwnedWriteHalf;

use crate::explain;
use crate::telnet_proto::Telnet;

/// How long the server has to accept the connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Connects and relays until the end: `Ok` when the server or the user closed it.
pub async fn run(plan: &TelnetPlan, remote: &mut Remote) -> Result<(), String> {
    remote.events.status(format!("Connecting to {}:{}\u{2026}", plan.host, plan.port));
    let stream = match tokio::time::timeout(
        CONNECT_TIMEOUT,
        TcpStream::connect((plan.host.as_str(), plan.port)),
    )
    .await
    {
        Ok(connected) => connected.map_err(|e| explain(&e))?,
        Err(_) => return Err("the server didn't answer in time".into()),
    };
    let _ = stream.set_nodelay(true);
    remote.events.send(Event::Connected);
    relay(stream, remote).await
}

async fn relay(stream: TcpStream, remote: &mut Remote) -> Result<(), String> {
    let (mut reader, mut writer) = stream.into_split();
    let mut telnet = Telnet::default();
    let mut buffer = vec![0u8; 16 * 1024];
    loop {
        let to_server = tokio::select! {
            read = reader.read(&mut buffer) => match read.map_err(|e| explain(&e))? {
                0 => return Ok(()),
                n => from_server(&mut telnet, (&buffer[..n], remote)),
            },
            command = remote.commands.recv() => match outgoing(&mut telnet, command) {
                Some(bytes) => bytes,
                None => return Ok(()),
            },
        };
        send(&mut writer, &to_server).await?;
    }
}

/// Passes the screen bytes on; what the protocol answers goes back to the server.
fn from_server(telnet: &mut Telnet, (bytes, remote): (&[u8], &Remote)) -> Vec<u8> {
    let received = telnet.receive(bytes);
    if !received.screen.is_empty() {
        remote.events.send(Event::Output(received.screen));
    }
    received.reply
}

/// The bytes for a command from the window; `None` when the user closed the pane.
fn outgoing(telnet: &mut Telnet, command: Option<Command>) -> Option<Vec<u8>> {
    match command {
        Some(Command::Input(bytes)) => Some(telnet.send(&bytes)),
        Some(Command::Resize { cols, rows }) => Some(telnet.resize((cols, rows))),
        Some(Command::Desktop(_)) => Some(Vec::new()),
        Some(Command::Close) | None => None,
    }
}

async fn send(writer: &mut OwnedWriteHalf, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Ok(());
    }
    writer.write_all(bytes).await.map_err(|e| explain(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_session_relays_both_ways() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            socket.write_all(b"login: ").await.unwrap();
            let mut typed = [0u8; 4];
            socket.read_exact(&mut typed).await.unwrap();
            typed
        });
        let (mut session, mut remote) = hostdeck_session::pair();
        let plan = TelnetPlan { host: "127.0.0.1".into(), port, reconnect: false };
        let client = tokio::spawn(async move { run(&plan, &mut remote).await });
        let mut screen = Vec::new();
        while screen != b"login: " {
            if let Some(Event::Output(bytes)) = session.events.recv().await {
                screen.extend(bytes);
            }
        }
        session.commands.send(Command::Input(b"me\r".to_vec())).unwrap();
        assert_eq!(&server.await.unwrap(), b"me\r\0");
        assert_eq!(client.await.unwrap(), Ok(()));
    }

    #[tokio::test]
    async fn a_closed_port_is_explained() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let (_session, mut remote) = hostdeck_session::pair();
        let plan = TelnetPlan { host: "127.0.0.1".into(), port, reconnect: false };
        assert!(run(&plan, &mut remote).await.unwrap_err().contains("nothing is accepting"));
    }
}
