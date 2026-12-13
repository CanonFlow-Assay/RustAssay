mod inputs;

use rust_assay::Verdict;
use serde::Serialize;
use serde_json::json;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

pub fn publish(value: &impl Serialize, verdict: Verdict) -> ExitCode {
    let mut out = io::stdout().lock();
    if serde_json::to_writer(&mut out, value).is_err()
        || writeln!(out).and_then(|()| out.flush()).is_err()
    {
        return ExitCode::from(Verdict::ToolFailure.exit_code());
    }
    ExitCode::from(verdict.exit_code())
}

pub fn identify(root: &Path) -> ExitCode {
    match inputs::snapshot(root) {
        Ok(observed) => publish(&observed, Verdict::Pass),
        Err(error) => publish(
            &json!({"missingEvidence":[error.to_string()]}),
            Verdict::Inconclusive,
        ),
    }
}

mod adapter;
use crate::process;
pub use inputs::encode;
use inputs::{Snapshot, read_regular, snapshot};
use process::{Stop, Supervisor, now};
use rust_assay::{
    CheckReceipt, Observation,
    verification::{Policy, Required, Status},
};
use sha2::{Digest, Sha256};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TestRecord {
    #[serde(flatten)]
    required: Required,
    status: Status,
    executable_sha256: Option<String>,
    listing_run: Option<usize>,
    run_index: Option<usize>,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    required: usize,
    passed: usize,
    failed: usize,
    ignored: usize,
    missing: usize,
    not_run: usize,
    invalid: usize,
    timed_out: usize,
    cancelled: usize,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Observations {
    policy_sha256: Option<String>,
    policy: Option<Policy>,
    package_root: Option<String>,
    before: Option<Snapshot>,
    after: Option<Snapshot>,
    cargo: Option<String>,
    rustc: Option<String>,
    check: Option<serde_json::Value>,
    tests: Vec<TestRecord>,
    runs: Vec<process::Run>,
    missing_evidence: Vec<String>,
    tool_failures: Vec<String>,
}

impl Observations {
    fn record(&mut self, stop: Stop) {
        match stop {
            Stop::Cancelled => self.missing_evidence.push("verification cancelled".into()),
            Stop::TimedOut => self.missing_evidence.push("verification timed out".into()),
            Stop::Missing(reason) => self.missing_evidence.push(reason),
            Stop::Fault(reason) => self.tool_failures.push(reason),
        }
    }

    fn counts(&self) -> Counts {
        let mut counts = Counts {
            required: self.tests.len(),
            ..Counts::default()
        };
        for test in &self.tests {
            match test.status {
                Status::Passed => counts.passed += 1,
                Status::Failed => counts.failed += 1,
                Status::Ignored => counts.ignored += 1,
                Status::Missing => counts.missing += 1,
                Status::Invalid => counts.invalid += 1,
                Status::NotRun => counts.not_run += 1,
                Status::Cancelled => counts.cancelled += 1,
                Status::TimedOut => counts.timed_out += 1,
            }
        }
        counts
    }

    fn inspect(&mut self, root: &Path, policy: &Policy) -> Result<Verdict, Stop> {
        let mut findings = Vec::new();
        let mut gaps = Vec::new();
        // Verification binds the whole package with its own before/after snapshots.
        let scanned = crate::scan_root(
            &root.join(&policy.source),
            false,
            &mut findings,
            &mut gaps,
            &mut rust_assay::SourceContentIdentity::new(),
        );
        let mut findings: Vec<_> = findings
            .into_iter()
            .map(Observation::into_finding)
            .collect();
        findings.sort_unstable();
        findings.dedup();
        let receipt = CheckReceipt::new(
            Path::new(&policy.source),
            scanned,
            &findings,
            &gaps,
            None,
            &[],
        );
        self.check = Some(serde_json::to_value(&receipt).map_err(|e| Stop::Fault(e.to_string()))?);
        self.missing_evidence.extend_from_slice(&gaps);
        Ok(receipt.verdict())
    }
}

fn observe(root: &Path) -> Result<Snapshot, Stop> {
    snapshot(root).map_err(|e| Stop::Missing(format!("package inputs unavailable ({e})")))
}

const POLICY_LIMIT: u64 = 128 * 1024;

struct Session<'a> {
    root: &'a Path,
    path: &'a Path,
    policy: &'a Policy,
    original: &'a [u8],
}

