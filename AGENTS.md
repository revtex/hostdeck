# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Core Contract

- AGENTS.md files are binding work contracts for their subtrees
- Work products, source materials, instructions, records, assets, and durable docs must stay understandable from the nearest applicable AGENTS.md plus every parent AGENTS.md above it

## Read Before Editing

1. Read the root AGENTS.md
2. Identify every file or folder you expect to touch
3. Walk from the repository root to each target path
4. Read every AGENTS.md found along each route
5. If a parent AGENTS.md lists a child AGENTS.md whose scope contains the path, read that child and continue from there
6. Use the nearest AGENTS.md as the local contract and parent docs for repo-wide rules
7. If docs conflict, the closer doc controls local work details, but no child doc may weaken DOX

Do not rely on memory. Re-read the applicable DOX chain in the current session before editing.

## Update After Editing

Every meaningful change requires a DOX pass before the task is done.

Update the closest owning AGENTS.md when a change affects:

- purpose, scope, ownership, or responsibilities
- durable structure, contracts, workflows, or operating rules
- required inputs, outputs, permissions, constraints, side effects, or artifacts
- user preferences about behavior, communication, process, organization, or quality
- AGENTS.md creation, deletion, move, rename, or index contents

Update parent docs when parent-level structure, ownership, workflow, or child index changes. Update child docs when parent changes alter local rules. Remove stale or contradictory text immediately. Small edits that do not change behavior or contracts may leave docs unchanged, but the DOX pass still must happen.

## Hierarchy

- Root AGENTS.md is the DOX rail: project-wide instructions, global preferences, durable workflow rules, and the top-level Child DOX Index
- Child AGENTS.md files own domain-specific instructions and their own Child DOX Index
- Each parent explains what its direct children cover and what stays owned by the parent
- The closer a doc is to the work, the more specific and practical it must be

## Child Doc Shape

- Create a child AGENTS.md when a folder becomes a durable boundary with its own purpose, rules, responsibilities, workflow, materials, or quality standards
- Work Guidance must reflect the current standards of the project or user instructions; if there are no specific standards or instructions yet, leave it empty
- Verification must reflect an existing check; if no verification framework exists yet, leave it empty and update it when one exists

Default section order:
- Purpose
- Ownership
- Local Contracts
- Work Guidance
- Verification
- Child DOX Index

## Style

- Keep docs concise, current, and operational
- Document stable contracts, not diary entries
- Put broad rules in parent docs and concrete details in child docs
- Prefer direct bullets with explicit names
- Do not duplicate rules across many files unless each scope needs a local version
- Delete stale notes instead of explaining history
- Trim obvious statements, repeated rules, misplaced detail, and warnings for risks that no longer exist

## Closeout

1. Re-check changed paths against the DOX chain
2. Update nearest owning docs and any affected parents or children
3. Refresh every affected Child DOX Index
4. Remove stale or contradictory text
5. Run existing verification when relevant
6. Report any docs intentionally left unchanged and why

## User Preferences

When the user requests a durable behavior change, record it here or in the relevant child AGENTS.md

