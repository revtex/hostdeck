#!/usr/bin/env bash
# Builds Hostdeck and installs it for the current user (no sudo).
set -euo pipefail
cd "$(dirname "$0")"
# scripts/release.sh defines build_release and RELEASE_BINARY for the project's language.
. scripts/release.sh
build_release
bin="${HOME}/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
mkdir -p "$bin" "$apps" "$icons"
# A running copy keeps the old binary. It is not stopped here: quitting it could close unsaved work.
running=0
if pgrep -x hostdeck >/dev/null; then running=1; fi
install -m 755 "$RELEASE_BINARY" "$bin/hostdeck"
# Full path in Exec: the desktop session's PATH may not include ~/.local/bin, and menus hide
# entries whose program they cannot find. Written beside it, then renamed into place:
# some desktops (Cinnamon, for one) notice a new file reliably but not an edit to an existing one.
tmp="$(mktemp "$apps/hostdeck.XXXXXX")"
sed "s|^Exec=hostdeck\\b|Exec=$bin/hostdeck|" data/hostdeck.desktop >"$tmp"
chmod 644 "$tmp"
mv -f "$tmp" "$apps/hostdeck.desktop"
install -m 644 data/icons/hostdeck.svg "$icons/hostdeck.svg"
gtk-update-icon-cache -q -t "${icons%/scalable/apps}" 2>/dev/null || true
update-desktop-database -q "$apps" 2>/dev/null || true
echo "Installed $bin/hostdeck."
if [ "$running" = 1 ]; then
    echo "Hostdeck is running: the old version keeps running until you quit it."
fi
