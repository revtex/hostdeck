//! Work off the window's thread: the tokio runtime SSH sessions run on, and saved passwords. Results
//! come back to the window's thread by awaiting these methods in `glib` futures.

use std::sync::Arc;

use hostdeck_core::app_settings::PasswordStore;
use hostdeck_secrets::{Item, Store};

/// Worker threads for network work; sessions are mostly idle, so a few is plenty.
const WORKERS: usize = 2;

pub struct Background {
    runtime: tokio::runtime::Runtime,
    /// The keyring is opened the first time a secret is needed; the vault when unlocked.
    passwords: Arc<Store>,
}

impl Background {
    pub fn new() -> std::io::Result<Background> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .thread_name("hostdeck-io")
            .enable_all()
            .build()?;
        Ok(Background { runtime, passwords: Arc::new(Store::new(PasswordStore::default())) })
    }

    pub fn handle(&self) -> &tokio::runtime::Handle {
        self.runtime.handle()
    }

    /// Runs `job` on the network threads; `None` if it panicked.
    pub async fn run<T: Send + 'static>(&self, job: impl Future<Output = T> + Send + 'static) -> Option<T> {
        self.runtime.spawn(job).await.ok()
    }

    /// Where saved passwords are kept, and the vault.
    pub fn passwords(&self) -> Arc<Store> {
        self.passwords.clone()
    }

    /// The secret saved under `key`, if any.
    pub async fn secret(&self, key: String) -> Option<String> {
        let store = self.passwords.clone();
        self.runtime.spawn(async move { store.get(&key).await }).await.ok().flatten()
    }

    pub async fn save_secret(&self, item: Item) -> Result<(), String> {
        let store = self.passwords.clone();
        let job = self.runtime.spawn(async move { store.set(item).await });
        job.await.unwrap_or_else(|e| Err(e.to_string()))
    }

    pub async fn forget_secrets(&self, keys: Vec<String>) -> Result<(), String> {
        let store = self.passwords.clone();
        let job = self.runtime.spawn(async move { store.forget(keys).await });
        job.await.unwrap_or_else(|e| Err(e.to_string()))
    }

    /// Why passwords can't be saved now, if they can't.
    pub async fn password_problem(&self) -> Option<String> {
        let store = self.passwords.clone();
        self.runtime.spawn(async move { store.problem().await }).await.unwrap_or_else(|e| Some(e.to_string()))
    }
}
