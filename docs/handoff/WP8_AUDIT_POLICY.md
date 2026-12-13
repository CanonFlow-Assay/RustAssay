# WP8 draft audit policy

**For review only. Current release security is Inconclusive.**
The [input inventory](WP8_INPUT_INVENTORY.md) identifies the exact bytes.
This proposal has no execution or release authority.

## Decision required

Kimi reviews the pins, provenance limits, freshness windows, proposed graph
and decision rules. Record the disposition against the exact candidate
and evidence digest. Arun controls authorization for remediation and any
future retrieval. Keep Cargo files unchanged until the checkpoint clears.
Before approval, do not install or execute the producer. Keep advisory records out of all scans.

The following steps describe later work under separate authority.
Use no network access during that work. Apply this policy to RustAssay
0.1.0 on the trusted Linux x86-64 host with Rust and Cargo 1.98.1.

## Time and trust limits

1. Check the outer bundle digest and every manifest entry first.
   Match the exact base, source manifest, lock, graph, index set, release,
   executable and database pins in the inventory. Stop on any mismatch.
2. Require collection age below 24 hours and database commit age below
   72 hours at both scan start and completion. Reject future timestamps.
   Measure collection age from the first request with a trusted UTC clock.
3. For this capture the earlier cutoff is **13 December 2026 at
   17:40:52 UTC**. Treat that instant as expired. Retain old records.
   A refresh requires a new authorization.
4. Require explicit review of the unsigned database commit, the
   provider-reported tag verification and the release asset digest.
   Preserve the absence of independent binary signing evidence.

These proposed windows limit the age of the observed registry state and
allow time for independent review. Providers can still publish updates
during either window.

## Candidate and lock coverage

- Use a new, isolated Cargo home and the pinned input files.
  Preserve the registry source identity. Reject unexpected source mappings,
  credentials, overrides or an unreviewed configuration.
- Limit the correction to the three Serde lock changes. Compare the full
  result with `graph.json`, including targets, optional edges and features.
  Stop for review if the result differs. Retain the original yanked graph.
- Require locked offline metadata from the corrected source and each
  independently extracted candidate package. Check the lock bytes against
  the corrected source before any install or scan.
- Cover all 25 packages, including the workspace root. Check all 24
  registry versions and digests against the captured index. Reject any
  yanked version. Include transitive, build and procedural macro packages.
  Apply no target or severity filter. Record the root's local provenance and
  any limits on advisory coverage for packages outside the registry.
- Record each input path and hash separately. A missing lock must stop
  the operation before the audit command can generate a replacement.
  Never invoke automated fixes.

## WP8-EXEC-01 — mandatory containment

Apply this boundary to every producer invocation, including version,
help, control and candidate runs. The tag check does not authenticate
the binary independently. The database commit lacks a signature.

### Files, identity and credentials

1. A trusted supervisor creates a fresh, private directory outside all
   projects and worktrees for each run. Call its absolute path `R`.
   Require mode 0700, umask 0077 and a non-root user. Reject links,
   substituted inputs, existing outputs and Cargo configuration in ancestors.
2. After approval, stage the pinned member at `R/bin/cargo-audit` for
   this run only. Verify its hash before execution. Never install it on
   a shared path or through Cargo. Invoke it by absolute path without a shell.
3. Set the working directory to empty `R/work`. Create distinct empty
   directories for `HOME=R/home`, `CARGO_HOME=R/cargo` and `TMPDIR=R/tmp`.
   Construct a new environment containing only those entries and the values below.
   Substitute absolute paths for `R` throughout this policy.

   ```text
   CARGO_NET_OFFLINE=true
   LC_ALL=C
   TZ=UTC
   RAYON_NUM_THREADS=2
   MALLOC_ARENA_MAX=2
   ```

4. Pass no PATH, proxy, token, agent, credential, loader override or ambient
   Git, Cargo or audit settings. Close inherited descriptors.
   Supply null stdin and two separate output pipes. Grant no terminal,
   socket, activation descriptor or credential directory.
5. Run a trusted launcher with no effective or ambient capabilities and
   `NoNewPrivileges=yes`. Before spawning threads or executing the producer,
   enforce Landlock on the calling thread and all descendants.
   Require Linux Landlock ABI 5 or later. Handle all filesystem rights
   through device control, including truncate and cross-directory rename.
6. Deny access by default. Allow read and execute only for the pinned
   producer and the enumerated, hashed runtime loader and libraries.
   Allow read and traversal for the verified database, one explicit lock,
   empty directories and any separately pinned local index records.
   Reject directory-wide library, home, checkout and host cache grants.
   Never grant filesystem writes to the producer.
7. The supervisor alone writes under `R/evidence`. Keep logs, commands
   and decisions outside the producer's access. Hash the database tree,
   executable and lock before and after each run. Reject any change.
   Landlock restricts access but cannot hide all file metadata.

### Network and service limits

Use a unique transient systemd user service and cgroup v2 per invocation.
Require the following effective settings on Linux x86-64.
The syscall filter applies before the producer starts and persists across
fork and exec. It denies socket operations across address families.

