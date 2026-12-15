//! Work off the window's thread: the tokio runtime SSH sessions run on, and the keyring. Results
//! come back to the window's thread by awaiting these methods in `glib` futures.

use std::sync::Arc;

use hostdeck_secrets::Secrets;
use tokio::sync::OnceCell;

/// Worker threads for network work; sessions are mostly idle, so a few is plenty.
const WORKERS: usize = 2;

pub struct Background {
    runtime: tokio::runtime::Runtime,
    /// Opened the first time a secret is needed.
    secrets: Arc<OnceCell<Secrets>>,
}

impl Background {
    pub fn new() -> std::io::Result<Background> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .thread_name("hostdeck-io")
            .enable_all()
            .build()?;
        Ok(Background { runtime, secrets: Arc::default() })
    }

    pub fn handle(&self) -> &tokio::runtime::Handle {
        self.runtime.handle()
    }

    /// Runs `job` on the network threads; `None` if it panicked.
    pub async fn run<T: Send + 'static>(&self, job: impl Future<Output = T> + Send + 'static) -> Option<T> {
        self.runtime.spawn(job).await.ok()
    }

    /// The secret saved under `key`, if any.
    pub async fn secret(&self, key: String) -> Option<String> {
        let secrets = self.secrets.clone();
        let job = self.runtime.spawn(async move { keyring(&secrets).await.get(&key).await });
        job.await.ok().flatten()
    }

    pub async fn save_secret(&self, key: String, label: String, value: String) -> Result<(), String> {
        let secrets = self.secrets.clone();
        let job = self.runtime.spawn(async move { keyring(&secrets).await.set(&key, &label, &value).await });
        job.await.unwrap_or_else(|e| Err(e.to_string()))
    }

    pub async fn forget_secret(&self, key: String) -> Result<(), String> {
        let secrets = self.secrets.clone();
        let job = self.runtime.spawn(async move { keyring(&secrets).await.forget(&key).await });
        job.await.unwrap_or_else(|e| Err(e.to_string()))
    }

    /// Why passwords can't be saved, if they can't.
    pub async fn keyring_problem(&self) -> Option<String> {
        let secrets = self.secrets.clone();
        let job = self.runtime.spawn(async move { keyring(&secrets).await.problem().map(str::to_string) });
        job.await.unwrap_or_else(|e| Some(e.to_string()))
    }
}

async fn keyring(cell: &OnceCell<Secrets>) -> &Secrets {
    cell.get_or_init(Secrets::open).await
}
