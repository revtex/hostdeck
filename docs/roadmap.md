# Roadmap

Each milestone ends with something you can use, `scripts/check.sh` passing, and the features it touched tried for real in a test run. [features.md](features.md) shows which features belong to which milestone.

| # | Milestone | Done when |
| --- | --- | --- |
| 1 | **Scaffold**: project from the starter, feature checklist, design, licence, repositories | `scripts/check.sh` passes; this plan is in the docs |
| 2 | **App shell**: connection model and TOML store, sidebar tree with search, tabs and splits, local-shell terminals (VTE), `~/.ssh/config` import, light/dark and Legion theming | You can organise connections and open local terminals in tabs and splits |
| 3 | **SSH terminals**: `russh` connect, every login method, host-key dialog, jump hosts and proxies, keepalive and reconnect, keyring secrets, credential profiles | Your real hosts connect, including through a jump host |
| 4 | **SSH extras**: SFTP browser and transfer queue, edit-in-place, tunnels manager, X11 and agent forwarding | A file goes both ways; a saved tunnel starts and stops; `xclock` shows up |
| 5 | **Other terminals**: Telnet, serial, Mosh, Docker, Kubernetes, FTP browser | Each connects to a local test server or device |
| 6 | **VNC** in tabs | A test VNC server shows, scales, takes input and shares the clipboard |
| 7 | **RDP** in tabs, with the FreeRDP fallback | A test RDP server (xrdp) and a Windows host work |
| 8 | **Power features**: expect rules, macros, clusters, pre/post commands, variables, encrypted vault, importers, command palette, keyword highlighting, session logs | Each feature tried end to end |
| 9 | **Polish and 1.0.0**: accessibility pass, docs, install | Installed with `install.sh`, found in the menu, started from there |

## Testing servers

Protocol tests run against local test servers, never real hosts. SSH uses throwaway copies of the installed `sshd` run as the user on high ports of `127.0.0.1`, with scratch host keys and client keys (one copy is the jump host). Telnet uses the installed `telnetd` behind `systemd-socket-activate` on a high port, serial a pty pair from `socat`, Mosh the test `sshd` with the installed `mosh-server`, and FTP `pyftpdlib` in a throwaway venv (plain, explicit and implicit TLS, with a scratch CA through `SSL_CERT_FILE`). Docker uses a small throwaway container and Kubernetes a throwaway `kind` cluster. VNC uses the installed TigerVNC `Xvnc` run as the user on a scratch display bound to `127.0.0.1` with a scratch password file, directly and through the test `sshd` as a jump host; the test copy of the app runs on another scratch `Xvnc` display, driven with `xdotool`. RDP uses FreeRDP's shadow server (`freerdp-shadow-cli3`) sharing a scratch `Xvnc` display on `127.0.0.1`, with NLA logins from a scratch SAM file, in a tab and in FreeRDP's own window. The shadow server has no clipboard channel, so the RDP clipboard is tested on xrdp, which will run in a container later, or Windows. The container images are downloads, so they need the user's OK before they are fetched.

## Performance targets

- Window on screen in under 300 ms.
- Under 60 MB of memory at idle with 1,000 saved connections.
- No main-thread task over 8 ms; network and decoding work happen off the main thread.
- Terminal throughput is whatever VTE manages; we add no copies of our own.