```ini
NoNewPrivileges=yes
RestrictNamespaces=yes
SystemCallArchitectures=native
SystemCallErrorNumber=EPERM
SystemCallFilter=~@network-io @mount @raw-io @privileged @debug @keyring io_uring_setup io_uring_enter io_uring_register pidfd_getfd bpf open_by_handle_at
RuntimeMaxSec=32s
MemoryMax=1112M
MemorySwapMax=0
LimitAS=1073741824
TasksMax=100
LimitCORE=0
OOMPolicy=kill
KillMode=control-group
SendSIGKILL=yes
TimeoutStopSec=2s
```

- Verify the unit settings, native syscall group expansion, seccomp state,
  Landlock enforcement, environment allowlist, descriptor table and resource
  limits in the actual launch context. Record only allowed environment values.
  Require 1,166,016,512 bytes of cgroup memory, zero swap and 100 tasks
  including helpers. Set both address-space limits to 1 GiB per process.
- Before each launch, require a successful allowed read. Test denial of
  an unlisted file read, a write to a protected canary and file creation. Require denied
  socket creation for IPv4, IPv6 and Unix sockets without making connections.
  Stop if any guard fails. Never fall back to offline flags alone.
- Start a monotonic 32-second deadline before service launch. Drain the two
  pipes concurrently into private temporary files. Cap stdout and stderr
  separately at 4,194,304 bytes each. On the first excess byte, stop the
  service. Preserve the bounded prefix and flag truncation. Never parse it.
- A trusted external supervisor tracks the unit and the complete cgroup.
  Record producer status separately from launcher and manager exits.
  Capture peaks, memory and task events, signals, limits and cleanup.
  Check for residual tasks at producer exit, including detached descendants.
- On every exit path, including cancellation and signal handling, stop any
  remaining tasks in the entire unit. Allow at most two seconds for termination.
  Force-kill any survivors in that cgroup. Reap children and confirm an empty
  or removed cgroup and no running unit. Retain cleanup evidence.
- Any containment failure, limit breach, timeout, survivor at producer exit,
  incomplete cleanup or absent runtime enforcement proof is **ToolFailure**.
  Retain partial evidence and block candidate scans. Accept complete output
  only after stream closure, counter checks and cleanup.

## WP8-EXEC-02 — producer controls before candidate scans

These expectations await independent review and execution. Never infer
the actual exit contract from this document. Wait for approval and
authorization before running controls.

### Command contract

Use the same verified producer, database, service limits and policy
for controls and candidate scans. Pin the exact executable SHA-256
`bff43720181d3927b7907cdb4f32026dd1d1f032b802278cab102f382d4d8ddc`
and database tree `22fb5a73f93b3f0b7e6ea791c85f387345261883`.
The [inventory](WP8_INPUT_INVENTORY.md) supplies the other pins.
Expand `R` to the run directory before recording each argument vector.

```json
[
  ["R/bin/cargo-audit", "audit", "--version"],
  ["R/bin/cargo-audit", "audit", "--help"],
  ["R/bin/cargo-audit", "audit", "--no-fetch", "--db", "R/inputs/db", "--file", "R/inputs/subject.lock", "--json", "--deny", "warnings"]
]
```

First require exit 0 from version and help. Expect version 0.23.0 and
help covering all scan options. Confirm offline database layout and
index behavior. Never invoke Cargo to discover a lock. Prohibit automatic refresh,
stale overrides, suppressions and fixes.

Use the third vector for every scan. Stage only one read-only copy
at `R/inputs/subject.lock`. Record its original path. Verify byte equality.
Keep the source manifest, other locks and the repository outside the
producer's access. The independent index check remains mandatory.

### Fixed control inputs

The following text specifies future scanner fixtures only. Create the
two single-package locks in separate control directories after approval.
Use UTF-8, LF line endings, the blank line shown and one final newline.
Replace both placeholders literally. Each completed input has 201 bytes.

```text
version = 3

[[package]]
name = "regex"
version = "<version>"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "<checksum>"
```

| Case | Version | Registry checksum |
| --- | --- | --- |
| Known advisory | 1.5.4 | `d07a8629359eb56f1e2fb1652bb04212c072a87ba68546a04065d525673ac461` |
| Clean counterpart | 1.5.5 | `1a11647b6b25ff05a515cb92c365cec08801e83423a235b51e231e1808747286` |

The positive input SHA-256 is
`6c47fa925664c15cad2daf87813923dcd1b99c8ae6fc66b30eea837057553191`.
The negative input SHA-256 is
`66be31f8ccc10197bda39ff96ef31cee729112e8b8a328f16e5b77c6d47370af`.
The local regex changelog identifies the 1.5.5 fix for
`GHSA-m5pq-gvj9-9vr8`. Expect `RUSTSEC-2022-0013` on 1.5.4.
Confirm that expectation only during authorized controls. The fixtures
exercise matching for one package. They establish no application coverage.
Do not fetch, build or execute either regex version.

