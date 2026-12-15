# hostdeck-term

## Purpose

Terminals over a byte stream: Telnet (the protocol written here) and serial ports. Each runs a plan from `hostdeck-core` on the runtime and talks to the window only through `hostdeck-session`. No UI.

## Ownership

- `src/lib.rs`: `start_telnet(runtime, plan)` and `start_serial(runtime, plan)`, each returning a `Session`; `serial_ports()`; wording for I/O errors.
- `src/telnet_proto.rs`: the Telnet protocol with no I/O: IAC escaping, CR NUL, option negotiation (binary, echo, suppress-go-ahead, terminal type, window size) and subnegotiation (tested).
- `src/telnet.rs`: the TCP connection (15 s to connect) and the relay between it, the protocol and the session.
- `src/serial.rs`: opening a port with the plan's line settings, a reader thread and a writer, why a port can't be used (missing, permission, busy), and listing ports from `/dev`.

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `serialport` (without libudev) and `tokio`.
- Runs no other program and touches no files but the serial device.
- Every way a session can fail ends in `Event::Closed(Some(reason))` with a reason a person can act on, such as the group to join for a port.

## Work Guidance

- Protocol logic stays in `telnet_proto.rs`, free of I/O, so it is tested byte for byte.

## Verification

- `cargo test -p hostdeck-term` (the Telnet relay runs against a scripted local listener); `scripts/check.sh` for everything; a test copy of the app against `telnetd` behind `systemd-socket-activate` and a `socat` pty pair.

## Child DOX Index

None.
