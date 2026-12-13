# WP0–WP8 Gantt and evidence index

**Arun merged WP0–WP8, including WP2R.** The final integration is `80e60eb`.
The [production assessment](WP7_PRODUCTION_ASSESSMENT.md) records a scoped RustSec **Pass**.
It covers the pinned offline database and reviewed graph only.
At `2026-12-13T17:40:52Z` it becomes historical evidence.

## Review timeline

The chart shows pull requests in December 2026, India time (UTC+05:30).
Each block marks an hour touched by an open request.
The day column separates 12 and 13 December. Only the WP8 window shows seconds.
Work and reviews before opening fall outside the bars.

```text
Package               Dec  09 10 11 12 13 14 15 16 17 18 19 20 21 22 23  Open–merge
WP0  Baseline         12   ██                                            09:25–09:44
WP1  Verdicts         12   ██ ██                                         09:53–10:09
WP2  Identity         12      ██ ██                                      10:41–11:40
WP3  Verification     12         ██ ██ ██ ██ ██ ██                       11:53–16:27
WP2R Identity repair  12                     ██ ██ ██ ██                 15:07–18:02
WP4  Rules            12                              ██                 18:16–18:54
WP5  Scale            12                                 ██              19:16–19:25
WP6  Consumer         12                                 ██ ██ ██        19:54–21:04
WP7  Assessment       12                                       ██ ██ ██  21:22–23:01
WP8  Security         13         ██                                      11:25:29–11:25:51
```

The 22-second WP8 window covers integration only.
Codex submitted [#367](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-367)
at 10:08. Kimi approved the exact head in
[#368](http://localhost:3000/arun/RustAssay/pulls/9#issuecomment-368) at 10:20.
Both records appear on PR #9 before the integration request opened.

WP2 merged before the [post-merge review](http://localhost:3000/arun/RustAssay/pulls/3#issuecomment-293).
That review required five corrections. WP2R overlapped WP3. Codex rebased
the repair onto the WP3 merge. Kimi corrected the remaining findings.
Codex approved the final repair before WP4 began.

## Integration record

Every merge below has the preceding integration commit as its first parent
and the listed head as its second. Each merge tree matches its head tree.
WP0 began at `803e524`. The counts cover passing Cargo tests and
passing registered cases. A dash means no new count for that package.

| Package | Author / reviewer | Head | Merge | Cargo | Registered | Decision |
| --- | --- | --- | --- | ---: | ---: | --- |
| [WP0](http://localhost:3000/arun/RustAssay/pulls/1) | Kimi / Codex | `e1f5f73` | `dc846be` | 19 | — | Approval 66. |
| [WP1](http://localhost:3000/arun/RustAssay/pulls/2) | Codex / Kimi | `6225764` | `defb788` | 29 | — | Approval 68. |
| [WP2](http://localhost:3000/arun/RustAssay/pulls/3) | Kimi / Codex after merge | `ceec010` | `83ad4cd` | 37 | — | Changes requested in comment 293. |
| [WP3](http://localhost:3000/arun/RustAssay/pulls/4) | Codex / Kimi | `166a434` | `6397fc4` | 49 | 49 | Approval 70. |
| [WP2R](http://localhost:3000/arun/RustAssay/pulls/5) | Kimi / Codex | `d5fe402` | `72c53d5` | 62 | 62 | Approval 74. |
| [WP4](http://localhost:3000/arun/RustAssay/pulls/6) | Kimi / Codex | `6805f5a` | `c6d5174` | 67 | 67 | Approval 76. |
| [WP5](http://localhost:3000/arun/RustAssay/pulls/7) | Codex / Kimi | `0689167` | `14bb12f` | 71 | 71 | Approval 78. |
| [WP6](http://localhost:3000/arun/RustAssay/pulls/8) | Kimi / Codex | `85c728d` | `e446b79` | 71 | 71 | Approval 80. |
| [WP7](http://localhost:3000/arun/RustAssay/pulls/9) | Codex / Kimi | `c683f0d` | `a0ab4d9` | — | — | Approval 82. WP7 reused WP6 qualification. |
| [WP8](http://localhost:3000/arun/RustAssay/pulls/10) | Codex / Kimi | `167c03f` | `80e60eb` | 71 | 71 | Approval in comment 368. Arun integrated the reviewed head. |

WP7 added [held-out results](WP7_HELD_OUT.md).
WP8 repeated all five qualification gates and matched all 12 held-out reports.
Kimi independently passed 71 locked offline tests and reproduced the source audit bytes.
The final graph had zero yanked packages and zero vulnerability matches, down from three each.

## Trace an outcome

The WP7 evidence file `ledger.json` lists full Git identities, times,
review records, archive names, payload counts and SHA-256 digests.
The WP7 reconciliation checked every listed payload against its digest.
The 15 archives through WP6 contain 8,876 payload entries
across eight submissions and seven independent reviews. This count
excludes the outer manifests and includes repeated evidence.
For WP3 the reviewer recorded approval in review 70. The ledger covers only
the author archive for that request.

| Scope | Records and evidence files |
| --- | --- |
| Baseline and schema compatibility | [WP0](WP0_BASELINE.md), reviews 66 and 68, original specimen bytes |
| Identity and corrective cases | [WP2](WP2_IDENTITY_CONTRACT.md), [WP2R](WP2_IDENTITY_REMEDIATION.md), comment 293 and approval 74 |
| Source snapshots, registration and cancellation | [WP3](WP3_REQUIRED_TESTS.md), approval 70, `retained/wp3-gate/` |
| Rules, dependency mutation and independent witnesses | [WP4](WP4_RULE_QUALIFICATION.md), reviews 75 and 76 |
| Host budgets and descendant cleanup | [WP5](WP5_SCALE_PROCESS.md), approval 78, `retained/measures.tsv` |
| Consumer, rollback, lock and tar controls | [WP6](WP6_PACKAGE_CONSUMER.md), reviews 79 and 80, `retained/stages.json` and `retained/fixture-results/` |
| Historical WP7 security gaps | [WP7 security baseline](WP7_RELEASE_SECURITY.md), `retained/offline-inventory.json` and `retained/wp6-gate/security/status.json` |
| WP7 controls | `bindings.json`, `observations.json`, `held/`, `final/` and `MANIFEST.sha256` |
| WP8 security and qualification | [Integrated evidence](WP7_PRODUCTION_ASSESSMENT.md), comment 367, `security.json`, `freshness.json` and `rollback-comparison.json` |
| Independent WP8 results | Comment 368, `review-summary.json`, `cargo-test.json` and `independent-scan/independent-scan.json` |

## Remaining decisions

Arun retains authority over production admission, crates.io publication and GitHub release.
Any advisory refresh needs separate authorization. So does a claim of current security after the cutoff.
See the [handoff](RUSTASSAY_PRODUCTION_HANDOFF.md) for the decision boundaries.
