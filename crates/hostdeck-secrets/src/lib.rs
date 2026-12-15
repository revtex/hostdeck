//! Hostdeck secrets: saved passwords and passphrases, kept where the user chose: the system
//! keyring (Secret Service) or Hostdeck's vault, a file encrypted with a master password. Test
//! runs keep both in the test folder. Without a keyring, or with the vault locked, secrets
//! simply aren't kept.

mod keyring;
mod store;
mod vault;

pub use store::{Store, VaultStatus};

/// A saved secret: the key it is found by, the label a keyring manager shows, and the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub label: String,
    pub value: String,
}
