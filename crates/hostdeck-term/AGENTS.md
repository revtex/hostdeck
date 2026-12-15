# hostdeck-term

## Purpose

Terminals over a byte stream: Telnet (the protocol written here), serial ports, and a local program's pty; and Wake-on-LAN before connecting. Each runs a plan from `hostdeck-core` on the runtime and talks to the window only through `hostdeck-session`. No UI.

## Ownership

- `src/lib.rs`: `start_telnet(runtime, plan)` and `start_serial(runtime, plan)`, each returning a `Session`; `serial_ports()`; wording for I/O errors.
- `src/telnet_proto.rs`: the Telnet protocol with no I/O: IAC escaping, CR NUL, option negotiation (binary, echo, suppress-go-ahead, terminal type, window size) and subnegotiation (tested).
- `src/telnet.rs`: the TCP connection (15 s to connect) and the relay between it, the protocol and the session.
- `src/pty.rs`: `start_pty(fd)`: relays a pty the window opened (a reader thread polling with a 100 ms timeout, a writer thread) as a `Session`, and says when the last output has been read (tested with a pipe).
- `src/wake.rs`: `send` (the magic packet as a UDP broadcast) and `answers` (whether a host's port accepts a connection within a time, trying every 2 s) (tested on 127.0.0.1).
- `src/serial.rs`: opening a port with the plan's line settings, a reader thread and a writer, why a port can't be used (missing, permission, busy), and listing ports from `/dev`.

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `rustix` (`poll`), `serialport` (without libudev) and `tokio`.
- Runs no other program and touches no files but the serial device and the pty it is given. Wake-on-LAN only sends its packet and opens (then drops) TCP connections to see whether the host is up.
- Every way a session can fail ends in `Event::Closed(Some(reason))` with a reason a person can act on, such as the group to join for a port.

## Work Guidance

- Protocol logic stays in `telnet_proto.rs`, free of I/O, so it is tested byte for byte.

## Verification

- `cargo test -p hostdeck-term` (the Telnet relay runs against a scripted local listener); `scripts/check.sh` for everything; a test copy of the app against `telnetd` behind `systemd-socket-activate` and a `socat` pty pair.

## Child DOX Index

None.
