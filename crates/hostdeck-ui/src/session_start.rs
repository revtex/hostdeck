//! What a pane runs for each remote protocol: a session to follow (SSH, Mosh, Telnet, serial),
//! or a local helper program run straight away (Docker, Kubernetes). A missing helper program
//! is a message, never a crash.

use std::path::PathBuf;

use gtk::glib;
use hostdeck_core::model::Protocol;
use hostdeck_core::{exec, mosh, naming, term_plan};
use hostdeck_session::{Handoff, Session};

use crate::state::Spec;
use crate::ui::Ui;

pub enum Started {
    /// A session to follow, the SSH link for the file browser, and whether it reconnects by
    /// itself after a drop.
    Session { session: Session, files: Option<hostdeck_ssh::Link>, auto: bool },
    /// A local program to run in the pane.
    Program(Handoff),
}

/// Starts what `spec` needs, or says why it can't.
pub fn start(ui: &Ui, spec: &Spec) -> Result<Started, String> {
    let runtime = ui.background.handle();
    match spec.protocol {
        Protocol::Ssh => ssh(ui, spec),
        Protocol::Mosh => {
            helper(mosh::CLIENT, "Mosh needs mosh-client on this computer: install the mosh package")?;
            let plan = ui.state.borrow().ssh_plan(spec)?;
            mosh::check(&plan)?;
            Ok(session(hostdeck_ssh::start_mosh(runtime, plan), false))
        }
        Protocol::Telnet => {
            let plan = term_plan::telnet(&spec.title, &spec.settings)?;
            Ok(session(hostdeck_term::start_telnet(runtime, plan.clone()), plan.reconnect))
        }
        Protocol::Serial => {
            let plan = term_plan::serial(&spec.title, &spec.settings)?;
            Ok(session(hostdeck_term::start_serial(runtime, plan.clone()), plan.reconnect))
        }
        _ => container(spec),
    }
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
    Ok(Started::Program(Handoff { argv, env: Vec::new() }))
}

/// Checks a helper program is on the `PATH`.
fn helper(program: &str, missing: &str) -> Result<PathBuf, String> {
    glib::find_program_in_path(program).ok_or_else(|| missing.to_string())
}

/// The folder helper programs start in.
pub fn helper_dir() -> PathBuf {
    naming::home()
}
