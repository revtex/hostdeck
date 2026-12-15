//! The server's TLS certificate. One a trusted authority vouches for (for this host name) is
//! accepted as it is. Any other must match the one the user trusted before, in the known RDP
//! hosts file; a new one is shown to the user, and a changed one is refused. The handshake
//! itself can't wait for the user, so it only notes the certificate; the decision comes right
//! after, before any password is sent.

use std::path::Path;
use std::sync::{Arc, Mutex};

use hostdeck_core::naming;
use hostdeck_core::rdp_hosts::{self, Check};
use hostdeck_session::{Answer, Events, Question};
use ironrdp_tls::{CertificateValidationCallback, TlsStream};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// The certificates no authority vouched for, during one login: the fingerprint noted in
/// the last handshake, and the one the user accepted, which later tries of the login accept
/// without asking again (it may have been trusted for this connection only).
#[derive(Clone, Default)]
pub struct Unvouched {
    noted: Arc<Mutex<Option<String>>>,
    accepted: Arc<Mutex<Option<String>>>,
}

impl Unvouched {
    /// The handshake's fallback for a certificate that fails the usual checks: notes it and
    /// lets the handshake finish.
    pub fn callback(&self) -> CertificateValidationCallback {
        let noted = self.noted.clone();
        Arc::new(move |certificate: &[u8], _: &str, _: &str| {
            put(&noted, Some(rdp_hosts::fingerprint(&Sha256::digest(certificate))));
            true
        })
    }

    /// Forgets the last handshake's certificate, before the next handshake.
    pub fn forget(&self) {
        put(&self.noted, None);
    }
}

fn get(slot: &Mutex<Option<String>>) -> Option<String> {
    slot.lock().ok().and_then(|value| value.clone())
}

fn put(slot: &Mutex<Option<String>>, value: Option<String>) {
    if let Ok(mut slot) = slot.lock() {
        *slot = value;
    }
}

/// The fingerprint of the certificate the server presented.
pub fn presented<S>(tls: &TlsStream<S>) -> Option<String> {
    let certificate = tls.get_ref().1.peer_certificates()?.first()?;
    Some(rdp_hosts::fingerprint(&Sha256::digest(certificate)))
}

/// Whether to go on with the server at `address`.
pub async fn check(unvouched: &Unvouched, (address, events): ((&str, u16), &Events)) -> Result<(), String> {
    let Some(fingerprint) = get(&unvouched.noted) else { return Ok(()) };
    if get(&unvouched.accepted).as_ref() == Some(&fingerprint) {
        return Ok(());
    }
    let path = naming::known_rdp_hosts();
    let known = tokio::fs::read_to_string(&path).await.unwrap_or_default();
    match rdp_hosts::check(&known, address, &fingerprint) {
        Check::Trusted => Ok(()),
        Check::Changed { line } => Err(changed(address.0, (line, &path))),
        Check::Unknown => {
            ask((address, &fingerprint), (events, &path)).await?;
            put(&unvouched.accepted, Some(fingerprint));
            Ok(())
        }
    }
}

async fn ask(
    (address, fingerprint): ((&str, u16), &str),
    (events, path): (&Events, &Path),
) -> Result<(), String> {
    let (host, port) = address;
    let question = Question::UnknownHost {
        host: host.to_string(),
        port,
        algorithm: "TLS certificate".into(),
        fingerprint: format!("SHA256 {fingerprint}"),
    };
    let Answer::Trust { save } = events.ask(question).await else {
        return Err(format!("{host} wasn't trusted, so Hostdeck didn't connect"));
    };
    if save && let Err(e) = remember(path, &rdp_hosts::entry(address, fingerprint)).await {
        events.status(format!("Couldn't add the certificate to {}: {e}", path.display()));
    }
    Ok(())
}

async fn remember(path: &Path, entry: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    let mut file = tokio::fs::OpenOptions::new().create(true).append(true).open(path).await?;
    file.write_all(entry.as_bytes()).await
}

fn changed(host: &str, (line, path): (usize, &Path)) -> String {
    format!(
        "THE CERTIFICATE OF {host} HAS CHANGED. Someone may be intercepting the connection, or the \
         server made itself a new one. Hostdeck won't connect. If the change is expected, remove \
         line {line} of {} and connect again.",
        path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_callback_notes_and_accepts() {
        let unvouched = Unvouched::default();
        assert_eq!(get(&unvouched.noted), None);
        assert!((unvouched.callback())(b"abc", "win", "UnknownIssuer"));
        let noted = get(&unvouched.noted).unwrap();
        assert!(noted.starts_with("BA:78:16:BF:8F:01:CF:EA") && noted.ends_with("F2:00:15:AD"));
        unvouched.forget();
        assert_eq!(get(&unvouched.noted), None);
    }

    #[tokio::test]
    async fn an_accepted_certificate_is_not_asked_about_again() {
        let (_session, remote) = hostdeck_session::pair();
        let unvouched = Unvouched::default();
        (unvouched.callback())(b"abc", "win", "UnknownIssuer");
        put(&unvouched.accepted, get(&unvouched.noted));
        assert_eq!(check(&unvouched, (("win", 3389), &remote.events)).await, Ok(()));
    }

    #[test]
    fn a_changed_certificate_says_where_the_old_one_is() {
        let message = changed("win", (4, Path::new("/c/known_rdp_hosts")));
        assert!(message.contains("HAS CHANGED") && message.contains("line 4 of /c/known_rdp_hosts"));
    }
}
