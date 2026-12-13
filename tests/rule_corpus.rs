use rust_assay::{Finding, inspect, inspect_dependency};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn rule_ids(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|finding| finding.rule_id).collect()
}

fn dependency_rule_ids(source: &str) -> Vec<String> {
    let syntax = syn::parse_file(source).expect("dependency syntax");
    inspect_dependency("dependency.rs", &syntax)
        .iter()
        .map(|finding| finding.rule_id.to_owned())
        .collect()
}

#[test]
fn six_rule_mutation_pairs_kill_each_admitted_observation() {
    let core_cases = [
        (
            "RSA-F001",
            "fn f() { Some(1).unwrap(); }",
            "fn f() { Some(1).unwrap_or_default(); }",
        ),
        (
            "RSA-F002",
            "fn f() { todo!(); }",
            "fn f() { let _ = Result::<(), ()>::Ok(()); }",
        ),
        (
            "RSA-F003",
            "fn f() { let _ = std::process::id(); }",
            "fn f() { let _ = project::process::id(); }",
        ),
        (
            "RSA-F004",
            "fn f() { let _ = std::time::Instant::now(); }",
            "fn f() { let _ = core::time::Duration::ZERO; }",
        ),
        (
            "RSA-F005",
            "fn f(values: &[u8], index: usize) { let _ = values[index]; }",
            "fn f(values: &[u8], index: usize) { let _ = values.get(index); }",
        ),
    ];
    for (rule, positive, negative) in core_cases {
        let admitted = inspect("mutation.rs", positive).expect("positive syntax");
        assert_eq!(rule_ids(&admitted), [rule], "{positive}");
        assert!(
            inspect("mutation.rs", negative)
                .expect("negative syntax")
                .is_empty(),
            "{negative}"
        );
    }
    assert_eq!(dependency_rule_ids("use std::fs;"), ["RSA-F006".to_owned()]);
    assert!(dependency_rule_ids("use core::time::Duration;").is_empty());
}

#[test]
fn adversarial_syntax_corpus_matches_every_rule_boundary() {
    let positives: [(&str, &[&str]); 11] = [
        ("fn f() { Some(1).r#unwrap(); }", &["RSA-F001"]),
        ("fn f() { Some(1).expect(\"present\"); }", &["RSA-F001"]),
        ("fn f() { core::panic!(\"bad\"); }", &["RSA-F002"]),
        ("fn f() { unreachable!(); }", &["RSA-F002"]),
        ("fn f() { unimplemented!(); }", &["RSA-F002"]),
        (
            "use std::{fs, net as network, process};",
            &["RSA-F003", "RSA-F003", "RSA-F003"],
        ),
        ("fn f() { println!(\"effect\"); }", &["RSA-F003"]),
        ("const MODE: &str = std::env!(\"MODE\");", &["RSA-F004"]),
        ("fn f() { let _ = option_env!(\"MODE\"); }", &["RSA-F004"]),
        (
            "fn f(v: &mut [u8], i: usize) { v[i] = v[0]; }",
            &["RSA-F005", "RSA-F005"],
        ),
        ("fn f(v: &[u8]) { let _ = &v[1..]; }", &["RSA-F005"]),
    ];
    for (source, expected) in positives {
        assert_eq!(
            rule_ids(&inspect("boundary.rs", source).expect("syntax")),
            expected,
            "{source}"
        );
    }
    for source in [
        "fn f() { unwrap(); }",
        "fn f() { let _ = panic; }",
        "use project::{fs, net, process};",
        "fn f() { custom_tokens!(println!(\"not expanded\")); }",
        "fn f() { let _ = core::time::Duration::ZERO; }",
        "fn f(v: &[u8], i: usize) { let _ = v.get(i); if let [first, ..] = v { let _ = first; } }",
        "fn f() { let _ = \".unwrap() panic!() std::fs values[0]\"; }",
    ] {
        assert!(
            inspect("boundary.rs", source).expect("syntax").is_empty(),
            "{source}"
        );
    }
    assert_eq!(
        dependency_rule_ids("use std::{fs, net as network};"),
        ["RSA-F006".to_owned(), "RSA-F006".to_owned()]
    );
    for source in [
        "use std::{process, env, time};",
        "fn f() { println!(\"core only\"); }",
        "fn f(v: &[u8], i: usize) { let _ = v[i]; }",
    ] {
        assert!(dependency_rule_ids(source).is_empty(), "{source}");
    }
}

