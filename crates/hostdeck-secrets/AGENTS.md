# hostdeck-secrets

## Purpose

Passwords and passphrases in the Secret Service keyring (GNOME Keyring, KWallet, KeePassXC) through `oo7`. No UI.

## Ownership

- `src/lib.rs`: `Secrets`: `open`, `problem`, `get`, `set`, `forget`; the test keyring file.

## Local Contracts

- Depends only on `hostdeck-core`, `oo7` and `tokio`.
- Entries carry the app id and a `hostdeck-secret` key (names from `hostdeck_core::ssh_plan`); nothing else in the keyring is read or changed.
- Test runs (`naming::test_dir()`) use `keyring/test.keyring` in the test folder, never the user's keyring.
- A missing keyring is reported by `problem()`, never a crash; secrets just aren't kept.

## Work Guidance

None yet.

## Verification

- `cargo test -p hostdeck-secrets` (round trip through a throwaway keyring file); `scripts/check.sh` for everything.

## Child DOX Index

None.
