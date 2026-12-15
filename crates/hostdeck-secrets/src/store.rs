//! Where secrets go: the keyring or the vault, as the user chose. The vault starts locked and
//! is unlocked with its master password once per run; its work (scrypt takes about a second)
//! runs on tokio's blocking threads.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use hostdeck_core::app_settings::PasswordStore;
use hostdeck_core::naming;
use tokio::sync::OnceCell;

use crate::Item;
use crate::keyring::Secrets;
use crate::vault::Vault;

/// Whether the vault can be used now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultStatus {
    /// There is no vault file yet: it needs a master password.
    Missing,
    Locked,
    Open,
}

/// The keyring and the vault, and which of them saved secrets go to.
pub struct Store {
    keyring: OnceCell<Secrets>,
    vault: Arc<Mutex<Option<Vault>>>,
    path: PathBuf,
    choice: Mutex<PasswordStore>,
}

impl Store {
    pub fn new(choice: PasswordStore) -> Store {
        Store::at(naming::vault_file(), choice)
    }

    fn at(path: PathBuf, choice: PasswordStore) -> Store {
        Store { keyring: OnceCell::new(), vault: Arc::default(), path, choice: Mutex::new(choice) }
    }

    pub fn choice(&self) -> PasswordStore {
        *lock(&self.choice)
    }

    pub fn set_choice(&self, choice: PasswordStore) {
        *lock(&self.choice) = choice;
    }

    pub fn vault_status(&self) -> VaultStatus {
        match (lock(&self.vault).is_some(), self.path.exists()) {
            (true, _) => VaultStatus::Open,
            (false, true) => VaultStatus::Locked,
            (false, false) => VaultStatus::Missing,
        }
    }

    /// The secret saved under `key`, if any.
    pub async fn get(&self, key: &str) -> Option<String> {
        match self.choice() {
            PasswordStore::Keyring => self.keyring().await.get(key).await,
            PasswordStore::Vault => lock(&self.vault).as_ref()?.get(key),
        }
    }

    /// Saves `item`, replacing what was under its key.
    pub async fn set(&self, item: Item) -> Result<(), String> {
        match self.choice() {
            PasswordStore::Keyring => self.keyring().await.set(&item).await,
            PasswordStore::Vault => self.in_vault(move |vault| vault.set(vec![item])).await,
        }
    }

    /// Removes what is saved under `keys`.
    pub async fn forget(&self, keys: Vec<String>) -> Result<(), String> {
        match self.choice() {
            PasswordStore::Keyring => forget_in_keyring(self.keyring().await, &keys).await,
            PasswordStore::Vault => self.in_vault(move |vault| vault.forget(&keys)).await,
        }
    }

    /// Why secrets can't be saved now, if they can't.
    pub async fn problem(&self) -> Option<String> {
        match (self.choice(), self.vault_status()) {
            (PasswordStore::Keyring, _) => self.keyring().await.problem().map(str::to_string),
            (PasswordStore::Vault, VaultStatus::Open) => None,
            (PasswordStore::Vault, VaultStatus::Locked) => {
                Some("The vault is locked, so passwords won\u{2019}t be saved.".into())
            }
            (PasswordStore::Vault, VaultStatus::Missing) => {
                Some("The vault has no master password yet (Preferences \u{2192} Passwords).".into())
            }
        }
    }

    /// Makes a new vault locked with `passphrase`, and leaves it open.
    pub async fn create_vault(&self, passphrase: String) -> Result<(), String> {
        let path = self.path.clone();
        self.blocking(move |slot| Vault::create(&path, &passphrase).map(|vault| _ = slot.insert(vault))).await
    }

    /// Opens the vault with `passphrase`.
    pub async fn unlock_vault(&self, passphrase: String) -> Result<(), String> {
        let path = self.path.clone();
        self.blocking(move |slot| Vault::unlock(&path, &passphrase).map(|vault| _ = slot.insert(vault))).await
    }

    /// Forgets the open vault's contents and master password until it is unlocked again.
    pub fn lock_vault(&self) {
        *lock(&self.vault) = None;
    }

    /// Locks the open vault with `passphrase` from now on.
    pub async fn change_master(&self, passphrase: String) -> Result<(), String> {
        self.in_vault(move |vault| vault.change_passphrase(&passphrase)).await
    }

    /// Moves every saved secret into `to` (the vault must be open) and saves new ones there from
    /// now on; how many moved.
    pub async fn move_to(&self, to: PasswordStore) -> Result<usize, String> {
        let moved = match to {
            PasswordStore::Vault => self.keyring_to_vault().await?,
            PasswordStore::Keyring => self.vault_to_keyring().await?,
        };
        self.set_choice(to);
        Ok(moved)
    }

    async fn keyring_to_vault(&self) -> Result<usize, String> {
        let items = self.keyring().await.items().await?;
        let keys: Vec<String> = items.iter().map(|i| i.key.clone()).collect();
        self.in_vault(move |vault| vault.set(items)).await?;
        forget_in_keyring(self.keyring().await, &keys).await?;
        Ok(keys.len())
    }

    async fn vault_to_keyring(&self) -> Result<usize, String> {
        let items = self.in_vault(|vault| Ok(vault.items())).await?;
        let keyring = self.keyring().await;
        for item in &items {
            keyring.set(item).await?;
        }
        let keys: Vec<String> = items.into_iter().map(|i| i.key).collect();
        let count = keys.len();
        self.in_vault(move |vault| vault.forget(&keys)).await?;
        Ok(count)
    }

    async fn keyring(&self) -> &Secrets {
        self.keyring.get_or_init(Secrets::open).await
    }

    /// Runs `job` on the open vault, or says why it can't.
    async fn in_vault<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Vault) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let status = self.vault_status();
        self.blocking(move |slot| match slot.as_mut() {
            Some(vault) => job(vault),
            None if status == VaultStatus::Missing => Err("There is no vault yet.".into()),
            None => Err("The vault is locked.".into()),
        })
        .await
    }

    /// Runs `job` with the vault's slot on a blocking thread.
    async fn blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Option<Vault>) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let vault = self.vault.clone();
        let task = tokio::task::spawn_blocking(move || job(&mut lock(&vault)));
        task.await.unwrap_or_else(|e| Err(e.to_string()))
    }
}

async fn forget_in_keyring(keyring: &Secrets, keys: &[String]) -> Result<(), String> {
    for key in keys {
        keyring.forget(key).await?;
    }
    Ok(())
}

/// The value behind `mutex`, even if a thread panicked holding it: every change to it is whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, value: &str) -> Item {
        Item { key: key.into(), label: "label".into(), value: value.into() }
    }

    #[test]
    fn the_vault_is_used_only_when_chosen_and_open() {
        let dir = std::env::temp_dir().join(format!("hostdeck-store-test-{}", std::process::id()));
        let store = Store::at(dir.join("vault.age"), PasswordStore::Vault);
        let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            assert_eq!(store.vault_status(), VaultStatus::Missing);
            assert!(store.problem().await.unwrap().contains("no master password"));
            assert!(store.set(item("k", "v")).await.is_err());
            store.create_vault("master".into()).await.unwrap();
            store.set(item("k", "v")).await.unwrap();
            assert_eq!(store.get("k").await.as_deref(), Some("v"));
            store.lock_vault();
            assert_eq!((store.vault_status(), store.get("k").await), (VaultStatus::Locked, None));
            assert!(store.unlock_vault("wrong".into()).await.is_err());
            store.unlock_vault("master".into()).await.unwrap();
            store.forget(vec!["k".into()]).await.unwrap();
            assert_eq!(store.get("k").await, None);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
