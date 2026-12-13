# RustAssay check contract

`rust-assay check <directory> [--json] [--check-deps <Cargo.toml>]` recursively parses `.rs` files in the declared directory and sorts findings by path, line, column, and rule ID. Locations use one-based lines and character columns. The parser keeps comments and literal text out of rule matching and accepts multiline Rust syntax.

| Exit | Meaning |
| --- | --- |
| `0` | Pass. Complete observations under the requested checks produced zero findings. |
| `1` | Fail. At least one admitted rule produced a finding. |
| `2` | Inconclusive. Required observations are missing. |
| `3` | ToolFailure. A producer failed or its evidence contradicts the reported execution. |
| `64` | Invalid command arguments. |

## WP1 verdict and receipt contract

The strongest observation wins, in this order.

1. **ToolFailure** covers a producer launch, transport or wait failure, an
   abnormal termination, a malformed success stream or contradictory
   producer records. A failed receipt write also exits 3. A write failure may
   leave no complete receipt.
2. **Fail** preserves any admitted finding, including when other observations
   are missing. A verified required-test failure would carry this same weight.
3. **Inconclusive** covers missing, stale, unsupported or unexecuted evidence.
   Examples include zero scanned files, a Rust parse error, an unavailable
   manifest or frozen graph, and a configured observation limit.
4. **Pass** requires complete observations for every requested check and no
   admitted finding.

Combining observations is independent of order and repetition. A stronger
outcome retains weaker evidence. No test producer runs in `check`. Usage
errors still exit 64, outside this domain. The advisory command keeps its
separate schema and exit contract.

For Pass, Fail and Inconclusive, `--json` preserves `rust-assay/v0.1`.
The ordered fields are `schemaVersion`, `root`, `scannedFiles`, `verdict`,
`findings`, then optional `missingEvidence` and `dependencyAudit`. Empty
findings remain an array. Empty missing evidence and unrequested audits are
omitted. The CLI sorts and removes exact duplicate findings and gaps. Paths
retain the existing platform display, including replacement characters for
non-UTF-8 data. Display paths do not establish file identity.

For ToolFailure the CLI emits `rust-assay/v0.2` with those same observations
and a nonempty `toolFailures` array. A requested audit remains visible even
when its producer fails. A successful Cargo metadata stream must decode as
one version-1 document with unique package IDs and unique resolution node
IDs. Repeated IDs, even identical ones, invalidate the stream before traversal.
A frozen Cargo rejection (exit 101) stays Inconclusive. That code alone
cannot identify a missing lock, an unavailable cache or an internal error.
Other nonzero exits, signals and invalid JSON after exit 0 are ToolFailure.
This classification applies to the metadata adapter only.
The existing library rendering functions retain their signatures.

## WP2 source and observation identity

`--identity --json` emits `rust-assay/v0.3`; `--identity --sarif` emits SARIF
2.1.0. Existing invocations retain the WP1 schemas and compatibility behavior.
Identity output binds Git or unversioned source, actual scanned membership and
bytes, configuration, Cargo manifest and workspace lock inputs, and
evaluation-specific observation IDs. Absolute checkout roots are excluded from
canonical identities and output. A dirty Git worktree adds missing evidence;
ignored scanned files still affect the content identity.

Exact duplicates are removed only within one evaluation. First-party source and
dependency package evaluations remain distinct. Native JSON and SARIF share
observation IDs. `validate_identity_document` recomputes IDs from typed facts
and rejects malformed, legacy, wrong-source, wrong-configuration, and copied-ID
documents against independent expectations; it does not re-execute Git,
filesystem, or Cargo evidence. SARIF run properties retain missing-evidence and
tool-failure reasons.

See the [WP2 identity contract](handoff/WP2_IDENTITY_CONTRACT.md) for the
versioned fields, acceptance cases, and boundaries.

## Functional-core rules

| Rule | Matched syntax |
| --- | --- |
| `RSA-F001` | `.unwrap()` and `.expect(...)` method calls. |
| `RSA-F002` | `panic!`, `unreachable!`, `todo!`, and `unimplemented!` invocations. |
| `RSA-F003` | Paths or imports rooted at `std::fs`, `std::net`, or `std::process`, and `println!` and `eprintln!` invocations. |
| `RSA-F004` | Paths or imports rooted at `std::time` or `std::env`, and `env!` and `option_env!` invocations. Pass timestamps and configuration as inputs and use `core::time::Duration` for duration values. |
| `RSA-F005` | Index expressions including slices, range indexing, and writes through indexing. Use `.get()` or `.get_mut()` and handle the missing case. |

