# hostdeck-ftp

## Purpose

The FTP and FTPS session behind the Files page: connecting with or without TLS, logging in, and the same file operations as SFTP. It runs an `FtpPlan` from `hostdeck-core` and asks for passwords through `hostdeck-session`. No UI.

## Ownership

- `src/lib.rs`: `open` and `Files`; wording for FTP and I/O errors.
- `src/connect.rs`: `open(plan, events)`: TCP (15 s to connect), TLS as the plan says (explicit `AUTH TLS`, implicit, or none), the login with up to three password tries, binary mode. TLS trusts the computer's certificates (`rustls-native-certs`, which honours `SSL_CERT_FILE`) and uses rustls on ring, picked in `ring_provider`, the crate's one `#[allow(deprecated)]` (approved by the user; see Decisions in `docs/architecture.md`).
- `src/files.rs`: `Files`: home, list (MLSD when the server offers it, otherwise LIST in Unix or DOS form), make folder, rename, delete recursively, download and upload with the shared copy loops in `hostdeck_session::files`.

## Local Contracts

- Depends only on `hostdeck-core`, `hostdeck-session`, `suppaftp` (tokio, rustls on ring, and `deprecated` only for implicit TLS), `rustls-native-certs` and `tokio`.
- With TLS, file data is encrypted too (`PROT P`), on the implicit path as well.
- The control connection is behind a lock: one operation at a time.
- Never touches the keyring itself: a saved password comes as an answer, and one to save goes out as `Event::SaveSecret`, only after it worked.

## Work Guidance

None yet.

## Verification

- `cargo test -p hostdeck-ftp`; `scripts/check.sh` for everything; operations against `pyftpdlib` in a throwaway venv, plain, explicit and implicit TLS, with a scratch CA through `SSL_CERT_FILE`.

## Child DOX Index

None.
