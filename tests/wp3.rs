use rust_assay::verification::{Policy, Status, parse_result};

#[test]
fn summary_alone_or_a_conflicting_test_is_not_execution_evidence() {
    let proof = "running 1 test\ntest wanted ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s";
    assert_eq!(parse_result(proof, "wanted", 0, 3), Ok(Status::Passed));
    for bad in [
        proof.replace("wanted", "unrelated"),
        proof.replace("1 passed", "0 passed"),
        format!("{proof}\n{proof}"),
        proof.replace("test wanted ... ok\n", ""),
        proof.replace("1 test", "2 tests"),
        format!("{proof}\ntrailing"),
        proof.replace("0 ignored", "1 ignored"),
        proof.replace("3 filtered", "4 filtered"),
    ] {
        assert!(parse_result(&bad, "wanted", 0, 3).is_err(), "{bad}");
    }
    assert!(parse_result(proof, "wanted", 101, 3).is_err());
}

#[test]
fn policy_rejects_unregistered_commands_and_duplicate_or_empty_obligations() {
    let test = serde_json::json!({"kind":"test","target":"integration","name":"orders::valid"});
    let policy = serde_json::json!({
        "schemaVersion":"rust-assay/tests/v1","producer":"cargo-libtest","source":"src","package":"orders",
        "sourceId":format!("sha256:{}", "1".repeat(64)), "timeoutMs":30000,"required":[test]
    });
    assert!(Policy::parse(policy.to_string().as_bytes()).is_ok());
    for (field, value) in [
        ("producer", serde_json::json!("arbitrary")),
        ("argv", serde_json::json!(["sh"])),
        ("required", serde_json::json!([])),
        ("required", serde_json::json!([test, test])),
        ("source", serde_json::json!("../other")),
        ("timeoutMs", serde_json::json!(0)),
        ("package", serde_json::json!("--all")),
        ("sourceId", serde_json::json!("missing")),
    ] {
        let mut invalid = policy.clone();
        invalid[field] = value;
        assert!(
            Policy::parse(invalid.to_string().as_bytes()).is_err(),
            "{field}"
        );
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use serde_json::Value;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let dir =
                nix::unistd::mkdtemp("/tmp/rust-assay-test-XXXXXX").expect("temporary fixture");
            let f = Self(dir);
            f.write(
                "Cargo.toml",
                "[package]\nname='sample'\nversion='1.0.0'\nedition='2024'\n",
            );
            f.write("src/lib.rs", "pub fn answer()->u8 {42}");
            f.write(
                "Cargo.lock",
                "version = 4\n[[package]]\nname = \"sample\"\nversion = \"1.0.0\"\n",
            );
            f
        }
        fn root(&self) -> PathBuf {
            self.0.join("project")
        }
        fn write(&self, path: &str, s: &str) {
            let file = self.root().join(path);
            fs::create_dir_all(file.parent().expect("parent")).expect("fixture dirs");
            fs::write(file, s).expect("fixture file");
        }
        fn cli(&self) -> Command {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_rust-assay"));
            cmd.arg("verify").arg(self.root());
            cmd
        }
        fn id(&self) -> String {
            let out = self.cli().arg("--source-id").output().expect("identify");
            assert!(out.status.success());
            let value: Value = serde_json::from_slice(&out.stdout).expect("digest JSON");
            value["sourceId"].as_str().expect("source ID").to_owned()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn source_digest_tracks_membership_and_contents_across_unequal_roots() {
        let a = Fixture::new();
        let b = Fixture::new();
        for f in [&a, &b] {
            f.write(".gitignore", "src/ignored.rs\n");
        }
        let reviewed = a.id();
        assert_eq!(reviewed, b.id());
        b.write("src/ignored.rs", "fn extra(){}");
        assert_ne!(reviewed, b.id());
        a.write("src/lib.rs", "pub fn answer()->u8 {43}");
        assert_ne!(reviewed, a.id());
        std::os::unix::fs::symlink(Path::new("lib.rs"), a.root().join("src/link.rs"))
            .expect("link");
        assert_eq!(
            a.cli()
                .arg("--source-id")
                .output()
                .expect("identify")
                .status
                .code(),
            Some(2)
        );
    }
    const CASES: &str = r#"
        #[test] fn works(){assert_eq!(sample::answer(),42);}
        #[test] fn fails(){assert_eq!(sample::answer(),0);}
        #[test] #[ignore="unsupported"] fn skipped(){}
        #[test] fn change(){std::fs::write("src/extra.rs","fn added() {}").unwrap();}
        #[test] fn hang(){
            let child=std::process::Command::new("setsid").args(["sleep","30"]).spawn().unwrap();
            std::fs::write("../ready",child.id().to_string()).unwrap();
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    "#;

    impl Fixture {
        fn register(&self, names: &[&str], timeout: u64) -> Command {
            self.write("tests/behavior.rs", CASES);
            let required: Vec<_> = names
                .iter()
                .map(|name| serde_json::json!({"kind":"test","target":"behavior","name":name}))
                .collect();
            let policy = serde_json::json!({
                "schemaVersion":"rust-assay/tests/v1","producer":"cargo-libtest",
                "package":"sample","source":"src","timeoutMs":timeout,
                "sourceId":self.id(),"required":required});
            let path = self.0.join("policy.json");
            fs::write(&path, policy.to_string()).expect("register");
            let mut cmd = self.cli();
            cmd.arg("--policy").arg(path).arg("--json");
            cmd
        }
    }

    fn receipt(cmd: &mut Command, expected: i32) -> Value {
        let out = cmd.output().expect("verification");
        assert_eq!(
            out.status.code(),
            Some(expected),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        serde_json::from_slice(&out.stdout).expect("partial or complete verification receipt")
    }

    #[test]
    fn fresh_registered_pass_requires_an_exact_named_execution() {
        let f = Fixture::new();
        let ok = receipt(&mut f.register(&["works"], 15000), 0);
        assert_eq!(ok["verdict"], "Pass");
        assert_eq!(ok["counts"]["passed"], 1);
        assert_eq!(ok["before"], ok["after"]);
        assert_eq!(ok["tests"][0]["status"], "passed");
        assert!(ok["tests"][0]["executableSha256"].is_string());
        let incomplete = receipt(&mut f.register(&["absent", "skipped"], 15000), 2);
        assert_eq!(incomplete["counts"]["passed"], 0);
        assert_eq!(incomplete["counts"]["missing"], 1);
        assert_eq!(incomplete["counts"]["ignored"], 1);
    }

    #[test]
    fn failed_test_survives_separate_missing_evidence() {
        let f = Fixture::new();
        let r = receipt(
            &mut f.register(&["works", "fails", "skipped", "absent"], 15000),
            1,
        );
        assert_eq!(r["verdict"], "Fail");
        for name in ["passed", "failed", "ignored", "missing"] {
            assert_eq!(r["counts"][name], 1);
        }
        assert_eq!(r["missingEvidence"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn source_mismatch_and_drift_leave_remaining_tests_unexecuted() {
        let f = Fixture::new();
        let mut stale = f.register(&["works"], 15000);
        f.write("src/new.rs", "fn changed() {}");
        let r = receipt(&mut stale, 2);
        assert_eq!(r["runs"], serde_json::json!([]));
        assert_eq!(r["counts"]["notRun"], 1);
        let changed = receipt(&mut f.register(&["change", "works"], 15000), 2);
        assert_eq!(changed["counts"]["passed"], 1);
        assert_eq!(changed["counts"]["notRun"], 1);
        assert_ne!(changed["before"], changed["after"]);
    }

    #[test]
    fn wrong_build_producer_and_zero_results_are_distinct() {
        let f = Fixture::new();
        let mut cmd = f.register(&["works"], 15000);
        let no_tools = f.0.join("absent");
        let invalid = receipt(cmd.env("PATH", &no_tools), 3);
        assert_eq!(invalid["verdict"], "ToolFailure");
        assert_eq!(invalid["counts"]["notRun"], 1);
        assert_eq!(invalid["runs"][0]["exit"], Value::Null);
        let missing = receipt(&mut f.register(&["unknown"], 15000), 2);
        assert_eq!(missing["verdict"], "Inconclusive");
    }

    #[test]
    fn cancellation_preserves_prior_results_and_reaps_detached_child() {
        use nix::sys::signal::{Signal, kill};
        use nix::unistd::Pid;
        use std::process::Stdio;
        use std::time::{Duration, Instant};
        let f = Fixture::new();
        let child = f
            .register(&["works", "hang", "fails"], 15000)
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn verifier");
        let ready = f.0.join("ready");
        let start = Instant::now();
        let pid = loop {
            if let Ok(pid) = fs::read_to_string(&ready)
                .unwrap_or_default()
                .parse::<u32>()
            {
                break pid;
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "child did not start"
            );
            std::thread::sleep(Duration::from_millis(15));
        };
        kill(
            Pid::from_raw(i32::try_from(child.id()).expect("pid")),
            Signal::SIGTERM,
        )
        .expect("cancel");
        let result = child.wait_with_output().expect("cancelled verifier");
        assert_eq!(result.status.code(), Some(2));
        let report: Value = serde_json::from_slice(&result.stdout).expect("partial evidence");
        for key in ["passed", "cancelled", "notRun"] {
            assert_eq!(report["counts"][key], 1);
        }
        assert!(!Path::new(&format!("/proc/{pid}")).exists());
    }

    #[test]
    fn deadline_returns_partial_evidence() {
        let f = Fixture::new();
        let r = receipt(&mut f.register(&["hang", "works"], 2500), 2);
        assert_eq!(r["counts"]["timedOut"], 1);
        assert_eq!(r["counts"]["notRun"], 1);
        let pid = fs::read_to_string(f.0.join("ready")).expect("child started");
        assert!(!Path::new(&format!("/proc/{pid}")).exists());
    }
    #[test]
    fn a_custom_harness_printing_success_is_not_a_registered_test() {
        let f = Fixture::new();
        f.write("Cargo.toml","[package]\nname='sample'\nversion='1.0.0'\nedition='2024'\n[[test]]\nname='behavior'\npath='custom.rs'\nharness=false\n");
        f.write("custom.rs",r#"fn main() {println!("running 1 test\ntest works ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s");}"#);
        let r = receipt(&mut f.register(&["works"], 15000), 3);
        assert_eq!(r["counts"]["passed"], 0);
        assert!(
            r["toolFailures"][0]
                .as_str()
                .is_some_and(|message| message.contains("harness"))
        );
    }
    #[test]
    fn mismatched_workspace_and_changed_policy_cannot_pass() {
        let f = Fixture::new();
        fs::write(
            f.0.join("Cargo.toml"),
            "[workspace]\nmembers=['project']\nresolver='3'\n",
        )
        .expect("workspace");
        let r = receipt(&mut f.register(&["works"], 15000), 2);
        assert_eq!(r["counts"]["notRun"], 1);
        assert!(
            r["missingEvidence"][0]
                .as_str()
                .is_some_and(|s| s.contains("workspace lock"))
        );
        fs::remove_file(f.0.join("Cargo.toml")).expect("reset");
        f.write(
            "build.rs",
            r#"fn main(){std::fs::write("../policy.json","{}").unwrap();}"#,
        );
        let r = receipt(&mut f.register(&["works"], 15000), 2);
        assert_eq!(r["counts"]["notRun"], 1);
        assert!(r["missingEvidence"].to_string().contains("policy"));
    }

    #[test]
    fn incomplete_or_flooding_producer_cannot_create_a_pass() {
        use std::os::unix::fs::PermissionsExt;
        let f = Fixture::new();
        let cargo = f.0.join("cargo");
        let path = std::env::join_paths(std::iter::once(f.0.clone()).chain(std::env::split_paths(
            &std::env::var_os("PATH").expect("path"),
        )))
        .expect("fixture path");
        for body in [
            "if [ \"$1\" = --version ]; then echo 'cargo 1.98.1 (fixture)'; elif [ \"$1\" = locate-project ]; then echo \"$PWD/Cargo.toml\"; else echo '{\"reason\":\"build-finished\",\"success\":true}'; fi",
            "exec /usr/bin/head -c 4500000 /dev/zero",
        ] {
            fs::write(&cargo, format!("#!/bin/sh\n{body}\n")).expect("fixture producer");
            fs::set_permissions(&cargo, fs::Permissions::from_mode(0o700)).expect("executable");
            let r = receipt(f.register(&["works"], 15000).env("PATH", &path), 3);
            assert_eq!(r["counts"]["passed"], 0);
            assert_eq!(r["counts"]["notRun"], 1);
            assert_eq!(r["toolFailures"].as_array().map(Vec::len), Some(1));
        }
    }
}
