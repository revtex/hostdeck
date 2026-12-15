//! What an FTP file browser has to do: the server, the login, the encryption and the keyring
//! entry of the password.

use crate::credentials::CredentialProfile;
use crate::ssh_plan::{self, Target};

/// How the FTP connection is encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    /// FTPS: plain FTP that switches to TLS before logging in (`AUTH TLS`). The default.
    Explicit,
    /// FTPS that starts with TLS, usually on port 990.
    Implicit,
    /// No encryption: the password and files cross the network as they are.
    None,
}

/// The saved words and labels, in menu order; the first is the default.
pub const SECURITY_CHOICES: [(&str, &str); 3] = [
    ("explicit", "FTPS, Explicit TLS"),
    ("implicit", "FTPS, Implicit TLS"),
    ("none", "None (password sent unencrypted)"),
];

/// The user name for a login without an account.
pub const ANONYMOUS: &str = "anonymous";

/// Everything needed to open an FTP browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FtpPlan {
    /// What prompts and messages call it.
    pub label: String,
    pub host: String,
    pub port: u16,
    /// The login; [`ANONYMOUS`] when the connection names none.
    pub user: String,
    pub security: Security,
    /// The keyring entry its password is saved under.
    pub secret: String,
}

/// Works out the plan, or says what is wrong.
pub fn plan(profiles: &[CredentialProfile], target: &Target) -> Result<FtpPlan, String> {
    let security = security(target.settings.ftp_security.as_deref().unwrap_or("explicit"))?;
    let default_port = default_port(target.settings.ftp_security.as_deref());
    let hop = ssh_plan::endpoint(profiles, (target, default_port))?;
    Ok(FtpPlan {
        label: hop.label,
        host: hop.host,
        port: hop.port,
        user: hop.user.filter(|u| !u.trim().is_empty()).unwrap_or_else(|| ANONYMOUS.to_string()),
        security,
        secret: hop.secret,
    })
}

/// The usual port for a saved security word.
pub fn default_port(word: Option<&str>) -> u16 {
    match security(word.unwrap_or_default()) {
        Ok(Security::Implicit) => 990,
        _ => 21,
    }
}

/// A saved security word.
pub fn security(text: &str) -> Result<Security, String> {
    match text.trim().to_ascii_lowercase().as_str() {
        "" | "explicit" => Ok(Security::Explicit),
        "implicit" => Ok(Security::Implicit),
        "none" => Ok(Security::None),
        _ => Err(format!("\u{201c}{text}\u{201d} isn't an FTP security (explicit, implicit or none)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    fn plan_for(settings: &Settings) -> Result<FtpPlan, String> {
        plan(&[], &Target { id: Some("f1"), name: "Files", settings })
    }

    #[test]
    fn explicit_tls_and_anonymous_by_default() {
        let settings = Settings { host: Some("ftp.example".into()), ..Settings::default() };
        let plan = plan_for(&settings).unwrap();
        assert_eq!((plan.port, plan.security, plan.user.as_str()), (21, Security::Explicit, "anonymous"));
        assert_eq!(plan.secret, "connection:f1");
    }

    #[test]
    fn implicit_tls_moves_the_port() {
        let settings = Settings {
            host: Some("h".into()),
            user: Some("me".into()),
            ftp_security: Some("implicit".into()),
            ..Settings::default()
        };
        let plan = plan_for(&settings).unwrap();
        assert_eq!((plan.port, plan.user.as_str()), (990, "me"));
        let own_port = Settings { port: Some(2121), ftp_security: Some("none".into()), ..settings };
        assert_eq!(plan_for(&own_port).map(|p| (p.port, p.security)), Ok((2121, Security::None)));
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(plan_for(&Settings::default()).unwrap_err().contains("no host"));
        assert!(security("tls13").unwrap_err().contains("FTP security"));
    }
}
