#!/usr/bin/env bash
# Linux WP3 gate. Run in a clean checkout with a new output path.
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
    printf 'WP3 requires a clean checkout.\n' >&2
    exit 2
fi
mkdir -- "$1"
out=$(cd -- "$1" && pwd -P)
export CARGO_TARGET_DIR="$root/target"
binary="$CARGO_TARGET_DIR/debug/rust-assay"
git rev-parse HEAD 'HEAD^{tree}' >"$out/source.txt"
sha256sum Cargo.toml Cargo.lock rust-toolchain.toml eng/wp2-tests.txt eng/wp3-tests.tsv >"$out/inputs.sha256"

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
grep -q '^rustc 1\.98\.1 ' "$out/rustc.stdout"
grep -q '^cargo 1\.98\.1 ' "$out/cargo.stdout"
run format 0 cargo +1.98.1 fmt --check
run check 0 cargo +1.98.1 check --locked --offline --all-targets
run clippy 0 cargo +1.98.1 clippy --locked --offline --all-targets -- -D warnings
run tests 0 cargo +1.98.1 test --locked --offline
awk '/^test .* \.\.\. ok$/ {print $2}' "$out/tests.stdout" | sort >"$out/passed.txt"
cut -f3 eng/wp3-tests.tsv | sort >"$out/registered.txt"
diff -u eng/wp2-tests.txt "$out/registered.txt"
diff -u "$out/registered.txt" "$out/passed.txt"
awk '/^test result:/ && !/; 0 failed; 0 ignored; 0 measured; 0 filtered out;/ {exit 1}' "$out/tests.stdout"
run build 0 cargo +1.98.1 build --locked --offline --bin rust-assay
sha256sum "$binary" >"$out/binary.sha256"
run advisory 0 cargo +1.98.1 clippy --locked --offline --all-targets --no-deps \
    --message-format=json -- --force-warn clippy::cognitive_complexity
run review 0 "$binary" review-logic "$out/advisory.stdout"
jq -es 'length == 1 and (.[0] | .schema == "assay-file-review/1.0" and
    .authority == "advisory" and .outcome == "Pass" and .observedTargets == 44
    and .problems == [])' "$out/review.stdout" >/dev/null

for attempt in first second; do
    run "clean-$attempt" 0 "$binary" check examples/clean/src/domain --json
    run "violations-$attempt" 1 "$binary" check examples/violations/src/domain --json
    run "identity-json-$attempt" 1 "$binary" check examples/violations/src/domain --identity --json
    run "identity-sarif-$attempt" 1 "$binary" check examples/violations/src/domain --identity --sarif
done
run domain 0 "$binary" check src/check --json
jq -es 'length == 1 and (.[0] | .verdict == "Pass" and .scannedFiles == 4
    and .findings == [])' "$out/domain.stdout" >/dev/null
jq -es 'length == 1 and (.[0] | .schemaVersion == "rust-assay/v0.3"
    and .sourceIdentity.kind == "git" and .sourceIdentity.dirty == false
    and (.findings | length == 3))' "$out/identity-json-first.stdout" >/dev/null
jq -es 'length == 1 and (.[0] | .version == "2.1.0"
    and (.runs[0].results | length == 3))' "$out/identity-sarif-first.stdout" >/dev/null
jq -es 'length == 2 and
    ([.[0].findings[].observationId] ==
     [.[1].runs[0].results[].partialFingerprints.observationId])' \
    "$out/identity-json-first.stdout" "$out/identity-sarif-first.stdout" >/dev/null
if grep -Fq "$root" "$out/identity-json-first.stdout" "$out/identity-sarif-first.stdout"; then
    printf 'identity output leaked the absolute checkout root.\n' >&2
    exit 1
fi
run verification-domain 0 "$binary" check src/verification --json
jq -e '.verdict == "Pass" and .scannedFiles == 1' "$out/verification-domain.stdout" >/dev/null
run snapshot 0 "$binary" verify . --source-id
jq -Rn --slurpfile snapshot "$out/snapshot.stdout" '
    { schemaVersion:"rust-assay/tests/v1", producer:"cargo-libtest",
      package:"rust-assay", source:"src/check", timeoutMs:240000,
      sourceId:$snapshot[0].sourceId,
      required:[inputs | split("\t") | {kind:.[0],target:.[1],name:.[2]}] }' \
    eng/wp3-tests.tsv >"$out/policy.json"
run verify 0 "$binary" verify . --policy "$out/policy.json" --json
jq -es --slurpfile policy "$out/policy.json" '
    length == 1 and (.[0] | .schemaVersion == "rust-assay/verify/v1"
    and .policy == $policy[0] and .verdict == "Pass"
    and .before == .after and .before.sourceId == .policy.sourceId
    and .counts.required == 71 and .counts.passed == 71
    and [.tests[] | {kind,target,name}] == .policy.required
    and all(.tests[]; .status == "passed" and .executableSha256 != null)
    and .missingEvidence == [] and .toolFailures == [])' "$out/verify.stdout" >/dev/null
sha256sum -c "$out/binary.sha256"
sha256sum -c "$out/inputs.sha256"
git status --porcelain --untracked-files=no >"$out/final-status.txt"
test ! -s "$out/final-status.txt"
git rev-parse HEAD 'HEAD^{tree}' | cmp - "$out/source.txt"
(
    cd -- "$out"
    cmp clean-first.stdout clean-second.stdout
    cmp violations-first.stdout violations-second.stdout
    cmp identity-json-first.stdout identity-json-second.stdout
    cmp identity-sarif-first.stdout identity-sarif-second.stdout
    sha256sum -c - <<'HASHES'
a0f49b4b132351d3dff7fcc42ed5b0662bedaf788468d301238331fc98acf0cd  clean-first.stdout
efe7c5f6d57429ab4a2501da759961d8700aab93fcab400e8c930babcc07657a  violations-first.stdout
HASHES
    jq -es 'length == 2 and .[0].verdict == "Pass" and .[1].verdict == "Fail"
        and (.[1].findings | length == 3)' clean-first.stdout violations-first.stdout >/dev/null
    sha256sum ./* >manifest.sha256
    sha256sum -c manifest.sha256
)
