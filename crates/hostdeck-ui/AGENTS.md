# hostdeck-ui

## Purpose

The GTK4/libadwaita window: sidebar tree, files page, tabs and split panes, VTE terminals, dialogs, the tunnels manager, terminal automation (macros, clusters, shared typing, expect rules, highlighting, session logs), preferences and theming. The only crate that uses GTK.

## Ownership

- `src/lib.rs`: `run(open)`: the application, the window icon, the stylesheet, stale edit copies removed at startup, the window on activate, a connection the command line asked for, and this run's edit copies removed at exit.
- `src/remote_open.rs`: `Open` and the `open-connection` app action behind `hostdeck connect NAME [--macro MACRO]`; GApplication passes it to a running copy over D-Bus.
- `src/style.css`: terminal and pane-separator styles, using libadwaita CSS variables only.
- `src/ui.rs`: `Ui`, the shared context every callback reaches through a weak reference: state, main widgets, open terminals and what each one runs; `toast`, shown on the Preferences dialog while it is open.
- `src/state.rs`: `State` (store, tree, profiles, app settings, macros, clusters), `Spec` (what a terminal pane runs) and its `SshPlan`.
- `src/background.rs`: `Background`, the tokio runtime sessions run on, `run()` for one job awaited from the window, and the saved-password calls through `hostdeck_secrets::Store`.
- `src/keyring.rs`: saving and forgetting secrets (keyring or vault) from the window, with a toast on failure.
- `src/vault_ui.rs`: asking for the vault's master password when a saved one is needed (one question for every connection waiting) and for a new master password, twice (tested).
- `src/keygen_dialog.rs`: Generate SSH Key (from SSH Keys or the palette): type, comment, passphrase twice, file; the new public key to copy; `show_then` refills the SSH Keys window.
- `src/sizing.rs`: the main window's starting size from the screen and its sidebar widened to match; each dialog shown on it grown once with the window (alerts excepted), along with every width limit (`adw::Clamp`) inside it; `grown(size)` for widths in panes built later.
- SSH Keys (main menu), a two-pane `adw::Dialog` with its own toasts (`Ui::dialog_toasts`):
  - `src/key_manager.rs`: the window (one header bar with Generate and Import, a split view, one pane with Back when narrow; Escape clears the search, then closes); it keeps itself until closed, and its buttons reach it weakly; `fill` reads keys and connections again, keeping the chosen key.
  - `src/key_entries.rs`: what it lists (`gather`): keys in the SSH folder, keys used from elsewhere, key files not found; each with its users, concerns, filters and search text; `matching` for a missing one.
  - `src/key_list.rs`: the list pane: search, filter buttons with counts, a recycled `ListView` in sections. `src/key_row.rs`: a row (badge, name, type and use, lock, warning) and the section titles.
  - `src/key_detail.rs`: a key's page: header with Copy to Server and the menu, tags (passphrase, format, strength), concerns with their fix, fingerprint with randomart drawn as a grid, public key. `src/key_pages.rs`: Used By (open or edit each connection), the page for a missing key file (Use, Choose Key File…), the first-run and nothing-chosen pages.
  - `src/key_actions.rs`: generate, import or convert off the window's thread (asking a PuTTY key's passphrase), copy a public key, repoint connections and profiles, choose a key for a missing one, show in Files. `src/key_edit.rs`: change a passphrase (forgetting a saved one), move a key and its `.pub` to the Trash, each after asking. `src/key_copy.rs`: Copy to Server on its own session (questions answered as for tunnels).
