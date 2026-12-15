# hostdeck-session

## Purpose

The messages between a running session and the window: output, status lines, questions and their answers, secrets to save, input, resizes and closing. Protocol crates hold the `Remote` end, the UI the `Session` end. No UI, no network.

## Ownership

- `src/lib.rs`: `Command`, `Event`, `Question`, `Answer`, `Session`, `Remote`, `Events` and `pair()`.

## Local Contracts

- Depends only on `tokio` (its channels).
- Questions carry a one-shot reply; a dropped reply counts as `Answer::Cancel`, so a closed window never leaves a session waiting.

## Work Guidance

None yet.

## Verification

- `cargo test -p hostdeck-session`; `scripts/check.sh` for everything.

## Child DOX Index

None.
