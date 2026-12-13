use nix::fcntl::OFlag;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

const MAX_ENTRIES: usize = 10_000;

pub fn read_regular(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected a regular input"));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("input byte limit exceeded"));
    }
    Ok(bytes)
}

#[derive(Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub source_id: String,
    files: usize,
    bytes: u64,
}

struct Measurement {
    hash: Sha256,
    files: usize,
    entries: usize,
    bytes: u64,
}

impl Measurement {
    fn visit(&mut self, directory: &Path, depth: usize) -> io::Result<()> {
        if depth > crate::MAX_DEPTH {
            return Err(io::Error::other("directory depth limit"));
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(directory)? {
            let name = entry?.file_name();
            if depth == 0 && (name == ".git" || name == "target") {
                continue;
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return Err(io::Error::other("package entry limit"));
            }
            names.push(name);
        }
        names.sort_unstable();
        for name in names {
            let path = directory.join(&name);
            let metadata = path.symlink_metadata()?;
            let bytes = name.as_encoded_bytes();
            self.hash.update((bytes.len() as u64).to_be_bytes());
            self.hash.update(bytes);
            if metadata.is_dir() {
                self.hash.update(b"D");
                self.visit(&path, depth + 1)?;
            } else if metadata.is_file() {
                let data = read_regular(&path, crate::MAX_TOTAL_BYTES - self.bytes)?;
                self.files += 1;
                self.bytes += data.len() as u64;
                self.hash.update(b"F");
                self.hash
                    .update((metadata.permissions().mode() & 0o111).to_be_bytes());
                self.hash.update((data.len() as u64).to_be_bytes());
                self.hash.update(Sha256::digest(data));
            } else {
                return Err(io::Error::other("links or special files in package"));
            }
        }
        self.hash.update(0_u64.to_be_bytes());
        Ok(())
    }
}

pub fn snapshot(root: &Path) -> io::Result<Snapshot> {
    if !root.symlink_metadata()?.is_dir()
        || !root.join("Cargo.toml").symlink_metadata()?.is_file()
        || !root.join("Cargo.lock").symlink_metadata()?.is_file()
    {
        return Err(io::Error::other(
            "expected a package directory, manifest and lockfile",
        ));
    }
    let mut tree = Measurement {
        hash: Sha256::new(),
        files: 0,
        entries: 0,
        bytes: 0,
    };
    tree.hash.update(b"rust-assay/package/v1");
    tree.visit(root, 0)?;
    Ok(Snapshot {
        source_id: encode(&tree.hash.finalize()),
        files: tree.files,
        bytes: tree.bytes,
    })
}

pub fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::from("sha256:"), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}
