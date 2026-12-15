# Hostdeck

[![checks](https://github.com/revtex/hostdeck/actions/workflows/checks.yml/badge.svg)](https://github.com/revtex/hostdeck/actions/workflows/checks.yml)

A modern, fast, open-source connection manager for Linux. Hostdeck keeps all your servers and devices in one searchable tree, and opens each one in a tab: SSH terminals with a file browser and tunnels beside them, RDP and VNC desktops, Telnet, serial ports, Mosh, local shells, and Docker or Kubernetes containers. It is written in Rust with GTK4 and libadwaita, in the spirit of MobaXterm and Ásbrú Connection Manager.

**Status: nearing 1.0.** Every milestone on the [roadmap](docs/roadmap.md) is built. [docs/features.md](docs/features.md) tracks every feature, including the few still partial and those planned for later.

## Install

From a checkout, for the current user, with no admin rights:

```sh
./install.sh
```

It builds a release binary, installs it to `~/.local/bin/hostdeck`, and adds Hostdeck to the application menu (under Internet, or Network). Run it again to update; a copy that is running keeps running until you quit it. `./install.sh --uninstall` removes the program, the menu entry and the icon, and leaves your settings and connections. Building needs Rust (stable) and the development packages for GTK 4.18 or newer, libadwaita 1.7 or newer and VTE 0.70 or newer for GTK4 (on Arch and CachyOS: `gtk4 libadwaita vte4`).

Releases appear on the [releases page](https://github.com/revtex/hostdeck/releases) (none yet), ready built for 64-bit PCs (`x86_64`, `amd64`) and 64-bit ARM (`aarch64`, `arm64`). They need Debian 13, Ubuntu 26.04, Fedora 44 or anything newer. In the folder you downloaded to:

| System | Install |
| --- | --- |
| Debian, Ubuntu | `sudo apt install ./hostdeck_*.deb` |
| Fedora | `sudo dnf install ./hostdeck-*.rpm` |
| Others | `tar -xzf hostdeck-*-linux.tar.gz --strip-components=1 -C ~/.local` |

The packages install the libraries they need; with the archive, install GTK4, libadwaita and VTE for GTK4 yourself. If Hostdeck doesn't show in the menu after unpacking the archive, `~/.local/bin` isn't in your `PATH`. `gh attestation verify FILE --repo revtex/hostdeck` proves that a file was built from this repository.

## Use

| Command | What it does |
| --- | --- |
| `hostdeck` | start |
| `hostdeck connect NAME [--macro MACRO]` | open a saved connection (by name, or `Folder/Name`), in the open window if Hostdeck is running, and type a saved macro once it is up |
| `hostdeck version` | show the version |
| `hostdeck help` | list the commands |

Connections are saved in `~/.config/hostdeck/connections/`, one readable TOML file each, with a folder for each sidebar folder. They never hold passwords.

### Organising

- **Templates**: right-click a connection and choose Save as Template; then + → New from Template starts a new connection with its settings. Manage Templates (in the same submenu) edits and deletes them.
- **Favourites and Recently Used** show at the top of the sidebar: right-click a connection (or press Shift+F10 on it) and choose Add to Favourites; the last eight connections you opened are listed under Recently Used.
- **Command palette** (Ctrl+Shift+P): type a few letters of any menu command, connection, macro, cluster or template; Up and Down choose, Enter runs it.
- **Shared folders** (Preferences → Connections → Shared Folders): add a directory that you share with others through git or a synced folder. It shows as a folder at the top of the sidebar, and its connections are saved back into that directory, in the same layout as `connections/`. Deleting it in the sidebar only stops sharing it here; the files stay. After a `git pull` or a sync, choose Reload Connections in the main menu.
- **Export…** in a folder's menu writes a copy of the folder, with its subfolders and connections, into a directory you choose, as the same readable files (never passwords). To use it on another computer, add the directory as a shared folder there, or copy it into `~/.config/hostdeck/connections/`.
- **Import Connections…** (+ menu) takes files from Ásbrú (`~/.config/asbru/asbru.yml` or an export), MobaXterm (an exported `.mxtsessions`, or `MobaXterm.ini`), Remmina (`~/.local/share/remmina/*.remmina`, several at once) and PuTTY (files in `~/.putty/sessions`, or a `.reg` export from Windows). Each tool's connections go into a new folder, with its folders inside. Saved passwords are never imported: save them again when you first connect.
- **Wake-on-LAN**: put the computer's MAC address in a connection's or folder's Wake-on-LAN group (and a broadcast address such as `192.168.1.255`, if the whole-network default doesn't reach it). Connecting then wakes the computer, unless it already answers, and waits up to a minute for it.

### Terminals

- **Find** (Ctrl+Shift+G, or Find in Terminal in the main menu) searches the focused terminal's scrollback as you type. Enter goes to the next match up, Shift+Enter down; case only counts when you type a capital letter. Escape closes the bar.
- **Links**: web addresses in the output, and links programs mark themselves (such as `ls --hyperlink`), are underlined under the pointer; Ctrl+click opens them in your browser.
- **Keep-alive text** (a connection's or folder's Automation group) is typed whenever the session has printed nothing for a while (60 seconds unless you set it), for servers and firewalls that drop quiet sessions. Write it like a macro's keys: `^@` is a key shells ignore, `^M` is Enter.

### SSH

- SSH is built in; the system `ssh` program isn't used. Logins try your key file (or your SSH agent's keys, then `~/.ssh/id_ed25519`, `id_ecdsa` and `id_rsa`), then keyboard-interactive, then a password.
- Host keys are checked against `~/.ssh/known_hosts`, the same file OpenSSH uses. A new host shows its fingerprint first; a changed key is refused and the message names the line to remove.
- Jump hosts go in a connection's Jump Hosts field, separated by commas: saved connections by name, or `user@host:port`. Proxies are `socks5://host:port` or `http://host:port`, per connection or folder, with a default under Preferences → Connections.
- Passwords and key passphrases are saved in the system keyring (GNOME Keyring, KWallet or KeePassXC) only when you switch on Save in Keyring. Right-click a connection and choose Forget Saved Passwords to remove them.
- **The vault**: under Preferences → Connections → Passwords you can keep saved passwords in Hostdeck's vault instead of the keyring: `~/.config/hostdeck/vault.age`, encrypted with [age](https://age-encryption.org) and a master password you choose (so `age -d` can open it too). Hostdeck asks for the master password the first time a saved password is needed, and never saves it; forget it and the vault's passwords are lost. Switching moves your saved passwords across.
- **SSH Keys** (main menu) is a two-pane window: the keys on the left, the chosen key's details on the right (one pane at a time in a narrow window).
  - The list has a search (file name, comment, or the name of a connection that uses the key) and filters: **Needs Attention** (short RSA or DSA keys, keys with no passphrase, key files that weren't found), **PuTTY** and **Unused**. It groups keys in `~/.ssh`, keys connections use from other folders, and key files they name that weren't found.
  - A key's page shows its type, comment, fingerprint (with the randomart picture `ssh-keygen -lv` draws), its public key, what is worth changing about it, and **Used By**: the connections that log in with it (through their folder or credential profile too), each opened or edited from there. A default key (`id_ed25519` and so on) also counts the connections that set no key file.
  - The **+** menu has **Generate…**, which makes an Ed25519 (or ECDSA or RSA) key, with a passphrase if you give one.
  - **Import…** copies a key from anywhere into `~/.ssh`. A PuTTY key (`.ppk`, from any PuTTY version) becomes an OpenSSH key with the same passphrase; the `.ppk` itself works as a key file too.
  - A key's buttons: **Copy to Server** (log in over a saved connection, perhaps with its password one last time, and add the key to `~/.ssh/authorized_keys` there, as `ssh-copy-id` does), **Copy Public Key**, and a menu with **Change Passphrase…** (set, change or remove it; for PuTTY keys, **Convert…** instead), **Show in Files** and **Move to Trash…** (the key and its `.pub`, after saying which connections use it).
  - A key file connections name that isn't here, such as `C:\keys\web.ppk` from imported PuTTY or MobaXterm sessions, has its own page: **Use** a local key with the same name (or the OpenSSH copy converted from it), or **Choose Key File…**.
- A connection's port is filled in for you: its folder's port if that sets one, or the usual one for its type. Type another to change it; left as it is, it keeps following the folder.
- A connection's, folder's or credential profile's key file is picked from a list of the keys Hostdeck knows (those in `~/.ssh` with their type, and key files other connections use), searched by typing; **Other Key File…** picks any file. Its first choice sets no key file and is named after the key a login then uses: **Folder’s key**, **Profile’s key** (the credential profile's) or **Default keys** (your SSH agent, then `~/.ssh/id_ed25519` and the like), in that order; a line under the row names the file.
- Credential profiles (Preferences → Connections) hold a user name, key file and password that many connections can share. They're kept in `~/.config/hostdeck/credentials.toml`, with the password in the keyring. A folder's profile applies to everything inside it that doesn't pick its own; a connection's Credential Profile row then names it, such as "ops (the folder’s)", and an empty User row names the user it gives. A user or key file set on the connection or a folder comes before the profile's.
- When a session ends, press Enter in its pane to connect again. With Reconnect on, a dropped connection comes back by itself.

### Other connections

- **Telnet** opens a terminal on the host's port (23 unless set). The window size and terminal type are sent to the server.
- **Serial** puts the device in Host (`/dev/ttyUSB0`, or a `/dev/serial/by-id/…` name); the button beside it lists the ports found. Speed, line format (`8N1`) and flow control are under Serial Line. To use a port without root, be in the group that owns it (`uucp` on Arch, `dialout` on Debian and Ubuntu).
- **Mosh** logs in with the built-in SSH, starts `mosh-server` there and hands over to your `mosh-client`. It doesn't go through jump hosts or proxies.
- **Docker** runs `docker exec` in the container named in Host; **Kubernetes** runs `kubectl exec` in the pod named in Host, with the namespace, context and container under Kubernetes. Both start bash when the container has it, otherwise sh, unless you set a Command.
- **VNC** shows the remote desktop in a tab, scaled to fit unless you switch Scale to the Window off (the first toolbar button does it for the open tab). Port 0–99 means a display number (5900 and up). Put SSH hosts in Jump Hosts to reach the server encrypted through them; plain VNC is unencrypted. View Only watches without sending keys or mouse, and the keyboard button sends Ctrl+Alt+Delete. The clipboard goes both ways, but only plain ASCII text survives the trip for now.
- **RDP** shows a Windows (or xrdp) desktop in a tab, sized to the tab when it opens. Put `DOMAIN\user` in User for a domain account; leave it empty to be asked. The first time, a server whose certificate no trusted authority vouches for (most of them) shows its fingerprint to trust; a changed certificate is refused, and the message says which line of `known_rdp_hosts` to remove if the change is expected. Jump hosts, scaling, View Only, Ctrl+Alt+Delete and the clipboard work as for VNC, with any clipboard text. Switch on Open in FreeRDP's Own Window for what the tab can't do yet (sound, drives, printers); FreeRDP then connects the same way, and closing the tab closes its window.
- **FTP** opens in the Files page instead of a tab. Encryption is FTPS with explicit TLS unless you choose implicit TLS or none; the server's certificate must be trusted by this computer.

### Files and tunnels

- The **Files** page at the bottom of the sidebar shows the server of the SSH terminal you last clicked in, over SFTP on the same login, or the FTP connection you opened last. Each row's menu downloads, renames or deletes; the header makes folders and uploads. Drop files on the list to upload them. Transfers show under the list with progress and a cancel button.
- Click a file to edit it in your usual app for its type; every save goes back to the server. The copy stays in `~/.cache/hostdeck/edit/` while Hostdeck runs.
- The target button follows the terminal's folder, when the remote shell reports it (many shells do through OSC 7; for others add `printf '\e]7;file://%s%s\a' "$HOSTNAME" "$PWD"` to the prompt).
- **Tunnels** (main menu) are saved with an SSH connection: Local (a port here reaches a host the server can reach), Remote (a port on the server reaches a host here) or SOCKS proxy. Each one's switch opens its own connection, so it keeps running when you close terminals.
- **Forward X11** and **Forward Agent** are under a connection's or folder's settings. Switch them on only for servers you trust: anyone with root there can use your display or your keys while you are connected. X11 needs `xauth` on the server.

