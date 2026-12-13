# WP8 input inventory for independent review

**Pending Kimi's review. Release security remains Inconclusive.**
The current lock still contains three yanked packages. This collection
leaves the manifest, lock, toolchain and active package cache unchanged.
No audit producer ran. No advisory assessment took place.

The [authorization](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-357)
covers one inbound collection. The [draft policy](WP8_AUDIT_POLICY.md)
describes a later offline review. Arun retains integration and release authority.

## Starting point

- WP7 merge `a0ab4d90e1ea5e55f3f732d6ca0d99c5cba18092`
- Git tree `106a70d2771010112339e0eade2afc10d917935f`
- Manifest SHA-256 `3cff7ef9ae0201a9f97e649b54c79c9263038137a9c2d8256c6b743cfcc7016c`
- Lock SHA-256 `79b7de7c0d8d6fb737c70a1bb7ed5fdf8b7edeff6936a89f3e6c2f4068fce863`

The host runs Linux on x86-64 with Rust and Cargo 1.98.1.
The evidence records tool hashes in `baseline/environment.json`.
The default database directory was absent. The command search path
contained no `cargo-audit` executable.

## Collection boundary

The collection ran on 12 December 2026 from 17:40:52 to 17:41:09 UTC.
It used 34 unauthenticated HTTPS requests with certificate checks.
There were 33 successful payloads, one release redirect and no retries.
The responses supplied 9,355,562 payload bytes. The operation allowed
40 requests, 64 MiB and 240 seconds.

`transfers.json` records each request and resolved origin, status,
start and finish times, selected response headers, byte count and digest.
It omits the temporary signed redirect query and retains the full URL digest.
Its SHA-256 is
`934555ee411f317fe1f894be48fc34163eac06aa51cc61c478e281bd7ad733cd`.
The raw responses remain under `incoming/` in the local review bundle.

## Proposed dependency change

Keep the manifest and features unchanged. Replace only the following
three registry packages in a later lock correction. The existing version
of each is 1.0.229. The proposed version of each is 1.0.230.

| Package | Proposed archive SHA-256 |
| --- | --- |
| `serde` | `8437a8b4601ee770ce0c773480d21c760ee62f8fd64acfa662c4ab70a984f7a9` |
| `serde_core` | `10d1b8f4d9b0d838d1d99669695e4f1624eee663c864b8082bf19e9ee97d9d28` |
| `serde_derive` | `b0ae7ca74a3d1f19b1f0505dd53c9be96d8f4b54175516764124da7422cfb85e` |

The new archives came from `static.crates.io`. Each digest matched both
the pre-existing local record and the fresh `index.crates.io` response.
The package manifests matched the registry build and runtime dependencies
and feature declarations.
All three archives declare revision `0233d417233589e5429d6235cacdb93d738d543a`.
That revision comes from the packages themselves. No upstream source
checkout or independent publisher signature check occurred.

- `serde` requires the matching `serde_core`. The latter pins
  `serde_derive` under `cfg(any())`. Both exact requirements advance together.
- `serde` and `serde_core` raise their minimum Rust version from 1.56 to 1.71.
  The derive package already required 1.71. The host pin exceeds that floor.
- Keep `serde_json 1.0.154`, `syn 3.0.10` and the other 19 existing registry
  versions. Preserve `serde` with `derive`. Verify actual feature resolution
  after the checkpoint.

### Complete graph and registry evidence

`graph.json` records all 25 package identities and 36 dependency edges,
including aliases, edge kinds, target conditions, selected features,
sources, proposed changes and archive checksums. Its SHA-256 is
`50c0ca2164e97976cca361d1bd61f60c1c9692cc3dbd50b8cdf29a4f47053f71`.

The projection uses the locked graph and retained WP6 Cargo metadata
from `85c728de0427d0b316f95afcdfcee99972d2a57d`. The manifest, lock and
toolchain files match that revision. Cargo has yet to resolve the proposal.
The archive contains 21 unchanged package files from the local cache
and the three replacements. Every proposed archive matched its index checksum.
No proposed version had a yank flag at capture.

The sparse registry exposes individual responses. We observed no common
atomic index revision. The content digest of `sparse-set.json` pins these
24 responses together. Its SHA-256 is
`892b66848c06aaca9d8b9892ec185ea8d3a7ebceaba2783e98f68ecd25227dec`.

## RustSec snapshot

The official `RustSec/advisory-db` head identified commit
`9af89d8dc6de67777f9d58b78106c8add835ea2b` at collection.
Its commit time was 11 December 2026 at 08:57:40 UTC.
GitHub reports an unsigned commit. The GitHub source archive identifies the same revision.

- Archive SHA-256 `7dc458cfadfe71196a4d2fcbf2d8461a7e24a9bc2f4735f4f2a6cc892f357bc7`
- Git tree `22fb5a73f93b3f0b7e6ea791c85f387345261883`

Hashing 1,660 opaque file bodies with Git paths and modes reproduced
the API tree exactly. See `database-integrity.json`. This verifies archive
integrity only. No advisory content informed the proposal.

## Audit producer

GitHub release `440433555` of `RustSec/rustsec` identifies tag
`cargo-audit/v0.23.0`. The release date was 10 November 2026.
Asset `731640338` targets `x86_64-unknown-linux-gnu`.

- Tag object `c617a8c7dad7c63d7e2db3437f299f798a593a7a`
- Target commit `e3cf3703ed640854af152d019c976ae78211aa22`
- Archive SHA-256 `b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59`
- Executable SHA-256 `bff43720181d3927b7907cdb4f32026dd1d1f032b802278cab102f382d4d8ddc`

GitHub reports a valid tag signature. The 6,407,948-byte archive matched
the asset size and digest in the release metadata. The executable member
has 14,989,976 bytes and an x86-64 Linux-compatible ELF header.
It remains inside the archive. See `audit-integrity.json`.

The release metadata allows changes. Preserve the exact asset digest.
The local checks did not independently verify a signer or reproduce the
binary from source. Kimi should assess these trust limits before use.
