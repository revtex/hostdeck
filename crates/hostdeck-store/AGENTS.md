# hostdeck-store

## Purpose

The TOML files on disk: the connection tree, credential profiles (`credentials.toml`), the app settings, and new ids. No UI.

## Ownership

- `src/lib.rs`: `Store` (a config folder; `Store::default()` uses `naming::config_dir()`), `load_tree`, `save_tree`, `load_settings`, `save_settings`, `load_profiles`, `save_profiles`, `StoreError`.
- `src/layout.rs`: where each folder and connection goes. One `.toml` file per connection, one directory per folder with its name and settings in `_folder.toml`; file names are slugs made unique with `-2`, `-3`.
- `src/load.rs`: reads the tree back. A bad file is skipped and reported, never fatal.
- `src/files.rs`: atomic writes (temporary file, then rename; unchanged files aren't rewritten), listing `.toml` files, removing empty folders.
- `src/ids.rs`: new random ids from `/dev/urandom`; replaces empty or duplicate connection, tunnel and profile ids on load.
- `src/tests.rs`: round-trip tests in scratch folders under the temp directory.

## Local Contracts

- Depends only on `hostdeck-core`, `serde` and `toml`.
- Files never hold secrets.
- Saving removes `.toml` files and empty folders the tree no longer has, but never touches hidden entries or anything that isn't `.toml`.
- Tests never write outside their own scratch folder.

## Work Guidance

- Keep the files readable and stable: the same tree always gives the same files, so they diff cleanly in git.

## Verification

- `cargo test -p hostdeck-store`; `scripts/check.sh` for everything.

## Child DOX Index

None.
