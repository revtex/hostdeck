# hostdeck-session

## Purpose

The messages between a running session and the window: output, status lines, questions and their answers, secrets to save, input, resizes, handing over to a local program, and closing; and the file types and copy loops SFTP and FTP share. Protocol crates hold the `Remote` end, the UI the `Session` end. No UI, no network.

## Ownership

- `src/lib.rs`: `Command`, `Event`, `Question`, `Answer`, `Handoff` (a program and environment for the window to run; its `Debug` hides the values), `Session`, `Remote`, `Events`, `pair()`, `Stream` (any boxed two-way byte stream, such as an SSH channel), and `Connect` (a desktop session's stream opener, called again for each try).
- `src/desktop.rs`: desktop sessions: `Update` (size, pixels, copies, JPEG, pointer picture or the default pointer, bell, clipboard) out, `Input` (keys as XKB code and keysym, so VNC sends the keysym and RDP the scancode; pointer; clipboard) in, and `Framebuffer`, which applies updates with clipping (tested). Pixels are BGRx, 4 bytes.
- `src/files.rs`: `Entry` and `sort`, `Transfer`, `Progress` (bytes, total, cancel), `copy` (64 KiB chunks) and `save` (writes `NAME.hostdeck-part`, renamed only when complete).

## Local Contracts

- Depends only on `tokio` (channels, and file I/O for `files`).
- Questions carry a one-shot reply; a dropped reply counts as `Answer::Cancel`, so a closed window never leaves a session waiting.

## Work Guidance

None yet.

## Verification

- `cargo test -p hostdeck-session`; `scripts/check.sh` for everything.

## Child DOX Index

None.
