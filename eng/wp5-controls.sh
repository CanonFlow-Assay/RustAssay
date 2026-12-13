#!/usr/bin/env bash
# Negative controls only. These deliberately tiny limits are not proposals.
set -euo pipefail
if [[ $# != 2 || -z $1 || ! -x $2 ]]; then
    printf 'usage: %s NEW_OUTPUT RUST_ASSAY\n' "$0" >&2
    exit 64
fi
mkdir -- "$1"
out=$(realpath -- "$1")
binary=$(realpath -- "$2")
runner=$(realpath -- "$(dirname -- "$0")/wp5-run.sh")
check_stop() {
    local directory=$1 status=$2
    printf '%s\n' "$status" >"$directory/runner.exit"
    [[ $status == 125 && ! -e $directory/stdout && -s $directory/cleanup ]]
}
reject() {
    local directory=$out/$1 status=0
    shift
    "$runner" "$directory" "$@" 2>"$directory.log" || status=$?
    check_stop "$directory" "$status"
}
reject tasks 10 64 3 -- "$binary" check examples/clean/src/domain --identity --json
grep -Eq '^max [1-9][0-9]*$' "$out/tasks/pids.events"
jq -e '.verdict=="ToolFailure" and (.toolFailures|length)>0' "$out/tasks/stdout.partial" >/dev/null
# Make the allocator report ENOMEM below the service ceiling. Triggering
# a cgroup OOM kill here also raises a desktop application-stopped alert.
status=0
"$runner" "$out/memory" 10 64 32 -- /usr/bin/prlimit --as=8388608 -- /usr/bin/mawk \
    'BEGIN {s="x"; for(i=0;i<24;i++) s=s s; print length(s)}' 2>"$out/memory.log" || status=$?
printf '%s\n' "$status" >"$out/memory/runner.exit"
[[ $status == 2 && -s $out/memory/cleanup && ! -s $out/memory/stdout ]]
grep -Fq 'out of memory' "$out/memory/stderr"
grep -Fxq 'oom 0' "$out/memory/memory.events"
grep -Fxq 'oom_kill 0' "$out/memory/memory.events"
reject deadline 1 64 32 -- /bin/sleep 30
grep -Fxq 'Finished with result: timeout' "$out/deadline/manager.log"
# A process can leave its session and close the output streams before
# its parent exits. A plausible stdout alone cannot authorize a result.
cat >"$out/producer.sh" <<'STUB'
/usr/bin/setsid /bin/sh "$1" "$2" </dev/null >/dev/null 2>&1 &
echo Pass
while [ ! -s "$2" ]; do /bin/sleep 0.01; done
if [ "$3" = hold ]; then wait; fi
STUB
cat >"$out/detached.sh" <<'STUB'
echo "$$" >"$1"
exec /bin/sleep 30
STUB
producer=(/bin/sh "$out/producer.sh" "$out/detached.sh")
reject survivor 10 64 32 -- "${producer[@]}" "$out/survivor.pid" exit
grep -Fq 'Producer left processes' "$out/survivor/manager.log"
read -r pid <"$out/survivor.pid"
[[ ! -e /proc/$pid ]]
"$runner" "$out/cancel" 10 64 32 -- "${producer[@]}" "$out/cancel.pid" hold 2>"$out/cancel.log" &
client=$!
for ((poll=0;poll<500;poll++)); do
    if [[ -s $out/cancel.pid ]]; then break; fi
    sleep 0.01
done
kill -TERM "$client"
code=0
wait "$client" || code=$?
check_stop "$out/cancel" "$code"
read -r pid <"$out/cancel.pid"
[[ $pid =~ ^[1-9][0-9]*$ && ! -e /proc/$pid && -s $out/cancel/interrupted ]]
grep -Fxq Pass "$out/cancel/stdout.partial"
