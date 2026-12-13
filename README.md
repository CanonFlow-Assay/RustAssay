# RustAssay

RustAssay checks functional Rust cores with a deterministic `syn` AST scanner. It pairs the scanner with an order domain that models validation as a `Result`, alternatives as an `enum`, and total calculation as a fold. The CLI reads files and resolves the optional Cargo dependency audit.

The repository pins Rust `1.98.1` and uses the Rust 2024 edition.

```sh
cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo run -- check examples/clean/src/domain --json
cargo run -- check examples/violations/src/domain
```

`check` returns a deterministic JSON receipt with `--json`. The core checks cover fallible methods, panic macros, named effects, ambient time and environment access, and direct indexing. [Contract](docs/CONTRACT.md) · [Functional Rust guidance](skills/functional-rust/SKILL.md)

## Check receipts

The CLI derives text, JSON and the exit status from one `CheckReceipt`.
Pass (0), Fail (1) and Inconclusive (2) retain `rust-assay/v0.1`.
ToolFailure (3) uses `rust-assay/v0.2` and retains findings, missing evidence
and producer errors when the receipt can be written. Usage errors exit 64.
See the [precedence and compatibility cases](docs/CONTRACT.md#wp1-verdict-and-receipt-contract).

To replay WP1 on Linux, use a clean checkout with Bash, jq, GNU coreutils,
the pinned Rust toolchain and cached dependencies. Supply a new directory
under an existing parent.

```sh
mkdir -p artifacts
eng/qualify-wp1.sh artifacts/wp1
```

The gate compares both specimen receipts with the WP0 bytes and requires
the 19 original tests plus 10 WP1 cases by name. The receipt integration
target brings the advisory total to 23. The static domain check covers
`src/check`. The CLI, Cargo process adapter and test harness perform effects.
The original 19-test gate in `eng/qualify-wp0.sh` remains available at WP0.

## Source and observation identity

Use `--identity --json` for a `rust-assay/v0.3` receipt or
`--identity --sarif` for SARIF 2.1.0. Identity mode binds Git or unversioned
source, actual scanned membership and bytes, configuration, canonical Cargo
manifest/lock inputs, and observation origins. Existing invocations retain
their WP1 schemas and bytes. Dirty worktrees are Inconclusive unless a stronger
outcome is present; ignored scanned files still affect source identity.

```sh
target/debug/rust-assay check examples/violations/src/domain --identity --json
target/debug/rust-assay check examples/violations/src/domain --identity --sarif
```

Replay the WP2 identity gate with a clean checkout, Bash, jq, GNU coreutils, the pinned toolchain
and cached dependencies. Supply a new directory under an existing parent.

```sh
mkdir -p artifacts
eng/qualify-wp2.sh artifacts/wp2
```

The gate checks all 71 named tests and 44 advisory targets, compares independent
roots and canonical Cargo identities in the integration suite, checks repeated
identity JSON and SARIF, and retains the original specimen hashes. See the
[WP2 identity contract](docs/handoff/WP2_IDENTITY_CONTRACT.md) and
[remediation evidence](docs/handoff/WP2_IDENTITY_REMEDIATION.md).

## Qualify scanner rules

WP4 freezes positive, negative, adversarial, mutation, and finite-property cases
for RSA-F001 through RSA-F006 without changing the rules. Run the focused gate
from a clean checkout with a new output directory:

```sh
eng/qualify-wp4.sh artifacts/wp4
```

The [WP4 dossier](docs/handoff/WP4_RULE_QUALIFICATION.md) records the bounded
claims, dependency-adapter mutation, and independent held-out review required
from Codex before integration.

## Qualify packages and offline consumers

Run the WP6 gate from a clean checkout with a new output directory:

```sh
eng/qualify-wp6.sh artifacts/wp6
```

The gate compares two independently packaged roots, verifies extracted locks
against their source revisions, enforces locked offline metadata before each
install, exercises rollback and reinstall, and rejects lock/archive tampering.
The [WP6 package dossier](docs/handoff/WP6_PACKAGE_CONSUMER.md) retains the
yanked-dependency warning and the unavailable RustSec scan as release-security
gaps. Package success is not vulnerability or publication approval.

## Review complex functions

Run the pinned Clippy review and keep its diagnostic log with the advisory JSON.

```sh
mkdir -p target/file-review
cargo clippy --locked --offline --all-targets --no-deps --message-format=json -- --force-warn clippy::cognitive_complexity > target/file-review/clippy.jsonl
cargo run --locked --offline -- review-logic target/file-review/clippy.jsonl > target/file-review/receipt.json
```

The receipt groups Clippy complexity warnings by source file and location.
Warnings identify functions to review. They have no effect on the RustAssay
core verdict. A complete review exits 0 even when it contains warnings.

## Audit runtime dependencies

Pass the core package's manifest to inspect its resolved runtime dependency tree alongside its Rust source.

```sh
rust-assay check crates/core/src --check-deps crates/core/Cargo.toml --json
```

The audit requires a current `Cargo.lock` and locally cached sources. It follows direct and transitive runtime dependencies across Cargo target platforms and checks their library sources for `std::fs` and `std::net` paths. The receipt lists the resolved package IDs, selected features, and observed `#![no_std]` declarations. [Dependency audit contract](docs/CONTRACT.md#runtime-dependency-audit)

## ExpenseGuard playground

The [native ExpenseGuard playground](playground/README.md) adds requirements,
real baseline/expanded acceptance execution, isolated mutation controls, bounded
offline investigation advice and source/log freshness checks. Run:

```sh
python3 playground/run.py --output artifacts/playground/first-run
```

This experiment is separate from checker authority. Exact runtime pin gaps remain
Inconclusive even when the experiment completes; survivors remain visible.

## Scope completeness

Empty, linked, unreadable, unparseable, and unsupported source scopes return Inconclusive. Incomplete JSON retains `missingEvidence`, and known findings take precedence as Fail. [Scope completeness](docs/CONTRACT.md#scope-completeness)

## Requirements lifecycle and local archive consumer

The [R6 lifecycle](playground/lifecycle/README.md) freezes the prior12-case
baseline, retains real Unicode-boundary acceptance failures, executes the repaired
22-case candidate and an independent locally packed verifier consumer. Run
`python3 playground/lifecycle/run.py --output ../brainstorm/astra/evidence/native-lifecycle-a-fresh-run`
under the documented exact SDK environment. Its assessment remains separate
from checker authority and human release approval.

Licensed under Apache-2.0.

## Estate evidence

Select the same Rust pin for the engine and the playground, even if the
host default has advanced.

```sh
cargo +1.98.1 test --locked --offline
RUSTUP_TOOLCHAIN=1.98.1 python3 playground/run.py --output artifacts/pinned-expenseguard
```

Keep each mutation disposition and the toolchain identity from `run.json`.

## Verify required tests on Linux

Use `rust-assay verify PACKAGE --source-id` to measure a package. Pin the
reviewed digest and the exact required tests in an external policy, then run
`rust-assay verify PACKAGE --policy POLICY.json --json`. Verification executes
trusted local Cargo builds and tests. The [WP3 contract](docs/handoff/WP3_REQUIRED_TESTS.md)
shows the policy, outcome rules, execution limits and replay command.

## Measure scale and process ownership on Linux

Use a clean checkout and a new external evidence directory. Run
`eng/qualify-wp5.sh ../wp5-observe` to measure builds and scans.
The [WP5 replay guide](docs/handoff/WP5_SCALE_PROCESS.md) lists host
prerequisites, explicit resource limits, cancellation controls and evidence.
Arun owns budget approval.
