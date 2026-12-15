# Architecture

## Components

Each component owns the paths listed (folders or files) and may use only the components in its Depends on. Core components depend on nothing in the project; the entry point ties the others together. No cycles. `scripts/architecture.py` checks the code against this table, so when the design changes, change the table in the same change.

| Component | Paths | Owns | Depends on |
| --- | --- | --- | --- |
| `hostdeck-core` | `crates/hostdeck-core` | names and folders, test-run detection, the connection model and tree, settings inheritance, credential profiles, search, quick-connect parsing, proxy addresses, SSH plans (jump hosts, secrets, forwarding), Telnet, serial, FTP, VNC and RDP plans (with FreeRDP's command line), remote-desktop placement and pointer mapping, keyboard scancodes, RDP certificate fingerprints, the `docker` and `kubectl` command lines, Mosh start-up text, saved tunnels, remote paths, app settings, terminal colour schemes, key files (PuTTY names, safety notes, which connections use which key, randomart, the key choices a drop-down offers), starting window sizes | nothing |
| `hostdeck-automation` | `crates/hostdeck-automation` | running what users set up to automate terminals, over the text sessions print: splitting output into text and escape sequences, expect rules, keyword highlighting, session log text with secrets masked, what terminal search and links match | `hostdeck-core` |
| `hostdeck-import` | `crates/hostdeck-import` | parsers that turn other tools' files (`~/.ssh/config`, Ásbrú, MobaXterm, Remmina, PuTTY) into connections and folders, never their saved passwords | `hostdeck-core` |
| `hostdeck-store` | `crates/hostdeck-store` | the TOML files on disk: the connection tree and shared folders, credential profiles, app settings, macros, clusters, templates, new ids, folder exports | `hostdeck-core` |
| `hostdeck-secrets` | `crates/hostdeck-secrets` | saved passwords and passphrases, in the Secret Service keyring (a keyring file in test runs) or the vault (a file encrypted with age and a master password), and moving them between the two | `hostdeck-core` |
| `hostdeck-session` | `crates/hostdeck-session` | the messages between a running session and the window: output, input, resizes, questions, handing over to a local program, closing; desktop sessions (screen updates out, keys, pointer and clipboard in) and the framebuffer updates are drawn into; byte streams; the file types and copy loops SFTP and FTP share | nothing |
| `hostdeck-ssh` | `crates/hostdeck-ssh` | the built-in SSH client: proxies, jump hosts, host keys, logins, keepalive, the terminal session, SFTP files and transfers, tunnels (local, remote, SOCKS), X11 and agent forwarding, starting `mosh-server`, byte streams to other hosts through jump hosts (for VNC), making new SSH keys, reading key files (OpenSSH, PEM and PuTTY) and converting PuTTY keys, copying a public key to a server | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-term` | `crates/hostdeck-term` | terminals over a byte stream: Telnet (protocol written in-house), serial ports and a local program's pty; sending Wake-on-LAN | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ftp` | `crates/hostdeck-ftp` | the FTP and FTPS file browser's session | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-vnc` | `crates/hostdeck-vnc` | the VNC (RFB) session on a byte stream the caller opens: login, screen updates, input, clipboard | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-rdp` | `crates/hostdeck-rdp` | the RDP session on a byte stream the caller opens: TLS and the server certificate check, NLA or TLS login, screen updates, pointer, input as scancodes, the text clipboard; and running FreeRDP in its own window as the fallback | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ui` | `crates/hostdeck-ui` | the GTK4/libadwaita window: sidebar, tabs and splits, terminals (sessions, and local programs for Mosh, Docker and Kubernetes), dialogs and login prompts, the files page (SFTP or FTP) and transfer queue, edit-in-place, the tunnels manager, the remote desktop view, the command palette, templates, shared folders, favourites and recent, terminal search and links, the keep-alive text, the SSH Keys window, keyboard focus areas and screen-reader names, theming | `hostdeck-core`, `hostdeck-automation`, `hostdeck-ftp`, `hostdeck-import`, `hostdeck-secrets`, `hostdeck-session`, `hostdeck-ssh`, `hostdeck-store`, `hostdeck-term`, `hostdeck-vnc`, `hostdeck-rdp` |
| `hostdeck-app` | `crates/hostdeck-app` | the binary: command line, starts the UI; tests tie the menu entry, icon and `install.sh` to the names | `hostdeck-core`, `hostdeck-ui` |

### Planned components

The table above holds only what exists, because the check fails on paths that don't. The design below is what the code grows into. Each crate gets a row in the table above in the change that creates it.

| Component | Will own | Will depend on |
| --- | --- | --- |
| `hostdeck-core` | Names, test-run switch, the connection model (folders, protocols, settings, inheritance), validation, search, quick-connect parsing, variable expansion | nothing |
| `hostdeck-automation` | Expect rules, macros and clusters as pure state machines over text | `hostdeck-core` |
| `hostdeck-import` | Parsers from `~/.ssh/config`, Ásbrú, MobaXterm, Remmina and PuTTY into the model | `hostdeck-core` |
| `hostdeck-store` | The TOML files on disk, folder layout, file watching, settings | `hostdeck-core` |
| `hostdeck-secrets` | One secrets interface with two backends: Secret Service and the encrypted vault | `hostdeck-core` |
| `hostdeck-session` | The session interfaces: byte-stream sessions (terminals), desktop sessions (frames out, input in) and file sessions; lifecycle events | nothing |
| `hostdeck-ssh` | SSH connect and login, host keys, jump hosts, shells, SFTP, tunnels, X11 and agent forwarding, Mosh start-up | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-term` | Telnet and serial | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ftp` | FTP and FTPS file sessions | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-vnc` | RFB client and decoders | `hostdeck-core`, `hostdeck-session` |
| `hostdeck-ui` | GTK4/libadwaita window, sidebar, tabs and splits, terminal view (VTE), desktop view, file browser, dialogs, theming | all of the above |
| `hostdeck-app` | The `hostdeck` binary: command line (`hostdeck`, `hostdeck connect NAME`, `hostdeck import FILE`), starts the runtime and the UI | `hostdeck-ui`, `hostdeck-core` |

Only `hostdeck-ui` and `hostdeck-app` use GTK. Only the `hostdeck-ssh`, `-term`, `-ftp`, `-vnc` and `-rdp` crates touch the network. `hostdeck-core`, `-automation` and `-import` do no I/O, so they're tested with plain unit tests.

## Main flows

### Opening a local terminal (now)

1. The user double-clicks a saved connection, types `local` into the quick-connect bar, or presses Ctrl+Shift+T (`hostdeck-ui`).
2. `hostdeck-core` resolves the connection's settings through its folders (`Tree::resolve`), giving a `Spec`: title, protocol and full settings.
3. The connection is prepared (see "Before and after a connection"), then the tab gets a VTE terminal. VTE makes a pty and starts the user's shell, or the saved command through it, in the saved working folder; `hostdeck-term` relays the pty as a session, so the output passes through the pane's output pipeline like any other session's.
4. A split asks the focused pane's `Spec` and starts the same thing again beside it. When a program exits cleanly its pane closes, and its tab when it was the last; a failed one leaves its message and waits for Enter.

### Saving (now)

Every change edits the in-memory `Tree`, then `hostdeck-store` writes it out: one file per connection, one directory per folder (`_folder.toml` holds the folder's name and settings). Writes are atomic, unchanged files aren't rewritten, and connection and folder files the tree no longer has are removed; any other file, even a `.toml` one Hostdeck can't read as either, is left alone.

A shared folder is a directory elsewhere (`AppSettings::shared_folders`), laid out the same way with its own `_folder.toml` at the top. Loading mounts each one as a top-level folder carrying its directory (`Folder::shared`); saving writes it back to that directory and leaves it out of `connections/`. A shared folder can't move into another folder; deleting it only drops it from the settings, so its files stay. Templates are connections kept in `templates.toml`, outside the tree.

### Opening an SSH connection (now)

1. The user double-clicks an SSH connection, picks it in a split, or types `user@host` into the quick-connect bar (`hostdeck-ui`).
2. `hostdeck-core` resolves the settings through the folders, fills gaps from the credential profile, and makes an `SshPlan`: the jump hosts in order, the target, the proxy for the first hop, keepalive, reconnect, and the keyring key each hop's password is saved under.
3. `hostdeck-ssh` runs the plan on the tokio runtime (`Background` in the UI), off the window's thread: TCP (through the proxy if any) to the first hop, then a `direct-tcpip` channel through each hop to the next. Each hop checks its host key against `known_hosts` and logs in: key file or agent keys, then keyboard-interactive, then password.
4. The session talks to the window only through `hostdeck-session` channels. Output, status lines and questions (unknown host key, password, passphrase, prompts) come in; keys, resizes and the answers go out. A slow host can't freeze the window.
5. `hostdeck-ui` shows questions as dialogs. A password or passphrase saved in `hostdeck-secrets` is used without asking; a typed one is saved only after it works, and only if the user switched "Save in Keyring" (or "Save in Vault") on. With the vault chosen and locked, its master password is asked first, once for all the connections starting together.
6. When the session ends the pane shows why and waits for Enter; with Reconnect on, a dropped connection reconnects by itself after 5 seconds. A clean logout closes the pane.

### Files over SFTP (now)

1. The sidebar's Files page follows the pane in use: the one focused, or the one used last in the tab shown (`files_follow`). It empties at once when that changes, and remembers each pane's folder. An action that asks a question first keeps the server and folder it was started in. The page asks that pane's `Link` (`hostdeck-ssh`) for an SFTP channel on the pane's own connection, so it needs no second login.
2. Listing, new folder, rename and delete run on the runtime (`files_view::off_thread`); the page ignores a reply for a folder it has since left.
3. Downloads and uploads go through the transfer queue under the list: 64 KiB chunks, progress, cancel. A download is written to `NAME.hostdeck-part` and renamed only when complete.
4. With "Follow the terminal's folder" on, the page goes where the shell reports it is (OSC 7, which VTE passes on).
5. Opening a file downloads it to `CACHE/edit/PID/N/` (mode 0700), opens it with the desktop's app for its type, and uploads it each time it is saved. The run's copies are removed on exit, and copies left by runs that crashed are removed at the next start.

### Tunnels (now)

Saved tunnels belong to an SSH connection (`[[tunnel]]` in its file). Switching one on in the Tunnels manager opens its own connection with the owner's plan, so it keeps running when terminals close. Local and SOCKS tunnels listen here and open `direct-tcpip` channels; remote tunnels ask the server to listen and take its `forwarded-tcpip` channels. The tunnel watches its connection and reports when it is lost.

### X11 and agent forwarding (now)

Both are switched on per connection (Settings, inherited through folders), off by default. The shell's channel asks for them before the shell starts. X11 uses a fresh fake cookie for the server; each incoming X11 channel's cookie is checked and swapped for the real one from `XAUTHORITY` before it is joined to the local display. Agent channels are joined to `SSH_AUTH_SOCK`. A helper that is missing (no `DISPLAY`, no agent) gives a status line, not an error.

### Telnet and serial (now)

`hostdeck-term` runs them like SSH: a session on the runtime, bytes and resizes through `hostdeck-session`. Telnet agrees to binary, echo and suppress-go-ahead, and sends the terminal type and window size. A serial port is read on its own blocking thread with a short timeout; an unplugged device ends the session with a message, and Enter opens it again.

### Mosh, Docker and Kubernetes (now)

These run a local program on the pane's pty, as for a local terminal. For Mosh, `hostdeck-ssh` logs in with the usual plan, runs `mosh-server new` on an exec channel, reads its `MOSH CONNECT port key` line and sends `Event::Handoff`; the pane then runs `mosh-client` with the key in `MOSH_KEY` (never on the command line). Docker and Kubernetes start `docker exec -it` or `kubectl exec -it` straight away, with arguments built in core. A missing program, or a program that exits with an error, leaves a message and waits for Enter; a clean exit closes the pane.

### Before and after a connection (now)

Every connection (terminal, desktop or FTP) is prepared in `hostdeck-ui`'s `connect_prep` before its session starts:

1. The `<ASK:…>` and `<HIDDEN:…>` questions in its settings (and its expect replies) are asked in one dialog.
2. `hostdeck-core` fills in `<V:name>` (the connection's and its folders' variables over the global ones in Preferences), `<ENV:NAME>` and the answers, in every text setting.
3. If it names a MAC address, `hostdeck-term` sends the Wake-on-LAN packet (built in core) to the broadcast address, unless the host's port already answers; a direct connection then waits up to a minute for the port, and connects anyway after that.
4. Its command before runs through `/bin/sh -c` with `HOSTDECK_NAME`, `_HOST`, `_USER` and `_PORT` set; its output shows as status lines, and a failure stops the connection with the command's last line.
5. When the session ends (or the tab closes, or an FTP connection is let go), its command after starts; nothing waits for it.

### Importing (now)

Import Connections… reads the chosen files in `hostdeck-ui`, and `hostdeck-import` decodes them (UTF-8, UTF-16 with a byte-order mark, or Windows-1252), tells which tool wrote each one, and parses each tool's files into one `ImportedTree`: folders, connections without ids, and a line for everything left out (saved passwords always are). The window adds each tool's tree as a new top-level folder, saves (which gives the ids), and shows one summary.

### Saved passwords and the vault (now)

`hostdeck-secrets`'s `Store` sends every saved secret to the place chosen in Preferences: the Secret Service keyring, or the vault. The vault is one file, `vault.age` in the settings folder, holding a TOML table of secrets encrypted with age's passphrase (scrypt) mode; it is read whole when unlocked and written whole (to a new file, then renamed) after each change. It stays unlocked until Hostdeck quits or the user locks it. Changing the choice moves every saved secret across, then removes it from where it was.

### Terminal automation (now)

A terminal pane's output goes through `PaneOutput` before VTE shows it. `hostdeck-automation` splits it into text and escape sequences: the session log gets plain text lines (escapes dropped, hidden answers masked) in a 0600 file; the expect rules see the visible text and their replies are typed back; the highlight rules from Preferences wrap matches in colour, then restore the program's own style. Typed keys go through `typing`, which sends them to the pane, every pane of a shared tab, or every terminal, and keeps them while a macro is recorded. A macro is typed back piece by piece, a pause after each Enter. A cluster opens its connections in one shared tab, in a grid. `hostdeck connect NAME --macro MACRO` reaches a running copy through GApplication's D-Bus actions.

### FTP (now)

An FTP connection has no terminal: opening it shows the Files page, which connects with `hostdeck-ftp` and asks for the password through the same dialogs as SSH. The page holds its source as `RemoteFiles` (SFTP or FTP), so listing, folder actions, transfers and edit-in-place are shared. The FTP control connection is behind a lock, so its operations run one at a time.

### VNC (now)

1. Opening a VNC connection makes a desktop tab (`desktop_pane`) instead of a terminal. Core works out a `VncPlan`: host, port (a number under 100 is a display), keyring entry, view only, scaling, and the jump hosts as an SSH plan for the last of them (the gateway).
2. The window hands `hostdeck-vnc` a `Connect` function that opens the byte stream: `hostdeck-ssh`'s `open_stream`, a `direct-tcpip` channel from the gateway, or TCP (through the proxy, if any). So `hostdeck-vnc` never knows about SSH, and SSH host-key and login questions come up as usual.
3. `hostdeck-vnc` runs vnc-rs on the stream. The password is asked through `Event::Ask` only if the server wants one (the window answers with the saved one first); a refused one is asked again on a new stream.
4. Server events become `Event::Desktop(Update)`: size, pixel rectangles (BGRx), copies, JPEG rectangles, the pointer's picture, bell and clipboard text. The window applies them to a `Framebuffer` (in `hostdeck-session`) and, at most every 15 ms while it changes, shows it as a `gdk::MemoryTexture` in a `gtk::Picture`.
5. Keys (GDK key values are X keysyms), pointer, wheel and clipboard go back as `Command::Desktop(Input)`; positions are mapped onto the remote screen by core's `desktop::place` and `to_remote`. Every 40 ms the session asks the server for what changed, unless a request is still unanswered (resent after 2 s); one request at a time keeps the server from sending the same rectangles twice.
6. The tab's widgets hold the pane; closing the tab drops it, which sends `Command::Close`. A desktop tab has no splits.

### RDP

1. Opening an RDP connection makes the same desktop tab. Core works out an `RdpPlan` (host, port, user and domain, keyring entry, size from the tab, scaling, view only, FreeRDP or not) and the window hands `hostdeck-rdp` the same `Connect` function as for VNC.
2. Each login try opens a stream, upgrades it to TLS and checks the certificate (`known_rdp_hosts`); only then are the user name and password asked or taken from the keyring, and NLA (CredSSP) or TLS login runs. A refused password is asked again on a new stream.
3. The session stage turns frames into `Event::Desktop(Update)` (pixels, pointer, default cursor, clipboard text), and input comes back as fast-path events: keys as scancodes from the XKB key code, pointer, buttons, wheel. When the server deactivates the session (to change the desktop size), the activation sequence runs again and the picture takes the new size.
4. In FreeRDP mode, the certificate is checked the same way, then a relay on 127.0.0.1 takes FreeRDP's connection over the tab's route; FreeRDP gets its arguments on standard input and logs to a private file Hostdeck follows, to know when it logged in and why it stopped.

## Decisions

- **Rust**, over C/C++, Go or Python. A connection manager parses untrusted data from remote hosts all day; Rust gives memory safety there with C-like speed and low memory use. Every protocol has a Rust library or is small enough to write.
- **Linux only, GTK4 + libadwaita + VTE**, over a cross-platform toolkit (Slint, iced, egui, Tauri with xterm.js). It is native on the user's desktop, takes the Legion palette through CSS variables, and VTE is the mature GTK4 terminal. The cross-platform toolkits have no ready terminal widget, and Tauri would copy every remote-desktop frame over IPC.
- **SSH built in with `russh`**, over running the system `ssh`. One connection serves the terminal, the SFTP browser and the tunnels, and the app controls prompts and host keys itself. The cost is no native FIDO keys (only through ssh-agent) and no Kerberos yet. Both are in features.md.
- **RDP and VNC drawn natively in tabs (IronRDP, an RFB client based on `vnc-rs`)**, over embedding FreeRDP or TigerVNC windows. GTK4 has no way to embed another program's window, and native drawing also works on Wayland. FreeRDP stays as an "open in its own window" fallback, because IronRDP's Linux drive and smart-card redirection aren't there yet.
- **Connections in readable TOML files, never secrets**, over SQLite. They can be diffed, kept in git and shared through a folder. Secrets live in the Secret Service keyring or an `age`-encrypted vault, referenced by id.
- **Mosh through the built-in SSH plus the local `mosh-client`**, over the new pure-Rust `mosh-rs` client (released August 2026, no track record yet). The client connects to the address the SSH connection reached, so Mosh refuses jump hosts and proxies, which its UDP couldn't follow.
- **CI and releases build in Debian 13**, over the runner's own Ubuntu. Debian 13 has the oldest GTK, libadwaita and VTE Hostdeck supports, so the checks prove the stated minimums, and a release built there runs on every newer distribution. Each processor (x86_64, aarch64) is built on its own kind of machine, with no cross-compiling, and that one binary goes into a plain archive, a `.deb` and an `.rpm`, whose library dependencies are read from the binary. Flatpak is left for later: its sandbox affects SSH keys, serial ports and running Docker.
- **Docker and Kubernetes through their own programs**, run in the pane's terminal, over their APIs. `docker` and `kubectl` already handle logins, contexts and TTYs; a missing one only turns its feature off.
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
- **Packages for milestone 5** (approved by the user): `serialport` (MPL-2.0) without libudev, so ports are found by looking in `/dev`; `suppaftp` (MIT/Apache-2.0) on tokio with rustls; `rustls-native-certs` (Apache-2.0/MIT/ISC) for the computer's trusted certificates.
- **rustls on `ring`, with one allowed deprecation** (approved by the user): rustls 0.23.48 deprecated its ring backend for lacking post-quantum key exchange. The other backend is `aws-lc-rs` (see milestone 3), so `crates/hostdeck-ftp/src/connect.rs` picks ring in one function with `#[allow(deprecated)]`. Revisit if rustls drops ring or ring gains post-quantum support.
- **Implicit FTPS through suppaftp's `deprecated` feature**: it only unlocks `connect_secure_implicit_with_stream`, which old servers on port 990 still need. suppaftp doesn't ask for encrypted data on that path, so `hostdeck-ftp` sends `PBSZ 0` and `PROT P` itself.
- **Shared file types in `hostdeck-session`**: `Entry`, `Transfer`, `Progress` and the copy and save loops (64 KiB chunks, `.hostdeck-part` until complete) serve SFTP and FTP alike, so the window has one file page for both.
- **Package for milestone 6** (approved by the user): `vnc-rs` (MIT/Apache-2.0), the RFB protocol and its decoders (Raw, CopyRect, Tight, ZRLE, TRLE, the pointer and desktop-size extras). It brings 16 small crates (`aes`, `md-5` and friends for the VNC and Apple logins, `parking_lot`, `thiserror` 1, `tokio-stream`), all MIT/Apache-2.0.
- **VNC encryption through SSH jump hosts, VeNCrypt later**: vnc-rs offers only no login, the VNC password and Apple's login, with no way to add security types, so VeNCrypt would need a fork. Jump hosts reuse the built-in SSH (host keys, logins, keyring) and encrypt as far as the last jump host.
- **The window draws desktops, the session crate keeps the shapes**: the framebuffer, updates and input live in `hostdeck-session` (no GTK), so RDP can reuse them and they are unit tested; the window only turns them into textures and events. A new texture from the whole framebuffer at most every 15 ms keeps the code simple; uploading changed rectangles only is a later speed-up if large screens need it.
- **Packages for milestone 7** (approved by the user): IronRDP (`ironrdp` 0.18 with the connector, session, graphics, input, clipboard and channel parts, `ironrdp-tokio`, `ironrdp-tls` on rustls with ring; MIT/Apache-2.0), about 115 crates on Linux. It brings the `sspi`/`picky` NLA stack, the smart-card crates `sspi` always pulls in, and C zlib through `flate2`; no `aws-lc`. `sha2` (MIT/Apache-2.0, already built for russh and oo7) for certificate fingerprints. The workspace's tokio gained its `process` feature to run FreeRDP.
- **One allowed deprecation in `hostdeck-rdp`** (approved by the user): IronRDP's `Config` has no constructor, so a struct literal must name every field, including the deprecated `enable_audio_playback`; `crates/hostdeck-rdp/src/config.rs` has the one `#[expect(deprecated)]`. Remove it when IronRDP drops the field or adds a constructor.
- **RDP certificates in Hostdeck's own `known_rdp_hosts`** (`host port SHA-256`), not FreeRDP's store: one a trusted authority vouches for is accepted as is; any other is trusted on first use like an SSH host key, and a changed one is refused with the line to remove. The TLS handshake can't wait for the user, so it notes the certificate and the decision comes right after, before NLA sends any password.
- **RDP keys as scancodes**: `Input::Key` carries the XKB key code as well as the keysym, and `hostdeck-core` maps the code to a scancode, so the server's keyboard layout decides what a key types, as it does for a local Windows keyboard. VNC keeps sending keysyms.
- **FreeRDP through a local relay**: in its own window, FreeRDP connects to a port on 127.0.0.1 that Hostdeck opens to the server by the tab's own route (jump hosts, proxy or direct), so every route works the same and FreeRDP needs no SSH. Hostdeck checks the certificate first and passes FreeRDP only that fingerprint to accept; the login goes on FreeRDP's standard input (`/args-from:stdin`) so it never shows in the process list.
- **RDP certificate before password, with one quiet reconnect**: the user is asked for the certificate, user name and password in that order, all after TLS and before NLA, so nothing secret goes to an unchecked server. Servers drop a connection left waiting in the login, so a login that took more than 5 s of the user's time and then failed with a dropped connection is tried once more on a new stream, without asking again.
- **FreeRDP's log through a file**: FreeRDP buffers its console output until it exits, so Hostdeck sets `WLOG_APPENDER=FILE` and reads the file as it grows, in a 0700 folder under the cache, deleted after each run. A note it logs only after logging in (`gdi_init_ex`) tells Hostdeck when to save a kept password and say the window is open; `ERRCONNECT_` errors say why it stopped.
- **IronRDP's futures are boxed where they are made**: rustc can't prove its connection, read and write futures may move between threads when they are nested in futures that borrow (a known higher-ranked lifetime limit), so `hostdeck-rdp` boxes them as `Sendable` at the call.
- **Packages for milestone 8** (approved by the user): `regex` (MIT/Apache-2.0, already built for other packages) for expect rules and keyword highlighting, with linear-time matching that is safe on untrusted output; `age` (MIT/Apache-2.0) for the vault file, in its passphrase (scrypt) mode; `yaml-rust2` (MIT/Apache-2.0) to read Ásbrú's YAML for the importer. MobaXterm, Remmina and PuTTY files are INI-style and read in-house. The planned `hostdeck-automation` crate (on `hostdeck-core`, used by `hostdeck-ui`) is approved with them. `rustix` (Apache-2.0/MIT, already built for zbus) in `hostdeck-term`, to wait for a local program's pty output with a timeout: tokio's `AsyncFd` needs `unsafe` to register a file, and GLib's fd watches moved to crates that aren't built.
- **The vault in age's passphrase mode** (age approved by the user): a well-reviewed format that `age` and `rage` can open too, so the user is never locked into Hostdeck. age picks a scrypt cost of about a second here, so unlocking and each save take that long; saves run on tokio's blocking threads. The master password is held in memory while unlocked and never written anywhere. age 0.13 brings 41 packages, among them its translation crates (`i18n-embed`, `fluent`, `rust-embed`) and `basic-toml`, which the advisory database lists as unmaintained (a warning, not a vulnerability). age 0.11 was refused: it pulls in `curve25519-dalek` 4, which has RUSTSEC-2026-0620.
- **Keys made with russh's own `ssh-key`**, so the key generator needs no new package. Its random numbers come from `/dev/urandom` through a twenty-line `rand_core` adapter in `hostdeck-ssh`, because a direct `getrandom` or `rand` would be a new dependency. Files are created, never replaced: the private key 0600, the public key 0644.
- **Every terminal program on a pty Hostdeck reads**: VTE still makes the pty and starts the program (so job control and the terminal size work as before), but the output goes through `hostdeck-term`'s relay rather than straight into VTE. One pipeline then serves SSH, Telnet, serial and local programs alike: expect rules, highlighting and logs see everything, and a program's end is a session event like any other.
- **Ásbrú-style variables**: `<V:name>`, `<ENV:NAME>`, `<ASK:question>` and `<HIDDEN:question>`, filled in once per connection before it starts. Other text in angle brackets is left alone, so shell redirections in commands keep working. Hidden answers are never saved, and the session log masks them.
- **Highlighting by rewriting the stream**: VTE's own regex matches only underline text under the pointer, they can't colour it, so matches are wrapped in SGR escapes before VTE sees the bytes. Highlighting stops at escape sequences, so a word the program itself splits with colours isn't matched.
- **F6 and F9 belong to terminal programs**: the window's F-key shortcuts run in the capture phase, before VTE, and step aside when the focus is in a terminal or remote desktop, so htop, Midnight Commander and the remote computer get them; Ctrl+F6 and Ctrl+F9 do the same everywhere. GTK's own F6 pane cycling doesn't know the sidebar from the tab, so Hostdeck's replaces it.
- **Row menus parented to the sidebar's toolbar view**: a popover inside the list or its scrolled window loses its arrow keys to the list's own focus handling, so a row's menu (right-click, Shift+F10 or Menu) is parented higher up and pointed at the row.
- **VTE 0.70 or newer** (the `v0_70` feature of `vte4`, no new package): Ctrl+click asks VTE which link or match is under the pointer, which needs 0.70's `check_hyperlink_at` and `check_match_at`. Arch, Fedora and Debian 13 ship newer.
- **Keep-alive by quiet time, not a fixed clock**: the text is typed only after the set seconds without any output, so a busy session is left alone and the server sees the least extra input. It is at least 5 seconds apart, and stops with the session.
- **Exports are shared folders**: Export… writes the folder in the shared-folder layout (with its own `_folder.toml`), so one format serves both, and an export can be added back as a shared folder or copied into `connections/` as it is.
- **PuTTY keys through `ssh-key`, already built**: russh's `key-encryption` feature, which Hostdeck already uses, brings `ssh-key`'s PuTTY reader (versions 2 and 3), so `.ppk` files log in and convert with no new package. The public half and the passphrase flag are read straight from the file's plain header, so the key list never needs a passphrase. The tests use PuTTYgen's own files from `ssh-key`'s tests (Apache-2.0 OR MIT), kept in `crates/hostdeck-ssh/testdata/`.
- **A converted PuTTY key keeps its passphrase**: the OpenSSH copy is encrypted with the same one (as `ssh-keygen` would), so converting never leaves an unprotected copy, and the dialog asks one question.
- **Copy to Server as `ssh-copy-id` does, over the built-in SSH**: log in with the saved connection, run one POSIX shell command that makes `~/.ssh` private, adds the line unless `grep -qxF` finds it, mends a missing final newline, and prints a marker saying which it did.
- **SSH Keys scales by recycling rows**: the list is a `gtk::ListView` over a filtered, sectioned model, so hundreds of keys cost a screenful of rows; the detail pane is built for the one chosen key. Which connections use a key is worked out as a login would (own setting, then folders, then credential profile), with `~` expanded, so `~/.ssh/web` and its full path count as one file.
- **Dialogs grow with the window, from one place**: dialogs keep the sizes they were made with, for a 1200×760 window; the main window scales each one once when it first shows (up to 1.6 times, within 90% of the window), and widens every width limit inside it by the same amount, as well as the main sidebar, so no dialog needs its own sizing code. Alerts size themselves.
- **Randomart, not a made-up identicon**: the fingerprint picture is OpenSSH's own drunken-bishop walk, so it matches what `ssh-keygen -lv` and `ssh -o VisualHostKey=yes` show for the same key.
- **Imported key paths matched by file name**: a key file that isn't on this computer (`C:\keys\web.ppk`) matches a local key of the same name, or the OpenSSH copy converted from it (`web`), preferring OpenSSH's format; the user chooses Use, nothing is changed on import.
- **Watch rdw**: GNOME's Rust GTK4 remote-desktop widgets (VNC, RDP on IronRDP, SPICE). They aren't published yet; adopt them if they stabilise. They're also the likely route to SPICE.
