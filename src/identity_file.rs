use crate::identity::encode_digest;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

const MAX_IDENTITY_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Hashes a regular file with a bounded read.
///
/// # Errors
///
/// Returns an error for nonregular files, files over 64 MiB, and I/O failures.
pub fn identity_hash_file(path: &Path) -> std::io::Result<String> {
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "identity input must be a regular file",
        ));
    }
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "identity input must remain a regular file",
        ));
    }
    let mut limited = file.take(MAX_IDENTITY_FILE_BYTES + 1);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    let mut total = 0_u64;
    loop {
        let count = limited.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        hasher.update(&buffer[..count]);
    }
    if total > MAX_IDENTITY_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "identity input exceeds 64 MiB",
        ));
    }
    Ok(format!("sha256:{}", encode_digest(&hasher.finalize())))
}
