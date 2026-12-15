//! Key file tests against PuTTYgen's own files (`testdata/`, passphrase `123`) and keys made
//! here, in a scratch folder.

use std::os::unix::fs::PermissionsExt;

use super::*;

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata").join(name)
}

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hostdeck-keyfiles-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The public line PuTTYgen's file really holds, read by `ssh-key` with the passphrase.
fn true_line(name: &str, passphrase: Option<&str>) -> String {
    let text = fs::read_to_string(sample(name)).unwrap();
    let key = PrivateKey::from_ppk(text, passphrase.map(String::from)).unwrap();
    key.public_key().to_openssh().unwrap()
}

#[test]
fn putty_keys_of_both_versions_are_read_without_their_passphrase() {
    let cases = [
        ("id_ed25519.ppk", false, "Ed25519"),
        ("id_ed25519_enc.ppk", true, "Ed25519"),
        ("id_ecdsa_p256_enc.ppk", true, "ECDSA P-256"),
        ("id_rsa_3072_v2.ppk", false, "RSA 3072"),
        ("id_rsa_3072_v2_enc.ppk", true, "RSA 3072"),
    ];
    for (name, encrypted, kind) in cases {
        let key = read_key(&sample(name)).unwrap();
        assert!(key.putty, "{name}");
        assert_eq!((key.encrypted, key.kind.as_str()), (encrypted, kind), "{name}");
        assert_eq!(key.public_line, true_line(name, encrypted.then_some("123")), "{name}");
        assert_eq!(key.comment, "user@example.com");
        assert!(key.fingerprint.starts_with("SHA256:"));
        assert_eq!(is_locked_putty(&sample(name)), encrypted);
    }
}

#[test]
fn putty_keys_convert_to_openssh_keeping_their_passphrase() {
    let dir = scratch("convert");
    let plain = dir.join("plain");
    let line = import_key((&sample("id_ed25519.ppk"), &plain), None).unwrap();
    let converted = read_key(&plain).unwrap();
    assert!(!converted.putty && !converted.encrypted);
    assert_eq!(
        (converted.public_line, line),
        (true_line("id_ed25519.ppk", None), true_line("id_ed25519.ppk", None))
    );
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&plain), mode(&public_path(&plain))), (0o600, 0o644));
    let locked = dir.join("locked");
    let from = sample("id_rsa_3072_v2_enc.ppk");
    assert!(import_key((&from, &locked), Some("wrong")).unwrap_err().contains("passphrase is wrong"));
    assert!(import_key((&from, &locked), None).unwrap_err().contains("passphrase is wrong"));
    import_key((&from, &locked), Some("123")).unwrap();
    let saved = PrivateKey::read_openssh_file(&locked).unwrap();
    assert!(saved.is_encrypted());
    let opened = saved.decrypt("123").unwrap().public_key().to_openssh().unwrap();
    assert_eq!(opened, true_line("id_rsa_3072_v2_enc.ppk", Some("123")));
    assert!(import_key((&from, &locked), Some("123")).unwrap_err().contains("already exists"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_private_keys_are_listed_and_openssh_keys_are_copied_as_they_are() {
    let dir = scratch("list");
    let made = crate::NewKey {
        kind: hostdeck_core::keygen::KeyKind::Ed25519,
        comment: "me@here".into(),
        passphrase: Some("pw".into()),
        path: dir.join("id_ed25519"),
    };
    crate::generate_key(&made).unwrap();
    fs::write(dir.join("known_hosts"), "host ssh-ed25519 AAAA\n").unwrap();
    fs::copy(sample("id_ed25519_enc.ppk"), dir.join("web.ppk")).unwrap();
    let copy = dir.join("copy");
    import_key((&made.path, &copy), None).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), fs::read(&made.path).unwrap());
    let listed: Vec<_> = list_keys(&dir).into_iter().map(|k| (k.path, k.encrypted)).collect();
    assert_eq!(listed, [(copy, true), (made.path.clone(), true), (dir.join("web.ppk"), true)]);
    assert_eq!(read_key(&dir.join("known_hosts")).err().as_deref(), Some(NOT_A_KEY));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn passphrases_change_in_place_and_need_the_old_one() {
    let dir = scratch("passphrase");
    let key = crate::NewKey {
        kind: hostdeck_core::keygen::KeyKind::Ed25519,
        comment: "me@here".into(),
        passphrase: Some("old".into()),
        path: dir.join("id_ed25519"),
    };
    let line = crate::generate_key(&key).unwrap();
    let digest = read_key(&key.path).unwrap().digest;
    assert_eq!(digest.len(), 32);
    assert!(change_passphrase(&key.path, (Some("wrong"), None)).unwrap_err().contains("wrong"));
    change_passphrase(&key.path, (Some("old"), Some("new"))).unwrap();
    let saved = PrivateKey::read_openssh_file(&key.path).unwrap();
    assert_eq!(saved.decrypt("new").unwrap().public_key().to_openssh().unwrap(), line);
    change_passphrase(&key.path, (Some("new"), None)).unwrap();
    let plain = read_key(&key.path).unwrap();
    assert!(!plain.encrypted && plain.digest == digest);
    let mode = fs::metadata(&key.path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let names: Vec<_> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    let putty = dir.join("web.ppk");
    fs::copy(sample("id_ed25519.ppk"), &putty).unwrap();
    assert!(change_passphrase(&putty, (None, Some("x"))).unwrap_err().contains("convert"));
    fs::remove_dir_all(&dir).unwrap();
}
