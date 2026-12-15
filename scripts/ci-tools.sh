#!/bin/sh
# Installs what the workflows in .github/workflows need, in their Debian container (as root).
# Never run it on your own computer: it installs system packages.
#   scripts/ci-tools.sh build   the C toolchain, GTK, libadwaita, VTE, and Rust
#   scripts/ci-tools.sh checks  the tools scripts/check.sh uses besides those (x86_64 only)
#   scripts/ci-tools.sh package what scripts/package.sh needs to make .deb and .rpm packages
# Versions are fixed and downloads are checked against a checksum, so lints don't change under
# the project: move them on purpose, in step with the ones you use locally.
set -eu
cd "$(dirname "$0")/.."
[ "${CI:-}" = true ] || {
    echo "scripts/ci-tools.sh is for CI containers only (CI=true)." >&2
    exit 1
}
RUST=1.100.1
TOOLS=/usr/local/bin
DOWNLOADS="$(mktemp -d)"
trap 'rm -rf "$DOWNLOADS"' EXIT

# download URL SHA256: prints the path of the checked file.
download() {
    file="$DOWNLOADS/${1##*/}"
    curl --proto '=https' --retry 3 -fsSLo "$file" "$1"
    echo "$2  $file" | sha256sum -c - >&2
    echo "$file"
}

packages() {
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends "$@"
}

build_tools() {
    packages gcc libc6-dev pkg-config curl ca-certificates \
        libgtk-4-dev libadwaita-1-dev libvte-2.91-gtk4-dev
    case "$(uname -m)" in
        x86_64) sum=b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55 ;;
        aarch64) sum=9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282 ;;
        *)
            echo "No rustup checksum for $(uname -m)." >&2
            return 1
            ;;
    esac
    init="$(download "https://static.rust-lang.org/rustup/archive/1.29.3/$(uname -m)-unknown-linux-gnu/rustup-init" "$sum")"
    chmod 755 "$init"
    "$init" -y --no-modify-path --profile minimal --component rustfmt,clippy --default-toolchain "$RUST"
    echo "$HOME/.cargo/bin" >>"$GITHUB_PATH"
}

check_tools() {
    packages desktop-file-utils python3 python3-venv xz-utils
    audit="$(download https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv0.23.0/cargo-audit-x86_64-unknown-linux-musl-v0.23.0.tgz \
        4f01c74ed84b2dffd0b1d37012a62cdf2a92c96e25bdf8eec7fcc0d4d3eb7811)"
    tar -xzf "$audit" --strip-components=1 --wildcards -C "$TOOLS" '*/cargo-audit'
    shfmt="$(download https://github.com/mvdan/sh/releases/download/v3.14.1/shfmt_v3.14.1_linux_amd64 \
        76e77641faa025814b77f153b29796b8e6fa2fca03e0c76a691608b86c7ea7bf)"
    install -m 755 "$shfmt" "$TOOLS/shfmt"
    shellcheck="$(download https://github.com/koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.linux.x86_64.tar.xz \
        28827970d4166f58329182a0593f506ea54b40e34f18414ff43392baff9dc754)"
    tar -xJf "$shellcheck" --strip-components=1 -C "$TOOLS" shellcheck-v0.12.0/shellcheck
    actionlint="$(download https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz \
        8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8)"
    tar -xzf "$actionlint" -C "$TOOLS" actionlint
    # zizmor from PyPI, in its own environment, checked against the hashes in the file.
    python3 -m venv /opt/zizmor
    /opt/zizmor/bin/pip install -q --require-hashes --no-deps -r .github/requirements/zizmor.txt
    ln -s /opt/zizmor/bin/zizmor "$TOOLS/zizmor"
}

case "${1:-}" in
    build) build_tools ;;
    checks) check_tools ;;
    package) packages dpkg-dev rpm python3 ;;
    *)
        echo "Usage: $0 build|checks|package" >&2
        exit 2
        ;;
esac
