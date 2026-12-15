<p align="center">
  <img src="data/icons/io.github.revtex.Hostdeck.svg" width="120" alt="Hostdeck icon">
</p>

<h1 align="center">Hostdeck</h1>

<p align="center">
  All your servers in one window.<br>
  SSH, RDP, VNC, files and tunnels, for the Linux desktop.
</p>

<p align="center">
  <a href="https://github.com/revtex/hostdeck/releases/latest"><img src="https://img.shields.io/github/v/release/revtex/hostdeck" alt="Latest release"></a>
  <a href="https://github.com/revtex/hostdeck/actions/workflows/checks.yml"><img src="https://github.com/revtex/hostdeck/actions/workflows/checks.yml/badge.svg" alt="Checks"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-blue" alt="Licence: GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="https://github.com/revtex/hostdeck/wiki">User guide</a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="https://github.com/revtex/hostdeck/issues">Report a problem</a>
</p>

<p align="center">
  <a href="docs/images/terminals-dark.png"><picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/images/terminals-light.png">
    <img src="docs/images/terminals-dark.png" alt="Hostdeck with a tree of servers on the left and an SSH session split into three terminals">
  </picture></a>
</p>

Hostdeck is a connection manager. Save a server once, put it in a folder, and double-click to open it in a tab. Linux boxes, Windows desktops, switches on a serial cable and containers all live in the same list.

If you've used MobaXterm on Windows, or Ásbrú or Remmina on Linux, the idea will be familiar. Hostdeck can import your connections from all three, and from PuTTY and `~/.ssh/config`.

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/images/files-dark.png"><picture>
        <source media="(prefers-color-scheme: light)" srcset="docs/images/files-light.png">
        <img src="docs/images/files-dark.png" alt="The Files page beside an SSH terminal">
      </picture></a>
      <br><b>Files next to the terminal</b><br>
      Browse the server you're logged in to. Drop files in to upload them, or click one to edit it in your own editor; each save goes back to the server.
    </td>
    <td width="50%" valign="top">
      <a href="docs/images/desktop-dark.png"><picture>
        <source media="(prefers-color-scheme: light)" srcset="docs/images/desktop-light.png">
        <img src="docs/images/desktop-dark.png" alt="A remote Linux desktop open in a tab over VNC">
      </picture></a>
      <br><b>Remote desktops in a tab</b><br>
      RDP and VNC open beside your terminals, with copy and paste for text. Reach machines behind a gateway through SSH jump hosts.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/images/keys-dark.png"><picture>
        <source media="(prefers-color-scheme: light)" srcset="docs/images/keys-light.png">
        <img src="docs/images/keys-dark.png" alt="The SSH Keys window, showing one key and the connections that use it">
      </picture></a>
      <br><b>Your SSH keys, sorted out</b><br>
      See which servers use each key, and which keys are weak or have no passphrase. Make new ones and copy them to a server.
    </td>
    <td width="50%" valign="top">
      <a href="docs/images/palette-dark.png"><picture>
        <source media="(prefers-color-scheme: light)" srcset="docs/images/palette-light.png">
        <img src="docs/images/palette-dark.png" alt="The command palette listing the servers that match a search">
      </picture></a>
      <br><b>Find anything by name</b><br>
      Press Ctrl+Shift+P and type a few letters to find a server, menu item, macro or template, then Enter to open it.
    </td>
  </tr>
</table>

**It connects to** SSH, Mosh, Telnet, serial ports, RDP, VNC, SFTP, FTP, FTPS, Docker containers, Kubernetes pods and local shells.

**It also has**

- split tabs, and typing into several servers at once
- tunnels you switch on and off, with no `ssh -L` to remember
- folders that pass their user, key and jump host down to everything inside
- macros, automatic replies, and colours for words like `error`
- shared folders, so a team can keep its connections in git
- Wake-on-LAN, session logs and templates

