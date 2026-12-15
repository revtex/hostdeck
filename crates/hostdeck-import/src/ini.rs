//! INI-style text as MobaXterm, Remmina and PuTTY write it: `[section]` lines and `key=value`
//! lines. Lines before the first section belong to a section with an empty name; blank lines,
//! comments (`#`, `;`) and lines without `=` are passed over.

/// One `[section]` and its `key=value` lines, in file order, trimmed.
#[derive(Debug, Default)]
pub(crate) struct Section {
    pub name: String,
    pub entries: Vec<(String, String)>,
}

impl Section {
    fn named(name: &str) -> Section {
        Section { name: name.to_string(), entries: Vec::new() }
    }

    /// The first value of `key`, if it has one that isn't empty.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }
}

/// The sections of the text; the first one is the unnamed one.
pub(crate) fn parse(text: &str) -> Vec<Section> {
    let mut sections = vec![Section::named("")];
    for line in text.lines().map(str::trim) {
        if line.starts_with(['#', ';']) {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push(Section::named(name.trim()));
        } else if let (Some((key, value)), Some(section)) = (line.split_once('='), sections.last_mut()) {
            section.entries.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_entries_are_read_in_order() {
        let sections = parse("top=1\r\n# note=no\n\n[One]\na = b=c\nnothing\n[ Two ]\nempty=\n");
        let names: Vec<_> = sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["", "One", "Two"]);
        assert_eq!(sections[0].get("top"), Some("1"));
        assert_eq!(sections[1].get("a"), Some("b=c"));
        assert_eq!(sections[1].entries.len(), 1);
        assert_eq!(sections[2].get("empty"), None);
    }
}
