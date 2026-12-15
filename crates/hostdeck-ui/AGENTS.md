# hostdeck-ui

## Purpose

The GTK4/libadwaita window: sidebar tree, files page, tabs and split panes, VTE terminals, dialogs, the tunnels manager, preferences and theming. The only crate that uses GTK.

## Ownership

- `src/lib.rs`: `run()`: the application, the stylesheet, stale edit copies removed at startup, the window on activate, and this run's edit copies removed at exit.
- `src/style.css`: terminal and pane-separator styles, using libadwaita CSS variables only.
- `src/ui.rs`: `Ui`, the shared context every callback reaches through a weak reference: state, main widgets, open terminals and what each one runs.
- `src/state.rs`: `State` (store, tree, profiles, app settings), `Spec` (what a terminal pane runs) and its `SshPlan`.
- `src/background.rs`: `Background`, the tokio runtime sessions run on, `run()` for one job awaited from the window, and the keyring calls.
- `src/keyring.rs`: saving and forgetting secrets from the window, with a toast on failure.
- `src/window.rs`: builds the main window (header bar, quick-connect entry, sidebar pages Connections and Files, and tab area).
- `src/sidebar.rs`, `src/sidebar_rows.rs`: the connection tree with search, its rows and their right-click menus.
- `src/items.rs`: the keys sidebar rows and actions use for folders and connections; protocol icons.
- `src/tabs.rs`: the tab area, opening a connection in a tab, splitting and closing panes (`PaneHost`), tabs dragged out into windows.
- `src/panes.rs`: nested `gtk::Paned` splits inside a tab.
- `src/session_start.rs`: what a remote pane runs for its protocol: an SSH, Mosh, Telnet or serial session, or `docker`/`kubectl` straight away; a missing helper program is a message.
- `src/session_pane.rs`: a session in a terminal pane: connecting, keys and resizes, status lines, a handoff to a local program (Mosh), the ended message, Enter and auto reconnect; for SSH it tells the files page when its connection comes and goes.
- `src/desktop_pane.rs`: a VNC or RDP tab: its widgets (picture, toolbar, status card), the room it has (which an RDP desktop is sized to), status, the ended message, Connect Again and auto reconnect. The tab's widgets hold the pane and closing the tab ends the session. `src/desktop_start.rs`: starting the session: VNC, RDP in the tab, or RDP in FreeRDP's own window (a missing FreeRDP says so), each with the stream opener (through jump hosts or directly). `src/desktop_draw.rs`: screen updates into the framebuffer, a new texture at most every 15 ms while it changes (a timer, since a frame clock tick comes too rarely while nothing else moves), JPEG rectangles, the remote pointer, bell, remote clipboard, scaling. `src/desktop_input.rs`: keys (held keys let go on focus loss), pointer and wheel mapped to the remote screen, Ctrl+Alt+Delete, the local clipboard sent when it changes.
- `src/files_view.rs`: `FilesView`, the files page: which source it shows (an SSH pane or an FTP connection), the folder shown, loading lists off the window's thread. `src/remote_files.rs`: `RemoteFiles`, SFTP or FTP behind one set of calls. `src/ftp_open.rs`: opening an FTP connection in the page and answering its password question. `src/files_rows.rs`: a file's row and its menu. `src/files_actions.rs`: the page's actions (up, home, refresh, new folder, upload, open, download, rename, delete) and dropped files.
- `src/transfers.rs`: the transfer queue under the file list: a row per transfer with progress and cancel.
- `src/edit_remote.rs`: edit-in-place: download to a private cache folder, open with the desktop's app, upload on each save, clean up.
- `src/tunnels.rs`: `Tunnels`, which saved tunnels are running and why one stopped. `src/tunnel_manager.rs`: the Tunnels dialog. `src/tunnel_form.rs`: the add and edit dialog.
- `src/prompts.rs`: the SSH questions as dialogs: trust a host, password or passphrase (with Save in Keyring), keyboard-interactive prompts.
- `src/terminal.rs`: creating VTE terminals, fonts, colours, copy and paste, starting local programs (`Program`: arguments, extra environment, folder).
- `src/launch.rs`: the command and working folder for a local terminal, and how a program ended (tested).
- `src/actions.rs`: every window action and keyboard shortcut.
- `src/commands.rs`: what the actions do: open, duplicate, delete, quick connect, SSH config import, forget saved passwords.
- `src/form.rs`, `src/settings_form.rs`, `src/editor.rs`, `src/folder_editor.rs`: the connection and folder dialogs. `src/protocol_rows.rs`: the serial, Kubernetes, FTP and remote desktop rows (FreeRDP's own window only for RDP), which settings each protocol uses (tested), and the serial port picker.
- `src/prefs.rs`: the Preferences dialog (General; Connections with the default proxy). `src/profiles.rs`: the credential profile list and dialog. `src/about.rs`: the About dialog.

## Local Contracts

- Depends on `hostdeck-core`, `hostdeck-ftp`, `hostdeck-import`, `hostdeck-secrets`, `hostdeck-session`, `hostdeck-ssh`, `hostdeck-store`, `hostdeck-term`, `hostdeck-vnc`, `gtk`, `adw`, `vte` and `tokio`.
- Sessions run on the `Background` runtime and reach the window only through `hostdeck-session` channels awaited in `glib` futures; no GTK object leaves the window's thread.
- Passwords and passphrases are never written to files or logs; they go to the keyring only when the user switches Save in Keyring on.
- Colours come only from libadwaita CSS variables, so the Legion theme applies when it is installed. Terminal palettes come from `hostdeck_core::colours`, chosen by how light the text colour is.
- Callbacks hold weak references to `Ui` and call named functions; decisions that can be tested live in plain functions (here or in core).
- Every change to connections goes through `Ui::tree_changed`, which saves and refreshes the sidebar; a failed save is shown as a toast.
- A desktop pane holds its widgets only weakly; the tab's widgets hold the pane, so closing the tab drops it and ends the session. Widget callbacks hold the pane weakly too.
- Local helper programs (`mosh-client`, `docker`, `kubectl`) are looked up on `PATH` before use; a secret a program needs goes in its environment, never its arguments.
- A connection's dialog shows only the groups its protocol uses (`protocol_rows::uses`); a folder's shows them all.
- A `gio::SimpleActionGroup` is inserted on its widget before the buttons that use it are built; GTK doesn't see a group added later. Lists that update often change rows in place rather than rebuilding.

## Work Guidance

- Shortcuts for the window use Ctrl+Shift or Ctrl+Alt, which programs in terminals don't need.

## Verification

- `cargo test -p hostdeck-ui`; `scripts/check.sh` for everything; then an on-screen check with a test copy (`HOSTDECK_CONFIG_DIR=<scratch dir>`, and a scratch `HOME` so a real `~/.ssh/config` and keys aren't read). When the desktop can't be used (locked screen), run it under `gtk4-broadwayd` on `127.0.0.1` and drive it in the built-in browser; Broadway drops punctuation keys, so type only letters, digits and spaces there; it also passes no scroll wheel, and after a while drops clicks until the page is reloaded (the app keeps its state). Set `GDK_DEBUG=no-portals` so file dialogs are GTK's own, and a scratch `mimeapps.list` with a fake editor to test edit-in-place. broadwayd itself sometimes aborts (`append_node_ops: assertion failed`) when a list is rebuilt after a dialog; that is a Broadway bug: restart it and check the result on disk. Broadway can't show VNC tabs (its page script fails when a texture is replaced, then input stops): test those by running the test copy with `GDK_BACKEND=x11` on a scratch TigerVNC `Xvnc` display, driving it with `xdotool` and capturing it with ImageMagick's `import -window root`. GTK4 apps shown on a test VNC server need `GSK_RENDERER=cairo`, or Xvnc sends no updates for them; with no window manager there, give a test app keyboard focus with `xdotool windowfocus`.

## Child DOX Index

None.
