#!/usr/bin/env bash
# Linux systemd user session, unified cgroups with memory and pids peak counters.
set -euo pipefail
export LC_ALL=C RUSTUP_TOOLCHAIN=1.98.1 CARGO_NET_OFFLINE=true
if [[ $# != 1 && $# != 4 || -z $1 ]]; then
    printf 'usage: %s FRESH_OUTPUT_DIRECTORY [SECONDS MIB TASKS]\n' "$0" >&2
    exit 64
fi
root=$(git rev-parse --show-toplevel)
cd -- "$root"
status=$(git status --porcelain)
if [[ -n $status ]]; then
    printf 'WP5 requires a clean checkout.\n' >&2
    exit 2
fi
mkdir -- "$1"
out=$(realpath -- "$1")
shift
limits=(observe)
if (($#)); then limits=("$@"); fi
git rev-parse HEAD 'HEAD^{tree}' >"$out/source.txt"
sha256sum Cargo.toml Cargo.lock rust-toolchain.toml eng/*wp5*.sh >"$out/inputs.sha256"
rustc +1.98.1 -vV >"$out/rustc"
cargo +1.98.1 -vV >"$out/cargo"
grep -q '^rustc 1\.98\.1 ' "$out/rustc"
grep -q '^cargo 1\.98\.1 ' "$out/cargo"
{
    uname -srm
    grep -m1 'model name' /proc/cpuinfo
    grep '^MemTotal:' /proc/meminfo
    nproc
    systemd-run --version
    /usr/bin/time --version
    git --version
    bash --version
} >"$out/host"
sha256sum "$(rustup which rustc)" "$(rustup which cargo)" "$(command -v systemd-run)" \
    "$(command -v systemctl)" /usr/bin/time /usr/bin/prlimit /usr/bin/mawk /bin/bash "$(command -v git)" >"$out/tools.sha256"
work=$(mktemp -d /tmp/rustassay-wp5.XXXXXXXX)
jobs_started=()
cleanup() {
    local code=$? pid
    trap - EXIT
    trap '' HUP INT TERM
    for pid in "${jobs_started[@]}"; do
        kill -TERM "$pid" 2>/dev/null || :
        wait "$pid" 2>/dev/null || :
    done
    rm -rf -- "$work" || exit 1
    exit "$code"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
launch() {
    local label=$1
    shift
    df -B1 --output=target,avail "$work" "$out" >"$out/$label.disk"
    eng/wp5-run.sh "$out/$label" "${limits[@]}" -- "$@" &
    jobs_started+=("$!")
}
finish() {
    local expected=$1 actual=0
    wait "${jobs_started[0]}" || actual=$?
    jobs_started=("${jobs_started[@]:1}")
    if ((actual != expected)); then
        printf 'Expected exit %d, got %d. Inspect %s.\n' "$expected" "$actual" "$out" >&2
        exit 1
    fi
}
# Reuse the path, discard the previous target. No host cache flush.
binary="$work/rust-assay"
for jobs in 1 4; do
    for state in cold warm; do
        label="build-$jobs-$state"
        launch "$label" cargo +1.98.1 build --bin rust-assay --locked --offline \
            --target-dir "$work/target" -j "$jobs"
        finish 0
        sha256sum "$work/target/debug/rust-assay" >"$out/$label.binary"
        cmp "$out/build-1-cold.binary" "$out/$label.binary"
    done
    du -s -B1 "$work/target" >>"$out/build-space"
    mv -- "$work/target/debug/rust-assay" "$binary"
    rm -rf -- "$work/target"
done
sha256sum "$binary" >"$out/scanner.sha256"
wide=$work/wide
large=$work/large
mkdir -- "$wide" "$large"
for ((i=0;i<10000;i++)); do
    printf 'fn item_%d(n: u64) -> u64 { n.saturating_add(%d) }\n' "$i" "$i" >"$wide/$i.rs"
done
head -c 4194304 /dev/zero | tr '\000' ' ' >"$large/0.rs"
for ((i=1;i<16;i++)); do cp -- "$large/0.rs" "$large/$i.rs"; done
(
    cd -- "$work"
    find wide large -type f -print0 | sort -z | xargs -0 sha256sum >"$out/corpus.sha256"
)
for scope in wide large; do
    count=10000
    if [[ $scope == large ]]; then count=16; fi
    for state in first repeat; do
        launch "$scope-$state" "$binary" check "$work/$scope" --identity --json
        finish 0
    done
    for i in 1 2; do
        launch "$scope-concurrent-$i" "$binary" check "$work/$scope" --identity --json
    done
    finish 0
    finish 0
    jq -e --argjson count "$count" '.verdict=="Pass" and .scannedFiles==$count
        and .sourceIdentity.kind=="unversioned" and .sourceIdentity.contentSha256!=null' \
        "$out/$scope-first/stdout" >/dev/null
    for run in repeat concurrent-1 concurrent-2; do
        cmp "$out/$scope-first/stdout" "$out/$scope-$run/stdout"
    done
done
for scope in wide large; do
    printf ' ' >"$work/$scope/z.rs"
    launch "$scope-over" "$binary" check "$work/$scope" --identity --json
    finish 2
    jq -e '.verdict=="Inconclusive" and (.missingEvidence|length)>0
        and .sourceIdentity.contentSha256==null' "$out/$scope-over/stdout" >/dev/null
    rm -- "$work/$scope/z.rs"
done
grep -Fq '10000' "$out/wide-over/stderr"
grep -Fq 'aggregate source limit of 67108864 bytes' "$out/large-over/stderr"
(cd -- "$work" && sha256sum --quiet -c "$out/corpus.sha256")
eng/wp5-controls.sh "$out/controls" "$binary"
sha256sum --quiet -c "$out/scanner.sha256" "$out/inputs.sha256" "$out/tools.sha256"
git rev-parse HEAD 'HEAD^{tree}' | cmp - "$out/source.txt"
git status --porcelain --untracked-files=no >"$out/final-status.txt"
test ! -s "$out/final-status.txt"
(
    cd -- "$out"
    manifest=$(find . -type f -print0 | sort -z | xargs -0 sha256sum)
    printf '%s\n' "$manifest" >manifest.sha256
    sha256sum --quiet -c manifest.sha256
)
