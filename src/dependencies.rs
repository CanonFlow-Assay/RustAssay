use rust_assay::{
    CargoIdentity, DependencyAudit, DependencyPackage, Observation, identity_hash_file,
    relative_identity_path,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

mod sources;

enum AuditProblem {
    #[cfg(target_os = "linux")]
    Cancelled,
    Missing(String),
    Producer(String),
}

use AuditProblem::{Missing, Producer};

pub struct AuditOutcome {
    pub cancelled: bool,
    pub audit: DependencyAudit,
    pub identity_audit: DependencyAudit,
    pub identity: CargoIdentity,
    pub package_roots: BTreeMap<String, PathBuf>,
}

pub fn audit(
    root: &Path,
    manifest: PathBuf,
    identity_requested: bool,
    findings: &mut Vec<Observation>,
    gaps: &mut Vec<String>,
    failures: &mut Vec<String>,
) -> AuditOutcome {
    let manifest_hash = identity_hash_file(&manifest).ok();
    let mut identity_packages = Vec::new();
    let mut package_roots = BTreeMap::new();
    let resolution = resolved_packages(root, &manifest, identity_requested);
    #[cfg(target_os = "linux")]
    let cancelled = matches!(resolution, Err(AuditProblem::Cancelled));
    #[cfg(not(target_os = "linux"))]
    let cancelled = false;
    let (packages, identity) = match resolution {
        Ok((metadata, root_id, identity, canonical_ids)) => {
            package_roots = metadata
                .packages
                .iter()
                .filter_map(|package| {
                    let canonical = canonical_ids.get(&package.id)?;
                    let parent = package.manifest_path.parent()?.to_path_buf();
                    Some((format!("package:{canonical}"), parent))
                })
                .collect();
            let (packages, canonical_packages) = audit_packages(
                &metadata,
                &root_id,
                &canonical_ids,
                identity_requested,
                findings,
                gaps,
            );
            identity_packages = canonical_packages;
            (packages, identity)
        }
        Err(problem) => {
            let (messages, error) = match problem {
                #[cfg(target_os = "linux")]
                AuditProblem::Cancelled => (gaps, "Cargo metadata cancelled".into()),
                Missing(error) => (gaps, error),
                Producer(error) => (failures, error),
            };
            let normalized =
                identity_requested.then(|| identity_diagnostic_manifest(root, &manifest));
            let diagnostic_manifest = normalized.as_ref().unwrap_or(&manifest);
            messages.push(format!(
                "Dependency audit for {}: {error}",
                diagnostic_manifest.display()
            ));
            (Vec::new(), CargoIdentity::new(None, manifest_hash, None))
        }
    };
    AuditOutcome {
        cancelled,
        audit: DependencyAudit { manifest, packages },
        identity_audit: DependencyAudit {
            manifest: PathBuf::from("Cargo.toml"),
            packages: identity_packages,
        },
        identity,
        package_roots,
    }
}

fn identity_diagnostic_manifest(root: &Path, manifest: &Path) -> PathBuf {
    let current = std::env::current_dir().ok();
    if let (Some(root), Some(manifest)) = (
        lexical_absolute(root, current.as_deref()),
        lexical_absolute(manifest, current.as_deref()),
    ) {
        let relative = relative_identity_path(&manifest, &root);
        if !relative.is_absolute() {
            return relative;
        }
    }
    manifest
        .file_name()
        .map_or_else(|| PathBuf::from("Cargo.toml"), PathBuf::from)
}

fn lexical_absolute(path: &Path, current: Option<&Path>) -> Option<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        current?.join(path)
    };
    Some(
        absolute
            .components()
            .fold(PathBuf::new(), |mut normalized, component| {
                match component {
                    std::path::Component::CurDir => {}
                    std::path::Component::ParentDir => {
                        normalized.pop();
                    }
                    _ => normalized.push(component.as_os_str()),
                }
                normalized
            }),
    )
}

#[derive(Deserialize)]
struct Metadata {
    version: u32,
    workspace_root: Option<PathBuf>,
    packages: Vec<Package>,
    resolve: Option<Resolve>,
}

