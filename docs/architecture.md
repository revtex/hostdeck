# Architecture

## Components

Each component owns the paths listed (folders or files) and may use only the components in its Depends on. Core components depend on nothing in the project; the entry point ties the others together. No cycles. `scripts/architecture.py` checks the code against this table, so when the design changes, change the table in the same change.

| Component | Paths | Owns | Depends on |
| --- | --- | --- | --- |
| `hostdeck-core` | `crates/hostdeck-core` | names, folders, test-run detection, shared pure logic | nothing |
| `hostdeck-app` | `crates/hostdeck-app` | the binary: command line, UI, platform integration | `hostdeck-core` |

### Planned components

The table above holds only what exists, because the check fails on paths that don't. The design below is what the code grows into. Each crate gets a row in the table above in the change that creates it.

| Component | Will own | Will depend on |
| --- | --- | --- |
| `hostdeck-core` | Names, test-run switch, the connection model (folders, protocols, settings, inheritance), validation, search, quick-connect parsing, variable expansion | nothing |
| `hostdeck-automation` | Expect rules, macros and clusters as pure state machines over text | `hostdeck-core` |
| `hostdeck-import` | Parsers from `~/.ssh/config`, Ásbrú, MobaXterm, Remmina and PuTTY into the model | `hostdeck-core` |
| `hostdeck-store` | The TOML files on disk, folder layout, file watching, settings | `hostdeck-core` |
| `hostdeck-secrets` | One secrets interface with two backends: Secret Service and the encrypted vault | `hostdeck-core` |
| `hostdeck-session` | The session interfaces: byte-stream sessions (terminals), desktop sessions (frames out, input in) and file sessions; lifecycle events | `hostdeck-core` |
| `hostdeck-ssh` | SSH connect and login, host keys, jump hosts, shells, SFTP, tunnels, X11 and agent forwarding, Mosh start-up | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-term` | Telnet, serial, Docker and Kubernetes exec, the Mosh client | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ftp` | FTP and FTPS file sessions | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-vnc` | RFB client and decoders | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-rdp` | IronRDP glue and the FreeRDP fallback launcher | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ui` | GTK4/libadwaita window, sidebar, tabs and splits, terminal view (VTE), desktop view, file browser, dialogs, theming | all of the above |
| `hostdeck-app` | The `hostdeck` binary: command line (`hostdeck`, `hostdeck connect NAME`, `hostdeck import FILE`), starts the runtime and the UI | `hostdeck-ui`, `hostdeck-core` |

Only `hostdeck-ui` and `hostdeck-app` use GTK. Only the `hostdeck-ssh`, `-term`, `-ftp`, `-vnc` and `-rdp` crates touch the network. `hostdeck-core`, `-automation` and `-import` do no I/O, so they're tested with plain unit tests.

## Main flows

### Opening a connection (once milestone 3 lands)

1. The user double-clicks a connection in the sidebar, or types into the quick-connect bar (`hostdeck-ui`).
2. `hostdeck-core` resolves the connection's settings, filling gaps from its folders and its credential profile.
3. `hostdeck-secrets` fetches the password or passphrase, if one is saved.
4. The protocol crate opens the session on the tokio runtime, off the main thread.
5. The session and the UI exchange only messages over channels: bytes or frames out, keystrokes, mouse and resizes in, and status events. A slow host can't freeze the window.
6. Terminal bytes are fed into VTE. Desktop frames are uploaded as GTK textures, changed rectangles only.

## Decisions

- **Rust**, over C/C++, Go or Python. A connection manager parses untrusted data from remote hosts all day; Rust gives memory safety there with C-like speed and low memory use. Every protocol has a Rust library or is small enough to write.
- **Linux only, GTK4 + libadwaita + VTE**, over a cross-platform toolkit (Slint, iced, egui, Tauri with xterm.js). It is native on the user's desktop, takes the Legion palette through CSS variables, and VTE is the mature GTK4 terminal. The cross-platform toolkits have no ready terminal widget, and Tauri would copy every remote-desktop frame over IPC.
- **SSH built in with `russh`**, over running the system `ssh`. One connection serves the terminal, the SFTP browser and the tunnels, and the app controls prompts and host keys itself. The cost is no native FIDO keys (only through ssh-agent) and no Kerberos yet. Both are in features.md.
- **RDP and VNC drawn natively in tabs (IronRDP, an RFB client based on `vnc-rs`)**, over embedding FreeRDP or TigerVNC windows. GTK4 has no way to embed another program's window, and native drawing also works on Wayland. FreeRDP stays as an "open in its own window" fallback, because IronRDP's Linux drive and smart-card redirection aren't there yet.
- **Connections in readable TOML files, never secrets**, over SQLite. They can be diffed, kept in git and shared through a folder. Secrets live in the Secret Service keyring or an `age`-encrypted vault, referenced by id.
- **Mosh through the built-in SSH plus the local `mosh-client`**, over the new pure-Rust `mosh-rs` client (released August 2026, no track record yet).
- **Telnet written in-house**: no maintained crate exists, and the protocol is small.
- **GPL-3.0-or-later**, over MIT/Apache. It keeps forks open, matches Ásbrú and Remmina, and works with every planned dependency.
- **App id `io.github.revtex.Hostdeck`**, GitHub-style, so it can be verified on Flathub later.
- **Watch rdw**: GNOME's Rust GTK4 remote-desktop widgets (VNC, RDP on IronRDP, SPICE). They aren't published yet; adopt them if they stabilise. They're also the likely route to SPICE.