RustAssay reads grouped and renamed imports and checks the Rust expression arguments of common assertion, formatting, and `vec!` macros. General macro expansion, name resolution, type resolution, and conditional compilation require separate evidence. Rules operate on the syntax as written, including conditional branches and names that may be shadowed. Purity, correctness, and runtime behavior require separate verification.

Library callers of `rust_assay::inspect` receive a `Result<Vec<Finding>, syn::Error>`. Pass a complete Rust file and retain a parse error as missing evidence when producing a receipt.

## Runtime dependency audit

`--check-deps <Cargo.toml>` selects one Cargo package. Supply the package manifest and a source directory within that package. RustAssay runs `cargo metadata --format-version 1 --frozen --all-features --manifest-path <Cargo.toml>`. Cargo supplies the all-feature resolution across targets. The audit uses the existing lockfile and local cache and runs metadata without compiling the package. [Cargo metadata reference](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html)

The audit follows normal dependency edges from the selected package using resolved package IDs. Its runtime scope excludes build, dev, and proc-macro edges. RustAssay visits each runtime dependency's library target and its explicit module files. `RSA-F006` reports visible `std::fs` or `std::net` paths and imports in those sources, including paths in transitive dependencies and conservatively inspected conditional code.

The optional JSON `dependencyAudit` object records the selected manifest and a sorted list of runtime package IDs, library entry points, and resolved features. `declaresNoStd` records the unconditional `#![no_std]` attribute when the library root parses, with `null` for an unavailable root. The filesystem and network checks run throughout the resolved graph, including beneath crates with `#![no_std]`. Explicit `include!` of external Rust, unresolved module files, and conditional module path selection produce missing evidence. The policy covers named Rust references. Assess aliases, macro-generated code, native I/O, and actual platform behavior separately.

## Scope completeness

An empty, missing, or unreadable source scope, an unreadable or unparseable `.rs` file, or an unavailable requested dependency graph produces missing evidence. The source walk also checks symbolic links, nonregular files, and traversal limits. The source scan and dependency library scan each allow 10,000 files, 64 levels of traversal, 4 MiB per file, and 64 MiB total. The Cargo metadata reader allows 32 MiB of stdout and a 30-second deadline. The CLI operates on trusted local projects and filesystem state.

A known finding retains Fail when another part of the scan is incomplete. The `rust-assay/v0.1` JSON schema keeps the existing fields and adds `missingEvidence` when needed. `scannedFiles` counts successfully parsed `.rs` files in the declared source directory. The optional dependency audit has its own observations.

## Advisory file review

`rust-assay review-logic <clippy-jsonl>` reads the recorded compiler diagnostic
stream. The `assay-file-review/1.0` receipt groups Clippy cognitive complexity
warnings by source file. The receipt counts Cargo target identities observed in
the stream. The exact Clippy command and raw log establish the review scope.

The command exits 0 after a complete Cargo run, even when it reports warnings.
Incomplete or malformed evidence exits 2 and retains any observed warnings.
These results do not change the functional-core rule verdict.

## WP3 required tests

The Linux `verify` command emits a separate `rust-assay/verify/v1` receipt.
It combines the selected syntax scan with fresh registered Cargo/libtest
observations using WP1 precedence. No existing `check` schema or invocation
inherits a test result. See the [registration and execution contract](handoff/WP3_REQUIRED_TESTS.md).

## Linux process ownership

On Linux, the CLI supervises Cargo metadata and Git identity commands.
Each command uses the existing metadata deadline of 30 seconds.
Each output stream has a separate 32 MiB ceiling. WP5 extends these
bounds to Git and to metadata diagnostics. The verifier keeps its
policy deadline and separate 4 MiB stream limits.

Cancellation, timeout and oversized probe output leave missing evidence.
A surviving descendant or cleanup error causes ToolFailure.
A cancelled metadata audit prevents further Git probes.
The [WP5 runner](handoff/WP5_SCALE_PROCESS.md) can bound the entire job.
The direct CLI does not set a machine-wide memory or task limit.
