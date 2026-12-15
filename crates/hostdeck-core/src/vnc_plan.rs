//! What a VNC connection has to do: the server, the keyring entry of its password, the route
//! (directly, perhaps through a proxy, or through SSH jump hosts) and how it is shown.

use crate::proxy::{self, Proxy};
use crate::ssh_plan::{self, Context, DEFAULT_KEEPALIVE, SshPlan, Target};

/// The port of display 0.
pub const DEFAULT_PORT: u16 = 5900;

/// Everything needed to open a VNC session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VncPlan {
    /// What prompts and messages call it.
    pub label: String,
    pub host: String,
    pub port: u16,
    /// The keyring entry its password is saved under.
    pub secret: String,
    /// The SSH connection to the last jump host, which then reaches the VNC server; none when
    /// it is reached directly.
    pub gateway: Option<SshPlan>,
    /// The proxy for a direct connection (with a gateway, its plan has the proxy).
    pub proxy: Option<Proxy>,
    pub view_only: bool,
    pub scale_to_window: bool,
}

/// Works out the plan, or says what is wrong.
pub fn plan(context: &Context, target: &Target) -> Result<VncPlan, String> {
    let hop = ssh_plan::endpoint(context.profiles, (target, DEFAULT_PORT))?;
    let settings = target.settings;
    let proxy_text = settings.proxy.as_deref().or(context.default_proxy).unwrap_or_default();
    let proxy = proxy::parse(proxy_text)?;
    let gateway = gateway(context, (target, proxy.clone()))?;
    Ok(VncPlan {
        label: hop.label,
        host: hop.host,
        port: port(hop.port),
        secret: hop.secret,
        proxy: if gateway.is_some() { None } else { proxy },
        gateway,
        view_only: settings.view_only.unwrap_or(false),
        scale_to_window: settings.scale_to_window.unwrap_or(true),
    })
}

/// VNC's habit: a "port" under 100 is a display number, which is 5900 higher.
pub fn port(given: u16) -> u16 {
    if given < 100 { DEFAULT_PORT + given } else { given }
}

/// The last jump host as an SSH target, reached through the ones before it (also for RDP).
pub(crate) fn gateway(
    context: &Context,
    (target, proxy): (&Target, Option<Proxy>),
) -> Result<Option<SshPlan>, String> {
    let settings = target.settings;
    let mut jumps = ssh_plan::jumps(context, settings.jump.as_deref().unwrap_or_default())?;
    let Some(last) = jumps.pop() else { return Ok(None) };
    Ok(Some(SshPlan {
        jumps,
        target: last,
        proxy,
        keepalive: settings.keepalive.unwrap_or(DEFAULT_KEEPALIVE),
        command: None,
        reconnect: false,
        x11: false,
        forward_agent: false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Connection, Protocol, Settings};
    use crate::tree::Tree;

    fn planned(settings: Settings, tree: &Tree) -> Result<VncPlan, String> {
        let context = Context { tree, profiles: &[], default_proxy: None };
        plan(&context, &Target { id: Some("v1"), name: "desk", settings: &settings })
    }

    #[test]
    fn direct_connections_use_vnc_ports() {
        let tree = Tree::default();
        let settings = Settings { host: Some("pi".into()), port: Some(1), ..Settings::default() };
        let plan = planned(settings, &tree).unwrap();
        assert_eq!((plan.host.as_str(), plan.port, plan.gateway), ("pi", 5901, None));
        assert!(plan.scale_to_window && !plan.view_only);
        assert_eq!((port(0), port(5905), port(443)), (5900, 5905, 443));
        assert!(planned(Settings::default(), &tree).is_err());
    }

    #[test]
    fn jump_hosts_become_an_ssh_gateway() {
        let mut tree = Tree::default();
        let mut bastion = Connection::new("bastion", Protocol::Ssh);
        bastion.settings.host = Some("bastion.example".into());
        tree.root.connections.push(bastion);
        let settings = Settings {
            host: Some("10.0.0.5".into()),
            jump: Some("edge.example, bastion".into()),
            proxy: Some("socks5://127.0.0.1:1080".into()),
            ..Settings::default()
        };
        let plan = planned(settings, &tree).unwrap();
        let gateway = plan.gateway.unwrap();
        assert_eq!(gateway.target.host, "bastion.example");
        assert_eq!(gateway.jumps.len(), 1);
        assert!(gateway.proxy.is_some() && plan.proxy.is_none() && !gateway.x11);
    }
}
