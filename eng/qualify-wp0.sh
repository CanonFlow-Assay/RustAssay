#!/usr/bin/env bash
set -euo pipefail

if test "$#" -ne 1; then
    printf 'usage: %s FRESH_OUTPUT_DIRECTORY\n' "$0" >&2
    exit 64
fi

output=$1
if test -e "$output"; then
    printf 'output must be new: %s\n' "$output" >&2
    exit 64
fi

root=$(git rev-parse --show-toplevel)
cd -- "$root"
if test -n "$(git status --porcelain --untracked-files=no)"; then
    printf 'WP0 qualification requires a clean tracked worktree.\n' >&2
    exit 2
fi

mkdir -p -- "$output"
: >"$output/commands.tsv"
printf 'label\texpected_exit\tactual_exit\n' >>"$output/commands.tsv"

run() {
    local label=$1 expected=$2
    shift 2
    local actual=0
    set +e
    "$@" >"$output/$label.stdout.log" 2>"$output/$label.stderr.log"
    actual=$?
    set -e
    printf '%s\t%s\t%s\n' "$label" "$expected" "$actual" >>"$output/commands.tsv"
    if test "$actual" -ne "$expected"; then
        printf '%s expected exit %s, observed %s; inspect retained logs.\n' \
            "$label" "$expected" "$actual" >&2
        return 1
    fi
}

run fmt 0 cargo +1.98.1 fmt --check
run clippy 0 cargo +1.98.1 clippy --locked --offline --all-targets -- -D warnings
run tests 0 cargo +1.98.1 test --locked --offline
run build 0 cargo +1.98.1 build --locked --offline --bin rust-assay
run advisory-clippy 0 cargo +1.98.1 clippy --locked --offline --all-targets \
    --no-deps --message-format=json -- --force-warn clippy::cognitive_complexity
run advisory-receipt 0 target/debug/rust-assay review-logic \
    "$output/advisory-clippy.stdout.log"
run clean-first 0 target/debug/rust-assay check examples/clean/src/domain --json
run clean-second 0 target/debug/rust-assay check examples/clean/src/domain --json
run violations-first 1 target/debug/rust-assay check examples/violations/src/domain --json
run violations-second 1 target/debug/rust-assay check examples/violations/src/domain --json

cmp -- "$output/clean-first.stdout.log" "$output/clean-second.stdout.log"
cmp -- "$output/violations-first.stdout.log" "$output/violations-second.stdout.log"
python3 -m json.tool "$output/clean-first.stdout.log" >/dev/null
python3 -m json.tool "$output/violations-first.stdout.log" >/dev/null
python3 -m json.tool "$output/advisory-receipt.stdout.log" >/dev/null

test_count=$(awk '
    /^test result: ok\. / {
        for (i = 1; i <= NF; i += 1) {
            if ($i == "passed;") total += $(i - 1)
        }
    }
    END { print total + 0 }
' "$output/tests.stdout.log")
printf 'observed_tests=%s\n' "$test_count" >"$output/test-count.txt"
if test "$test_count" -ne 19; then
    printf 'WP0 baseline requires 19 passed tests, observed %s.\n' "$test_count" >&2
    exit 1
fi
if ! grep -Eq '"observedTargets": 22' "$output/advisory-receipt.stdout.log"; then
    printf 'WP0 advisory target coverage changed; review the receipt.\n' >&2
    exit 1
fi

git rev-parse HEAD 'HEAD^{tree}' >"$output/source-identities.txt"
rustc +1.98.1 --version >"$output/toolchain.txt"
cargo +1.98.1 --version >>"$output/toolchain.txt"
git status --porcelain --untracked-files=no >"$output/final-status.txt"
if test -s "$output/final-status.txt"; then
    printf 'WP0 qualification changed tracked source.\n' >&2
    exit 1
fi

(
    cd -- "$output"
    sha256sum ./* >manifest.sha256
)
printf 'WP0 qualification passed for %s with %s tests.\n' \
    "$(git rev-parse HEAD)" "$test_count"
