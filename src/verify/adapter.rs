//! Stable Cargo build messages locate freshly built test programs.
//! libtest is invoked directly. No unstable libtest JSON mode or shell.
use super::inputs::{encode, read_regular};
use super::process::{Stop, Supervisor};
use rust_assay::verification::{Kind, Policy, Required, Status, parse_result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type Targets = BTreeMap<(Kind, String), Artifact>;
pub struct Artifact {
    pub path: PathBuf,
    pub digest: String,
    pub listing_run: usize,
    pub listed: BTreeSet<String>,
}

pub fn version(supervisor: &mut Supervisor, root: &Path, program: &str) -> Result<String, Stop> {
    let (code, text) = supervisor.run(Command::new(program).current_dir(root).arg("--version"))?;
    if code != 0 || text.lines().count() != 1 || !text.starts_with(&format!("{program} 1.98.1 ")) {
        return Err(Stop::Fault(format!(
            "unexpected {program} producer version"
        )));
    }
    Ok(text.trim_end().to_owned())
}

#[derive(Deserialize)]
#[serde(tag = "reason", rename_all = "kebab-case")]
enum CargoEvent {
    CompilerArtifact {
        target: Target,
        manifest_path: PathBuf,
        package_id: String,
        profile: Profile,
        executable: Option<PathBuf>,
        fresh: bool,
    },
    BuildFinished {
        success: bool,
    },
    CompilerMessage,
    BuildScriptExecuted,
}
#[derive(Deserialize)]
struct Profile {
    test: bool,
}
#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
    src_path: PathBuf,
}

fn executable_hash(path: &Path) -> Result<String, Stop> {
    Ok(encode(&Sha256::digest(read_regular(
        path,
        256 * 1024 * 1024,
    )?)))
}

fn measured(root: &Path, path: &Path) -> bool {
    path.canonicalize().is_ok_and(|actual| {
        actual.starts_with(root)
            && !actual.starts_with(root.join("target"))
            && !actual.starts_with(root.join(".git"))
    })
}

fn messages(output: &str, root: &Path, dir: &Path, code: i32) -> Result<Targets, Stop> {
    let mut found = Targets::new();
    let mut completed = None;
    for line in output.lines() {
        if completed.is_some() {
            return Err(Stop::Fault("extra Cargo records after completion".into()));
        }
        let event: CargoEvent = serde_json::from_str(line)
            .map_err(|e| Stop::Fault(format!("invalid Cargo event ({e})")))?;
        match event {
            CargoEvent::CompilerArtifact {
                target,
                manifest_path,
                package_id,
                profile,
                executable,
                fresh,
            } => {
                if package_id.starts_with("path+")
                    && (!measured(root, &manifest_path) || !measured(root, &target.src_path))
                {
                    return Err(Stop::Missing(
                        "local build input outside measured package".into(),
                    ));
                }
                if manifest_path != root.join("Cargo.toml") || !profile.test {
                    continue;
                }
                let Some(path) = executable else { continue };
                if fresh
                    || !path.is_absolute()
                    || !path.canonicalize()?.starts_with(dir)
                    || !measured(root, &target.src_path)
                    || !package_id.starts_with("path+file:")
                {
                    return Err(Stop::Fault("stale or wrong-source test executable".into()));
                }
                let kind = match target.kind.first().map(String::as_str) {
                    Some("lib") => Kind::Lib,
                    Some("bin") => Kind::Bin,
                    Some("test") => Kind::Test,
                    _ => return Err(Stop::Fault("unexpected Cargo test target".into())),
                };
                let digest = executable_hash(&path)?;
                if found
                    .insert(
                        (kind, target.name),
                        Artifact {
                            path,
                            digest,
                            listing_run: 0,
                            listed: BTreeSet::new(),
                        },
                    )
                    .is_some()
                {
                    return Err(Stop::Fault("duplicate Cargo test executable".into()));
                }
            }
            CargoEvent::BuildFinished { success } => completed = Some(success),
            CargoEvent::CompilerMessage | CargoEvent::BuildScriptExecuted => {}
        }
    }
    match (code, completed) {
        (0, Some(true)) => Ok(found),
        (101, Some(false) | None) => Err(Stop::Missing(
            "Cargo could not build the required targets".into(),
        )),
        _ => Err(Stop::Fault(
            "missing or contradictory Cargo completion".into(),
        )),
    }
}

