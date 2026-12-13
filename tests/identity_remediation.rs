use rust_assay::validate_identity_document;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scope(PathBuf);

impl Scope {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "rust-assay-identity-remediation-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("fresh remediation scope");
        Self(root)
    }

    fn write(root: &Path, name: &str, contents: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture directories");
        fs::write(path, contents).expect("fixture contents");
    }

    fn run(directory: &Path, arguments: &[&str]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rust-assay"))
            .current_dir(directory)
            .args(arguments)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn identity CLI");
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if child.try_wait().expect("poll identity CLI").is_some() {
                return child.wait_with_output().expect("identity output");
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("identity CLI exceeded its regression deadline");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn git(root: &Path, arguments: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(arguments)
            .output()
            .expect("Git fixture");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn init_git(root: &Path) {
        fs::create_dir_all(root).expect("Git root");
        Self::git(root, &["init", "--quiet"]);
        Self::git(root, &["config", "user.name", "Identity Fixture"]);
        Self::git(root, &["config", "user.email", "identity@example.invalid"]);
    }

    fn commit(root: &Path) {
        Self::git(root, &["add", "."]);
        Self::git(root, &["commit", "--quiet", "-m", "fixture"]);
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("JSON receipt")
}

fn validate(output: &Output) {
    let receipt = json(output);
    assert!(
        validate_identity_document(
            &output.stdout,
            receipt["sourceIdentity"]["sourceId"]
                .as_str()
                .expect("source ID"),
            receipt["configuration"]["configurationId"]
                .as_str()
                .expect("configuration ID")
        )
        .is_ok()
    );
}

fn path_form_output(
    root: &Path,
    source_absolute: bool,
    manifest_absolute: bool,
    format: &str,
    identity: bool,
) -> Output {
    path_form_output_at(
        root,
        "missing/Cargo.toml",
        source_absolute,
        manifest_absolute,
        format,
        identity,
    )
}

fn path_form_output_at(
    root: &Path,
    manifest_relative: &str,
    source_absolute: bool,
    manifest_absolute: bool,
    format: &str,
    identity: bool,
) -> Output {
    let source = if source_absolute {
        root.join("src")
    } else {
        PathBuf::from("src")
    };
    let manifest = if manifest_absolute {
        root.join(manifest_relative)
    } else {
        PathBuf::from(manifest_relative)
    };
    let mut arguments = vec![
        "check",
        source.to_str().expect("source"),
        "--check-deps",
        manifest.to_str().expect("manifest"),
    ];
    if identity {
        arguments.extend(["--identity", format]);
    } else {
        arguments.push("--json");
    }
    Scope::run(root, &arguments)
}

fn producer_path_form_output(
    root: &Path,
    source_absolute: bool,
    manifest_absolute: bool,
    format: &str,
) -> Output {
    let source = if source_absolute {
        root.join("src")
    } else {
        PathBuf::from("src")
    };
    let manifest = if manifest_absolute {
        root.join("Cargo.toml")
    } else {
        PathBuf::from("Cargo.toml")
    };
    let path = std::env::join_paths(std::iter::once(root.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").expect("PATH")),
    ))
    .expect("fixture PATH");
    Command::new(env!("CARGO_BIN_EXE_rust-assay"))
        .current_dir(root)
        .env("PATH", path)
        .args([
            "check",
            source.to_str().expect("source"),
            "--check-deps",
            manifest.to_str().expect("manifest"),
            "--identity",
            format,
        ])
        .output()
        .expect("producer receipt")
}

fn assert_path_form(
    first: &Path,
    second: &Path,
    source_absolute: bool,
    manifest_absolute: bool,
    expected: i32,
) -> (Value, Value) {
    assert_path_form_with_producer(
        first,
        second,
        source_absolute,
        manifest_absolute,
        expected,
        "missing/Cargo.toml",
        false,
    )
}

fn assert_path_form_with_producer(
    first: &Path,
    second: &Path,
    source_absolute: bool,
    manifest_absolute: bool,
    expected: i32,
    manifest_relative: &str,
    producer: bool,
) -> (Value, Value) {
    let run = |root: &Path, format: &str| {
        if producer {
            producer_path_form_output(root, source_absolute, manifest_absolute, format)
        } else {
            path_form_output_at(
                root,
                manifest_relative,
                source_absolute,
                manifest_absolute,
                format,
                true,
            )
        }
    };
    let native_first = run(first, "--json");
    let native_second = run(second, "--json");
    let sarif_first = run(first, "--sarif");
    let sarif_second = run(second, "--sarif");
    for output in [&native_first, &native_second, &sarif_first, &sarif_second] {
        assert_eq!(output.status.code(), Some(expected));
        for root in [first, second] {
            assert!(
                !String::from_utf8_lossy(&output.stdout).contains(root.to_str().expect("root"))
            );
        }
    }
    assert_eq!(native_first.stdout, native_second.stdout);
    assert_eq!(sarif_first.stdout, sarif_second.stdout);
    let native = json(&native_first);
    let sarif = json(&sarif_first);
    let properties = &sarif["runs"][0]["properties"];
    let empty = Value::Array(Vec::new());
    assert_eq!(
        native.get("missingEvidence").unwrap_or(&empty),
        properties.get("missingEvidence").unwrap_or(&empty)
    );
    assert_eq!(
        native.get("toolFailures").unwrap_or(&empty),
        properties.get("toolFailures").unwrap_or(&empty)
    );
    (native, sarif)
}

#[test]
fn unversioned_content_and_absolute_paths_are_bound() {
    let scope = Scope::new();
    let first = scope.0.join("first");
    let second = scope.0.join("second");
    for root in [&first, &second] {
        Scope::write(root, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    }
    let run = |root: &Path| {
        let source = root.join("src");
        Scope::run(
            root,
            &[
                "check",
                source.to_str().expect("source path"),
                "--identity",
                "--json",
            ],
        )
    };
    let clean = run(&first);
    let same = run(&second);
    assert_eq!(clean.status.code(), Some(0));
    assert_eq!(clean.stdout, same.stdout);
    assert_eq!(json(&clean)["root"], "src");
    assert!(!String::from_utf8_lossy(&clean.stdout).contains(first.to_str().expect("root")));
    validate(&clean);

    Scope::write(&second, "src/lib.rs", "pub fn answer() -> u8 { 43 }\n");
    let changed = run(&second);
    assert_eq!(changed.status.code(), Some(0));
    assert_ne!(
        json(&clean)["sourceIdentity"]["sourceId"],
        json(&changed)["sourceIdentity"]["sourceId"]
    );
}

#[test]
fn ignored_git_inputs_change_content_identity_without_inventing_dirty_state() {
    let scope = Scope::new();
    let root = scope.0.join("repository");
    Scope::init_git(&root);
    Scope::write(&root, ".gitignore", "src/ignored.rs\n");
    Scope::write(&root, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    Scope::commit(&root);
    let arguments = ["check", "src", "--identity", "--json"];
    let before = Scope::run(&root, &arguments);
    assert_eq!(before.status.code(), Some(0));
    assert_eq!(json(&before)["scannedFiles"], 1);

    Scope::write(&root, "src/ignored.rs", "pub fn extra() -> u8 { 1 }\n");
    let after = Scope::run(&root, &arguments);
    assert_eq!(after.status.code(), Some(0));
    let receipt = json(&after);
    assert_eq!(receipt["scannedFiles"], 2);
    assert_eq!(receipt["sourceIdentity"]["dirty"], false);
    assert_ne!(
        json(&before)["sourceIdentity"]["sourceId"],
        receipt["sourceIdentity"]["sourceId"]
    );
}

fn dependency_fixture(root: &Path) {
    Scope::write(
        root,
        "core/Cargo.toml",
        "[package]\nname='identity-core'\nversion='0.0.0'\nedition='2024'\n[dependencies]\nleaf={package='identity-leaf',path='../leaf'}\n",
    );
    Scope::write(root, "core/src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    Scope::write(
        root,
        "leaf/Cargo.toml",
        "[package]\nname='identity-leaf'\nversion='0.0.0'\nedition='2024'\n",
    );
    Scope::write(root, "leaf/src/lib.rs", "use std::fs;\n");
    let lock = Command::new("cargo")
        .current_dir(root.join("core"))
        .args(["generate-lockfile", "--offline"])
        .output()
        .expect("generate dependency lock");
    assert!(lock.status.success());
}

#[test]
fn cargo_and_sarif_identities_are_independent_of_checkout_roots() {
    let scope = Scope::new();
    let first = scope.0.join("first");
    let second = scope.0.join("second");
    dependency_fixture(&first);
    dependency_fixture(&second);
    let run = |root: &Path, format: &str| {
        let source = root.join("core/src");
        let manifest = root.join("core/Cargo.toml");
        Scope::run(
            &root.join("core"),
            &[
                "check",
                source.to_str().expect("source"),
                "--check-deps",
                manifest.to_str().expect("manifest"),
                "--identity",
                format,
            ],
        )
    };
    for format in ["--json", "--sarif"] {
        let left = run(&first, format);
        let right = run(&second, format);
        assert_eq!(left.status.code(), Some(1));
        assert_eq!(left.stdout, right.stdout, "{format}");
        assert!(!String::from_utf8_lossy(&left.stdout).contains(first.to_str().expect("root")));
    }
    let native = json(&run(&first, "--json"));
    validate(&run(&first, "--json"));
    assert_eq!(native["root"], "src");
    assert_eq!(native["dependencyAudit"]["manifest"], "Cargo.toml");
    let finding = &native["findings"][0];
    assert_eq!(finding["path"], "src/lib.rs");
    assert_eq!(finding["origin"], "dependency");
    assert_eq!(
        finding["evaluation"],
        "package:path:identity-leaf@0.0.0:../leaf/Cargo.toml"
    );
    assert_eq!(
        native["dependencyAudit"]["packages"][0]["library"],
        "src/lib.rs"
    );
    let sarif = json(&run(&first, "--sarif"));
    assert_eq!(
        sarif["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "src/lib.rs"
    );
}

#[cfg(unix)]
fn fake_cargo(root: &Path, metadata: &Value) {
    use std::os::unix::fs::PermissionsExt;

    Scope::write(root, "cargo", "#!/bin/sh\nexec /bin/cat producer.json\n");
    fs::set_permissions(root.join("cargo"), fs::Permissions::from_mode(0o700))
        .expect("fake Cargo permissions");
    Scope::write(root, "producer.json", &metadata.to_string());
}

#[cfg(unix)]
fn fake_cargo_run(_scope: &Scope, root: &Path, identity: bool) -> Output {
    let path = std::env::join_paths(std::iter::once(root.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").expect("PATH")),
    ))
    .expect("fixture PATH");
    let mut command = Command::new(env!("CARGO_BIN_EXE_rust-assay"));
    command.current_dir(root).env("PATH", path).args([
        "check",
        "src",
        "--check-deps",
        "Cargo.toml",
    ]);
    if identity {
        command.args(["--identity", "--json"]);
    } else {
        command.arg("--json");
    }
    command.output().expect("fake Cargo receipt")
}

#[cfg(unix)]
#[test]
fn identity_requires_workspace_root_without_changing_legacy_behavior() {
    let scope = Scope::new();
    Scope::write(&scope.0, "Cargo.toml", "");
    Scope::write(&scope.0, "Cargo.lock", "");
    Scope::write(&scope.0, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    let package = serde_json::json!({
        "id":"core", "name":"core", "version":"0.0.0", "source":null,
        "manifest_path":scope.0.join("Cargo.toml"), "targets":[]
    });
    let node = serde_json::json!({"id":"core", "deps":[], "features":[]});
    let metadata = serde_json::json!({
        "version":1, "packages":[package], "resolve":{"nodes":[node]}
    });
    fake_cargo(&scope.0, &metadata);
    let legacy = fake_cargo_run(&scope, &scope.0, false);
    assert_eq!(
        legacy.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&legacy.stdout),
        String::from_utf8_lossy(&legacy.stderr)
    );
    let identity = fake_cargo_run(&scope, &scope.0, true);
    assert_eq!(identity.status.code(), Some(2));
    assert!(
        json(&identity)["missingEvidence"]
            .to_string()
            .contains("workspace root")
    );
}

#[cfg(unix)]
#[test]
fn nonmanifest_fifo_is_rejected_without_an_unbounded_open() {
    let scope = Scope::new();
    Scope::write(&scope.0, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    assert!(
        Command::new("mkfifo")
            .arg(scope.0.join("not-manifest"))
            .status()
            .expect("mkfifo")
            .success()
    );
    for identity in [false, true] {
        let mut arguments = vec!["check", "src", "--check-deps", "not-manifest"];
        if identity {
            arguments.extend(["--identity", "--json"]);
        }
        let output = Scope::run(&scope.0, &arguments);
        assert_eq!(output.status.code(), Some(2));
    }
}

#[test]
fn copied_ids_cannot_launder_modified_source_or_policy_facts() {
    let scope = Scope::new();
    let root = scope.0.join("repository");
    Scope::init_git(&root);
    Scope::write(&root, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    Scope::commit(&root);
    let output = Scope::run(&root, &["check", "src", "--identity", "--json"]);
    let original = json(&output);
    let source_id = original["sourceIdentity"]["sourceId"]
        .as_str()
        .expect("source ID")
        .to_owned();
    let configuration_id = original["configuration"]["configurationId"]
        .as_str()
        .expect("configuration ID")
        .to_owned();
    validate(&output);

    let mut source = original.clone();
    source["sourceIdentity"]["commitSha"] = serde_json::json!("0".repeat(40));
    assert!(
        validate_identity_document(source.to_string().as_bytes(), &source_id, &configuration_id)
            .is_err()
    );
    let mut policy = original;
    policy["configuration"]["rules"] = serde_json::json!([]);
    assert!(
        validate_identity_document(policy.to_string().as_bytes(), &source_id, &configuration_id)
            .is_err()
    );
}

#[test]
fn sarif_retains_incomplete_and_tool_failure_reasons() {
    let scope = Scope::new();
    let root = scope.0.join("repository");
    Scope::init_git(&root);
    Scope::write(&root, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    Scope::commit(&root);
    Scope::write(&root, "src/lib.rs", "pub fn answer() -> u8 { 43 }\n");
    for format in ["--json", "--sarif"] {
        let output = Scope::run(&root, &["check", "src", "--identity", format]);
        assert_eq!(output.status.code(), Some(2));
        let receipt = json(&output);
        let properties = if format == "--json" {
            &receipt
        } else {
            &receipt["runs"][0]["properties"]
        };
        assert!(
            properties["missingEvidence"]
                .as_array()
                .is_some_and(|reasons| !reasons.is_empty())
        );
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        Scope::write(&scope.0, "Cargo.toml", "");
        Scope::write(&scope.0, "Cargo.lock", "");
        Scope::write(&scope.0, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
        Scope::write(&scope.0, "cargo", "#!/bin/sh\nexit 0\n");
        fs::set_permissions(scope.0.join("cargo"), fs::Permissions::from_mode(0o700))
            .expect("fake Cargo permissions");
        let path = std::env::join_paths(std::iter::once(scope.0.clone()).chain(
            std::env::split_paths(&std::env::var_os("PATH").expect("PATH")),
        ))
        .expect("fixture PATH");
        for format in ["--json", "--sarif"] {
            let output = Command::new(env!("CARGO_BIN_EXE_rust-assay"))
                .current_dir(&scope.0)
                .env("PATH", &path)
                .args([
                    "check",
                    "src",
                    "--check-deps",
                    "Cargo.toml",
                    "--identity",
                    format,
                ])
                .output()
                .expect("ToolFailure receipt");
            assert_eq!(output.status.code(), Some(3));
            let receipt = json(&output);
            let properties = if format == "--json" {
                &receipt
            } else {
                &receipt["runs"][0]["properties"]
            };
            assert!(
                properties["toolFailures"]
                    .as_array()
                    .is_some_and(|reasons| !reasons.is_empty())
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_observations_and_sarif_uris_remain_distinct() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let scope = Scope::new();
    fs::create_dir(scope.0.join("src")).expect("source directory");
    for byte in [0x80, 0x81] {
        fs::write(
            scope
                .0
                .join("src")
                .join(OsString::from_vec(vec![byte, b'.', b'r', b's'])),
            "fn f() { value.unwrap(); }\n",
        )
        .expect("non-UTF-8 source");
    }
    fs::write(
        scope.0.join("src/with space.rs"),
        "fn f() { value.unwrap(); }\n",
    )
    .expect("spaced source");
    let native = Scope::run(&scope.0, &["check", "src", "--identity", "--json"]);
    let sarif = Scope::run(&scope.0, &["check", "src", "--identity", "--sarif"]);
    assert_eq!(native.status.code(), Some(1));
    let receipt = json(&native);
    let ids: std::collections::BTreeSet<_> = receipt["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| finding["observationId"].as_str().expect("observation ID"))
        .collect();
    assert_eq!(ids.len(), 3);
    let sarif = json(&sarif);
    let uris: Vec<_> = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .map(|result| {
            result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                .as_str()
                .expect("artifact URI")
        })
        .collect();
    assert!(uris.contains(&"with%20space.rs"));
    assert!(uris.contains(&"%80.rs"));
    assert!(uris.contains(&"%81.rs"));
}

#[test]
fn comma_joined_rules_cannot_reuse_configuration_identity() {
    let scope = Scope::new();
    Scope::write(&scope.0, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    let output = Scope::run(&scope.0, &["check", "src", "--identity", "--json"]);
    let receipt = json(&output);
    validate(&output);
    let rules = receipt["configuration"]["rules"]
        .as_array()
        .expect("registered rules")
        .iter()
        .map(|rule| rule.as_str().expect("rule ID"))
        .collect::<Vec<_>>();
    let joined = rules.join(",");
    let mut changed = receipt.clone();
    changed["configuration"]["rules"] = serde_json::json!([joined]);
    assert!(
        validate_identity_document(
            changed.to_string().as_bytes(),
            receipt["sourceIdentity"]["sourceId"]
                .as_str()
                .expect("source ID"),
            receipt["configuration"]["configurationId"]
                .as_str()
                .expect("configuration ID")
        )
        .is_err()
    );
}

#[test]
fn incomplete_identity_diagnostics_are_root_independent_in_json_and_sarif() {
    let scope = Scope::new();
    let first = scope.0.join("first");
    let second = scope.0.join("second");
    for root in [&first, &second] {
        Scope::write(root, "src/bad.rs", "fn broken( {\n");
    }
    let forms = [(false, false), (false, true), (true, false), (true, true)];
    for (source_absolute, manifest_absolute) in forms {
        let (native, _) = assert_path_form(&first, &second, source_absolute, manifest_absolute, 2);
        let reasons = native["missingEvidence"].to_string();
        assert!(reasons.contains("bad.rs"));
        assert!(reasons.contains("../missing/Cargo.toml"));
    }

    for root in [&first, &second] {
        Scope::write(root, "src/finding.rs", "fn f() { value.unwrap(); }\n");
    }
    for (source_absolute, manifest_absolute) in forms {
        let (native, sarif) =
            assert_path_form(&first, &second, source_absolute, manifest_absolute, 1);
        assert_eq!(native["findings"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            sarif["runs"][0]["results"].as_array().map(Vec::len),
            Some(1)
        );
        assert!(native["missingEvidence"].to_string().contains("bad.rs"));

        let legacy = path_form_output(&first, source_absolute, manifest_absolute, "--json", false);
        assert_eq!(legacy.status.code(), Some(1));
        let text = String::from_utf8_lossy(&legacy.stdout);
        let source = if source_absolute {
            first.join("src/bad.rs")
        } else {
            PathBuf::from("src/bad.rs")
        };
        let manifest = if manifest_absolute {
            first.join("missing/Cargo.toml")
        } else {
            PathBuf::from("missing/Cargo.toml")
        };
        assert!(text.contains(&format!("Cannot parse {}", source.display())));
        assert!(text.contains(&format!("Dependency audit for {}", manifest.display())));
    }
}

#[cfg(unix)]
#[test]
fn identity_lock_and_producer_diagnostics_cover_all_argument_bases() {
    let scope = Scope::new();
    let first = scope.0.join("first");
    let second = scope.0.join("second");
    for root in [&first, &second] {
        Scope::write(
            root,
            "Cargo.toml",
            "[package]\nname='path-fixture'\nversion='0.0.0'\nedition='2024'\n",
        );
        Scope::write(root, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    }
    let forms = [(false, false), (false, true), (true, false), (true, true)];
    for (source_absolute, manifest_absolute) in forms {
        let (native, _) = assert_path_form_with_producer(
            &first,
            &second,
            source_absolute,
            manifest_absolute,
            2,
            "Cargo.toml",
            false,
        );
        let reasons = native["missingEvidence"].to_string();
        assert!(reasons.contains("../Cargo.toml"));
        assert!(reasons.contains("Cargo metadata failed"));
    }

    for root in [&first, &second] {
        Scope::write(root, "Cargo.lock", "");
        let package = serde_json::json!({
            "id":format!("path+file://{}#path-fixture", root.display()),
            "name":"path-fixture", "version":"0.0.0", "source":null,
            "manifest_path":root.join("Cargo.toml"), "targets":[]
        });
        let node = serde_json::json!({"id":package["id"], "deps":[], "features":[]});
        let metadata = serde_json::json!({
            "version":1, "workspace_root":root,
            "packages":[package.clone(), package], "resolve":{"nodes":[node]}
        });
        fake_cargo(root, &metadata);
    }
    for (source_absolute, manifest_absolute) in forms {
        let (native, _) = assert_path_form_with_producer(
            &first,
            &second,
            source_absolute,
            manifest_absolute,
            3,
            "Cargo.toml",
            true,
        );
        let reasons = native["toolFailures"].to_string();
        assert!(reasons.contains("../Cargo.toml"));
        assert!(reasons.contains("duplicate Cargo package ID"));
    }
}

#[test]
fn nested_working_directory_normalizes_parent_diagnostic_paths() {
    let scope = Scope::new();
    let first = scope.0.join("first");
    let second = scope.0.join("second checkout");
    for root in [&first, &second] {
        Scope::write(root, "src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
        fs::create_dir(root.join("tools")).expect("sibling tools directory");
    }
    let run = |root: &Path, source_absolute: bool, manifest_absolute: bool, format: &str| {
        let source = if source_absolute {
            root.join("src")
        } else {
            PathBuf::from("../src")
        };
        let manifest = if manifest_absolute {
            root.join("missing/Cargo.toml")
        } else {
            PathBuf::from("../missing/Cargo.toml")
        };
        Scope::run(
            &root.join("tools"),
            &[
                "check",
                source.to_str().expect("source"),
                "--check-deps",
                manifest.to_str().expect("manifest"),
                "--identity",
                format,
            ],
        )
    };
    for (source_absolute, manifest_absolute) in
        [(false, false), (false, true), (true, false), (true, true)]
    {
        let native_first = run(&first, source_absolute, manifest_absolute, "--json");
        let native_second = run(&second, source_absolute, manifest_absolute, "--json");
        let sarif_first = run(&first, source_absolute, manifest_absolute, "--sarif");
        let sarif_second = run(&second, source_absolute, manifest_absolute, "--sarif");
        for output in [&native_first, &native_second, &sarif_first, &sarif_second] {
            assert_eq!(output.status.code(), Some(2));
            for root in [&first, &second] {
                assert!(
                    !String::from_utf8_lossy(&output.stdout).contains(root.to_str().expect("root"))
                );
            }
        }
        assert_eq!(native_first.stdout, native_second.stdout);
        assert_eq!(sarif_first.stdout, sarif_second.stdout);
        let native = json(&native_first);
        let sarif = json(&sarif_first);
        assert_eq!(
            native["missingEvidence"],
            sarif["runs"][0]["properties"]["missingEvidence"]
        );
        assert!(
            native["missingEvidence"]
                .to_string()
                .contains("../missing/Cargo.toml")
        );
    }
}
