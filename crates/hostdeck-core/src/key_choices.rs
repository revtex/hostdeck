//! The key files a key file drop-down offers: keys in the SSH folder, then key files other
//! connections and profiles name, each once by the file it means; a value typed by hand (one
//! with a variable, say) stays in the list as written.

use crate::key_usage::Expand;

/// One choice: what is saved, and what the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChoice {
    pub value: String,
    pub label: String,
}

impl KeyChoice {
    pub fn new(value: &str, label: &str) -> KeyChoice {
        KeyChoice { value: value.to_string(), label: label.to_string() }
    }
}

/// `found` (keys in the SSH folder) then `used` (key files named elsewhere), once each, with
/// `current` added at the end when it is neither; and where `current` is in the list.
pub fn key_choices(
    (found, used): (Vec<KeyChoice>, Vec<KeyChoice>),
    current: Option<&str>,
    expand: Expand,
) -> (Vec<KeyChoice>, Option<usize>) {
    let mut choices: Vec<KeyChoice> = Vec::new();
    for choice in found.into_iter().chain(used) {
        if position(&choices, &choice.value, expand).is_none() {
            choices.push(choice);
        }
    }
    let Some(current) = current.filter(|c| !c.trim().is_empty()) else { return (choices, None) };
    let at = position(&choices, current, expand).unwrap_or_else(|| {
        choices.push(KeyChoice::new(current, current));
        choices.len() - 1
    });
    (choices, Some(at))
}

fn position(choices: &[KeyChoice], value: &str, expand: Expand) -> Option<usize> {
    let file = expand(value);
    choices.iter().position(|choice| expand(&choice.value) == file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(path: &str) -> String {
        path.replacen("~/", "/u/me/", 1)
    }

    #[test]
    fn each_file_is_offered_once_and_the_current_one_is_chosen() {
        let found = vec![KeyChoice::new("~/.ssh/web", "web (Ed25519)"), KeyChoice::new("~/.ssh/db", "db")];
        let used = vec![KeyChoice::new("/u/me/.ssh/web", "~/.ssh/web"), KeyChoice::new("/srv/k", "/srv/k")];
        let (choices, at) = key_choices((found, used), Some("/u/me/.ssh/db"), &expand);
        let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["web (Ed25519)", "db", "/srv/k"]);
        assert_eq!(at, Some(1));
    }

    #[test]
    fn a_value_typed_by_hand_is_kept() {
        let found = vec![KeyChoice::new("~/.ssh/web", "web")];
        let (choices, at) = key_choices((found.clone(), vec![]), Some("~/.ssh/${ENV}"), &expand);
        assert_eq!((choices[1].value.as_str(), at), ("~/.ssh/${ENV}", Some(1)));
        assert_eq!(key_choices((found, vec![]), Some(" "), &expand).1, None);
    }
}
