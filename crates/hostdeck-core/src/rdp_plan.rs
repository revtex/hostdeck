//! What an RDP connection has to do: the server, the login (user, Windows domain, keyring
//! entry of the password), the route (directly, perhaps through a proxy, or through SSH jump
//! hosts), how it is shown, and whether FreeRDP shows it in its own window instead.

use crate::proxy::{self, Proxy};
use crate::ssh_plan::{self, Context, SshPlan, Target};
use crate::vnc_plan;

pub const DEFAULT_PORT: u16 = 3389;

/// The desktop size asked for when the tab's size isn't known.
pub const DEFAULT_SIZE: (u16, u16) = (1280, 800);

/// Everything needed to open an RDP session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdpPlan {
    /// What prompts and messages call it.
    pub label: String,
    pub host: String,
    pub port: u16,
    /// The user name without the domain; `None` means ask.
    pub user: Option<String>,
    /// The Windows domain, from a `DOMAIN\user` login.
    pub domain: Option<String>,
    /// The keyring entry its password is saved under.
    pub secret: String,
    /// The SSH connection to the last jump host, which then reaches the server; none when it
    /// is reached directly.
    pub gateway: Option<SshPlan>,
    /// The proxy for a direct connection (with a gateway, its plan has the proxy).
    pub proxy: Option<Proxy>,
    pub view_only: bool,
    pub scale_to_window: bool,
    /// Show it in FreeRDP's own window rather than a tab.
    pub freerdp: bool,
    /// The remote desktop's size: the tab's, set by the window before connecting.
    pub size: (u16, u16),
}

/// Works out the plan, or says what is wrong.
pub fn plan(context: &Context, target: &Target) -> Result<RdpPlan, String> {
    let hop = ssh_plan::endpoint(context.profiles, (target, DEFAULT_PORT))?;
    let settings = target.settings;
    let proxy_text = settings.proxy.as_deref().or(context.default_proxy).unwrap_or_default();
    let proxy = proxy::parse(proxy_text)?;
    let gateway = vnc_plan::gateway(context, (target, proxy.clone()))?;
    let (domain, user) = split_login(hop.user.as_deref());
    Ok(RdpPlan {
        label: hop.label,
        host: hop.host,
        port: hop.port,
        user,
        domain,
        secret: hop.secret,
        proxy: if gateway.is_some() { None } else { proxy },
        gateway,
        view_only: settings.view_only.unwrap_or(false),
        scale_to_window: settings.scale_to_window.unwrap_or(true),
        freerdp: settings.open_in_freerdp.unwrap_or(false),
        size: DEFAULT_SIZE,
    })
}

/// `DOMAIN\user` as (domain, user); `user@domain` stays whole, as Windows takes it so.
pub fn split_login(login: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(login) = login.map(str::trim).filter(|l| !l.is_empty()) else { return (None, None) };
    match login.split_once('\\') {
        Some((domain, user)) if !domain.is_empty() => (Some(domain.into()), Some(user.into())),
        Some((_, user)) => (None, Some(user.into())),
        None => (None, Some(login.into())),
    }
}

/// The user as the login prompt shows it: `DOMAIN\user` or `user`.
pub fn login_name((domain, user): (Option<&str>, &str)) -> String {
    match domain {
        Some(domain) => format!("{domain}\\{user}"),
        None => user.to_string(),
    }
}

/// The largest desktop side RDP allows.
const LARGEST: i32 = 8192;

/// The desktop size for a tab of `width` by `height` pixels: an even width, as some servers
/// need, and the default when the tab is too small to be a desktop (or not laid out yet).
pub fn fit_size((width, height): (i32, i32)) -> (u16, u16) {
    if width < 200 || height < 200 {
        return DEFAULT_SIZE;
    }
    let side = |pixels: i32| u16::try_from(pixels.min(LARGEST)).unwrap_or(DEFAULT_SIZE.0);
    (side(width & !1), side(height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Connection, Protocol, Settings};
    use crate::tree::Tree;

    fn planned(settings: Settings, tree: &Tree) -> Result<RdpPlan, String> {
        let context = Context { tree, profiles: &[], default_proxy: None };
        plan(&context, &Target { id: Some("r1"), name: "desk", settings: &settings })
    }

    #[test]
    fn tab_sizes_become_desktop_sizes() {
        assert_eq!(fit_size((1001, 700)), (1000, 700));
        assert_eq!(fit_size((0, 0)), DEFAULT_SIZE);
        assert_eq!(fit_size((20000, 199)), DEFAULT_SIZE);
        assert_eq!(fit_size((20000, 9000)), (8192, 8192));
    }

    #[test]
    fn direct_connections_take_the_login_apart() {
        let tree = Tree::default();
        let settings =
            Settings { host: Some("win".into()), user: Some("CORP\\ann".into()), ..Settings::default() };
        let plan = planned(settings, &tree).unwrap();
        assert_eq!((plan.host.as_str(), plan.port), ("win", 3389));
        assert_eq!((plan.domain.as_deref(), plan.user.as_deref()), (Some("CORP"), Some("ann")));
        assert!(plan.scale_to_window && !plan.view_only && !plan.freerdp && plan.gateway.is_none());
        assert!(planned(Settings::default(), &tree).is_err());
    }

    #[test]
    fn logins_split_on_the_backslash_only() {
        assert_eq!(split_login(Some("ann@corp.example")), (None, Some("ann@corp.example".into())));
        assert_eq!(split_login(Some("\\ann")), (None, Some("ann".into())));
        assert_eq!(split_login(Some("  ")), (None, None));
        assert_eq!(login_name((Some("CORP"), "ann")), "CORP\\ann");
        assert_eq!(login_name((None, "ann")), "ann");
    }

    #[test]
    fn jump_hosts_become_an_ssh_gateway() {
        let mut tree = Tree::default();
        let mut bastion = Connection::new("bastion", Protocol::Ssh);
        bastion.settings.host = Some("bastion.example".into());
        tree.root.connections.push(bastion);
        let settings = Settings {
            host: Some("10.0.0.5".into()),
            jump: Some("bastion".into()),
            open_in_freerdp: Some(true),
            ..Settings::default()
        };
        let plan = planned(settings, &tree).unwrap();
        assert_eq!(plan.gateway.unwrap().target.host, "bastion.example");
        assert!(plan.freerdp && plan.proxy.is_none());
    }
}
