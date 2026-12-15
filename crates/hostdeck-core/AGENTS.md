# hostdeck-core

## Purpose

The pure logic every other crate shares: names, folders, test-run detection, the connection model and tree, search, quick-connect parsing, app settings and terminal colours. No GUI toolkit, no external programs.

## Ownership

- `src/lib.rs`: module list.
- `src/naming.rs`: every name the app goes by (`DISPLAY_NAME`, `COMMAND`, `APP_ID`), the home, config and cache folders, and `test_dir()`, the one check for a test run (`HOSTDECK_CONFIG_DIR`).
- `src/model.rs`: `Protocol` (with labels, default ports and which ones open yet), `Settings` (every field optional; `inherit` fills gaps from a folder), `Connection` and `Folder`.
- `src/tree.rs`: `Tree`, the folder tree: find, add, move, rename and remove folders and connections, and resolve a connection's inherited settings.
- `src/search.rs`: `search()`: every word must match the name, protocol, address, folder path or tags.
- `src/quick.rs`: `parse()` turns quick-connect text (`user@host:port`, `rdp://…`, `serial:/dev/…`, `local`) into a connection.
- `src/app_settings.rs`: `AppSettings` (style, terminal font, scrollback, copy on select), clamped to sane values.
- `src/colours.rs`: the 16-colour terminal palettes for dark and light backgrounds, and `is_light()`.

## Local Contracts

- No dependency on GTK, X11 or any other crate of this workspace. The one outside crate is `serde`, so the model can be saved by `hostdeck-store`; core itself reads and writes no files.
- Names and folders are read only through `naming`; no other file hard-codes them.

## Work Guidance

- Every public function has a unit test in the same file.

## Verification

- `cargo test -p hostdeck-core`; `scripts/check.sh` for everything.

## Child DOX Index

None.
