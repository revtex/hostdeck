# shellcheck shell=sh
# Rust checks, run by scripts/check.sh.
format_check() { cargo fmt --all -- --check; }
# --locked: build exactly what Cargo.lock records, never newer versions picked on the fly.
lint() { cargo clippy --locked --workspace --all-targets -- -D warnings; }
run_tests() { cargo test --locked --workspace --quiet; }
audit() {
    need_lockfile Cargo.lock "cargo generate-lockfile" || return 1
    python3 -I scripts/licences.py cargo || return 1
    [ "$CHECK_OFFLINE" = true ] && return 0
    command -v cargo-audit >/dev/null || {
        echo "cargo-audit is missing: install it (cargo install --locked cargo-audit, or your package manager)." >&2
        return 1
    }
    cargo audit --quiet
}
