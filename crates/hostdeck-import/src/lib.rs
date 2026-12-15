//! Hostdeck import: parsers that turn other tools' files into connections. They take the
//! file's text and return connections without ids (the store gives them ids). No I/O here:
//! the caller reads the files ([`decode`] turns their bytes into text) and decides where the
//! connections go. Saved passwords and passphrases are never imported, only reported.

pub mod asbru;
mod ini;
pub mod mobaxterm;
pub mod putty;
pub mod remmina;
pub mod ssh_config;
mod text;
mod tree;

pub use text::decode;
pub use tree::ImportedTree;

/// The other connection managers whose saved connections can be imported as a folder tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Ásbrú Connection Manager's `asbru.yml`, or a `.yml` it exported.
    Asbru,
    /// MobaXterm's exported `.mxtsessions`, or the bookmarks in `MobaXterm.ini`.
    MobaXterm,
    /// Remmina's `.remmina` files, one connection each.
    Remmina,
    /// PuTTY's saved sessions: files from `~/.putty/sessions`, or a Windows registry export.
    Putty,
}

impl Format {
    /// Every format, in the order menus show them.
    pub const ALL: [Format; 4] = [Format::Asbru, Format::MobaXterm, Format::Remmina, Format::Putty];

    /// The tool's name.
    pub fn label(self) -> &'static str {
        match self {
            Format::Asbru => "Ásbrú Connection Manager",
            Format::MobaXterm => "MobaXterm",
            Format::Remmina => "Remmina",
            Format::Putty => "PuTTY",
        }
    }
}

/// Whether a format takes a file's text.
type Takes = fn(&str) -> bool;

/// Which file names and texts each format takes, by file name extension.
const BY_EXTENSION: [(&str, Format, Takes); 6] = [
    ("yml", Format::Asbru, asbru::looks_like),
    ("yaml", Format::Asbru, asbru::looks_like),
    ("mxtsessions", Format::MobaXterm, |_| true),
    ("ini", Format::MobaXterm, mobaxterm::looks_like),
    ("remmina", Format::Remmina, |_| true),
    ("reg", Format::Putty, putty::looks_like_registry),
];

/// Which tool wrote a file, from its name and text; `None` when it isn't one of these.
/// PuTTY's session files have no extension of their own, so any name with session lines
/// (`HostName=` and `Protocol=`) counts; so does any file with a `[remmina]` section.
pub fn detect(file_name: &str, text: &str) -> Option<Format> {
    let extension = std::path::Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let by_extension = BY_EXTENSION.iter().find(|(e, _, takes)| *e == extension && takes(text));
    by_extension.map(|(_, format, _)| *format).or_else(|| by_content(text))
}

fn by_content(text: &str) -> Option<Format> {
    if putty::looks_like_session(text) {
        Some(Format::Putty)
    } else if remmina::looks_like(text) {
        Some(Format::Remmina)
    } else {
        None
    }
}

/// Reads files of one format, as `(file name, text)` pairs, into one tree. Folders with the
/// same name are merged, so several Remmina or PuTTY files make one import.
pub fn import(format: Format, files: &[(String, String)]) -> ImportedTree {
    let mut tree = ImportedTree::default();
    for (name, text) in files {
        tree.merge(import_one(format, (name, text)));
    }
    tree
}

fn import_one(format: Format, (name, text): (&str, &str)) -> ImportedTree {
    match format {
        Format::Asbru => asbru::parse(text),
        Format::MobaXterm => mobaxterm::parse(text),
        Format::Remmina => remmina::parse(name, text),
        Format::Putty => putty::parse(name, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_are_told_apart() {
        let asbru = "---\nenvironments:\n  __PAC__ROOT__:\n    name: root\n";
        assert_eq!(detect("asbru.yml", asbru), Some(Format::Asbru));
        assert_eq!(detect("other.yaml", "key: value\n"), None);
        assert_eq!(detect("All.MXTSESSIONS", ""), Some(Format::MobaXterm));
        assert_eq!(detect("MobaXterm.ini", "[Bookmarks]\nSubRep=\n"), Some(Format::MobaXterm));
        assert_eq!(detect("other.ini", "[Misc]\n"), None);
        assert_eq!(detect("web.remmina", ""), Some(Format::Remmina));
        assert_eq!(detect("1234.txt", "[remmina]\nname=a\n"), Some(Format::Remmina));
        let reg = "[HKEY_CURRENT_USER\\Software\\SimonTatham\\PuTTY\\Sessions\\a]\n";
        assert_eq!(detect("putty.reg", reg), Some(Format::Putty));
        assert_eq!(detect("web.example.com", "HostName=web\nProtocol=ssh\n"), Some(Format::Putty));
        assert_eq!(detect("notes", "hello"), None);
    }

    #[test]
    fn several_files_make_one_tree() {
        let files = [
            ("a.remmina".to_string(), "[remmina]\nname=a\nprotocol=SSH\nserver=a\ngroup=Lab\n".to_string()),
            ("b.remmina".to_string(), "[remmina]\nname=b\nprotocol=VNC\nserver=b\ngroup=Lab\n".to_string()),
        ];
        let tree = import(Format::Remmina, &files);
        assert_eq!(tree.root.folders.len(), 1);
        assert_eq!(tree.connection_count(), 2);
        assert!(Format::ALL.iter().all(|f| !f.label().is_empty()));
    }
}
