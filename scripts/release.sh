# shellcheck shell=sh
# Sourced by install.sh: how to build the release binary, and where it ends up. --locked, like
# the checks: exactly the crates Cargo.lock records.
build_release() { cargo build --release --locked -p hostdeck-app; }
export RELEASE_BINARY="${CARGO_TARGET_DIR:-target}/release/hostdeck"