impl Metadata {
    // Never let map construction silently choose one of two producer records.
    fn validate(&self, identity_requested: bool) -> Result<(), AuditProblem> {
        if self.version != 1 {
            return Err(Producer(
                "Cargo returned an unsupported metadata version".into(),
            ));
        }
        let mut packages = BTreeSet::new();
        for package in &self.packages {
            if !packages.insert(&package.id) {
                return Err(Producer(if identity_requested {
                    "duplicate Cargo package ID".into()
                } else {
                    format!("duplicate package ID {}", package.id)
                }));
            }
        }
        if let Some(resolve) = &self.resolve {
            let mut nodes = BTreeSet::new();
            for node in &resolve.nodes {
                if !nodes.insert(&node.id) {
                    return Err(Producer(if identity_requested {
                        "duplicate Cargo resolution node ID".into()
                    } else {
                        format!("duplicate resolution node ID {}", node.id)
                    }));
                }
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Package {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    source: Option<String>,
    manifest_path: PathBuf,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    kind: Vec<String>,
    src_path: PathBuf,
}

impl Target {
    fn is_library(&self) -> bool {
        self.kind.iter().any(|kind| {
            matches!(
                kind.as_str(),
                "lib" | "rlib" | "dylib" | "staticlib" | "cdylib"
            )
        })
    }

    fn is_proc_macro(&self) -> bool {
        self.kind.iter().any(|kind| kind == "proc-macro")
    }
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Edge>,
    features: Vec<String>,
}

#[derive(Deserialize)]
struct Edge {
    pkg: String,
    dep_kinds: Vec<DepKind>,
}

#[derive(Deserialize)]
struct DepKind {
    kind: Option<String>,
}

fn resolved_packages(
    root: &Path,
    manifest: &Path,
    identity_requested: bool,
) -> Result<(Metadata, String, CargoIdentity, BTreeMap<String, String>), AuditProblem> {
    if manifest.file_name().and_then(|name| name.to_str()) != Some("Cargo.toml") {
        return Err(Missing("supply a package Cargo.toml".into()));
    }
    let manifest = manifest
        .canonicalize()
        .map_err(|error| Missing(format!("manifest unavailable ({error})")))?;
    let package_dir = manifest
        .parent()
        .ok_or_else(|| Missing("manifest needs a parent directory".into()))?;
    if !root
        .canonicalize()
        .is_ok_and(|path| path.starts_with(package_dir))
    {
        return Err(Missing(
            "the Rust source directory must be inside the selected package".into(),
        ));
    }
    let metadata = cargo_metadata(&manifest, package_dir)?;
    metadata.validate(identity_requested)?;
    let root_id = metadata
        .packages
        .iter()
        .find(|package| {
            package.manifest_path == manifest
                || package
                    .manifest_path
                    .canonicalize()
                    .is_ok_and(|path| path == manifest)
        })
        .ok_or_else(|| Missing("the manifest must identify one Cargo package".into()))?
        .id
        .clone();
    let manifest_sha256 = Some(
        identity_hash_file(&manifest)
            .map_err(|error| Missing(format!("cannot hash Cargo manifest ({error})")))?,
    );
    if !identity_requested {
        let canonical_ids = metadata
            .packages
            .iter()
            .map(|package| (package.id.clone(), package.id.clone()))
            .collect();
        let identity = CargoIdentity::new(Some(root_id.clone()), manifest_sha256, None);
        return Ok((metadata, root_id, identity, canonical_ids));
    }
    let workspace_root = metadata
        .workspace_root
        .as_ref()
        .ok_or_else(|| Missing("Cargo metadata omitted the workspace root".into()))?
        .canonicalize()
        .map_err(|error| Missing(format!("workspace root unavailable ({error})")))?;
    let lock_sha256 = Some(
        identity_hash_file(&workspace_root.join("Cargo.lock"))
            .map_err(|error| Missing(format!("cannot hash workspace Cargo.lock ({error})")))?,
    );
    let mut canonical_ids = BTreeMap::new();
    let mut distinct = BTreeSet::new();
    for package in &metadata.packages {
        let canonical = canonical_package_id(package, &workspace_root)?;
        if !distinct.insert(canonical.clone()) {
            return Err(Producer(format!(
                "Cargo packages have ambiguous canonical identity {canonical}"
            )));
        }
        canonical_ids.insert(package.id.clone(), canonical);
    }
    let canonical_root = canonical_ids
        .get(&root_id)
        .cloned()
        .ok_or_else(|| Producer("selected Cargo package has no canonical identity".into()))?;
    let identity = CargoIdentity::new(Some(canonical_root), manifest_sha256, lock_sha256);
    Ok((metadata, root_id, identity, canonical_ids))
}

fn canonical_package_id(package: &Package, workspace_root: &Path) -> Result<String, AuditProblem> {
    if package.name.is_empty() || package.version.is_empty() {
        return Err(Missing(
            "Cargo metadata omitted a package name or version".into(),
        ));
    }
    if let Some(source) = &package.source {
        return Ok(format!("{source}:{}@{}", package.name, package.version));
    }
    let manifest = package
        .manifest_path
        .canonicalize()
        .map_err(|error| Missing(format!("package manifest unavailable ({error})")))?;
    let relative = relative_identity_path(&manifest, workspace_root);
    let relative = relative
        .to_str()
        .ok_or_else(|| Missing("local Cargo package path is not UTF-8".into()))?
        .replace('\\', "/");
    Ok(format!(
        "path:{}@{}:{relative}",
        package.name, package.version
    ))
}

fn cargo_metadata(manifest: &Path, package_dir: &Path) -> Result<Metadata, AuditProblem> {
    let mut command = Command::new("cargo");
    command
        .args([
            "metadata",
            "--format-version",
            "1",
            "--frozen",
            "--all-features",
            "--manifest-path",
        ])
        .arg(manifest)
        .current_dir(package_dir);
    let (status, bytes) = metadata_output(&mut command)?;
    decode_metadata(status, &bytes)
}

#[cfg(target_os = "linux")]
fn metadata_output(command: &mut Command) -> Result<(ExitStatus, Vec<u8>), AuditProblem> {
    use std::io::ErrorKind;
    let output = crate::process::probe(command).map_err(|error| match error.kind() {
        ErrorKind::Interrupted => AuditProblem::Cancelled,
        ErrorKind::TimedOut | ErrorKind::FileTooLarge => Missing(format!("Cargo metadata {error}")),
        ErrorKind::NotFound | ErrorKind::PermissionDenied => {
            Producer(format!("could not start Cargo metadata ({error})"))
        }
        _ => Producer(format!("Cargo metadata producer failed ({error})")),
    })?;
    Ok((output.status, output.stdout))
}

#[cfg(not(target_os = "linux"))]
fn metadata_output(command: &mut Command) -> Result<(ExitStatus, Vec<u8>), AuditProblem> {
    use std::process::Stdio;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| Producer(format!("could not start Cargo metadata ({error})")))?;
    let result = read_metadata(&mut child);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(not(target_os = "linux"))]
fn read_metadata(child: &mut std::process::Child) -> Result<(ExitStatus, Vec<u8>), AuditProblem> {
    use std::{
        io::Read,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };
    const METADATA_TIMEOUT: Duration = Duration::from_secs(30);
    const MAX_METADATA_BYTES: u64 = 32 * 1024 * 1024;
    let deadline = Instant::now() + METADATA_TIMEOUT;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| Producer("Cargo metadata output is unavailable".into()))?;
    let (send, receive) = mpsc::channel();
    thread::Builder::new()
        .spawn(move || {
            let mut bytes = Vec::new();
            let result = stdout.take(MAX_METADATA_BYTES + 1).read_to_end(&mut bytes);
            let _ = send.send(result.map(|_| bytes));
        })
        .map_err(|error| Producer(format!("could not read Cargo metadata ({error})")))?;
    let bytes = receive
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => Missing("Cargo metadata timed out".into()),
            mpsc::RecvTimeoutError::Disconnected => {
                Producer("Cargo metadata reader stopped".into())
            }
        })?
        .map_err(|error| Producer(format!("could not read Cargo metadata ({error})")))?;
    if bytes.len() as u64 > MAX_METADATA_BYTES {
        return Err(Missing(
            "Cargo metadata exceeds the supported size limit".into(),
        ));
    }
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| Producer(format!("could not wait for Cargo metadata ({error})")))?
        {
            break status;
        }
        if Instant::now() >= deadline {
            return Err(Missing("Cargo metadata timed out".into()));
        }
        thread::sleep(Duration::from_millis(10));
    };
    Ok((status, bytes))
}

