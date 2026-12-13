# WP2 source and observation identity contract

## Compatibility

Existing `check` invocation keeps its WP1 text, JSON, schema, and exit behavior.
The opt-in forms are:

```text
rust-assay check <directory> --identity --json [--check-deps <Cargo.toml>]
rust-assay check <directory> --identity --sarif [--check-deps <Cargo.toml>]
```

`--identity` requires `--json` or `--sarif`. The two output flags are mutually
exclusive. Invalid combinations exit 64. Identity JSON uses
`rust-assay/v0.3` for all four verdicts. SARIF uses version 2.1.0. No test
producer runs in `check`.

## Source identity

A Git-backed source identity records the commit, tree, dirty state,
repository-relative source root, and `contentSha256`. The content digest binds
the sorted, root-relative encoded paths and bytes read by the actual source
scan, including ignored files. An unversioned source binds the same content and
records `kind: "unversioned"` instead of inventing a Git identity. A Git
producer failure in an existing worktree is a ToolFailure. Absolute invocation
paths and checkout roots are normalized out of canonical identity output.

Identity is evaluated before the receipt is written. Build output that is not
ignored can make a worktree dirty; the receipt must report that state rather
than hide it. A dirty Git worktree also adds missing evidence and is
Inconclusive unless a stronger finding or producer failure is present.

## Configuration identity

The configuration records the requested rule IDs, whether dependency audit was
requested, the fixed all-features/all-targets Cargo selection, and identity
schema version. A requested identity-mode Cargo audit requires the workspace
root and SHA-256 values for `Cargo.toml` and `Cargo.lock`. Local package IDs use
name, version, and workspace-relative manifest path; registry and Git package
IDs use their source, name, and version. Raw absolute Cargo IDs and library
paths remain only in the legacy compatibility view. Each rule ID is hashed as a
separate length-framed element, so comma-joined text cannot collapse rule
boundaries. Identity-mode parse and dependency diagnostics use normalized
source, manifest, and package paths in JSON and SARIF. Source and manifest
arguments are anchored lexically to the process directory and normalized for
`.` and `..` before relativizing, so mixed relative and absolute forms and
sibling working directories do not expose checkout roots. Missing paths do not
need to exist, symlink resolution is unchanged, and an absolute diagnostic
fallback is rejected.

`sourceIdentity.sourceId` and `configuration.configurationId` are SHA-256
identities of the canonical typed values, excluding the ID fields themselves.
They bind observations to inputs; they are not signatures or proof that the
caller reviewed those inputs.

## Observation identity and deduplication

Every finding in identity mode adds `observationId`, `origin`, and `evaluation`.
The observation ID hashes the rule, normalized path's encoded bytes, location,
message, origin, and evaluation. The lossy display path is not itself an
identity; distinct non-UTF-8 paths retain distinct observation IDs.

Current origins and evaluations are:

- `first-party` / `source` for the declared source directory;
- `dependency` / `package:<Cargo package ID>` for a dependency library scan.

Exact duplicates within one evaluation are removed. Identical findings from
distinct evaluations remain distinct. Cargo's current all-features/all-targets
selection is configuration, not evidence that separate compilations occurred.
Future real target evaluations must receive distinct evaluation identities.

## Validation and SARIF

`validate_identity_document` parses an identity receipt, recomputes source and
configuration IDs from their typed facts, and checks them against independent
expectations. Modified source or policy facts cannot reuse copied IDs.
Wrong-source, wrong-policy, malformed, and non-v0.3 documents are rejected.
This validation does not re-execute Git, filesystem, or Cargo evidence.

SARIF results carry the same rule, path, location, observation ID, origin, and
evaluation. Artifact URIs use `/` separators and percent-encoded path bytes.
Run properties carry source and configuration identities plus the native
missing-evidence and tool-failure reasons. Native JSON and SARIF generated from
the same observations must agree on finding count and observation IDs.

## Acceptance cases

1. Existing clean and violating JSON remains byte-identical to WP1.
2. Two independent checkout roots produce byte-identical identity JSON and SARIF
   for the same commit and invocation.
3. A synthetic origin change preserves the finding but changes its observation
   ID and prevents origin-collapsing deduplication.
4. Git and unversioned identities are explicit; dirty state is observed.
5. Wrong source, wrong policy, malformed, and legacy-schema inputs are rejected.
6. Cargo manifest and lock identities are retained when an audit is requested.
7. No absolute checkout root appears in canonical identity output.
8. All WP1 tests, formatter, strict Clippy, and locked offline build pass.
9. Local-dependency JSON and SARIF match byte for byte at unequal roots, including absolute CLI arguments.
10. Changed unversioned bytes and ignored Git source files change source identity.
11. Missing workspace roots fail closed only in identity mode; legacy metadata behavior is retained.
12. FIFO and oversized identity inputs are rejected without unbounded reads.
13. Copied source or configuration IDs cannot launder modified typed facts.
14. SARIF retains incomplete and tool-failure reasons and percent-encodes artifact URIs.

## Boundaries

WP2 does not execute tests, expand macros, resolve names/types, evaluate
conditional compilation, or prove universal precision. Git and Cargo commands
are trusted local producers. General process cancellation and scale budgets are
later work. Duplicate JSON-member rejection and a general schema migration
framework are not added in WP2.
