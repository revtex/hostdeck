//! Secrets in the system keyring (Secret Service: GNOME Keyring, KWallet, KeePassXC). Test runs
//! use a keyring file in the test folder instead, so nothing of the user's is touched.

use hostdeck_core::naming;
use oo7::{Keyring, Secret};

use crate::Item;

/// The attribute that marks Hostdeck's entries and the one that names each.
const APP_ATTRIBUTE: &str = "application";
const KEY_ATTRIBUTE: &str = "hostdeck-secret";

/// The keyring, or why there is none.
pub(crate) struct Secrets {
    keyring: Result<Keyring, String>,
}

impl Secrets {
    /// Opens the keyring. Never fails: a missing keyring is reported by [`Secrets::problem`].
    pub async fn open() -> Secrets {
        let keyring = match naming::test_dir() {
            Some(dir) => test_keyring(&dir).await,
            None => Keyring::new().await,
        };
        Secrets {
            keyring: keyring
                .map_err(|e| format!("The keyring can't be used ({e}), so passwords won't be saved.")),
        }
    }

    /// Why secrets can't be kept, if they can't.
    pub fn problem(&self) -> Option<&str> {
        self.keyring.as_ref().err().map(String::as_str)
    }

    /// The secret saved under `key`, if any.
    pub async fn get(&self, key: &str) -> Option<String> {
        let keyring = self.keyring.as_ref().ok()?;
        let items = keyring.search_items(&attributes(key)).await.ok()?;
        let item = items.first()?;
        if item.is_locked().await.unwrap_or(false) {
            item.unlock().await.ok()?;
        }
        let secret = item.secret().await.ok()?;
        secret.as_str().map(str::to_string)
    }

    /// Saves `item`, replacing what was under its key. Its label is what keyring managers show.
    pub async fn set(&self, item: &Item) -> Result<(), String> {
        let keyring = self.keyring.as_ref().map_err(Clone::clone)?;
        keyring
            .create_item(&item.label, &attributes(&item.key), Secret::text(&item.value), true)
            .await
            .map_err(|e| e.to_string())
    }

    /// Every secret Hostdeck saved here; none without a keyring.
    pub async fn items(&self) -> Result<Vec<Item>, String> {
        let Ok(keyring) = self.keyring.as_ref() else { return Ok(Vec::new()) };
        let found =
            keyring.search_items(&[(APP_ATTRIBUTE, naming::app_id())]).await.map_err(|e| e.to_string())?;
        let mut items = Vec::new();
        for item in found {
            items.extend(read_item(&item).await);
        }
        Ok(items)
    }

    /// Removes the secret saved under `key`; nothing saved is fine.
    pub async fn forget(&self, key: &str) -> Result<(), String> {
        let keyring = self.keyring.as_ref().map_err(Clone::clone)?;
        keyring.delete(&attributes(key)).await.map_err(|e| e.to_string())
    }
}

async fn read_item(item: &oo7::Item) -> Option<Item> {
    if item.is_locked().await.unwrap_or(false) {
        item.unlock().await.ok()?;
    }
    let key = item.attributes().await.ok()?.remove(KEY_ATTRIBUTE)?;
    let value = item.secret().await.ok()?.as_str()?.to_string();
    Some(Item { key, label: item.label().await.ok()?, value })
}

fn attributes(key: &str) -> [(&'static str, &str); 2] {
    [(APP_ATTRIBUTE, naming::app_id()), (KEY_ATTRIBUTE, key)]
}

/// A keyring file in the test folder, locked with a fixed test secret: test runs never touch
/// the user's keyring.
async fn test_keyring(dir: &std::path::Path) -> oo7::Result<Keyring> {
    let path = dir.join("keyring").join("test.keyring");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| oo7::Error::File(Box::new(e.into())))?;
    }
    Keyring::sandboxed_with_path(&path, Secret::blob(b"hostdeck test keyring, not secret")).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, value: &str) -> Item {
        Item { key: key.into(), label: "label".into(), value: value.into() }
    }

    #[test]
    fn entries_are_marked_as_ours() {
        let [(app, id), (name, key)] = attributes("connection:1");
        assert_eq!((app, name, key), (APP_ATTRIBUTE, KEY_ATTRIBUTE, "connection:1"));
        assert!(id.starts_with(naming::APP_ID));
    }

    #[test]
    fn a_missing_keyring_is_a_problem_not_a_failure() {
        let secrets = Secrets { keyring: Err("no keyring".into()) };
        assert_eq!(secrets.problem(), Some("no keyring"));
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        assert_eq!(runtime.block_on(secrets.get("k")), None);
        assert!(runtime.block_on(secrets.set(&item("k", "v"))).is_err());
        assert_eq!(runtime.block_on(secrets.items()), Ok(Vec::new()));
    }

    #[test]
    fn secrets_are_saved_and_forgotten() {
        let dir = std::env::temp_dir().join(format!("hostdeck-secrets-test-{}", std::process::id()));
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let secrets = Secrets { keyring: test_keyring(&dir).await.map_err(|e| e.to_string()) };
            secrets.set(&item("key:/k", "first")).await.unwrap();
            secrets.set(&item("key:/k", "second")).await.unwrap();
            assert_eq!(secrets.get("key:/k").await.as_deref(), Some("second"));
            assert_eq!(secrets.items().await.unwrap(), vec![item("key:/k", "second")]);
            secrets.forget("key:/k").await.unwrap();
            assert_eq!(secrets.get("key:/k").await, None);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
