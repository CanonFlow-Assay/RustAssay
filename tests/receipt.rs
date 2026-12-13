use rust_assay::Verdict;

#[test]
fn all_verdict_pairs_and_process_exits_are_explicit() {
    use Verdict::{Fail, Inconclusive, Pass, ToolFailure};
    let cases = [Pass, Fail, Inconclusive, ToolFailure];
    let expected = [
        [Pass, Fail, Inconclusive, ToolFailure],
        [Fail, Fail, Fail, ToolFailure],
        [Inconclusive, Fail, Inconclusive, ToolFailure],
        [ToolFailure; 4],
    ];
    for ((left, row), exit) in cases.into_iter().zip(expected).zip(0..4) {
        assert_eq!(left.exit_code(), exit);
        for (right, result) in cases.into_iter().zip(row) {
            assert_eq!(left.combine(right), result);
            for last in cases {
                assert_eq!(
                    left.combine(right).combine(last),
                    left.combine(right.combine(last))
                );
            }
        }
    }
}

#[test]
fn legacy_renderers_preserve_v01_fields_and_escape_strings() {
    use rust_assay::{
        DependencyAudit, DependencyPackage, Finding, render_json, render_json_with_audit,
        render_json_with_gaps,
    };
    use std::path::Path;

    let root = Path::new("d");
    assert_eq!(
        render_json(root, 1, &[]),
        r#"{"schemaVersion":"rust-assay/v0.1","root":"d","scannedFiles":1,"verdict":"Pass","findings":[]}"#
    );
    assert_eq!(
        render_json(root, 0, &[]),
        r#"{"schemaVersion":"rust-assay/v0.1","root":"d","scannedFiles":0,"verdict":"Inconclusive","findings":[],"missingEvidence":["No supported source files were scanned."]}"#
    );
    let gaps = ["z".into(), "a".into(), "a".into()];
    assert_eq!(
        render_json_with_gaps(root, 0, &[], &gaps),
        r#"{"schemaVersion":"rust-assay/v0.1","root":"d","scannedFiles":0,"verdict":"Inconclusive","findings":[],"missingEvidence":["a","z"]}"#
    );
    let audit = DependencyAudit {
        manifest: "m".into(),
        packages: vec![DependencyPackage {
            id: "p".into(),
            library: "lib.rs".into(),
            features: vec!["f".into()],
            declares_no_std: None,
        }],
    };
    let mut finding = Finding {
        rule_id: "RSA-F006",
        path: "café.rs".into(),
        line: 4,
        column: 1,
        message: "a\n\"b\"\\",
    };
    assert_eq!(
        render_json_with_audit(root, 1, &[finding.clone()], &gaps, Some(&audit)),
        r#"{"schemaVersion":"rust-assay/v0.1","root":"d","scannedFiles":1,"verdict":"Fail","findings":[{"ruleId":"RSA-F006","path":"café.rs","line":4,"column":1,"message":"a\n\"b\"\\"}],"missingEvidence":["a","z"],"dependencyAudit":{"manifest":"m","packages":[{"declaresNoStd":null,"features":["f"],"id":"p","library":"lib.rs"}]}}"#
    );

    // A caller-supplied identifier must stay data, even with embedded JSON syntax.
    finding.rule_id = "quote\"\n";
    let raw = render_json(Path::new("a\0\t"), 1, &[finding]);
    let value: serde_json::Value = serde_json::from_str(&raw).expect("well-formed JSON");
    assert_eq!(value["root"], "a\0\t");
    assert_eq!(value["findings"][0]["ruleId"], "quote\"\n");
}

