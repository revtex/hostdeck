# hostdeck-core

## Purpose

The pure logic every other crate shares: names, folders, test-run detection, and (as the project grows) types, geometry, settings and state. No GUI toolkit, no external programs.

## Ownership

- `src/lib.rs`: module list.
- `src/naming.rs`: every name the app goes by (`DISPLAY_NAME`, `COMMAND`, `APP_ID`), the config and cache folders, and `test_dir()`, the one check for a test run (`HOSTDECK_CONFIG_DIR`).

## Local Contracts

- No dependency on GTK, X11 or any other crate of this workspace.
- Names and folders are read only through `naming`; no other file hard-codes them.

## Work Guidance

- Every public function has a unit test in the same file.

## Verification

- `cargo test -p hostdeck-core`; `scripts/check.sh` for everything.

## Child DOX Index

None.
