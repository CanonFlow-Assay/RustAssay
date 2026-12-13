# WP5 scale and process ownership

Kimi reviews the candidate. Arun decides whether to approve budgets and integrate the change.
The base is `c6d517412c5bfe2e862f412740a692ad12c2311f`.
The four new registrations cover detached producers, cancellation, the file limit and working directory loss.

## Replay on the qualification host

Use a clean checkout on Linux with an active systemd user manager.
The runner needs cgroup v2 with memory, swap and task controls.
Check for `memory.peak`, `pids.peak`, procfs, GNU time, Bash, Git, jq, mawk, prlimit, setsid and GNU coreutils.
Use Rust and Cargo 1.98.1 with the locked dependencies in the local cache.
Choose a new external directory for each gate.
Keep the checkout and its inputs stable throughout qualification.

```sh
eng/qualify-wp4.sh ../wp4
eng/qualify-wp2.sh ../wp2
eng/qualify-wp3.sh ../wp3
eng/qualify-wp5.sh ../wp5-observe
eng/qualify-wp5.sh ../wp5-trial 32 1112 100
```

The last command tests a proposal. It sets seconds, MiB and tasks per service.
Observation mode adds no trial limits to the measured commands.
Both modes run separate negative controls with deliberately small limits.
Check available space on the output and temporary filesystems before starting.
The gate removes each build tree before starting the next build.

## Measurements and proposed limits

Discovery used revision `22810120d271bb3690cd260dad10571ecbc25531`.
The evidence archive identifies the final trial separately.
Each cold build starts with an empty target directory.
Each warm build reuses the preceding build at the same job count.
The gate leaves the host page cache intact.

| Discovery workload | Elapsed seconds | Peak MiB | Peak tasks |
| --- | ---: | ---: | ---: |
| One job, cold | 15.94 | 455.61 | 29 |
| One job, warm | 0.02 | 13.36 | 11 |
| Four jobs, cold | 5.26 | 555.69 | 50 |
| Four jobs, warm | 0.02 | 14.33 | 11 |
| 10,000 small Rust functions, one per file | 0.40–0.43 | 5.30 | 4 |
| 16 files of 4 MiB each | 3.74–3.80 | 70.32 | 4 |

The scan rows cover two sequential invocations and two concurrent invocations per corpus.
Each invocation starts a separate process.
Whitespace fills the byte corpus. It tests input volume with little syntax.
The wide corpus tests traversal and parsing.
The gate compares all four receipts per corpus byte for byte.
One extra file or one extra byte yields Inconclusive with exit 2.

The trial doubles each observed maximum and rounds up to the next whole unit.
This margin is a proposal for this host and these jobs.
The sample cannot establish a latency percentile or a production guarantee.
The proposal excludes full test verification, other machines and more complex syntax trees.

## Inspect a run

Check `source.txt`, `inputs.sha256`, `tools.sha256`, `host`, `scanner.sha256` and `corpus.sha256`.
Each workload directory records its command, arguments, working directory and service launch.
Read `time` for elapsed seconds and maximum resident set size in KiB.
Read `memory.peak` for the service memory charge in bytes, including charged cache pages.
The manager summary can show a smaller value. Use the direct kernel counter.
Read `pids.peak` for concurrent tasks, including threads and measurement helpers.
The peak counters cover the service through sampling after the command returns.
Check `memory.events`, `pids.events`, `manager.log`, `exit` and `cleanup` separately.
Verify the gate archive from its output directory with `sha256sum -c manifest.sha256`.

## Bound a single command

Supply a trusted local program. Keep secrets out of arguments and output.
For example, run the following command after the retained gates build the scanner.

```sh
eng/wp5-run.sh ../one 32 1112 100 -- target/debug/rust-assay check examples/clean/src/domain --json
```

The runner verifies the requested memory and task limits before execution.
It disables swap for a bounded service.
The service manager applies the runtime limit and stops the entire control group.
The runner publishes `stdout` after service success and cleanup.
Read the program exit separately. A complete receipt can report Fail or Inconclusive.
Treat runner exit 125 or absent output as incomplete execution.
Never accept `stdout.partial` as a completed receipt.
Launch or filesystem errors can prevent any receipt.

The controls cover task denial, refused allocation, timeout, a surviving child and explicit termination.
The memory test uses an 8 MiB address space limit inside a 64 MiB service.
It requires an allocator error, empty output and zero kernel memory kills.
The service memory ceiling remains active for the measured workloads.
The last two controls use detached processes and plausible success output.
The runner checks for an empty or removed control group.
The Linux CLI also supervises individual producers with process groups and a subreaper.
It handles interrupt, termination and hangup signals during supervision.
An interrupted verifier retains earlier observations and unexecuted registrations.
A forced kill can prevent publication. Observation mode has no added runtime deadline.
These controls assume trusted local inputs and a working user service manager.
They do not isolate hostile workloads or cover processes that migrate to other control groups.
