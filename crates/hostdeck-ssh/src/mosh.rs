//! Starting Mosh: log in over SSH as usual, run `mosh-server` on the host, and hand its UDP port
//! and session key to the local `mosh-client`. The SSH connection is closed afterwards; the
//! server keeps running on its own.

use std::time::Duration;

use hostdeck_core::mosh;
use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_session::{Handoff, Remote};
use russh::ChannelMsg;

use crate::chain::{self, Connection};
use crate::error::Failure;

/// How long `mosh-server` has to answer.
const SERVER_TIMEOUT: Duration = Duration::from_secs(20);

/// Logs in, starts the server and returns what the window runs next.
pub async fn run(plan: &SshPlan, remote: &mut Remote) -> Result<Handoff, Failure> {
    mosh::check(plan)?;
    let (connection, _incoming) = chain::open(plan, &remote.events).await?;
    let address = connection.address.ok_or("Mosh needs to reach the host directly")?;
    remote.events.status("Starting mosh-server\u{2026}");
    let lang = std::env::var("LANG").ok();
    let output =
        tokio::time::timeout(SERVER_TIMEOUT, exec(&connection, &mosh::server_command(lang.as_deref())))
            .await
            .map_err(|_| Failure("mosh-server didn't answer in time".into()))??;
    let (port, key) = mosh::parse_connect(&output).ok_or_else(|| no_server(&output))?;
    Ok(Handoff {
        argv: mosh::client_argv(&address.to_string(), port),
        env: vec![(mosh::KEY_VARIABLE.to_string(), key)],
    })
}

/// Runs `command` on the host and collects what it prints until it is done.
pub(crate) async fn exec(connection: &Connection, command: &str) -> Result<String, Failure> {
    let mut channel = connection.target.channel_open_session().await?;
    channel.exec(true, command.as_bytes()).await?;
    let mut output = Vec::new();
    while let Some(message) = channel.wait().await {
        match message {
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                output.extend_from_slice(&data)
            }
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }
    Ok(String::from_utf8_lossy(&output).into_owned())
}

/// Why no `MOSH CONNECT` line came, from what the host printed instead.
fn no_server(output: &str) -> Failure {
    if output.contains("not found") || output.contains("No such file") {
        return Failure("mosh-server isn't installed on the host (it comes in the mosh package)".into());
    }
    let last = output.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("it printed nothing");
    Failure(format!("mosh-server didn't start: {last}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_servers_are_explained() {
        assert!(no_server("bash: line 1: mosh-server: command not found\n").0.contains("isn't installed"));
        assert_eq!(no_server("\nlocale error\n\n").0, "mosh-server didn't start: locale error");
        assert!(no_server("").0.ends_with("it printed nothing"));
    }
}
