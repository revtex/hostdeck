//! The port a connection's dialog fills in, and what is saved of it: the filled-in port stays
//! unsaved, so the connection keeps following its folder and its protocol.

use crate::ftp_plan;
use crate::model::{Protocol, Settings};

/// The port a connection uses when it sets none: the one in `settings` (its folders', merged,
/// with its own FTP encryption), or the usual one for `protocol`.
pub fn usual(protocol: Protocol, settings: &Settings) -> Option<u16> {
    let by_protocol = match protocol {
        Protocol::Ftp => Some(ftp_plan::default_port(settings.ftp_security.as_deref())),
        _ => protocol.default_port(),
    };
    // A protocol without ports has none, whatever the folder says.
    by_protocol.map(|port| settings.port.unwrap_or(port))
}

/// What to save for `typed` when the dialog filled in `usual`: nothing if it was left alone,
/// unless the connection already had that port saved as its own (`before`).
pub fn to_save(typed: Option<u16>, usual: Option<u16>, before: Option<u16>) -> Option<u16> {
    typed.filter(|_| typed != usual || typed == before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_port_comes_before_the_protocols() {
        let none = Settings::default();
        let folder = Settings { port: Some(2222), ..Settings::default() };
        assert_eq!(usual(Protocol::Ssh, &none), Some(22));
        assert_eq!(usual(Protocol::Rdp, &none), Some(3389));
        assert_eq!(usual(Protocol::Ssh, &folder), Some(2222));
        assert_eq!(usual(Protocol::Local, &folder), None);
    }

    #[test]
    fn implicit_tls_changes_the_ftp_port() {
        let implicit = Settings { ftp_security: Some("implicit".into()), ..Settings::default() };
        assert_eq!(usual(Protocol::Ftp, &Settings::default()), Some(21));
        assert_eq!(usual(Protocol::Ftp, &implicit), Some(990));
        assert_eq!(usual(Protocol::Ssh, &implicit), Some(22));
    }

    #[test]
    fn only_a_port_of_its_own_is_saved() {
        assert_eq!(to_save(Some(22), Some(22), None), None);
        assert_eq!(to_save(Some(2200), Some(22), None), Some(2200));
        assert_eq!(to_save(Some(22), Some(22), Some(22)), Some(22));
        assert_eq!(to_save(Some(22), Some(2222), None), Some(22));
        assert_eq!(to_save(None, Some(22), Some(22)), None);
    }
}