The [user guide](https://github.com/revtex/hostdeck/wiki) explains how each of these works, step by step.

## Install

You need a 64-bit PC or ARM machine running Debian 13, Ubuntu 26.04, Fedora 44, or something newer. Download the file for your system from the [latest release](https://github.com/revtex/hostdeck/releases/latest), then run the command in your downloads folder.

**Debian and Ubuntu**

```sh
sudo apt install ./hostdeck_*.deb
```

**Fedora**

```sh
sudo dnf install ./hostdeck-*.rpm
```

**Arch, CachyOS and Manjaro**

Nothing to download first, but you need `git` and `base-devel`. This fetches the released program and installs it with pacman:

```sh
git clone https://github.com/revtex/hostdeck.git
cd hostdeck/packaging/aur/hostdeck-bin
makepkg -si
```

**Anything else**

Install GTK 4, libadwaita and VTE for GTK 4 from your distribution, then unpack the archive into your home folder:

```sh
tar -xzf hostdeck-*-linux.tar.gz --strip-components=1 -C ~/.local
```

If Hostdeck doesn't appear in your menu afterwards, `~/.local/bin` is missing from your `PATH`.

<details>
<summary><b>Build it yourself</b></summary>

You need stable Rust, a C compiler, and the development packages for GTK 4.18, libadwaita 1.7 and VTE 0.70 for GTK 4, or newer. On Debian and Ubuntu those are `libgtk-4-dev`, `libadwaita-1-dev` and `libvte-2.91-gtk4-dev`. On Arch, `gtk4`, `libadwaita` and `vte4`.

```sh
git clone https://github.com/revtex/hostdeck.git
cd hostdeck
./install.sh
```

This installs Hostdeck for your user only, with no `sudo`. Run it again to update. `./install.sh --uninstall` removes the program and keeps your connections.

</details>

<details>
<summary><b>Check that a download is genuine</b></summary>

Every release file is built and signed on GitHub. With the [GitHub CLI](https://cli.github.com) installed:

```sh
gh attestation verify FILE --repo revtex/hostdeck
```

</details>

## Getting started

1. Press **+** at the top of the sidebar and choose **New Connection**, or **Import Connections** if you're coming from another tool.
2. Pick the type, type in the host, and save.
3. Double-click it.

For a server you only need once, type its address in the box at the top, like `sam@example.com`.

## Where your passwords go

Hostdeck only saves a password when you ask it to. Saved passwords go into your desktop's keyring, or into Hostdeck's own encrypted vault if you prefer. Your connections are plain text files in `~/.config/hostdeck`, and passwords are never written to them, so you can back them up or keep them in git.

## Optional extras

SSH, RDP, VNC, Telnet, serial, SFTP and FTP are built in. A few features use another program if you have it, and tell you what's missing if you don't:

| Install | To use |
| --- | --- |
| `mosh` | Mosh connections |
| `docker` | Docker containers |
| `kubectl` | Kubernetes pods |
| FreeRDP 3 | RDP in FreeRDP's own window instead of a tab |

## How finished is it?

0.1.0 is the first release. The everyday parts work, but it's young and you may find rough edges. These are the main gaps today:

- RDP has no sound, shared drives or printers yet.
- VNC isn't encrypted on its own. Use an SSH jump host on networks you don't trust.
- FIDO security keys only work through an SSH agent.

The [feature list](docs/features.md) has the full picture. If something breaks, [open an issue](https://github.com/revtex/hostdeck/issues) and say which distribution and version you're using.

## Contributing

Bug reports and pull requests are welcome. Run `scripts/check.sh` before sending a change; GitHub runs the same checks. [AGENTS.md](AGENTS.md) has the project's rules, and [docs/architecture.md](docs/architecture.md) explains how the code fits together.

Hostdeck is written in Rust with GTK 4 and libadwaita. It stands on [russh](https://github.com/Eugeny/russh) for SSH, [IronRDP](https://github.com/Devolutions/IronRDP) for RDP, [vnc-rs](https://github.com/HsuJv/vnc-rs) for VNC and GNOME's [VTE](https://gitlab.gnome.org/GNOME/vte) for its terminals.

## Licence

[GPL-3.0-or-later](LICENSE). You're free to use, change and share it, as long as you pass on the same freedom.
