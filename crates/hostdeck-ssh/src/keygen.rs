//! Making new SSH keys in OpenSSH's own format, optionally encrypted with a passphrase
//! (bcrypt-pbkdf and AES-256-CTR, as `ssh-keygen` does).

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use hostdeck_core::keygen::{KeyKind, public_path};
use russh::keys::ssh_key::rand_core::{TryCryptoRng, TryRng, UnwrapErr};
use russh::keys::ssh_key::{LineEnding, PrivateKey};
use russh::keys::{Algorithm, EcdsaCurve};

/// What the new key is to be.
pub struct NewKey {
    pub kind: KeyKind,
    /// Shown at the end of the public key line, usually `user@host`.
    pub comment: String,
    pub passphrase: Option<String>,
    /// The private key's file; the public key goes beside it with `.pub` added.
    pub path: PathBuf,
}

/// Makes the key and writes both files (the private one readable only by the user), never
/// replacing a file; the public key line.
pub fn generate(key: &NewKey) -> Result<String, String> {
    refuse_taken(&key.path)?;
    let random = SystemRandom::open().map_err(|e| format!("Couldn\u{2019}t read random numbers: {e}"))?;
    let (private_text, public_line) =
        make(key, random).map_err(|e| format!("Couldn\u{2019}t make the key: {e}"))?;
    save(&key.path, (&private_text, &public_line))?;
    Ok(public_line)
}

/// An error when the key file `path` or its `.pub` exists already.
pub(crate) fn refuse_taken(path: &Path) -> Result<(), String> {
    let public = public_path(path);
    match [path, &public].into_iter().find(|p| p.exists()) {
        Some(taken) => Err(format!("{} already exists; Hostdeck won\u{2019}t replace it.", taken.display())),
        None => Ok(()),
    }
}

/// Writes a private key's text (readable only by the user) and its public line beside it.
pub(crate) fn save(path: &Path, (private_text, public_line): (&str, &str)) -> Result<(), String> {
    write_new(path, private_text.as_bytes(), 0o600)
        .and_then(|()| write_new(&public_path(path), format!("{public_line}\n").as_bytes(), 0o644))
        .map_err(|e| format!("Couldn\u{2019}t save the key: {e}"))
}

/// `private` encrypted with `passphrase` (as `ssh-keygen` does), or as it is without one.
pub(crate) fn protect(private: PrivateKey, passphrase: Option<&str>) -> Result<PrivateKey, String> {
    let Some(passphrase) = passphrase else { return Ok(private) };
    let random = SystemRandom::open().map_err(|e| format!("Couldn\u{2019}t read random numbers: {e}"))?;
    private
        .encrypt(&mut UnwrapErr(random), passphrase)
        .map_err(|e| format!("Couldn\u{2019}t encrypt the key: {e}"))
}

/// The private key in OpenSSH's format and the public key line.
fn make(key: &NewKey, random: SystemRandom) -> Result<(String, String), russh::keys::ssh_key::Error> {
    // Reading an open /dev/urandom doesn't fail, so a failure may end the program.
    let mut random = UnwrapErr(random);
    let mut private = PrivateKey::random(&mut random, algorithm(key.kind))?;
    private.set_comment(key.comment.as_str());
    let public_line = private.public_key().to_openssh()?;
    if let Some(passphrase) = key.passphrase.as_deref() {
        private = private.encrypt(&mut random, passphrase)?;
    }
    Ok((private.to_openssh(LineEnding::LF)?.to_string(), public_line))
}

fn algorithm(kind: KeyKind) -> Algorithm {
    match kind {
        KeyKind::Ed25519 => Algorithm::Ed25519,
        KeyKind::EcdsaP256 => Algorithm::Ecdsa { curve: EcdsaCurve::NistP256 },
        KeyKind::Rsa4096 => Algorithm::Rsa { hash: None },
    }
}

/// Creates `path` (failing if it exists) with `mode`, and its folder (0700) if missing.
pub(crate) fn write_new(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.exists()) {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(parent)?;
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The kernel's random numbers (`/dev/urandom`, which never blocks once the system has
/// started), for keys and their encryption.
struct SystemRandom(fs::File);

impl SystemRandom {
    fn open() -> std::io::Result<SystemRandom> {
        fs::File::open("/dev/urandom").map(SystemRandom)
    }
}

impl TryRng for SystemRandom {
    type Error = std::io::Error;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut bytes = [0; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut bytes = [0; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.0.read_exact(dst)
    }
}

impl TryCryptoRng for SystemRandom {}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn keys_are_written_once_and_open_with_their_passphrase() {
        let dir = std::env::temp_dir().join(format!("hostdeck-keygen-test-{}", std::process::id()));
        let key = NewKey {
            kind: KeyKind::Ed25519,
            comment: "me@here".into(),
            passphrase: Some("pass phrase".into()),
            path: dir.join("ssh").join("id_ed25519"),
        };
        let line = generate(&key).unwrap();
        assert!(line.starts_with("ssh-ed25519 ") && line.ends_with(" me@here"));
        assert!(generate(&key).unwrap_err().contains("already exists"));
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&key.path), mode(&public_path(&key.path))), (0o600, 0o644));
        let saved = PrivateKey::read_openssh_file(&key.path).unwrap();
        assert!(saved.is_encrypted());
        assert_eq!(saved.decrypt("pass phrase").unwrap().public_key().to_openssh().unwrap(), line);
        let plain = NewKey { kind: KeyKind::EcdsaP256, passphrase: None, path: dir.join("id_ecdsa"), ..key };
        generate(&plain).unwrap();
        assert!(!PrivateKey::read_openssh_file(&plain.path).unwrap().is_encrypted());
        fs::remove_dir_all(&dir).unwrap();
    }
}