#[test]
fn finite_formatting_properties_preserve_all_core_rule_ids() {
    let variants: [(&str, &[&str]); 5] = [
        (
            "RSA-F001",
            &[
                "fn f() { Some(1).unwrap(); }",
                "fn f() { Some(1) . r#unwrap ( ); }",
                "fn f() { Some(1)\n    .\n    unwrap\n    (\n    ); }",
            ],
        ),
        (
            "RSA-F002",
            &[
                "fn f() { panic!(\"bad\"); }",
                "fn f() { panic![\"bad\"]; }",
                "fn f() { core::panic! { \"bad\" }; }",
            ],
        ),
        (
            "RSA-F003",
            &[
                "fn f() { let _ = std::process::id(); }",
                "fn f() { let _ = std :: process :: id(); }",
                "fn f() { let _ = ::std\n    ::process\n    ::id(); }",
            ],
        ),
        (
            "RSA-F004",
            &[
                "fn f() { let _ = option_env!(\"MODE\"); }",
                "fn f() { let _ = option_env ! (\"MODE\"); }",
                "fn f() { let _ = std::time::Instant::now(); }",
            ],
        ),
        (
            "RSA-F005",
            &[
                "fn f(v: &[u8], i: usize) { let _ = v[i]; }",
                "fn f(v: &[u8], i: usize) { let _ = v [ i ]; }",
                "fn f(v: &[u8]) { let _ = &v[1..]; }",
            ],
        ),
    ];
    let mut exercised = 0;
    for (rule, sources) in variants {
        for source in sources {
            assert_eq!(
                rule_ids(&inspect("property.rs", source).expect("syntax")),
                [rule],
                "{source}"
            );
            exercised += 1;
        }
    }
    assert_eq!(exercised, 15);
}

#[test]
fn standard_macro_arguments_preserve_nested_observations() {
    let cases: [(&str, &[&str]); 4] = [
        ("fn f() { assert!(Some(1).unwrap()); }", &["RSA-F001"]),
        (
            "fn f() { let _ = format!(\"{}\", option_env!(\"MODE\")); }",
            &["RSA-F004"],
        ),
        (
            "fn f(v: &[u8], i: usize) { let _ = vec![v[i]; 2]; }",
            &["RSA-F005"],
        ),
        (
            "fn f() { panic!(\"{}\", std::process::id()); }",
            &["RSA-F002", "RSA-F003"],
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(
            rule_ids(&inspect("macro.rs", source).expect("syntax")),
            expected,
            "{source}"
        );
    }
    assert!(
        inspect(
            "macro.rs",
            "fn f(v: &[u8], i: usize) { custom_tokens!(v[i] std::env option_env!(\"MODE\")); }",
        )
        .expect("opaque macro syntax")
        .is_empty()
    );
}

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "rust-assay-wp4-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("WP4 fixture");
        Self(root)
    }

    fn write(&self, name: &str, source: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture directory");
        fs::write(path, source).expect("fixture source");
    }

    fn run(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rust-assay"))
            .current_dir(self.0.join("core"))
            .args([
                "check",
                "src",
                "--check-deps",
                "Cargo.toml",
                "--identity",
                "--json",
            ])
            .output()
            .expect("dependency audit")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn dependency_adapter_mutation_preserves_evidence_and_restored_identities() {
    let fixture = Fixture::new();
    fixture.write(
        "core/Cargo.toml",
        "[package]\nname='wp4-core'\nversion='0.0.0'\nedition='2024'\n[dependencies]\nleaf={package='wp4-leaf',path='../leaf'}\n",
    );
    fixture.write("core/src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    fixture.write(
        "leaf/Cargo.toml",
        "[package]\nname='wp4-leaf'\nversion='0.0.0'\nedition='2024'\n",
    );
    let leaf = "#![no_std]\nmod platform;\nuse std::{net, process, time};\n";
    let platform = "use std::fs;\n";
    fixture.write("leaf/src/lib.rs", leaf);
    fixture.write("leaf/src/platform.rs", platform);
    let lock = Command::new("cargo")
        .current_dir(fixture.0.join("core"))
        .args(["generate-lockfile", "--offline"])
        .output()
        .expect("generate WP4 lockfile");
    assert!(
        lock.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&lock.stdout),
        String::from_utf8_lossy(&lock.stderr)
    );

    let first = fixture.run();
    assert_eq!(first.status.code(), Some(1));
    let receipt: Value = serde_json::from_slice(&first.stdout).expect("identity receipt");
    let findings = receipt["findings"].as_array().expect("dependency findings");
    assert_eq!(findings.len(), 2);
    for finding in findings {
        assert_eq!(finding["ruleId"], "RSA-F006");
        assert_eq!(finding["origin"], "dependency");
        assert!(
            finding["evaluation"]
                .as_str()
                .expect("evaluation")
                .contains("wp4-leaf")
        );
    }
    assert_eq!(
        receipt["dependencyAudit"]["packages"][0]["declaresNoStd"],
        true
    );
    assert!(!String::from_utf8_lossy(&first.stdout).contains(fixture.0.to_str().expect("root")));
    assert_eq!(fixture.run().stdout, first.stdout);

    fixture.write(
        "leaf/src/lib.rs",
        "#![no_std]\nmod platform;\nuse std::{process, time};\n",
    );
    fixture.write("leaf/src/platform.rs", "pub fn value() -> u8 { 1 }\n");
    let killed = fixture.run();
    assert_eq!(killed.status.code(), Some(0));
    let killed_receipt: Value = serde_json::from_slice(&killed.stdout).expect("mutation receipt");
    assert_eq!(killed_receipt["findings"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        killed_receipt["sourceIdentity"]["sourceId"],
        receipt["sourceIdentity"]["sourceId"]
    );

    fixture.write("leaf/src/lib.rs", leaf);
    fixture.write("leaf/src/platform.rs", platform);
    assert_eq!(fixture.run().stdout, first.stdout);
}
