# hostdeck-app

## Purpose

The `hostdeck` binary: command line and desktop integration. It stays thin: the window lives in `hostdeck-ui`, the logic in the library crates.

## Ownership

- `src/main.rs`: entry point; runs each parsed command (no command starts the UI; `connect` starts it, or asks the running copy, to open a saved connection).
- `src/cli.rs`: the command list (`help`, `version`, `connect NAME [--macro MACRO]`), `usage()` and `parse()`.
- `src/desktop_files.rs` (tests only): the menu entry, the icon and `install.sh` use the names in `naming.rs`.

## Local Contracts

- Help and parse errors are handled locally (exit 0 and 2).
- Anything that changes the desktop (keybindings, autostart, default apps) refuses when `naming::test_dir()` is set, and is reversible.

## Work Guidance

- Commands call into `hostdeck-ui` or the library crates; no widgets here.

## Verification

- `cargo test -p hostdeck-app`; `scripts/check.sh` for everything; then an on-screen check with a test copy (`HOSTDECK_CONFIG_DIR=<scratch dir>`).

## Child DOX Index

None.
