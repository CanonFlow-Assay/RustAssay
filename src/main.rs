use rust_assay::{
    CheckReceipt, ConfigurationIdentity, IdentityCheckReceipt, IdentityContext, Observation,
    ObservationOrigin, RULES, SourceContentIdentity, Verdict, inspect, relative_identity_path,
};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod dependencies;
mod file_review;
mod file_review_cli;
#[cfg(target_os = "linux")]
mod process;
mod source_identity;
#[cfg(target_os = "linux")]
mod verify;

const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SOURCE_FILES: usize = 10_000;
const MAX_DEPTH: usize = 64;

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let command = arguments.next();
    #[cfg(target_os = "linux")]
    if command.as_deref() == Some(OsStr::new("verify")) {
        let args: Vec<_> = arguments.collect();
        return match args.as_slice() {
            [root, flag] if flag == "--source-id" => verify::identify(Path::new(root)),
            [root, flag, path, json] if flag == "--policy" && json == "--json" => {
                verify::run(Path::new(root), Path::new(path))
            }
            _ => {
                eprintln!("usage: rust-assay verify <package> --source-id");
                eprintln!("       rust-assay verify <package> --policy <file> --json");
                ExitCode::from(64)
            }
        };
    }
    if command.as_deref() == Some(OsStr::new("review-logic")) {
        if let (Some(path), None) = (arguments.next(), arguments.next()) {
            return file_review_cli::run(Path::new(&path));
        }
        eprintln!("usage: rust-assay review-logic <clippy-jsonl>");
        return ExitCode::from(64);
    }
    let Some(args) = command
        .filter(|name| name == "check")
        .and_then(|_| parse_check_arguments(arguments))
    else {
        eprintln!(
            "usage: rust-assay check <directory> [--json] [--check-deps <Cargo.toml>] [--identity [--json|--sarif]]"
        );
        eprintln!("       rust-assay review-logic <clippy-jsonl>");
        return ExitCode::from(64);
    };

    check(args)
}

fn check(args: Arguments) -> ExitCode {
    let Arguments {
        root,
        json,
        manifest,
        identity,
        sarif,
    } = args;
    let mut observations = Vec::new();
    let mut gaps = Vec::new();
    let mut content = SourceContentIdentity::new();
    let scanned = scan_root(&root, identity, &mut observations, &mut gaps, &mut content);
    let mut failures = Vec::new();
    let audit_outcome = manifest.map(|path| {
        dependencies::audit(
            &root,
            path,
            identity,
            &mut observations,
            &mut gaps,
            &mut failures,
        )
    });
    let audit = audit_outcome.as_ref().map(|outcome| {
        if identity {
            &outcome.identity_audit
        } else {
            &outcome.audit
        }
    });
    let verdict = if identity {
        let source = source_identity::observe(
            &root,
            content.digest(),
            audit_outcome.as_ref().is_some_and(|audit| audit.cancelled),
            &mut gaps,
            &mut failures,
        );
        if source.dirty == Some(true) {
            gaps.push("Source worktree contains tracked or untracked changes.".into());
        }
        let configuration = ConfigurationIdentity::new(
            RULES.iter().map(|rule| rule.id).collect(),
            audit_outcome.is_some(),
            audit_outcome
                .as_ref()
                .map(|outcome| outcome.identity.clone()),
        );
        let observations = normalize_observations(observations, &root, audit_outcome.as_ref());
        let identity_root = PathBuf::from(&source.repository_relative_root);
        let receipt = IdentityCheckReceipt::new(
            &identity_root,
            scanned,
            &observations,
            &gaps,
            audit,
            &failures,
            IdentityContext {
                source: &source,
                configuration: &configuration,
            },
        );
        let result = if sarif {
            write_sarif(io::stdout().lock(), &receipt)
        } else {
            write_identity_json(io::stdout().lock(), &receipt)
        };
        if let Err(error) = result {
            let _ = writeln!(
                io::stderr().lock(),
                "rust-assay: could not write check receipt ({error})"
            );
            return ExitCode::from(Verdict::ToolFailure.exit_code());
        }
        receipt.verdict()
    } else {
        let mut findings: Vec<_> = observations
            .into_iter()
            .map(Observation::into_finding)
            .collect();
        findings.sort_unstable();
        findings.dedup();
        let receipt = CheckReceipt::new(&root, scanned, &findings, &gaps, audit, &failures);
        if let Err(error) = write_check(io::stdout().lock(), &receipt, json) {
            let _ = writeln!(
                io::stderr().lock(),
                "rust-assay: could not write check receipt ({error})"
            );
            return ExitCode::from(Verdict::ToolFailure.exit_code());
        }
        receipt.verdict()
    };
    ExitCode::from(verdict.exit_code())
}

