use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const COGNITIVE_COMPLEXITY: &str = "clippy::cognitive_complexity";

#[derive(Deserialize)]
#[serde(tag = "reason", rename_all = "kebab-case")]
enum CargoEvent {
    CompilerArtifact {
        target: Target,
    },
    CompilerMessage {
        message: Diagnostic,
    },
    BuildFinished {
        success: bool,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    src_path: String,
}

#[derive(Deserialize)]
struct Diagnostic {
    code: Option<DiagnosticCode>,
    message: String,
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct DiagnosticCode {
    code: String,
}

#[derive(Deserialize)]
struct Span {
    is_primary: bool,
    file_name: String,
    line_start: u64,
    column_start: u64,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct Warning {
    line: u64,
    column: u64,
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct FileReview {
    file: String,
    warnings: BTreeSet<Warning>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    schema: &'static str,
    authority: &'static str,
    producer: &'static str,
    outcome: &'static str,
    observed_targets: usize,
    files: Vec<FileReview>,
    problems: Vec<String>,
}

impl Report {
    pub const fn complete(&self) -> bool {
        self.problems.is_empty()
    }

    pub fn unavailable(problem: String) -> Self {
        Self {
            problems: vec![problem],
            ..summarize("")
        }
    }
}

pub fn summarize(log: &str) -> Report {
    let mut targets = BTreeSet::new();
    let mut finishes = Vec::new();
    let mut files = BTreeMap::<_, BTreeSet<_>>::new();
    let mut problems = Vec::new();
    for (index, line) in log.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<CargoEvent>(line) else {
            problems.push(format!("Invalid Cargo JSON at record {}.", index + 1));
            continue;
        };
        match entry {
            CargoEvent::CompilerArtifact { target } => {
                targets.insert((target.name, target.src_path));
            }
            CargoEvent::CompilerMessage { message }
                if message
                    .code
                    .as_ref()
                    .is_some_and(|code| code.code == COGNITIVE_COMPLEXITY) =>
            {
                if let Some((path, warning)) = complexity_warning(message) {
                    files.entry(path).or_default().insert(warning);
                } else {
                    problems.push("A Clippy complexity diagnostic has no source location.".into());
                }
            }
            CargoEvent::BuildFinished { success } => finishes.push(success),
            _ => {}
        }
    }
    if finishes.as_slice() != [true] {
        problems.push("A single successful Cargo completion was not observed.".into());
    }
    if targets.is_empty() {
        problems.push("No Cargo compilation targets were observed.".into());
    }
    Report {
        schema: "assay-file-review/1.0",
        authority: "advisory",
        producer: "rust-clippy",
        outcome: if problems.is_empty() {
            "Pass"
        } else {
            "Inconclusive"
        },
        observed_targets: targets.len(),
        files: files
            .into_iter()
            .map(|(file, warnings)| FileReview { file, warnings })
            .collect(),
        problems,
    }
}

fn complexity_warning(diagnostic: Diagnostic) -> Option<(String, Warning)> {
    let span = diagnostic.spans.into_iter().find(|span| {
        span.is_primary
            && !span.file_name.is_empty()
            && span.line_start > 0
            && span.column_start > 0
    })?;
    let file = span.file_name.replace('\\', "/");
    Some((
        file,
        Warning {
            line: span.line_start,
            column: span.column_start,
            code: "cognitive-complexity",
            message: diagnostic.message,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::summarize;

    const ARTIFACT: &str = r#"{"reason":"compiler-artifact","target":{"name":"sample","src_path":"/workspace/src/lib.rs"}}"#;
    const WARNING: &str = r#"{"reason":"compiler-message","message":{"code":{"code":"clippy::cognitive_complexity"},"message":"function has high cognitive complexity","spans":[{"file_name":"src/lib.rs","is_primary":true,"line_start":7,"column_start":1}]}}"#;
    const COMPLETE: &str = r#"{"reason":"build-finished","success":true}"#;

    #[test]
    fn retains_local_warnings_without_failing_the_review() {
        let report = summarize(&format!("{ARTIFACT}\n{WARNING}\n{WARNING}\n{COMPLETE}"));
        assert_eq!(report.outcome, "Pass");
        assert_eq!(report.observed_targets, 1);
        assert_eq!(report.files.len(), 1);
        assert_eq!(
            report.files.first().map(|file| file.file.as_str()),
            Some("src/lib.rs")
        );
        assert_eq!(
            report.files.first().map(|file| file.warnings.len()),
            Some(1)
        );
    }

    #[test]
    fn incomplete_execution_retains_observed_warnings() {
        let report = summarize(&format!("{ARTIFACT}\n{WARNING}\npartial"));
        assert_eq!(report.outcome, "Inconclusive");
        assert_eq!(report.problems.len(), 2);
        assert_eq!(report.files.len(), 1);
        assert_eq!(summarize(COMPLETE).outcome, "Inconclusive");
    }
}