impl Session<'_> {
    fn current(&self) -> Result<Snapshot, Stop> {
        if !read_regular(self.path, POLICY_LIMIT).is_ok_and(|bytes| bytes == self.original) {
            return Err(Stop::Missing("policy changed during verification".into()));
        }
        let actual = observe(self.root)?;
        if actual.source_id != self.policy.source_id {
            return Err(Stop::Missing("source content or membership changed".into()));
        }
        Ok(actual)
    }

    fn execute(
        &self,
        dir: &Path,
        supervisor: &mut Supervisor,
        evidence: &mut Observations,
    ) -> Result<(), Stop> {
        evidence.cargo = Some(adapter::version(supervisor, self.root, "cargo")?);
        evidence.rustc = Some(adapter::version(supervisor, self.root, "rustc")?);
        self.current()?;
        let artifacts = adapter::compile(supervisor, self.root, dir, self.policy)?;
        self.current()?;
        for record in &mut evidence.tests {
            supervisor.checkpoint()?;
            let test = &record.required;
            let Some(artifact) = artifacts.get(&(test.kind, test.target.clone())) else {
                return Err(Stop::Fault("Cargo omitted a registered test target".into()));
            };
            record.executable_sha256 = Some(artifact.digest.clone());
            record.listing_run = Some(artifact.listing_run);
            let index = supervisor.runs.len();
            let outcome = adapter::execute(supervisor, self.root, artifact, test);
            if supervisor.runs.len() > index {
                record.run_index = Some(index);
            }
            record.status = match outcome {
                Ok(status) => status,
                Err(stop) => {
                    record.status = match stop {
                        Stop::Cancelled => Status::Cancelled,
                        Stop::TimedOut => Status::TimedOut,
                        Stop::Fault(_) => Status::Invalid,
                        Stop::Missing(_) => Status::NotRun,
                    };
                    return Err(stop);
                }
            };
            if matches!(record.status, Status::Missing | Status::Ignored) {
                evidence.missing_evidence.push(format!(
                    "{}::{} was {:?}",
                    test.target, test.name, record.status
                ));
            }
            self.current()?;
        }
        supervisor.checkpoint()
    }

    fn verify(&self, evidence: &mut Observations, verdict: &mut Verdict) -> Result<(), Stop> {
        let mut supervisor = Supervisor::new(self.policy.timeout_ms)?;
        evidence.before = Some(observe(self.root)?);
        if evidence
            .before
            .as_ref()
            .is_none_or(|s| s.source_id != self.policy.source_id)
        {
            return Err(Stop::Missing(
                "reviewed source ID does not match package".into(),
            ));
        }
        *verdict = evidence.inspect(self.root, self.policy)?;
        let dir = nix::unistd::mkdtemp("/tmp/rust-assay-build-XXXXXX")?;
        let result = self.execute(&dir, &mut supervisor, evidence);
        if let Err(error) = std::fs::remove_dir_all(&dir) {
            evidence
                .tool_failures
                .push(format!("cannot remove private build tree ({error})"));
        }
        match observe(self.root) {
            Ok(after) => {
                if after.source_id != self.policy.source_id {
                    evidence
                        .missing_evidence
                        .push("final source identity changed".into());
                }
                evidence.after = Some(after);
            }
            Err(error) => evidence.record(error),
        }
        if !read_regular(self.path, POLICY_LIMIT).is_ok_and(|bytes| bytes == self.original) {
            evidence
                .missing_evidence
                .push("final policy identity changed".into());
        }
        let result = result.and_then(|()| supervisor.checkpoint());
        evidence.runs = supervisor.runs;
        result
    }
}

fn verify(
    root: &Path,
    path: &Path,
    evidence: &mut Observations,
    verdict: &mut Verdict,
) -> Result<(), Stop> {
    let bytes = read_regular(path, POLICY_LIMIT)
        .map_err(|e| Stop::Missing(format!("policy unavailable ({e})")))?;
    evidence.policy_sha256 = Some(encode(&Sha256::digest(&bytes)));
    let policy = Policy::parse(&bytes).map_err(Stop::Fault)?;
    evidence.tests = policy
        .required
        .iter()
        .map(|test| TestRecord {
            required: test.clone(),
            status: Status::NotRun,
            executable_sha256: None,
            listing_run: None,
            run_index: None,
        })
        .collect();
    let package = root
        .canonicalize()
        .map_err(|e| Stop::Missing(format!("package unavailable ({e})")))?;
    evidence.package_root = Some(package.to_string_lossy().into_owned());
    let result = Session {
        root: &package,
        path,
        policy: &policy,
        original: &bytes,
    }
    .verify(evidence, verdict);
    evidence.policy = Some(policy);
    result
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: &'static str,
    producer: &'static str,
    started_ms: u128,
    finished_ms: u128,
    verdict: Verdict,
    counts: Counts,
    #[serde(flatten)]
    evidence: Observations,
}

pub fn run(root: &Path, path: &Path) -> ExitCode {
    let started = now();
    let mut evidence = Observations::default();
    let mut verdict = Verdict::Pass;
    if let Err(stop) = verify(root, path, &mut evidence, &mut verdict) {
        evidence.record(stop);
    }
    let counts = evidence.counts();
    if counts.required == 0
        || counts.passed + counts.failed != counts.required
        || !evidence.missing_evidence.is_empty()
    {
        verdict = verdict.combine(Verdict::Inconclusive);
    }
    if counts.failed > 0 {
        verdict = verdict.combine(Verdict::Fail);
    }
    if !evidence.tool_failures.is_empty() {
        verdict = Verdict::ToolFailure;
    }
    publish(
        &Report {
            schema_version: "rust-assay/verify/v1",
            producer: "cargo-libtest",
            started_ms: started,
            finished_ms: now(),
            verdict,
            counts,
            evidence,
        },
        verdict,
    )
}
