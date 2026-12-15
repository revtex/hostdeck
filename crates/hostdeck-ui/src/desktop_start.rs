//! Starting a remote desktop tab's session, VNC or RDP (or RDP in FreeRDP's own window), on a
//! stream opened directly (perhaps through a proxy) or through SSH jump hosts.

use std::sync::Arc;

use gtk::glib;
use hostdeck_core::freerdp;
use hostdeck_core::model::Protocol;
use hostdeck_core::proxy::Proxy;
use hostdeck_core::rdp_plan::{self, RdpPlan};
use hostdeck_core::ssh_plan::SshPlan;
use hostdeck_core::vnc_plan::VncPlan;
use hostdeck_session::{Connect, Session};
use hostdeck_ssh::Route;
use tokio::runtime::Handle;

use crate::state::Spec;
use crate::ui::Ui;

/// Where the stream goes, and how.
struct Endpoint {
    host: String,
    port: u16,
    gateway: Option<SshPlan>,
    proxy: Option<Proxy>,
}

/// Starts the session for `spec`; `space` is the room the tab has for the desktop, which an
/// RDP desktop is made to fit.
pub fn start(ui: &Ui, (spec, space): (&Spec, (i32, i32))) -> Result<Session, String> {
    let runtime = ui.background.handle();
    let state = ui.state.borrow();
    if spec.protocol == Protocol::Rdp {
        return start_rdp(runtime, (state.rdp_plan(spec)?, space));
    }
    let plan = state.vnc_plan(spec)?;
    let connect = connector(Endpoint::of_vnc(&plan));
    Ok(hostdeck_vnc::start(runtime, (plan, connect)))
}

/// RDP in the tab, or in FreeRDP's own window when the connection asks for that and FreeRDP
/// is installed.
fn start_rdp(runtime: &Handle, (plan, space): (RdpPlan, (i32, i32))) -> Result<Session, String> {
    let plan = RdpPlan { size: rdp_plan::fit_size(space), ..plan };
    let connect = connector(Endpoint::of_rdp(&plan));
    if !plan.freerdp {
        return Ok(hostdeck_rdp::start(runtime, (plan, connect)));
    }
    let program = freerdp::PROGRAMS.iter().find_map(glib::find_program_in_path).ok_or(
        "Opening in FreeRDP\u{2019}s own window needs FreeRDP 3 on this computer: install the freerdp package",
    )?;
    Ok(hostdeck_rdp::start_in_freerdp(runtime, (plan, connect, program)))
}

impl Endpoint {
    fn of_rdp(plan: &RdpPlan) -> Endpoint {
        let (gateway, proxy) = (plan.gateway.clone(), plan.proxy.clone());
        Endpoint { host: plan.host.clone(), port: plan.port, gateway, proxy }
    }

    fn of_vnc(plan: &VncPlan) -> Endpoint {
        let (gateway, proxy) = (plan.gateway.clone(), plan.proxy.clone());
        Endpoint { host: plan.host.clone(), port: plan.port, gateway, proxy }
    }
}

/// Opens the stream to the server, through the SSH jump hosts when there are any.
fn connector(endpoint: Endpoint) -> Connect {
    let endpoint = Arc::new(endpoint);
    Box::new(move |events| {
        let endpoint = endpoint.clone();
        Box::pin(async move {
            let route = match &endpoint.gateway {
                Some(gateway) => Route::Gateway(gateway),
                None => Route::Direct(endpoint.proxy.as_ref()),
            };
            let address = (endpoint.host.as_str(), endpoint.port);
            hostdeck_ssh::open_stream(route, address, &events).await.map_err(|f| f.0)
        })
    })
}
