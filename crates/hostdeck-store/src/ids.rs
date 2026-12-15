//! New connection ids: 128 random bits as hex, from the kernel's random source.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;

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

/// Gives every connection without an id, or with an id another one already has, a new one.
/// Returns how many ids it changed.
pub fn ensure_ids(folder: &mut Folder) -> usize {
    ensure(folder, &mut HashSet::new())
}

fn ensure(folder: &mut Folder, seen: &mut HashSet<String>) -> usize {
    let mut changed = 0;
    for connection in &mut folder.connections {
        if connection.id.is_empty() || !seen.insert(connection.id.clone()) {
            connection.id = new_id();
            seen.insert(connection.id.clone());
            changed += 1;
        }
    }
    changed + folder.folders.iter_mut().map(|f| ensure(f, seen)).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hostdeck_core::model::{Connection, Protocol};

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
    }
}
