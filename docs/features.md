# Features

The checklist Hostdeck is built against. It lists the features of MobaXterm (v26.7) and Ásbrú Connection Manager (v6.4.1), taken from their own sites and docs on 2026-12-14, plus a few ideas from Remmina, Tabby, Termius and Royal TS. Hostdeck is Linux-only, so Windows-only conveniences are left out or marked won't do.

Sources: [MobaXterm features](https://mobaxterm.mobatek.net/features.html), [MobaXterm docs](https://mobaxterm.mobatek.net/documentation.html), [Ásbrú repo](https://github.com/asbru-cm/asbru-cm), [Ásbrú docs](https://docs.asbru-cm.net/).

Status: done, partial (say what is missing), missing, or won't do (say why). The milestone column refers to [roadmap.md](roadmap.md).

## Connection types

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Local shell terminal | both | done | 2 | The user's shell, or a saved command in a saved folder, on a pty Hostdeck reads |
| SSH terminal | both | done | 3 | Built-in (`russh`), no `ssh` binary needed; resizes, splits, the saved command instead of a shell |
| SFTP file browser | both | done | 4 | A Files page in the sidebar, over the focused terminal's connection: browse, new folder, rename, delete (folders with their contents) |
| SCP transfers | MobaXterm | won't do | | SFTP covers it; OpenSSH has deprecated the SCP protocol |
| Telnet | both | done | 5 | Written in-house: binary, echo, terminal type and window size; no login automation yet |
| Serial (RS-232, USB serial) | both | done | 5 | `serialport`: speed, line format (such as 8N1), flow control; the ports found are offered in the dialog. No break signal yet |
| Mosh | both | done | 5 | Built-in SSH starts `mosh-server`; local `mosh-client` is an optional helper. Not through jump hosts or proxies (Mosh's UDP can't follow them) |
| FTP / FTPS file browser | both | done | 5 | `suppaftp`: opens in the Files page with the same actions and transfer queue as SFTP; explicit or implicit TLS, or none |
| Docker container exec | new | done | 5 | `docker exec -it` in a terminal tab; `docker` is an optional helper |
| Kubernetes pod exec | new | done | 5 | `kubectl exec -it` with namespace, context and container; `kubectl` is an optional helper |
| VNC in a tab | both | partial | 6 | vnc-rs in a tab: scaling, keyboard, mouse, remote pointer, clipboard, view only, through SSH jump hosts. Missing: VeNCrypt/TLS (vnc-rs has no hook for it; use jump hosts) and clipboard text beyond ASCII (vnc-rs sends UTF-8 where RFB wants Latin-1) |
| RDP in a tab | both | partial | 7 | IronRDP in a tab: NLA or TLS login, `DOMAIN\user`, certificate check with its own known-hosts file, desktop sized to the tab, scaling, keyboard as scancodes, mouse, remote pointer, text clipboard, view only, through SSH jump hosts. Missing: resizing with the tab, sound, drives, printers, smart cards, Kerberos, RD Gateway |
| Open RDP in FreeRDP instead | Ásbrú | done | 7 | Per connection or folder; FreeRDP 3 (`xfreerdp3` or `sdl-freerdp3`) is an optional helper, reached through a local relay that takes the tab's route, told to accept only the certificate Hostdeck checked |
| Generic "run this command" connection | Ásbrú | done | 8 | A Local Shell connection with a command: it runs through the shell on Hostdeck's own pty, so expect rules, highlighting and logs work on it |
| Rlogin | MobaXterm | won't do | | Obsolete and unencrypted |
| XDMCP | MobaXterm | missing | later | |
| SPICE | Remmina | missing | later | Likely through the rdw widgets once they stabilise |
| 3270 terminal, WebDAV | Ásbrú | missing | later | |

## SSH

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Password, public key, keyboard-interactive (2FA) logins | both | partial | 3 | All built; key logins tested against local servers, password and keyboard-interactive not yet tested against a server |
| SSH agent and OpenSSH certificates | both | partial | 3 | Agent keys tested; user certificates (`KEY-cert.pub`) built but not yet tested |
| FIDO (`sk-`) keys | Termius | partial | 3 | Only through ssh-agent: `russh` has no native support yet |
| Kerberos / GSSAPI | | missing | later | `russh` has hooks but no mechanism |
| Host-key check against `~/.ssh/known_hosts`, fingerprint dialog | both | done | 3 | Trust and save, or connect once; a changed key is refused with the line to remove. Host certificates aren't accepted yet |
| Jump hosts, chained | both | partial | 3 | SSH through any number of jump hosts (saved connections or `user@host:port`); a jump host's own jump setting isn't followed. VNC and RDP go through them too; Telnet through a gateway comes later |
| SOCKS / HTTP proxy per connection, global default | both | partial | 3 | SOCKS5 and HTTP CONNECT, per connection or folder and a default in Preferences; no proxy logins yet; tested against fake proxies only |
| Keepalive, keep-alive string, auto-reconnect | both | done | 3, 9 | Keepalive (default 30 s), auto-reconnect, and a keep-alive text typed after a set time without output (any terminal protocol) |
| Agent forwarding | both | done | 4 | Per connection or folder, off by default; tested with `ssh-add -l` through the forwarded socket |
| X11 forwarding to the local display | both | done | 4 | Per connection or folder, off by default, with a fake cookie for the server; a server's refusal is reported. Tested with `xclock`. Linux already has an X server (or Xwayland) |
| Local, remote and dynamic (SOCKS) port forwards | both | done | 4 | Saved per SSH connection; each runs on its own connection; SOCKS5 without login |
| Graphical tunnel manager: saved tunnels, start/stop, status | MobaXterm | done | 4 | Main menu → Tunnels: add, edit, delete, a switch per tunnel, and why one stopped |
| SFTP browser follows the terminal's folder | MobaXterm | done | 4 | Where the remote shell reports it (OSC 7); a toggle on the Files page |
| Edit a remote file locally, upload on save | MobaXterm | done | 4 | Opens in the desktop's app for the file type; each save is uploaded; copies are kept in a private cache folder and removed |
| Drag-and-drop transfers with a queue | MobaXterm | partial | 4 | Queue with progress and cancel; uploads by drop or file picker, downloads by file picker. Dropping files in is built but not tested on screen; dragging files out to the desktop and folder transfers are missing |
| Key generator | MobaXterm | done | 8 | Ed25519, ECDSA P-256 or RSA 4096, optional passphrase, saved in OpenSSH's format without replacing a file; shows the public key to copy |
| SSH key manager, PuTTY keys | MobaXterm | done | 9 | SSH Keys (main menu): a searchable, filtered two-pane list of the keys in `~/.ssh`, keys used from elsewhere and key files that weren't found; each key's type, fingerprint and randomart, public key, safety notes and the connections that use it; copy the public key or copy it to a saved connection's server; change its passphrase, show it in Files, move it to the Trash; import a key, converting `.ppk` (PuTTY 2 and 3) to OpenSSH with the same passphrase; `.ppk` files also log in directly; key paths that aren't here are pointed at a matching or chosen key |
| Zmodem | Tabby | missing | later | |

## Terminal

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Tabs | both | done | 2 | |
| Split panes | both | done | 2 | Right and down, nested; a split starts the same connection again |
| Detach a tab into its own window | MobaXterm | partial | 2 | Built (drag a tab out of the window); not yet tested on screen |
| Colour themes, fonts, scrollback search, clickable links | both | done | 2, 9 | Colours follow the app style; font and scrollback in Preferences; find in the scrollback (Ctrl+Shift+G); web links and OSC 8 links open with Ctrl+click |
| Keyword highlighting rules | MobaXterm | done | 8 | Regular expressions in Preferences, each with a colour, bold and any-case; every terminal session |
| Session log to file | both | done | 8 | Opt-in per connection or folder; plain text (escapes dropped), answers to hidden questions masked, 0600 files in a folder set in Preferences |
| Quake-style drop-down window | Tabby | missing | later | |

## Organising connections

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Folder tree in a sidebar | both | done | 2 | Nested folders; add, edit, move, duplicate and delete from the right-click menu |
| Settings inherited from the folder | Royal TS | done | 2 | Host, port, user, key, jump host, command and working folder |
| Instant search, favourites, recently used | new | done | 2, 9 | Search by name, address, protocol, folder and tags; Favourites and Recently Used (the last eight) at the top of the sidebar |
| Quick-connect bar (`user@host:port`, `serial:/dev/ttyUSB0`) | new | done | 2 | Parses every protocol |
| Templates for new connections | Ásbrú | done | 8 | Save as Template from the right-click menu; New from Template in the + menu; Manage Templates edits them. Kept in `templates.toml` |
| Command palette | new | done | 8 | Ctrl+Shift+P: menu commands with their shortcuts, connections, macros, clusters and templates; every typed word must match |
| Import `~/.ssh/config` | new | partial | 2 | Plain `Host` entries into an "SSH config" folder; `Include` and `Match` are skipped and reported |
| Import from Ásbrú, MobaXterm, Remmina, PuTTY | new | done | 8 | Import Connections… in the + menu: `asbru.yml` or an Ásbrú export, `.mxtsessions` or `MobaXterm.ini`, `.remmina` files, PuTTY session files or a `.reg` export; each tool into its own new folder. Passwords and unsupported session types are listed as left out |
| Export and import per folder | MobaXterm | done | 2, 9 | Export… writes a folder as a directory of connection files; add it back as a shared folder, or copy it into `connections/` |
| Shared connection folders | MobaXterm | done | 8 | A git repo or synced folder of TOML files, no cloud service. Added in Preferences; shown at the top of the tree; deleting stops sharing; Reload Connections rereads the files |
| Wake-on-LAN before connecting | Ásbrú | done | 8 | MAC and broadcast address per connection or folder; skipped when the computer already answers; a direct connection waits up to a minute |

## Secrets

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Passwords in the system keyring (Secret Service) | Ásbrú | done | 3 | GNOME Keyring, KWallet, KeePassXC; saved only when the user asks, forgotten from the right-click menu |
| Encrypted vault file with a master password | MobaXterm | done | 8 | `age` with a passphrase. Chosen in Preferences instead of the keyring; saved passwords move across; change the master password or lock the vault |
| Credential profiles shared by many connections | Royal TS | done | 3 | User, key file and keyring password; picked per connection or folder |
| Variables (global and per connection) | Ásbrú | done | 8 | `<V:name>` (global, folder, connection), `<ENV:NAME>`, `<ASK:question>`, `<HIDDEN:question>`, in every text setting |

## Automation

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| Send input to many terminals (MultiExec, clusters) | both | done | 8 | Type into all panes of a tab or every terminal (menu); saved clusters open as one shared tab in a grid |
| Expect-style rules: match output, send a reply | Ásbrú | done | 8 | Per connection or folder: a regular expression, the reply (variables and hidden answers allowed), Enter or not, once or every time |
| Macros: record, replay, run from the command line | MobaXterm | done | 8 | Record from the menu, edit in caret notation, play from the menu or once connected; `hostdeck connect NAME --macro MACRO` |
| Local commands before and after connecting | Ásbrú | done | 8 | Through `/bin/sh` with `HOSTDECK_*` details; a failing command before stops the connection |

## Look and feel

| Feature | From | Status | Milestone | Notes |
| --- | --- | --- | --- | --- |
| GTK4 / libadwaita, light and dark | new | done | 2 | Follow the desktop, light or dark, in Preferences |
| Legion palette when it is installed | new | done | 2 | Through libadwaita CSS variables |
| Keyboard-first, screen-reader labels | new | done | 9 | Every action has a menu entry or shortcut, F6 moves between sidebar and tab, Shift+F10 opens row menus; every control has a name for screen readers (checked through AT-SPI, not yet with Orca) |
| Tray icon | Ásbrú | missing | later | |

## Won't do

| Feature | From | Why |
| --- | --- | --- |
| Built-in X server | MobaXterm | Linux has one already |
| Built-in TFTP, HTTP, FTP, SSH, Telnet, NFS servers and cron | MobaXterm | A different product; the system's own servers do this better |
| Bundled Unix tools and package manager | MobaXterm | Linux has them |
| Network tools (port lister, packet capture, iperf) | MobaXterm | Out of scope for v1; may come back as "later" |
| Text editor and diff tools | MobaXterm | The user's own editor is used |
