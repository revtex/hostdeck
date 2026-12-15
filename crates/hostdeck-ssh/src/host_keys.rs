//! What the `russh` handler (`handler.rs`) does for one server: checking its host key against
//! the known-hosts file (asking about a host seen for the first time, refusing a changed key),
//! showing its banner, and passing on the channels it opens to us (X11, agent, remote forwards).

use std::path::Path;

use hostdeck_core::naming;
use hostdeck_session::{Answer, Event, Events, Question};
use russh::ChannelOpenFailure;
use russh::client::ChannelOpenHandle;
use russh::keys::{self, HashAlg, PublicKey, PublicKeyOrCertificate};
use tokio::sync::mpsc::UnboundedSender;

use crate::error::Failure;
use crate::incoming::Incoming;

/// The `russh` handler for one server.
pub struct HostCheck {
    pub host: String,
    pub port: u16,
    pub events: Events,
    /// Where channels the server opens go.
    pub incoming: UnboundedSender<Incoming>,
}

impl HostCheck {
    /// The server's key, which may be a certificate.
    pub async fn check_key(&self, key: &PublicKeyOrCertificate) -> Result<bool, Failure> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Err("the server offers a host certificate, which Hostdeck can't check yet".into());
        };
        self.check(key).await
    }

    /// Shows the server's login banner in the terminal.
    pub fn banner(&self, banner: &str) {
        self.events.send(Event::Output(banner.replace('\n', "\r\n").into_bytes()));
    }

    /// Accepts a channel the server opened and hands it on, or refuses it when nobody listens.
    pub async fn pass(&self, item: Incoming, reply: ChannelOpenHandle) -> Result<(), Failure> {
        if self.incoming.is_closed() {
            reply.reject(ChannelOpenFailure::AdministrativelyProhibited).await;
        } else {
            reply.accept().await;
            let _ = self.incoming.send(item);
        }
        Ok(())
    }

    async fn check(&self, key: &PublicKey) -> Result<bool, Failure> {
        let path = naming::known_hosts();
        match keys::check_known_hosts_path(&self.host, self.port, key, &path) {
            Ok(true) => Ok(true),
            Err(keys::Error::KeyChanged { line }) => Err(changed(&self.host, line, &path)),
            _ => self.ask(key, &path).await,
        }
    }

    async fn ask(&self, key: &PublicKey, path: &Path) -> Result<bool, Failure> {
        let question = Question::UnknownHost {
            host: self.host.clone(),
            port: self.port,
            algorithm: key.algorithm().to_string(),
            fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        };
        let Answer::Trust { save } = self.events.ask(question).await else {
            return Err(Failure(format!("{} wasn't trusted, so Hostdeck didn't connect", self.host)));
        };
        if save && let Err(e) = keys::known_hosts::learn_known_hosts_path(&self.host, self.port, key, path) {
            self.events.status(format!("Couldn't add the host key to {}: {e}", path.display()));
        }
        Ok(true)
    }
}

fn changed(host: &str, line: usize, path: &Path) -> Failure {
    Failure(format!(
        "THE HOST KEY FOR {host} HAS CHANGED. Someone may be intercepting the connection, or the server \
         was reinstalled. Hostdeck won't connect. If the change is expected, remove line {line} of {} \
         and connect again.",
        path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_key_names_the_line_to_remove() {
        let message = changed("web", 7, Path::new("/k/known_hosts")).0;
        assert!(message.contains("HAS CHANGED") && message.contains("line 7 of /k/known_hosts"));
    }
}
