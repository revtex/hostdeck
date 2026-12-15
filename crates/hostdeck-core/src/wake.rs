//! Wake-on-LAN: the "magic packet" that wakes a sleeping computer, where it is sent, and which
//! port shows that the computer is up. Sending and waiting happen in `hostdeck-term`.

use crate::model::{Protocol, Settings};

/// Where the packet goes when no broadcast address is set: everyone on this network, port 9.
pub const DEFAULT_BROADCAST: (&str, u16) = ("255.255.255.255", 9);

/// How to wake a connection's computer before connecting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WakePlan {
    /// The MAC address as typed, for the status line.
    pub mac: String,
    pub packet: Vec<u8>,
    /// The broadcast address and port the packet is sent to.
    pub broadcast: (String, u16),
    /// The host and port that answer once it is up; none when the connection goes through a
    /// jump host or proxy, which this computer can't see past.
    pub probe: Option<(String, u16)>,
}

/// The plan for a connection, none when it has no MAC address, or what is wrong.
pub fn plan(protocol: Protocol, settings: &Settings) -> Result<Option<WakePlan>, String> {
    let Some(mac_text) = settings.wake_mac.as_deref().map(str::trim).filter(|m| !m.is_empty()) else {
        return Ok(None);
    };
    Ok(Some(WakePlan {
        mac: mac_text.to_string(),
        packet: magic_packet(mac(mac_text)?),
        broadcast: broadcast(settings.wake_broadcast.as_deref())?,
        probe: probe(protocol, settings),
    }))
}

/// A MAC address written as six pairs of hex digits, with `:`, `-` or nothing between them.
pub fn mac(text: &str) -> Result<[u8; 6], String> {
    let digits: String = text.trim().chars().filter(|c| !matches!(c, ':' | '-')).collect();
    let wrong = || format!("\u{201c}{text}\u{201d} isn\u{2019}t a MAC address, such as 00:11:22:aa:bb:cc");
    if digits.len() != 12 {
        return Err(wrong());
    }
    let mut bytes = [0u8; 6];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte =
            u8::from_str_radix(digits.get(i * 2..i * 2 + 2).ok_or_else(wrong)?, 16).map_err(|_| wrong())?;
    }
    Ok(bytes)
}

/// Six 0xff bytes, then the MAC address sixteen times.
pub fn magic_packet(mac: [u8; 6]) -> Vec<u8> {
    let mut packet = vec![0xff; 6];
    (0..16).for_each(|_| packet.extend_from_slice(&mac));
    packet
}

/// `address[:port]`, or the default when empty.
pub fn broadcast(text: Option<&str>) -> Result<(String, u16), String> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok((DEFAULT_BROADCAST.0.to_string(), DEFAULT_BROADCAST.1));
    };
    match text.rsplit_once(':') {
        None => Ok((text.to_string(), DEFAULT_BROADCAST.1)),
        Some((address, port)) => match port.parse::<u16>() {
            Ok(port) if port > 0 && !address.is_empty() => Ok((address.to_string(), port)),
            _ => Err(format!("\u{201c}{text}\u{201d} isn\u{2019}t a broadcast address[:port]")),
        },
    }
}

/// The host and port to watch, when the connection goes there directly.
fn probe(protocol: Protocol, settings: &Settings) -> Option<(String, u16)> {
    let through = [&settings.jump, &settings.proxy]
        .into_iter()
        .flatten()
        .any(|t| t.trim() != "none" && !t.trim().is_empty());
    let host = settings.host.as_deref().map(str::trim).filter(|h| !h.is_empty() && !through)?;
    Some((host.to_string(), settings.port.or(protocol.default_port())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_addresses_in_any_common_form() {
        let want = [0x00, 0x11, 0x22, 0xaa, 0xbb, 0xcc];
        assert_eq!(mac("00:11:22:aa:bb:cc"), Ok(want));
        assert_eq!(mac(" 00-11-22-AA-BB-CC "), Ok(want));
        assert_eq!(mac("001122aabbcc"), Ok(want));
        assert!(
            mac("00:11:22:aa:bb").is_err()
                && mac("00:11:22:aa:bb:zz").is_err()
                && mac("é0112233445").is_err()
        );
    }

    #[test]
    fn the_packet_repeats_the_address() {
        let packet = magic_packet([1, 2, 3, 4, 5, 6]);
        assert_eq!(packet.len(), 102);
        assert_eq!(&packet[..6], &[0xff; 6]);
        assert_eq!(&packet[96..], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn broadcast_defaults_and_ports() {
        assert_eq!(broadcast(None), Ok(("255.255.255.255".into(), 9)));
        assert_eq!(broadcast(Some("192.168.1.255")), Ok(("192.168.1.255".into(), 9)));
        assert_eq!(broadcast(Some("192.168.1.255:7")), Ok(("192.168.1.255".into(), 7)));
        assert!(broadcast(Some("192.168.1.255:x")).is_err() && broadcast(Some(":7")).is_err());
    }

    #[test]
    fn plans_probe_only_direct_connections() {
        let mut s = Settings { host: Some("nas".into()), ..Settings::default() };
        assert_eq!(plan(Protocol::Ssh, &s), Ok(None));
        s.wake_mac = Some("00:11:22:33:44:55".into());
        let made = plan(Protocol::Rdp, &s).unwrap().unwrap();
        assert_eq!((made.probe, made.packet.len()), (Some(("nas".into(), 3389)), 102));
        s.jump = Some("bastion".into());
        assert_eq!(plan(Protocol::Ssh, &s).unwrap().unwrap().probe, None);
        s.wake_mac = Some("nope".into());
        assert!(plan(Protocol::Ssh, &s).is_err());
    }
}
