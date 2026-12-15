//! Paths on an SSH server, always `/`-separated, for the file browser and transfers.

/// `name` inside the folder `dir`.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}

/// The folder holding `path`; the root is its own parent.
pub fn parent(path: &str) -> String {
    let path = path.trim_end_matches('/');
    match path.rsplit_once('/') {
        Some(("", _)) | None => "/".to_string(),
        Some((dir, _)) => dir.to_string(),
    }
}

/// The last part of `path`.
pub fn name(path: &str) -> &str {
    let path = path.trim_end_matches('/');
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// A name typed for a new or renamed file or folder, or why it can't be one.
pub fn check_name(text: &str) -> Result<&str, String> {
    let name = text.trim();
    match name {
        "" => Err("The name is empty".to_string()),
        "." | ".." => Err(format!("\u{201c}{name}\u{201d} can't be used as a name")),
        _ if name.contains('/') => Err("A name can't contain \u{201c}/\u{201d}".to_string()),
        _ => Ok(name),
    }
}

/// The folder in a shell's OSC 7 report (`file://host/path`, with `%XX` escapes).
pub fn from_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path = &rest[rest.find('/')?..];
    let mut bytes = Vec::with_capacity(path.len());
    let mut chars = path.bytes();
    while let Some(byte) = chars.next() {
        bytes.push(if byte == b'%' { hex_pair(chars.next()?, chars.next()?)? } else { byte });
    }
    String::from_utf8(bytes).ok()
}

fn hex_pair(high: u8, low: u8) -> Option<u8> {
    u8::from_str_radix(std::str::from_utf8(&[high, low]).ok()?, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_join_and_split() {
        assert_eq!(join("/srv/data", "a.txt"), "/srv/data/a.txt");
        assert_eq!(join("/", "etc"), "/etc");
        assert_eq!(parent("/srv/data/"), "/srv");
        assert_eq!(parent("/srv"), "/");
        assert_eq!(parent("/"), "/");
        assert_eq!(name("/srv/data/a.txt"), "a.txt");
        assert_eq!(name("/srv/data/"), "data");
    }

    #[test]
    fn shell_reports_give_folders() {
        assert_eq!(from_uri("file://box/srv/data/My%20Files").as_deref(), Some("/srv/data/My Files"));
        assert_eq!(from_uri("file:///srv").as_deref(), Some("/srv"));
        assert_eq!(from_uri("http://box/srv"), None);
        assert_eq!(from_uri("file://box/%zz"), None);
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(check_name(" notes "), Ok("notes"));
        assert!(check_name("..").is_err());
        assert!(check_name("a/b").is_err());
        assert!(check_name("").is_err());
    }
}
