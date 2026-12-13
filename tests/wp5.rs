#![cfg(target_os = "linux")]

use nix::sys::signal::{Signal, kill};
use nix::unistd::{Pid, mkdtemp};
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let root = mkdtemp("/tmp/rust-assay-scale-XXXXXX").expect("fresh root");
        fs::create_dir(root.join("src")).expect("source");
        fs::write(root.join("src/lib.rs"), "fn clean() {}").expect("code");
        fs::write(root.join("Cargo.toml"), "").expect("manifest");
        Self(root)
    }

    fn check(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rust-assay"));
        cmd.current_dir(&self.0).args(["check", "src", "--json"]);
        cmd
    }

    fn producer(&self, program: &str, body: &str) -> Command {
        let path = self.0.join(program);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("stub");
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("executable");
        let mut cmd = self.check();
        cmd.env("PATH", &self.0);
        if program == "cargo" {
            cmd.args(["--check-deps", "Cargo.toml"]);
        } else {
            cmd.arg("--identity");
        }
        cmd
    }

    fn detached_pid(&self) -> i32 {
        fs::read_to_string(self.0.join("pid"))
            .expect("child started")
            .trim()
            .parse()
            .expect("child PID")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn receipt(output: &Output, code: i32) -> Value {
    let result: Value = serde_json::from_slice(&output.stdout).expect("receipt");
    assert_eq!(output.status.code(), Some(code), "{result}");
    result
}

const DETACH: &str = r"
/usr/bin/setsid /bin/sh -c 'echo $$ > pid; exec /bin/sleep 8' </dev/null >/dev/null 2>&1 &
while [ ! -s pid ]; do /bin/sleep 0.01; done
";

#[test]
fn successful_metadata_with_a_detached_survivor_is_a_producer_fault() {
    let f = Fixture::new();
    let valid = serde_json::json!({"version":1,
        "packages":[{"id":"core","manifest_path":f.0.join("Cargo.toml"),"targets":[]}],
        "resolve":{"nodes":[{"id":"core","deps":[],"features":[]}]}});
    let output = f
        .producer("cargo", &format!("{DETACH}\necho '{valid}'"))
        .output()
        .expect("audit");
    let pid = f.detached_pid();
    let r = receipt(&output, 3);
    assert!(r["toolFailures"].to_string().contains("descendants"), "{r}");
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
}

#[test]
fn cancelled_identity_probe_cannot_fall_back_to_an_unversioned_pass() {
    for program in ["git", "cargo"] {
        cancel_probe(program);
    }
}

fn cancel_probe(program: &str) {
    let f = Fixture::new();
    let mut command = f.producer(program, &format!("{DETACH}\nexec /bin/sleep 8"));
    if program == "cargo" {
        f.producer("git", "echo launched > late-git; exit 128");
        command.arg("--identity");
    }
    let mut child = command.stdout(Stdio::piped()).spawn().expect("identity");
    let start = Instant::now();
    while !f.0.join("pid").metadata().is_ok_and(|m| m.len() > 0) {
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(child.try_wait().expect("wait").is_none());
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid = f.detached_pid();
    kill(
        Pid::from_raw(i32::try_from(child.id()).expect("pid")),
        Signal::SIGTERM,
    )
    .expect("terminate");
    let output = child.wait_with_output().expect("cancelled identity");
    assert!(
        !f.0.join("late-git").exists(),
        "started Git after cancellation"
    );
    let r = receipt(&output, 2);
    assert!(
        r["missingEvidence"].to_string().contains("cancelled"),
        "{r}"
    );
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
}

#[test]
fn single_file_byte_ceiling_is_inclusive_and_identified_on_overflow() {
    let f = Fixture::new();
    let path = f.0.join("src/lib.rs");
    fs::write(&path, vec![b' '; 4 * 1024 * 1024]).expect("at limit");
    let output = f.check().output().expect("accepted scan");
    assert_eq!(receipt(&output, 0)["scannedFiles"], 1);
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .expect("open")
        .set_len(4 * 1024 * 1024 + 1)
        .expect("one byte over");
    let output = f.check().output().expect("rejected scan");
    assert_eq!(receipt(&output, 2)["scannedFiles"], 0);
    let details = String::from_utf8_lossy(&output.stderr);
    assert!(
        details.contains("lib.rs") && details.contains("4194304"),
        "{details}"
    );
}

#[test]
fn deleted_working_directory_distinguishes_relative_and_absolute_sources() {
    let f = Fixture::new();
    for (source, expected) in [(PathBuf::from("."), 2), (f.0.join("src"), 0)] {
        let cwd = f.0.join("gone");
        fs::create_dir(&cwd).expect("empty directory");
        let result = Command::new("/bin/sh")
            .current_dir(&cwd)
            .args([
                "-c",
                r#"/bin/rmdir "$1" && exec "$2" check "$3" --json"#,
                "fixture",
            ])
            .arg(&cwd)
            .arg(env!("CARGO_BIN_EXE_rust-assay"))
            .arg(&source)
            .output()
            .expect("deleted working directory");
        receipt(&result, expected);
        if expected == 2 {
            let diagnostic = String::from_utf8_lossy(&result.stderr);
            assert!(diagnostic.contains("working directory"), "{diagnostic}");
        }
    }
}
