# WP0 baseline and acceptance record

## Scope

WP0 freezes the current behavior and the production-oriented uplift plan. It
adds no Rust product code and changes no rule, receipt schema, CLI argument, or
verdict. The complete module sequence and review ownership are in
[RustAssay production handoff](RUSTASSAY_PRODUCTION_HANDOFF.md).

The untouched baseline was measured at commit
`803e52481da7699041dbc4c3e09621a55dcdfec2`, tree
`5bd6d8d327d6fd551edcfac5eee1cd8828573a6b`. The WP0 review head has a separate
identity because it adds only this documentation and the qualification script.

## Untouched observed results

| Gate | Required result | Observed result |
| --- | --- | --- |
| Rust toolchain | Rust and Cargo 1.98.1 | `rustc 1.98.1 (48a229cea 2026-09-01)`; `cargo 1.98.1 (797e8a9bc 2026-08-05)` |
| Format | Exit 0 | `cargo +1.98.1 fmt --check` exited 0 |
| Clippy | Exit 0 with warnings denied | Locked offline all-target Clippy exited 0 |
| Tests | Complete test suite | 19 passed, 0 failed, 0 ignored |
| Binary build | Exit 0 | Locked offline `rust-assay` build exited 0 |
| Advisory file review | Complete producer and receipt | 22 observed Cargo targets; no problems |
| Clean specimen | Pass, exit 0 | One file scanned, zero findings |
| Violating specimen | Fail, exit 1 | Three findings retained |

The 19 tests comprise 3 library tests, 2 domain tests, 2 file-review tests, 8
scope tests, and 4 syntax tests. The doc-test target executed zero tests; the
unit and integration targets supplied the observed coverage.

The historical `EVALUATION.json` remains unchanged. Its preserved USB baseline
and later scope-completeness record have different identities and must not be
presented as the current test count or as semantic authority.

## Retained acceptance cases

The qualification script requires all of the following:

1. Exact pinned Rust and Cargo toolchain.
2. Clean tracked source before and after qualification.
3. Formatter and strict Clippy success.
4. Locked offline build and exactly 19 passed tests for this WP0 baseline.
5. A complete advisory Clippy stream and 22 observed targets.
6. Clean `Pass`/exit 0 and violating `Fail`/exit 1 behavior.
7. Byte-identical JSON from two clean runs and two violating runs.
8. JSON parsing of the clean, violating, and advisory receipts.
9. SHA-256 manifests for all retained logs and receipts.

Later work packages may add a superset gate. They must not silently reduce the
WP0 acceptance cases or change the expected count to hide a lost test target.

## Replay

From a clean checkout of the candidate, run:

```bash
output="artifacts/wp0/$(git rev-parse HEAD)-$(date -u +%Y%m%dT%H%M%SZ)"
eng/qualify-wp0.sh "$output"
(
  cd "$output"
  sha256sum -c manifest.sha256
)
```

The output directory must be new. `artifacts/` is ignored and must not be
committed. Expected nonzero results are explicit in `commands.tsv`; a failing
gate stops the script and retains its logs.

The pull-request evidence archive contains the untouched baseline and the final
review-head run. It excludes `target/`, dependency caches, and credentials.

## Authority boundaries

- `syn` parses syntax. It does not resolve names or types, expand macros, or
  evaluate conditional compilation.
- Clippy success and the advisory review do not prove functional correctness.
- The 19 tests establish their exercised examples, not universal rule precision
  or recall.
- The v0.1 receipt has no source identity, SARIF, ToolFailure outcome, or
  required-test execution authority.
- No real-world external crate, scale budget, cancellation envelope, package
  consumer, or release has been qualified in WP0.
- WP0 does not authorize GitHub activity, crates.io publication, a release tag,
  or a production claim.

## Review and next work

Codex reviews the complete WP0 diff and independently replays the gate. Arun
owns integration. After integration, Codex starts WP1 from the exact merge
commit and implements only the typed receipt and verdict domain described in
the handoff plan.
