# hostdeck-ssh

## Purpose

The built-in SSH client: proxies, jump hosts, host keys, logins, keepalive and the terminal session. It runs an `SshPlan` from `hostdeck-core` and talks to the window only through `hostdeck-session`. No UI.

## Ownership

- `src/lib.rs`: `start(runtime, plan) -> Session`: spawns the session on the runtime and reports how it ended (`Event::Closed`).
- `src/chain.rs`: opens the chain of hops: TCP (through the proxy) to the first, a `direct-tcpip` channel through each hop to the next; keepalive settings.
- `src/proxy.rs`: SOCKS5 and HTTP CONNECT proxies (no proxy logins yet).
- `src/host_keys.rs`: `HostCheck`, the russh handler: checks `known_hosts`, asks about unknown keys, refuses changed ones, shows login banners.
- `src/auth.rs`: logging in to one hop: key file or agent keys, then keyboard-interactive, then password; a typed password is saved only after it works.
- `src/keys.rs`: default key files, certificates beside keys, unlocking keys with a passphrase.
- `src/shell.rs`: the PTY and shell (or saved command), relaying bytes and resizes until the session ends.
- `src/error.rs`: `Failure`, one error type worded for the person at the terminal.

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `russh` (with `ring`, not `aws-lc-rs`) and `tokio`.
- Never runs the system `ssh` or any other program.
- Never touches the keyring itself: saved secrets come as answers, and secrets to save go out as `Event::SaveSecret`.
- Host keys are read from and written to `naming::known_hosts()`, which is in the test folder during test runs.

## Work Guidance

- Every way a session can fail ends in `Event::Closed(Some(reason))` with a reason a person can act on.

## Verification

- `cargo test -p hostdeck-ssh` (proxies run against scripted fake servers); `scripts/check.sh` for everything; real logins against throwaway local `sshd` copies on high ports with scratch keys and a test copy of the app.

## Child DOX Index

None.
