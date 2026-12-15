#!/bin/sh
# Packs the release binary into dist/, for the processor it was built for:
#   scripts/package.sh archive  hostdeck-VERSION-ARCH-linux.tar.gz, laid out like an install
#                               prefix, so it unpacks straight into ~/.local or /usr/local
#   scripts/package.sh deb      the Debian and Ubuntu package (needs dpkg-dev)
#   scripts/package.sh rpm      the Fedora and openSUSE package (needs rpmbuild)
# Several can be named at once. Run by .github/workflows/release.yml after the release build;
# the packages take their library dependencies from the binary itself.
set -eu
cd "$(dirname "$0")/.."
. scripts/release.sh
id=io.github.revtex.Hostdeck
version="$(python3 -I scripts/releasing.py version)"
# 1.0.0-rc.1 is 1.0.0~rc.1 to both package formats, which sorts before 1.0.0.
package_version="$(echo "$version" | tr - '~')"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# stage PREFIX: the installed files under it.
stage() {
    install -D -m 755 -s "$RELEASE_BINARY" "$1/bin/hostdeck"
    install -D -m 644 "data/$id.desktop" "$1/share/applications/$id.desktop"
    install -D -m 644 "data/icons/$id.svg" "$1/share/icons/hicolor/scalable/apps/$id.svg"
}

archive() {
    name="hostdeck-$version-$(uname -m)-linux"
    stage "$work/$name"
    install -D -m 644 LICENSE "$work/$name/share/licenses/hostdeck/LICENSE"
    tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner -czf "dist/$name.tar.gz" "$name"
    echo "dist/$name.tar.gz"
}

deb() {
    root="$work/deb"
    arch="$(dpkg --print-architecture)"
    stage "$root/usr"
    install -D -m 644 packaging/deb/copyright "$root/usr/share/doc/hostdeck/copyright"
    # dpkg-shlibdeps reads debian/control in the current folder, if only its first line.
    mkdir -p "$work/shlibs/debian" "$root/DEBIAN"
    echo "Source: hostdeck" >"$work/shlibs/debian/control"
    depends="$(cd "$work/shlibs" && dpkg-shlibdeps -O "$root/usr/bin/hostdeck" | sed -n 's/^shlibs:Depends=//p')"
    [ -n "$depends" ] || {
        echo "dpkg-shlibdeps found no library dependencies." >&2
        return 1
    }
    size="$(du -sk "$root/usr" | cut -f1)"
    sed -e "s/@VERSION@/$package_version/" -e "s/@ARCH@/$arch/" -e "s/@SIZE@/$size/" \
        -e "s/@DEPENDS@/$depends/" packaging/deb/control.in >"$root/DEBIAN/control"
    dpkg-deb --root-owner-group --build "$root" "dist/hostdeck_${version}_$arch.deb"
}

rpm() {
    stage "$work/rpm/usr"
    install -D -m 644 LICENSE "$work/rpm/usr/share/licenses/hostdeck/LICENSE"
    rpmbuild -bb --quiet --define "_topdir $work/rpmbuild" --define "staged $work/rpm" \
        --define "package_version $package_version" packaging/rpm/hostdeck.spec
    built="dist/hostdeck-$version.$(uname -m).rpm"
    cp "$work"/rpmbuild/RPMS/*/*.rpm "$built"
    echo "$built"
}

[ $# -gt 0 ] || set -- help
mkdir -p dist
for kind in "$@"; do
    case "$kind" in
        archive) archive ;;
        deb) deb ;;
        rpm) rpm ;;
        *)
            echo "Usage: $0 archive|deb|rpm..." >&2
            exit 2
            ;;
    esac
done
