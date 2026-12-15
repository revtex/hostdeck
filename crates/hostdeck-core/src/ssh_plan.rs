//! What an SSH connection has to do, worked out before any network work: the jump hosts in
//! order, the target, the proxy for the first hop, and which saved secret each hop uses.

use crate::credentials::{self, CredentialProfile};
use crate::model::{Protocol, Settings};
use crate::naming;
use crate::proxy::{self, Proxy};
use crate::tree::Tree;

/// Seconds between keepalives when a connection doesn't say.
pub const DEFAULT_KEEPALIVE: u32 = 30;

/// One SSH server on the way: a jump host or the target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hop {
    /// What prompts and messages call it.
    pub label: String,
    pub host: String,
    pub port: u16,
    /// `None` means the local user name.
    pub user: Option<String>,
    pub identity_file: Option<String>,
    /// The keyring entry its password is saved under.
    pub secret: String,
}

/// Everything needed to open an SSH terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SshPlan {
    /// Jump hosts, first to last.
    pub jumps: Vec<Hop>,
    pub target: Hop,
    /// How to reach the first hop.
    pub proxy: Option<Proxy>,
    /// Seconds; 0 means off.
    pub keepalive: u32,
    /// Run this instead of a login shell.
    pub command: Option<String>,
    pub reconnect: bool,
    /// Forward X11 to this computer's display.
    pub x11: bool,
    /// Let the server use this computer's SSH agent.
    pub forward_agent: bool,
}

/// What a plan is made from besides the connection itself.
pub struct Context<'a> {
    pub tree: &'a Tree,
    pub profiles: &'a [CredentialProfile],
    /// The app-wide proxy, used when a connection sets none.
    pub default_proxy: Option<&'a str>,
}

/// The connection to plan: saved (with an id) or typed into quick connect (without).
pub struct Target<'a> {
    pub id: Option<&'a str>,
    pub name: &'a str,
    /// Its settings with everything inherited from its folders filled in.
    pub settings: &'a Settings,
}

/// Works out the plan, or says (to people) what is missing.
pub fn plan(context: &Context, target: &Target) -> Result<SshPlan, String> {
    let settings = target.settings;
    let proxy_text = settings.proxy.as_deref().or(context.default_proxy).unwrap_or_default();
    Ok(SshPlan {
        jumps: jumps(context, settings.jump.as_deref().unwrap_or_default())?,
        target: hop(context.profiles, target)?,
        proxy: proxy::parse(proxy_text)?,
        keepalive: settings.keepalive.unwrap_or(DEFAULT_KEEPALIVE),
        command: settings.command.clone().filter(|c| !c.trim().is_empty()),
        reconnect: settings.reconnect.unwrap_or(false),
        x11: settings.x11.unwrap_or(false),
        forward_agent: settings.forward_agent.unwrap_or(false),
    })
}

/// The keyring entry for a key file's passphrase, by its full path, so every spelling of the
/// same file finds the same entry.
pub fn passphrase_secret(path: &str) -> String {
    format!("key:{}", naming::expand_home(path).display())
}

/// The keyring entry for a credential profile's password.
pub fn profile_secret(id: &str) -> String {
    format!("profile:{id}")
}

/// The keyring entry for a saved connection's own password.
pub fn connection_secret(id: &str) -> String {
    format!("connection:{id}")
}

fn hop(profiles: &[CredentialProfile], target: &Target) -> Result<Hop, String> {
    endpoint(profiles, (target, 22))
}

/// The server a connection reaches, with its login and keyring entry, for any protocol that
/// logs in with a user and password; `default_port` when the connection sets none.
pub fn endpoint(
    profiles: &[CredentialProfile],
    (target, default_port): (&Target, u16),
) -> Result<Hop, String> {
    let settings = credentials::apply(target.settings, profiles);
    let host = settings.host.clone().filter(|h| !h.trim().is_empty());
    let host = host.ok_or_else(|| format!("\u{201c}{}\u{201d} has no host", target.name))?;
    let port = settings.port.unwrap_or(default_port);
    Ok(Hop {
        label: target.name.to_string(),
        secret: secret_for(profiles, target, &settings, (&host, port)),
        host,
        port,
        user: settings.user.clone(),
        identity_file: settings.identity_file.clone(),
    })
}

/// A profile's password is shared by everything using it; otherwise each saved connection
/// has its own, and an unsaved one is known by its address.
fn secret_for(
    profiles: &[CredentialProfile],
    target: &Target,
    settings: &Settings,
    (host, port): (&str, u16),
) -> String {
    if let Some(profile) = credentials::find(profiles, settings) {
        return profile_secret(&profile.id);
    }
    match target.id {
        Some(id) => connection_secret(id),
        None => format!("address:{}@{host}:{port}", settings.user.as_deref().unwrap_or_default()),
    }
}

