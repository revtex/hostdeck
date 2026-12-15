//! The Telnet protocol (RFC 854) without any I/O: it splits what the server sends into screen
//! bytes and option talk, answers the options, and escapes what the user types. It agrees to
//! binary mode, echo and suppress-go-ahead from the server, and offers the window size (NAWS)
//! and terminal type; everything else is refused.

/// Interpret As Command.
const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
/// Subnegotiation begin and end.
const SB: u8 = 250;
const SE: u8 = 240;

const BINARY: u8 = 0;
const ECHO: u8 = 1;
const SGA: u8 = 3;
const TTYPE: u8 = 24;
const NAWS: u8 = 31;
/// The terminal-type subnegotiation's "send" and "is".
const TTYPE_SEND: u8 = 1;
const TTYPE_IS: u8 = 0;

/// The terminal type reported to the server.
pub const TERMINAL_TYPE: &str = "XTERM-256COLOR";

/// Options the server may turn on at its end.
const THEIRS: [u8; 3] = [BINARY, ECHO, SGA];
/// Options this end turns on when asked.
const OURS: [u8; 4] = [BINARY, SGA, TTYPE, NAWS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Parse {
    Data,
    /// After a carriage return: a following NUL is dropped.
    Return,
    Iac,
    /// After `IAC WILL|WONT|DO|DONT`, waiting for the option.
    Verb(u8),
    Sub,
    SubIac,
}

/// What came out of the server's bytes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Received {
    /// For the terminal.
    pub screen: Vec<u8>,
    /// For the server: answers to its options.
    pub reply: Vec<u8>,
}

/// One connection's protocol state.
pub struct Telnet {
    parse: Parse,
    /// Options on at the server's end and at ours, by option number.
    theirs: [bool; 256],
    ours: [bool; 256],
    sub: Vec<u8>,
    size: (u16, u16),
}

impl Default for Telnet {
    fn default() -> Telnet {
        Telnet {
            parse: Parse::Data,
            theirs: [false; 256],
            ours: [false; 256],
            sub: Vec::new(),
            size: (80, 24),
        }
    }
}

impl Telnet {
    /// Splits the server's bytes into screen bytes and the answers it needs.
    pub fn receive(&mut self, bytes: &[u8]) -> Received {
        let mut out = Received::default();
        for &byte in bytes {
            self.parse = self.step(byte, &mut out);
        }
        out
    }

    fn step(&mut self, byte: u8, out: &mut Received) -> Parse {
        match (self.parse, byte) {
            (Parse::Data | Parse::Return, _) => self.data(byte, out),
            (Parse::Iac, _) => self.command(byte, out),
            (Parse::Verb(verb), option) => {
                self.negotiate((verb, option), &mut out.reply);
                Parse::Data
            }
            (Parse::Sub, IAC) => Parse::SubIac,
            (Parse::Sub, _) => self.collect(byte),
            (Parse::SubIac, SE) => self.subnegotiated(&mut out.reply),
            (Parse::SubIac, _) => self.collect(byte),
        }
    }

    /// A byte of text, or the start of a command.
    fn data(&self, byte: u8, out: &mut Received) -> Parse {
        match (self.parse, byte) {
            (_, IAC) => Parse::Iac,
            (Parse::Return, 0) => Parse::Data,
            (_, b'\r') if !self.theirs[BINARY as usize] => {
                out.screen.push(byte);
                Parse::Return
            }
            _ => {
                out.screen.push(byte);
                Parse::Data
            }
        }
    }

    fn command(&mut self, byte: u8, out: &mut Received) -> Parse {
        match byte {
            IAC => {
                out.screen.push(IAC);
                Parse::Data
            }
            WILL | WONT | DO | DONT => Parse::Verb(byte),
            SB => {
                self.sub.clear();
                Parse::Sub
            }
            _ => Parse::Data,
        }
    }

    fn collect(&mut self, byte: u8) -> Parse {
        if self.sub.len() < 512 {
            self.sub.push(byte);
        }
        Parse::Sub
    }

    /// Answers `IAC verb option`, changing state only when it really changes, so the two ends
    /// can't loop.
    fn negotiate(&mut self, (verb, option): (u8, u8), reply: &mut Vec<u8>) {
        let index = option as usize;
        match verb {
            WILL => self.offered(option, reply),
            WONT if self.theirs[index] => {
                self.theirs[index] = false;
                reply.extend([IAC, DONT, option]);
            }
            DO => self.asked_to_do(option, reply),
            DONT if self.ours[index] => {
                self.ours[index] = false;
                reply.extend([IAC, WONT, option]);
            }
            _ => {}
        }
    }

    /// The server will turn `option` on at its end.
    fn offered(&mut self, option: u8, reply: &mut Vec<u8>) {
        if !THEIRS.contains(&option) {
            reply.extend([IAC, DONT, option]);
        } else if !self.theirs[option as usize] {
            self.theirs[option as usize] = true;
            reply.extend([IAC, DO, option]);
        }
    }

