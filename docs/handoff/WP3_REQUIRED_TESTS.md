# WP3 required-test verification

Use a reviewed Linux package, Rust/Cargo 1.98.1, the existing lockfile and a
local dependency cache. Run from a trusted working directory. Build scripts,
test executables and the local toolchain run with the caller's permissions.

1. Run `rust-assay verify PACKAGE --source-id` to calculate the input digest.
   This command runs no test and produces no verdict.
2. Check the inputs and record the digest in an external UTF-8 policy. Keep
   the policy and redirected output outside the measured tree.
3. Run `rust-assay verify PACKAGE --policy POLICY.json --json`. Check the
   receipt against the reviewed source and policy. The command accepts no
   saved execution log or custom executable.

```json
{
  "schemaVersion": "rust-assay/tests/v1",
  "producer": "cargo-libtest",
  "package": "rust-assay",
  "source": "src/check",
  "sourceId": "sha256:<64 lowercase hex digits>",
  "timeoutMs": 120000,
  "required": [
    {"kind":"test","target":"receipt","name":"all_verdict_pairs_and_process_exits_are_explicit"}
  ]
}
```

A registration selects a library (`lib`), binary (`bin`) or integration test
(`test`) and its exact Cargo target and libtest name. Use 1–128 distinct
registrations and a shared 100–300000 ms execution budget. Each test runs
separately. Only the registered names count. A missing test, zero executions,
ignored test, input mismatch, timeout or cancellation leaves incomplete
evidence. An observed failure wins over incompleteness. Producer crashes,
contradictory output and invalid policy cannot supply trustworthy evidence.
The check command remains analysis-only.

The verification receipt reports the scoped syntax check, producer runs,
test dispositions, counts, input and policy digests, and the execution window.
It retains partial evidence. Exit codes follow the WP1 verdict contract.
Verification never derives authority from a v0.3 source or configuration ID.

## Execution and limits

- The package directory must own its Cargo workspace lock. The digest includes
  sorted raw file names, directory boundaries, executable bits, lengths and
  SHA-256 content hashes. Only top-level `.git` and `target` are outside the
  measurement. Ignored source files are included. Use at most 10,000 entries,
  64 directory levels, 64 MiB total input and a 128 KiB policy. Links and
  special files are unsupported. External path dependencies and sibling
  workspace members are outside this lane.
- The verifier compares actual inputs to the pin before running Cargo. It
  checks the policy and input tree again around the build and after tests.
  This detects persistent changes. A transient edit restored between checks
  can escape detection. The repository, Cargo configuration, local toolchain
  and build environment still require review.
- Cargo builds into a fresh private directory with `--locked --offline`.
  Version, completion, target, manifest, executable location and digest must
  agree. The supported subset uses the default test harness and simple ASCII
  names. The conservative manifest check rejects explicit harness keys and
  does not support Unicode or hex escape sequences in the manifest. It can
  also reject comments that resemble those settings.
- The verifier checks the stable terse test list, then uses exact, serial,
  pretty libtest output. A matching row, completion summary, filtered count
  and process exit must agree. Custom harnesses, benchmarks, doctests and
  cross-target execution are unsupported. These checks do not authenticate a
  hostile toolchain or provide a sandbox for arbitrary code.
- Linux supervision uses a process group, blocked interrupt and termination
  signals, a signal descriptor, a subreaper and procfs. SIGINT, SIGTERM and
  SIGHUP request cancellation. The verifier kills the active group and reaps
  adopted descendants, including children that changed session. Streams have
  separate 4 MiB limits. The deadline covers supervised commands. Cleanup and
  local file operations can extend wall time. SIGKILL and a failed output
  sink can prevent a complete receipt.
- `rust-assay/verify/v1` includes the policy, its raw SHA-256, input snapshots,
  case results and execution records. Test `listingRun` and `runIndex` refer
  to zero-based process records. Each records arguments, timestamps, captured
  stream sizes and hashes, an exit when available and a short stderr tail.
  Review paths and diagnostics before sharing a receipt. Run-specific JSON
  includes execution times and temporary paths.

## Replay

From a clean checkout run `eng/qualify-wp3.sh ../fresh-wp3-evidence`.
The combined gate compares the 71 registrations in `eng/wp3-tests.tsv` with
the names in `eng/wp2-tests.txt` and the Cargo test results. It measures the
current tree and runs the full set again through the verifier. This local replay generates a
policy for the candidate. It does not independently approve that candidate.
The original WP3 gate covered 49 registrations. The combined suite retains all
49 and adds thirteen identity regressions, five WP4 rule cases and four WP5 cases.
The WP2 and WP3 gates require 44 advisory targets.
