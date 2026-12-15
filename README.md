# Hostdeck

A modern, fast, open-source connection manager for Linux. Hostdeck keeps all your servers and devices in one searchable tree, and opens each one in a tab: SSH terminals with a file browser and tunnels beside them, RDP and VNC desktops, Telnet, serial ports, Mosh, local shells, and Docker or Kubernetes containers. It is written in Rust with GTK4 and libadwaita, in the spirit of MobaXterm and Ásbrú Connection Manager.

**Status: early development.** The project has just been set up; nothing connects yet. [docs/roadmap.md](docs/roadmap.md) shows the plan, and [docs/features.md](docs/features.md) tracks every feature.

## Install

From a checkout, for the current user, with no admin rights:

```sh
./install.sh
```

It builds a release binary, installs it to `~/.local/bin/hostdeck`, and adds Hostdeck to the application menu. Building needs Rust (stable) and, from milestone 2 on, the GTK4, libadwaita and VTE development packages.

## Use

| Command | What it does |
| --- | --- |
| `hostdeck` | start |
| `hostdeck help` | list the commands |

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
