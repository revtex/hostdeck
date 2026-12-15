# hostdeck-automation

## Purpose

Running what users set up to automate terminals, over the bytes sessions print: splitting output into text and escape sequences, expect rules, keyword highlighting, and the plain text of a session log with secrets masked. Pure state machines with no I/O: the window feeds them output and acts on what they give back.

## Ownership

- `src/lib.rs`: module list and the public types.
- `src/scan.rs`: `Scanner`, splitting a byte stream into text and escape sequences across chunks (CSI, OSC and other strings, charsets), and `style()`, whether an escape sets colours and whether it resets them.
- `src/visible.rs`: `Visible`, the printed text of a stream (newlines, returns, tabs and backspaces kept; UTF-8 split across chunks joined).
- `src/expect.rs`: `pattern()` (a regular expression with a size limit and a short reason when it is bad) and `Expecter`: one-off rules fire once each in order, repeating rules stay armed, the earliest match wins, and at most 4096 bytes of recent text are kept.
- `src/highlight.rs`: `Highlighter`, wrapping matches in a colour (and bold) and then restoring the program's own style since its last reset.
- `src/find.rs`: `LINK_PATTERN` (web and FTP addresses, trailing punctuation left out), `literal()` (typed text as a pattern) and `ignores_case()` (smart case: only a capital makes case count).
- `src/log_text.rs`: `LogText`, whole lines of plain text for a log: escapes dropped, a line redrawn after a return keeps its last state, backspaces applied, secrets of 4 characters or more replaced by `MASK`.

## Local Contracts

- Depends only on `hostdeck-core` and `regex`.
- No files, threads, timers or I/O; every type is fed bytes and returns what to show, type or write.
- Output passes through unchanged when no rule applies; a highlighted chunk only gains escape sequences.

## Work Guidance

- Every behaviour has a unit test in its file, with chunks split at awkward places (inside an escape, inside a UTF-8 character).

## Verification

- `cargo test -p hostdeck-automation`; `scripts/check.sh` for everything.

## Child DOX Index

None.
