#!/usr/bin/env python3
"""Prepares a release and checks one (docs/STANDARD.md section 4). Only when the user asks.

  scripts/releasing.py prepare 1.2.3  turn this checkout into release 1.2.3: the version in
                                      Cargo.toml and Cargo.lock, the changelog's Unreleased
                                      entries under a heading dated today with its links, and
                                      a row in docs/quality-trend.md. Commits nothing.
                                      A pre-release such as 1.2.3-rc.1 leaves the changelog
                                      alone, so its entries stay for the full release.
  scripts/releasing.py notes 1.2.3    print that version's changelog entries; fails unless
                                      Cargo.toml has the same version and the changelog
                                      a section for it (.github/workflows/release.yml). A
                                      pre-release's notes are the Unreleased entries.
  scripts/releasing.py version        print the version in Cargo.toml
"""

import datetime
import pathlib
import re
import subprocess
import sys
import tomllib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import changelog

ROOT = pathlib.Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "Cargo.toml"
CHANGELOG = ROOT / "CHANGELOG.md"
UNRELEASED = "## [Unreleased]"
VERSION = re.compile(r"\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?")


def package():
    return tomllib.loads(MANIFEST.read_text())["workspace"]["package"]


def is_pre_release(version):
    return "-" in version


def release_headings(lines):
    """[(version, match)] for each release heading, newest first."""
    matches = [changelog.RELEASE.match(heading) for _, heading, _ in changelog.sections(lines)]
    return [(heading_version(m), m) for m in matches if m]


def heading_version(match):
    return ".".join(match.group(1, 2, 3)) + (match.group(4) or "")


def entries(lines, name):
    """The text under the section called name, without the links at the end of the file."""
    for _, heading, body in changelog.sections(lines):
        if heading.startswith(f"## [{name}]"):
            return "\n".join(line for _, line in body if not changelog.LINK.match(line)).strip()
    return ""


def links(versions, repository):
    """The link references: each version compared with the one before it, the first to its tag."""
    made = [f"[Unreleased]: {repository}/compare/v{versions[0]}...HEAD"]
    for version, before in zip(versions, versions[1:]):
        made.append(f"[{version}]: {repository}/compare/v{before}...v{version}")
    made.append(f"[{versions[-1]}]: {repository}/releases/tag/v{versions[-1]}")
    return made


def released(text, version, today):
    """The changelog with its Unreleased entries moved under version, dated today."""
    lines = text.splitlines()
    if not entries(lines, "Unreleased"):
        sys.exit("CHANGELOG.md has nothing under Unreleased, so there is nothing to release.")
    kept = "\n".join(line for line in lines if not changelog.LINK.match(line)).rstrip()
    moved = kept.replace(UNRELEASED, f"{UNRELEASED}\n\n## [{version}] - {today}", 1)
    versions = [v for v, _ in release_headings(moved.splitlines())]
    new = moved + "\n\n" + "\n".join(links(versions, package()["repository"])) + "\n"
    errors = changelog.check(new, today)
    if errors:
        sys.exit("The changelog would not be valid:\n" + "\n".join(errors))
    return new


def with_version(manifest, version):
    """Cargo.toml's text with the version under [workspace.package] changed."""
    start = manifest.index("[workspace.package]")
    return manifest[:start] + re.sub(r'(?m)^version = "[^"]*"', f'version = "{version}"', manifest[start:], count=1)


def prepare(version):
    if not VERSION.fullmatch(version):
        sys.exit(f"'{version}' should look like 1.2.3 or 1.2.3-rc.1")
    if not is_pre_release(version):
        CHANGELOG.write_text(released(CHANGELOG.read_text(), version, datetime.date.today()))
    MANIFEST.write_text(with_version(MANIFEST.read_text(), version))
    subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, "-I", "scripts/trend.py", "--record", version], cwd=ROOT, check=True)
    print(f"Prepared {version}. Read the diff, run scripts/check.sh, commit, then tag it v{version} and push both.")


def notes(version):
    current = package()["version"]
    if current != version:
        sys.exit(f"Cargo.toml says {current}, not {version}: run scripts/releasing.py prepare {version} first.")
    lines = CHANGELOG.read_text().splitlines()
    found = entries(lines, "Unreleased" if is_pre_release(version) else version)
    if not found:
        sys.exit(f"CHANGELOG.md has no entries for {version}.")
    print(found)


def main():
    match sys.argv[1:]:
        case ["prepare", version]:
            prepare(version)
        case ["notes", version]:
            notes(version)
        case ["version"]:
            print(package()["version"])
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
