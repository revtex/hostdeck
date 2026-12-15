# hostdeck-secrets

## Purpose

Saved passwords and passphrases, where the user chose: the Secret Service keyring (GNOME Keyring, KWallet, KeePassXC) through `oo7`, or the vault, one file encrypted with `age` and a master password. No UI.

## Ownership

- `src/lib.rs`: module list and `Item` (key, label, value).
- `src/store.rs`: `Store`, what the window uses: `get`, `set`, `forget` and `problem` in the chosen place; the vault's `VaultStatus`, `create_vault`, `unlock_vault`, `lock_vault`, `change_master`; `move_to`, which moves every saved secret across and switches.
- `src/keyring.rs`: the keyring side: `open`, `problem`, `get`, `set`, `forget`, `items`; the test keyring file.
- `src/vault.rs`: `Vault`: `create`, `unlock`, `get`, `items`, `set`, `forget`, `change_passphrase`; the file is written whole after each change, to a new 0600 file renamed into place.

## Local Contracts

- Depends only on `hostdeck-core`, `age`, `oo7`, `serde`, `toml` and `tokio`.
- Entries carry the app id and a `hostdeck-secret` key (names from `hostdeck_core::ssh_plan`); nothing else in the keyring is read or changed.
- Test runs (`naming::test_dir()`) use `keyring/test.keyring` in the test folder, never the user's keyring.
- A missing keyring is reported by `problem()`, never a crash; secrets just aren't kept.
- The vault is `naming::vault_file()` (in the test folder during test runs). Its master password lives only in memory while it is unlocked; nothing writes it down. Vault work (scrypt, about a second) runs on tokio's blocking threads.
- A failed vault save leaves the vault as it was, in memory and on disk.

## Work Guidance

None yet.

## Verification

- `cargo test -p hostdeck-secrets` (round trips through a throwaway keyring file and vault, a weak scrypt cost in tests); `scripts/check.sh` for everything.

## Child DOX Index

None.
