#!/bin/sh
# Packs the release binary into dist/hostdeck-VERSION-x86_64-linux.tar.gz with its checksum.
# Run by .github/workflows/release.yml after the release build. The files inside are laid out
# like an install prefix, so the archive unpacks straight into ~/.local or /usr/local.
set -eu
cd "$(dirname "$0")/.."
. scripts/release.sh
id=io.github.revtex.Hostdeck
version="$(python3 -I scripts/releasing.py version)"
name="hostdeck-$version-$(uname -m)-linux"
root="dist/$name"
rm -rf "$root"
install -D -m 755 -s "$RELEASE_BINARY" "$root/bin/hostdeck"
install -D -m 644 "data/$id.desktop" "$root/share/applications/$id.desktop"
install -D -m 644 "data/icons/$id.svg" "$root/share/icons/hicolor/scalable/apps/$id.svg"
install -D -m 644 LICENSE "$root/share/licenses/hostdeck/LICENSE"
tar -C dist --sort=name --owner=0 --group=0 --numeric-owner -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256")
rm -rf "$root"
echo "dist/$name.tar.gz"
