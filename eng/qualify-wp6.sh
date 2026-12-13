#!/usr/bin/env bash
# Linux WP6 package and consumer gate. Run in a clean checkout with a new output path.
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
    printf 'WP6 requires a clean checkout.\n' >&2
    exit 2
fi
mkdir -- "$1"
out=$(realpath -- "$1")
head=$(git rev-parse HEAD)
previous=0689167317b1b69db40d3bbdd4fe05af72aca50a
work=$(mktemp -d /tmp/rustassay-wp6.XXXXXXXX)
cleanup() {
    local code=$?
    trap - EXIT
    trap '' HUP INT TERM
    rm -rf -- "$work" || exit 1
    exit "$code"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir "$out/security"
git rev-parse HEAD 'HEAD^{tree}' >"$out/source.txt"
printf '%s\n' "$previous" >"$out/rollback-source.txt"
sha256sum Cargo.toml Cargo.lock rust-toolchain.toml eng/qualify-wp6.sh eng/wp6_package.py >"$out/inputs.sha256"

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

for name in first second-longer; do
    run "clone-$name" 0 git clone --quiet --no-hardlinks --no-checkout "$root" "$work/$name"
    run "checkout-$name" 0 git -C "$work/$name" checkout --quiet --detach "$head"
    run "package-$name" 0 env CARGO_TARGET_DIR="$out/build-$name" \
        cargo +1.98.1 package --locked --offline --manifest-path "$work/$name/Cargo.toml"
    cp -- "$out/build-$name/package/rust-assay-0.1.0.crate" "$out/$name.crate"
done
run reproducibility 0 python3 eng/wp6_package.py compare \
    "$out/first.crate" "$out/second-longer.crate" "$out/reproducibility.json"
jq -e '.rawBytesEqual and .membersEqual and .memberCount > 0' "$out/reproducibility.json" >/dev/null

run collision-fixtures 0 python3 - "$out" <<'PY'
import io
import sys
import tarfile
from pathlib import Path

out = Path(sys.argv[1])
for label, name in [
    ("dot-component", "rust-assay-0.1.0/./collision.txt"),
    ("repeated-separator", "rust-assay-0.1.0//collision.txt"),
]:
    with tarfile.open(out / f"{label}.crate", "w:gz") as bundle:
        for member_name, content in [
            (name, b"first\n"),
            ("rust-assay-0.1.0/collision.txt", b"second\n"),
        ]:
            member = tarfile.TarInfo(member_name)
            member.size = len(content)
            member.mode = 0o644
            member.mtime = 0
            bundle.addfile(member, io.BytesIO(content))
PY
for name in dot-component repeated-separator; do
    run "archive-$name-compare" 1 python3 eng/wp6_package.py compare \
        "$out/$name.crate" "$out/$name.crate" "$out/$name.json"
    grep -F 'non-canonical' "$out/archive-$name-compare.stderr" >/dev/null
    run "archive-$name-extract" 1 python3 eng/wp6_package.py extract \
        "$out/$name.crate" "$out/$name-source"
    grep -F 'non-canonical' "$out/archive-$name-extract.stderr" >/dev/null
    test ! -e "$out/$name-source"
done

run package-previous 0 git clone --quiet --no-hardlinks --no-checkout "$root" "$work/previous"
run checkout-previous 0 git -C "$work/previous" checkout --quiet --detach "$previous"
run package-previous-build 0 env CARGO_TARGET_DIR="$out/build-previous" \
    cargo +1.98.1 package --locked --offline --manifest-path "$work/previous/Cargo.toml"
cp -- "$out/build-previous/package/rust-assay-0.1.0.crate" "$out/previous.crate"

for name in candidate previous; do
    crate="$out/first.crate"
    if [[ $name == previous ]]; then crate="$out/previous.crate"; fi
    run "extract-$name" 0 python3 eng/wp6_package.py extract "$crate" "$out/$name-source"
done
git show "$previous:Cargo.lock" >"$out/previous.Cargo.lock"

install_stage() {
    local label=$1 source=$2 expected_lock="$root/Cargo.lock"
    if [[ $source == previous-source ]]; then expected_lock="$out/previous.Cargo.lock"; fi
    run "$label-lock-source" 0 cmp -- "$expected_lock" \
        "$out/$source/rust-assay-0.1.0/Cargo.lock"
    run "metadata-$label" 0 cargo +1.98.1 metadata \
        --manifest-path "$out/$source/rust-assay-0.1.0/Cargo.toml" \
        --locked --offline --format-version 1
    run "install-$label" 0 env CARGO_TARGET_DIR="$out/$label-target" \
        cargo +1.98.1 install --path "$out/$source/rust-assay-0.1.0" \
        --locked --offline --root "$out/consumer" --force
    cp -- "$out/consumer/.crates.toml" "$out/$label-cargo-registration.toml"
    cp -- "$out/consumer/.crates2.json" "$out/$label-cargo-registration.json"
    sha256sum "$out/consumer/bin/rust-assay" >"$out/$label-binary.sha256"
    run "$label-clean" 0 "$out/consumer/bin/rust-assay" check \
        "$out/$source/rust-assay-0.1.0/examples/clean/src/domain" --json
    run "$label-violations" 1 "$out/consumer/bin/rust-assay" check \
        "$out/$source/rust-assay-0.1.0/examples/violations/src/domain" --json
    jq -e '.verdict == "Pass" and .scannedFiles == 1 and .findings == []' \
        "$out/$label-clean.stdout" >/dev/null
    jq -e '.verdict == "Fail" and .scannedFiles == 1 and (.findings | length == 3)' \
        "$out/$label-violations.stdout" >/dev/null
}

install_stage candidate-first candidate-source
install_stage rollback previous-source
install_stage candidate-reinstall candidate-source
cmp "$out/candidate-first-binary.sha256" "$out/candidate-reinstall-binary.sha256"
cmp "$out/candidate-first-clean.stdout" "$out/candidate-reinstall-clean.stdout"
cmp "$out/candidate-first-violations.stdout" "$out/candidate-reinstall-violations.stdout"

cp -a -- "$out/candidate-source" "$out/stale-lock-source"
run stale-lock-fixture 0 python3 - "$out/stale-lock-source/rust-assay-0.1.0/Cargo.lock" <<'PY'
import sys
from pathlib import Path

lock = Path(sys.argv[1])
original = lock.read_text()
package = '[[package]]\nname = "rust-assay"\nversion = "0.1.0"'
if original.count(package) != 1:
    raise SystemExit("expected one root package lock entry")
lock.write_text(original.replace(package, package.replace("0.1.0", "0.1.1")))
PY
run stale-lock-metadata 101 cargo +1.98.1 metadata \
    --manifest-path "$out/stale-lock-source/rust-assay-0.1.0/Cargo.toml" \
    --locked --offline --format-version 1
grep -F 'cannot update the lock file' "$out/stale-lock-metadata.stderr" >/dev/null
grep -F -- '--locked was passed to prevent this' "$out/stale-lock-metadata.stderr" >/dev/null
run stale-lock-repair 0 cargo +1.98.1 metadata \
    --manifest-path "$out/stale-lock-source/rust-assay-0.1.0/Cargo.toml" \
    --offline --format-version 1
run stale-lock-repaired-source 0 cmp -- Cargo.lock \
    "$out/stale-lock-source/rust-assay-0.1.0/Cargo.lock"
run stale-lock-repaired-metadata 0 cargo +1.98.1 metadata \
    --manifest-path "$out/stale-lock-source/rust-assay-0.1.0/Cargo.toml" \
    --locked --offline --format-version 1

cp -a -- "$out/candidate-source" "$out/tampered-source"
sed -i '/^\[dependencies.sha2\]$/,/^\[/ s/^version = "0.11.3"$/version = "0.11.4"/' \
    "$out/tampered-source/rust-assay-0.1.0/Cargo.toml"
run lock-tamper 101 env CARGO_TARGET_DIR="$out/lock-tamper-target" \
    cargo +1.98.1 install --path "$out/tampered-source/rust-assay-0.1.0" \
    --locked --offline --root "$out/tampered-consumer" --force
grep -F 'failed to select a version for the requirement `sha2 = "^0.11.4"`' \
    "$out/lock-tamper.stderr" >/dev/null
run missing-package 101 env CARGO_TARGET_DIR="$out/missing-target" \
    cargo +1.98.1 install --path "$work/missing" --locked --offline \
    --root "$out/missing-consumer" --force
cp -- "$out/first.crate" "$out/tampered.crate"
printf '\0' >>"$out/tampered.crate"
first_digest=$(sha256sum "$out/first.crate" | awk '{print $1}')
printf '%s  %s\n' "$first_digest" "$out/tampered.crate" >"$out/tampered.sha256"
run archive-digest 1 sha256sum -c "$out/tampered.sha256"

run metadata 0 cargo +1.98.1 metadata --locked --offline --format-version 1
mv -- "$out/metadata.stdout" "$out/security/metadata.json"
cp -- Cargo.lock "$out/security/Cargo.lock"
if grep -E 'package `(serde|serde_core|serde_derive) v1\.0\.229`.*yanked' \
    "$out/package-first.stderr" >"$out/security/yanked.txt"; then
    yanked=true
else
    yanked=false
fi
if command -v cargo-audit >"$out/security/cargo-audit-path"; then
    scanner=present
else
    scanner=unavailable
fi
if [[ -d $HOME/.cargo/advisory-db ]]; then
    database=present
else
    database=unavailable
fi
jq -n --argjson yanked "$yanked" --arg scanner "$scanner" --arg database "$database" '{
    verdict: "Inconclusive",
    releaseSecurityComplete: false,
    yankedPackagesObserved: $yanked,
    cargoAudit: $scanner,
    rustsecDatabase: $database,
    missingEvidence: [
        "A current reviewed RustSec database and cargo-audit execution are unavailable.",
        "Yanked locked dependencies require a separately reviewed correction."
    ]
}' >"$out/security/status.json"
jq -e '.verdict == "Inconclusive" and .releaseSecurityComplete == false' \
    "$out/security/status.json" >/dev/null
sha256sum --quiet -c "$out/inputs.sha256"
git rev-parse HEAD 'HEAD^{tree}' | cmp - "$out/source.txt"
git status --porcelain --untracked-files=no >"$out/final-status.txt"
test ! -s "$out/final-status.txt"
(
    cd -- "$out"
    manifest=$(find . -type f -print0 | sort -z | xargs -0 sha256sum)
    printf '%s\n' "$manifest" >manifest.sha256
    sha256sum --quiet -c manifest.sha256
)