### Automation

- **Variables** work in any setting: `<V:name>` takes a variable from the connection, its folders (Variables group, one `name = value` a line) or Preferences → Automation; `<ENV:NAME>` takes one from this computer's environment; `<ASK:question>` and `<HIDDEN:question>` are asked when you connect (hidden answers are typed like a password and masked in logs).
- **Commands before and after** (Automation group) run on this computer through `/bin/sh`, with `HOSTDECK_NAME`, `HOSTDECK_HOST`, `HOSTDECK_USER` and `HOSTDECK_PORT` set. Connecting waits for the command before and stops if it fails, so it can bring up a VPN.
- **Expect rules** type a reply when the output matches a regular expression: once each in order, or every time with Repeat. A connection's own rules replace its folder's. Put `<HIDDEN:Enable password>` in a reply to be asked when you connect rather than saving the password.
- **Highlighting** (Preferences → Automation) shows text matching your rules in a colour in every terminal, such as `error|failed` in red.
- **Session logs** (Save the Session to a Log File, per connection or folder) are plain text, one file per session, in `~/.local/share/hostdeck/logs/` unless Preferences says otherwise.
- **Macros** (main menu → Macros): Record a Macro, type, then Stop Recording and name it. Play it from the same menu, have a connection type it once it is up, or run `hostdeck connect NAME --macro MACRO`. Manage Macros edits the keys, with control keys written `^C`, `^[` and so on, and the pause after each Enter.
- **Typing into many terminals**: Type into All Panes of This Tab, or into Every Terminal, from the main menu. **Clusters** (Manage Clusters) are saved sets of connections that open in one tab, in a grid, with typing going to all of them.

