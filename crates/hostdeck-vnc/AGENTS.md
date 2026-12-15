# hostdeck-vnc

## Purpose

The VNC (RFB) session, using `vnc-rs`. It runs a `VncPlan` from `hostdeck-core` on a byte stream the window opens (TCP, or an SSH channel through jump hosts), on the runtime, and talks to the window only through `hostdeck-session`. No UI, and no SSH: the stream comes from the caller's `Connect` function.

## Ownership

- `src/lib.rs`: re-exports `hostdeck_session::Connect` (opens the stream; called again for each password try) and `start(runtime, (plan, connect))`, returning a `Session`; a close while logging in ends it quietly.
- `src/login.rs`: the handshake: encodings (Tight, ZRLE, TRLE, CopyRect, Raw, plus the pointer and desktop-size extras), BGRx pixels, a shared session, the password asked through `Event::Ask` only when the server wants one, up to 3 tries (a server's refusal after a typed password counts as a wrong password, so it asks again), and `Event::SaveSecret` for a kept password that worked.
- `src/relay.rs`: the running session: server events out, window input in, an update request when one is due.
- `src/pace.rs`: when to ask for the next update: checked every 40 ms, at most one request out at a time, sent again after 2 s without an answer (tested).
- `src/convert.rs`: vnc-rs events to `desktop::Update` (size sent only when it changes) and `desktop::Input` to vnc-rs events (keys and pointer dropped when view only) (tested).

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `tokio` and `vnc-rs`.
- Never opens a connection itself and never touches the keyring: saved passwords come as answers, kept ones go out as `Event::SaveSecret`.
- Every failure ends in `Event::Closed(Some(reason))`; the user closing the tab ends in `Event::Closed(None)`.

## Work Guidance

- Translations stay in `convert.rs` and timing in `pace.rs`, free of I/O, so they are tested without a server.
- Never ask for updates on a fixed timer alone: a request already out is answered with everything changed so far, and extra requests make the server send the same rectangles again.

## Verification

- `cargo test -p hostdeck-vnc`; `scripts/check.sh` for everything; a test copy of the app against TigerVNC's `Xvnc` on `127.0.0.1`, directly and through the test `sshd` as a jump host.

## Child DOX Index

None.
