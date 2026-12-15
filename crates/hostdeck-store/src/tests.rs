//! Store tests against scratch folders under the system's temporary directory.

use super::*;
use hostdeck_core::app_settings::Style;
use hostdeck_core::automation::{Cluster, Colour, ExpectRule, HighlightRule, Macro};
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
    web.settings.variables.insert("site".into(), "lab".into());
    let rule =
        ExpectRule { pattern: "Password:".into(), send: "<HIDDEN:pw>".into(), ..ExpectRule::default() };
    web.settings.expect = Some(vec![rule]);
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
    let loaded = store.load_tree(&[]);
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
fn shared_folders_live_in_their_own_directory() {
    let dir = scratch("shared");
    let (store, team) = (Store::at(dir.join("config")), dir.join("team-repo"));
    let shared = [team.to_string_lossy().into_owned()];
    let mut tree = sample();
    tree.add_folder(&[], "Team").unwrap();
    tree.add_connection(&["Team".to_string()], Connection::new("db", Protocol::Ssh)).unwrap();
    tree.root.folders.iter_mut().find(|f| f.name == "Team").unwrap().shared = Some(shared[0].clone());
    store.save_tree(&mut tree).unwrap();
    assert!(team.join("_folder.toml").exists() && team.join("db.toml").exists());
    assert!(!dir.join("config/connections/team").exists());
    assert_eq!(store.load_tree(&shared).tree, tree);
    assert_eq!(store.load_tree(&[]).tree.root.folders.len(), 1);
    fs::write(team.join("notes.toml"), "title = \"not a connection\"").unwrap();
    tree.remove_connection(&tree.connections().iter().find(|(_, c)| c.name == "db").unwrap().1.id.clone())
        .unwrap();
    store.save_tree(&mut tree).unwrap();
    assert!(!team.join("db.toml").exists() && team.join("notes.toml").exists());
    let missing = [dir.join("gone").to_string_lossy().into_owned(), shared[0].clone(), shared[0].clone()];
    // The missing folder, the second copy's clashing name, and notes.toml in both copies.
    let problems = store.load_tree(&missing).problems.join("\n");
    assert!(problems.contains("isn\u{2019}t there") && problems.contains("already at the top"), "{problems}");
    assert_eq!(problems.matches("notes.toml").count(), 2, "{problems}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn bad_files_are_skipped_and_reported() {
    let dir = scratch("bad");
    fs::create_dir_all(dir.join("connections")).unwrap();
    fs::write(dir.join("connections/broken.toml"), "name = ").unwrap();
    fs::write(dir.join("connections/ok.toml"), "name = \"ok\"\nprotocol = \"ssh\"\n").unwrap();
    let loaded = Store::at(dir.clone()).load_tree(&[]);
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.tree.connections().len(), 1);
    assert_eq!(loaded.tree.connections()[0].1.id.len(), 32);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn missing_folder_is_an_empty_tree() {
    let loaded = Store::at(PathBuf::from("/nonexistent/hostdeck")).load_tree(&[]);
    assert_eq!((loaded.tree, loaded.problems.len()), (Tree::default(), 0));
}

#[test]
fn settings_round_trip_and_default() {
    let dir = scratch("settings");
    let store = Store::at(dir.clone());
    assert_eq!(store.load_settings(), (AppSettings::default(), None));
    let mut settings = AppSettings { style: Style::Dark, scrollback: 500, ..AppSettings::default() };
    settings.variables.insert("domain".into(), "example.org".into());
    settings.highlights =
        vec![HighlightRule { pattern: "error".into(), colour: Colour::Red, ..HighlightRule::default() }];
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

#[test]
fn macros_and_clusters_round_trip_with_ids() {
    let store = Store::at(scratch("lists"));
    assert!(store.load_macros().0.is_empty() && store.load_clusters().0.is_empty());
    let m = Macro { name: "Update".into(), keys: "sudo apt update\r\u{3}".into(), ..Macro::default() };
    store.save_macros(&[m.clone(), m]).unwrap();
    let (macros, problem) = store.load_macros();
    assert_eq!((macros.len(), problem), (2, None));
    assert!(!macros[0].id.is_empty() && macros[0].id != macros[1].id);
    assert_eq!(macros[0].keys, "sudo apt update\r\u{3}");
    let web = Cluster { name: "Web".into(), connections: vec!["a".into(), "b".into()], ..Cluster::default() };
    store.save_clusters(&[web]).unwrap();
    assert_eq!(store.load_clusters().0[0].connections, ["a", "b"]);
    let mut web = Connection::new("Web server", Protocol::Ssh);
    web.settings.port = Some(2222);
    store.save_templates(&[web]).unwrap();
    let (templates, problem) = store.load_templates();
    assert_eq!((templates[0].settings.port, problem), (Some(2222), None));
    assert!(!templates[0].id.is_empty());
    fs::remove_dir_all(&store.dir).unwrap();
}

#[test]
fn an_export_is_a_shared_folder_next_to_any_earlier_one() {
    let (dir, out) = (scratch("export-src"), scratch("export-out"));
    let store = Store::at(dir);
    let mut tree = sample();
    store.save_tree(&mut tree).unwrap();
    let prod = tree.folder(&["Prod".to_string()]).unwrap().clone();
    let first = export_folder(&prod, &out).unwrap();
    let second = export_folder(&prod, &out).unwrap();
    assert_eq!(
        (first.file_name().unwrap(), second.file_name().unwrap()),
        ("prod".as_ref(), "prod-2".as_ref())
    );
    // Read back as a shared folder: the same folder, settings and connections.
    let other = Store::at(scratch("export-back"));
    let loaded = other.load_tree(&[first.to_string_lossy().into_owned()]);
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    let back = loaded.tree.folder(&["Prod".to_string()]).unwrap();
    assert_eq!((back.settings.clone(), back.connections.clone()), (prod.settings, prod.connections));
}
