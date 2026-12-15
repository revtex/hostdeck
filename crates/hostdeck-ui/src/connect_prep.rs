//! What happens before a connection opens, and after it ends: its questions asked (`<ASK:…>`,
//! `<HIDDEN:…>`), its variables filled in, its computer woken (Wake-on-LAN), and the local
//! commands it runs first and last. The commands get the connection's name, host, port and user
//! in `HOSTDECK_*` variables.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::rc::Rc;
use std::time::Duration;

use gtk::gio;
use hostdeck_core::naming;
use hostdeck_core::variables::{self, Question, Values};
use hostdeck_core::wake::{self, WakePlan};
use hostdeck_session::{Answer, Question as Asked};
use tokio::sync::oneshot;

use crate::prompts::Asker;
use crate::state::Spec;
use crate::ui::Ui;

/// A connection ready to open: its settings with variables filled in, and the hidden answers,
/// which its session log masks.
pub struct Ready {
    pub spec: Spec,
    pub secrets: Vec<String>,
}

/// Asks the connection's questions over `parent` and fills in its variables.
pub async fn prepare(ui: &Rc<Ui>, parent: &gtk::Widget, spec: &Spec) -> Result<Ready, String> {
    let questions = variables::questions_in(&spec.settings);
    let answers = ask(Asker { ui: ui.clone(), parent: parent.clone() }, (&spec.title, &questions)).await?;
    let all = variables::merged(&ui.state.borrow().settings.variables, &spec.settings.variables);
    let env = |name: &str| std::env::var(name).ok();
    let values = Values { variables: &all, env: &env, answers: &answers };
    let settings = variables::expand_settings(&spec.settings, &values)?;
    let secrets =
        questions.iter().filter(|q| q.hidden).filter_map(|q| answers.get(&q.text).cloned()).collect();
    Ok(Ready { spec: Spec { settings, ..spec.clone() }, secrets })
}

async fn ask(asker: Asker, (who, questions): (&str, &[Question])) -> Result<HashMap<String, String>, String> {
    if questions.is_empty() {
        return Ok(HashMap::new());
    }
    let prompts = questions.iter().map(|q| (q.text.clone(), !q.hidden)).collect();
    let question =
        Asked::Prompts { who: who.into(), instructions: "Answer these to connect.".into(), prompts };
    let (reply, answer) = oneshot::channel();
    asker.answer(question, reply).await;
    match answer.await {
        Ok(Answer::Replies(replies)) => Ok(questions.iter().map(|q| q.text.clone()).zip(replies).collect()),
        _ => Err("the connection was cancelled".into()),
    }
}

/// How long a woken computer gets to start answering.
const WAKE_WAIT: Duration = Duration::from_secs(60);

/// Wakes the connection's computer, then runs its command before it opens, telling `report`
/// what happens. A failure stops the connection.
pub async fn run_before(ui: &Ui, spec: &Spec, report: impl Fn(&str)) -> Result<(), String> {
    if let Some(plan) = wake::plan(spec.protocol, &spec.settings)? {
        wake_up(ui, plan, &report).await?;
    }
    run_command(spec, report).await
}

/// Sends the Wake-on-LAN packet unless the computer already answers, then waits for it when
/// the connection goes to it directly. It connects anyway once the wait is over.
async fn wake_up(ui: &Ui, plan: WakePlan, report: &impl Fn(&str)) -> Result<(), String> {
    if answers_within(ui, plan.probe.clone(), Duration::ZERO).await {
        return Ok(());
    }
    report(&format!("Waking {}\u{2026}", plan.mac));
    hostdeck_term::wake::send(&plan)?;
    let Some((host, port)) = plan.probe.clone() else { return Ok(()) };
    report(&format!("Waiting up to a minute for {host}:{port} to answer\u{2026}"));
    if !answers_within(ui, plan.probe, WAKE_WAIT).await {
        report("It hasn\u{2019}t answered yet; connecting anyway.");
    }
    Ok(())
}

/// Whether `probe` accepts a connection within `wait`; false when there is nothing to probe.
async fn answers_within(ui: &Ui, probe: Option<(String, u16)>, wait: Duration) -> bool {
    let Some((host, port)) = probe else { return false };
    let job = async move { hostdeck_term::wake::answers((&host, port), wait).await };
    ui.background.run(job).await == Some(true)
}

async fn run_command(spec: &Spec, report: impl Fn(&str)) -> Result<(), String> {
    let Some(command) = command(spec.settings.before_connect.as_deref()) else { return Ok(()) };
    report(&format!("Running {command}\u{2026}"));
    let flags = gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_MERGE;
    let process = launcher(spec, flags).spawn(&shell(command)).map_err(|e| failed(&e.to_string()))?;
    let (printed, _) = process.communicate_utf8_future(None).await.map_err(|e| failed(&e.to_string()))?;
    let printed = printed.map(|p| p.to_string()).unwrap_or_default();
    printed.lines().for_each(&report);
    if process.is_successful() {
        return Ok(());
    }
    let last = printed.lines().rev().find(|l| !l.trim().is_empty());
    Err(failed(&last.map_or_else(|| format!("exit status {}", process.exit_status()), str::to_string)))
}

/// Runs the connection's command for after when dropped.
pub struct After(pub Spec);

impl Drop for After {
    fn drop(&mut self) {
        run_after(&self.0);
    }
}

/// Starts the connection's command for after it ends; nothing waits for it.
pub fn run_after(spec: &Spec) {
    if let Some(command) = command(spec.settings.after_disconnect.as_deref()) {
        let flags = gio::SubprocessFlags::STDOUT_SILENCE | gio::SubprocessFlags::STDERR_SILENCE;
        let _ = launcher(spec, flags).spawn(&shell(command));
    }
}

fn command(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|c| !c.is_empty())
}

fn failed(why: &str) -> String {
    format!("the command run before connecting failed: {why}")
}

fn shell(command: &str) -> [&OsStr; 3] {
    [OsStr::new("/bin/sh"), OsStr::new("-c"), OsStr::new(command)]
}

fn launcher(spec: &Spec, flags: gio::SubprocessFlags) -> gio::SubprocessLauncher {
    let launcher = gio::SubprocessLauncher::new(flags);
    launcher.set_cwd(naming::home());
    let s = &spec.settings;
    let port = s.port.map(|p| p.to_string());
    let values = [
        ("NAME", Some(&spec.title)),
        ("HOST", s.host.as_ref()),
        ("USER", s.user.as_ref()),
        ("PORT", port.as_ref()),
    ];
    for (name, value) in values {
        launcher.setenv(format!("HOSTDECK_{name}"), value.map_or("", String::as_str), true);
    }
    launcher
}
