//! Mosh: the built-in SSH starts `mosh-server` on the host, which answers with a UDP port and a
//! session key; then the local `mosh-client` (an optional helper) takes over the terminal.

use crate::ssh_plan::SshPlan;

/// The local helper program.
pub const CLIENT: &str = "mosh-client";
/// The environment variable that carries the session key to the client.
pub const KEY_VARIABLE: &str = "MOSH_KEY";

/// The command run over SSH. `lang` is this computer's `LANG`, passed on when it is UTF-8 so the
/// server's terminal matches; mosh needs UTF-8 either way.
pub fn server_command(lang: Option<&str>) -> String {
    let utf8 = |l: &&str| {
        let lower = l.to_ascii_lowercase();
        lower.ends_with(".utf-8") || lower.ends_with(".utf8")
    };
    let lang =
        lang.filter(utf8).filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c)));
    format!("mosh-server new -s -c 256 -l LANG={}", lang.unwrap_or("C.UTF-8"))
}

/// The port and key from the server's `MOSH CONNECT PORT KEY` line.
pub fn parse_connect(output: &str) -> Option<(u16, String)> {
    output.lines().find_map(|line| {
        let mut words = line.trim().strip_prefix("MOSH CONNECT ")?.split_whitespace();
        let port = words.next()?.parse::<u16>().ok().filter(|p| *p > 0)?;
        let key = words.next().filter(|k| k.len() >= 16)?;
        Some((port, key.to_string()))
    })
}

/// The client's arguments; the key goes in [`KEY_VARIABLE`], never on the command line.
pub fn client_argv(address: &str, port: u16) -> Vec<String> {
    vec![CLIENT.to_string(), address.to_string(), port.to_string()]
}

/// Mosh talks UDP straight to the host, so it can't go through jump hosts or proxies.
pub fn check(plan: &SshPlan) -> Result<(), String> {
    if !plan.jumps.is_empty() {
        return Err("Mosh can't go through jump hosts: it needs to reach the host directly".into());
    }
    if plan.proxy.is_some() {
        return Err("Mosh can't go through a proxy: set the connection's proxy to none".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssh_plan::Hop;

    #[test]
    fn the_server_gets_a_utf8_language() {
        assert_eq!(server_command(Some("en_GB.UTF-8")), "mosh-server new -s -c 256 -l LANG=en_GB.UTF-8");
        assert!(server_command(Some("C")).ends_with("LANG=C.UTF-8"));
        assert!(server_command(Some("x.utf8;rm")).ends_with("LANG=C.UTF-8"));
        assert!(server_command(None).ends_with("LANG=C.UTF-8"));
    }

    #[test]
    fn connect_lines_give_port_and_key() {
        let output = "\r\nMOSH CONNECT 60001 4NeCCgvZFe2RnPgrcU1PQw\r\n\r\nmosh-server (mosh 1.4.0)\r\n";
        assert_eq!(parse_connect(output), Some((60001, "4NeCCgvZFe2RnPgrcU1PQw".into())));
        assert_eq!(parse_connect("MOSH CONNECT 0 4NeCCgvZFe2RnPgrcU1PQw"), None);
        assert_eq!(parse_connect("MOSH CONNECT 60001 short"), None);
        assert_eq!(parse_connect("bash: mosh-server: command not found"), None);
        assert_eq!(client_argv("192.0.2.1", 60001), ["mosh-client", "192.0.2.1", "60001"]);
    }

    #[test]
    fn mosh_needs_a_direct_route() {
        let hop = Hop {
            label: "h".into(),
            host: "h".into(),
            port: 22,
            user: None,
            identity_file: None,
            secret: String::new(),
        };
        let plan = SshPlan {
            jumps: vec![],
            target: hop.clone(),
            proxy: None,
            keepalive: 0,
            command: None,
            reconnect: false,
            x11: false,
            forward_agent: false,
        };
        assert!(check(&plan).is_ok());
        assert!(check(&SshPlan { jumps: vec![hop], ..plan.clone() }).unwrap_err().contains("jump"));
        let proxy = crate::proxy::parse("socks5://p:1080").unwrap();
        assert!(check(&SshPlan { proxy, ..plan }).unwrap_err().contains("proxy"));
    }
}
