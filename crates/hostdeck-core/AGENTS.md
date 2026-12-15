# hostdeck-core

## Purpose

The pure logic every other crate shares: names, folders, test-run detection, the connection model and tree, credential profiles, search, quick-connect parsing, proxy addresses, SSH, Telnet, serial and FTP plans, the `docker` and `kubectl` command lines, Mosh start-up text, saved tunnels, remote paths, app settings and terminal colours. No GUI toolkit, no external programs.

## Ownership

- `src/lib.rs`: module list.
- `src/naming.rs`: every name the app goes by (`DISPLAY_NAME`, `COMMAND`, `APP_ID`), the home, config and cache folders, `known_hosts()`, `known_rdp_hosts()`, `freerdp_logs()` (the private folder for FreeRDP's log files), `expand_home()`, and `test_dir()`, the one check for a test run (`HOSTDECK_CONFIG_DIR`).
- `src/model.rs`: `Protocol` (with labels, default ports and which ones open yet), `Settings` (every field optional, including the serial, Kubernetes, FTP and VNC ones; `inherit` fills gaps from a folder), `Connection` and `Folder`.
- `src/tree.rs`: `Tree`, the folder tree: find, add, move, rename and remove folders and connections, and resolve a connection's inherited settings.
- `src/tunnel.rs`: `Tunnel` (local, remote or dynamic; listen and target addresses), their parsers, and the saved tunnels across the tree (`all`, `owners`, `put`, `remove`).
- `src/remote_path.rs`: paths on the server (`join`, `parent`, `name`, `check_name`) and `from_uri` for the folder a shell reports (OSC 7).
- `src/credentials.rs`: `CredentialProfile` (name, user, key file; never a password) and how a profile fills a connection's gaps.
- `src/proxy.rs`: `parse()` for proxy addresses (`socks5://`, `http://`, `none`).
- `src/ssh_plan.rs`: `plan()` turns resolved settings into an `SshPlan`: jump hosts, target, proxy, keepalive, reconnect, and each hop's keyring key, X11 and agent forwarding; the keyring key names; `endpoint()`, a login's host, port, user and keyring key (FTP uses it too).
- `src/term_plan.rs`: `TelnetPlan` and `SerialPlan` (speed, line format such as `8N1`, flow control and its choices) from settings.
- `src/ftp_plan.rs`: `FtpPlan` (host, port, user, encryption and its choices, keyring key) from settings.
- `src/vnc_plan.rs`: `VncPlan` (host, port with display numbers, keyring key, view only, scaling) and its route: an SSH plan for the last jump host (the gateway), or the proxy; RDP takes its route the same way.
- `src/rdp_plan.rs`: `RdpPlan` (host, port, user and Windows domain from `DOMAIN\user`, keyring key, route as for VNC, view only, scaling, FreeRDP's own window, desktop size) and `fit_size` (a tab's size as a desktop size: even width, at most 8192) (tested).
- `src/rdp_hosts.rs`: the known RDP hosts file (`host port SHA-256`): `fingerprint`, `check` (trusted, changed with its line, unknown) and `entry` (tested).
- `src/freerdp.rs`: the optional FreeRDP 3 helper: the programs looked for, its arguments (one a line on its standard input: the local relay, the one certificate to accept, the login, size, title, scaling or following the window's size), `log_env`, which sends its log to a file, and `Log`, what its log lines say (logged in, a refused login, the last error worth showing) (tested).
- `src/scancodes.rs`: `scancode()`: an XKB key code as an RDP scancode (`0xE0..` for extended keys) (tested).
- `src/desktop.rs`: showing a remote desktop: `place` (scaled to fit or actual size, centred), `to_remote` (view point to remote pixel), pointer and wheel button bits, `HeldKeys` (a key is let go as the code and keysym it went down as) and `CTRL_ALT_DEL`.
- `src/exec.rs`: the `docker exec` and `kubectl exec` command lines, starting bash when the container has it.
- `src/mosh.rs`: the `mosh-server` command, parsing its `MOSH CONNECT` line, the `mosh-client` command, and refusing jump hosts and proxies.
- `src/search.rs`: `search()`: every word must match the name, protocol, address, folder path or tags.
- `src/quick.rs`: `parse()` turns quick-connect text (`user@host:port`, `rdp://…`, `serial:/dev/…`, `local`) into a connection.
- `src/app_settings.rs`: `AppSettings` (style, terminal font, scrollback, copy on select, default proxy), clamped to sane values.
- `src/colours.rs`: the 16-colour terminal palettes for dark and light backgrounds, and `is_light()`.

## Local Contracts

- No dependency on GTK, X11 or any other crate of this workspace. The one outside crate is `serde`, so the model can be saved by `hostdeck-store`; core itself reads and writes no files.
- Names and folders are read only through `naming`; no other file hard-codes them.

## Work Guidance

- Every public function has a unit test in the same file.

## Verification

- `cargo test -p hostdeck-core`; `scripts/check.sh` for everything.

## Child DOX Index

None.
