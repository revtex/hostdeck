# Hostdeck

A modern, fast, open-source connection manager for Linux. Hostdeck keeps all your servers and devices in one searchable tree, and opens each one in a tab: SSH terminals with a file browser and tunnels beside them, RDP and VNC desktops, Telnet, serial ports, Mosh, local shells, and Docker or Kubernetes containers. It is written in Rust with GTK4 and libadwaita, in the spirit of MobaXterm and Ásbrú Connection Manager.

**Status: early development.** You can organise connections in folders and open local terminals and SSH sessions in tabs and split panes. SFTP, tunnels and the other protocols come in the next milestones. [docs/roadmap.md](docs/roadmap.md) shows the plan, and [docs/features.md](docs/features.md) tracks every feature.

## Install

From a checkout, for the current user, with no admin rights:

```sh
./install.sh
```

It builds a release binary, installs it to `~/.local/bin/hostdeck`, and adds Hostdeck to the application menu. Building needs Rust (stable) and the development packages for GTK 4.18 or newer, libadwaita 1.7 or newer and VTE for GTK4 (on Arch and CachyOS: `gtk4 libadwaita vte4`).

## Use

| Command | What it does |
| --- | --- |
| `hostdeck` | start |
| `hostdeck help` | list the commands |

Connections are saved in `~/.config/hostdeck/connections/`, one readable TOML file each, with a folder for each sidebar folder. They never hold passwords.

### SSH

- SSH is built in; the system `ssh` program isn't used. Logins try your key file (or your SSH agent's keys, then `~/.ssh/id_ed25519`, `id_ecdsa` and `id_rsa`), then keyboard-interactive, then a password.
- Host keys are checked against `~/.ssh/known_hosts`, the same file OpenSSH uses. A new host shows its fingerprint first; a changed key is refused and the message names the line to remove.
- Jump hosts go in a connection's Jump Hosts field, separated by commas: saved connections by name, or `user@host:port`. Proxies are `socks5://host:port` or `http://host:port`, per connection or folder, with a default under Preferences → Connections.
- Passwords and key passphrases are saved in the system keyring (GNOME Keyring, KWallet or KeePassXC) only when you switch on Save in Keyring. Right-click a connection and choose Forget Saved Passwords to remove them.
- Credential profiles (Preferences → Connections) hold a user name, key file and password that many connections can share. They're kept in `~/.config/hostdeck/credentials.toml`, with the password in the keyring.
- When a session ends, press Enter in its pane to connect again. With Reconnect on, a dropped connection comes back by itself.

| Shortcut | What it does |
| --- | --- |
| Ctrl+Shift+T | new local terminal |
| Ctrl+Shift+N | new connection |
| Ctrl+Shift+L | quick connect |
| Ctrl+Shift+F | search connections |
| F9 | show or hide the sidebar |
| Ctrl+Alt+R / Ctrl+Alt+D | split the pane right / down |
| Ctrl+Shift+W | close the pane |
| Ctrl+Shift+C / Ctrl+Shift+V | copy / paste in a terminal |
| Ctrl+, | preferences |
| Ctrl+Shift+Q | quit |

## Helper programs

Hostdeck has SSH, SFTP, Telnet, serial, VNC and RDP built in. These optional programs add more. Without one, only the feature that needs it is turned off, with a message saying what to install.

| Program | Needed for | Status |
| --- | --- | --- |
| `mosh-client` | Mosh connections | planned |
| `docker` | Docker container terminals | planned |
| `kubectl` | Kubernetes pod terminals | planned |
| `xfreerdp` (FreeRDP 3, X11) | "Open in FreeRDP" for RDP features the built-in client lacks | planned |

## Development

`scripts/check.sh` runs formatting, the 450-line limit, the 4-star maintainability limits (`scripts/quality.py`), the architecture check, lint, the tests, and the dependency licence and vulnerability checks; each part's commands are in `scripts/checks/`. Before a commit, run `scripts/scan-personal.sh`. Start with [AGENTS.md](AGENTS.md); [docs/architecture.md](docs/architecture.md) explains how the parts fit and why.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