/// The jump hosts in `text`: saved SSH connections by name, or `[user@]host[:port]`, separated
/// by commas. A jump host's own jump setting isn't followed.
pub(crate) fn jumps(context: &Context, text: &str) -> Result<Vec<Hop>, String> {
    let names = text.split(',').map(str::trim).filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("none"));
    names.map(|name| jump(context, name)).collect()
}

fn jump(context: &Context, name: &str) -> Result<Hop, String> {
    if let Some((path, saved)) = saved_ssh(context.tree, name) {
        let settings = context.tree.resolve(&path, &saved.settings);
        return hop(
            context.profiles,
            &Target { id: Some(&saved.id), name: &saved.name, settings: &settings },
        );
    }
    let settings =
        crate::quick::parse_address(name).map_err(|e| format!("jump host \u{201c}{name}\u{201d}: {e}"))?;
    hop(context.profiles, &Target { id: None, name, settings: &settings })
}

fn saved_ssh<'a>(tree: &'a Tree, name: &str) -> Option<(Vec<String>, &'a crate::model::Connection)> {
    let mut found = tree.connections().into_iter();
    found.find(|(_, c)| c.protocol == Protocol::Ssh && c.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Connection;

    fn settings(host: &str) -> Settings {
        Settings { host: Some(host.into()), ..Settings::default() }
    }

    fn tree_with_bastion() -> Tree {
        let mut tree = Tree::default();
        let mut bastion = Connection::new("Bastion", Protocol::Ssh);
        bastion.id = "b1".into();
        bastion.settings = Settings { user: Some("jump".into()), port: Some(2201), ..settings("10.0.0.1") };
        tree.add_connection(&[], bastion).unwrap();
        tree
    }

    fn plan_for(tree: &Tree, own: Settings) -> Result<SshPlan, String> {
        let context = Context { tree, profiles: &[], default_proxy: Some("socks5://127.0.0.1:1080") };
        plan(&context, &Target { id: Some("t1"), name: "Target", settings: &own })
    }

    #[test]
    fn jumps_by_saved_name_or_address() {
        let tree = tree_with_bastion();
        let own = Settings { jump: Some("bastion, ops@edge:2022".into()), ..settings("db") };
        let plan = plan_for(&tree, own).unwrap();
        let jumps: Vec<_> = plan.jumps.iter().map(|h| (h.host.as_str(), h.port, h.user.as_deref())).collect();
        assert_eq!(jumps, [("10.0.0.1", 2201, Some("jump")), ("edge", 2022, Some("ops"))]);
        assert_eq!(plan.jumps[0].secret, "connection:b1");
        assert_eq!(plan.jumps[1].secret, "address:ops@edge:2022");
        assert_eq!((plan.target.port, plan.target.secret.as_str()), (22, "connection:t1"));
    }

    #[test]
    fn defaults_and_overrides() {
        let tree = Tree::default();
        let plan = plan_for(&tree, settings("h")).unwrap();
        assert_eq!(plan.proxy.map(|p| p.port), Some(1080));
        assert_eq!((plan.keepalive, plan.reconnect, plan.command), (DEFAULT_KEEPALIVE, false, None));
        let own = Settings { proxy: Some("none".into()), keepalive: Some(0), ..settings("h") };
        let plan = plan_for(&tree, own).unwrap();
        assert_eq!((plan.proxy, plan.keepalive), (None, 0));
    }

    #[test]
    fn profiles_supply_user_and_secret() {
        let profiles =
            [CredentialProfile { id: "p".into(), user: Some("ops".into()), ..CredentialProfile::new("Ops") }];
        let tree = Tree::default();
        let context = Context { tree: &tree, profiles: &profiles, default_proxy: None };
        let own = Settings { credentials: Some("p".into()), ..settings("h") };
        let hop = plan(&context, &Target { id: Some("t"), name: "T", settings: &own }).unwrap().target;
        assert_eq!((hop.user.as_deref(), hop.secret.as_str()), (Some("ops"), "profile:p"));
    }

    #[test]
    fn mistakes_are_explained() {
        let tree = Tree::default();
        assert!(plan_for(&tree, Settings::default()).unwrap_err().contains("no host"));
        let bad_jump = Settings { jump: Some("a:b:c:x".into()), ..settings("h") };
        assert!(plan_for(&tree, bad_jump).is_ok_and(|p| p.jumps[0].host == "a:b:c:x"));
        let bad_port = Settings { jump: Some("edge:99999".into()), ..settings("h") };
        assert!(plan_for(&tree, bad_port).unwrap_err().contains("jump host"));
        assert_eq!(passphrase_secret("/k"), "key:/k");
        assert_eq!(
            passphrase_secret("~/k"),
            passphrase_secret(&naming::home().join("k").display().to_string())
        );
    }
}
