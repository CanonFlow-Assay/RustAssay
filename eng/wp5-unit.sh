#!/usr/bin/env bash
# Internal service entry point. The calling runner owns publication.
set -euo pipefail
out=$1
unit=$2
shift 2
IFS=: read -r hierarchy controllers relative </proc/self/cgroup
[[ $hierarchy == 0 && -z $controllers && $relative == */"$unit" ]]
group=/sys/fs/cgroup$relative
printf '%s\n' "$group" >"$out/group"
for name in memory.max memory.swap.max pids.max; do
    cat "$group/$name" >"$out/$name"
done
read -r mode mib tasks <"$out/requested"
if [[ $mode != observe ]]; then
    if [[ $(<"$out/memory.max") != "$((mib * 1048576))" || $(<"$out/memory.swap.max") != 0 ||
          $(<"$out/pids.max") != "$tasks" ]]; then
        printf 'Resource controller limits do not match the request.\n' >&2
        exit 125
    fi
fi
status=0
/usr/bin/time -f 'elapsed_s=%e user_s=%U system_s=%S max_rss_kib=%M' -o "$out/time" \
    -- "$@" >"$out/stdout.partial" 2>"$out/stderr" || status=$?
printf '%s\n' "$status" >"$out/exit"
# Read before running any more helper programs in this cgroup.
for name in memory.peak pids.peak memory.events pids.events cpu.stat cgroup.procs; do
    while IFS= read -r line; do
        printf '%s\n' "$line"
    done <"$group/$name" >"$out/$name"
done
if [[ $(<"$out/cgroup.procs") != "$$" ]]; then
    printf 'Producer left processes in %s\n' "$unit" >&2
    exit 125
fi
grep -Fxq 'max 0' "$out/pids.events"
grep -Fxq 'max 0' "$out/memory.events"
grep -Fxq 'oom_kill 0' "$out/memory.events"
