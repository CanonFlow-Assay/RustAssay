# WP7 held-out Rust sources

All three source checks returned **Fail**. The 104 observations consist of 94
index expressions and ten calls to `unwrap` or `expect`. Every reported
position matched the corresponding token in the pinned file. All five files
parsed. The receipts reported no missing evidence or producer errors.

| Cached project | Files | RSA-F001 | RSA-F005 | Total | Each exit |
| --- | ---: | ---: | ---: | ---: | ---: |
| adler2 2.0.1 | 2 | 1 | 26 | 27 | 1 |
| percent-encoding 2.3.2 | 2 | 2 | 18 | 20 | 1 |
| strsim 0.11.1 | 1 | 7 | 50 | 57 | 1 |

## What the results mean

- In adler2, `algo.rs:90` indexes both sides of an update. The two
  locations describe separate expressions. The call at `lib.rs:278`
  appears inside a conditional test module.
- In percent-encoding, `ascii_set.rs:47` indexes a mask.
  The range at `lib.rs:298` also counts as indexing. Both `unwrap` calls
  at lines 426 and 436 occur inside the test module.
- In strsim, `lib.rs:125` reads a flag by index. The message at
  `lib.rs:589` describes an earlier bounds check. The rule still reports
  the explicit `expect` call.

The checker reads conditional code without evaluating its guards. It cannot
infer whether an index is safe or an expected value can be absent. Reviewers
need the caller's intended core boundary before acting on these results.
The three samples give no estimate of defect rates, precision or recall.
They exercise only two rules with positive matches. The separate
[WP4 corpus](WP4_RULE_QUALIFICATION.md) covers the other rules.

## Input pins and procedure

I selected three cached libraries for checksum, encoding and string-distance
work before scanning. None occurs in the RustAssay lockfile. Each archive
matched its local index entry. This comparison establishes local consistency.
No index refresh or independent publisher verification occurred.

| Local archive | SHA-256 |
| --- | --- |
| `adler2-2.0.1.crate` | `320119579fcad9c21884f5c4861d16174d0e06250625266f50fe6898340abefa` |
| `percent-encoding-2.3.2.crate` | `9b4f627cb1b25917193a259e49bdad08f671f8d9708acfd5fe0a8c1455d87220` |
| `strsim-0.11.1.crate` | `7da8b5736845d9f2fcb837ea5d9e2628564b3b043a70948a3f0b778838c5fb4f` |

I copied only regular Rust files under each `src/` into two unversioned
directories with different path lengths. I checked each file digest before
and after execution. The installed WP6 binary matched both independent
package records. Its SHA-256 was
`53eec3d8c89f85f1f3a417c6f1aa8c3f40ce8c2b083350ecf2cda6a5c2e51e6c`.

For each directory I ran both forms through the WP5 service runner.
Use a new output directory for each command. The working directory contains
the versioned project folder. The variables below denote absolute paths
except for `project`, which names that folder.

```sh
"$runner" "$json_out" 32 1112 100 -- "$binary" check "$project/src" --identity --json
"$runner" "$sarif_out" 32 1112 100 -- "$binary" check "$project/src" --identity --sarif
```

No project code ran. I requested no Cargo dependency graph or tests.
The CLI treats each input as first-party source within its own check.
All 12 services finished with empty or removed control groups.
The six same-format comparisons matched byte for byte across locations.

The three source IDs differ. The configuration ID stays constant.
I compared JSON and SARIF verdicts, identities, counts, reasons, rules,
origins, evaluations, messages, coordinates and observation IDs.
The 104 unique IDs count each observation once across repeated runs.

## Evidence for review

Read `plan.json` and the three project manifests in the WP7 attachment.
Each manifest lists the archive, index digest, path, byte count and file hash.
Inspect `held/<project>/<root>/<format>/` for exact arguments, exits,
service records, raw streams and cleanup. The entries in `observations.json`
record the coordinate checks and receipt digests. See `reconciliation/stdout`
for totals. The attachment excludes third-party sources and binaries.
