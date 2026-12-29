#!/usr/bin/env sh
# The checks .github/workflows/ci.yml runs, on this machine, before a commit.
#
# CI runs on windows-latest; this script runs the same commands on the machine
# that is committing, against the working tree (not the index: keep unrelated
# edits out of the tree while committing). A green run here is what a green
# push looks like.
#
#   sh scripts/verify.sh                      # everything, like CI
#   LUMINGO_PRECOMMIT=quick sh scripts/verify.sh
#
# The quick mode runs exactly these commands:
#   scripts/check-case-collisions.mjs
#   scripts/check-docs.mjs
#   scripts/check-benchmark-report.mjs docs/BENCHMARK_REPORT.md
#   scripts/check-bench-contract.mjs
#   cargo fmt --all -- --check
#   scripts/check-license-register.mjs
#
# The full mode adds clippy, the tests and the dependency license check; the
# quick mode skips them, so a quick commit can still fail CI.
#
# The benchmark report's check reads the result files the report names and
# holds the numbers the report quotes to them — the soak section's, the
# end-to-end section's and the closing table's Measured column's — so a
# number that has drifted from the file it was read from fails the gate.
set -eu

# Run from the repository root, whatever the caller's directory was. A clear
# message when this is not inside a checkout, instead of a confusing failure
# from the first cargo command.
if ! root="$(git rev-parse --show-toplevel 2>/dev/null)"; then
    echo "pre-commit: this is not inside a git checkout. Run it from the Lumingo repository." >&2
    exit 1
fi
cd "$root" || exit 1

if [ "${LUMINGO_PRECOMMIT:-full}" = "quick" ]; then
    quick=1
else
    quick=0
fi

started=$(date +%s)
current=""
on_exit() {
    code=$?
    if [ "$code" -ne 0 ] && [ -n "$current" ]; then
        printf '\npre-commit: FAILED at: %s\n' "$current" >&2
        printf 'pre-commit: fix the error above, then commit again.\n' >&2
        printf 'pre-commit: `git commit --no-verify` skips this hook; CI still runs every check.\n' >&2
    fi
}
trap on_exit EXIT

step() {
    current="$1"
    printf '\n==> %s\n' "$1"
}

if [ "$quick" = 1 ]; then
    printf 'pre-commit: LUMINGO_PRECOMMIT=quick — running: scripts/check-case-collisions.mjs, scripts/check-docs.mjs, scripts/check-benchmark-report.mjs docs/BENCHMARK_REPORT.md, scripts/check-bench-contract.mjs, cargo fmt --all -- --check, scripts/check-license-register.mjs.\n'
    printf 'pre-commit: clippy, the tests and the dependency license check are skipped.\n'
fi

# First, because it is instant and because the mistake it catches is invisible
# on this machine: two paths that differ only in case are one file on Windows,
# where CI runs, while this file system keeps them apart.
step "no two tracked paths differ only in case"
node scripts/check-case-collisions.mjs

# The release documents state facts about the code, so they must still say the
# truth. This runs in the quick mode too: it is a second of work, and a
# document that has drifted from the code is a document that lies.
step "the release documents match the code"
node scripts/check-docs.mjs

# The benchmark report holds one row per PRD target, with a verdict the plan
# allows and every cell filled, and the numbers its soak section, its
# end-to-end section and its closing table's Measured column quote are held to
# the result files they were read from. This runs in the quick mode too: it
# is a second of work, and a report that has lost a row, or that quotes a
# number its file does not hold, states less than it measured.
step "the benchmark report covers every PRD target"
node scripts/check-benchmark-report.mjs docs/BENCHMARK_REPORT.md

# The benchmark harness and the app share the latency metric names and the
# floor rule, and the app cannot import the harness's copy of either. This
# runs in the quick mode too: it reads five files and takes no time, and a
# drift in one side would tag the rows and the report differently while every
# other check stayed green.
step "the benchmark harness and the app agree on their contract"
node scripts/check-bench-contract.mjs

step "cargo fmt --all -- --check"
cargo fmt --all -- --check

# The license register must name every dependency the build ships, with the
# status `ok`. This runs in the quick mode too: it is a second or two of
# work, and it catches a dependency that entered the build without a row
# before the release does.
step "the license register matches what the build ships"
node scripts/check-license-register.mjs

if [ "$quick" = 0 ]; then
    step "cargo clippy --workspace --all-targets -- -D warnings"
    cargo clippy --workspace --all-targets -- -D warnings

    step "cargo test --workspace"
    cargo test --workspace

    if command -v cargo-deny >/dev/null 2>&1; then
        step "cargo deny check licenses"
        cargo deny check licenses
    else
        printf '\n==> skipped: cargo deny (not installed). Install with: cargo install cargo-deny --locked\n'
    fi
fi

current=""
printf '\npre-commit: all checks passed in %ss.\n' "$(( $(date +%s) - started ))"