fn normalize_observations(
    observations: Vec<Observation>,
    root: &Path,
    audit: Option<&dependencies::AuditOutcome>,
) -> Vec<Observation> {
    let mut normalized: Vec<_> = observations
        .into_iter()
        .map(|observation| match observation.origin {
            ObservationOrigin::FirstParty => observation.relative_to(root),
            ObservationOrigin::Dependency => {
                if let Some(package_root) =
                    audit.and_then(|outcome| outcome.package_roots.get(&observation.evaluation))
                {
                    observation.relative_to(package_root)
                } else {
                    observation
                }
            }
        })
        .collect();
    normalized.sort_unstable();
    normalized.dedup();
    normalized
}

fn write_check(mut out: impl Write, receipt: &CheckReceipt<'_>, json: bool) -> io::Result<()> {
    if json {
        receipt.write_json(&mut out)?;
        writeln!(out)?;
    } else {
        match receipt.verdict() {
            Verdict::Pass => {
                writeln!(out, "Pass: {} Rust files scanned.", receipt.scanned_files())?;
            }
            Verdict::Inconclusive => {
                writeln!(
                    out,
                    "Inconclusive: {}",
                    receipt.missing_evidence().join("; ")
                )?;
            }
            Verdict::Fail | Verdict::ToolFailure => {
                for failure in receipt.tool_failures() {
                    writeln!(out, "ToolFailure: {failure}")?;
                }
                for finding in receipt.findings() {
                    writeln!(
                        out,
                        "{}:{}:{} {} {}",
                        finding.path.display(),
                        finding.line,
                        finding.column,
                        finding.rule_id,
                        finding.message
                    )?;
                }
                for gap in receipt.missing_evidence() {
                    writeln!(out, "Missing evidence: {gap}")?;
                }
            }
        }
        if let Some(audit) = receipt.dependency_audit() {
            writeln!(
                out,
                "Dependency audit: {} runtime packages in {}.",
                audit.packages.len(),
                audit.manifest.display()
            )?;
        }
    }
    out.flush()
}

fn write_identity_json(mut out: impl Write, receipt: &IdentityCheckReceipt<'_>) -> io::Result<()> {
    receipt.write_json(&mut out)?;
    writeln!(out)?;
    out.flush()
}

fn write_sarif(mut out: impl Write, receipt: &IdentityCheckReceipt<'_>) -> io::Result<()> {
    receipt.write_sarif(&mut out)?;
    writeln!(out)?;
    out.flush()
}

