# shellcheck shell=sh
# Linux desktop checks, run by scripts/check.sh: the menu entry follows the freedesktop.org
# Desktop Entry spec (desktop-file-validate, from desktop-file-utils), and every icon in
# data/icons/ is well-formed SVG.
need_validator() {
    command -v desktop-file-validate >/dev/null || {
        echo "desktop-file-validate is missing: install desktop-file-utils (your package manager)." >&2
        return 1
    }
}
format_check() { :; }
lint() {
    need_validator || return 1
    desktop-file-validate data/*.desktop || return 1
    python3 -I -c '
import pathlib, sys, xml.etree.ElementTree as ET
bad = 0
for icon in sorted(pathlib.Path("data/icons").rglob("*.svg")):
    try:
        root = ET.parse(icon).getroot()
    except ET.ParseError as error:
        print(f"{icon}: not well-formed SVG: {error}", file=sys.stderr); bad = 1; continue
    if root.tag != "{http://www.w3.org/2000/svg}svg":
        print(f"{icon}: the root element is {root.tag}, not an SVG <svg>", file=sys.stderr); bad = 1
sys.exit(bad)'
}
run_tests() { :; }
audit() { :; }
# Per-edit lint (scripts/check.sh --loop): the menu entry, when it changed.
lint_files() {
    printf '%s\n' "$CHANGED_FILES" | grep -q '^data/.*\.desktop$' || return 0
    need_validator && desktop-file-validate data/*.desktop
}
