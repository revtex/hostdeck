//! What the key generator offers: key types, where a new key goes, and its passphrase check.

use std::path::{Path, PathBuf};

/// The SSH key types Hostdeck makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Ed25519,
    EcdsaP256,
    Rsa4096,
}

impl KeyKind {
    /// Ed25519 first: small, fast and accepted by every OpenSSH from 6.5 (2014).
    pub const ALL: [KeyKind; 3] = [KeyKind::Ed25519, KeyKind::EcdsaP256, KeyKind::Rsa4096];

    pub fn label(self) -> &'static str {
        match self {
            KeyKind::Ed25519 => "Ed25519 (recommended)",
            KeyKind::EcdsaP256 => "ECDSA P-256",
            KeyKind::Rsa4096 => "RSA 4096 (for old servers; slow to make)",
        }
    }

    /// The file name OpenSSH looks for by default.
    pub fn file_name(self) -> &'static str {
        match self {
            KeyKind::Ed25519 => "id_ed25519",
            KeyKind::EcdsaP256 => "id_ecdsa",
            KeyKind::Rsa4096 => "id_rsa",
        }
    }
}

/// The first of `id_ed25519`, `id_ed25519_2`, `id_ed25519_3`… in `dir` for which neither the
/// key nor its `.pub` file `exists`.
pub fn free_path(dir: &Path, kind: KeyKind, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let taken = |path: &PathBuf| exists(path) || exists(&public_path(path));
    let mut path = dir.join(kind.file_name());
    let mut n = 2;
    while taken(&path) {
        path = dir.join(format!("{}_{n}", kind.file_name()));
        n += 1;
    }
    path
}

/// Where the public half of the key at `path` goes.
pub fn public_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".pub");
    PathBuf::from(name)
}

/// The passphrase to encrypt the new key with (`None` for no passphrase), or why the two
/// entries can't be used.
pub fn passphrase<'a>(first: &'a str, again: &str) -> Result<Option<&'a str>, &'static str> {
    if first != again {
        return Err("The two passphrases are different");
    }
    Ok(Some(first).filter(|p| !p.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_keys_never_take_a_used_name() {
        let dir = Path::new("/h/.ssh");
        assert_eq!(free_path(dir, KeyKind::Ed25519, |_| false), dir.join("id_ed25519"));
        let used = [dir.join("id_rsa"), dir.join("id_rsa_2.pub")];
        assert_eq!(free_path(dir, KeyKind::Rsa4096, |p| used.iter().any(|u| u == p)), dir.join("id_rsa_3"));
        assert_eq!(public_path(&dir.join("id_ecdsa")), dir.join("id_ecdsa.pub"));
        assert!(KeyKind::ALL.iter().all(|k| !k.label().is_empty()));
    }

    #[test]
    fn passphrases_must_match() {
        assert_eq!(passphrase("", ""), Ok(None));
        assert_eq!(passphrase("pw", "pw"), Ok(Some("pw")));
        assert!(passphrase("pw", "pW").is_err());
    }
}
