//! Key files for the key manager: what a private key file is (type, fingerprint, comment,
//! whether it needs a passphrase and whether it is PuTTY's format), read without its
//! passphrase; bringing a key into `~/.ssh`, converting a PuTTY key to OpenSSH's format; and
//! changing a key's passphrase.

use std::fs;
use std::path::{Path, PathBuf};

use hostdeck_core::key_files::type_label;
use hostdeck_core::keygen::public_path;
use russh::keys::ssh_key::{HashAlg, LineEnding, PrivateKey, PublicKey};

use crate::keygen;

/// Key files are small; anything bigger isn't one.
const MAX_SIZE: u64 = 64 * 1024;
const PUTTY: &str = "PuTTY-User-Key-File-";
const NOT_A_KEY: &str = "This isn\u{2019}t a private key file";

/// A private key file and what it holds.
pub struct KeyFile {
    pub path: PathBuf,
    /// PuTTY's format (`.ppk`) rather than OpenSSH's.
    pub putty: bool,
    pub encrypted: bool,
    /// The SSH algorithm name (`ssh-ed25519`).
    pub algorithm: String,
    /// The type as people know it, with an RSA key's size (`RSA 3072`).
    pub kind: String,
    /// An RSA key's size.
    pub bits: Option<u32>,
    /// `SHA256:…`, as `ssh-keygen -l` shows it.
    pub fingerprint: String,
    /// The fingerprint's raw SHA-256 digest, for its picture.
    pub digest: Vec<u8>,
    pub comment: String,
    /// The line for a server's `authorized_keys`.
    pub public_line: String,
}

/// The private keys in `dir`, by file name; other files are left out.
pub fn list_keys(dir: &Path) -> Vec<KeyFile> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let paths = entries.flatten().map(|entry| entry.path());
    let mut keys: Vec<KeyFile> =
        paths.filter(|p| p.extension() != Some("pub".as_ref())).filter_map(|p| read_key(&p).ok()).collect();
    keys.sort_by(|a, b| a.path.cmp(&b.path));
    keys
}

/// Reads the key file at `path`, or says why it can't.
pub fn read_key(path: &Path) -> Result<KeyFile, String> {
    let text = read_small(path)?;
    let (mut public, format) = public_of(&text, path)?;
    // An encrypted key keeps its comment inside; the `.pub` file has it.
    public.set_comment(comment(&public, path));
    let algorithm = public.algorithm().as_str().to_string();
    let bits = bits(&public);
    let fingerprint = public.fingerprint(HashAlg::Sha256);
    Ok(KeyFile {
        path: path.to_path_buf(),
        putty: format.putty,
        encrypted: format.encrypted,
        kind: [type_label(&algorithm), bits.map(|b| b.to_string()).unwrap_or_default()]
            .join(" ")
            .trim()
            .into(),
        algorithm,
        bits,
        digest: fingerprint.as_bytes().to_vec(),
        fingerprint: fingerprint.to_string(),
        comment: public.comment().to_string(),
        public_line: public.to_openssh().map_err(|e| e.to_string())?,
    })
}

/// The size of an RSA key; other types have one size each (DSA is flagged whatever its size).
fn bits(public: &PublicKey) -> Option<u32> {
    public.key_data().rsa().map(|rsa| rsa.key_size())
}

/// Gives the OpenSSH key at `path` the passphrase `new` (none for `None`), opening it with
/// `old`. The file is replaced in one step and stays readable only by the user.
pub fn change_passphrase(path: &Path, (old, new): (Option<&str>, Option<&str>)) -> Result<(), String> {
    let text = read_small(path)?;
    let key = PrivateKey::from_openssh(text.trim_start()).map_err(
        |_| "Only keys in OpenSSH\u{2019}s format can change their passphrase; convert this one first",
    )?;
    let open = match key.is_encrypted() {
        true => key.decrypt(old.unwrap_or_default()).map_err(|_| "The current passphrase is wrong")?,
        false => key,
    };
    let text = keygen::protect(open, new)?.to_openssh(LineEnding::LF).map_err(|e| e.to_string())?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let draft = path.with_file_name(format!(".{name}.hostdeck-new"));
    let _ = fs::remove_file(&draft);
    keygen::write_new(&draft, text.as_bytes(), 0o600)
        .and_then(|()| fs::rename(&draft, path))
        .map_err(|e| format!("Couldn\u{2019}t save the key: {e}"))
}