fn decode_metadata(status: ExitStatus, bytes: &[u8]) -> Result<Metadata, AuditProblem> {
    if status.code() == Some(101) {
        return Err(Missing(format!(
            "Cargo metadata failed ({status}); a current Cargo.lock and cached dependencies are required"
        )));
    }
    if !status.success() {
        return Err(Producer(format!(
            "Cargo metadata terminated unexpectedly ({status})"
        )));
    }
    serde_json::from_slice(bytes)
        .map_err(|error| Producer(format!("could not decode Cargo metadata ({error})")))
}

fn audit_packages(
    metadata: &Metadata,
    root: &str,
    canonical_ids: &BTreeMap<String, String>,
    identity_requested: bool,
    findings: &mut Vec<Observation>,
    gaps: &mut Vec<String>,
) -> (Vec<DependencyPackage>, Vec<DependencyPackage>) {
    let Some(resolve) = &metadata.resolve else {
        gaps.push("Cargo did not provide a resolved dependency graph.".into());
        return (Vec::new(), Vec::new());
    };
    let packages: BTreeMap<_, _> = metadata
        .packages
        .iter()
        .map(|package| (package.id.as_str(), package))
        .collect();
    let nodes: BTreeMap<_, _> = resolve
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let mut audit = sources::SourceAudit::new(findings, gaps, identity_requested);
    let mut pending = BTreeSet::from([root]);
    let mut visited = BTreeSet::new();
    let mut checked = Vec::new();
    let mut canonical_checked = Vec::new();
    while let Some(id) = pending.pop_first() {
        if !visited.insert(id) {
            continue;
        }
        let diagnostic_id = if identity_requested {
            canonical_ids.get(id).map_or("<unresolved>", String::as_str)
        } else {
            id
        };
        let Some(package) = packages.get(id) else {
            audit.gaps.push(format!(
                "Cargo metadata is missing package {diagnostic_id}."
            ));
            continue;
        };
        if id != root && package.targets.iter().any(Target::is_proc_macro) {
            continue;
        }
        let Some(node) = nodes.get(id) else {
            audit.gaps.push(format!(
                "Cargo metadata is missing dependency edges for {diagnostic_id}."
            ));
            continue;
        };
        pending.extend(
            node.deps
                .iter()
                .filter(|dep| dep.dep_kinds.iter().any(|kind| kind.kind.is_none()))
                .map(|dep| dep.pkg.as_str()),
        );
        if id == root {
            continue;
        }
        let Some(target) = package.targets.iter().find(|target| target.is_library()) else {
            audit.gaps.push(format!(
                "No Rust library target was supplied by runtime package {diagnostic_id}."
            ));
            continue;
        };
        let mut features = node.features.clone();
        features.sort_unstable();
        let Some(canonical) = canonical_ids.get(id) else {
            audit.gaps.push(format!(
                "Cargo package {diagnostic_id} has no canonical identity."
            ));
            continue;
        };
        let package_root = package
            .manifest_path
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let declares_no_std = audit.scan_library(&target.src_path, package_root, canonical);
        checked.push(DependencyPackage {
            id: id.into(),
            library: target.src_path.clone(),
            features: features.clone(),
            declares_no_std,
        });
        canonical_checked.push(DependencyPackage {
            id: canonical.clone(),
            library: relative_identity_path(&target.src_path, package_root),
            features,
            declares_no_std,
        });
    }
    checked.sort_unstable_by(|left, right| left.id.cmp(&right.id));
    canonical_checked.sort_unstable_by(|left, right| left.id.cmp(&right.id));
    (checked, canonical_checked)
}
