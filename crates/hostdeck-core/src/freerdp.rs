//! FreeRDP 3, the optional helper that shows an RDP connection in its own window: which
//! programs are looked for, what it is told, and what its log means. It reaches the
//! server through a relay on this computer, and is told to accept only the certificate
//! Hostdeck already checked. Its arguments go one a line on its standard input, so the
//! password never shows in the process list. Its log goes to a file Hostdeck reads as it is
//! written, which says when it has logged in and why it stopped.

use crate::rdp_plan::RdpPlan;

/// FreeRDP 3's programs, in the order they are looked for.
pub const PROGRAMS: [&str; 2] = ["xfreerdp3", "sdl-freerdp3"];

/// The argument that makes FreeRDP read the others from its standard input.
pub const ARGS_FROM_STDIN: &str = "/args-from:stdin";

/// The environment that sends FreeRDP's log to the file `name` in `folder`, which it writes as
/// it goes (its standard output is buffered, so its notes would come only at the end).
pub fn log_env(folder: &str, name: &str) -> [(&'static str, String); 3] {
    [
        ("WLOG_APPENDER", "FILE".to_string()),
        ("WLOG_FILEAPPENDER_OUTPUT_FILE_PATH", folder.to_string()),
        ("WLOG_FILEAPPENDER_OUTPUT_FILE_NAME", name.to_string()),
    ]
}

/// What a FreeRDP run needs besides the plan.
pub struct Launch<'a> {
    /// The relay's port on this computer.
    pub port: u16,
    /// The certificate's SHA-256 fingerprint, as Hostdeck shows it (`AB:CD:…`).
    pub fingerprint: &'a str,
    pub domain: Option<&'a str>,
    pub user: &'a str,
    pub password: &'a str,
}

/// FreeRDP's arguments, one a line.
pub fn args(plan: &RdpPlan, launch: &Launch) -> String {
    let fingerprint = launch.fingerprint.replace(':', "").to_lowercase();
    let mut args = vec![
        format!("/v:127.0.0.1:{}", launch.port),
        format!("/cert:deny,fingerprint:sha256:{fingerprint}"),
        format!("/u:{}", launch.user),
        format!("/p:{}", launch.password),
        format!("/size:{}x{}", plan.size.0, plan.size.1),
        format!("/title:{}", plan.label),
        // Scaled to the window, or the remote desktop follows the window's size; FreeRDP
        // refuses both at once.
        (if plan.scale_to_window { "/smart-sizing" } else { "/dynamic-resolution" }).to_string(),
    ];
    args.extend(launch.domain.map(|domain| format!("/d:{domain}")));
    args.iter().map(|arg| format!("{arg}\n")).collect()
}

/// What FreeRDP's log says, line by line.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Log {
    /// It logged in: it set up its screen, which it does only after the login.
    pub logged_in: bool,
    /// The server refused the login.
    pub refused: bool,
    /// The error to show: its last connection error (`ERRCONNECT_…`), or else the last
    /// error line.
    pub last: Option<String>,
    /// Whether `last` is a connection error.
    coded: bool,
}

/// The names FreeRDP gives a refused login.
const REFUSALS: [&str; 4] =
    ["LOGON_FAILURE", "AUTHENTICATION_FAILED", "WRONG_PASSWORD", "PASSWORD_MUST_CHANGE"];

/// The error FreeRDP logs whenever it stops early, whatever the reason; it never says why.
const CANCELLED: &str = "CONNECT_CANCELLED";

/// The note FreeRDP logs when it sets up its screen, after logging in.
const LOGGED_IN: &str = "[gdi_init_ex]";

impl Log {
    /// Takes in one line of its log.
    pub fn read(&mut self, line: &str) {
        self.logged_in |= line.contains(LOGGED_IN);
        self.refused |= REFUSALS.iter().any(|refusal| line.contains(refusal));
        let Some((_, error)) = line.split_once("[ERROR]") else { return };
        let message = error.rsplit_once("]: ").map_or(error, |(_, message)| message).trim();
        if message.contains(CANCELLED) {
            return;
        }
        let coded = message.starts_with("ERRCONNECT_");
        if coded || !self.coded {
            self.last = Some(message.to_string());
            self.coded = coded;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> RdpPlan {
        RdpPlan {
            label: "desk".into(),
            host: "win".into(),
            port: 3389,
            user: None,
            domain: None,
            secret: "rdp/desk".into(),
            gateway: None,
            proxy: None,
            view_only: false,
            scale_to_window: true,
            freerdp: true,
            size: (1280, 800),
        }
    }

    #[test]
    fn freerdp_is_told_the_relay_the_certificate_and_the_login() {
        let launch =
            Launch { port: 40000, fingerprint: "AB:0C", domain: Some("CORP"), user: "ann", password: "p w" };
        let args = args(&plan(), &launch);
        let lines: Vec<&str> = args.lines().collect();
        assert_eq!(
            lines[..4],
            ["/v:127.0.0.1:40000", "/cert:deny,fingerprint:sha256:ab0c", "/u:ann", "/p:p w"]
        );
        assert!(lines.contains(&"/d:CORP") && lines.contains(&"/smart-sizing"));
        assert!(!lines.contains(&"/dynamic-resolution") && args.ends_with('\n'));
        let unscaled = RdpPlan { scale_to_window: false, ..plan() };
        assert!(super::args(&unscaled, &launch).lines().any(|line| line == "/dynamic-resolution"));
    }

    #[test]
    fn errors_are_read_from_its_log() {
        let mut errors = Log::default();
        errors.read("[12:00:01:123] [1:2] [WARN][com.freerdp.core] - something");
        assert_eq!(errors, Log::default());
        errors.read(
            "[12:00:02:456] [1:2] [ERROR][com.freerdp.core] - [nla_recv_pdu]: ERRCONNECT_LOGON_FAILURE",
        );
        errors.read("[12:00:02:457] [1:2] [ERROR][com.freerdp.core.rdp] - [rdp_recv]: nla_recv_pdu() fail");
        errors.read("[12:00:02:458] [1:2] [ERROR][com.freerdp.core] - [abort]: ERRCONNECT_CONNECT_CANCELLED [0x2000B]");
        assert!(errors.refused && !errors.logged_in);
        assert_eq!(errors.last.as_deref(), Some("ERRCONNECT_LOGON_FAILURE"));
        errors.read("[12:00:03:000] [1:2] [INFO][com.freerdp.gdi] - [gdi_init_ex]: Local framebuffer format");
        assert!(errors.logged_in);
    }

    #[test]
    fn a_stop_from_outside_says_why_not_that_it_was_cancelled() {
        let mut log = Log::default();
        log.read(
            "[1] [ERROR][com.freerdp.utils.signal] - [fsig_term_handler]: Caught signal 'Terminated' [15]",
        );
        log.read(
            "[2] [ERROR][com.freerdp.core] - [sig_abort_connect]: ERRCONNECT_CONNECT_CANCELLED [0x0002000B]",
        );
        assert_eq!(log.last.as_deref(), Some("Caught signal 'Terminated' [15]"));
    }
}