/// The key's comment; a key with a passphrase keeps it encrypted, so then the `.pub` file's.
fn comment(public: &PublicKey, path: &Path) -> String {
    let own = public.comment().to_string();
    if !own.is_empty() {
        return own;
    }
    let beside = PublicKey::read_openssh_file(public_path(path));
    beside.map(|public| public.comment().to_string()).unwrap_or_default()
}

/// Whether `path` is a PuTTY key that needs its passphrase.
pub(crate) fn is_locked_putty(path: &Path) -> bool {
    read_key(path).is_ok_and(|key| key.putty && key.encrypted)
}

/// Saves a copy of the key `from` as the new file `to` (and its `.pub`), never replacing a
/// file. A PuTTY key is converted to OpenSSH's format and keeps its passphrase, which it then
/// needs; any other key is copied as it is. The public key line.
pub fn import_key((from, to): (&Path, &Path), passphrase: Option<&str>) -> Result<String, String> {
    keygen::refuse_taken(to)?;
    let key = read_key(from)?;
    let text = read_small(from)?;
    let private_text = match key.putty {
        true => convert(&text, key.encrypted.then_some(passphrase.unwrap_or_default()))?,
        false => text,
    };
    keygen::save(to, (&private_text, &key.public_line))?;
    Ok(key.public_line)
}

/// A PuTTY key's text in OpenSSH's format, encrypted with the same `passphrase` if it has one.
fn convert(text: &str, passphrase: Option<&str>) -> Result<String, String> {
    let private = PrivateKey::from_ppk(text, passphrase.map(String::from)).map_err(|e| match passphrase {
        Some(_) => "The passphrase is wrong, or the key file is damaged".to_string(),
        None => format!("The key file is damaged: {e}"),
    })?;
    let private = keygen::protect(private, passphrase)?;
    let text =
        private.to_openssh(LineEnding::LF).map_err(|e| format!("Couldn\u{2019}t convert the key: {e}"))?;
    Ok(text.to_string())
}

fn read_small(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_SIZE {
        return Err(NOT_A_KEY.into());
    }
    fs::read_to_string(path).map_err(|_| NOT_A_KEY.to_string())
}

struct Format {
    putty: bool,
    encrypted: bool,
}

/// The public half of the private key `text`, read without its passphrase.
fn public_of(text: &str, path: &Path) -> Result<(PublicKey, Format), String> {
    let text = text.trim_start();
    if text.starts_with(PUTTY) {
        return putty_public(text).map(|(public, encrypted)| (public, Format { putty: true, encrypted }));
    }
    if text.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----") {
        let key = PrivateKey::from_openssh(text).map_err(|e| e.to_string())?;
        return Ok((key.public_key().clone(), Format { putty: false, encrypted: key.is_encrypted() }));
    }
    if text.starts_with("-----BEGIN ") && text.contains("PRIVATE KEY-----") {
        return pem_public(text, path)
            .map(|(public, encrypted)| (public, Format { putty: false, encrypted }));
    }
    Err(NOT_A_KEY.into())
}

/// A PuTTY key's public half (kept unencrypted in the file) and whether it has a passphrase.
fn putty_public(text: &str) -> Result<(PublicKey, bool), String> {
    let mut lines = text.lines();
    let algorithm = lines.next().and_then(|l| l.split_once(':')).map(|(_, a)| a.trim()).ok_or(NOT_A_KEY)?;
    let (mut encrypted, mut comment, mut blob) = (false, "", String::new());
    while let Some((name, value)) = lines.next().map(|l| l.split_once(':').unwrap_or((l, ""))) {
        match name {
            "Encryption" => encrypted = value.trim() != "none",
            "Comment" => comment = value.trim(),
            "Public-Lines" => {
                let count = value.trim().parse().map_err(|_| NOT_A_KEY)?;
                blob = lines.by_ref().take(count).map(str::trim).collect();
            }
            _ => {}
        }
    }
    let line = format!("{algorithm} {blob} {comment}");
    let public = PublicKey::from_openssh(line.trim()).map_err(|e| format!("The key file is damaged: {e}"))?;
    Ok((public, encrypted))
}

/// An older PEM key's public half: from the key when it has no passphrase, otherwise from the
/// `.pub` file beside it.
fn pem_public(text: &str, path: &Path) -> Result<(PublicKey, bool), String> {
    match russh::keys::decode_secret_key(text, None) {
        Ok(key) => Ok((key.public_key().clone(), false)),
        Err(russh::keys::Error::KeyIsEncrypted) => PublicKey::read_openssh_file(public_path(path))
            .map(|public| (public, true))
            .map_err(|_| "This key has a passphrase and no .pub file beside it".to_string()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
#[path = "key_files_tests.rs"]
mod tests;
