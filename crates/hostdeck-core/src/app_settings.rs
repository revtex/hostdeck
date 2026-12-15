//! The app's own preferences (not connections): look, terminal font and scrollback.

use serde::{Deserialize, Serialize};

/// Light, dark, or whatever the desktop uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    System,
    Light,
    Dark,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::System, Style::Light, Style::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Style::System => "Follow the desktop",
            Style::Light => "Light",
            Style::Dark => "Dark",
        }
    }
}

/// Lines kept above the screen: at least this many…
pub const MIN_SCROLLBACK: u32 = 100;
/// …and at most this many.
pub const MAX_SCROLLBACK: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppSettings {
    pub style: Style,
    /// A Pango font description, such as "Monospace 11".
    pub font: String,
    pub scrollback: u32,
    /// Copy text to the clipboard as soon as it is selected.
    pub copy_on_select: bool,
    /// The proxy SSH connections use unless they set their own (see `Settings::proxy`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            style: Style::System,
            font: "Monospace 11".into(),
            scrollback: 10_000,
            copy_on_select: false,
            proxy: None,
        }
    }
}

impl AppSettings {
    /// The same settings with every value in its allowed range.
    pub fn sanitised(mut self) -> AppSettings {
        self.scrollback = self.scrollback.clamp(MIN_SCROLLBACK, MAX_SCROLLBACK);
        if self.font.trim().is_empty() {
            self.font = AppSettings::default().font;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitised_keeps_values_in_range() {
        let s = AppSettings { scrollback: 5, font: " ".into(), ..AppSettings::default() }.sanitised();
        assert_eq!((s.scrollback, s.font.as_str()), (MIN_SCROLLBACK, "Monospace 11"));
        assert_eq!(
            AppSettings { scrollback: u32::MAX, ..AppSettings::default() }.sanitised().scrollback,
            MAX_SCROLLBACK
        );
    }

    #[test]
    fn styles_have_labels() {
        assert!(Style::ALL.iter().all(|s| !s.label().is_empty()));
    }
}
