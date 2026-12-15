# hostdeck-ui

## Purpose

The GTK4/libadwaita window: sidebar tree, tabs and split panes, VTE terminals, dialogs, preferences and theming. The only crate that uses GTK.

## Ownership

- `src/lib.rs`: `run()`: the application, the stylesheet, and the window on activate.
- `src/style.css`: terminal and pane-separator styles, using libadwaita CSS variables only.
- `src/ui.rs`: `Ui`, the shared context every callback reaches through a weak reference: state, main widgets, open terminals and what each one runs.
- `src/state.rs`: `State` (store, tree, profiles, app settings), `Spec` (what a terminal pane runs) and its `SshPlan`.
- `src/background.rs`: `Background`, the tokio runtime sessions run on, and the keyring calls awaited from the window.
- `src/keyring.rs`: saving and forgetting secrets from the window, with a toast on failure.
- `src/window.rs`: builds the main window (header bar, quick-connect entry, sidebar and tab area).
- `src/sidebar.rs`, `src/sidebar_rows.rs`: the connection tree with search, its rows and their right-click menus.
- `src/items.rs`: the keys sidebar rows and actions use for folders and connections; protocol icons.
- `src/tabs.rs`: the tab area, opening a connection in a tab, splitting and closing panes (`PaneHost`), tabs dragged out into windows.
- `src/panes.rs`: nested `gtk::Paned` splits inside a tab.
- `src/ssh_pane.rs`: an SSH session in a terminal pane: connecting, keys and resizes, status lines, the ended message, Enter and auto reconnect.
- `src/prompts.rs`: the SSH questions as dialogs: trust a host, password or passphrase (with Save in Keyring), keyboard-interactive prompts.
- `src/terminal.rs`: creating VTE terminals, fonts, colours, copy and paste, starting local programs.
- `src/launch.rs`: the command and working folder for a local terminal (tested).
- `src/actions.rs`: every window action and keyboard shortcut.
- `src/commands.rs`: what the actions do: open, duplicate, delete, quick connect, SSH config import, forget saved passwords.
- `src/form.rs`, `src/settings_form.rs`, `src/editor.rs`, `src/folder_editor.rs`: the connection and folder dialogs.
- `src/prefs.rs`: the Preferences dialog (General; Connections with the default proxy). `src/profiles.rs`: the credential profile list and dialog. `src/about.rs`: the About dialog.

## Local Contracts

- Depends on `hostdeck-core`, `hostdeck-import`, `hostdeck-secrets`, `hostdeck-session`, `hostdeck-ssh`, `hostdeck-store`, `gtk`, `adw`, `vte` and `tokio`.
- Sessions run on the `Background` runtime and reach the window only through `hostdeck-session` channels awaited in `glib` futures; no GTK object leaves the window's thread.
- Passwords and passphrases are never written to files or logs; they go to the keyring only when the user switches Save in Keyring on.
- Colours come only from libadwaita CSS variables, so the Legion theme applies when it is installed. Terminal palettes come from `hostdeck_core::colours`, chosen by how light the text colour is.
- Callbacks hold weak references to `Ui` and call named functions; decisions that can be tested live in plain functions (here or in core).
- Every change to connections goes through `Ui::tree_changed`, which saves and refreshes the sidebar; a failed save is shown as a toast.
- Protocols that aren't built yet show a toast instead of opening.

## Work Guidance

- Shortcuts for the window use Ctrl+Shift or Ctrl+Alt, which programs in terminals don't need.

## Verification

- `cargo test -p hostdeck-ui`; `scripts/check.sh` for everything; then an on-screen check with a test copy (`HOSTDECK_CONFIG_DIR=<scratch dir>`, and a scratch `HOME` so a real `~/.ssh/config` and keys aren't read). When the desktop can't be used (locked screen), run it under `gtk4-broadwayd` on `127.0.0.1` and drive it in the built-in browser; Broadway drops punctuation keys, so type only letters, digits and spaces there.

## Child DOX Index

None.
