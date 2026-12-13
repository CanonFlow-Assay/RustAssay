use super::{compose_verdict, display_path, distinct};
use crate::{ConfigurationIdentity, DependencyAudit, Observation, SourceIdentity, Verdict};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

fn artifact_uri(path: &Path) -> String {
    let mut uri = String::new();
    for byte in path.as_os_str().as_encoded_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(char::from(*byte));
            }
            b'\\' if cfg!(windows) => uri.push('/'),
            _ => {
                let _ = write!(uri, "%{byte:02X}");
            }
        }
    }
    uri
}

#[derive(Clone, Copy)]
pub struct IdentityContext<'a> {
    pub source: &'a SourceIdentity,
    pub configuration: &'a ConfigurationIdentity,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityCheckReceipt<'a> {
    schema_version: &'static str,
    #[serde(serialize_with = "display_path")]
    root: &'a Path,
    scanned_files: usize,
    verdict: Verdict,
    findings: &'a [Observation],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    missing_evidence: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dependency_audit: Option<&'a DependencyAudit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_failures: Vec<&'a str>,
    source_identity: &'a SourceIdentity,
    configuration: &'a ConfigurationIdentity,
}

impl<'a> IdentityCheckReceipt<'a> {
    #[must_use]
    pub fn new(
        root: &'a Path,
        scanned_files: usize,
        findings: &'a [Observation],
        missing: &'a [String],
        dependency_audit: Option<&'a DependencyAudit>,
        failures: &'a [String],
        context: IdentityContext<'a>,
    ) -> Self {
        let mut missing_evidence = distinct(missing);
        if scanned_files == 0 && missing_evidence.is_empty() {
            missing_evidence.push("No supported source files were scanned.");
        }
        let tool_failures = distinct(failures);
        Self {
            schema_version: "rust-assay/v0.3",
            root,
            scanned_files,
            verdict: compose_verdict(
                scanned_files,
                findings.len(),
                missing_evidence.len(),
                tool_failures.len(),
            ),
            findings,
            missing_evidence,
            dependency_audit,
            tool_failures,
            source_identity: context.source,
            configuration: context.configuration,
        }
    }

    /// Writes canonical identity JSON.
    ///
    /// # Errors
    ///
    /// Returns a serialization or destination writer error.
    pub fn write_json(&self, out: impl std::io::Write) -> serde_json::Result<()> {
        self.serialize(&mut serde_json::Serializer::with_formatter(
            out,
            super::format::ReceiptFormat::default(),
        ))
    }

    /// Writes SARIF 2.1.0 with the same observation identities.
    ///
    /// # Errors
    ///
    /// Returns a serialization or destination writer error.
    pub fn write_sarif(&self, out: impl std::io::Write) -> serde_json::Result<()> {
        let rules: BTreeSet<&str> = self.configuration.rules.iter().map(AsRef::as_ref).collect();
        let results: Vec<Value> = self
            .findings
            .iter()
            .map(|observation| {
                let finding = observation.finding();
                json!({
                    "ruleId": finding.rule_id,
                    "level": "error",
                    "message": {"text": finding.message},
                    "partialFingerprints": {"observationId": observation.observation_id},
                    "properties": {
                        "origin": observation.origin,
                        "evaluation": observation.evaluation,
                    },
                    "locations": [{
                        "physicalLocation": {
                            "artifactLocation": {
                                "uri": artifact_uri(&finding.path)
                            },
                            "region": {
                                "startLine": finding.line,
                                "startColumn": finding.column,
                            }
                        }
                    }]
                })
            })
            .collect();
        let sarif = json!({
            "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
            "version": "2.1.0",
            "runs": [{
                "tool": {
                    "driver": {
                        "name": "RustAssay",
                        "version": env!("CARGO_PKG_VERSION"),
                        "rules": rules.into_iter().map(|id| json!({"id": id})).collect::<Vec<_>>(),
                    }
                },
                "columnKind": "unicodeCodePoints",
                "properties": {
                    "root": self.root.to_string_lossy(),
                    "scannedFiles": self.scanned_files,
                    "sourceIdentity": self.source_identity,
                    "configuration": self.configuration,
                    "verdict": self.verdict,
                    "missingEvidence": self.missing_evidence,
                    "toolFailures": self.tool_failures,
                },
                "results": results,
            }]
        });
        serde_json::to_writer(out, &sarif)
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
    pub fn missing_evidence(&self) -> &[&'a str] {
        &self.missing_evidence
    }

    #[must_use]
    pub const fn findings(&self) -> &'a [Observation] {
        self.findings
    }

    #[must_use]
    pub const fn dependency_audit(&self) -> Option<&'a DependencyAudit> {
        self.dependency_audit
    }

    #[must_use]
    pub fn tool_failures(&self) -> &[&'a str] {
        &self.tool_failures
    }
}
