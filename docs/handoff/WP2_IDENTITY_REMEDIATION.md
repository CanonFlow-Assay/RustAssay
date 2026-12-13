# WP2 identity remediation

## Scope

The original corrective candidate started from the merged WP2 commit
`83ad4cd3041dd8cb82703dfd63f6ed3031d52e94`. It addresses the five post-merge
review findings without changing WP1 invocation schemas or the original clean
and violating receipt bytes. The combined candidate rebases
those changes onto WP3 merge `6397fc4590907fafd50bcf6163a799e9b46e91c2`.
The Linux `verify` command keeps its separate package snapshots and test policy.

## Findings and controls

1. **Checkout-dependent Cargo identities.** Local Cargo packages use name,
   version, and workspace-relative manifest identity. Registry and Git packages
   use source, name, and version. Identity findings and audit libraries use
   normalized relative paths. Two independent local-dependency trees produce
   byte-identical JSON and SARIF, including with absolute CLI arguments.
2. **Incomplete inputs and unbounded files.** Identity-mode metadata requires a
   workspace root and a readable workspace lock. Legacy metadata behavior stays
   unchanged. File hashing accepts only regular files and reads at most 64 MiB;
   the FIFO control returns within its regression deadline.
3. **Content-insensitive source identities.** The scan hashes sorted
   root-relative encoded paths and source bytes while reading the files used for
   findings. Different unversioned contents and ignored Git files change the
   source ID. Observation IDs use encoded path bytes, so distinct non-UTF-8 paths
   cannot collapse through lossy display conversion.
4. **Copied validator IDs.** The validator decodes typed source and
   configuration facts and recomputes both IDs. Independent controls change a
   Git commit, empty the rule list, or replace six rules with one comma-joined
   string while retaining copied IDs; all are rejected. Rule elements are
   separately length-framed. No Git or Cargo replay is used for this check.
5. **SARIF evidence loss.** Run properties retain missing-evidence and
   tool-failure reasons. Artifact URIs use normalized paths and percent-encoded
   bytes. Dirty, producer-failure, non-UTF-8, and spaced-path controls compare
   native and SARIF evidence. Parse and dependency diagnostics use normalized
   paths and match byte for byte at unequal roots, including mixed findings and
   missing evidence. Missing manifests, missing lockfiles, and producer failures
   cover all four relative/absolute argument combinations without requiring the
   manifest to exist. Sibling working directories normalize lexical `..`
   components and reject absolute fallbacks. Codex's standalone parent-path
   checker exited 1 before the correction and 0 afterward; legacy diagnostics
   retain their original paths.

The bounded file reader is a separate effect adapter. The qualification gate
checks the four-file receipt core and an isolated one-file identity domain; both
return Pass with zero findings.

## Qualification

Run `eng/qualify-wp2.sh FRESH_OUTPUT_DIRECTORY` from a clean checkout with the
pinned Rust/Cargo 1.98.1 toolchain and cached dependencies. The gate requires:

- formatting, locked offline check/build, and strict Clippy without
  suppressions;
- 62 named tests, including all 37 original WP2 tests, 12 WP3 tests and thirteen
  remediation cases, with zero failed or ignored tests;
- 42 advisory Cargo targets and no advisory problems;
- byte-identical original clean and violating JSON receipts;
- repeated identity JSON and SARIF with matching observation IDs, content
  identity, explicit evidence lists, and no absolute checkout root;
- clean source and input hashes after execution.

Before the rebase the WP2 remediation gate covered 46 tests and 35 advisory
targets. The combined gate keeps the original validator test name and its
additional copied-ID assertions. The [WP3 gate](WP3_REQUIRED_TESTS.md) checks
that both manifests name the same tests and verifies each registration.

The integration tests supply the unequal-root Cargo, ignored-content, copied-ID,
framed-rule, normalized incomplete-diagnostic, FIFO, non-UTF-8, URI, and
SARIF-reason evidence. Their raw Cargo output is part of the final gate archive.

## Limits

Identity remains unsigned, unreviewed evidence rather than a release decision.
The validator recomputes IDs but does not re-execute Git, filesystem, or Cargo
producers. Git and Cargo remain trusted local producers. Canonical identity is
not a sandbox or proof against concurrent filesystem changes during a scan.
Cargo all-features/all-targets selection is configuration, not proof of separate
compilations, and `check` still runs no tests. General process cancellation and
scale envelopes remain outside WP2. Duplicate JSON-member rejection and a
general schema migration framework remain future work.

Codex reviews the corrective PR independently. Arun owns integration. No GitHub
or crates.io activity is included.