- `src/window.rs`: builds the main window (header bar, quick-connect entry, sidebar pages Connections and Files, the find bar and tab area).
- `src/focus_areas.rs`: F6 / Ctrl+F6 between the sidebar and the open tab, and F6 and F9 left to programs in terminals and remote desktops. `src/a11y.rs`: `named`, a screen-reader name for a control with no visible label; `name_search`, for the search field of a searchable drop-down.
- `src/sidebar.rs`, `src/sidebar_rows.rs`: the connection tree with search, Favourites and Recently Used at the top, its rows (with a screen-reader description of their kind) and their menus (right-click, Shift+F10 or Menu).
- `src/items.rs`: the keys sidebar rows and actions use for folders, connections and the Favourites and Recently Used groups (tested); protocol icons.
- `src/tabs.rs`: the tab area, opening a connection in a tab, splitting and closing panes (`PaneHost`), tabs dragged out into windows.
- `src/panes.rs`: nested `gtk::Paned` splits inside a tab, and every terminal in one.
- `src/session_start.rs`: what a terminal pane runs for its protocol: an SSH, Mosh, Telnet or serial session, or a local program (the shell or saved command, `docker`, `kubectl`); a missing helper program is a message.
- `src/connect_prep.rs`: before any connection opens (terminal, desktop or FTP): its `<ASK:…>`/`<HIDDEN:…>` questions, its variables filled in (`Ready`), its computer woken (Wake-on-LAN, unless it answers already; a direct connection waits up to a minute), its command before (waited for; a failure stops it); its command after (`run_after`, `After` on drop).
- `src/local_pty.rs`: running a local program on a pty VTE makes, relayed by `hostdeck_term::start_pty`, so its output passes through the pane's pipeline; its end and exit status become `Event::Closed`.
- `src/session_pane.rs`: a terminal pane's session (`Link`: starting, live, down): preparing and starting it, keys and resizes (and the pty's size), the ended message, Enter to reconnect; for SSH it tells the files page when its connection comes and goes. `src/pane_follow.rs`: follows a session's events: output through the pipeline with expect replies typed back, questions, the macro once connected, Mosh's hand-over to its client, auto reconnect; when it ends, the log is closed and the command after runs. `src/pane_output.rs`: `PaneOutput`, a pane's output pipeline: highlighting, expect rules, the session log file (0600 in a 0700 folder, hidden answers masked).
- `src/desktop_pane.rs`: a VNC or RDP tab: its widgets (picture, toolbar, status card), the room it has (which an RDP desktop is sized to), preparing the connection, status, the ended message and command after, Connect Again and auto reconnect. The tab's widgets hold the pane and closing the tab ends the session. `src/desktop_start.rs`: starting the session: VNC, RDP in the tab, or RDP in FreeRDP's own window (a missing FreeRDP says so), each with the stream opener (through jump hosts or directly). `src/desktop_draw.rs`: screen updates into the framebuffer, a new texture at most every 15 ms while it changes (a timer, since a frame clock tick comes too rarely while nothing else moves), JPEG rectangles, the remote pointer, bell, remote clipboard, scaling. `src/desktop_input.rs`: keys (held keys let go on focus loss), pointer and wheel mapped to the remote screen, Ctrl+Alt+Delete, the local clipboard sent when it changes.
- `src/files_view.rs`: `FilesView`, the files page: the source and folder shown, loading lists off the window's thread. `src/files_follow.rs`: which SSH pane it shows (the one in use, across tabs, splits and windows) and each pane's remembered folder. `src/remote_files.rs`: `RemoteFiles`, SFTP or FTP behind one set of calls. `src/ftp_open.rs`: opening an FTP connection in the page and answering its password question. `src/files_rows.rs`: a file's row and its menu. `src/files_actions.rs`: the page's actions (up, home, refresh, new folder, upload, open, download, rename, delete) and dropped files.
- `src/transfers.rs`: the transfer queue under the file list: a row per transfer with progress and cancel.
- `src/edit_remote.rs`: edit-in-place: download to a private cache folder, open with the desktop's app, upload on each save, clean up.
- `src/tunnels.rs`: `Tunnels`, which saved tunnels are running and why one stopped. `src/tunnel_manager.rs`: the Tunnels dialog. `src/tunnel_form.rs`: the add and edit dialog.
- `src/prompts.rs`: the SSH questions as dialogs: trust a host, password or passphrase (with Save in Keyring), keyboard-interactive prompts.
- `src/terminal.rs`: creating VTE terminals, fonts, colours, copy and paste. `src/terminal_find.rs`: the find bar (Ctrl+Shift+G) over the focused terminal's scrollback. `src/terminal_links.rs`: web and OSC 8 links, opened with Ctrl+click.
- `src/keep_alive.rs`: the keep-alive text, typed into a session after the set seconds without output; the pane's follower holds its clock, so it stops with the session.
- `src/typing.rs`: where typed keys go: the pane, every pane of a shared tab (marked with a keyboard), or every terminal; keys kept while a macro is recorded.
- `src/macros.rs`: recording, naming and playing macros (a pause after each Enter). `src/macro_editor.rs`: Manage Macros (keys in caret notation). `src/clusters.rs`: opening a saved cluster as one shared tab in a grid of panes. `src/cluster_editor.rs`: Manage Clusters. `src/item_list.rs`: the list dialog both managers use. `src/automation_menu.rs`: the main menu's typing, Macros and Clusters entries, rebuilt when they change.
- `src/launch.rs`: the command and working folder for a local terminal, and how a program ended (tested).
- `src/actions.rs`: every window action and keyboard shortcut.
- `src/palette.rs`: the command palette (Ctrl+Shift+P): menu commands with their shortcuts, connections, macros, clusters and templates, filtered as typed (`search::words_match`); Up, Down and Enter.
- `src/templates.rs`: templates: Save as Template, the + menu's New from Template submenu, Manage Templates.
- `src/import_dialog.rs`: Import Connections…: reads the chosen files, groups them by the tool that wrote them (`hostdeck_import::detect`), adds each tool's tree as a new top-level folder, and shows one summary of what was imported and left out (tested).
- `src/shared.rs`: shared folders: the Preferences group (add with a folder chooser, remove), Reload Connections, and Stop Sharing in place of deleting a shared folder. `src/folder_export.rs`: Export… on a folder, into a directory the user chooses.
- `src/commands.rs`: what the actions do: open (remembered for Recently Used), duplicate, delete (a shared folder is only stopped sharing), favourite, quick connect, SSH config import, forget saved passwords.
- `src/port_row.rs`: the port row: a connection's is filled in with the port used when none is set, following the protocol, folder and FTP encryption until another is typed; only a port of its own is saved.
- `src/key_picker.rs`: the key file drop-down in the connection, folder and profile dialogs: none, the keys in the SSH folder and those other connections and profiles name (searchable), and Other Key File… for any file; a value typed by hand before stays.
- `src/login_rows.rs`: the Login rows of the connection and folder dialogs (credential profile, user, key file; Docker uses only the user). A row left unset says what a login uses instead and where it comes from, following the other rows and the folder (tested).
- `src/form.rs` (with `titled`, a group whose description is plain text, not markup, `searchable_choice`, a drop-down searched by any part of a label, and `name_first`, which renames a drop-down's first choice), `src/settings_form.rs`, `src/editor.rs`, `src/folder_editor.rs`: the connection and folder dialogs (the connection dialog also edits templates, without a folder). `src/automation_rows.rs`: their Automation, Wake-on-LAN and Variables groups (commands before and after, macro once connected, session log, keep-alive text, MAC and broadcast address). `src/expect_rows.rs`: their expect rules editor. `src/protocol_rows.rs`: the serial, Kubernetes, FTP and remote desktop rows (FreeRDP's own window only for RDP), which settings each protocol uses (tested), and the serial port picker.
- `src/prefs.rs`: the Preferences dialog (General; Connections with the default proxy and shared folders). `src/prefs_automation.rs`: its Automation page (global variables, highlighting rules, log folder). `src/prefs_passwords.rs`: its Passwords group: keyring or vault (moving saved passwords across), change the master password, lock the vault. `src/profiles.rs`: the credential profile list and dialog. `src/about.rs`: the About dialog.

