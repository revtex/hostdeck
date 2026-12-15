//! Copying a public key to a server, as `ssh-copy-id` does: log in the usual way (often with
//! a password, the last time one is needed), then add the key to `~/.ssh/authorized_keys`
//! unless it is there already.

use std::time::Duration;

use hostdeck_core::key_files::{ADDED, PRESENT, authorize_command};
use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_session::Remote;

use crate::chain;
use crate::error::Failure;

/// How long the server has to add the key.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

/// What the server did with the key.
#[derive(Debug, PartialEq, Eq)]
pub enum Copied {
    Added,
    AlreadyThere,
}

impl Copied {
    pub fn text(&self) -> &'static str {
        match self {
            Copied::Added => "The key was added",
            Copied::AlreadyThere => "The server had this key already",
        }
    }
}

/// Logs in with `plan` and adds the public key `line` on the server.
pub async fn run(plan: &SshPlan, line: &str, remote: &mut Remote) -> Result<Copied, Failure> {
    let (connection, _incoming) = chain::open(plan, &remote.events).await?;
    remote.events.status("Adding the key\u{2026}");
    let command = authorize_command(line);
    let output = tokio::time::timeout(COMMAND_TIMEOUT, crate::mosh::exec(&connection, &command))
        .await
        .map_err(|_| Failure("The server didn\u{2019}t answer in time".into()))??;
    outcome(&output)
}

/// What the command's output says happened.
fn outcome(output: &str) -> Result<Copied, Failure> {
    if output.contains(ADDED) {
        return Ok(Copied::Added);
    }
    if output.contains(PRESENT) {
        return Ok(Copied::AlreadyThere);
    }
    let last = output.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("it printed nothing");
    Err(Failure(format!("The server couldn\u{2019}t add the key: {last}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_says_what_happened() {
        assert_eq!(outcome("motd\nHOSTDECK-KEY-ADDED\n").ok(), Some(Copied::Added));
        assert_eq!(outcome("HOSTDECK-KEY-PRESENT\n").ok(), Some(Copied::AlreadyThere));
        let failed = outcome("mkdir: cannot create directory: Read-only file system\n").unwrap_err();
        assert!(failed.0.ends_with("Read-only file system"));
    }
}
