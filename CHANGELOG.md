# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- The Files page remembers the folder you were in for each SSH tab, and shows nothing for a tab that has no files, such as a local terminal.
- The question before deleting a file names the server it is on.

### Fixed

- The Files page follows the tab you are on. It used to keep showing the earlier server after switching tabs or opening a connection, until you clicked in the terminal.
- Deleting, renaming, downloading and uploading always act on the server and folder they were started in, even if the Files page moves on while a question is open.

## [0.1.0] - 2026-12-15

### Added

- A connection's or folder's key row says which key a login will use when it sets none: its first choice reads **Folder’s key**, **Profile’s key** or **Default keys** in place of "None", and a line under it names the file.
- A connection's or folder's Credential Profile row names the profile it gets from its folder, such as "ops (the folder’s)", or says "None" when no folder sets one.
- A connection's port is filled in with its folder's port or the usual one for its type (SSH 22, RDP 3389 and so on), and changes with the type until you type your own.
- A connection's or folder's User row is now under Login, between the credential profile and the key file. Left empty, it names the user a login gets from the folder or the profile. Docker connections show only User there, since they use no profile or key.
- Project created: Hostdeck, a connection manager for Linux, licensed GPL-3.0-or-later.
- Feature checklist, design and roadmap in `docs/`.
- Menu entry under Network.
- Main window with a connection tree in a sidebar: nested folders whose settings (host, port, user, key, jump host, command, working folder) are inherited by what's inside.
- Connection and folder dialogs, duplicate and delete (with a confirmation), all from a right-click menu or the + menu.
- Instant search across names, addresses, protocols, folders and tags.
- Local terminals in tabs, split right or down, with tabs that can be dragged out into their own window.
- Quick-connect bar that understands `user@host:port`, `ssh://`, `rdp://`, `serial:/dev/…`, `local` and more.
- Import of plain hosts from `~/.ssh/config`.
- Connections saved as one readable TOML file each, in a folder per sidebar folder.
- Preferences: light, dark or follow the desktop; terminal font, scrollback and copy on select.
- Colours from the Legion theme when it is installed, otherwise libadwaita's light and dark styles.
- Keyboard shortcuts for new terminals, connections, quick connect, search, splits and preferences.
- SSH terminals, built in: public key, SSH agent, OpenSSH certificate, keyboard-interactive and password logins, in tabs and splits.
- Host-key check against `~/.ssh/known_hosts` with a fingerprint dialog (trust and save, or connect once); a changed key is refused.
- Jump hosts (any number, by saved connection or `user@host:port`) and SOCKS5 or HTTP proxies, per connection or folder, with a default in Preferences.
- Keepalive, automatic reconnect after a dropped connection, and Enter to reconnect after any error.
- Passwords and key passphrases saved in the system keyring when asked, and a Forget Saved Passwords menu item.
- Credential profiles (user, key file and keyring password) shared by many connections, managed in Preferences.
- Files page in the sidebar: browse the focused SSH terminal's server over SFTP, make folders, rename, delete, and follow the terminal's folder when its shell reports it.
- Transfer queue with progress and cancel: download with a save dialog, upload with a file picker or by dropping files on the list. Downloads appear only when complete.
- Edit-in-place: opening a remote file opens it in the desktop's app for its type and uploads every save.
- Tunnels manager (main menu → Tunnels): saved local, remote and SOCKS tunnels per SSH connection, each switched on and off on its own, with why one stopped.
- X11 and agent forwarding, switched on per connection or folder (off by default).
- Telnet terminals, with window size and terminal type sent to the server.
- Serial terminals with speed, line format and flow control, a list of the ports found, and clear messages when a device is missing, busy or not allowed.
- Mosh connections: the built-in SSH starts `mosh-server` and hands over to the local `mosh-client`.
- Docker and Kubernetes terminals (`docker exec`, `kubectl exec` with namespace, context and container); a missing program or a failed exec says why and waits for Enter.
- FTP and FTPS (explicit or implicit TLS) in the Files page, with the same folder actions, transfers and edit-in-place as SFTP.
- The connection dialog shows only the settings the chosen protocol uses, and names the Host row for it (device, container, pod).
- VNC desktops in tabs, drawn by Hostdeck itself: scaled to the tab or at full size, keyboard, mouse and wheel, the remote pointer, and the clipboard both ways. Passwords can be saved in the keyring.
- VNC through SSH jump hosts (encrypted all the way to the last one), or directly or through a proxy.
- A VNC tab's toolbar switches scaling and sends Ctrl+Alt+Delete. View Only watches without sending keys or mouse.
- RDP desktops in tabs, drawn by Hostdeck itself (IronRDP): NLA or TLS logins with `DOMAIN\user`, the desktop sized to the tab (and following the server when it changes the size), keyboard (any layout, sent as scancodes), mouse and wheel, the remote pointer, and text clipboard both ways. Passwords can be saved in the keyring, and a refused one is asked again.
- RDP server certificates: one a trusted authority vouches for is accepted; any other is shown with its fingerprint to trust once or always (kept in `known_rdp_hosts`), and a changed one is refused. No password is sent before this check.
- RDP through SSH jump hosts, or directly or through a proxy, with the same toolbar and View Only as VNC.
- Open in FreeRDP's Own Window (per connection or folder): FreeRDP 3, if installed, shows the RDP connection instead, through the same route and certificate check; the password goes to it privately, never on its command line, and is saved only once FreeRDP has logged in with it.
- Variables in any connection setting: `<V:name>` from the connection, its folders or Preferences; `<ENV:NAME>` from this computer; `<ASK:question>` and `<HIDDEN:question>`, asked when connecting.
- Commands run on this computer before connecting (a failure stops the connection) and after disconnecting, per connection or folder.
- Expect rules per connection or folder: when the output matches, a reply is typed, once or every time.
- Keyword highlighting: words matching rules in Preferences are shown in a colour in every terminal.
- Session logs to plain text files, per connection or folder, with answers to hidden questions masked; the folder is set in Preferences.
- Macros: record what you type from the main menu, edit them in Manage Macros, play one from the menu or once a connection is up.
- `hostdeck connect NAME [--macro MACRO]` opens a saved connection, in the running window if Hostdeck is open.
- Typing into all panes of a tab, or into every terminal, from the main menu; a keyboard on the tab shows it.
- Clusters: saved sets of connections that open together in one tab, in a grid, with typing going to all of them.
- The vault: keep saved passwords in a file encrypted with a master password (age) instead of the desktop's keyring (Preferences → Connections → Passwords). Switching moves the saved passwords across; the master password can be changed, and the vault locked.
- Generate SSH Key (main menu): Ed25519, ECDSA or RSA, with an optional passphrase, saved in OpenSSH's format; the public key is shown to copy.
- Templates: save a connection as a template from its right-click menu, start new connections from one (+ menu → New from Template), and edit or delete them in Manage Templates.
- Command palette (Ctrl+Shift+P, or the main menu): type a few letters of any menu command, saved connection, macro, cluster or template, then Enter.
- Wake-on-LAN: a connection or folder can name the computer's MAC address (and a broadcast address); connecting sends the magic packet unless the computer already answers, then waits up to a minute for it.
- Import Connections… (+ menu): Ásbrú Connection Manager (`asbru.yml` or an export), MobaXterm (`.mxtsessions` or `MobaXterm.ini`), Remmina (`.remmina` files) and PuTTY (session files or a registry export), with their folders, each tool into a new folder. Saved passwords are never imported; one summary lists what was left out.
- Find in a terminal's scrollback (Ctrl+Shift+G, or the main menu): matches as you type, Enter for older ones and Shift+Enter for newer; case counts only when you type a capital.
- Links in terminals: web addresses, and links programs mark themselves, open in your browser with Ctrl+click.
- Favourites and Recently Used at the top of the sidebar; Add to Favourites (or Remove) is in a connection's menu, and the last eight connections opened are listed.
- Keep-alive text, per connection or folder: typed into a terminal session after a set time without output, for servers that drop quiet sessions.
- Export… in a folder's menu writes a copy of the folder, its subfolders and connections into a directory of your choice, as connection files (never passwords).
- Keyboard: F6 (Ctrl+F6 inside a terminal or remote desktop) moves between the sidebar and the open tab; Shift+F10 or the Menu key opens a sidebar row's menu.
- Screen readers get a name for every text field, terminal (after its connection), remote desktop, file row and sidebar row, and hear whether a row is a folder or which kind of connection it is.
- `hostdeck version` and `./install.sh --uninstall`.
- Hostdeck's own icon.
- SSH Keys (main menu): a two-pane window that stays quick with hundreds of keys. The list finds keys by name, comment or connection, filters them (Needs Attention, PuTTY, Unused) and groups them: keys in `~/.ssh`, keys connections use from other folders, and key files they name that weren't found. Each key shows its type, fingerprint (with OpenSSH's randomart picture), public key, safety notes (short RSA, DSA, no passphrase) and the connections that use it, which open or edit from there. Copy its public key, or copy it to a saved connection's server as `ssh-copy-id` does; set, change or remove its passphrase; show it in Files or move it to the Trash; generate, or import a key, converting PuTTY `.ppk` keys (any version) to OpenSSH with the same passphrase; and point connections whose key file isn't on this computer at a matching key or one you choose.
- Shared folders: directories of connection files that others share through git or a synced folder show as folders at the top of the sidebar (Preferences → Connections → Shared Folders). Deleting one stops sharing it and leaves its files; Reload Connections (main menu) picks up changes made on disk.

