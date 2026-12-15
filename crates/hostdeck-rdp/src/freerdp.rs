//! RDP in FreeRDP's own window, for what the tab can't do yet. Hostdeck checks the server's
//! certificate first, as for a tab, and FreeRDP is told to accept only that one; FreeRDP
//! connects through a relay on this computer that takes the tab's route; the login goes to
//! FreeRDP on its standard input. A refused password is asked again, as in a tab.

use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;

use hostdeck_core::freerdp::{self, Launch, Log};
use hostdeck_core::rdp_plan::RdpPlan;
use hostdeck_session::{Connect, Event, Events, Session};
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

use crate::freerdp_log::LogFile;
use crate::{forward, login};

/// How often FreeRDP's log is looked at while it runs.
const LOG_CHECKS: std::time::Duration = std::time::Duration::from_millis(250);

/// What a run needs.
struct Run {
    plan: RdpPlan,
    connect: Arc<Connect>,
    program: PathBuf,
}

/// What stays the same between tries.
struct Known {
    port: u16,
    fingerprint: String,
    domain: Option<String>,
    user: String,
}

/// Shows `plan` in FreeRDP's window, with `program`. The session's status says so while it
/// is open, and it closes when the window does; `Command::Close` closes the window.
pub fn start(
    runtime: &tokio::runtime::Handle,
    (plan, connect, program): (RdpPlan, Connect, PathBuf),
) -> Session {
    let (session, mut remote) = hostdeck_session::pair();
    let run = Run { plan, connect: Arc::new(connect), program };
    runtime.spawn(async move {
        let ended = tokio::select! {
            ended = run.run(&remote.events) => Some(ended.unwrap_or_else(|why| why)),
            () = crate::closed(&mut remote.commands) => None,
        };
        remote.events.send(Event::Closed(ended));
    });
    session
}

impl Run {
    /// Runs FreeRDP until its window closes; gives why it ended.
    async fn run(&self, events: &Events) -> Result<String, String> {
        let stream = (self.connect)(events.clone()).await?;
        let fingerprint = login::vouch(stream, (&self.plan, events)).await?;
        let forward = forward::open(self.connect.clone(), events.clone()).await?;
        let (domain, user) = login::user(&self.plan, events).await?;
        self.tries(&Known { port: forward.port, fingerprint, domain, user }, events).await
    }

    async fn tries(&self, known: &Known, events: &Events) -> Result<String, String> {
        for attempt in 0..login::ATTEMPTS {
            let mut password = Some(login::password(&self.plan, (events, attempt > 0)).await?);
            let launch = Launch {
                port: known.port,
                fingerprint: &known.fingerprint,
                domain: known.domain.as_deref(),
                user: &known.user,
                password: password.as_ref().map_or("", |(password, _)| password),
            };
            let mut file = LogFile::new(format!("{}-{attempt}.log", known.port))?;
            let mut child = self.spawn(freerdp::args(&self.plan, &launch), &file).await?;
            let (log, status) = self.follow(&mut child, (&mut file, events, &mut password)).await?;
            if !log.refused {
                return Ok(ending(log, status));
            }
        }
        Err("the server didn't accept the login".into())
    }

    /// Starts FreeRDP, with its log going to `file`, and gives it its arguments.
    async fn spawn(&self, args: String, file: &LogFile) -> Result<Child, String> {
        let folder = file.folder.to_string_lossy();
        let mut child = Command::new(&self.program)
            .arg(freerdp::ARGS_FROM_STDIN)
            .envs(freerdp::log_env(&folder, &file.name))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("FreeRDP didn't start: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("FreeRDP took no input")?;
        stdin.write_all(args.as_bytes()).await.map_err(|e| format!("FreeRDP took no input: {e}"))?;
        Ok(child)
    }

    /// Reads FreeRDP's log until it ends. Once it has logged in, the tab says so and the
    /// password is kept, if the user asked for that.
    async fn follow(
        &self,
        child: &mut Child,
        (file, events, password): (&mut LogFile, &Events, &mut Option<(String, bool)>),
    ) -> Result<(Log, ExitStatus), String> {
        let mut log = Log::default();
        loop {
            let ended = tokio::select! {
                status = child.wait() => Some(status.map_err(|e| format!("FreeRDP was lost: {e}"))?),
                () = tokio::time::sleep(LOG_CHECKS) => None,
            };
            file.new_lines().await.iter().for_each(|line| log.read(line));
            if log.logged_in
                && let Some(password) = password.take()
            {
                self.opened(events, password);
            }
            if let Some(status) = ended {
                return Ok((log, status));
            }
        }
    }

    fn opened(&self, events: &Events, password: (String, bool)) {
        login::keep(&self.plan, events, password);
        let label = &self.plan.label;
        events.status(format!("{label} is open in FreeRDP\u{2019}s own window. Closing this tab closes it."));
    }
}

/// Why FreeRDP ended: its last error counts only when it failed.
fn ending(log: Log, status: ExitStatus) -> String {
    if status.success() {
        return "FreeRDP\u{2019}s window was closed".into();
    }
    format!("FreeRDP stopped: {}", log.last.unwrap_or_else(|| status.to_string()))
}
