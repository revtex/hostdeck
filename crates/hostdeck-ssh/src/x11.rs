//! X11 forwarding: which display windows go to, its access cookie, and swapping the made-up
//! cookie the server's programs present for the real one before joining them to the display.
//! The real cookie never leaves this computer.

use std::path::PathBuf;

use russh::Channel;
use russh::client::Msg;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, UnixStream};

use hostdeck_core::naming;

use crate::error::Failure;

/// The one X11 authorisation scheme forwarded.
pub const COOKIE_NAME: &str = "MIT-MAGIC-COOKIE-1";
const UNIX_DIR: &str = "/tmp/.X11-unix";
const TCP_BASE: u16 = 6000;
const FAMILY_LOCAL: u16 = 256;
const FAMILY_WILD: u16 = 65535;
/// The fixed part of a client's first message, before the cookie's name and data.
const SETUP_HEAD: usize = 12;

#[derive(Debug, PartialEq, Eq)]
pub enum Socket {
    Unix(PathBuf),
    Tcp(String, u16),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Display {
    pub socket: Socket,
    pub number: u32,
    pub screen: u32,
}

/// `:0`, `:1.0`, `unix:0` or `host:10.0`.
pub fn parse_display(text: &str) -> Option<Display> {
    let (host, rest) = text.rsplit_once(':')?;
    let (number, screen) = rest.split_once('.').unwrap_or((rest, "0"));
    let (number, screen) = (number.parse::<u32>().ok()?, screen.parse::<u32>().ok()?);
    let socket = match host {
        "" | "unix" => Socket::Unix(PathBuf::from(format!("{UNIX_DIR}/X{number}"))),
        host => Socket::Tcp(host.to_string(), TCP_BASE.checked_add(u16::try_from(number).ok()?)?),
    };
    Some(Display { socket, number, screen })
}

impl Display {
    /// The display's cookie in an Xauthority file's bytes, if it has one.
    pub fn cookie_in(&self, xauthority: &[u8], hostname: &str) -> Option<Vec<u8>> {
        let number = self.number.to_string().into_bytes();
        let local = matches!(self.socket, Socket::Unix(_));
        let fits = |e: &Entry| {
            let host = e.family == FAMILY_WILD
                || !local
                || (e.family == FAMILY_LOCAL && e.address == hostname.as_bytes());
            host && e.number == number && e.name == COOKIE_NAME.as_bytes()
        };
        entries(xauthority).into_iter().find(fits).map(|e| e.data)
    }
}

struct Entry {
    family: u16,
    address: Vec<u8>,
    number: Vec<u8>,
    name: Vec<u8>,
    data: Vec<u8>,
}

/// Every whole entry; a damaged end is ignored.
fn entries(bytes: &[u8]) -> Vec<Entry> {
    let mut at = 0;
    let mut found = Vec::new();
    while let Some(entry) = entry(bytes, &mut at) {
        found.push(entry);
    }
    found
}

fn entry(bytes: &[u8], at: &mut usize) -> Option<Entry> {
    let family = u16::from_be_bytes(bytes.get(*at..*at + 2)?.try_into().ok()?);
    *at += 2;
    let mut next = || field(bytes, at);
    Some(Entry { family, address: next()?, number: next()?, name: next()?, data: next()? })
}

fn field(bytes: &[u8], at: &mut usize) -> Option<Vec<u8>> {
    let len = usize::from(u16::from_be_bytes(bytes.get(*at..*at + 2)?.try_into().ok()?));
    let value = bytes.get(*at + 2..*at + 2 + len)?.to_vec();
    *at += 2 + len;
    Some(value)
}

/// Length rounded up to whole 4-byte units, as X11 pads its strings.
fn padded(len: usize) -> usize {
    len.div_ceil(4) * 4
}

/// How the two 16-bit numbers at `at` are stored: the first byte says big- or little-endian.
fn number_at(setup: &[u8], at: usize) -> usize {
    let bytes = [setup[at], setup[at + 1]];
    usize::from(if setup[0] == b'B' { u16::from_be_bytes(bytes) } else { u16::from_le_bytes(bytes) })
}

/// The whole first message's length, from its fixed part.
pub fn setup_len(head: &[u8; SETUP_HEAD]) -> usize {
    SETUP_HEAD + padded(number_at(head, 6)) + padded(number_at(head, 8))
}

/// The made-up cookie the server's programs get, and the display's real one (if it has one).
pub struct Cookies {
    pub fake: Vec<u8>,
    pub real: Option<Vec<u8>>,
}

impl Cookies {
    /// The first message with the made-up cookie replaced by the real one (or by none, when
    /// the display has no cookie). Any other cookie is refused.
    pub fn swap(&self, setup: &[u8]) -> Result<Vec<u8>, Failure> {
        let (name_len, data_len) = (number_at(setup, 6), number_at(setup, 8));
        let name = setup.get(SETUP_HEAD..SETUP_HEAD + name_len);
        let data_at = SETUP_HEAD + padded(name_len);
        let data = setup.get(data_at..data_at + data_len);
        if name != Some(COOKIE_NAME.as_bytes()) || data != Some(&self.fake[..]) {
            return Err("X11: a remote program sent the wrong cookie, so its window was refused".into());
        }
        let real = self.real.as_deref();
        let (name, data) = real.map_or((&b""[..], &b""[..]), |real| (COOKIE_NAME.as_bytes(), real));
        Ok(setup_with(&setup[..6], (name, data)))
    }
}

/// A first message from its first six bytes and a cookie's name and data.
fn setup_with(start: &[u8], (name, data): (&[u8], &[u8])) -> Vec<u8> {
    let mut out = start.to_vec();
    out.extend(lengths(start[0], [name.len(), data.len()]));
    out.extend([0, 0]);
    for part in [name, data] {
        out.extend(part);
        out.resize(padded(out.len()), 0);
    }
    out
}

fn lengths(order: u8, [name, data]: [usize; 2]) -> Vec<u8> {
    let encode = |n: usize| {
        let n = u16::try_from(n).unwrap_or(u16::MAX);
        if order == b'B' { n.to_be_bytes() } else { n.to_le_bytes() }
    };
    [encode(name), encode(data)].concat()
}

/// The display remote windows go to, and the cookies on both sides.
pub struct Forwarding {
    display: Display,
    cookies: Cookies,
}

impl Forwarding {
    /// Forwarding to `$DISPLAY`, or why there is none.
    pub fn from_env() -> Result<Forwarding, String> {
        let text = std::env::var("DISPLAY").map_err(|_| "no X display is set (DISPLAY)".to_string())?;
        let display = parse_display(&text).ok_or_else(|| format!("can't understand DISPLAY={text}"))?;
        let xauthority = std::fs::read(xauthority_path()).unwrap_or_default();
        let hostname = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        let real = display.cookie_in(&xauthority, hostname.trim());
        Ok(Forwarding { display, cookies: Cookies { fake: random_cookie()?, real } })
    }

