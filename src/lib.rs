//! Pure, deterministic observations for the Rust functional profile.

use serde::Serialize;
use std::cmp::Ordering;
use std::path::PathBuf;

mod check;
mod identity;
mod identity_file;
mod syntax;
pub mod verification;

pub use check::{
    CheckReceipt, IdentityCheckReceipt, IdentityContext, Verdict, render_json,
    render_json_with_audit, render_json_with_gaps,
};
pub use identity::{
    CargoIdentity, ConfigurationIdentity, Observation, ObservationOrigin, SourceContentIdentity,
    SourceIdentity, SourceKind, relative_identity_path, validate_identity_document,
};
pub use identity_file::identity_hash_file;
pub use syntax::{RULES, inspect, inspect_dependency};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rule {
    pub id: &'static str,
    pub title: &'static str,
    /// Representative source spellings for display. Matching uses parsed syntax.
    pub forbidden_fragments: &'static [&'static str],
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule_id: &'static str,
    #[serde(serialize_with = "check::display_path")]
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub message: &'static str,
}

impl Ord for Finding {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.path.as_os_str(), self.line, self.column, self.rule_id).cmp(&(
            other.path.as_os_str(),
            other.line,
            other.column,
            other.rule_id,
        ))
    }
}

impl PartialOrd for Finding {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Serialize)]
pub struct DependencyAudit {
    #[serde(serialize_with = "check::display_path")]
    pub manifest: PathBuf,
    pub packages: Vec<DependencyPackage>,
}

// v0.1 used serde_json's sorted object keys for each package.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyPackage {
    /// Whether the crate root contains an unconditional `#![no_std]`, if parsed.
    pub declares_no_std: Option<bool>,
    pub features: Vec<String>,
    pub id: String,
    #[serde(serialize_with = "check::display_path")]
    pub library: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::{inspect, render_json};
    use std::path::Path;

    #[test]
    fn pure_result_domain_is_clean() -> syn::Result<()> {
        let source = "pub fn parse(text: &str) -> Result<String, Error> { Ok(text.into()) }";
        assert!(inspect("domain/order.rs", source)?.is_empty());
        Ok(())
    }

    #[test]
    fn scanner_reports_each_rule_at_a_stable_location() -> syn::Result<()> {
        let source =
            "fn f() {\nlet x = value.unwrap();\npanic!(\"bad\");\nprintln!(\"effect\");\n}";
        let findings = inspect("domain/order.rs", source)?;
        let rules: Vec<_> = findings.iter().map(|finding| finding.rule_id).collect();
        assert_eq!(rules, ["RSA-F001", "RSA-F002", "RSA-F003"]);
        Ok(())
    }

    #[test]
    fn json_receipt_is_deterministic() -> syn::Result<()> {
        let findings = inspect("domain/order.rs", "fn f() { value.expect(\"present\"); }")?;
        let first = render_json(Path::new("examples/clean"), 1, &findings);
        let second = render_json(Path::new("examples/clean"), 1, &findings);
        assert_eq!(first, second);
        assert!(first.contains("\"RSA-F001\""));
        Ok(())
    }
}