## Local Contracts

- Depends on `hostdeck-automation`, `hostdeck-core`, `hostdeck-ftp`, `hostdeck-import`, `hostdeck-secrets`, `hostdeck-session`, `hostdeck-ssh`, `hostdeck-store`, `hostdeck-term`, `hostdeck-vnc`, `gtk`, `adw`, `vte` and `tokio`.
- Sessions run on the `Background` runtime and reach the window only through `hostdeck-session` channels awaited in `glib` futures; no GTK object leaves the window's thread.
- Passwords and passphrases are never written to files or logs; they are saved (in the keyring, or the encrypted vault) only when the user switches Save on. The vault's master password is never saved.
- Group descriptions are markup to libadwaita: plain text goes through `form::titled` (or `form::group`), which escapes it.
- Colours come only from libadwaita CSS variables, so the Legion theme applies when it is installed. Terminal palettes come from `hostdeck_core::colours`, chosen by how light the text colour is.
- Callbacks hold weak references to `Ui` and call named functions; decisions that can be tested live in plain functions (here or in core).
- Every change to connections goes through `Ui::tree_changed`, which saves and refreshes the sidebar; a failed save is shown as a toast.
- A desktop pane holds its widgets only weakly; the tab's widgets hold the pane, so closing the tab drops it and ends the session. Widget callbacks hold the pane weakly too.
- Local helper programs (`mosh-client`, `docker`, `kubectl`) are looked up on `PATH` before use; a secret a program needs goes in its environment, never its arguments.
- A file action takes its server and folder (`Browsing`) when it is started, before any dialog, never after: the files page can change while a question is open.
- Every terminal pane's program runs on a pty Hostdeck reads (`local_pty`), never `vte::Terminal::spawn`, so expect rules, highlighting and logs see all output.
- A session log never holds an answer given to a `<HIDDEN:…>` question; patterns are checked with `hostdeck_automation::pattern` before they are saved.
- Something opened from the main menu that needs the keyboard focus takes it after the menu has closed (`clusters::MENU_CLOSING`): the closing menu gives focus back to where it was.
- A connection's dialog shows only the groups its protocol uses (`protocol_rows::uses`); a folder's shows them all.
- Every control without a visible label gets a screen-reader name (`a11y::named`, or a tooltip for icon buttons); an AT-SPI listing of the test copy should show none unnamed.
- A popover menu for a list row is parented outside the list and its scrolled window (`sidebar_rows::show_menu`), or the list takes its arrow keys.
- A `gio::SimpleActionGroup` is inserted on its widget before the buttons that use it are built; GTK doesn't see a group added later. Lists that update often change rows in place rather than rebuilding.