    /// The cookie (as hex) and screen to ask the server for.
    pub fn request(&self) -> (String, u32) {
        (self.cookies.fake.iter().map(|b| format!("{b:02x}")).collect(), self.display.screen)
    }
}

fn xauthority_path() -> PathBuf {
    std::env::var_os("XAUTHORITY").map_or_else(|| naming::home().join(".Xauthority"), PathBuf::from)
}

fn random_cookie() -> Result<Vec<u8>, String> {
    let mut cookie = vec![0u8; 16];
    let mut random = std::fs::File::open("/dev/urandom").map_err(|e| e.to_string())?;
    std::io::Read::read_exact(&mut random, &mut cookie).map_err(|e| e.to_string())?;
    Ok(cookie)
}

/// Joins one remote window to the display.
pub async fn relay(channel: Channel<Msg>, forwarding: &Forwarding) -> Result<(), Failure> {
    let mut remote = channel.into_stream();
    let mut head = [0u8; SETUP_HEAD];
    remote.read_exact(&mut head).await?;
    let mut setup = head.to_vec();
    setup.resize(setup_len(&head), 0);
    remote.read_exact(&mut setup[SETUP_HEAD..]).await?;
    let setup = forwarding.cookies.swap(&setup)?;
    let failed =
        |e: std::io::Error| Failure(format!("X11: couldn't reach the display: {}", Failure::from(e)));
    match &forwarding.display.socket {
        Socket::Unix(path) => join(remote, (UnixStream::connect(path).await.map_err(failed)?, setup)).await,
        Socket::Tcp(host, port) => {
            join(remote, (TcpStream::connect((host.as_str(), *port)).await.map_err(failed)?, setup)).await
        }
    }
}

/// Sends the first message on, then copies both ways.
async fn join<A, B>(mut remote: A, (mut display, setup): (B, Vec<u8>)) -> Result<(), Failure>
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    display.write_all(&setup).await?;
    let _ = tokio::io::copy_bidirectional(&mut remote, &mut display).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_are_parsed() {
        let local = parse_display(":1").unwrap();
        assert_eq!(
            (local.socket, local.number, local.screen),
            (Socket::Unix("/tmp/.X11-unix/X1".into()), 1, 0)
        );
        let remote = parse_display("localhost:10.2").unwrap();
        assert_eq!((remote.socket, remote.screen), (Socket::Tcp("localhost".into(), 6010), 2));
        assert!(parse_display("wayland-0").is_none());
        assert!(parse_display(":x").is_none());
    }

