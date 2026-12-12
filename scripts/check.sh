#!/usr/bin/env bash
# Runs the four checks of the project: the formatting, the compiler, the tests
# and the linter.
#
# The checks are the ones the README names and the ones CI runs, so a change
# that is green here is green on every machine.
#
# A failing check does not stop the script: every check runs, each one prints
# its own exit code, and the script ends with a non-zero exit code when any of
# them failed.
#
# Usage:
#   scripts/check.sh
#   bash scripts/check.sh
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if ! command -v cargo >/dev/null 2>&1; then
    echo "==> 没有找到 cargo" >&2
    echo "    装 Rust：https://rustup.rs （装完用 rustup default stable 选工具链）" >&2
    exit 1
fi

FAILED=()

run_check() {
    local label="$1"
    shift
    echo "==> $label"
    "$@"
    local code=$?
    echo "    退出码 $code"
    if [ "$code" -ne 0 ]; then
        FAILED+=("$label")
    fi
}

echo "==> 工具链：$(rustup show active-toolchain 2>/dev/null)"
echo "==> Rust：$(rustc --version)"

run_check "cargo fmt --check" cargo fmt --check
run_check "cargo check --all-targets" cargo check --all-targets
run_check "cargo test" cargo test
run_check "cargo clippy --all-targets --all-features -- -D warnings" \
    cargo clippy --all-targets --all-features -- -D warnings

if [ "${#FAILED[@]}" -gt 0 ]; then
    echo "==> 有检查没过：${FAILED[*]}" >&2
    exit 1
fi

echo "==> 四道检查都过了"
