//! Trusted RDP server certificates. Most RDP servers use a certificate they made themselves,
//! which nobody vouches for, so Hostdeck asks the first time and remembers the answer, as SSH
//! does with host keys. The file has one line per server: `host port fingerprint`, the
//! fingerprint being the certificate's SHA-256 in colon-separated hex (as FreeRDP shows it).

/// What the file says about a server's certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    Trusted,
    /// The server had another certificate; `line` (from 1) holds it.
    Changed {
        line: usize,
    },
    Unknown,
}

/// A SHA-256 digest as `AB:CD:…`.
pub fn fingerprint(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join(":")
}

/// Looks `server`'s certificate up in the file's text.
pub fn check(text: &str, (host, port): (&str, u16), fingerprint: &str) -> Check {
    let port = port.to_string();
    for (index, line) in text.lines().enumerate() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if let [h, p, f] = fields[..]
            && h.eq_ignore_ascii_case(host)
            && p == port
        {
            return if f.eq_ignore_ascii_case(fingerprint) {
                Check::Trusted
            } else {
                Check::Changed { line: index + 1 }
            };
        }
    }
    Check::Unknown
}

/// The line that trusts `server`'s certificate.
pub fn entry((host, port): (&str, u16), fingerprint: &str) -> String {
    format!("{host} {port} {fingerprint}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_are_colon_hex() {
        assert_eq!(fingerprint(&[0x0a, 0xff, 0x00]), "0A:FF:00");
    }

    #[test]
    fn servers_are_found_by_name_and_port() {
        let text = format!("# comment\n{}{}", entry(("win", 3389), "AA:BB"), entry(("::1", 3390), "CC"));
        assert_eq!(check(&text, ("WIN", 3389), "aa:bb"), Check::Trusted);
        assert_eq!(check(&text, ("win", 3389), "AA:BC"), Check::Changed { line: 2 });
        assert_eq!(check(&text, ("::1", 3390), "CC"), Check::Trusted);
        assert_eq!(check(&text, ("win", 3390), "AA:BB"), Check::Unknown);
    }
}
