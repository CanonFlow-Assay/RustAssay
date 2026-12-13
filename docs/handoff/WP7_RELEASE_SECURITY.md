# WP7 release security

**Inconclusive. Keep publication blocked.** The WP6 package records and
cached index identify three yanked packages. The cache has only version
1.0.229 of each. No reviewed RustSec scan exists for this graph.
Yank status alone establishes neither a vulnerability nor its absence.

## Current evidence

The source and packaged `Cargo.lock` share SHA-256
`79b7de7c0d8d6fb737c70a1bb7ed5fdf8b7edeff6936a89f3e6c2f4068fce863`.
The independent WP6 inventory matched 24 registry checksums against the
cache and index. The WP7 comparison matched all 24 to this lock again.

| Locked package | SHA-256 from the lock |
| --- | --- |
| `serde 1.0.229` | `4148590afebada386688f18773da617792bf2ef03ffc1e4cbd2b1d45b023e0ba` |
| `serde_core 1.0.229` | `67dca2c9c51e58a4791a4b1ed58308b39c64224d349a935ab5039aa360942a48` |
| `serde_derive 1.0.229` | `e7a5d71263a5a7d47b41f6b3f06ba276f10cc18b0931f1799f710578e2309348` |

RustAssay declares `serde` version 1 with `derive` and `serde_json` version 1.
The lock connects `serde` to `serde_core` and `serde_derive`.
It also connects `serde_json 1.0.154` to `serde` and `serde_core`.
Check the complete resolved graph, including the derive macro.
The runtime dependency rule omits procedural macros.

Read `retained/offline-inventory.json` and
`retained/wp6-gate/security/status.json` in the WP7 evidence.
The latter records `releaseSecurityComplete: false`.
WP6 lacked `cargo-audit` and a reviewed advisory database.
WP7 made no retrieval, dependency change or vulnerability scan.
This evidence identifies no specific advisory, severity or replacement version.

## Inputs Arun must approve for a separate correction

| Input | Required contents |
| --- | --- |
| Correction scope | Exact starting commit, tree, manifest and lock digests. Identify the owner, reviewer, allowed changes and target platforms. |
| Replacement set | Exact non-yanked versions of all three packages. Include compatible feature selections and the reason for each additional graph change. Check `serde_json` compatibility. |
| Offline registry | Trusted source identity, index revision, capture time, digest and yank records. Supply matching `.crate` files and SHA-256 values for the complete proposed graph. |
| Build environment | Rust and Cargo 1.98.1, host and targets, isolated Cargo home, source mapping and reviewed configuration. Include tool hashes and offline cache provenance. |
| Audit producer | Reviewed `cargo-audit` version, executable digest, origin and provenance checks. The exact offline command needs a documented exit contract. |
| RustSec data | Complete advisory database snapshot, trusted origin, immutable commit, archive and tree digests, snapshot time and review record. Specify the maximum acceptable age at scan time. |
| Audit policy | Pin the policy digest, graph and target scope, advisory categories, severity rules, yank handling and failure thresholds. List any exceptions with rationale, owner and expiry. |

Arun can supply a reviewed offline bundle. Any later retrieval needs
separate authorization. The current evidence cannot select a safe version
or establish database freshness.

## Acceptance sequence for that later change

1. Verify provenance, checksums and freshness first. Preserve the
   original findings. Reject mismatched inputs.
2. Resolve only the approved change offline. Review the manifest and lock
   diff, feature selection and reverse paths. Account for every changed
   version, source and checksum. Confirm that no yanked package remains
   against the approved snapshot.
3. Check locked offline metadata from source and from each extracted
   candidate. Match the lock bytes and resolved graph. Rebuild the
   candidate and repeat affected compiler, Clippy, test, verification,
   scale, package, consumer and rollback checks. Record new source,
   policy, binary and archive identities.
4. Run the reviewed scanner against the exact source and packaged locks.
   Disable network access and automatic database updates. Record the
   database revision, age, scan time in UTC, tool, configuration,
   arguments, exits and raw output for each input.
5. Match coverage to the full lock inventory. Record affected versions,
   advisory IDs, dependency paths and dispositions. Retain warnings,
   exclusions, unsupported inputs and expired decisions. An independent
   reviewer checks the evidence against the approved policy.

Missing or stale evidence keeps security Inconclusive. Preserve a policy
failure or producer error separately. A successful scan covers only the
reviewed graph, database and policy. Arun retains separate authority for
integration, production use and publication.
