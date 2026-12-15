//! The 16 ANSI colours terminals use. The background and text colours come from the window's
//! style (so they follow libadwaita and the Legion theme); these fill in the rest.

/// Black, red, green, yellow, blue, magenta, cyan, white, then their bright versions.
pub type AnsiPalette = [&'static str; 16];

/// Colours that read well on a dark background.
pub const DARK: AnsiPalette = [
    "#1c1f25", "#e5484d", "#6ee7b7", "#ffc861", "#60a5fa", "#c084fc", "#4cd4d4", "#c9d0d9", //
    "#5b6371", "#ff6b61", "#a7f3d0", "#ffd98f", "#93c5fd", "#dac6fb", "#8fe0e0", "#f2f4f7",
];

/// Colours that read well on a light background.
pub const LIGHT: AnsiPalette = [
    "#1c1f25", "#c4372f", "#1f7a4f", "#9a6700", "#1d5fbf", "#8a3fd1", "#0f7f86", "#a3abb6", //
    "#5b6371", "#d94a41", "#2f9e6e", "#c98a1a", "#3b82c4", "#9a7fd1", "#1e9aa3", "#e6eaef",
];

/// Whether a colour (red, green, blue from 0 to 1) is light, by its relative luminance.
/// Light text means a dark background, whatever the theme claims.
pub fn is_light(rgb: (f32, f32, f32)) -> bool {
    0.2126 * rgb.0 + 0.7152 * rgb.1 + 0.0722 * rgb.2 > 0.5
}

/// The palette for a dark or light background.
pub fn palette(dark: bool) -> &'static AnsiPalette {
    if dark { &DARK } else { &LIGHT }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_hex(c: &str) -> bool {
        c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
    }

    #[test]
    fn palettes_are_sixteen_hex_colours() {
        assert!(DARK.iter().chain(LIGHT.iter()).all(|c| is_hex(c)));
        assert_eq!(palette(true)[1], DARK[1]);
        assert_eq!(palette(false)[1], LIGHT[1]);
    }

    #[test]
    fn light_and_dark_text() {
        assert!(is_light((0.95, 0.96, 0.97)));
        assert!(!is_light((0.1, 0.1, 0.12)));
        assert!(!is_light((1.0, 0.0, 0.0)));
    }
}
