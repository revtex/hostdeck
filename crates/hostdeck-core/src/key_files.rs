//! What the SSH key manager decides: readable key type names, the name a converted PuTTY key
//! gets, the command that adds a public key to a server's `authorized_keys` (as `ssh-copy-id`
//! does), and what to say about a key's safety. Which connections use which key file is in
//! `key_usage`.

/// What the server prints after adding the key, and when it had it already.
pub const ADDED: &str = "HOSTDECK-KEY-ADDED";
pub const PRESENT: &str = "HOSTDECK-KEY-PRESENT";

/// A key type as people know it, from its SSH algorithm name.
pub fn type_label(algorithm: &str) -> String {
    let known = match algorithm {
        "ssh-ed25519" => "Ed25519",
        "ecdsa-sha2-nistp256" => "ECDSA P-256",
        "ecdsa-sha2-nistp384" => "ECDSA P-384",
        "ecdsa-sha2-nistp521" => "ECDSA P-521",
        "ssh-rsa" => "RSA",
        "ssh-dss" => "DSA (no longer accepted by OpenSSH)",
        "sk-ssh-ed25519@openssh.com" => "Ed25519 security key",
        "sk-ecdsa-sha2-nistp256@openssh.com" => "ECDSA security key",
        other => return other.to_string(),
    };
    known.to_string()
}

/// The last part of a key file's path, Windows (`C:\keys\web.ppk`) or Unix.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// `name` without a `.ppk` ending (any case), if it has one.
fn without_ppk(name: &str) -> Option<&str> {
    let cut = name.len().checked_sub(4)?;
    name.get(cut..).filter(|end| end.eq_ignore_ascii_case(".ppk")).map(|_| &name[..cut])
}

/// The file name for an OpenSSH copy of the PuTTY key `name`: `web.ppk` becomes `web`.
pub fn converted_name(name: &str) -> String {
    let stem = without_ppk(name).unwrap_or(name).trim();
    if stem.is_empty() { "putty-key".to_string() } else { stem.to_string() }
}

/// The first of `name`, `name-2`, `name-3`… that isn't `taken`.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let candidates = std::iter::once(name.to_string()).chain((2..).map(|n| format!("{name}-{n}")));
    candidates.into_iter().find(|candidate| !taken(candidate)).unwrap_or_else(|| name.to_string())
}

/// Whether a connection's key file `identity` can be the local key named `key`: the same file
/// name, or the PuTTY file it was converted from (`web.ppk` for `web`).
pub fn names_key(identity: &str, key: &str) -> bool {
    let name = file_name(identity.trim());
    name == key || without_ppk(name) == Some(key) || without_ppk(key) == Some(name)
}

/// `text` as one word for a POSIX shell.
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Adds the public key `line` to `~/.ssh/authorized_keys` on the server unless it is there
/// already, making the folder and file private if they are new, and saying which it did.
pub fn authorize_command(line: &str) -> String {
    let line = shell_quote(line.trim());
    format!(
        "umask 077; mkdir -p \"$HOME/.ssh\" && f=\"$HOME/.ssh/authorized_keys\" && touch \"$f\" && \
         if grep -qxF {line} \"$f\"; then echo {PRESENT}; else \
         {{ [ -s \"$f\" ] && [ -n \"$(tail -c 1 \"$f\")\" ] && echo; printf '%s\\n' {line}; }} >> \"$f\" \
         && echo {ADDED}; fi"
    )
}

/// Something about a key worth changing, with what to do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Concern {
    /// RSA under 2048 bits, which can be broken.
    ShortRsa(u32),
    /// DSA, which OpenSSH no longer accepts.
    Dsa,
    NoPassphrase,
    /// PuTTY's format, which other SSH programs can't read.
    Putty,
}

/// The shortest RSA key worth keeping.
pub const MIN_RSA_BITS: u32 = 2048;

impl Concern {
    pub fn text(&self) -> String {
        match self {
            Concern::ShortRsa(bits) => {
                format!("{bits}-bit RSA is too short to be safe: make a new Ed25519 key and replace it")
            }
            Concern::Dsa => {
                "OpenSSH no longer accepts DSA keys: make a new Ed25519 key and replace it".into()
            }
            Concern::NoPassphrase => "No passphrase: anyone who copies the file can use the key".into(),
            Concern::Putty => "PuTTY\u{2019}s format: convert it so other SSH programs can use it too".into(),
        }
    }

    /// Whether the key needs replacing or protecting, rather than a tidy-up.
    pub fn is_serious(&self) -> bool {
        !matches!(self, Concern::Putty)
    }
}

/// What is worth changing about a key of `algorithm` (its SSH name) and `bits`.
pub fn concerns(algorithm: &str, bits: Option<u32>, (encrypted, putty): (bool, bool)) -> Vec<Concern> {
    let mut found = Vec::new();
    match (algorithm, bits) {
        ("ssh-rsa", Some(bits)) if bits < MIN_RSA_BITS => found.push(Concern::ShortRsa(bits)),
        ("ssh-dss", _) => found.push(Concern::Dsa),
        _ => {}
    }
    (!encrypted).then(|| found.push(Concern::NoPassphrase));
    putty.then(|| found.push(Concern::Putty));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn putty_names_become_openssh_names() {
        assert_eq!(converted_name("web.ppk"), "web");
        assert_eq!(converted_name("DB.PPK"), "DB");
        assert_eq!(converted_name(".ppk"), "putty-key");
        assert_eq!(converted_name("plain"), "plain");
        assert_eq!(free_name("web", |n| n == "web" || n == "web-2"), "web-3");
        assert_eq!(file_name(r"C:\Users\me\.ssh\web.ppk"), "web.ppk");
        assert_eq!(type_label("ssh-ed25519"), "Ed25519");
        assert_eq!(type_label("new-algo"), "new-algo");
    }

    #[test]
    fn key_files_match_by_name_or_their_putty_name() {
        assert!(names_key(r"C:\keys\web.ppk", "web"));
        assert!(names_key(r"C:\keys\web.ppk", "web.ppk"));
        assert!(names_key("/old/u/.ssh/web", "web.ppk"));
        assert!(names_key("~/.ssh/web", "web"));
        assert!(!names_key(r"C:\keys\web2.ppk", "web"));
    }

    #[test]
    fn the_server_command_quotes_the_key_and_adds_it_once() {
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
        let command = authorize_command("ssh-ed25519 AAAA me's key\n");
        assert!(command.contains(r"grep -qxF 'ssh-ed25519 AAAA me'\''s key'"));
        assert!(command.contains(PRESENT) && command.contains(ADDED) && command.starts_with("umask 077;"));
    }

    #[test]
    fn weak_and_unprotected_keys_are_flagged() {
        assert_eq!(concerns("ssh-ed25519", None, (true, false)), []);
        assert_eq!(concerns("ssh-rsa", Some(1024), (true, false)), [Concern::ShortRsa(1024)]);
        assert_eq!(concerns("ssh-rsa", Some(4096), (false, true)), [Concern::NoPassphrase, Concern::Putty]);
        assert_eq!(concerns("ssh-dss", Some(1024), (true, false)), [Concern::Dsa]);
        assert!(Concern::Dsa.is_serious() && !Concern::Putty.is_serious());
        assert!(Concern::ShortRsa(1024).text().starts_with("1024-bit RSA"));
    }
}
