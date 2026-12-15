//! What a pane runs for each protocol: a session to follow (SSH, Mosh, Telnet, serial), or a
//! local program run straight away (the shell or a saved command, Docker's and Kubernetes'
//! helpers). A missing helper program is a message, never a crash.

use std::path::PathBuf;

use gtk::glib;
use hostdeck_core::model::Protocol;
use hostdeck_core::{exec, mosh, naming, term_plan};
use hostdeck_session::Session;

use crate::launch;
use crate::local_pty::Program;
use crate::state::Spec;
use crate::ui::Ui;

pub enum Started {
    /// A session to follow, the SSH link for the file browser, and whether it reconnects by
    /// itself after a drop.
    Session { session: Session, files: Option<hostdeck_ssh::Link>, auto: bool },
    /// A local program to run in the pane.
    Program(Program),
}

/// Starts what `spec` needs, or says why it can't.
pub fn start(ui: &Ui, spec: &Spec) -> Result<Started, String> {
    match spec.protocol {
        Protocol::Ssh => ssh(ui, spec),
        Protocol::Mosh => mosh(ui, spec),
        Protocol::Telnet | Protocol::Serial => line(ui, spec),
        Protocol::Local => Ok(Started::Program(local(spec))),
        _ => container(spec),
    }
}

fn mosh(ui: &Ui, spec: &Spec) -> Result<Started, String> {
    helper(mosh::CLIENT, "Mosh needs mosh-client on this computer: install the mosh package")?;
    let plan = ui.state.borrow().ssh_plan(spec)?;
    mosh::check(&plan)?;
    Ok(session(hostdeck_ssh::start_mosh(ui.background.handle(), plan), false))
}

/// Telnet or a serial line.
fn line(ui: &Ui, spec: &Spec) -> Result<Started, String> {
    let runtime = ui.background.handle();
    if spec.protocol == Protocol::Telnet {
        let plan = term_plan::telnet(&spec.title, &spec.settings)?;
        return Ok(session(hostdeck_term::start_telnet(runtime, plan.clone()), plan.reconnect));
    }
    let plan = term_plan::serial(&spec.title, &spec.settings)?;
    Ok(session(hostdeck_term::start_serial(runtime, plan.clone()), plan.reconnect))
}

fn ssh(ui: &Ui, spec: &Spec) -> Result<Started, String> {
    let plan = ui.state.borrow().ssh_plan(spec)?;
    let auto = plan.reconnect;
    let (session, link) = hostdeck_ssh::start(ui.background.handle(), plan);
    Ok(Started::Session { session, files: Some(link), auto })
}

fn session(session: Session, auto: bool) -> Started {
    Started::Session { session, files: None, auto }
}

/// The user's shell, or the saved command through it.
fn local(spec: &Spec) -> Program {
    let shell = std::env::var("SHELL").ok();
    Program {
        argv: launch::local_argv(&spec.settings, shell.as_deref()),
        env: Vec::new(),
        dir: launch::working_dir(&spec.settings, &naming::home()),
        reported_as: None,
    }
}

/// `docker exec` or `kubectl exec`, when the helper program is installed.
fn container(spec: &Spec) -> Result<Started, String> {
    let argv = match spec.protocol {
        Protocol::Kubernetes => {
            helper(exec::KUBECTL, "Kubernetes terminals need kubectl on this computer: install kubectl")?;
            exec::kubectl_argv(&spec.title, &spec.settings)?
        }
        _ => {
            helper(
                exec::DOCKER,
                "Docker terminals need the docker program on this computer: install Docker",
            )?;
            exec::docker_argv(&spec.title, &spec.settings)?
        }
    };
    let reported_as = Some(spec.protocol.label().to_string());
    Ok(Started::Program(Program { argv, env: Vec::new(), dir: helper_dir(), reported_as }))
}

/// Checks a helper program is on the `PATH`.
fn helper(program: &str, missing: &str) -> Result<PathBuf, String> {
    glib::find_program_in_path(program).ok_or_else(|| missing.to_string())
}

/// The folder helper programs start in.
pub fn helper_dir() -> PathBuf {
    naming::home()
}
