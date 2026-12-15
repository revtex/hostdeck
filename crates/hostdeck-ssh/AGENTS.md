# hostdeck-ssh

## Purpose

The built-in SSH client: proxies, jump hosts, host keys, logins, keepalive, the terminal session, SFTP, tunnels, and X11 and agent forwarding. It runs an `SshPlan` from `hostdeck-core` and talks to the window only through `hostdeck-session`. No UI.

## Ownership

- `src/lib.rs`: `start(runtime, plan) -> (Session, Link)`: spawns a terminal session on the runtime and reports how it ended (`Event::Closed`); `start_tunnel(runtime, Forward) -> Session`.
- `src/chain.rs`: opens the chain of hops: TCP (through the proxy) to the first, a `direct-tcpip` channel through each hop to the next; keepalive settings.
- `src/proxy.rs`: SOCKS5 and HTTP CONNECT proxies (no proxy logins yet).
- `src/host_keys.rs`: `HostCheck`: checks `known_hosts`, asks about unknown keys, refuses changed ones, shows login banners, and passes channels the server opens to `incoming`.
- `src/handler.rs`: only the `russh::client::Handler` callbacks, each passing straight to `HostCheck`. Excluded from the quality limits (`scripts/quality-exclude.txt`, approved by the user) because russh fixes their parameter lists.
- `src/incoming.rs`: `Incoming` (channels the server opens) and `Routes`, which joins them: forwarded ports to their local targets, X11 to the display, agent to `SSH_AUTH_SOCK`.
- `src/x11.rs`: `DISPLAY` and Xauthority parsing, the fake cookie, and swapping it for the real one in each X11 connection's setup.
- `src/link.rs`: `Link`, a terminal's live connection, shared so the window can open SFTP on it.
- `src/files.rs`: `Files` (SFTP: list, make folder, rename, delete recursively, download, upload), `Transfer` and `Progress` (64 KiB chunks, cancel; downloads go to `NAME.hostdeck-part` and are renamed when complete).
- `src/forward.rs`: `Forward`, a saved tunnel on its own connection: local and SOCKS listeners, remote `tcpip-forward`, and watching the connection.
- `src/socks_server.rs`: the SOCKS5 server for dynamic tunnels (CONNECT, no login).
- `src/auth.rs`: logging in to one hop: key file or agent keys, then keyboard-interactive, then password; a typed password is saved only after it works.
- `src/keys.rs`: default key files, certificates beside keys, unlocking keys with a passphrase.
- `src/shell.rs`: the PTY, X11 and agent forwarding requests, and the shell (or saved command), relaying bytes and resizes until the session ends.
- `src/error.rs`: `Failure`, one error type worded for the person at the terminal.

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `russh` (with `ring`, not `aws-lc-rs`), `russh-sftp` and `tokio`.
- Never runs the system `ssh` or any other program.
- Never touches the keyring itself: saved secrets come as answers, and secrets to save go out as `Event::SaveSecret`.
- Host keys are read from and written to `naming::known_hosts()`, which is in the test folder during test runs.
- X11 and agent forwarding happen only when the plan asks for them; a missing display or agent is a status line, never a failure. The server never sees the real X11 cookie.

## Work Guidance

- Every way a session can fail ends in `Event::Closed(Some(reason))` with a reason a person can act on.

## Verification

- `cargo test -p hostdeck-ssh` (proxies and the SOCKS server run against scripted fake peers); `scripts/check.sh` for everything; real logins against throwaway local `sshd` copies on high ports with scratch keys and a test copy of the app.

## Child DOX Index

None.
