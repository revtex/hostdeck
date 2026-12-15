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
- Quick-connect bar that understands `user@host:port`, `ssh://`, `rdp://`, `serial:/dev/…`, `local` and more; protocols that aren't built yet say so.
- Import of plain hosts from `~/.ssh/config`.
- Connections saved as one readable TOML file each, in a folder per sidebar folder.
- Preferences: light, dark or follow the desktop; terminal font, scrollback and copy on select.
- Colours from the Legion theme when it is installed, otherwise libadwaita's light and dark styles.
- Keyboard shortcuts for new terminals, connections, quick connect, search, splits and preferences.
