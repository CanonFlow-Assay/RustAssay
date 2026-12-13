use rust_assay::{identity_hash_file, validate_identity_document};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scope(PathBuf);

impl Scope {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "rust-assay-identity-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).expect("fresh identity scope");
        Self(root)
    }

    fn write(&self, name: &str, contents: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture directories");
        fs::write(path, contents).expect("fixture contents");
    }

    fn run(directory: &Path, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rust-assay"))
            .current_dir(directory)
            .args(arguments)
            .output()
            .expect("identity CLI")
    }

    fn git(directory: &Path, arguments: &[&str]) {
        let result = Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(arguments)
            .output()
            .expect("Git fixture command");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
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

#[test]
fn identity_output_flags_are_explicit() {
    for arguments in [
        &["check", ".", "--identity"][..],
        &["check", ".", "--identity", "--json", "--sarif"],
        &["check", ".", "--sarif"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_rust-assay"))
            .args(arguments)
            .output()
            .expect("invalid identity invocation");
        assert_eq!(output.status.code(), Some(64));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn identity_json_and_sarif_share_observation_ids_and_validate() {
    let _scope = Scope::new();
    let json_output = Scope::run(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &[
            "check",
            "examples/violations/src/domain",
            "--identity",
            "--json",
        ],
    );
    assert_eq!(json_output.status.code(), Some(1));
    let receipt = json(&json_output);
    assert_eq!(receipt["schemaVersion"], "rust-assay/v0.3");
    assert_eq!(receipt["findings"].as_array().map(Vec::len), Some(3));
    let source_id = receipt["sourceIdentity"]["sourceId"]
        .as_str()
        .expect("source ID");
    let configuration_id = receipt["configuration"]["configurationId"]
        .as_str()
        .expect("configuration ID");
    assert!(validate_identity_document(&json_output.stdout, source_id, configuration_id).is_ok());
    assert!(
        validate_identity_document(&json_output.stdout, "sha256:wrong", configuration_id).is_err()
    );
    assert!(validate_identity_document(&json_output.stdout, source_id, "sha256:wrong").is_err());

    let sarif_output = Scope::run(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &[
            "check",
            "examples/violations/src/domain",
            "--identity",
            "--sarif",
        ],
    );
    assert_eq!(sarif_output.status.code(), Some(1));
    let sarif = json(&sarif_output);
    assert_eq!(sarif["version"], "2.1.0");
    let native_ids: Vec<_> = receipt["findings"]
        .as_array()
        .expect("native findings")
        .iter()
        .map(|finding| finding["observationId"].as_str().expect("observation ID"))
        .collect();
    let sarif_ids: Vec<_> = sarif["runs"][0]["results"]
        .as_array()
        .expect("SARIF results")
        .iter()
        .map(|result| {
            result["partialFingerprints"]["observationId"]
                .as_str()
                .expect("SARIF observation ID")
        })
        .collect();
    assert_eq!(native_ids, sarif_ids);
    assert_eq!(
        sarif["runs"][0]["properties"]["sourceIdentity"]["sourceId"],
        source_id
    );
}

#[test]
fn cargo_identity_binds_manifest_and_workspace_lock() {
    let scope = Scope::new();
    scope.write(
        "Cargo.toml",
        "[package]\nname='identity-fixture'\nversion='0.0.0'\nedition='2024'\n",
    );
    scope.write("src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    let lock = Command::new("cargo")
        .current_dir(&scope.0)
        .args(["generate-lockfile", "--offline"])
        .output()
        .expect("generate fixture lock");
    assert!(lock.status.success());
    let output = Scope::run(
        &scope.0,
        &[
            "check",
            "src",
            "--check-deps",
            "Cargo.toml",
            "--identity",
            "--json",
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt = json(&output);
    let cargo = &receipt["configuration"]["cargo"];
    let package_id = cargo["packageId"].as_str().expect("Cargo package ID");
    assert!(package_id.contains("identity-fixture"));
    assert!(package_id.contains("0.0.0"));
    let expected_manifest = identity_hash_file(&scope.0.join("Cargo.toml")).expect("manifest hash");
    let expected_lock = identity_hash_file(&scope.0.join("Cargo.lock")).expect("lock hash");
    assert_eq!(cargo["manifestSha256"], expected_manifest);
    assert_eq!(cargo["lockSha256"], expected_lock);
}

#[test]
fn dependency_observations_keep_package_origin() {
    let scope = Scope::new();
    scope.write(
        "core/Cargo.toml",
        "[package]\nname='identity-core'\nversion='0.0.0'\nedition='2024'\n[dependencies]\nleaf={package='identity-leaf',path='../leaf'}\n",
    );
    scope.write("core/src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    scope.write(
        "leaf/Cargo.toml",
        "[package]\nname='identity-leaf'\nversion='0.0.0'\nedition='2024'\n",
    );
    scope.write("leaf/src/lib.rs", "use std::fs;\n");
    let lock = Command::new("cargo")
        .current_dir(scope.0.join("core"))
        .args(["generate-lockfile", "--offline"])
        .output()
        .expect("generate dependency lock");
    assert!(
        lock.status.success(),
        "{}",
        String::from_utf8_lossy(&lock.stderr)
    );
    let output = Scope::run(
        &scope.0.join("core"),
        &[
            "check",
            "src",
            "--check-deps",
            "Cargo.toml",
            "--identity",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let receipt = json(&output);
    let finding = receipt["findings"]
        .as_array()
        .and_then(|findings| findings.first())
        .expect("dependency finding");
    assert_eq!(finding["ruleId"], "RSA-F006");
    assert_eq!(finding["origin"], "dependency");
    assert!(
        finding["evaluation"]
            .as_str()
            .expect("dependency evaluation")
            .starts_with("package:")
    );
    assert!(
        finding["evaluation"]
            .as_str()
            .expect("dependency evaluation")
            .contains("identity-leaf")
    );
}

#[cfg(unix)]
#[test]
fn workspace_lock_hash_cannot_be_omitted_silently() {
    use std::os::unix::fs::PermissionsExt;

    let scope = Scope::new();
    scope.write("Cargo.toml", "");
    scope.write("src/lib.rs", "pub fn answer() -> u8 { 42 }\n");
    scope.write("cargo", "#!/bin/sh\nexec /bin/cat producer.json\n");
    fs::set_permissions(scope.0.join("cargo"), fs::Permissions::from_mode(0o700))
        .expect("fake Cargo producer");
    let package = serde_json::json!({
        "id": "core",
        "name": "core",
        "version": "0.0.0",
        "source": null,
        "manifest_path": scope.0.join("Cargo.toml"),
        "targets": []
    });
    let node = serde_json::json!({"id": "core", "deps": [], "features": []});
    let metadata = serde_json::json!({
        "version": 1,
        "workspace_root": scope.0,
        "packages": [package],
        "resolve": {"nodes": [node]}
    });
    scope.write("producer.json", &metadata.to_string());
    let output = Command::new(env!("CARGO_BIN_EXE_rust-assay"))
        .current_dir(&scope.0)
        .env("PATH", format!("{}:/usr/bin:/bin", scope.0.display()))
        .args([
            "check",
            "src",
            "--check-deps",
            "Cargo.toml",
            "--identity",
            "--json",
        ])
        .output()
        .expect("missing lock control");
    assert_eq!(output.status.code(), Some(2));
    let receipt = json(&output);
    assert!(
        receipt["missingEvidence"]
            .as_array()
            .expect("missing evidence")
            .iter()
            .any(|gap| gap
                .as_str()
                .is_some_and(|text| text.contains("cannot hash workspace Cargo.lock")))
    );
}

#[test]
fn independent_git_roots_are_byte_identical_and_dirty_is_explicit() {
    let scope = Scope::new();
    let first = scope.0.join("first");
    let second = scope.0.join("second");
    for root in [&first, &second] {
        Scope::git(
            Path::new("."),
            &[
                "clone",
                "--quiet",
                "--local",
                "--no-hardlinks",
                "--no-checkout",
                env!("CARGO_MANIFEST_DIR"),
                root.to_str().expect("clone path"),
            ],
        );
        Scope::git(root, &["checkout", "--quiet", "--detach", "HEAD"]);
    }
    let arguments = [
        "check",
        "examples/violations/src/domain",
        "--identity",
        "--json",
    ];
    let clean_first = Scope::run(&first, &arguments);
    let clean_second = Scope::run(&second, &arguments);
    assert_eq!(clean_first.status.code(), Some(1));
    assert_eq!(clean_second.status.code(), Some(1));
    assert_eq!(clean_first.stdout, clean_second.stdout);
    assert!(!String::from_utf8_lossy(&clean_first.stdout).contains(first.to_str().expect("root")));
    let clean_receipt = json(&clean_first);
    assert!(
        validate_identity_document(
            &clean_first.stdout,
            clean_receipt["sourceIdentity"]["sourceId"]
                .as_str()
                .expect("source ID"),
            clean_receipt["configuration"]["configurationId"]
                .as_str()
                .expect("configuration ID")
        )
        .is_ok()
    );

    fs::write(
        first.join("examples/violations/src/domain/order.rs"),
        "fn changed() {}\n",
    )
    .expect("dirty specimen");
    let dirty = Scope::run(&first, &arguments);
    assert_eq!(dirty.status.code(), Some(2));
    assert_eq!(json(&dirty)["sourceIdentity"]["dirty"], true);
    assert_ne!(
        json(&dirty)["sourceIdentity"]["sourceId"],
        clean_receipt["sourceIdentity"]["sourceId"]
    );
}
