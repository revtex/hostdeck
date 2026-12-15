//! Store tests against scratch folders under the system's temporary directory.

use super::*;
use hostdeck_core::app_settings::Style;
use hostdeck_core::model::{Connection, Protocol};
use hostdeck_core::tunnel::Tunnel;
use std::fs;

/// A fresh, empty scratch folder for one test.
fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("hostdeck-store-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample() -> Tree {
    let mut tree = Tree::default();
    tree.add_folder(&[], "Prod").unwrap();
    let mut web = Connection::new("web-1", Protocol::Ssh);
    web.settings.x11 = Some(true);
    web.tunnels = vec![Tunnel {
        listen_port: 8080,
        target_host: Some("db".into()),
        target_port: Some(5432),
        ..Tunnel::default()
    }];
    tree.add_connection(&["Prod".to_string()], web).unwrap();
    tree.add_connection(&[], Connection::new("Local", Protocol::Local)).unwrap();
    tree
}

#[test]
fn tree_round_trips_and_gets_ids() {
    let dir = scratch("round-trip");
    let store = Store::at(dir.clone());
    let mut tree = sample();
    store.save_tree(&mut tree).unwrap();
    assert!(tree.connections().iter().all(|(_, c)| c.id.len() == 32));
    let loaded = store.load_tree();
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    assert_eq!(loaded.tree, tree);
    assert!(dir.join("connections/prod/_folder.toml").exists());
    let web = fs::read_to_string(dir.join("connections/prod/web-1.toml")).unwrap();
    assert!(web.contains("[[tunnel]]") && web.contains("x11 = true"), "{web}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn saving_removes_what_the_tree_dropped_but_not_other_files() {
    let dir = scratch("stale");
    let store = Store::at(dir.clone());
    let mut tree = sample();
    store.save_tree(&mut tree).unwrap();
    fs::create_dir_all(dir.join("connections/.git")).unwrap();
    fs::write(dir.join("connections/README.md"), "mine").unwrap();
    tree.remove_folder(&["Prod".to_string()]).unwrap();
    store.save_tree(&mut tree).unwrap();
    assert!(!dir.join("connections/prod").exists());
    assert!(dir.join("connections/.git").exists());
    assert!(dir.join("connections/README.md").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_files_are_skipped_and_reported() {
    let dir = scratch("bad");
    fs::create_dir_all(dir.join("connections")).unwrap();
    fs::write(dir.join("connections/broken.toml"), "name = ").unwrap();
    fs::write(dir.join("connections/ok.toml"), "name = \"ok\"\nprotocol = \"ssh\"\n").unwrap();
    let loaded = Store::at(dir.clone()).load_tree();
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.tree.connections().len(), 1);
    assert_eq!(loaded.tree.connections()[0].1.id.len(), 32);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_folder_is_an_empty_tree() {
    let loaded = Store::at(PathBuf::from("/nonexistent/hostdeck")).load_tree();
    assert_eq!((loaded.tree, loaded.problems.len()), (Tree::default(), 0));
}

#[test]
fn settings_round_trip_and_default() {
    let dir = scratch("settings");
    let store = Store::at(dir.clone());
    assert_eq!(store.load_settings(), (AppSettings::default(), None));
    let settings = AppSettings { style: Style::Dark, scrollback: 500, ..AppSettings::default() };
    store.save_settings(&settings).unwrap();
    assert_eq!(store.load_settings(), (settings, None));
    fs::write(dir.join("settings.toml"), "colour = 1").unwrap();
    assert!(store.load_settings().1.is_some());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn profiles_round_trip_without_secrets() {
    let store = Store::at(scratch("profiles"));
    assert!(store.load_profiles().0.is_empty());
    let mut ops = CredentialProfile::new("Ops");
    ops.user = Some("ops".into());
    store.save_profiles(&[ops]).unwrap();
    let (profiles, problem) = store.load_profiles();
    assert_eq!((profiles.len(), problem), (1, None));
    assert_eq!(profiles[0].user.as_deref(), Some("ops"));
    assert!(!profiles[0].id.is_empty());
    let text = fs::read_to_string(store.credentials_file()).unwrap();
    assert!(text.contains("[[profile]]") && !text.contains("password"));
    fs::remove_dir_all(&store.dir).unwrap();
}
