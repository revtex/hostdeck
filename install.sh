#!/usr/bin/env bash
# Builds Hostdeck and installs it for the current user (no sudo). With --uninstall, removes the
# three files it installs and leaves settings, saved connections and passwords alone.
set -euo pipefail
cd "$(dirname "$0")"
# The menu entry and the icon are named by the app id (crates/hostdeck-core/src/naming.rs).
id=io.github.revtex.Hostdeck
bin="${HOME}/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

refresh_menus() {
    gtk-update-icon-cache -q -t "${icons%/scalable/apps}" 2>/dev/null || true
    update-desktop-database -q "$apps" 2>/dev/null || true
}

uninstall() {
    rm -f "$bin/hostdeck" "$apps/$id.desktop" "$icons/$id.svg"
    refresh_menus
    echo "Removed Hostdeck. Settings and connections stay in ${XDG_CONFIG_HOME:-$HOME/.config}/hostdeck."
}

install_files() {
    # scripts/release.sh defines build_release and RELEASE_BINARY for the project's language.
    . scripts/release.sh
    build_release
    mkdir -p "$bin" "$apps" "$icons"
    # A running copy keeps the old binary. It is not stopped here: quitting it could close unsaved work.
    running=0
    if pgrep -x hostdeck >/dev/null; then running=1; fi
    install -m 755 "$RELEASE_BINARY" "$bin/hostdeck"
    # Full path in Exec: the desktop session's PATH may not include ~/.local/bin, and menus hide
    # entries whose program they cannot find. Written beside it, then renamed into place:
    # some desktops (Cinnamon, for one) notice a new file reliably but not an edit to an existing one.
    tmp="$(mktemp "$apps/hostdeck.XXXXXX")"
    sed "s|^Exec=hostdeck\\b|Exec=$bin/hostdeck|" "data/$id.desktop" >"$tmp"
    chmod 644 "$tmp"
    mv -f "$tmp" "$apps/$id.desktop"
    install -m 644 "data/icons/$id.svg" "$icons/$id.svg"
    refresh_menus
    echo "Installed $bin/hostdeck. Find Hostdeck in the menu under Internet."
    if [ "$running" = 1 ]; then
        echo "Hostdeck is running: the old version keeps running until you quit it."
    fi
}

case "${1:-}" in
    "") install_files ;;
    --uninstall) uninstall ;;
    *)
        echo "Usage: $0 [--uninstall]" >&2
        exit 2
        ;;
esac