| Shortcut | What it does |
| --- | --- |
| Ctrl+Shift+T | new local terminal |
| Ctrl+Shift+N | new connection |
| Ctrl+Shift+L | quick connect |
| Ctrl+Shift+F | search connections |
| Ctrl+Shift+P | command palette |
| Ctrl+Shift+G | find in the terminal |
| F6 | move between the sidebar and the open tab |
| F9 | show or hide the sidebar |
| Shift+F10 or Menu | open the menu of the sidebar row with the keyboard |
| Ctrl+Alt+R / Ctrl+Alt+D | split the pane right / down |
| Ctrl+Shift+W | close the pane |
| Ctrl+Shift+C / Ctrl+Shift+V | copy / paste in a terminal |
| Ctrl+, | preferences |
| Ctrl+Shift+Q | quit |

Inside a terminal or a remote desktop, F6 and F9 go to the program (htop and Midnight Commander use them); use Ctrl+F6 and Ctrl+F9 there.

Everything can be done from the keyboard: each action has a menu entry, a shortcut, or both, and the command palette finds any of them. Screen readers such as Orca get a name for every control, and are told whether a sidebar row is a folder or which kind of connection it is.

## Helper programs

Hostdeck has SSH, SFTP, FTP, Telnet, serial, VNC and RDP built in. These optional programs add more. Without one, only the feature that needs it is turned off, with a message saying what to install.

| Program | Needed for | Status |
| --- | --- | --- |
| an X server (`DISPLAY`) | X11 forwarding | done |
| an SSH agent (`SSH_AUTH_SOCK`) | agent forwarding, agent logins | done |
| `mosh-client` | Mosh connections | done |
| `docker` | Docker container terminals | done |
| `kubectl` | Kubernetes pod terminals | done |
| `xfreerdp3` or `sdl-freerdp3` (FreeRDP 3, in the freerdp package) | Open in FreeRDP's Own Window, for RDP features the tab lacks | done |

## Development

`scripts/check.sh` runs formatting, the 450-line limit, the 4-star maintainability limits (`scripts/quality.py`), the architecture check, lint, the tests, and the dependency licence and vulnerability checks; each part's commands are in `scripts/checks/`. GitHub Actions runs the same checks on every push and pull request; a `v1.2.3` tag builds a draft release ([AGENTS.md](AGENTS.md) has the steps). Before a commit, run `scripts/scan-personal.sh`. Start with [AGENTS.md](AGENTS.md); [docs/architecture.md](docs/architecture.md) explains how the parts fit and why.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