pub fn compile(
    supervisor: &mut Supervisor,
    root: &Path,
    dir: &Path,
    policy: &Policy,
) -> Result<Targets, Stop> {
    require_default_harness(root)?;
    let (status, located) = supervisor.run(Command::new("cargo").current_dir(root).args([
        "locate-project",
        "--locked",
        "--offline",
        "--workspace",
        "--message-format",
        "plain",
        "--manifest-path",
        "Cargo.toml",
    ]))?;
    if status != 0 || Path::new(located.trim_end()) != root.join("Cargo.toml") {
        return Err(Stop::Missing(
            "expected a package with its own workspace lock".into(),
        ));
    }
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args([
            "test",
            "--locked",
            "--offline",
            "--no-run",
            "--message-format=json",
            "--target-dir",
        ])
        .arg(dir)
        .args([
            "--manifest-path",
            "Cargo.toml",
            "--package",
            &policy.package,
        ]);
    let mut seen = BTreeSet::new();
    for test in &policy.required {
        let (kind, target) = (test.kind, &test.target);
        if !seen.insert((kind, target)) {
            continue;
        }
        match kind {
            Kind::Lib => command.arg("--lib"),
            Kind::Test => command.arg("--test").arg(target),
            Kind::Bin => command.arg("--bin").arg(target),
        };
    }
    let (code, stream) = supervisor.run(&mut command)?;
    let mut artifacts = messages(&stream, root, dir, code)?;
    for artifact in artifacts.values_mut() {
        artifact.listing_run = supervisor.runs.len();
        let (code, text) = supervisor.run(
            Command::new(&artifact.path)
                .current_dir(root)
                .args(["--list", "--format", "terse", "--color", "never"]),
        )?;
        if code != 0 {
            return Err(Stop::Fault("test discovery failed".into()));
        }
        for line in text.lines() {
            let name = line
                .strip_suffix(": test")
                .ok_or_else(|| Stop::Fault("malformed test discovery record".into()))?;
            if name.is_empty() || !artifact.listed.insert(name.to_owned()) {
                return Err(Stop::Fault("duplicate or empty discovered test".into()));
            }
        }
    }
    Ok(artifacts)
}

// Cargo's stable artifact records do not distinguish harness=false from
// libtest. Accept only the implicit harness subset. A literal setting is
// unsupported even if it appears to select the default. Escaped TOML keys
// are also outside this deliberately conservative manifest check.
fn require_default_harness(root: &Path) -> Result<(), Stop> {
    let data = read_regular(&root.join("Cargo.toml"), crate::MAX_FILE_BYTES)?;
    let manifest = std::str::from_utf8(&data)
        .map_err(|_| Stop::Missing("invalid manifest encoding".into()))?;
    if manifest.contains(r"\u") || manifest.contains(r"\U") || manifest.contains(r"\x") {
        return Err(Stop::Missing(
            "escaped manifest keys are unsupported".into(),
        ));
    }
    if manifest.match_indices("harness").any(|(i, _)| {
        manifest.get(i + "harness".len()..).is_some_and(|tail| {
            tail.trim_start_matches(['\'', '"'])
                .trim_start()
                .starts_with('=')
        })
    }) {
        return Err(Stop::Fault(
            "explicit harness configuration is not a registered producer".into(),
        ));
    }
    Ok(())
}

pub fn execute(
    supervisor: &mut Supervisor,
    root: &Path,
    artifact: &Artifact,
    test: &Required,
) -> Result<Status, Stop> {
    if executable_hash(&artifact.path)? != artifact.digest {
        return Err(Stop::Fault("test executable changed after build".into()));
    }
    let (code, output) = supervisor.run(Command::new(&artifact.path).current_dir(root).args([
        "--exact",
        &test.name,
        "--format",
        "pretty",
        "--color",
        "never",
        "--test-threads",
        "1",
    ]))?;
    let listed = artifact.listed.contains(&test.name);
    let filtered = artifact.listed.len() - usize::from(listed);
    let status = parse_result(&output, &test.name, code, filtered)
        .map_err(|reason| Stop::Fault(reason.into()))?;
    if (status == Status::Missing) == listed {
        return Err(Stop::Fault("discovery and test execution disagree".into()));
    }
    Ok(status)
}