### Required JSON and exit agreement

Require exactly one UTF-8 JSON object on stdout for exits 0 and 1.
Reject duplicate keys, trailing data, nonstandard numbers and wrong types.
Preserve both streams unchanged. Never derive a verdict from stderr text alone.

| Field | Required interpretation |
| --- | --- |
| `lockfile.dependency-count` | Integer. Require 1 for each one-package control. Reconcile every candidate count with the exact lock. |
| `vulnerabilities.found` | Boolean. True exactly when count exceeds zero. |
| `vulnerabilities.count` | Nonnegative integer equal to the length of `vulnerabilities.list`. |
| `vulnerabilities.list` | Array of objects. Match each `advisory.id`, `advisory.package`, `package.name` and `package.version` to the input and expected observation. |
| `warnings` | Object of category arrays. Require every category empty for both detection controls. Preserve all warnings on candidate scans. |

Record all additional fields and reconcile reported settings, database
identity, sources and checksums with the independent pins where present.
Reject unexpected filtering, ignored IDs and contradictory metadata.
Use the verified tree and full inventory even if the scanner omits provenance.
A count alone cannot establish graph coverage.
For valid controls, allow progress diagnostics on stderr only. Reject any
configuration, network, data, parsing or coverage error on either stream.

| Control | Expected producer behavior | Required decision |
| --- | --- | --- |
| Known advisory | Exit 1. Valid report, found true, count 1. Only `RUSTSEC-2022-0013` for `regex 1.5.4`. | Fail on the specimen. Detection control passes. |
| Clean counterpart | Exit 0. Valid report, found false, count 0, empty list and no warnings. | Pass on the specimen. Negative control passes. |
| Missing lock | Omit the path. Preflight stops before launch. No producer exit or report. Verify no file appeared. | Inconclusive for missing input. The guard must reject it. |
| Malformed lock | Use only the bytes `version = [` followed by LF. Expect exit 2, a parse diagnostic on stderr and no valid report. | ToolFailure on the specimen. A clean interpretation fails the control. |
| Missing report | Replay the clean result with stdout absent, then empty. Keep exit 0. | ToolFailure in both decoder checks. |
| Malformed report | Replay the clean result with only `{` on stdout. Keep exit 0. | ToolFailure from the decoder. |
| Contradiction | Pair the positive JSON with exit 0, then the clean JSON with exit 1. Also change the clean count to 1 alone. | ToolFailure for each mismatch. |

Only the deliberate malformed-lock test may send invalid bytes to the
producer. All real inputs require a validated regular file and reviewed digest.
Run report mutations on copies after capturing the authentic controls.
Do not overwrite the originals or launch another scan for decoder checks.

### Admission and evidence

For each case, record expected and actual arguments, exits, report fields
and verdicts. Include executable, policy and input digests and UTC times.
Retain raw stdout and stderr with byte counts and hashes. Document cleanup.
Mark absent streams explicitly. Record no launch and a null exit for the missing lock.
Keep a separate control result and candidate verdict.

Any unexpected control result, schema, warning or exit blocks all candidate
scans. Classify the mismatch as ToolFailure. Return the evidence for review.
Any expectation change needs independent approval.
Repeat the controls if any producer, data, policy or containment pin changes.

After every control passes, run separate source and packaged lock scans.
Exit 0 requires a clean, complete report. Exit 1 requires a confirmed
vulnerability or a warning promoted by the denial policy. Exit 2 denotes
producer error. Reject any other exit, signal or disagreement as ToolFailure.
Reconcile each package, advisory, dependency path, severity and warning.
Preserve candidate results apart from control observations.

## Interpret candidate results

| Priority | Verdict | Decision rule |
| --- | --- | --- |
| 1 | ToolFailure | Launch, integrity, decoding or execution failure. Include invalid reports and contradictory evidence. |
| 2 | Fail | Confirmed policy violation. Block every affected vulnerability, yank and reported warning, including unsound, unmaintained and notice records. |
| 3 | Inconclusive | Missing approval, stale inputs, incomplete package coverage, unexecuted scans or unsupported evidence. |
| 4 | Pass | All required scans complete with consistent evidence, no policy violation, no missing coverage and matched locks. |

Retain all weaker observations. Keep findings on expired evidence as
historical observations. Do not treat stale results as a current decision.
This draft allows no exceptions. Any future exception needs explicit owner review,
scope, rationale and expiry.

## Evidence for the later decision

Record the source commit, tree, toolchain and package archive digests.
Include each lock and graph digest, index identity, database revision,
policy digest, scanner identity and UTC times. Preserve exact arguments,
environment controls, coverage, raw streams, exits and failure reasons.
Reconcile results across the source and both package roots.

Require independent review of the new qualification evidence.
Repeat all affected compiler, lint, test, registration, deterministic
output, scale, cleanup, package, consumer and rollback gates.
Retain the [WP7 boundaries](WP7_PRODUCTION_ASSESSMENT.md).
A security Pass covers only the reviewed inputs and policy.
Arun decides integration, production use and publication separately.
