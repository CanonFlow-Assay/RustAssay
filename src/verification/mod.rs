//! Decoding of WP3 policy and stable, single-test libtest output.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Component, Path};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Lib,
    Bin,
    Test,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Required {
    pub kind: Kind,
    pub target: String,
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Policy {
    schema_version: String,
    producer: String,
    pub package: String,
    pub source: String,
    pub source_id: String,
    pub timeout_ms: u64,
    pub required: Vec<Required>,
}

fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

impl Policy {
    /// # Errors
    /// Reject unsupported producers, ambiguous obligations and paths outside the package.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let policy: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if policy.schema_version != "rust-assay/tests/v1" || policy.producer != "cargo-libtest" {
            return Err("unsupported policy schema or test producer".into());
        }
        if !identifier(&policy.package) || !(100..=300_000).contains(&policy.timeout_ms) {
            return Err("invalid package or verification deadline".into());
        }
        if !policy.source_id.strip_prefix("sha256:").is_some_and(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }) {
            return Err("invalid source digest".into());
        }
        let path = Path::new(&policy.source);
        if policy.source.is_empty()
            || path.starts_with("target")
            || path.starts_with(".git")
            || !path.components().all(|c| matches!(c, Component::Normal(_)))
        {
            return Err("source must be a measured directory under the package".into());
        }
        if !(1..=128).contains(&policy.required.len()) {
            return Err("register 1 to 128 required tests".into());
        }
        let mut seen = BTreeSet::new();
        for test in &policy.required {
            if !identifier(&test.target)
                || test.name.len() > 512
                || !test.name.split("::").all(identifier)
                || !seen.insert(test)
            {
                return Err("duplicate or invalid required test".into());
            }
        }
        Ok(policy)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    NotRun,
    Passed,
    Failed,
    Ignored,
    Missing,
    Cancelled,
    TimedOut,
    Invalid,
}

fn valid_suffix(text: &str, expected_filtered: usize) -> bool {
    let Some((filtered, duration)) = text.split_once(" filtered out; finished in ") else {
        return false;
    };
    filtered.parse::<usize>() == Ok(expected_filtered)
        && duration
            .strip_suffix('s')
            .and_then(|s| s.parse::<f64>().ok())
            .is_some_and(|d| d.is_finite() && d >= 0.0)
}

/// Validate one exact test invocation. A summary alone cannot establish a pass.
///
/// # Errors
/// Reject inconsistent exit codes, names, duplicate records and unexpected output.
pub fn parse_result(
    text: &str,
    name: &str,
    exit: i32,
    expected_filtered: usize,
) -> Result<Status, &'static str> {
    let mut lines = text.lines().filter(|l| !l.is_empty());
    let header = lines.next().ok_or("missing test header")?;
    let summary = lines.next_back().ok_or("missing test summary")?;
    let (status, expected, prefix) = match header {
        "running 0 tests" => (
            Status::Missing,
            0,
            "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; ",
        ),
        "running 1 test" => {
            let row = lines
                .next()
                .and_then(|line| line.strip_prefix(&format!("test {name} ... ")))
                .ok_or("missing or wrong test identity")?;
            match row {
                "ok" => (
                    Status::Passed,
                    0,
                    "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; ",
                ),
                "FAILED" => (
                    Status::Failed,
                    101,
                    "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; ",
                ),
                s if s == "ignored" || s.starts_with("ignored, ") => (
                    Status::Ignored,
                    0,
                    "test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; ",
                ),
                _ => return Err("unsupported test disposition"),
            }
        }
        _ => return Err("unexpected test count"),
    };
    if expected != exit
        || !summary
            .strip_prefix(prefix)
            .is_some_and(|s| valid_suffix(s, expected_filtered))
    {
        return Err("contradictory libtest counts or exit");
    }
    if status == Status::Failed {
        if lines.next() != Some("failures:")
            || lines.next_back().map(str::trim) != Some(name)
            || lines.next_back() != Some("failures:")
        {
            return Err("missing failure details");
        }
        if lines.any(|l| {
            l.starts_with("test result:") || l.starts_with("running ") || l.starts_with("test ")
        }) {
            return Err("conflicting failure details");
        }
    } else if lines.next().is_some() {
        return Err("extra libtest records");
    }
    Ok(status)
}
