# WP2 identity evidence and limits

> Historical submission evidence. Codex's post-merge review found five identity
> defects in this candidate. Use the [corrective identity contract and
> remediation evidence](WP2_IDENTITY_REMEDIATION.md) for the current candidate;
> the results below are retained as the original submission record.

## Result

WP2 adds opt-in source and observation identity without changing legacy CLI
receipts. The implementation starts from WP1 merge
`defb788207300e3b3329b306686495ce145e9266` and uses atomic commits for the
contract, hashing dependency, pure identity model, receipt/SARIF projection,
CLI/adapter integration, fail-closed controls, qualification, and dependency
origin coverage.

The final gate observes:

- Rust/Cargo 1.98.1, formatter, locked offline check/build, and strict Clippy
  success.
- 37 named tests passed with zero failed or ignored tests; all 29 WP1 tests are
  retained.
- 34 advisory Cargo targets with a complete advisory receipt and no problems.
- Byte-identical WP0/WP1 clean and violating JSON hashes.
- `rust-assay/v0.3` identity JSON and SARIF 2.1.0 with matching observation IDs
  and byte-identical repeated outputs.
- A four-file `src/check` functional core with zero findings.
- No absolute checkout root in identity output.

## Acceptance evidence

The integration suite covers:

- Explicit rejection of missing or conflicting identity output flags.
- Native/SARIF observation identity agreement and independent source/config
  validation.
- Wrong-source and wrong-policy rejection.
- Cargo package selection plus manifest and workspace-lock SHA-256 values.
- A real dependency finding retaining its package origin and evaluation.
- Distinct evaluations retaining otherwise identical observations.
- Byte-identical identity output from independent Git checkout roots.
- Dirty worktrees becoming Inconclusive with an explicit source identity.
- A successful producer with an unavailable workspace lock hash becoming
  Inconclusive instead of silently omitting that evidence.
- Legacy schemas and exact clean/violating specimen bytes remaining unchanged.

The evidence archive includes the final `commands.tsv`, raw outputs,
`source.txt`, `passed.txt`, `inputs.sha256`, and `manifest.sha256`, plus the
retained failed qualification manifests from earlier replay attempts. The
failures were test-name ordering, functional-core file count, advisory target
count, and a fixture package-name mismatch; none is hidden or presented as a
passing result.

## Limits

- Identity binds declared inputs. It is not a signature, review decision, or
  proof of source correctness.
- `validate_identity_document` checks independent IDs; it does not recompute
  Git, Cargo, or filesystem evidence or reject every possible schema anomaly.
- Cargo all-features/all-targets selection is configuration, not evidence of
  separate target compilations. No test producer runs in `check`.
- `syn` still provides syntax rather than name/type resolution, macro expansion,
  or conditional-compilation evaluation.
- General Git/Cargo process cancellation, resource envelopes, and scale remain
  later work. Duplicate JSON-member rejection and a general schema migration
  framework are not added.
- WP2 adds no test adapter, new rule, package release, GitHub action, or
  crates.io publication.

## Review and next work

Codex independently reviews WP2 and Arun owns integration. After integration,
Codex starts WP3 from the exact merge commit: required-test verification and
cancellation, with Kimi as independent reviewer.
