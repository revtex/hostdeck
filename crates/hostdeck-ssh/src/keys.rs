//! Private key files: finding them, and unlocking them with a passphrase from the keyring or
//! the user.

use hostdeck_core::{naming, ssh_plan};
use hostdeck_session::{Answer, Event, Events, Question};
use russh::keys::{self, Certificate, PrivateKey};

/// Keys OpenSSH tries when none is set, in its order.
pub const DEFAULT_KEYS: [&str; 3] = ["id_ed25519", "id_ecdsa", "id_rsa"];
/// Wrong passphrases allowed before the key is skipped.
const PASSPHRASE_TRIES: usize = 3;

/// The default key files that exist.
pub fn default_keys() -> Vec<String> {
    let folder = naming::home().join(".ssh");
    let files = DEFAULT_KEYS.iter().map(|name| folder.join(name));
    files.filter(|path| path.is_file()).map(|path| path.display().to_string()).collect()
}

/// The OpenSSH certificate beside a key (`KEY-cert.pub`), if there is one.
pub fn certificate(path: &str) -> Option<Certificate> {
    keys::load_openssh_certificate(format!("{}-cert.pub", naming::expand_home(path).display())).ok()
}

/// Loads a private key (OpenSSH, PEM or PuTTY's format), asking for its passphrase if it has one. `None` when it can't be
/// read or the user gives up; the reason is shown as a status line.
pub async fn load(path: &str, events: &Events) -> Option<PrivateKey> {
    let full = naming::expand_home(path);
    match keys::load_secret_key(&full, None) {
        Ok(key) => Some(key),
        Err(keys::Error::KeyIsEncrypted) => unlock(&full.display().to_string(), events).await,
        // russh reports a PuTTY key's missing passphrase as a format error.
        Err(_) if crate::key_files::is_locked_putty(&full) => {
            unlock(&full.display().to_string(), events).await
        }
        Err(e) => {
            events.status(format!("Skipping key {path}: {e}"));
            None
        }
    }
}

async fn unlock(path: &str, events: &Events) -> Option<PrivateKey> {
    let key = ssh_plan::passphrase_secret(path);
    for attempt in 0..PASSPHRASE_TRIES {
        let question = Question::Passphrase { path: path.to_string(), key: key.clone(), retry: attempt > 0 };
        let Answer::Secret { value, save } = events.ask(question).await else { return None };
        if let Ok(unlocked) = keys::load_secret_key(path, Some(&value)) {
            if save {
                let label = format!("Hostdeck: passphrase for {path}");
                events.send(Event::SaveSecret { key, label, secret: value });
            }
            return Some(unlocked);
        }
    }
    events.status(format!("Skipping key {path}: wrong passphrase"));
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_files_are_skipped() {
        assert!(certificate("/nonexistent/key").is_none());
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let (_session, remote) = hostdeck_session::pair();
        assert!(runtime.block_on(load("/nonexistent/key", &remote.events)).is_none());
    }
}
