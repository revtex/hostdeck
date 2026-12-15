//! The live connection behind a terminal, shared with the file browser so it works over the
//! same login. Empty until the session connects, and again once it ends.

use std::sync::{Arc, Mutex};

use crate::chain::Connection;
use crate::error::Failure;
use crate::files::{self, Files};

#[derive(Clone, Default)]
pub struct Link(Arc<Mutex<Option<Arc<Connection>>>>);

impl Link {
    pub(crate) fn set(&self, connection: Option<Arc<Connection>>) {
        if let Ok(mut current) = self.0.lock() {
            *current = connection;
        }
    }

    fn get(&self) -> Option<Arc<Connection>> {
        self.0.lock().ok()?.clone()
    }

    pub fn is_connected(&self) -> bool {
        self.get().is_some()
    }

    /// Opens an SFTP session on the connection.
    pub async fn files(&self) -> Result<Files, Failure> {
        let connection = self.get().ok_or("The SSH session isn't connected")?;
        files::open(connection).await
    }
}
