# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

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
