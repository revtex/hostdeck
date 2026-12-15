//! A key's fingerprint as a picture: OpenSSH's "drunken bishop" walk over a 17 by 9 field (the
//! randomart `ssh-keygen -lv` prints), so two keys look different at a glance and the picture
//! matches what OpenSSH shows for the same key.

/// The field's size, as OpenSSH draws it.
pub const WIDTH: usize = 17;
pub const HEIGHT: usize = 9;
/// Where the walk started and ended, marked in the field instead of a count.
pub const START: u8 = 15;
pub const END: u8 = 16;
/// The most visits a cell counts.
pub const MOST: u8 = 14;
/// OpenSSH's symbol for each value, for the text form.
const SYMBOLS: &[u8; 17] = b" .o+=*BOX@%&#/^SE";

/// The field for the raw fingerprint `digest`: rows of visit counts (0 to [`MOST`]), with
/// [`START`] and [`END`] where the walk began and finished.
pub fn randomart(digest: &[u8]) -> [[u8; WIDTH]; HEIGHT] {
    let mut field = [[0u8; WIDTH]; HEIGHT];
    let (mut x, mut y) = (WIDTH / 2, HEIGHT / 2);
    for byte in digest {
        for step in 0..4 {
            let bits = byte >> (step * 2);
            x = if bits & 1 == 1 { (x + 1).min(WIDTH - 1) } else { x.saturating_sub(1) };
            y = if bits & 2 == 2 { (y + 1).min(HEIGHT - 1) } else { y.saturating_sub(1) };
            let cell = &mut field[y][x];
            *cell = (*cell + 1).min(MOST);
        }
    }
    field[HEIGHT / 2][WIDTH / 2] = START;
    field[y][x] = END;
    field
}

/// The field as OpenSSH writes it inside its frame, one line per row.
pub fn text(field: &[[u8; WIDTH]; HEIGHT]) -> Vec<String> {
    let symbol = |value: &u8| char::from(SYMBOLS[usize::from(*value).min(SYMBOLS.len() - 1)]);
    field.iter().map(|row| row.iter().map(symbol).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_matches_ssh_keygen() {
        // `ssh-keygen -lv -E sha256` for a test key (SHA256:UCUiLr7Pjs9w…).
        let digest = [
            80, 37, 34, 46, 190, 207, 142, 207, 112, 20, 82, 76, 12, 28, 139, 129, 205, 205, 174, 215, 84,
            223, 142, 14, 129, 67, 56, 231, 6, 79, 112, 132,
        ];
        let expected = [
            "o+oO==+ o..      ",
            ".o++Eo+o..       ",
            ". +.oO.o . .     ",
            " . o..B.. . .    ",
            "  ...+ .S. o     ",
            "  .o. . . . .    ",
            "  o..    o       ",
            "   B      .      ",
            "  .o*            ",
        ];
        assert_eq!(text(&randomart(&digest)), expected);
    }
}
