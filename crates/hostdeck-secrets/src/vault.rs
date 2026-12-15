//! The vault: saved passwords in one file encrypted with age in passphrase (scrypt) mode. The
//! whole file is read once when unlocked and written again (atomically, mode 0600) after every
//! change, so it is never left half written.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use age::secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::Item;

/// An unlocked vault.
pub struct Vault {
    path: PathBuf,
    passphrase: SecretString,
    entries: BTreeMap<String, Entry>,
}

/// What is kept for each key.
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    label: String,
    value: String,
}

/// The file's text once decrypted.
#[derive(Default, Serialize, Deserialize)]
struct Contents {
    #[serde(default)]
    entries: BTreeMap<String, Entry>,
}

impl Vault {
    /// Makes a new, empty vault at `path` locked with `passphrase`. An existing file is kept.
    pub fn create(path: &Path, passphrase: &str) -> Result<Vault, String> {
        if path.exists() {
            return Err("There is already a vault; unlock it with its master password.".into());
        }
        let vault =
            Vault { path: path.to_path_buf(), passphrase: passphrase.into(), entries: BTreeMap::new() };
        vault.save()?;
        Ok(vault)
    }

    /// Opens the vault at `path` with `passphrase`.
    pub fn unlock(path: &Path, passphrase: &str) -> Result<Vault, String> {
        let sealed = fs::read(path).map_err(|e| format!("Couldn\u{2019}t read the vault: {e}"))?;
        let identity = age::scrypt::Identity::new(passphrase.into());
        let text = age::decrypt(&identity, &sealed).map_err(|e| unlock_error(&e))?;
        let contents: Contents = std::str::from_utf8(&text)
            .ok()
            .and_then(|t| toml::from_str(t).ok())
            .ok_or("The vault opened, but what is in it can\u{2019}t be read.")?;
        Ok(Vault { path: path.to_path_buf(), passphrase: passphrase.into(), entries: contents.entries })
    }

    /// The secret saved under `key`.
    pub fn get(&self, key: &str) -> Option<String> {
        self.entries.get(key).map(|e| e.value.clone())
    }

    /// Every saved secret.
    pub fn items(&self) -> Vec<Item> {
        let item = |(key, e): (&String, &Entry)| Item {
            key: key.clone(),
            label: e.label.clone(),
            value: e.value.clone(),
        };
        self.entries.iter().map(item).collect()
    }

    /// Saves `items`, replacing what was under their keys.
    pub fn set(&mut self, items: Vec<Item>) -> Result<(), String> {
        let before = self.entries.clone();
        for item in items {
            self.entries.insert(item.key, Entry { label: item.label, value: item.value });
        }
        self.save().inspect_err(|_| self.entries = before)
    }

    /// Removes what is saved under `keys`; a key with nothing saved is fine.
    pub fn forget(&mut self, keys: &[String]) -> Result<(), String> {
        let before = self.entries.clone();
        keys.iter().for_each(|key| _ = self.entries.remove(key));
        self.save().inspect_err(|_| self.entries = before)
    }

    /// Locks the vault with `passphrase` from now on.
    pub fn change_passphrase(&mut self, passphrase: &str) -> Result<(), String> {
        let before = std::mem::replace(&mut self.passphrase, passphrase.into());
        self.save().inspect_err(|_| self.passphrase = before)
    }

    fn save(&self) -> Result<(), String> {
        let text = toml::to_string(&Contents { entries: self.entries.clone() }).map_err(|e| e.to_string())?;
        let sealed =
            age::encrypt(&recipient(&self.passphrase), text.as_bytes()).map_err(|e| e.to_string())?;
        write_private(&self.path, &sealed).map_err(|e| format!("Couldn\u{2019}t save the vault: {e}"))
    }
}

/// age picks the scrypt work factor that takes about a second here; unit tests use a weak one
/// so they run quickly.
fn recipient(passphrase: &SecretString) -> age::scrypt::Recipient {
    let mut recipient = age::scrypt::Recipient::new(passphrase.clone());
    if cfg!(test) {
        recipient.set_work_factor(TEST_WORK_FACTOR);
    }
    recipient
}

const TEST_WORK_FACTOR: u8 = 10;

fn unlock_error(e: &age::DecryptError) -> String {
    match e {
        age::DecryptError::DecryptionFailed | age::DecryptError::NoMatchingKeys => {
            "That isn\u{2019}t the vault\u{2019}s master password.".into()
        }
        other => format!("The vault can\u{2019}t be opened: {other}"),
    }
}

/// Writes `bytes` to `path` readable only by the user: a new file beside it, then a rename.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("age.part");
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn item(key: &str, value: &str) -> Item {
        Item { key: key.into(), label: format!("label of {key}"), value: value.into() }
    }

    #[test]
    fn a_vault_keeps_secrets_behind_its_passphrase() {
        let dir = std::env::temp_dir().join(format!("hostdeck-vault-test-{}", std::process::id()));
        let path = dir.join("vault.age");
        let mut vault = Vault::create(&path, "correct horse").unwrap();
        assert!(Vault::create(&path, "other").is_err());
        vault.set(vec![item("connection:1", "s3cret"), item("key:/k", "phrase")]).unwrap();
        vault.forget(&["key:/k".into(), "missing".into()]).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!fs::read(&path).unwrap().windows(6).any(|w| w == b"s3cret"));
        assert!(Vault::unlock(&path, "wrong").err().unwrap().contains("isn\u{2019}t the vault"));
        let mut opened = Vault::unlock(&path, "correct horse").unwrap();
        assert_eq!(opened.get("connection:1").as_deref(), Some("s3cret"));
        assert_eq!(opened.items().len(), 1);
        opened.change_passphrase("battery staple").unwrap();
        assert!(Vault::unlock(&path, "correct horse").is_err());
        assert_eq!(Vault::unlock(&path, "battery staple").unwrap().get("key:/k"), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
