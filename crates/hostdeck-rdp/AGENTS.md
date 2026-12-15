# hostdeck-rdp

## Purpose

The RDP session, using IronRDP. It runs an `RdpPlan` from `hostdeck-core` on a byte stream the window opens (TCP, or an SSH channel through jump hosts), on the runtime, and talks to the window only through `hostdeck-session`. It also runs the optional FreeRDP helper for "open in its own window". No UI, and no SSH: the stream comes from the caller's `Connect` function.

## Ownership

- `src/lib.rs`: `start(runtime, (plan, connect))`, returning a `Session` (a close while logging in ends it quietly), `start_in_freerdp`, and `Sendable`, the boxed future type IronRDP's calls are wrapped in.
- `src/config.rs`: IronRDP's `Config` for a plan and a login: TLS and NLA (no old RDP security), the tab's size, the server's pointer, no sound.
- `src/certificate.rs`: the server certificate: one a trusted authority vouches for is accepted; any other is checked against the known RDP hosts file (asked when new, refused when changed) before any password is sent; `presented`, the fingerprint of the one shown (tested).
- `src/login.rs`: each try's stream, TLS and certificate check first, then the user name (asked when the connection has none) and the password (asked again when refused, up to 3 tries), then the login; one quiet new try when the server dropped a login that waited over 5 s for the user; `Event::SaveSecret` for a kept password that worked; `vouch`, the certificate check alone, for FreeRDP.
- `src/relay.rs`: the running session: frames through IronRDP's session stage into the picture and out as updates; keys and pointer in as fast-path input; clipboard notes acted on; a reactivation when the server deactivates the session; a goodbye on close.
- `src/reactivate.rs`: the server's deactivate–reactivate sequence (used to change the desktop size), run to its end, giving the new size and channel settings.
- `src/convert.rs`: changed areas to `Update::Pixels`, the pointer picture to BGRA, and `Input` to IronRDP's operations: scancodes, button changes and wheel turns (tested).
- `src/clipboard.rs`: the text clipboard channel: the backend only notes what happened, and `answer` turns notes into channel messages (tested).
- `src/forward.rs`: a relay on 127.0.0.1 for FreeRDP whose connections take the tab's route.
- `src/freerdp.rs`: FreeRDP in its own window: the certificate checked first, the relay, the login, FreeRDP run with its arguments on standard input and its log followed; once it has logged in, the tab says so and a kept password is saved; a refused password is asked again; closed with the tab.
- `src/freerdp_log.rs`: one FreeRDP run's log file in the private folder (0700), read as it is written and deleted when the run ends (tested).

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `ironrdp`, `ironrdp-tokio`, `ironrdp-tls`, `sha2` and `tokio`.
- Never opens a connection itself and never touches the keyring: saved passwords come as answers, kept ones go out as `Event::SaveSecret`.
- No password is sent before the certificate is accepted. FreeRDP gets the password only on its standard input, never its command line, and is told to accept only the certificate Hostdeck checked.
- Every failure ends in `Event::Closed(Some(reason))`; the user closing the tab ends in `Event::Closed(None)`.

## Work Guidance

- IronRDP's connection, read and write futures are boxed as `Sendable` where they are made: rustc can't otherwise prove they may move between threads when nested in futures that borrow.
- FreeRDP's console output is buffered until it exits, so its log goes to a file (`WLOG_APPENDER=FILE`), which it writes as it goes.
- Translations stay in `convert.rs` and the clipboard's decisions in `clipboard.rs`, free of I/O, so they are tested without a server.

## Verification

- `cargo test -p hostdeck-rdp`; `scripts/check.sh` for everything; a test copy of the app against an RDP server on `127.0.0.1` (FreeRDP's shadow server), directly, through the test `sshd` as a jump host, and in FreeRDP's own window. The shadow server has no clipboard channel, so the clipboard needs xrdp or Windows.

## Child DOX Index

None.
