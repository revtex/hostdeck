//! New ids for connections, tunnels and profiles: 128 random bits as hex, from the kernel's random source.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;

use hostdeck_core::credentials::CredentialProfile;
use hostdeck_core::model::Folder;

/// A new random id.
pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    if File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_err() {
        bytes = fallback_bytes();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Used only if `/dev/urandom` can't be read: the clock, the process and a counter.
fn fallback_bytes() -> [u8; 16] {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let low = u64::from(std::process::id()) << 32 | COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&(nanos as u64).to_le_bytes());
    bytes[8..].copy_from_slice(&low.to_le_bytes());
    bytes
}

/// Gives every connection and tunnel without an id, or with an id another one already has, a
/// new one. Returns how many ids it changed.
pub fn ensure_ids(folder: &mut Folder) -> usize {
    ensure(folder, &mut HashSet::new())
}

fn ensure(folder: &mut Folder, seen: &mut HashSet<String>) -> usize {
    let mut changed = 0;
    for connection in &mut folder.connections {
        changed += usize::from(fresh(&mut connection.id, seen));
        for tunnel in &mut connection.tunnels {
            changed += usize::from(fresh(&mut tunnel.id, seen));
        }
    }
    changed + folder.folders.iter_mut().map(|f| ensure(f, seen)).sum::<usize>()
}

/// Replaces `id` when it is empty or already taken; `true` when it did.
fn fresh(id: &mut String, seen: &mut HashSet<String>) -> bool {
    if !id.is_empty() && seen.insert(id.clone()) {
        return false;
    }
    *id = new_id();
    seen.insert(id.clone());
    true
}

/// The same for credential profiles.
/// Gives every item of a list (macros, clusters) an id of its own.
pub fn ensure_each<'a>(ids: impl Iterator<Item = &'a mut String>) {
    let mut seen = HashSet::new();
    for id in ids {
        fresh(id, &mut seen);
    }
}

pub fn ensure_profile_ids(profiles: &mut [CredentialProfile]) {
    let mut seen = HashSet::new();
    for profile in profiles {
        fresh(&mut profile.id, &mut seen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostdeck_core::model::{Connection, Protocol};
    use hostdeck_core::tunnel::Tunnel;

    #[test]
    fn ids_are_hex_and_differ() {
        let (a, b) = (new_id(), new_id());
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert_ne!(fallback_bytes(), fallback_bytes());
    }

    #[test]
    fn missing_and_repeated_ids_are_replaced() {
        let mut root = Folder::new("");
        let mut a = Connection::new("a", Protocol::Ssh);
        a.id = "same".into();
        let mut child = Folder::new("f");
        child.connections = vec![a.clone(), Connection::new("b", Protocol::Ssh)];
        root.connections = vec![a];
        root.folders = vec![child];
        assert_eq!(ensure_ids(&mut root), 2);
        assert_eq!(root.connections[0].id, "same");
        assert_ne!(root.folders[0].connections[0].id, "same");
        assert_eq!(ensure_ids(&mut root), 0);
        root.connections[0].tunnels = vec![Tunnel::default()];
        assert_eq!(ensure_ids(&mut root), 1);
        assert!(!root.connections[0].tunnels[0].id.is_empty());
    }

    #[test]
    fn profile_ids_are_unique() {
        let mut profiles = [CredentialProfile::new("a"), CredentialProfile::new("b")];
        profiles[1].id = "x".into();
        let mut copy = profiles[1].clone();
        copy.name = "c".into();
        let mut all = vec![profiles[0].clone(), profiles[1].clone(), copy];
        ensure_profile_ids(&mut all);
        assert!(!all[0].id.is_empty());
        assert_eq!(all[1].id, "x");
        assert_ne!(all[2].id, "x");
    }
}
