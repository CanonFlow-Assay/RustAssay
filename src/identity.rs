use crate::Finding;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

pub fn encode_digest(bytes: &[u8]) -> String {
    bytes.iter().fold(
        String::with_capacity(bytes.len() * 2),
        |mut encoded, byte| {
            let _ = write!(encoded, "{byte:02x}");
            encoded
        },
    )
}

fn hash_parts(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    format!("sha256:{}", encode_digest(&hasher.finalize()))
}

fn valid_sha(text: &str, bytes: usize) -> bool {
    text.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == bytes * 2
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    })
}

fn valid_git_sha(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn path_identity(path: &Path) -> String {
    encode_digest(path.as_os_str().as_encoded_bytes())
}

#[must_use]
pub fn relative_identity_path(path: &Path, base: &Path) -> PathBuf {
    if let Ok(relative) = path.strip_prefix(base) {
        return relative.to_path_buf();
    }
    if path.is_absolute() && base.is_absolute() {
        let path_parts: Vec<_> = path.components().collect();
        let base_parts: Vec<_> = base.components().collect();
        let common = path_parts
            .iter()
            .zip(&base_parts)
            .take_while(|(left, right)| left == right)
            .count();
        if base_parts
            .iter()
            .skip(common)
            .all(|part| matches!(part, Component::Normal(_)))
        {
            let mut relative = PathBuf::new();
            for _ in base_parts.iter().skip(common) {
                relative.push("..");
            }
            for part in path_parts.iter().skip(common) {
                relative.push(part.as_os_str());
            }
            return relative;
        }
    }
    path.to_path_buf()
}

pub struct SourceContentIdentity {
    hasher: Sha256,
    complete: bool,
}

impl SourceContentIdentity {
    #[must_use]
    pub fn new() -> Self {
        let mut hasher = Sha256::new();
        hasher.update(b"rust-assay/source-content/v1");
        Self {
            hasher,
            complete: true,
        }
    }

    pub fn record(&mut self, relative_path: &Path, contents: &[u8]) {
        let path = relative_path.as_os_str().as_encoded_bytes();
        self.hasher.update((path.len() as u64).to_be_bytes());
        self.hasher.update(path);
        self.hasher.update((contents.len() as u64).to_be_bytes());
        self.hasher.update(contents);
    }

    pub const fn incomplete(&mut self) {
        self.complete = false;
    }

    #[must_use]
    pub fn digest(&self) -> Option<String> {
        self.complete
            .then(|| format!("sha256:{}", encode_digest(&self.hasher.clone().finalize())))
    }
}

impl Default for SourceContentIdentity {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    Git,
    Unversioned,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SourceIdentity {
    pub kind: SourceKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree_sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dirty: Option<bool>,
    pub repository_relative_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_sha256: Option<String>,
    pub source_id: String,
}

impl SourceIdentity {
    #[must_use]
    pub fn git(
        commit_sha: String,
        tree_sha: String,
        dirty: bool,
        repository_relative_root: String,
        content_sha256: Option<String>,
    ) -> Self {
        let source_id = Self::compute_id(
            &SourceKind::Git,
            Some(&commit_sha),
            Some(&tree_sha),
            Some(dirty),
            &repository_relative_root,
            content_sha256.as_deref(),
        );
        Self {
            kind: SourceKind::Git,
            commit_sha: Some(commit_sha),
            tree_sha: Some(tree_sha),
            dirty: Some(dirty),
            repository_relative_root,
            content_sha256,
            source_id,
        }
    }

    #[must_use]
    pub fn unversioned(repository_relative_root: String, content_sha256: Option<String>) -> Self {
        let source_id = Self::compute_id(
            &SourceKind::Unversioned,
            None,
            None,
            None,
            &repository_relative_root,
            content_sha256.as_deref(),
        );
        Self {
            kind: SourceKind::Unversioned,
            commit_sha: None,
            tree_sha: None,
            dirty: None,
            repository_relative_root,
            content_sha256,
            source_id,
        }
    }

    #[must_use]
    pub fn unavailable(repository_relative_root: String) -> Self {
        let source_id = Self::compute_id(
            &SourceKind::Unavailable,
            None,
            None,
            None,
            &repository_relative_root,
            None,
        );
        Self {
            kind: SourceKind::Unavailable,
            commit_sha: None,
            tree_sha: None,
            dirty: None,
            repository_relative_root,
            content_sha256: None,
            source_id,
        }
    }

    fn compute_id(
        kind: &SourceKind,
        commit: Option<&String>,
        tree: Option<&String>,
        dirty: Option<bool>,
        root: &str,
        content: Option<&str>,
    ) -> String {
        let kind = match kind {
            SourceKind::Git => "git",
            SourceKind::Unversioned => "unversioned",
            SourceKind::Unavailable => "unavailable",
        };
        let dirty = dirty.map(|value| if value { "dirty" } else { "clean" });
        hash_parts(&[
            kind,
            commit.map_or("", String::as_str),
            tree.map_or("", String::as_str),
            dirty.unwrap_or(""),
            root,
            content.unwrap_or(""),
        ])
    }

    fn validate(&self) -> Result<(), String> {
        let root = Path::new(&self.repository_relative_root);
        if self.repository_relative_root.is_empty()
            || root.is_absolute()
            || !root
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return Err("identity receipt has an invalid source root".into());
        }
        let facts_valid = match self.kind {
            SourceKind::Git => {
                self.commit_sha.as_deref().is_some_and(valid_git_sha)
                    && self.tree_sha.as_deref().is_some_and(valid_git_sha)
                    && self.dirty.is_some()
                    && self
                        .content_sha256
                        .as_deref()
                        .is_some_and(|id| valid_sha(id, 32))
            }
            SourceKind::Unversioned => {
                self.commit_sha.is_none()
                    && self.tree_sha.is_none()
                    && self.dirty.is_none()
                    && self
                        .content_sha256
                        .as_deref()
                        .is_some_and(|id| valid_sha(id, 32))
            }
            SourceKind::Unavailable => {
                self.commit_sha.is_none()
                    && self.tree_sha.is_none()
                    && self.dirty.is_none()
                    && self.content_sha256.is_none()
            }
        };
        if !facts_valid {
            return Err("identity receipt has inconsistent source facts".into());
        }
        let expected = Self::compute_id(
            &self.kind,
            self.commit_sha.as_ref(),
            self.tree_sha.as_ref(),
            self.dirty,
            &self.repository_relative_root,
            self.content_sha256.as_deref(),
        );
        if self.source_id != expected {
            return Err("identity receipt source ID does not match its facts".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CargoIdentity {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock_sha256: Option<String>,
}

impl CargoIdentity {
    #[must_use]
    pub const fn new(
        package_id: Option<String>,
        manifest_sha256: Option<String>,
        lock_sha256: Option<String>,
    ) -> Self {
        Self {
            package_id,
            manifest_sha256,
            lock_sha256,
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.package_id.as_deref().is_some_and(str::is_empty)
            || self
                .manifest_sha256
                .as_deref()
                .is_some_and(|id| !valid_sha(id, 32))
            || self
                .lock_sha256
                .as_deref()
                .is_some_and(|id| !valid_sha(id, 32))
        {
            return Err("identity receipt has invalid Cargo facts".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ConfigurationIdentity {
    pub configuration_id: String,
    pub rules: Vec<String>,
    pub dependency_audit_requested: bool,
    pub all_features: bool,
    pub all_targets: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cargo: Option<CargoIdentity>,
}

impl ConfigurationIdentity {
    #[must_use]
    pub fn new(
        mut rules: Vec<&'static str>,
        dependency_audit_requested: bool,
        cargo: Option<CargoIdentity>,
    ) -> Self {
        rules.sort_unstable();
        rules.dedup();
        let rules: Vec<String> = rules.into_iter().map(str::to_owned).collect();
        let configuration_id = Self::compute_id(
            &rules,
            dependency_audit_requested,
            true,
            true,
            cargo.as_ref(),
        );
        Self {
            configuration_id,
            rules,
            dependency_audit_requested,
            all_features: true,
            all_targets: true,
            cargo,
        }
    }

    fn compute_id(
        rules: &[String],
        dependency_audit_requested: bool,
        all_features: bool,
        all_targets: bool,
        cargo: Option<&CargoIdentity>,
    ) -> String {
        let requested = dependency_audit_requested.to_string();
        let features = all_features.to_string();
        let targets = all_targets.to_string();
        let package = cargo
            .and_then(|identity| identity.package_id.as_deref())
            .unwrap_or("");
        let manifest = cargo
            .and_then(|identity| identity.manifest_sha256.as_deref())
            .unwrap_or("");
        let lock = cargo
            .and_then(|identity| identity.lock_sha256.as_deref())
            .unwrap_or("");
        let mut parts = vec![
            "rust-assay/identity/v2",
            &requested,
            &features,
            &targets,
            package,
            manifest,
            lock,
        ];
        parts.extend(rules.iter().map(String::as_str));
        hash_parts(&parts)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.all_features
            || !self.all_targets
            || self.dependency_audit_requested != self.cargo.is_some()
            || self.rules.iter().any(String::is_empty)
            || self.rules.windows(2).any(|pair| {
                pair.first()
                    .zip(pair.get(1))
                    .is_some_and(|(left, right)| left >= right)
            })
        {
            return Err("identity receipt has inconsistent configuration facts".into());
        }
        if let Some(cargo) = &self.cargo {
            cargo.validate()?;
        }
        let expected = Self::compute_id(
            &self.rules,
            self.dependency_audit_requested,
            self.all_features,
            self.all_targets,
            self.cargo.as_ref(),
        );
        if self.configuration_id != expected {
            return Err("identity receipt configuration ID does not match its facts".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObservationOrigin {
    FirstParty,
    Dependency,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    #[serde(flatten)]
    finding: Finding,
    pub observation_id: String,
    pub origin: ObservationOrigin,
    pub evaluation: String,
}

impl Observation {
    #[must_use]
    pub fn new(finding: Finding, origin: ObservationOrigin, evaluation: String) -> Self {
        let observation_id = Self::compute_id(&finding, origin, &evaluation);
        Self {
            finding,
            observation_id,
            origin,
            evaluation,
        }
    }

    fn compute_id(finding: &Finding, origin: ObservationOrigin, evaluation: &str) -> String {
        let line = finding.line.to_string();
        let column = finding.column.to_string();
        let origin_text = match origin {
            ObservationOrigin::FirstParty => "first-party",
            ObservationOrigin::Dependency => "dependency",
        };
        let path = path_identity(&finding.path);
        hash_parts(&[
            finding.rule_id,
            &path,
            &line,
            &column,
            finding.message,
            origin_text,
            evaluation,
        ])
    }

    #[must_use]
    pub fn relative_to(mut self, base: &Path) -> Self {
        self.finding.path = relative_identity_path(&self.finding.path, base);
        self.observation_id = Self::compute_id(&self.finding, self.origin, &self.evaluation);
        self
    }

    #[must_use]
    pub fn first_party(finding: Finding) -> Self {
        Self::new(finding, ObservationOrigin::FirstParty, "source".into())
    }

    #[must_use]
    pub fn dependency(finding: Finding, package_id: &str) -> Self {
        Self::new(
            finding,
            ObservationOrigin::Dependency,
            format!("package:{package_id}"),
        )
    }

    #[must_use]
    pub const fn finding(&self) -> &Finding {
        &self.finding
    }

    #[must_use]
    pub fn into_finding(self) -> Finding {
        self.finding
    }
}

impl Ord for Observation {
    fn cmp(&self, other: &Self) -> Ordering {
        self.finding
            .cmp(&other.finding)
            .then_with(|| self.origin.cmp(&other.origin))
            .then_with(|| self.evaluation.cmp(&other.evaluation))
    }
}

impl PartialOrd for Observation {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IdentityDocument {
    schema_version: String,
    source_identity: SourceIdentity,
    configuration: ConfigurationIdentity,
}

/// Validates and recomputes independent source and configuration expectations.
///
/// # Errors
///
/// Returns a description of malformed evidence or the first identity mismatch.
pub fn validate_identity_document(
    document: &[u8],
    expected_source_id: &str,
    expected_configuration_id: &str,
) -> Result<(), String> {
    let receipt: IdentityDocument = serde_json::from_slice(document)
        .map_err(|error| format!("malformed identity receipt: {error}"))?;
    if receipt.schema_version != "rust-assay/v0.3" {
        return Err("identity receipt must use rust-assay/v0.3".into());
    }
    receipt.source_identity.validate()?;
    receipt.configuration.validate()?;
    if receipt.source_identity.source_id != expected_source_id {
        return Err("identity receipt belongs to a different source".into());
    }
    if receipt.configuration.configuration_id != expected_configuration_id {
        return Err("identity receipt belongs to a different configuration".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(origin: ObservationOrigin, evaluation: &str) -> Observation {
        Observation::new(
            Finding {
                rule_id: "RSA-F001",
                path: PathBuf::from("src/lib.rs"),
                line: 4,
                column: 8,
                message: "message",
            },
            origin,
            evaluation.into(),
        )
    }

    fn content() -> String {
        format!("sha256:{}", "1".repeat(64))
    }

    #[test]
    fn distinct_evaluations_do_not_collapse_observations() {
        let source = observation(ObservationOrigin::FirstParty, "source");
        let dependency = observation(ObservationOrigin::Dependency, "package:core");
        assert_ne!(source.observation_id, dependency.observation_id);
        let mut observations = vec![source.clone(), dependency.clone(), source, dependency];
        observations.sort_unstable();
        observations.dedup();
        assert_eq!(observations.len(), 2);
    }

    #[test]
    fn validation_rejects_wrong_source_and_policy() {
        let source = SourceIdentity::unversioned(".".into(), Some(content()));
        let configuration = ConfigurationIdentity::new(vec!["RSA-F001"], false, None);
        let source_id = source.source_id.clone();
        let configuration_id = configuration.configuration_id.clone();
        let document = serde_json::json!({
            "schemaVersion": "rust-assay/v0.3",
            "sourceIdentity": source,
            "configuration": configuration,
        });
        let encoded = document.to_string();
        assert!(
            validate_identity_document(encoded.as_bytes(), &source_id, &configuration_id).is_ok()
        );
        assert!(
            validate_identity_document(encoded.as_bytes(), "sha256:wrong", "sha256:wrong").is_err()
        );
        assert!(validate_identity_document(b"{}", &source_id, &configuration_id).is_err());

        for (section, field, replacement) in [
            (
                "sourceIdentity",
                "repositoryRelativeRoot",
                serde_json::json!("other"),
            ),
            ("configuration", "rules", serde_json::json!([])),
        ] {
            let mut changed = document.clone();
            let target = changed
                .get_mut(section)
                .and_then(|value| value.get_mut(field));
            assert!(target.is_some());
            if let Some(target) = target {
                *target = replacement;
            }
            assert!(
                validate_identity_document(
                    changed.to_string().as_bytes(),
                    &source_id,
                    &configuration_id
                )
                .is_err()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_paths_have_distinct_observation_ids() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let make = |byte| {
            Observation::first_party(Finding {
                rule_id: "RSA-F001",
                path: PathBuf::from(OsString::from_vec(vec![byte])),
                line: 1,
                column: 1,
                message: "message",
            })
        };
        assert_ne!(make(0x80).observation_id, make(0x81).observation_id);
    }
}
