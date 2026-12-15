# Architecture

## Components

Each component owns the paths listed (folders or files) and may use only the components in its Depends on. Core components depend on nothing in the project; the entry point ties the others together. No cycles. `scripts/architecture.py` checks the code against this table, so when the design changes, change the table in the same change.

| Component | Paths | Owns | Depends on |
| --- | --- | --- | --- |
| `hostdeck-core` | `crates/hostdeck-core` | names and folders, test-run detection, the connection model and tree, settings inheritance, credential profiles, search, quick-connect parsing, proxy addresses, SSH plans (jump hosts, secrets, forwarding), saved tunnels, remote paths, app settings, terminal colour schemes | nothing |
| `hostdeck-import` | `crates/hostdeck-import` | parsers that turn other tools' files (`~/.ssh/config`) into connections | `hostdeck-core` |
| `hostdeck-store` | `crates/hostdeck-store` | the TOML files on disk: the connection tree, credential profiles, app settings, new ids | `hostdeck-core` |
| `hostdeck-secrets` | `crates/hostdeck-secrets` | passwords and passphrases in the Secret Service keyring (a keyring file in test runs) | `hostdeck-core` |
| `hostdeck-session` | `crates/hostdeck-session` | the messages between a running session and the window: output, input, resizes, questions, closing | nothing |
| `hostdeck-ssh` | `crates/hostdeck-ssh` | the built-in SSH client: proxies, jump hosts, host keys, logins, keepalive, the terminal session, SFTP files and transfers, tunnels (local, remote, SOCKS), X11 and agent forwarding | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ui` | `crates/hostdeck-ui` | the GTK4/libadwaita window: sidebar, tabs and splits, terminals, dialogs and SSH prompts, the files page and transfer queue, edit-in-place, the tunnels manager, theming | `hostdeck-core`, `hostdeck-import`, `hostdeck-secrets`, `hostdeck-session`, `hostdeck-ssh`, `hostdeck-store` |
| `hostdeck-app` | `crates/hostdeck-app` | the binary: command line, starts the UI | `hostdeck-core`, `hostdeck-ui` |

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

### Opening a local terminal (now)

1. The user double-clicks a saved connection, types `local` into the quick-connect bar, or presses Ctrl+Shift+T (`hostdeck-ui`).
2. `hostdeck-core` resolves the connection's settings through its folders (`Tree::resolve`), giving a `Spec`: title, protocol and full settings.
3. The tab gets a VTE terminal that runs the user's shell, or the saved command through `sh -c`, in the saved working folder.
4. A split asks the focused pane's `Spec` and starts the same thing again beside it. When a program exits its pane closes, and its tab when it was the last.

### Saving (now)

Every change edits the in-memory `Tree`, then `hostdeck-store` writes it out: one file per connection, one directory per folder (`_folder.toml` holds the folder's name and settings). Writes are atomic, unchanged files aren't rewritten, and files the tree no longer has are removed.

### Opening an SSH connection (now)

1. The user double-clicks an SSH connection, picks it in a split, or types `user@host` into the quick-connect bar (`hostdeck-ui`).
2. `hostdeck-core` resolves the settings through the folders, fills gaps from the credential profile, and makes an `SshPlan`: the jump hosts in order, the target, the proxy for the first hop, keepalive, reconnect, and the keyring key each hop's password is saved under.
3. `hostdeck-ssh` runs the plan on the tokio runtime (`Background` in the UI), off the window's thread: TCP (through the proxy if any) to the first hop, then a `direct-tcpip` channel through each hop to the next. Each hop checks its host key against `known_hosts` and logs in: key file or agent keys, then keyboard-interactive, then password.
4. The session talks to the window only through `hostdeck-session` channels. Output, status lines and questions (unknown host key, password, passphrase, prompts) come in; keys, resizes and the answers go out. A slow host can't freeze the window.
5. `hostdeck-ui` shows questions as dialogs. A password or passphrase saved in `hostdeck-secrets` is used without asking; a typed one is saved only after it works, and only if the user switched "Save in Keyring" on.
6. When the session ends the pane shows why and waits for Enter; with Reconnect on, a dropped connection reconnects by itself after 5 seconds. A clean logout closes the pane.

### Files over SFTP (now)

1. The sidebar's Files page follows the focused SSH pane. It asks that pane's `Link` (`hostdeck-ssh`) for an SFTP channel on the pane's own connection, so it needs no second login.
2. Listing, new folder, rename and delete run on the runtime (`files_view::off_thread`); the page ignores a reply for a folder it has since left.
3. Downloads and uploads go through the transfer queue under the list: 64 KiB chunks, progress, cancel. A download is written to `NAME.hostdeck-part` and renamed only when complete.
4. With "Follow the terminal's folder" on, the page goes where the shell reports it is (OSC 7, which VTE passes on).
5. Opening a file downloads it to `CACHE/edit/PID/N/` (mode 0700), opens it with the desktop's app for its type, and uploads it each time it is saved. The run's copies are removed on exit, and copies left by runs that crashed are removed at the next start.

### Tunnels (now)

Saved tunnels belong to an SSH connection (`[[tunnel]]` in its file). Switching one on in the Tunnels manager opens its own connection with the owner's plan, so it keeps running when terminals close. Local and SOCKS tunnels listen here and open `direct-tcpip` channels; remote tunnels ask the server to listen and take its `forwarded-tcpip` channels. The tunnel watches its connection and reports when it is lost.

### X11 and agent forwarding (now)

Both are switched on per connection (Settings, inherited through folders), off by default. The shell's channel asks for them before the shell starts. X11 uses a fresh fake cookie for the server; each incoming X11 channel's cookie is checked and swapped for the real one from `XAUTHORITY` before it is joined to the local display. Agent channels are joined to `SSH_AUTH_SOCK`. A helper that is missing (no `DISPLAY`, no agent) gives a status line, not an error.

### Other protocols (later milestones)

Telnet, serial, RDP, VNC and file sessions follow the same pattern: the protocol crate runs on the runtime and exchanges only messages with the window. Desktop frames are uploaded as GTK textures, changed rectangles only.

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
- **`serde` in `hostdeck-core`**, so the model types can be saved without copies of them in the store. Core still does no I/O; `hostdeck-store` does the reading and writing with `toml`.
- **One TOML file per connection, a directory per folder**, over one big file. Edits touch one small file, git diffs stay readable, and a folder can be shared by copying its directory. File names are slugs of the names; the real name is inside the file, so renaming a connection only moves its file.
- **Packages for milestone 2** (approved by the user): `gtk4`, `libadwaita` and `vte4` (the gtk-rs bindings for the toolkit chosen above, MIT), `serde` and `toml` (the standard Rust way to read and write TOML, MIT/Apache-2.0). Only `hostdeck-ui` uses the toolkit crates.
- **Packages for milestone 3** (approved by the user): `russh` (the SSH client, Apache-2.0), `tokio` (the async runtime it needs, MIT) and `oo7` (the Secret Service keyring in pure Rust, MIT). `russh` uses `ring` for its crypto, not the default `aws-lc-rs`, whose OpenSSL-derived code is a licence question for a GPL program.
- **Package for milestone 4** (approved by the user): `russh-sftp` (the SFTP client for `russh`, Apache-2.0), without default features. tokio also gains its `fs` feature (no new package).
- **The russh callback file is outside the quality limits** (approved by the user): `russh::client::Handler`'s callbacks take 5 and 7 parameters, fixed by russh. Only those callbacks live in `crates/hostdeck-ssh/src/handler.rs`, which is listed in `scripts/quality-exclude.txt`; each passes straight to a method in `host_keys.rs` that is held to the limits.
- **SFTP on the terminal's connection; tunnels on their own.** The files page shares the pane's login, so browsing needs nothing more. A tunnel is meant to outlive terminals, so it opens its own connection while switched on.
- **Edit-in-place in a private cache folder**, not `/tmp`: one folder per run and file, mode 0700, removed on exit or at the next start after a crash. Saves are noticed by watching the folder, because editors save by writing a new file and renaming it over the old one.
- **SOCKS server written in-house**: SOCKS5 CONNECT with no login, about a hundred lines; no crate was worth a new dependency.
- **One tokio runtime, channels to the window.** Sessions run on two worker threads; the window awaits their channels in `glib` futures. No GTK object crosses threads, and no session code knows about GTK.
- **Hosts known in OpenSSH's `~/.ssh/known_hosts`**, shared with the system `ssh`, so a host trusted in one is trusted in the other. A changed key is refused with the line to remove; there is no "trust anyway". Host certificates aren't accepted yet.
- **Secrets under readable keys**: `connection:ID`, `profile:ID`, `address:user@host:port` (quick connect) and `key:FULL-PATH` (passphrases, by the file's full path so every spelling of it finds the same entry), with the app id as a second attribute. Test runs use a keyring file in the test folder, locked with a fixed test secret, so they never touch the user's keyring.
- **Theme through libadwaita CSS variables**, with no colours of our own in the stylesheet, so the Legion theme (which sets those variables) applies when installed. Terminals draw no background of their own; the ANSI palette is picked from how light the theme's text colour is, because a dark theme such as Legion can stay dark when the app asks for light.
- **Watch rdw**: GNOME's Rust GTK4 remote-desktop widgets (VNC, RDP on IronRDP, SPICE). They aren't published yet; adopt them if they stabilise. They're also the likely route to SPICE.
