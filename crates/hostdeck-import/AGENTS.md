# hostdeck-import

## Purpose

Parsers that turn other tools' files into Hostdeck connections. Text in, connections out: no file access, no UI.

## Ownership

- `src/lib.rs`: module list.
- `src/ssh_config.rs`: `parse()` reads `~/.ssh/config` text into connections. It reads `Host` blocks with plain names (`HostName`, `User`, `Port`, `IdentityFile`, `ProxyJump`; the first value wins, as in OpenSSH), skips patterns and `Match` blocks, and lists every line it couldn't use (`Include`, bad ports) with its line number.

## Local Contracts

- Depends only on `hostdeck-core`. The caller reads the file and decides where the connections go.
- Never fails on odd input: anything not understood is skipped and reported, never guessed.

## Work Guidance

- Each importer gets its own file and unit tests built from small sample texts.

## Verification

- `cargo test -p hostdeck-import`; `scripts/check.sh` for everything.

## Child DOX Index

None.
