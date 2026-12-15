//! Text helpers the importers share: reading a file's bytes as text, and writing a jump host.

/// The text of a file other tools wrote, whatever its encoding: UTF-8 (with or without a byte
/// order mark), UTF-16 with a byte order mark (Windows' registry exports), or else
/// Windows-1252 (MobaXterm). Bytes that can't be read become U+FFFD; this never fails.
pub fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(b"\xFF\xFE") {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(b"\xFE\xFF") {
        return utf16(rest, u16::from_be_bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|b| windows_1252(*b)).collect(),
    }
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|pair| unit(*pair));
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// Windows-1252 differs from Latin-1 only in 0x80 to 0x9F.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2C6}',
    '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}', '\u{90}', '\u{2018}',
    '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2DC}', '\u{2122}', '\u{161}',
    '\u{203A}', '\u{153}', '\u{9D}', '\u{17E}', '\u{178}',
];

fn windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => CP1252_HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// A jump host as Hostdeck writes it, `[user@]host[:port]`, with an IPv6 host in brackets.
/// Empty parts are left out.
pub(crate) fn address(user: &str, host: &str, port: &str) -> String {
    let user = if user.is_empty() { String::new() } else { format!("{user}@") };
    let host = if host.contains(':') { format!("[{host}]") } else { host.to_string() };
    let port = if port.is_empty() { String::new() } else { format!(":{port}") };
    format!("{user}{host}{port}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_encoding_is_read() {
        assert_eq!(decode("plain é".as_bytes()), "plain é");
        assert_eq!(decode(b"\xEF\xBB\xBFbom"), "bom");
        assert_eq!(decode(b"\xFF\xFEh\0i\0"), "hi");
        assert_eq!(decode(b"\xFE\xFF\0h\0i"), "hi");
        assert_eq!(decode(b"\x80 caf\xE9"), "\u{20AC} café");
        assert_eq!(decode(b"\xFF\xFE\x00\xD8"), "\u{FFFD}");
    }

    #[test]
    fn addresses_leave_out_empty_parts() {
        assert_eq!(address("me", "gw", "2222"), "me@gw:2222");
        assert_eq!(address("", "gw", ""), "gw");
        assert_eq!(address("", "fe80::1", "22"), "[fe80::1]:22");
    }
}