    fn asked_to_do(&mut self, option: u8, reply: &mut Vec<u8>) {
        if !OURS.contains(&option) {
            return reply.extend([IAC, WONT, option]);
        }
        if !self.ours[option as usize] {
            self.ours[option as usize] = true;
            reply.extend([IAC, WILL, option]);
        }
        if option == NAWS {
            reply.extend(self.window_size());
        }
    }

    fn subnegotiated(&mut self, reply: &mut Vec<u8>) -> Parse {
        if self.sub == [TTYPE, TTYPE_SEND] && self.ours[TTYPE as usize] {
            reply.extend([IAC, SB, TTYPE, TTYPE_IS]);
            reply.extend(TERMINAL_TYPE.as_bytes());
            reply.extend([IAC, SE]);
        }
        Parse::Data
    }

    /// What the user typed, ready for the server: `IAC` doubled, and a carriage return followed
    /// by NUL outside binary mode, as the protocol asks.
    pub fn send(&self, input: &[u8]) -> Vec<u8> {
        let binary = self.ours[BINARY as usize];
        let mut out = Vec::with_capacity(input.len() + 2);
        for &byte in input {
            out.push(byte);
            match byte {
                IAC => out.push(IAC),
                b'\r' if !binary => out.push(0),
                _ => {}
            }
        }
        out
    }

    /// Notes the terminal's new size; the bytes to tell the server, if it asked to know.
    pub fn resize(&mut self, (cols, rows): (u32, u32)) -> Vec<u8> {
        let clamp = |n: u32| u16::try_from(n).unwrap_or(u16::MAX);
        self.size = (clamp(cols), clamp(rows));
        if self.ours[NAWS as usize] { self.window_size() } else { Vec::new() }
    }

    fn window_size(&self) -> Vec<u8> {
        let mut out = vec![IAC, SB, NAWS];
        for byte in [self.size.0.to_be_bytes(), self.size.1.to_be_bytes()].concat() {
            out.push(byte);
            if byte == IAC {
                out.push(IAC);
            }
        }
        out.extend([IAC, SE]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_and_escaped_iac_reach_the_screen() {
        let mut telnet = Telnet::default();
        let out = telnet.receive(b"login: \xff\xffx\r\0ok\r\n");
        assert_eq!(out.screen, b"login: \xffx\rok\r\n");
        assert!(out.reply.is_empty());
    }

    #[test]
    fn server_options_are_agreed_once_or_refused() {
        let mut telnet = Telnet::default();
        let out = telnet.receive(&[IAC, WILL, ECHO, IAC, WILL, SGA, IAC, WILL, ECHO, IAC, WILL, 39]);
        assert_eq!(out.reply, [IAC, DO, ECHO, IAC, DO, SGA, IAC, DONT, 39]);
        assert_eq!(telnet.receive(&[IAC, WONT, ECHO]).reply, [IAC, DONT, ECHO]);
        assert!(telnet.receive(&[IAC, WONT, ECHO]).reply.is_empty());
    }

    #[test]
    fn window_size_and_terminal_type_are_offered() {
        let mut telnet = Telnet::default();
        assert!(telnet.resize((100, 40)).is_empty());
        let out = telnet.receive(&[IAC, DO, NAWS, IAC, DO, TTYPE, IAC, DO, 5]);
        let mut expected = vec![IAC, WILL, NAWS, IAC, SB, NAWS, 0, 100, 0, 40, IAC, SE];
        expected.extend([IAC, WILL, TTYPE, IAC, WONT, 5]);
        assert_eq!(out.reply, expected);
        let out = telnet.receive(&[IAC, SB, TTYPE, TTYPE_SEND, IAC, SE]);
        assert!(out.reply.starts_with(&[IAC, SB, TTYPE, TTYPE_IS]) && out.reply.ends_with(&[IAC, SE]));
        assert_eq!(telnet.resize((255, 24)), [IAC, SB, NAWS, 0, 255, 255, 0, 24, IAC, SE]);
        assert_eq!(telnet.receive(&[IAC, DONT, NAWS]).reply, [IAC, WONT, NAWS]);
        assert!(telnet.resize((80, 24)).is_empty());
    }

    #[test]
    fn typed_bytes_are_escaped() {
        let mut telnet = Telnet::default();
        assert_eq!(telnet.send(b"ls\r\xff"), b"ls\r\0\xff\xff");
        telnet.receive(&[IAC, DO, BINARY]);
        assert_eq!(telnet.send(b"\r"), b"\r");
    }

    #[test]
    fn split_commands_survive() {
        let mut telnet = Telnet::default();
        let first = telnet.receive(&[b'a', IAC]);
        let second = telnet.receive(&[WILL, ECHO, b'b']);
        assert_eq!((first.screen, second.screen), (b"a".to_vec(), b"b".to_vec()));
        assert_eq!(second.reply, [IAC, DO, ECHO]);
    }
}