    fn xauth_entry(family: u16, address: &str, number: &str, data: &[u8]) -> Vec<u8> {
        let mut out = family.to_be_bytes().to_vec();
        for part in [address.as_bytes(), number.as_bytes(), COOKIE_NAME.as_bytes(), data] {
            out.extend((part.len() as u16).to_be_bytes());
            out.extend(part);
        }
        out
    }

    #[test]
    fn the_cookie_for_this_host_and_display_is_found() {
        let file =
            [xauth_entry(FAMILY_LOCAL, "other", "0", b"no"), xauth_entry(FAMILY_LOCAL, "box", "0", b"yes")]
                .concat();
        let display = parse_display(":0").unwrap();
        assert_eq!(display.cookie_in(&file, "box"), Some(b"yes".to_vec()));
        assert_eq!(parse_display(":1").unwrap().cookie_in(&file, "box"), None);
        let wild = xauth_entry(FAMILY_WILD, "", "0", b"any");
        assert_eq!(display.cookie_in(&wild, "elsewhere"), Some(b"any".to_vec()));
        assert_eq!(display.cookie_in(&file[..10], "box"), None);
    }

    fn setup(order: u8, cookie: (&[u8], &[u8])) -> Vec<u8> {
        setup_with(&[order, 0, 0, 11, 0, 0], cookie)
    }

    #[test]
    fn the_fake_cookie_is_swapped_for_the_real_one() {
        let (fake, real) = (vec![7u8; 16], vec![9u8; 16]);
        let name = COOKIE_NAME.as_bytes();
        for order in *b"Bl" {
            let sent = setup(order, (name, &fake));
            assert_eq!(sent.len(), 12 + 20 + 16);
            assert_eq!(setup_len(sent[..12].try_into().unwrap()), sent.len());
            let cookies = Cookies { fake: fake.clone(), real: Some(real.clone()) };
            assert_eq!(cookies.swap(&sent).unwrap(), setup(order, (name, &real)));
            let no_cookie = Cookies { fake: fake.clone(), real: None };
            assert_eq!(no_cookie.swap(&sent).unwrap(), setup(order, (b"", b"")));
            assert!(no_cookie.swap(&setup(order, (name, &[1u8; 16]))).is_err());
        }
    }
}
