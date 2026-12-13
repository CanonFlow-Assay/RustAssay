# WP6 package and independent consumer

## Scope

WP6 starts from WP5 merge `14bb12f98d69b335fd60dbbb939c203364c6cb73`.
Product Rust code and the lockfile are unchanged. The package and consumer gate
adds evidence for reproducibility, offline installation, rollback, lock
integrity and negative controls.

## Reproducible package

Run from a clean checkout with a new output directory:

```sh
eng/qualify-wp6.sh ../wp6-evidence
```

The gate creates two independent checkouts at the candidate commit, with
unequal path lengths. It runs `cargo package --locked --offline` in both,
including Cargo's package verification build. It compares the raw `.crate`
bytes and every normalized member's path, size, mode, timestamp and content
hash. Non-canonical or unsafe paths, duplicate members, links and special files
are rejected. Fixtures with dot components and repeated separators must fail
both comparison and extraction before creating an extraction destination.
Archive comparison binds the result to the candidate commit and tree.

The pre-WP6 baseline at `14bb12f` produced byte-identical archives with 96
matching members. WP6 adds only its evidence scripts and documentation; the
final count is measured rather than hard-coded.

## Offline consumer and rollback

The gate extracts the candidate archive with path and member validation. It
then performs three offline installations into one isolated consumer root:

1. Install the candidate and run the packaged clean and violating specimens.
2. Install the WP5 package from `0689167317b1b69db40d3bbdd4fe05af72aca50a`
   with `--force` and run the same controls.
3. Reinstall the candidate and require the first candidate's installed binary
   hash and both specimen receipts to match byte for byte.

Both packages use version 0.1.0. This is a source/archive rollback, not a claim
of semantic-version upgrade compatibility. Before every installation, the gate
compares the extracted lockfile with the exact revision's source lockfile and
runs locked offline Cargo metadata. Each stage records the archive, source
commit, installed payload, Cargo registration and behavior. All Cargo network
access is disabled through `--offline` and `CARGO_NET_OFFLINE=true`.

## Lock and archive negative controls

- Changing only the root package version in an extracted lockfile must make
  locked offline metadata fail with the lock-update diagnostic. Unlocked
  offline metadata must restore the exact source lock, which must then pass
  the locked check.
- Changing the packaged `sha2` requirement to an unavailable version is a
  separate dependency-resolution control. It must fail with the expected
  version-selection diagnostic rather than substitute for lock enforcement.
- A missing package source must fail installation.
- Appending one byte to the archive must fail the expected SHA-256 check.
- Package extraction rejects duplicate, unsafe, linked and special members.

These controls test the qualification harness and Cargo behavior. Hashes are
integrity evidence, not signatures or proof of publisher identity.

## Dependency security remains open

The candidate's package output reports `serde`, `serde_core` and
`serde_derive` 1.0.229 as yanked. Only those versions are present in the local
cache, so an offline replacement is unavailable. `cargo-audit` and a local
RustSec advisory database are also unavailable. No vulnerability scan was run,
and no current database was fetched.

`security/status.json` therefore returns **Inconclusive** with
`releaseSecurityComplete: false`. This is separate from successful package and
consumer qualification. A later reviewed change must replace or justify the
yanked dependencies and run a vulnerability scanner with a current reviewed
database before release security can pass. No network retrieval or publication
is included in WP6.

## Provenance and publication boundary

A release candidate must bind its source commit/tree, lockfile, archive bytes,
package members, toolchain and independent consumer behavior. Trusted
publishing must use Arun's explicitly reviewed publisher configuration and a
single consolidated release action after all security and independent review
gates pass. The signed-in crates.io browser session is not approval to publish.

Codex reviews this candidate independently. Arun owns integration and every
release decision. No GitHub or crates.io activity is included.
