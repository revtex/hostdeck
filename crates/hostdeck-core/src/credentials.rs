//! Credential profiles: a user name, key and password shared by many connections. A connection
//! (or folder) names a profile by id; the profile fills in what the connection leaves empty.
//! The password itself lives in the keyring, never here.

use serde::{Deserialize, Serialize};

use crate::model::Settings;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CredentialProfile {
    /// Stable and unique; empty until the store gives it one.
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity_file: Option<String>,
}

impl CredentialProfile {
    pub fn new(name: &str) -> CredentialProfile {
        CredentialProfile { name: name.to_string(), ..CredentialProfile::default() }
    }
}

/// The profile `settings` names, if it exists.
pub fn find<'a>(profiles: &'a [CredentialProfile], settings: &Settings) -> Option<&'a CredentialProfile> {
    let id = settings.credentials.as_deref()?;
    profiles.iter().find(|p| p.id == id)
}

/// `settings` with the user and key taken from its profile where it sets none itself.
pub fn apply(settings: &Settings, profiles: &[CredentialProfile]) -> Settings {
    let Some(profile) = find(profiles, settings) else { return settings.clone() };
    Settings {
        user: settings.user.clone().or_else(|| profile.user.clone()),
        identity_file: settings.identity_file.clone().or_else(|| profile.identity_file.clone()),
        ..settings.clone()
    }
}

/// Where a connection's key file comes from when it connects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeySource {
    /// It sets one itself.
    Own,
    /// A folder it sits in sets this one.
    Folder(String),
    /// Its credential profile, by name, sets this one.
    Profile { name: String, file: String },
    /// None is set: the SSH agent and the default keys are tried.
    Default,
}

/// The key source for `own` settings inside folders whose settings, merged, are `inherited`,
/// in the order a login takes them: its own, a folder's, then the profile's (its own or a
/// folder's profile).
pub fn key_source((own, inherited): (&Settings, &Settings), profiles: &[CredentialProfile]) -> KeySource {
    if own.identity_file.is_some() {
        return KeySource::Own;
    }
    if let Some(file) = &inherited.identity_file {
        return KeySource::Folder(file.clone());
    }
    let named = Settings {
        credentials: own.credentials.clone().or(inherited.credentials.clone()),
        ..Settings::default()
    };
    match find(profiles, &named) {
        Some(CredentialProfile { name, identity_file: Some(file), .. }) => {
            KeySource::Profile { name: name.clone(), file: file.clone() }
        }
        _ => KeySource::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> CredentialProfile {
        CredentialProfile {
            id: "p1".into(),
            user: Some("ops".into()),
            identity_file: Some("~/.ssh/ops".into()),
            ..CredentialProfile::new("Ops")
        }
    }

    #[test]
    fn profile_fills_gaps_only() {
        let own = Settings { credentials: Some("p1".into()), user: Some("me".into()), ..Settings::default() };
        let applied = apply(&own, &[profile()]);
        assert_eq!(applied.user.as_deref(), Some("me"));
        assert_eq!(applied.identity_file.as_deref(), Some("~/.ssh/ops"));
    }

    #[test]
    fn missing_or_unknown_profile_changes_nothing() {
        let unknown = Settings { credentials: Some("gone".into()), ..Settings::default() };
        assert_eq!(apply(&unknown, &[profile()]), unknown);
        assert_eq!(apply(&Settings::default(), &[profile()]), Settings::default());
        assert!(find(&[profile()], &unknown).is_none());
    }

    #[test]
    fn keys_come_from_the_connection_then_folders_then_the_profile() {
        let with_profile = Settings { credentials: Some("p1".into()), ..Settings::default() };
        let folder_key = Settings { identity_file: Some("~/.ssh/web".into()), ..Settings::default() };
        let own_key = Settings { identity_file: Some("~/.ssh/me".into()), ..with_profile.clone() };
        let none = Settings::default();
        assert_eq!(key_source((&own_key, &folder_key), &[profile()]), KeySource::Own);
        assert_eq!(
            key_source((&with_profile, &folder_key), &[profile()]),
            KeySource::Folder("~/.ssh/web".into())
        );
        let from_profile = KeySource::Profile { name: "Ops".into(), file: "~/.ssh/ops".into() };
        assert_eq!(key_source((&with_profile, &none), &[profile()]), from_profile);
        assert_eq!(key_source((&none, &with_profile), &[profile()]), from_profile);
        assert_eq!(key_source((&none, &none), &[profile()]), KeySource::Default);
    }
}
