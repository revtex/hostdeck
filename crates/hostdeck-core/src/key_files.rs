//! What the SSH key manager decides: readable key type names, the name a converted PuTTY key
//! gets, the command that adds a public key to a server's `authorized_keys` (as `ssh-copy-id`
//! does), and which connections name a key file that isn't on this computer, such as the
//! Windows paths PuTTY and MobaXterm sessions bring.

use crate::model::{Folder, Settings};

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

/// The key files connections and folders name that `exists` says aren't here, each with how
/// many settings name it, in the order first found.
pub fn missing_keys(root: &Folder, exists: &dyn Fn(&str) -> bool) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    visit(root, &mut |settings| {
        let Some(path) = settings.identity_file.as_deref().filter(|p| !exists(p)) else { return };
        match found.iter_mut().find(|(seen, _)| seen == path) {
            Some((_, count)) => *count += 1,
            None => found.push((path.to_string(), 1)),
        }
    });
    found
}

/// Points every setting that names the missing key file `old` at `new`; how many it changed.
pub fn repoint(root: &mut Folder, (old, new): (&str, &str)) -> usize {
    let mut changed = 0;
    visit_mut(root, &mut |settings| {
        if settings.identity_file.as_deref() == Some(old) {
            settings.identity_file = Some(new.to_string());
            changed += 1;
        }
    });
    changed
}

fn visit(folder: &Folder, each: &mut dyn FnMut(&Settings)) {
    each(&folder.settings);
    folder.connections.iter().for_each(|c| each(&c.settings));
    folder.folders.iter().for_each(|f| visit(f, each));
}

fn visit_mut(folder: &mut Folder, each: &mut dyn FnMut(&mut Settings)) {
    each(&mut folder.settings);
    folder.connections.iter_mut().for_each(|c| each(&mut c.settings));
    folder.folders.iter_mut().for_each(|f| visit_mut(f, each));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Connection, Protocol};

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
    fn missing_key_files_are_found_and_repointed() {
        let mut root = Folder::default();
        root.settings.identity_file = Some("~/.ssh/here".into());
        for name in ["a", "b"] {
            let mut c = Connection::new(name, Protocol::Ssh);
            c.settings.identity_file = Some(r"C:\keys\web.ppk".into());
            root.connections.push(c);
        }
        let exists = |p: &str| p == "~/.ssh/here";
        assert_eq!(missing_keys(&root, &exists), [(r"C:\keys\web.ppk".to_string(), 2)]);
        assert_eq!(repoint(&mut root, (r"C:\keys\web.ppk", "~/.ssh/web")), 2);
        assert!(missing_keys(&root, &|p| p != r"C:\keys\web.ppk").is_empty());
    }
}
