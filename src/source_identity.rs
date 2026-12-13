use rust_assay::SourceIdentity;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn incomplete(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::Interrupted | io::ErrorKind::TimedOut | io::ErrorKind::FileTooLarge
    )
}

fn git(directory: &Path, arguments: &[&str]) -> io::Result<Output> {
    let mut command = Command::new("git");
    command.arg("-C").arg(directory).args(arguments);
    #[cfg(target_os = "linux")]
    let result = crate::process::probe(&mut command);
    #[cfg(not(target_os = "linux"))]
    let result = command.output();
    result.map_err(|error| io::Error::new(error.kind(), format!("Git identity producer: {error}")))
}

fn stdout(output: &Output, description: &str) -> io::Result<String> {
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "Git identity producer failed for {description} ({})",
            output.status
        )));
    }
    String::from_utf8(output.stdout.clone())
        .map(|text| text.trim().to_string())
        .map_err(|_| io::Error::other(format!("Git returned non-UTF-8 {description}")))
}

fn valid_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn unversioned_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| ".".into(), |name| name.to_string_lossy().into_owned())
}

pub fn observe(
    root: &Path,
    digest: Option<String>,
    cancelled: bool,
    gaps: &mut Vec<String>,
    failures: &mut Vec<String>,
) -> SourceIdentity {
    if !cancelled {
        match capture(root, digest) {
            Ok(identity) => return identity,
            Err(error) if incomplete(&error) => gaps.push(error.to_string()),
            Err(error) => failures.push(error.to_string()),
        }
    }
    SourceIdentity::unavailable(unversioned_name(root))
}

fn capture(root: &Path, content_sha256: Option<String>) -> io::Result<SourceIdentity> {
    let Ok(canonical) = root.canonicalize() else {
        return Ok(SourceIdentity::unversioned(
            unversioned_name(root),
            content_sha256,
        ));
    };
    let has_git_metadata = canonical
        .ancestors()
        .any(|ancestor| ancestor.join(".git").exists());
    let repository = match git(&canonical, &["rev-parse", "--show-toplevel"]) {
        Ok(output) if output.status.success() => PathBuf::from(stdout(&output, "repository root")?),
        Ok(output) if !has_git_metadata && output.status.code() == Some(128) => {
            return Ok(SourceIdentity::unversioned(
                unversioned_name(&canonical),
                content_sha256,
            ));
        }
        Err(error) if !has_git_metadata && error.kind() == io::ErrorKind::NotFound => {
            let name = unversioned_name(&canonical);
            return Ok(SourceIdentity::unversioned(name, content_sha256));
        }
        Ok(output) => {
            return Err(io::Error::other(format!(
                "Git identity producer could not resolve the worktree ({})",
                output.status
            )));
        }
        Err(error) => return Err(error),
    };
    let commit = stdout(&git(&repository, &["rev-parse", "HEAD"])?, "commit")?;
    let tree_revision = ['H', 'E', 'A', 'D', '^', '{', 't', 'r', 'e', 'e', '}']
        .iter()
        .collect::<String>();
    let tree = stdout(&git(&repository, &["rev-parse", &tree_revision])?, "tree")?;
    if !valid_sha(&commit) || !valid_sha(&tree) {
        return Err(io::Error::other(
            "Git returned an invalid commit or tree identity",
        ));
    }
    let status = git(
        &repository,
        &["status", "--porcelain", "--untracked-files=normal"],
    )?;
    if !status.status.success() {
        return Err(io::Error::other(format!(
            "Git identity producer failed for worktree status ({})",
            status.status
        )));
    }
    let dirty = !status.stdout.is_empty();
    let relative = canonical.strip_prefix(&repository).map_err(|_| {
        io::Error::other("Git repository root does not contain the declared source root")
    })?;
    let relative = if relative.as_os_str().is_empty() {
        ".".into()
    } else {
        relative.to_string_lossy().replace('\\', "/")
    };
    Ok(SourceIdentity::git(
        commit,
        tree,
        dirty,
        relative,
        content_sha256,
    ))
}