### Changed

- The key file of a connection, folder or credential profile is now picked from the keys Hostdeck knows about (searchable, with each key's type), or any file through **Other Key File…**, instead of typed as a path.
- Hostdeck starts at most of the screen's size (never smaller than 1200×760), and its dialogs grow with the window instead of keeping one small size.
- Inside a terminal or remote desktop, F9 now goes to the program (htop's Kill, Midnight Commander's menu); Ctrl+F9 shows or hides the sidebar anywhere.
- The menu entry and icon are named after the app id, `io.github.revtex.Hostdeck`, so desktops match the window to its menu entry on Wayland as well as X11.
- The Files page says "Folder" or "Link" under those entries' names.
- Generate SSH Key moved from the main menu into SSH Keys (the command palette still has it).
- Saving connections now removes only files Hostdeck can read as a connection or folder; a damaged or unrelated `.toml` file is left alone.

### Fixed

- The About window shows Hostdeck's icon instead of a missing-image picture.
- On a large screen, the contents of dialogs and the sidebar now widen with the bigger window instead of staying at their old width in the middle.
- Escape closes the command palette.
- Arrow keys move through a sidebar row's right-click menu.
- Folder names in the sidebar line up with their icons.
- A PuTTY key with a passphrase asks for it when logging in, instead of being skipped.

[Unreleased]: https://github.com/revtex/hostdeck/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/revtex/hostdeck/releases/tag/v0.1.0
