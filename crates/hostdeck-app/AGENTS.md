# hostdeck-app

## Purpose

The `hostdeck` binary: command line, UI and desktop integration. It stays thin and calls the library crates for logic.

## Ownership

- `src/main.rs`: entry point; runs each parsed command.
- `src/cli.rs`: the command list, `usage()` and `parse()`.

## Local Contracts

- Help and parse errors are handled locally (exit 0 and 2).
- Anything that changes the desktop (keybindings, autostart, default apps) refuses when `naming::test_dir()` is set, and is reversible.
- Signal handlers call named functions; widget builders are one small function per section.

## Work Guidance

- Pull decisions out of UI callbacks into plain functions with tests, here or in a library crate.

## Verification

- `cargo test -p hostdeck-app`; `scripts/check.sh` for everything; then an on-screen check with a test copy (`HOSTDECK_CONFIG_DIR=<scratch dir>`).

## Child DOX Index

None.
