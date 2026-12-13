#!/usr/bin/env bash
# Linux WP4 rule-corpus gate. Run in a clean checkout with a new output path.
set -euo pipefail
export LC_ALL=C RUSTUP_TOOLCHAIN=1.98.1 CARGO_NET_OFFLINE=true
if [[ $# != 1 || -z $1 ]]; then
    printf 'usage: %s FRESH_OUTPUT_DIRECTORY\n' "$0" >&2
    exit 64
fi
root=$(git rev-parse --show-toplevel)
cd -- "$root"
status=$(git status --porcelain)
if [[ -n $status ]]; then
    printf 'WP4 requires a clean checkout.\n' >&2
    exit 2
fi
mkdir -- "$1"
out=$(cd -- "$1" && pwd -P)
export CARGO_TARGET_DIR="$root/target"
binary="$CARGO_TARGET_DIR/debug/rust-assay"
git rev-parse HEAD 'HEAD^{tree}' >"$out/source.txt"
sha256sum Cargo.toml Cargo.lock tests/rule_corpus.rs eng/wp4-tests.txt >"$out/inputs.sha256"

run() {
    local label=$1 expected=$2 actual=0
    shift 2
    "$@" >"$out/$label.stdout" 2>"$out/$label.stderr" || actual=$?
    {
        printf '%s\t%s\t%s\t' "$label" "$expected" "$actual"
        printf '%q ' "$@"
        printf '\n'
    } >>"$out/commands.tsv"
    if [[ $actual != "$expected" ]]; then
        printf '%s expected %s, got %s. See %s.\n' "$label" "$expected" "$actual" "$out" >&2
        return 1
    fi
}

run rustc 0 rustc +1.98.1 --version
run cargo 0 cargo +1.98.1 --version
run format 0 cargo +1.98.1 fmt --check
run clippy 0 cargo +1.98.1 clippy --locked --offline --all-targets -- -D warnings
run corpus 0 cargo +1.98.1 test --locked --offline --test rule_corpus
awk '/^test .* \.\.\. ok$/ {print $2}' "$out/corpus.stdout" | sort >"$out/passed.txt"
diff -u eng/wp4-tests.txt "$out/passed.txt"
awk '/^test result:/ && !/5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;/ {exit 1}' "$out/corpus.stdout"
run build 0 cargo +1.98.1 build --locked --offline --bin rust-assay
sha256sum "$binary" >"$out/binary.sha256"
run clean 0 "$binary" check examples/clean/src/domain --json
run violations 1 "$binary" check examples/violations/src/domain --json
run identity-json 1 "$binary" check examples/violations/src/domain --identity --json
run identity-sarif 1 "$binary" check examples/violations/src/domain --identity --sarif
jq -es 'length == 2 and .[0].verdict == "Pass" and .[1].verdict == "Fail"
    and (.[1].findings | length == 3)' "$out/clean.stdout" "$out/violations.stdout" >/dev/null
jq -es 'length == 2 and
    ([.[0].findings[].observationId] ==
     [.[1].runs[0].results[].partialFingerprints.observationId])' \
    "$out/identity-json.stdout" "$out/identity-sarif.stdout" >/dev/null
sha256sum -c "$out/binary.sha256"
sha256sum -c "$out/inputs.sha256"
git status --porcelain --untracked-files=no >"$out/final-status.txt"
test ! -s "$out/final-status.txt"
git rev-parse HEAD 'HEAD^{tree}' | cmp - "$out/source.txt"
(
    cd -- "$out"
    sha256sum -c - <<'HASHES'
a0f49b4b132351d3dff7fcc42ed5b0662bedaf788468d301238331fc98acf0cd  clean.stdout
efe7c5f6d57429ab4a2501da759961d8700aab93fcab400e8c930babcc07657a  violations.stdout
HASHES
    manifest=$(find . -type f -print0 | sort -z | xargs -0 sha256sum)
    printf '%s\n' "$manifest" >manifest.sha256
    sha256sum -c manifest.sha256
)