fn scan_root(
    root: &Path,
    identity: bool,
    findings: &mut Vec<Observation>,
    gaps: &mut Vec<String>,
    content: &mut SourceContentIdentity,
) -> usize {
    let files = match rust_files(root) {
        Ok(files) => files,
        Err(error) => {
            eprintln!("rust-assay: {error}");
            gaps.push("Source scope is missing, unreadable or unsupported.".into());
            content.incomplete();
            return 0;
        }
    };

    // An independent audit gap must not hide an empty source directory.
    if files.is_empty() {
        gaps.push("No supported source files were scanned.".into());
    }
    let mut scanned = 0;
    let mut total_bytes = 0;
    for file in &files {
        let mut bytes = Vec::new();
        let limit = MAX_FILE_BYTES.min(MAX_TOTAL_BYTES - total_bytes);
        match fs::File::open(file).and_then(|input| input.take(limit + 1).read_to_end(&mut bytes)) {
            Ok(_) => {
                total_bytes += bytes.len() as u64;
                if bytes.len() as u64 > MAX_FILE_BYTES || total_bytes > MAX_TOTAL_BYTES {
                    let (kind, ceiling) = if bytes.len() as u64 > MAX_FILE_BYTES {
                        ("per-file", MAX_FILE_BYTES)
                    } else {
                        ("aggregate", MAX_TOTAL_BYTES)
                    };
                    eprintln!(
                        "rust-assay: {} exceeds the {kind} source limit of {ceiling} bytes",
                        file.display()
                    );
                    gaps.push("Source bytes exceed the supported scope limit.".into());
                    content.incomplete();
                    break;
                }
                if let Ok(relative) = file.strip_prefix(root) {
                    content.record(relative, &bytes);
                } else {
                    content.incomplete();
                }
                match String::from_utf8(bytes) {
                    Ok(source) => match inspect(file, &source) {
                        Ok(observed) => {
                            findings.extend(observed.into_iter().map(Observation::first_party));
                            scanned += 1;
                        }
                        Err(error) => {
                            let location = error.span().start();
                            let path = if identity {
                                relative_identity_path(file, root)
                            } else {
                                file.clone()
                            };
                            gaps.push(format!(
                                "Cannot parse {} at {}:{} ({error}).",
                                path.display(),
                                location.line,
                                location.column + 1
                            ));
                        }
                    },
                    Err(_) => gaps.push("Source could not be read as UTF-8.".into()),
                }
            }
            Err(error) => {
                eprintln!("rust-assay: cannot read {}: {error}", file.display());
                gaps.push("Source could not be read as UTF-8.".into());
                content.incomplete();
            }
        }
    }
    scanned
}

struct Arguments {
    root: PathBuf,
    json: bool,
    manifest: Option<PathBuf>,
    identity: bool,
    sarif: bool,
}

fn parse_check_arguments(mut arguments: impl Iterator<Item = OsString>) -> Option<Arguments> {
    let root = PathBuf::from(arguments.next()?);
    let mut json = false;
    let mut sarif = false;
    let mut identity = false;
    let mut manifest = None;
    while let Some(argument) = arguments.next() {
        if argument == "--json" {
            json = true;
        } else if argument == "--sarif" {
            sarif = true;
        } else if argument == "--identity" {
            identity = true;
        } else if argument == "--check-deps" && manifest.is_none() {
            let path = arguments.next()?;
            if path == "--json"
                || path == "--check-deps"
                || path == "--identity"
                || path == "--sarif"
            {
                return None;
            }
            manifest = Some(PathBuf::from(path));
        } else {
            return None;
        }
    }
    if json == sarif && identity {
        return None;
    }
    if sarif && !identity {
        return None;
    }
    Some(Arguments {
        root,
        json,
        manifest,
        identity,
        sarif,
    })
}

fn rust_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    if root.is_relative() {
        env::current_dir().map_err(|error| io::Error::other(format!(
            "cannot resolve working directory ({error}). Use an absolute source path or change directory."
        )))?;
    }
    for ancestor in root.ancestors() {
        if !ancestor.as_os_str().is_empty()
            && fs::symlink_metadata(ancestor)?.file_type().is_symlink()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Source root/ancestor is a symbolic link.",
            ));
        }
    }
    let mut files = Vec::new();
    visit(root, &mut files, 0)?;
    files.sort();
    Ok(files)
}

fn visit(directory: &Path, files: &mut Vec<PathBuf>, depth: usize) -> std::io::Result<()> {
    if depth > MAX_DEPTH {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Source depth exceeds the supported limit of {MAX_DEPTH}."),
        ));
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Symbolic links make source scope incomplete.",
            ));
        }
        if kind.is_dir() {
            visit(&path, files, depth + 1)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            if !kind.is_file() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "Declare regular source files.",
                ));
            }
            files.push(path);
            if files.len() > MAX_SOURCE_FILES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("Source file count exceeds the supported limit of {MAX_SOURCE_FILES}."),
                ));
            }
        }
    }
    Ok(())
}
