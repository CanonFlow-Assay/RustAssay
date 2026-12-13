# RustAssay production-oriented uplift handoff

## Integration status on 13 December 2026

**WP0–WP8 have merged, including WP2R.** Arun integrated
[PR #10](http://localhost:3000/arun/RustAssay/pulls/10) at
`80e60eb68f4acfbed48a5c44f9e0e3a194585782`.
That merge shares tree `4c5bb28decf5b76fb49bbd623644c04687b8050f`
with Kimi's reviewed head `167c03fb75b26b9626d12363af4cad29ea26b284`.

The scoped RustSec result is **Pass** for the pinned offline database and resolved graph.
Yanked packages and known vulnerability matches each fell from three to zero.
At `2026-12-13T17:40:52Z` this result becomes historical evidence.
Production admission and publication remain separate decisions for Arun.

Use the [production assessment](WP7_PRODUCTION_ASSESSMENT.md) for verified digests and limitations.
The [WP0–WP8 Gantt](WP7_GANTT.md) traces all ten merges and reviews.
Sections 1–6 preserve the original plan and acceptance criteria with the WP8 extension.
Section 7 gives the remaining decisions.

## 1. Mission and authority

Build RustAssay into a deterministic, evidence-bounded Rust analysis CLI through
small, independently reviewed modules. Preserve the Rust 2024 edition, the
pinned Rust 1.98.1 toolchain, the `syn` parser, and the existing public behavior
unless a reviewed contract changes it.

RustAssay must report observations and evidence limits. It must not claim that a
clean receipt proves correctness, purity, security, memory safety, or production
readiness. `syn` supplies syntax, not name resolution, type resolution, macro
expansion, conditional-compilation evaluation, or runtime behavior.

Do not copy FSharpAssay's architecture or its zero-admission decision. The
current RSA-F001 through RSA-F006 checks retain their documented v0.1 behavior.
Any future admission policy requires a separate RustAssay contract and owner
approval.

This plan authorizes local Forgejo work only. It does not authorize GitHub
activity, crates.io publication, a release tag, or a production claim.

## 2. Starting point

The untouched WP0 source is commit
`803e52481da7699041dbc4c3e09621a55dcdfec2`, tree
`5bd6d8d327d6fd551edcfac5eee1cd8828573a6b`.

Observed WP0 results:

- `cargo +1.98.1 fmt --check`: exit 0.
- Locked offline Clippy with warnings denied: exit 0.
- Locked offline tests: 19 passed, zero failed, zero ignored.
- Locked offline binary build: exit 0.
- Advisory Clippy review: 22 observed targets and a complete advisory receipt.
- Clean example: `Pass`, exit 0, one scanned file, no findings.
- Violating example: `Fail`, exit 1, three retained findings.
- Both example runs are deterministic in the final WP0 gate.

Existing strengths include parsed Rust syntax, deterministic finding order,
bounded source walking, incomplete-scope handling, Cargo runtime dependency
traversal, and a separate advisory Clippy reader. `EVALUATION.json` retains
historical baselines; do not rewrite history to make old limitations appear
current or old results appear stronger.

### Boundaries at the WP0 baseline

- The v0.1 contract has Pass, Fail, and Inconclusive. It has no ToolFailure
  outcome, authority receipt, source identity, SARIF, or test-execution
  authority.
- `src/lib.rs` manually renders part of the JSON receipt. A typed receipt must
  replace this only with compatibility cases that prevent silent schema drift.
- `src/main.rs` owns CLI, filesystem, and verdict composition. New behavior must
  separate pure domain decisions from effects without a big-bang rewrite.
- Cargo metadata has a deadline and byte limit. General cancellation, process
  ownership, workspace identity, scale, and reproducible release evidence remain
  unqualified.
- Existing tests are deterministic unit and integration tests. No property
  framework is currently declared; do not add one without a concrete generator
  and falsifiable property.

## 3. Working agreement for Kimi, Codex, and Arun

### Repository and branches

- Private local repository: `http://localhost:3000/arun/RustAssay`.
- Integration branch: `codex/rustassay-production-integration`.
- WP0 author branch: `kimi/wp0-baseline-authority`.
- Later branches: `codex/wpN-short-name` or `kimi/wpN-short-name`.
- Keep each pull request scoped to one work package. Make atomic commits by
  coherent module or behavior, not one large commit per work package.
- Do not push directly to the integration branch. Do not self-approve. Arun owns
  integration unless he explicitly delegates a merge.

### Author and reviewer rotation

| Author | Independent reviewer | Work packages |
| --- | --- | --- |
| Kimi | Codex | WP0, WP2, WP2R, WP4 and WP6. |
| Codex | Kimi | WP1, WP3, WP5, WP7 and WP8. |

The reviewer must inspect the full diff and execute checks relevant to the claim.
The author must repair findings or document their limits.
Do not suppress a finding to obtain approval.

### Atomic change protocol

For each module:

1. Record the current source identity and retained acceptance cases.
2. Add a failing acceptance case when practical. Do not fabricate a red result.
3. Implement the smallest coherent change.
4. Run retained and new acceptance cases, including invalid input and missing
   evidence where relevant.
5. Run the required toolchain gates and RustAssay on the changed scope. Keep compiler, test, static-analysis, and runtime evidence separate.
6. Commit source and tests without `target/`, `artifacts/`, caches, credentials,
   or generated packages.
7. Attach raw evidence with SHA-256 manifests to the pull request. Record exact
   commands, exits, toolchain, source commit/tree, and unexecuted limits.
8. Request the named independent reviewer. Leave integration to Arun.

Use participant-specific credentials. Never print, commit, or attach them.
GitHub and crates.io require separate owner approval and a consolidated release
candidate. Avoid frequent remote polling and all iterative GitHub pushes.

## 4. Original target design

### Domain and shell boundaries

Introduce behavior only through the following bounded modules. Extract existing
code when a work package needs it; do not reorganize unrelated files first.

- `verdict` owns the four-state outcome and explicit precedence.
- `evidence` owns typed receipts, source/configuration identities, missing
  evidence, and strict serialization.
- `scope` owns source membership, path safety, supported syntax, and coverage.
- `identity` owns stable observation and target identities across checkout roots.
- Existing `syntax` owns `syn` observations and must not imply type resolution.
- Existing dependency and Clippy modules own their producer-specific adapters.
- A future test adapter owns Cargo/libtest execution evidence, not the verdict.
- The CLI composes these decisions and maps outcomes to process exits.

Use structs and enums for domain alternatives. Use `Result` for expected
fallibility. Keep ordinary invalid input free of `unwrap`, `expect`, panic, and
unchecked indexing in production code. Preserve `unsafe_code = "forbid"`.
Borrow where practical and avoid lifetime complexity without a concrete need.

### Four-state outcome contract for WP1 review

WP1 must review and freeze these meanings before implementation:

- `Pass`: all requested evidence is complete and successful, with no admitted
  finding and no required-test failure.
- `Fail`: valid observed evidence contains an admitted finding or required-test
  failure. Preserve known failures when additional evidence is missing.
- `Inconclusive`: requested evidence is absent, unsupported, unreadable,
  incomplete, or intentionally not run.
- `ToolFailure`: the tool or producer cannot create a trustworthy valid receipt,
  or evidence contradicts the claimed execution.
- Exit 64 remains invalid command usage. WP1 must assign 0, 1, 2, and 3 to the
  four outcomes and retain the current 0/1/2 behavior for equivalent v0.1 cases.

Do not treat an empty scope, malformed producer stream, stale result, or failed
process launch as Pass. Do not flatten all producer errors into Inconclusive.
Document mixed-outcome precedence with executable cases.

### Identity and compatibility

Bind each receipt to its declared scope, dirty state and commit and tree, or an explicit unversioned identity.
Include applicable Cargo manifest and lock hashes, selected features and targets.
Record the toolchain, rule and profile configuration and any test producer that ran.

Keep `rust-assay/v0.1` readable during migration. Add a versioned schema rather
than silently changing v0.1 field meanings. Serialize structured data with
`serde`; do not assemble new JSON with string interpolation. Canonical output
must be stable across repeated runs and independent checkout roots, with
explicit handling for non-UTF-8 paths and platform separators.

SARIF is additive evidence, not a replacement for the native receipt. Preserve
source dispositions and missing evidence in both representations.

### Tests and properties

Start with exhaustive small-domain cases. Add property testing only for a stated
invariant, such as parser readback, finding identity, deduplication, or path
normalization. Use valid and invalid input partitions, bounded generation,
concrete retained counterexamples, and an independent expected model. A passing
property covers only the tested cases.

A required-test adapter must use stable supported Rust tooling. Do not rely on
unstable libtest JSON. Do not interpret a successful Cargo process with zero
executed required tests as authority. Record the producer, exact command,
execution window, counts, failures, skips, and unsupported coverage explicitly.

## 5. Work package acceptance criteria

Each work package ends only after its acceptance evidence, independent review,
and Arun's integration are complete.

### WP0 — Baseline, collaboration, and acceptance protocol

Author: Kimi. Reviewer: Codex.

- Preserve this plan, the untouched baseline, and `eng/qualify-wp0.sh`.
- Run the exact pinned formatter, Clippy, 19 tests, build, advisory checks, and
  clean/violating examples.
- Demonstrate byte-identical repeated JSON and retain raw exits and source
  identities.
- Confirm that WP0 changes no Rust product behavior.

Acceptance: Codex reproduces the WP0 gate and agrees with the bounded scope.

### WP1 — Typed receipt and verdict domain

Author: Codex. Reviewer: Kimi.

- Freeze the four-state contract and mixed-outcome precedence.
- Introduce typed receipt models and strict v0.1 compatibility cases.
- Separate verdict composition from CLI effects in small commits.
- Cover malformed input, duplicate/conflicting evidence, empty scope, producer
  failure, and retained known findings.

Acceptance: all current behavior remains equivalent unless a reviewed contract
case changes it; new four-state cases match their exact exits and receipts.

### WP2 — Workspace, source, and observation identity

Author: Kimi. Reviewer: Codex.

- Bind Cargo package/workspace, features, targets, manifests, locks, and source
  dispositions.
- Define stable finding identity across distinct package/target evaluations and
  independent roots without deleting distinct observations.
- Add canonical JSON and SARIF readback and wrong-source/wrong-policy controls.
- Retain symlink, generated, macro, conditional-compilation, and non-UTF-8 limits.

Repeated rooted runs must be deterministic. Document deduplication and verify that identity mutations fail closed.

### WP3 — Required-test verification and cancellation

Author: Codex. Reviewer: Kimi.

- Add an explicit verification command and policy-registered required tests.
- Capture stable Cargo/libtest execution evidence and exact counts.
- Reject zero, stale, contradictory, wrong-source, and failed-producer evidence.
- Own deadlines, descendants, cancellation, and partial receipts.

Acceptance: passing, failing, skipped, missing, stale, cancelled, and malicious
producer cases retain their distinct outcomes. Analysis-only `check` never
inherits ambient test success.

### WP4 — Rule qualification and property corpus

Author: Kimi. Reviewer: Codex.

- Freeze positive, negative, and adversarial cases for RSA-F001 through RSA-F006.
- Add focused properties only where they challenge real behavior.
- Qualify any rule change with a before/after dossier and retained identities.
- Exercise Clippy and dependency adapters as separate evidence producers.

Acceptance: each changed rule has bounded precision/recall examples, mutation
controls, and an independent held-out corpus. No universal semantic claim.

### WP5 — Determinism, scale, and process ownership

Author: Codex. Reviewer: Kimi.

- Measure cold/warm, serial/parallel, and synthetic large-source workloads.
- Bound memory, time, files, bytes, and descendants; retain interrupted runs.
- Prove that cancellation leaves no unowned process or false complete receipt.
- Reproduce resource and working-directory failures with diagnostics.

Acceptance: agreed budgets pass on the pinned Linux host, outputs are stable,
and resource limits fail closed with actionable evidence.

### WP6 — Supply chain and independent package consumer

Author: Kimi. Reviewer: Codex.

- Qualify `cargo package` contents and an independently built consumer.
- Reproduce archives across unequal roots and bind package/source identities.
- Exercise offline installation, rollback, lock integrity, and dependency
  security with a current reviewed database.
- Prepare provenance and trusted-publishing procedures without publishing.

Acceptance: the exact archive passes independent consumer behavior and negative
controls. Hashes are not signatures or production authority.

### WP7 — Held-out assessment and closure

Author: Codex. Reviewer: Kimi.

- Assess pinned external Rust projects outside the authored fixture corpus.
- Re-run all retained gates and reconcile coverage, outcomes, and limitations.
- Produce a consolidated evidence index and release-candidate assessment.
- Arun decides on publication and production admission separately.

Acceptance: Kimi independently verifies the exact candidate and Arun decides
whether to integrate. WP7 does not authorize release.

### WP8 — Dependency correction and offline RustSec assessment

Codex authored the correction. Kimi approved the inputs, controls and final candidate.
The WP7 security record preserves the earlier Inconclusive result.
The first correction moved `serde`, `serde_core` and `serde_derive` to 1.0.230.
The scan still returned Fail for three advisories on `serde_json` 1.0.154.
The reviewed change to 1.0.157 cleared those matches without exceptions.

The [submission #367](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-367)
covers the source lock, two independent package locks and five qualification gates.
The [approval #368](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-368)
confirms the same 25 nodes, 36 edges and 24 registry checksums.
Kimi independently reproduced the clean source report and passed all 71 tests offline.

## 6. Required gates and evidence

For every Rust change, run the relevant formatter, compiler, Clippy, tests, and
application acceptance commands. Run `eng/qualify-wp0.sh` as the retained
baseline until a later package adds a superset gate. Apply RustAssay to the changed Rust scope.
Declare the functional domain and CLI shell boundaries separately.

Each pull request must include the following evidence.

- Identify the exact source commit, tree, base and changed files.
- List commands and exit codes, including expected nonzero cases.
- Record test counts and observed source and target coverage.
- Supply the canonical artifacts and their SHA-256 manifest.
- Preserve failures, missing evidence, unsupported cases and unexecuted checks.
- Name the requested reviewer and state the integration status.

Do not convert an unexecuted check into a pass. Do not call compiler success,
Clippy success, a lexical scan, or a property suite a complete application
verification. Keep raw receipts unchanged in additive evidence.

## 7. Decisions after integration

- Keep the historical rollback Fail across Cargo home paths. Only the diagnostic remap matched the earlier binary.
  The candidate reinstall matched without remapping.
- Retain the 184 PythonAssay observations on 29 local evidence scripts, earlier adapter findings and explicit tar-directory limit.
  Keep the unsigned provenance and null scanner revision fields visible.
- Check freshness at scan start and completion. Require collection age under 24 hours and database commit age under 72 hours.
  The later crate retrieval did not extend the cutoff.
- Obtain Arun's authorization before refreshing advisories or asserting current security after expiry.
  A later claim needs fresh, reviewed evidence. Bind any new candidate to its own tree, locks and package identities.
- Leave production admission, crates.io publication and GitHub release to separate decisions by Arun.
  The [closure assignment](http://localhost:3000/arun/RustAssay/pulls/10#issuecomment-372) grants none of them.
