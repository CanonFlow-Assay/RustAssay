#!/usr/bin/env bash
# Run one trusted local command in a fresh systemd user service.
set -euo pipefail
export LC_ALL=C
usage() {
    printf 'usage: %s NEW_OUTPUT (observe | SECONDS MIB TASKS) -- PROGRAM [ARGS...]\n' "$0" >&2
    exit 64
}
[[ $# -ge 4 && -n $1 ]] || usage
destination=$1
shift
properties=()
limits=observe
if [[ $1 == observe ]]; then
    shift
else
    [[ $# -ge 5 ]] || usage
    for value in "$1" "$2" "$3"; do
        [[ $value =~ ^[1-9][0-9]{0,8}$ ]] || usage
    done
    limits="$1 $2 $3"
    properties=(-p "RuntimeMaxSec=$1" -p "MemoryMax=$2M" -p MemorySwapMax=0 -p "TasksMax=$3")
    shift 3
fi
[[ $1 == -- && -n $2 ]] || usage
shift
cwd=$(pwd -P)
worker=$(realpath -- "$(dirname -- "$0")/wp5-unit.sh")
mkdir -- "$destination"
out=$(realpath -- "$destination")
printf '%s\n' "$limits" >"$out/requested"
read -r uuid </proc/sys/kernel/random/uuid
unit="rustassay-$uuid.service"
printf '%s\n' "$unit" >"$out/unit"
printf '%s\n' "$cwd" >"$out/cwd"
printf '%s\0' "$@" >"$out/argv"
printf '%q ' "$@" >"$out/command"
runner=(systemd-run --user --wait --pipe --collect --unit="$unit" --service-type=exec
    --working-directory="$cwd" --expand-environment=no --setenv=PATH
    --setenv=LC_ALL=C --setenv=RUSTUP_TOOLCHAIN=1.98.1 --setenv=CARGO_NET_OFFLINE=true
    -p KillMode=control-group -p TimeoutStopSec=2s -p OOMPolicy=kill
    -p MemoryAccounting=yes -p TasksAccounting=yes)
runner+=("${properties[@]}" /bin/bash "$worker" "$out" "$unit" "$@")
printf '%q ' "${runner[@]}" >"$out/launch"
cancelled=0
trap 'cancelled=1' INT HUP TERM
# Keep the manager client alive on a terminal-wide cancellation.
(trap '' INT HUP TERM; exec "${runner[@]}") </dev/null >"$out/manager.log" 2>&1 &
client=$!
status=0
if ((!cancelled)); then wait "$client" || status=$?; fi
if ((cancelled)); then
    # The signal can precede StartTransientUnit. Wait for the client or
    # stop the uniquely named unit as soon as the manager recognizes it.
    while kill -0 "$client" 2>/dev/null; do
        if systemctl --user stop "$unit" 2>>"$out/stop.log"; then break; fi
        sleep 0.02
    done
    wait "$client" 2>/dev/null || :
    printf 'cancelled\n' >"$out/interrupted"
    status=125
fi
if [[ -s $out/group ]]; then
    read -r group <"$out/group"
    if [[ -e $group/cgroup.events ]] && ! grep -Fxq 'populated 0' "$group/cgroup.events"; then
        printf 'Cleanup incomplete for %s\n' "$unit" >&2
        exit 125
    fi
    printf 'empty or removed\n' >"$out/cleanup"
fi
printf '%s\n' "$status" >"$out/manager.exit"
if ((status != 0)) || [[ ! -s $out/exit || ! -s $out/cleanup ]] || ! grep -Fxq 'Finished with result: success' "$out/manager.log"; then
    printf 'Incomplete execution. Inspect %s/manager.log and the cgroup counters.\n' "$out" >&2
    exit 125
fi
read -r code <"$out/exit"
# Commit the outcome before publishing with one atomic rename.
trap '' INT HUP TERM
if ((cancelled || code >= 128)); then exit 125; fi
mv -- "$out/stdout.partial" "$out/stdout"
exit "$code"