## Work Guidance

- Shortcuts for the window use Ctrl+Shift or Ctrl+Alt, which programs in terminals don't need. Plain F-keys (F6, F9) step aside when a terminal or remote desktop has the focus (`focus_areas`), with a Ctrl+ form that works everywhere.

## Verification

- `cargo test -p hostdeck-ui`; `scripts/check.sh` for everything; then an on-screen check with a test copy (`HOSTDECK_CONFIG_DIR=<scratch dir>`, and a scratch `HOME` so a real `~/.ssh/config` and keys aren't read). When the desktop can't be used (locked screen), run it under `gtk4-broadwayd` on `127.0.0.1` and drive it in the built-in browser; Broadway drops punctuation keys, so type only letters, digits and spaces there; it also passes no scroll wheel, and after a while drops clicks until the page is reloaded (the app keeps its state). Set `GDK_DEBUG=no-portals` so file dialogs are GTK's own, and a scratch `mimeapps.list` with a fake editor to test edit-in-place. broadwayd itself sometimes aborts (`append_node_ops: assertion failed`) when a list is rebuilt after a dialog; that is a Broadway bug: restart it and check the result on disk. Broadway can't show VNC tabs (its page script fails when a texture is replaced, then input stops): test those by running the test copy with `GDK_BACKEND=x11` on a scratch TigerVNC `Xvnc` display, driving it with `xdotool` and capturing it with ImageMagick's `import -window root`. GTK4 apps shown on a test VNC server need `GSK_RENDERER=cairo`, or Xvnc sends no updates for them; with no window manager there, give a test app keyboard focus with `xdotool windowfocus`.

## Child DOX Index

None.
