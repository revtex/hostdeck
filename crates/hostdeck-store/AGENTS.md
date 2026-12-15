# hostdeck-store

## Purpose

The TOML files on disk: the connection tree, credential profiles (`credentials.toml`), the app settings, macros (`macros.toml`), clusters (`clusters.toml`), and new ids. No UI.

## Ownership

- `src/lib.rs`: `Store` (a config folder; `Store::default()` uses `naming::config_dir()`), `load_tree` (with the shared directories mounted at the top), `save_tree` (each shared folder written to its own directory), `load_settings`, `save_settings`, `load_profiles`, `save_profiles`, `load_macros`, `save_macros`, `load_clusters`, `save_clusters`, `load_templates`, `save_templates` (`templates.toml`), `StoreError`.
- `src/layout.rs`: where each folder and connection goes. One `.toml` file per connection, one directory per folder with its name and settings in `_folder.toml`; file names are slugs made unique with `-2`, `-3`. `plan_shared`: a shared folder's files, its `_folder.toml` at its top.
- `src/load.rs`: reads the tree back, and `mount`s a shared directory as a top-level folder (a missing one, or a clashing name, is reported). A bad file is skipped and reported, never fatal. `is_ours`: whether a file reads as a connection or a folder's settings.
- `src/files.rs`: atomic writes (temporary file, then rename; unchanged files aren't rewritten), listing `.toml` files, removing empty folders.
- `src/export.rs`: `export_folder`, a folder written in the shared-folder layout into a new directory (`name`, `name-2`…) in the one chosen.
- `src/ids.rs`: new random ids from `/dev/urandom`; replaces empty or duplicate connection, tunnel, profile, macro and cluster ids on load.
- `src/tests.rs`: round-trip tests in scratch folders under the temp directory.

## Local Contracts

- Depends only on `hostdeck-core`, `serde` and `toml`.
- Files never hold secrets.
- Saving removes the connection and folder files (`is_ours`) and empty folders the tree no longer has, in `connections/` and in each shared directory; it never touches hidden entries or any other file.
- A shared folder's directory is written only while it is in the tree; once it is dropped from the settings, its files are left alone.
- Tests never write outside their own scratch folder.

## Work Guidance

- Keep the files readable and stable: the same tree always gives the same files, so they diff cleanly in git.

## Verification

- `cargo test -p hostdeck-store`; `scripts/check.sh` for everything.

## Child DOX Index

None.
