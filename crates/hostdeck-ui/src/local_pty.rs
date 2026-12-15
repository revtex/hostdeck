//! Local programs (the shell, a saved command, Docker's and Kubernetes' helpers, Mosh's client)
//! on a pseudo-terminal Hostdeck reads itself, so their output passes through the same
//! highlighting, expect rules and session log as a remote session's. VTE makes the pty and
//! starts the program; `hostdeck-term` relays it; the window resizes it and watches the
//! program end.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Duration;

use gtk::glib;
use hostdeck_session::{Event, Events, Session};
use tokio::sync::oneshot;

use crate::launch;

/// How long to wait, once the program has ended, for the last of its output.
const LAST_OUTPUT: Duration = Duration::from_millis(300);

/// The environment VTE gives the programs it starts itself.
const TERMINAL_ENV: [(&str, &str); 2] = [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];

/// A program to run in a pane.
pub struct Program {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
    pub dir: PathBuf,
    /// The name to report a failure under ("Docker ended with exit status 1"); `None` when
    /// any end just closes the pane, as for a shell.
    pub reported_as: Option<String>,
}

/// A running program: its session and its pty, which the pane keeps to resize it. Dropping the
/// pty (with the session) hangs up the program.
pub struct Running {
    pub session: Session,
    pub pty: vte::Pty,
}

/// Starts `program` on a new pty of `size` (columns, rows).
pub async fn start(program: Program, (cols, rows): (u32, u32)) -> Result<Running, String> {
    let pty = vte::Pty::new_sync(vte::PtyFlags::DEFAULT, None::<&gtk::gio::Cancellable>)
        .map_err(|e| format!("Hostdeck couldn\u{2019}t make a terminal: {e}"))?;
    let _ = pty.set_size(rows as i32, cols as i32);
    let fd = pty
        .fd()
        .try_clone_to_owned()
        .map_err(|e| format!("Hostdeck couldn\u{2019}t make a terminal: {e}"))?;
    let pid = spawn(&pty, &program).await?;
    let run = hostdeck_term::start_pty(fd)?;
    watch(pid, (run.events, run.drained), program.reported_as);
    Ok(Running { session: run.session, pty })
}

async fn spawn(pty: &vte::Pty, program: &Program) -> Result<glib::Pid, String> {
    let argv: Vec<&str> = program.argv.iter().map(String::as_str).collect();
    let env: Vec<String> = TERMINAL_ENV
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .chain(program.env.iter().map(|(name, value)| format!("{name}={value}")))
        .collect();
    let env: Vec<&str> = env.iter().map(String::as_str).collect();
    let started =
        pty.spawn_future(program.dir.to_str(), &argv, &env, glib::SpawnFlags::SEARCH_PATH, || {}, -1);
    started.await.map_err(|e| format!("Hostdeck couldn\u{2019}t start the program: {e}"))
}

/// Ends the session when the program ends, once its last output is in.
fn watch(pid: glib::Pid, ending: (Events, oneshot::Receiver<()>), reported_as: Option<String>) {
    let ending = RefCell::new(Some(ending));
    glib::child_watch_add_local(pid, move |_, status| {
        let reason = reported_as.as_deref().filter(|_| status != 0).map(|l| launch::ended_text(l, status));
        if let Some((events, drained)) = ending.borrow_mut().take() {
            glib::spawn_future_local(async move {
                let _ = glib::future_with_timeout(LAST_OUTPUT, drained).await;
                events.send(Event::Closed(reason));
            });
        }
    });
}
