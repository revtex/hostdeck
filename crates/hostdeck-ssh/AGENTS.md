# hostdeck-ssh

## Purpose

The built-in SSH client: proxies, jump hosts, host keys, logins, keepalive, the terminal session, SFTP, tunnels, X11 and agent forwarding, and starting `mosh-server` for Mosh. It runs an `SshPlan` from `hostdeck-core` and talks to the window only through `hostdeck-session`. No UI.

## Ownership

- `src/lib.rs`: `start(runtime, plan) -> (Session, Link)`: spawns a terminal session on the runtime and reports how it ended (`Event::Closed`); `start_tunnel(runtime, Forward) -> Session`; `start_mosh(runtime, plan) -> Session`, which ends in `Event::Handoff` or `Event::Closed`; `start_copy_key(runtime, (plan, line)) -> Session`, which ends with a status line saying what the server did, then `Event::Closed`.
- `src/chain.rs`: opens the chain of hops: TCP (through the proxy) to the first, a `direct-tcpip` channel through each hop to the next; keepalive settings; the peer's address when the connection is direct (for Mosh).
- `src/mosh.rs`: runs `mosh-server new` on an exec channel and turns its `MOSH CONNECT` line into a `Handoff` for `mosh-client`, or explains why it failed.
- `src/proxy.rs`: SOCKS5 and HTTP CONNECT proxies (no proxy logins yet).
- `src/host_keys.rs`: `HostCheck`: checks `known_hosts`, asks about unknown keys, refuses changed ones, shows login banners, and passes channels the server opens to `incoming`.
- `src/handler.rs`: only the `russh::client::Handler` callbacks, each passing straight to `HostCheck`. Excluded from the quality limits (`scripts/quality-exclude.txt`, approved by the user) because russh fixes their parameter lists.
- `src/incoming.rs`: `Incoming` (channels the server opens) and `Routes`, which joins them: forwarded ports to their local targets, X11 to the display, agent to `SSH_AUTH_SOCK`.
- `src/x11.rs`: `DISPLAY` and Xauthority parsing, the fake cookie, and swapping it for the real one in each X11 connection's setup.
- `src/link.rs`: `Link`, a terminal's live connection, shared so the window can open SFTP on it.
- `src/files.rs`: `Files` (SFTP: list, make folder, rename, delete recursively, download, upload), using the shared file types and copy loops in `hostdeck_session::files`.
- `src/forward.rs`: `Forward`, a saved tunnel on its own connection: local and SOCKS listeners, remote `tcpip-forward`, and watching the connection.
- `src/socks_server.rs`: the SOCKS5 server for dynamic tunnels (CONNECT, no login).
- `src/stream.rs`: `open_stream`, a byte stream to a host for another protocol (VNC): TCP, through the proxy if any, or a `direct-tcpip` channel from the last of a chain of SSH hosts, which stay open with it.
- `src/auth.rs`: logging in to one hop: key file or agent keys, then keyboard-interactive, then password; a typed password is saved only after it works.
- `src/keys.rs`: default key files, certificates beside keys, unlocking keys with a passphrase (a PuTTY key's too, which russh reports as a format error).
- `src/key_files.rs` (tests in `src/key_files_tests.rs`, against PuTTYgen's files in `testdata/`): `KeyFile` and `read_key`/`list_keys` (OpenSSH, PEM and PuTTY keys read without their passphrase, with an RSA key's size and the raw fingerprint for its picture), `change_passphrase` (OpenSSH keys, replaced in one step), `import_key` (a copy in the SSH folder; a PuTTY key converted to OpenSSH's format with the same passphrase), never replacing a file.
- `src/copy_key.rs`: logging in and adding a public key to the server's `authorized_keys` (`key_files::authorize_command` in core), reporting added or already there.
- `src/keygen.rs`: `save`, `protect` and `refuse_taken`, shared with `key_files`; `generate` (`generate_key`): a new key from a `NewKey` (type, comment, passphrase, file) in OpenSSH's format, written without replacing a file; random numbers from `/dev/urandom`.
- `src/shell.rs`: the PTY, X11 and agent forwarding requests, and the shell (or saved command), relaying bytes and resizes until the session ends.
- `src/error.rs`: `Failure`, one error type worded for the person at the terminal.

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `russh` (with `ring`, not `aws-lc-rs`), `russh-sftp` and `tokio`.
- Never runs the system `ssh` or any other local program; `mosh-client` is started by the window from the `Handoff`.
- Never touches the keyring itself: saved secrets come as answers, and secrets to save go out as `Event::SaveSecret`.
- Host keys are read from and written to `naming::known_hosts()`, which is in the test folder during test runs.
- X11 and agent forwarding happen only when the plan asks for them; a missing display or agent is a status line, never a failure. The server never sees the real X11 cookie.

## Work Guidance

- Every way a session can fail ends in `Event::Closed(Some(reason))` with a reason a person can act on.

## Verification

- `cargo test -p hostdeck-ssh` (proxies and the SOCKS server run against scripted fake peers); `scripts/check.sh` for everything; real logins against throwaway local `sshd` copies on high ports with scratch keys and a test copy of the app. Copy to Server is tried only against an `sshd` whose `ForceCommand` sets `HOME` to a scratch folder (it logs in as the user running it), never the user's own `authorized_keys`.

## Child DOX Index

None.
