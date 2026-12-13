# WP4 rule and property qualification

## Scope and baseline

WP4 starts from WP2R integration merge
`72c53d53aa867d232500e721b101f65342f059f7`. It adds tests and qualification
evidence only. RSA-F001 through RSA-F006 and their production implementation are
unchanged. The original clean and violating receipt hashes and all 62 retained
tests remain required.

The corpus uses `syn` parsing and the real CLI/Cargo dependency adapter. It does
not execute scanned application or dependency code. Clippy remains an advisory
producer, not a substitute for scanner or runtime evidence.

## Rule corpus

| Rule | Positive and adversarial examples | Negative and boundary examples | Mutation disposition |
|---|---|---|---|
| RSA-F001 | `.unwrap()`, `.expect(...)`, raw `.r#unwrap()` | `.unwrap_or_default()`, a same-named free function | One admitted observation killed by the clean form |
| RSA-F002 | `panic!`, `unreachable!`, `todo!`, `unimplemented!`, qualified `core::panic!` and three macro delimiters | A `panic` value reference; comments, strings and opaque macro tokens | One admitted observation killed by a non-terminating `Result` |
| RSA-F003 | Grouped and renamed `std::fs`, `std::net`, `std::process`, `println!`, nested macro input | `project::process`, `core::time`, comments, strings and unexpanded custom macros | One process observation killed by a non-root path |
| RSA-F004 | `std::time`, `std::env`, `std::env!`, `option_env!` and formatting variants | `core::time::Duration`, literal text and opaque macros | One ambient-time observation killed by an explicit core duration |
| RSA-F005 | Element, range and assignment indexing, spaced forms, `vec!` and assertion inputs | `.get()`, slice patterns and literal text | One direct-index observation killed by checked access |
| RSA-F006 | Direct and module-resolved dependency `std::fs` and `std::net`, grouped and renamed imports | Dependency `std::process`, `std::env`, `std::time`, core-only macros and indexing | Two real-adapter observations killed and restored |

The direct dependency profile confirms that core-only effects do not become
RSA-F006 findings. The real Cargo fixture checks dependency origin, canonical
package evaluation, `#![no_std]`, package-relative paths and absence of the
checkout root. Repeating the original audit is byte-identical. Removing both
I/O references returns Pass while leaving the declared first-party source ID
unchanged. Restoring the original dependency bytes restores the complete
original receipt and both observation identities.

## Properties and macro controls

`finite_formatting_properties_preserve_all_core_rule_ids` exhaustively executes
15 concrete variants across five core rules. The exercised set covers whitespace,
line breaks, raw identifiers, macro delimiters, leading paths, environment macros
and range indexing. No cases are filtered or discarded. These are finite
metamorphic checks, not random proof or universal semantic coverage.

Four standard-macro cases check nested RSA-F001, RSA-F002, RSA-F003, RSA-F004 and
RSA-F005 observations. An opaque custom macro retains no finding from tokens the
scanner does not interpret. Existing location and Unicode-column tests remain
mandatory.

The six positive/negative mutation pairs kill each admitted rule observation.
The dependency mutation kills two observations and restores both. No surviving
or invalid scanner mutation is claimed as coverage. Fixture authoring errors are
not scanner mutations.

## Replay

From a clean checkout, run the focused gate with a new output directory:

```sh
eng/qualify-wp4.sh ../wp4-evidence
```

The gate requires pinned Rust/Cargo 1.98.1, formatting, strict Clippy, all five
WP4 tests, a locked offline build, the original specimen hashes, and matching
native/SARIF observation identities. Both existing WP2R and WP3 gates and fresh
registered verification also remain required for integration.

## Independent held-out review

Codex must supply or execute an independently authored held-out corpus before
approval. The new WP4 tests are not represented as independently authored. The
reviewer should:

1. Include positive, negative and adversarial cases for every rule, with exact
   source locations and dependency origins where applicable.
2. Exercise aliases, macro inputs, module resolution and unsupported evidence
   without deriving expectations solely from the implementation.
3. Run unequal-root checks and compare observation IDs and dispositions.
4. Retain killed, surviving and invalid mutations separately and report any
   surprising behavior for correction or an explicit contract bound.
5. Keep Clippy, dependency metadata and executed-test evidence separate.

Approval requires that held-out result plus both full gates. No universal
precision, recall, purity or correctness claim is made.

## Limits and next work

The scanner remains lexical and does not perform name resolution, type
resolution, general macro expansion or conditional-compilation evaluation.
Names may be shadowed. Dependency metadata inspection does not establish runtime
behavior. No rule change, GitHub or crates.io action is included.

Codex reviews WP4. Arun owns integration. WP5 remains unstarted.
