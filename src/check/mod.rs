mod format;
mod identity;
mod verdict;

pub use identity::{IdentityCheckReceipt, IdentityContext};
pub use verdict::Verdict;

use crate::{DependencyAudit, Finding};
use serde::{Serialize, Serializer};
use std::path::Path;

const V01: &str = "rust-assay/v0.1";
const V02: &str = "rust-assay/v0.2";

// Preserve the v0.1 display convention even for non-UTF-8 operating system paths.
pub fn display_path<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&path.to_string_lossy())
}

/// The only construction path derives both the version and the verdict from the observations.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReceipt<'a> {
    schema_version: &'static str,
    #[serde(serialize_with = "display_path")]
    root: &'a Path,
    scanned_files: usize,
    verdict: Verdict,
    findings: &'a [Finding],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    missing_evidence: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dependency_audit: Option<&'a DependencyAudit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_failures: Vec<&'a str>,
}

fn distinct(messages: &[String]) -> Vec<&str> {
    let mut items: Vec<_> = messages.iter().map(String::as_str).collect();
    items.sort_unstable();
    items.dedup();
    items
}

const fn compose_verdict(
    scanned_files: usize,
    finding_count: usize,
    missing_count: usize,
    failure_count: usize,
) -> Verdict {
    let mut verdict = Verdict::Pass;
    if scanned_files == 0 || missing_count > 0 {
        verdict = verdict.combine(Verdict::Inconclusive);
    }
    if finding_count > 0 {
        verdict = verdict.combine(Verdict::Fail);
    }
    if failure_count > 0 {
        verdict = verdict.combine(Verdict::ToolFailure);
    }
    verdict
}

impl<'a> CheckReceipt<'a> {
    /// Findings retain the caller's order. The CLI supplies sorted, distinct observations.
    #[must_use]
    pub fn new(
        root: &'a Path,
        scanned_files: usize,
        findings: &'a [Finding],
        missing: &'a [String],
        dependency_audit: Option<&'a DependencyAudit>,
        failures: &'a [String],
    ) -> Self {
        let mut missing_evidence = distinct(missing);
        if scanned_files == 0 && missing_evidence.is_empty() {
            missing_evidence.push("No supported source files were scanned.");
        }
        let tool_failures = distinct(failures);
        let verdict = compose_verdict(
            scanned_files,
            findings.len(),
            missing_evidence.len(),
            tool_failures.len(),
        );
        Self {
            schema_version: if tool_failures.is_empty() { V01 } else { V02 },
            root,
            scanned_files,
            verdict,
            findings,
            missing_evidence,
            dependency_audit,
            tool_failures,
        }
    }

    /// Writes a compact receipt with the legacy control-character escapes.
    ///
    /// # Errors
    ///
    /// Returns an error if serialization or the destination writer fails.
    pub fn write_json(&self, out: impl std::io::Write) -> serde_json::Result<()> {
        self.serialize(&mut serde_json::Serializer::with_formatter(
            out,
            format::ReceiptFormat::default(),
        ))
    }

    #[must_use]
    pub const fn verdict(&self) -> Verdict {
        self.verdict
    }

    #[must_use]
    pub const fn scanned_files(&self) -> usize {
        self.scanned_files
    }

    #[must_use]
    pub const fn findings(&self) -> &'a [Finding] {
        self.findings
    }

    #[must_use]
    pub const fn dependency_audit(&self) -> Option<&'a DependencyAudit> {
        self.dependency_audit
    }

    #[must_use]
    pub fn missing_evidence(&self) -> &[&'a str] {
        &self.missing_evidence
    }

    #[must_use]
    pub fn tool_failures(&self) -> &[&'a str] {
        &self.tool_failures
    }
}

#[must_use]
pub fn render_json(root: &Path, scanned_files: usize, findings: &[Finding]) -> String {
    render_json_with_gaps(root, scanned_files, findings, &[])
}

#[must_use]
pub fn render_json_with_gaps(
    root: &Path,
    scanned_files: usize,
    findings: &[Finding],
    missing: &[String],
) -> String {
    render_json_with_audit(root, scanned_files, findings, missing, None)
}

#[must_use]
pub fn render_json_with_audit(
    root: &Path,
    scanned_files: usize,
    findings: &[Finding],
    missing: &[String],
    audit: Option<&DependencyAudit>,
) -> String {
    let receipt = CheckReceipt::new(root, scanned_files, findings, missing, audit, &[]);
    // The original library API returns String. Keep unexpected encoder errors
    // distinguishable from any successful check, even for legacy callers.
    let mut bytes = Vec::new();
    receipt
        .write_json(&mut bytes)
        .ok()
        .and_then(|()| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| {
            serde_json::json!({
                "schemaVersion": V02,
                "verdict": Verdict::ToolFailure,
                "toolFailures": ["Could not serialize check evidence."],
            })
            .to_string()
        })
}