#[test]
fn conflicting_outcomes_preserve_failures_and_distinct_gaps() {
    let findings = rust_assay::inspect("x.rs", "fn f(){todo!()}").expect("fixture");
    let gaps = ["missing".into(), "missing".into()];
    let errors = ["bad stream".into(), "bad stream".into()];
    let receipt = rust_assay::CheckReceipt::new(
        std::path::Path::new("d"),
        1,
        &findings,
        &gaps,
        None,
        &errors,
    );
    assert_eq!(receipt.verdict(), Verdict::ToolFailure);
    assert_eq!(
        serde_json::to_string(&receipt).expect("receipt"),
        r#"{"schemaVersion":"rust-assay/v0.2","root":"d","scannedFiles":1,"verdict":"ToolFailure","findings":[{"ruleId":"RSA-F002","path":"x.rs","line":1,"column":8,"message":"Domain code does not terminate control flow with panic macros"}],"missingEvidence":["missing"],"toolFailures":["bad stream"]}"#
    );
}

fn cli(arguments: &[&str]) -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_rust-assay"));
    command.args(arguments);
    command
}

#[test]
fn check_usage_is_outside_the_verdict_domain() {
    for args in [
        &["check"][..],
        &["check", ".", "--unknown"],
        &["check", ".", "--check-deps"],
        &["check", ".", "--check-deps", "--json"],
    ] {
        let result = cli(args).output().expect("CLI");
        assert_eq!(result.status.code(), Some(64));
        assert!(result.stdout.is_empty());
    }
}

#[test]
fn check_json_and_plain_text_share_the_same_exit() {
    let cases = [
        (
            "examples/clean/src/domain",
            0,
            "Pass",
            "Pass: 1 Rust files scanned.",
        ),
        ("examples/violations/src/domain", 1, "Fail", "RSA-F001"),
        (
            "eng",
            2,
            "Inconclusive",
            "Inconclusive: No supported source files were scanned.",
        ),
    ];
    for (root, exit, verdict, message) in cases {
        let plain = cli(&["check", root]).output().expect("text");
        let json = cli(&["check", root, "--json"]).output().expect("json");
        assert_eq!(plain.status.code(), Some(exit));
        assert_eq!(plain.status.code(), json.status.code());
        assert!(String::from_utf8_lossy(&plain.stdout).contains(message));
        let receipt: serde_json::Value = serde_json::from_slice(&json.stdout).expect("receipt");
        assert_eq!(receipt["schemaVersion"], "rust-assay/v0.1");
        assert_eq!(receipt["verdict"], verdict);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn failed_receipt_publication_exits_three() {
    for args in [
        &["check", "examples/clean/src/domain", "--json"][..],
        &["check", "eng"],
    ] {
        let sink = std::fs::File::options()
            .write(true)
            .open("/dev/full")
            .expect("failed writer");
        let result = cli(args).stdout(sink).output().expect("CLI");
        assert_eq!(result.status.code(), Some(3));
        assert!(String::from_utf8_lossy(&result.stderr).contains("write check receipt"));
    }
}

#[cfg(unix)]
#[test]
fn legacy_control_escapes_and_lossy_paths_are_byte_stable() {
    use rust_assay::{DependencyAudit, Finding, render_json_with_audit};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    let path = Path::new(std::ffi::OsStr::from_bytes(b"x\x08\x0c\x7f\xc2\x85\xff"));
    let finding = Finding {
        rule_id: "RSA-F006",
        path: path.into(),
        line: 1,
        column: 1,
        message: "line\u{c}",
    };
    let audit = DependencyAudit {
        manifest: "x\u{c}".into(),
        packages: vec![],
    };
    assert_eq!(
        render_json_with_audit(path, 1, &[finding], &["a\u{8}".into()], Some(&audit)),
        r#"{"schemaVersion":"rust-assay/v0.1","root":"x\u0008\u000c\u007f\u0085�","scannedFiles":1,"verdict":"Fail","findings":[{"ruleId":"RSA-F006","path":"x\u0008\u000c\u007f\u0085�","line":1,"column":1,"message":"line\u000c"}],"missingEvidence":["a\u0008"],"dependencyAudit":{"manifest":"x\f","packages":[]}}"#
    );
}
