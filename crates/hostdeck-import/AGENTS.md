# hostdeck-import

## Purpose

Parsers that turn other tools' files (`~/.ssh/config`, Ásbrú, MobaXterm, Remmina, PuTTY) into Hostdeck connections and folders. Text in, connections out: no file access, no UI.

## Ownership

- `src/lib.rs`: module list; `Format` (Ásbrú, MobaXterm, Remmina, PuTTY) with `label()`; `detect(file name, text)` by extension (`.yml`/`.yaml` with `environments`, `.mxtsessions`, `.ini` with `[Bookmarks`, `.remmina`, `.reg` with `SimonTatham\PuTTY`) or content (PuTTY session lines, a `[remmina]` section); `import(format, &[(file name, text)])`, which merges several files into one tree.
- `src/tree.rs`: `ImportedTree` (`root` folder with an empty name, `skipped` lines); adding connections and folders by path, merging folders by name; the one "saved password isn't imported" line.
- `src/ini.rs`: `[section]` and `key=value` text, shared by MobaXterm, Remmina and PuTTY.
- `src/text.rs`: `decode()` (UTF-8, UTF-16 with a byte order mark, else Windows-1252) and the `[user@]host[:port]` jump address.
- `src/ssh_config.rs`: `parse()` reads `~/.ssh/config` text into connections. It reads `Host` blocks with plain names (`HostName`, `User`, `Port`, `IdentityFile`, `ProxyJump`; the first value wins, as in OpenSSH), skips patterns and `Match` blocks, and lists every line it couldn't use (`Include`, bad ports) with its line number.
- `src/asbru.rs`: Ásbrú's `asbru.yml` or export: groups become folders by `parent`; methods SSH and SFTP to SSH, MOSH, Telnet, FTP (security none), RDP (rdesktop, xfreerdp), VNC, Serial (cu) (`-l`, `-s` in `options`), Generic Command (local, command in `ip`); host, port, user (`passphrase user` with public-key login), key, jump host (`use proxy: 3`, for SSH, RDP and VNC). Other methods, other proxies and broken parents are reported.
- `src/mobaxterm.rs`: `.mxtsessions` or `MobaXterm.ini` bookmarks: `SubRep` folders; types 0 SSH (key, jumps, SOCKS 5 or HTTP proxy), 1 Telnet, 4 RDP, 5 VNC, 6 FTP, 7 SFTP as SSH (key), 12 Mosh, 8 serial (a standard speed only; the COM port is reported). Field positions and their sources are in the file's header.
- `src/remmina.rs`: one `.remmina` file: `group` folders split on `/`; SSH, SFTP (as SSH), RDP (`DOMAIN\user`), VNC and GVNC; `server` with ports and IPv6 brackets; `ssh_privatekey`. SSH tunnels are reported.
- `src/putty.rs`: a session file (name from the `%XX`-escaped file name) or a `.reg` export: ssh, telnet and serial (line, speed, format, flow control); `user@host`, port, key file, SOCKS 5 or HTTP proxy. `Default Settings` is passed over; other protocols and proxies are reported.

## Local Contracts

- Depends on `hostdeck-core`, and on `yaml-rust2` for Ásbrú's YAML. The caller reads the files and decides where the connections go.
- Never fails on odd input: anything not understood is skipped and reported, never guessed.
- Never imports secrets: password and passphrase fields are left out and reported once per connection ("NAME: its saved password isn't imported").
- Connections come without ids; the store gives them ids.

## Work Guidance

- Each importer gets its own file and unit tests built from small sample texts written in the tool's format, never from real files in the user's home.

## Verification

- `cargo test -p hostdeck-import`; `scripts/check.sh` for everything.

## Child DOX Index

None.
