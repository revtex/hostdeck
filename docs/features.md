# Features

The checklist Hostdeck is built against. It lists the features of MobaXterm (v26.7) and Ásbrú Connection Manager (v6.4.1), taken from their own sites and docs on 2026-12-14, plus a few ideas from Remmina, Tabby, Termius and Royal TS. Hostdeck is Linux-only, so Windows-only conveniences are left out or marked won't do.

Sources: [MobaXterm features](https://mobaxterm.mobatek.net/features.html), [MobaXterm docs](https://mobaxterm.mobatek.net/documentation.html), [Ásbrú repo](https://github.com/asbru-cm/asbru-cm), [Ásbrú docs](https://docs.asbru-cm.net/).

Status: done, partial (say what is missing), missing, or won't do (say why). The milestone column refers to [roadmap.md](roadmap.md).

## Connection types

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Local shell terminal | both | missing | 2 | VTE spawns the user's shell |
| SSH terminal | both | missing | 3 | Built-in (`russh`), no `ssh` binary needed |
| SFTP file browser | both | missing | 4 | Beside the terminal, over the same connection |
| SCP transfers | MobaXterm | won't do | | SFTP covers it; OpenSSH has deprecated the SCP protocol |
| Telnet | both | missing | 5 | Written in-house |
| Serial (RS-232, USB serial) | both | missing | 5 | `serialport` |
| Mosh | both | missing | 5 | Built-in SSH starts `mosh-server`; local `mosh-client` is an optional helper |
| FTP / FTPS file browser | both | missing | 5 | `suppaftp` |
| Docker container exec | new | missing | 5 | `docker` is an optional helper |
| Kubernetes pod exec | new | missing | 5 | `kubectl` is an optional helper |
| VNC in a tab | both | missing | 6 | Pure-Rust RFB client; VeNCrypt added by us |
| RDP in a tab | both | missing | 7 | IronRDP |
| Open RDP in FreeRDP instead | Ásbrú | missing | 7 | Per-connection fallback; `xfreerdp` is an optional helper |
| Generic "run this command" connection | Ásbrú | missing | 8 | |
| Rlogin | MobaXterm | won't do | | Obsolete and unencrypted |
| XDMCP | MobaXterm | missing | later | |
| SPICE | Remmina | missing | later | Likely through the rdw widgets once they stabilise |
| 3270 terminal, WebDAV | Ásbrú | missing | later | |

## SSH

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Password, public key, keyboard-interactive (2FA) logins | both | missing | 3 | |
| SSH agent and OpenSSH certificates | both | missing | 3 | |
| FIDO (`sk-`) keys | Termius | partial | 3 | Only through ssh-agent: `russh` has no native support yet |
| Kerberos / GSSAPI | | missing | later | `russh` has hooks but no mechanism |
| Host-key check against `~/.ssh/known_hosts`, fingerprint dialog | both | missing | 3 | |
| Jump hosts, chained | both | missing | 3 | Also for Telnet, RDP and VNC through the gateway (MobaXterm) |
| SOCKS / HTTP proxy per connection, global default | both | missing | 3 | |
| Keepalive, keep-alive string, auto-reconnect | both | missing | 3 | |
| Agent forwarding | both | missing | 4 | |
| X11 forwarding to the local display | both | missing | 4 | Linux already has an X server (or Xwayland); no built-in X server needed |
| Local, remote and dynamic (SOCKS) port forwards | both | missing | 4 | |
| Graphical tunnel manager: saved tunnels, start/stop, status | MobaXterm | missing | 4 | |
| SFTP browser follows the terminal's folder | MobaXterm | missing | 4 | Where the remote shell reports it (OSC 7) |
| Edit a remote file locally, upload on save | MobaXterm | missing | 4 | Opens in the user's own editor |
| Drag-and-drop transfers with a queue | MobaXterm | missing | 4 | |
| Key generator | MobaXterm | missing | 8 | |
| Zmodem | Tabby | missing | later | |

## Terminal

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Tabs | both | missing | 2 | |
| Split panes | both | missing | 2 | |
| Detach a tab into its own window | MobaXterm | missing | 2 | |
| Colour themes, fonts, scrollback search, clickable links | both | missing | 2 | |
| Keyword highlighting rules | MobaXterm | missing | 8 | |
| Session log to file | both | missing | 8 | Opt-in; known secrets masked |
| Quake-style drop-down window | Tabby | missing | later | |

## Organising connections

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Folder tree in a sidebar | both | missing | 2 | |
| Settings inherited from the folder | Royal TS | missing | 2 | |
| Instant search, favourites, recently used | new | missing | 2 | |
| Quick-connect bar (`user@host:port`, `serial:/dev/ttyUSB0`) | new | missing | 2 | |
| Templates for new connections | Ásbrú | missing | 8 | |
| Command palette | new | missing | 8 | |
| Import `~/.ssh/config` | new | missing | 2 | |
| Import from Ásbrú, MobaXterm, Remmina, PuTTY | new | missing | 8 | |
| Export and import per folder | MobaXterm | missing | 2 | The store is readable TOML files |
| Shared connection folders | MobaXterm | missing | 8 | A git repo or synced folder of TOML files; no cloud service |
| Wake-on-LAN before connecting | Ásbrú | missing | 8 | |

## Secrets

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Passwords in the system keyring (Secret Service) | Ásbrú | missing | 3 | GNOME Keyring, KWallet, KeePassXC |
| Encrypted vault file with a master password | MobaXterm | missing | 8 | `age` with a passphrase |
| Credential profiles shared by many connections | Royal TS | missing | 3 | |
| Variables (global and per connection) | Ásbrú | missing | 8 | |

## Automation

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Send input to many terminals (MultiExec, clusters) | both | missing | 8 | Saved clusters and ad-hoc |
| Expect-style rules: match output, send a reply | Ásbrú | missing | 8 | Auto-login, sudo, network-gear enable mode |
| Macros: record, replay, run from the command line | MobaXterm | missing | 8 | |
| Local commands before and after connecting | Ásbrú | missing | 8 | |

## Look and feel

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| GTK4 / libadwaita, light and dark | new | missing | 2 | |
| Legion palette when it is installed | new | missing | 2 | Through CSS variables |
| Keyboard-first, screen-reader labels | new | missing | 9 | |
| Tray icon | Ásbrú | missing | later | |

## Won't do

| Feature | From | Why |
| --- | --- | --- |
| Built-in X server | MobaXterm | Linux has one already |
| Built-in TFTP, HTTP, FTP, SSH, Telnet, NFS servers and cron | MobaXterm | A different product; the system's own servers do this better |
| Bundled Unix tools and package manager | MobaXterm | Linux has them |
| Network tools (port lister, packet capture, iperf) | MobaXterm | Out of scope for v1; may come back as "later" |
| Text editor and diff tools | MobaXterm | The user's own editor is used |
