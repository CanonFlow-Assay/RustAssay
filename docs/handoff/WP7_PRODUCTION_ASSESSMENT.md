# RustAssay production-readiness assessment

**13 December 2026 · WP0–WP8 merged · Scoped RustSec Pass.**
The final lock has zero yanked packages and zero known vulnerability matches, down from three each.
The result covers the reviewed graph and pinned offline database only.
At `2026-12-13T17:40:52Z` it becomes historical evidence.
Arun must separately authorize a refresh or any later claim of current security.
Production admission, crates.io publication and a GitHub release remain separate decisions for Arun.
None has approval.

[WP0–WP8 Gantt and evidence index](WP7_GANTT.md) ·
[Handoff](RUSTASSAY_PRODUCTION_HANDOFF.md) ·
[Held-out results](WP7_HELD_OUT.md)

## Integrated candidate and evidence

Arun merged [PR #10](http://localhost:3000/arun/RustAssay/pulls/10) with the exact tree Kimi reviewed.
The first parent is the WP7 merge. The second is the tested WP8 head.
The receipts cover that head. This documentation change creates a different tree.

| Identity | Value |
| --- | --- |
| WP8 merge | `80e60eb68f4acfbed48a5c44f9e0e3a194585782` |
| WP7 merge | `a0ab4d90e1ea5e55f3f732d6ca0d99c5cba18092` |
| WP8 head | `167c03fb75b26b9626d12363af4cad29ea26b284` |
| Shared Git tree | `4c5bb28decf5b76fb49bbd623644c04687b8050f` |
| Source and both packaged locks, SHA-256 | `e15dd9e780b33e9a87d19a5458193fd4297b4d838b4bb2352c90b5973fceaa9f` |

Codex submitted [#367](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-367)
before PR #10 opened. Kimi approved that head in [#368](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-368).
That approval resolves the pending review in the author receipt.
The two local archives in `/home/arun/Developer/temp/` have these verified identities.

| Evidence archive | Payloads | SHA-256 |
| --- | ---: | --- |
| `RustAssay-WP8-167c03f-offline-366.zip` | 1,721 | `b258939ebf67f290ad31a0ae8731f98c4bd6f54843ca509815681d90bd60c0bc` |
| `RustAssay-WP8-167c03f-Kimi-review.zip` | 22 | `c2c014f557feb1e86c1c5803cec14e5b14e2388ed422d2b1040c61f3c7c93096` |

## What the security decision covers

| Stage | Evidence and decision |
| --- | --- |
| [WP7 baseline](WP7_RELEASE_SECURITY.md) | **Inconclusive**. The index showed three yanked Serde pins. WP7 lacked a reviewed scan. The WP6 shared-tool check remains Inconclusive in its original scope. |
| [First WP8 correction](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-363) | **Fail**. Updating `serde`, `serde_core` and `serde_derive` from 1.0.229 to 1.0.230 cleared all three yanks. The scans found three advisories on direct dependency `serde_json` 1.0.154. |
| [Correction authorized in #366](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-366) | **Pass** for the final scans. Only the `serde_json` version and checksum changed after `110b8cf`. Version 1.0.157 cleared all three matches. The Serde trio stayed at 1.0.230. |

The former matches were RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.
The records supply no CVSS scores. Application reachability remains untested.
All three locked offline resolutions matched 25 nodes and 36 edges, including features, aliases, kinds and targets.
All 24 registry archives matched the pinned index checksums. The local root lacks separate registry advisory coverage.

The source and two independently extracted package locks each gave exit 0, zero vulnerabilities and zero warnings.
The last packaged scan finished at `2026-12-13T04:36:08Z`.
Kimi independently replayed the source scan at `2026-12-13T04:47:25Z`.
All four reports matched byte for byte. The scanner applied no target filter, severity threshold or ignored advisory.
The known-advisory, clean, missing and malformed inputs produced the expected outcomes.
The nine decoder rejections and six containment cases also matched expectations.

| Offline evidence | Identity |
| --- | --- |
| Report SHA-256 | `f7b50c9c2ddaeea70250d3aadd76824c3697eadea34d505bf6601bc5c487e8e1` |
| cargo-audit 0.23.0 executable SHA-256 | `bff43720181d3927b7907cdb4f32026dd1d1f032b802278cab102f382d4d8ddc` |
| [Audit policy](WP8_AUDIT_POLICY.md) SHA-256 | `c3d4ce53749f752a276f9e56dc51ff6d0e8b1efd77c68b94643a99758ad19d7f` |
| RustSec commit | `9af89d8dc6de67777f9d58b78106c8add835ea2b` |
| RustSec tree | `22fb5a73f93b3f0b7e6ea791c85f387345261883` |

The scanner listed 1,641 advisories. Its `last-commit` and `last-updated` fields were null.
Separate checks reproduced the database tree from 1,660 files before and after each launch.
The RustSec commit lacks a signature. The binary lacks independent signature evidence.
Hashes establish byte identity. They cannot establish publisher authenticity or application safety.

The [input inventory](WP8_INPUT_INVENTORY.md) records the original capture.
The later crate retrieval did not reset the clock.
Each scan and Kimi's replay met both limits at start and completion.
Those limits are under 24 hours from collection and under 72 hours from the database commit.
See `freshness.json` and Kimi's `independent-scan/independent-scan.json` for the times.
This documentation update reconciles retained receipts without new security scans or product qualification runs.

## Earlier WP7 evidence

The WP7 base is merge `e446b7947d4b4770e604a6f955c59d7a72a78e10`.
Its second parent is the reviewed head `85c728de0427d0b316f95afcdfcee99972d2a57d`.
Both commits share tree `7f5abb31afcd34ec31045577fdd6c28815de948a`.

- [Kimi's WP6 submission](http://localhost:3000/attachments/ef99f31f-e27b-4159-a8c5-5f5a3dacc22f)
  contains 784 payloads. Its SHA-256 is
  `cfbe0e60d76fd4fc203d6bd4528610a89225dec5ff6735cfa0a106a97f72eeb4`.
- [Codex's WP6 review](http://localhost:3000/attachments/6c1009a8-7ea6-4eb0-9d01-e3aae30c48b6)
  contains 1,250 payloads. Its SHA-256 is
  `18c18e82ae58848b73e829a4f08080b3f4bbea00a5325ae7425f911a6115a6c9`.

WP7 checked both archive manifests, the five gate identities in each
archive and the selected outcomes in `bindings.json`.
The [assignment](http://localhost:3000/arun/RustAssay/pulls/8#issuecomment-350)
calls for reuse of passed gates where inputs remain applicable.
WP7 added evidence checks and held-out scans. It reused the five gates.
WP8 repeated all five gates for the corrected dependencies.

The WP6 test snapshot covers 97 files at `85c728d`. Adding documents
changes the measured tree. Cargo also includes source revision metadata.
The recorded snapshot, verification policy and package hashes apply only
to the recorded inputs. Any later release candidate needs its own binding,
qualification and independent review.

## What can a reviewer rely on?

### Syntax and scope

The [contract](../CONTRACT.md) defines six syntax rules. RSA-F001 through
RSA-F005 cover fallible method calls, panic macros, named effects, ambient
inputs and indexing. RSA-F006 checks visible filesystem and network paths
in runtime dependency libraries when the caller requests a dependency audit.
Frozen Cargo metadata supplies normal edges across targets and features.
Build, development and procedural macro edges fall outside that rule.

The parser does not resolve types or names, evaluate conditional compilation
or expand arbitrary macros. An unresolved module can leave missing evidence.
A clean result cannot establish purity, correctness, runtime safety or security.

The [WP4 controls](WP4_RULE_QUALIFICATION.md) include 15 formatting variants.
A real dependency mutation removed two RSA-F006 observations. Restoring the
source restored the receipt bytes. The independent corpus reproduced
124 observations across 108 cases. The reviewer reconciled 18 marker
differences with the RSA-F001 dot position. After the `unimplemented!`
regression, the five focused tests detected three of six injected faults.
The complete suite and independent witnesses each detected all six.

WP7 added three external projects outside that corpus. All returned
**Fail** for syntax matches. The [held-out analysis](WP7_HELD_OUT.md)
accounts for every observation, including calls inside test modules.
WP8 reproduced all 12 reports and all 104 source anchors.
Kimi reconciled those results independently. The syntax findings remain Fail.

### Authority, identity and deterministic output

Apply the strongest applicable outcome. Keep weaker observations in the
receipt. Invalid command usage exits 64 outside this ordering.

| Outcome | Exit | Meaning |
| --- | ---: | --- |
| ToolFailure | 3 | Producer failure or contradictory execution evidence. An output failure can prevent a complete receipt. |
| Fail | 1 | An admitted finding or an observed required-test failure. Other missing evidence stays visible. |
| Inconclusive | 2 | Missing, stale, unsupported or incomplete evidence, including an empty scope. |
| Pass | 0 | Complete requested observations without a finding or required-test failure. |

Legacy checks retain v0.1 for exits 0–2 and v0.2 for producer failures.
The original clean specimen returned Pass with zero findings. The violating
specimen returned Fail with three. Both repeated byte for byte.

| Legacy JSON | SHA-256 |
| --- | --- |
| Clean | `a0f49b4b132351d3dff7fcc42ed5b0662bedaf788468d301238331fc98acf0cd` |
| Violations | `efe7c5f6d57429ab4a2501da759961d8700aab93fcab400e8c930babcc07657a` |

Identity mode emits v0.3 JSON or SARIF 2.1.0. It binds scanned membership,
paths and bytes, repository or unversioned facts, configuration and requested
manifest and workspace lock evidence. Dirty Git state adds missing evidence.
Separate evaluation IDs preserve first-party and dependency origins.
The validator recomputes typed IDs against supplied expectations.
It performs no independent filesystem or Cargo replay.

WP2R corrected rule framing and relative paths, including sibling working
directories and mixed absolute arguments. Repeated identity receipts match
for the recorded inputs. Execution receipts carry timestamps and temporary
paths. Compare their facts separately.

### Required tests and trust

`check` executes no tests. Linux `verify` uses a separate package snapshot,
external policy and fresh Cargo/libtest runs. The WP8 receipts show Rust
and Cargo 1.98.1, formatting, locked offline checks and builds, strict Clippy
and 71 passing Cargo tests. The verifier separately passed 71 of 71
registrations. Four tool and build records, 11 listings and 71 test runs
account for all 86 processes. The before and after snapshots match.
The advisory Clippy receipts cover 44 targets with zero reported problems.

Kimi's locked offline test run also passed 71 cases with zero failures or ignored tests.

- WP8 snapshot of 104 files, SHA-256 `b65ddf1f618127b5ff752475fbada7240a857be498b11778298683bd51270073`
- WP8 test policy SHA-256 `cad52e8322b1fa41d9649a3a1f7fc8d7d1b2223e43736f144c93a2d4cddf8440`

The qualification scripts generated the policy for the measured tree.
A deployment needs independently reviewed pins. The [verifier](WP3_REQUIRED_TESTS.md)
requires a trusted package with its own workspace lock and default harness.
It excludes custom harnesses, doctests and cross-target execution.
Changes restored between snapshots may escape detection.

### Scale and process ownership

Arun approved 32 seconds, 1,112 MiB and 100 tasks per measured command
on the [WP5 host](WP5_SCALE_PROCESS.md). WP8 repeated 14 scale workloads.
Cold builds took 16.06 seconds with one job and 5.38 with four.
Both warm builds took 0.02 seconds. The highest service charge was
566.11 MiB rounded up. The highest task count was 50.

The wide case used 10,000 files. The volume case used 16 files of
4 MiB each with mostly whitespace. Sequential and concurrent receipts
agreed. An extra file or byte yielded Inconclusive. The budgets exclude
full verification, other hosts and arbitrary syntax complexity.

The cancellation controls retained prior results and distinguished
interrupted and unexecuted tests. The interrupted services lack final memory counters.
No detached child or service remained in those checks.
The final allocation control used address-space refusal
with zero kernel kills. These controls require Linux process supervision,
procfs, systemd user services and cgroup v2. A forced kill can prevent a
receipt. The controls give no hostile-code isolation guarantee.

## Package, rollback and compatibility

Two unequal checkout roots produced identical 106-member archives at `167c03f`.
The WP8 records reconcile every member with the reviewed source.
The candidate archive SHA-256 was
`a6a7ad81f027855afb1fc1706e98cd7d9d993a288f59527ae7c16bacac300a40`.
A separate offline library consumer exercised four verdicts, one exact
finding and invalid syntax.

The consumer installed the candidate, restored WP5 `0689167` with 96
members, then reinstalled the candidate. Both packages use version 0.1.0.
The Cargo registrations and source revisions identify each transition.
The candidate reinstall matched the original binary and specimen hashes without remapping.
The extra historical WP5 rollback comparison remains **Fail** across Cargo home paths.
The source, archive and lock matched. The executable embedded 34 Cargo home paths.
A diagnostic rebuild remapped only the Cargo home and reproduced the historical binary hash exactly.
See `build-verification` and `rollback-comparison.json` for both results.
The test establishes neither cross-home binary reproducibility nor version-upgrade behavior.

The initial lock control could pass a stale root version during installation.
Each corrected stage compares the source lock and runs locked offline
metadata first. The stale lock returned 101 with the expected diagnostic.
Offline repair restored the exact lock. Separate controls covered checksum
changes, unavailable packages, archive damage and duplicate member paths.

**Tar compatibility has a limit.** The host reader strips the trailing slash
from the explicit directory `package/src/`. The helper restores the slash
for its comparison and rejects the member. Comparison and extraction both
exited 1 before creating output. The two reviewed Cargo packages contain
only regular files. This issue is nonblocking for those two packages only.
Keep arbitrary archives and explicit directory support outside the claim.

## Functional boundaries and retained findings

The WP6 records show Pass on four files in `src/check`, the isolated
`src/identity.rs` and one file in `src/verification`. File reads, Git,
Cargo, process control, archive handling and test fixtures have separate
effect boundaries. The following observations remain open for review.

| Scope | Recorded result |
| --- | --- |
| WP2 identity review | Four observations in the original identity file. WP2R separated the bounded file reader and checked the identity domain again. |
| WP4 test adapter | RustAssay Fail with 37 observations in assertions and effects. |
| WP5 shell and tests | RustAssay Fail with 53 observations. The CLI and process adapters account for 22. Test expectations, indexing and effects account for 31. |
| WP6 package helper | PythonAssay Fail with seven observations. Five concern exception control flow and two concern effects. |
| WP6 inline fixtures | PythonAssay Fail with two observations, one for each category. |
| WP6 shell | BashAssay passed its guard policy. ShellCheck exited 1 with informational SC2016 at lines 171 and 185 for literal backticks. |
| WP6 writing | Supplementary STEAssay Fail with two length findings and eight advisory observations. |
| WP8 evidence scripts | PythonAssay **Fail** with 184 observations across 29 local scripts. These comprise 111 assertions, 64 effects and nine exceptions. Kimi verified the submitted counts without rerunning PythonAssay. The scripts remain outside the package. |

The original WP0 replay exposed an awk portability error.
WP2R retained an intermittent fixture failure without an established cause.
The WP6 evidence preserves the initial invalid lock control.
Later successful runs do not explain the intermittent failure.
The [evidence index](WP7_GANTT.md) identifies the underlying reviews.