- This project follows [docs/STANDARD.md](docs/STANDARD.md): ground rules, structure, docs, quality gates, testing, installing, multi-agent work and the definition of done. The rules below are this project's own additions; none of them drops a rule of the standard.
- `README.md` is the front page for new users: short, friendly, plain sentences, no marketing or machine-sounding phrasing, and only claims the app meets today. Its screenshots (`docs/images/`) show invented servers only, never real connections, names or paths.
- The user guide is the GitHub wiki (`https://github.com/revtex/hostdeck.wiki.git`, branch `master`), one page per topic, in the README's style and with the same rule for pictures. A change to how something works updates its wiki page. Pushing there publishes at once, so it follows the push of the change itself and, like any push, happens only when the user asks; until a release has the change, the page says which version it needs.
- Commit or push only when the user asks. Run `scripts/scan-personal.sh` on the staged changes before any commit.
- Every source file stays at or under 450 lines (`scripts/check.sh` enforces it). Split by responsibility before a file grows past that, and list the new file in its folder's AGENTS.md.
- The code stays at a 4-star SIG maintainability level: `scripts/quality.py` applies SIG's published 4-star limits to production code and `scripts/check.sh` fails above them. Write functions of at most about 15 lines, 5 branches and 2 parameters; never above 30 lines, 10 branches or 4 parameters. Inline callbacks count toward their enclosing function, so long event handlers become named functions. `scripts/quality.py --list` names the units to split.
- Core logic has no UI, platform or I/O-framework code, and has unit tests.
- The code matches the Components table in `docs/architecture.md`: every source file belongs to a component, and components use only what their Depends on lists (`scripts/architecture.py`). A design change updates the table in the same change.
- Every change a user would notice gets a line in `CHANGELOG.md` under `## [Unreleased]`, in Keep a Changelog form (Added, Changed, Deprecated, Removed, Fixed, Security). Releases happen only when the user asks, and each one records the quality trend with `scripts/trend.py --record VERSION`.
- Never loosen a rule to make a check pass: a new Depends on, a changed check or lint setting, an allow-list or exclude entry, or a suppression (`#[allow]`, `noqa`, `eslint-disable`) needs the user's OK and a recorded reason. `scripts/check.sh` lists any since the last commit.
- `scripts/agent-check.sh` checks what you changed after every edit (file length, function caps, architecture, the linter); fix what it reports before moving on. Notes about code that was already over the limits don't block, but don't make that code worse.
- Every new package needs the user's OK first: what it's for and why existing code won't do. Lockfiles are committed; install with `npm ci` / `cargo --locked`; never approve an npm install script or bypass `.npmrc` without the user. Dependencies must have allowed licences and no known vulnerabilities (`scripts/check.sh` checks both).
- Each task ends with a plain-language account for the user: what changed, why, how it fits, and what was not checked. Design decisions go in `docs/architecture.md` under Decisions.
- Helper programs are optional: a missing one disables its feature with a clear message, never a crash.
- Hostdeck is a connection manager in the spirit of MobaXterm and Ásbrú, for **Linux only**: GTK4 + libadwaita, VTE for terminals. Don't add cross-platform layers.
- SSH is built in (`russh`); never shell out to the system `ssh` for SSH sessions. RDP and VNC are drawn natively in tabs; FreeRDP is only an optional "open in its own window" fallback.
- Connections are stored as readable TOML files that never hold secrets. Secrets go to the Secret Service keyring or the encrypted vault, by the user's choice.
- Licence GPL-3.0-or-later. Dependencies must be GPL-3.0-compatible.
- Remotes: `github` is the public GitHub repository (`revtex/hostdeck`). A private Gitea repository will be added later as `origin`; then push to both when asked to push.
- The GitHub account name may appear in the app id and repository links (the user allowed it). `scripts/scan-personal.sh` flags those lines; that is expected, but anything else it flags is fixed before committing.
- The UI takes its colours from the Legion palette through CSS variables when it is installed, and falls back to libadwaita's light and dark styles.
- The app is named "Hostdeck" (command `hostdeck`, app id `io.github.revtex.Hostdeck`). Every name is defined in one place.
- Test runs set `HOSTDECK_CONFIG_DIR=<absolute scratch dir>` (relative or empty counts as unset; one function checks it). Settings, cache and default output live in that dir, the run has its own app id (`io.github.revtex.Hostdeck.Test`), and nothing on the user's system is changed.
- Linux desktop app: `install.sh` installs for the current user without sudo (binary in `~/.local/bin`, menu entry with the full `Exec=` path written then renamed into place, icon in hicolor) and never stops a running copy; `install.sh --uninstall` removes just those three files. The menu entry and icon are named by the app id (`data/io.github.revtex.Hostdeck.desktop`, `data/icons/io.github.revtex.Hostdeck.svg`), and the entry names the X11 window class (`StartupWMClass=hostdeck`); a test in `hostdeck-app` ties them and `install.sh` to `naming.rs`. Icons are our own, in `data/icons/`.
- AUR packages: `packaging/aur/hostdeck/PKGBUILD` builds the latest release, `hostdeck-bin/PKGBUILD` beside it installs that release as GitHub built it, and `hostdeck-git/PKGBUILD` builds `main` on GitHub (only pushed commits count). All three install the same three files as `install.sh` under `/usr`, and stay alike apart from the source and version. A changed system library, helper program or installed file changes all three. After a release is published, set `pkgver` and the checksums in `hostdeck` and `hostdeck-bin`. Test with `makepkg` on a copy in a scratch folder, without installing. Publishing them (with a `.SRCINFO` from `makepkg --printsrcinfo`) is the user's step.
- Checks: `desktop-file-validate` on the menu entry in `data/` (freedesktop.org Desktop Entry spec), and every icon in `data/icons/` must be well-formed SVG.
- Rust Cargo workspace: only `hostdeck-ui` depends on the GUI toolkit (GTK4, libadwaita, VTE); the other library crates have no UI code. `hostdeck-app` is the binary and stays thin. Every name lives in `crates/hostdeck-core/src/naming.rs`.
- Shell scripts are glue (install, entry points, checks), POSIX `sh` unless a script needs bash. shfmt formats them (`shfmt -i 4 -ci -w FILE`) and ShellCheck lints them (settings in `.shellcheckrc`); a sourced file with no shebang starts with `# shellcheck shell=sh`. Logic that needs tests belongs in the project's main language.
- CI is `.github/workflows/checks.yml`, which runs `scripts/check.sh` on every push to main, every pull request and weekly. Gitea runs the same file, as long as there is no `.gitea/workflows`. It runs in a Debian 13 container, whose GTK, libadwaita and VTE are the oldest Hostdeck supports. `scripts/ci-tools.sh` installs the tools at fixed versions (downloads checked against a checksum; zizmor from PyPI hash-checked from `.github/requirements/`); actions and the container image are pinned, and the job only reads the repository. A new library or check tool is added there too. actionlint and zizmor check the workflows.
- Releases (only when the user asks): `scripts/releasing.py prepare X.Y.Z` sets the version, dates the changelog and records the quality trend (a pre-release such as `X.Y.Z-rc.1` leaves the changelog's entries under Unreleased, for the full release); then run `scripts/check.sh`, commit, tag `vX.Y.Z`, and push main and the tag. `.github/workflows/release.yml` runs the checks, builds in the same container for x86_64 and aarch64, packs an archive, a `.deb` and an `.rpm` with `scripts/package.sh` (their metadata is in `packaging/deb/` and `packaging/rpm/`), installs the packages on a clean Debian 13 and Fedora 44, and drafts a GitHub release; the user publishes the draft. Pull requests that change the packaging run all of it but the draft. The job that can write to the repository never runs project code. Each package holds the same files as `install.sh` plus the licence.

## Child DOX Index

| Path | What it covers |
| --- | --- |
| [crates/hostdeck-app/AGENTS.md](crates/hostdeck-app/AGENTS.md) | The `hostdeck` binary: command line and desktop integration. It stays thin and starts the UI from `hostdeck-ui`. |
| [crates/hostdeck-core/AGENTS.md](crates/hostdeck-core/AGENTS.md) | The pure logic every other crate shares: names, folders, test-run detection, the connection model and tree, credential profiles, search, quick connect, proxies, SSH, Telnet, serial, FTP, VNC and RDP plans, RDP certificate fingerprints, keyboard scancodes, FreeRDP's arguments, remote desktop placement and held keys, Docker and Kubernetes command lines, Mosh start-up text, saved tunnels, remote paths, app settings, terminal colours, variables, expect and highlight rules, macros and clusters, key types for the key generator, key files (safety notes, which connections use which key, randomart, the choices a key drop-down offers), starting window sizes, Wake-on-LAN packets. No GUI toolkit, no external programs. |
| [crates/hostdeck-automation/AGENTS.md](crates/hostdeck-automation/AGENTS.md) | Running terminal automation over session output: text and escape sequences, expect rules, keyword highlighting, session log text with secrets masked. No I/O. |
| [crates/hostdeck-import/AGENTS.md](crates/hostdeck-import/AGENTS.md) | Parsers from other tools' files (`~/.ssh/config`, Ásbrú, MobaXterm, Remmina, PuTTY) into connections and folders; saved passwords are never imported. |
| [crates/hostdeck-store/AGENTS.md](crates/hostdeck-store/AGENTS.md) | The TOML files on disk: connection tree and shared folders, credential profiles, app settings, macros, clusters, templates, ids. |
| [crates/hostdeck-secrets/AGENTS.md](crates/hostdeck-secrets/AGENTS.md) | Passwords and passphrases in the Secret Service keyring (a keyring file in test runs). |
| [crates/hostdeck-session/AGENTS.md](crates/hostdeck-session/AGENTS.md) | The messages between a running session and the window, desktop updates and input with the framebuffer, and the file types SFTP and FTP share. |
| [crates/hostdeck-ssh/AGENTS.md](crates/hostdeck-ssh/AGENTS.md) | The built-in SSH client: proxies, jump hosts, host keys, logins, the terminal session, SFTP, tunnels, X11 and agent forwarding, starting `mosh-server`, byte streams through jump hosts for VNC. |
| [crates/hostdeck-term/AGENTS.md](crates/hostdeck-term/AGENTS.md) | Telnet (written in-house), serial port sessions, the relay for a local program's pty, and sending Wake-on-LAN. |
| [crates/hostdeck-ftp/AGENTS.md](crates/hostdeck-ftp/AGENTS.md) | The FTP and FTPS session behind the Files page. |
| [crates/hostdeck-vnc/AGENTS.md](crates/hostdeck-vnc/AGENTS.md) | The VNC (RFB) session on a byte stream the window opens: login, screen updates, input, clipboard. |
| [crates/hostdeck-rdp/AGENTS.md](crates/hostdeck-rdp/AGENTS.md) | The RDP session on a byte stream the window opens: certificate check, NLA or TLS login, screen updates, pointer, input as scancodes, clipboard; and FreeRDP in its own window as the fallback. |
| [crates/hostdeck-ui/AGENTS.md](crates/hostdeck-ui/AGENTS.md) | The GTK4/libadwaita window: sidebar, files page (SFTP or FTP) and transfers, tabs and splits, terminals (sessions and local programs), terminal automation (macros, clusters, shared typing, expect rules, highlighting, session logs), the command palette, templates, shared folders, remote desktop tabs (VNC, RDP), dialogs, tunnels manager, theming. |

Other docs: [README.md](README.md) (the front page: what it is, screenshots, install), [the wiki](https://github.com/revtex/hostdeck/wiki) (the user guide: how to use every part), [docs/architecture.md](docs/architecture.md) (how the parts fit), [docs/features.md](docs/features.md) (feature checklist), [docs/roadmap.md](docs/roadmap.md) (milestones and test servers), [docs/STANDARD.md](docs/STANDARD.md) (the base standard).
