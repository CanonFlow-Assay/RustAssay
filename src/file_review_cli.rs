use crate::file_review::{Report, summarize};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

const LOG_LIMIT: u64 = 32 * 1024 * 1024;

pub fn run(path: &Path) -> ExitCode {
    let report = match read_log(path) {
        Ok(log) => summarize(&log),
        Err(problem) => Report::unavailable(problem),
    };
    match serde_json::to_string_pretty(&report) {
        Ok(json) => println!("{json}"),
        Err(error) => {
            eprintln!("rust-assay: could not serialize the advisory report ({error})");
            return ExitCode::from(2);
        }
    }
    if report.complete() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

fn read_log(path: &Path) -> Result<String, String> {
    if !fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file()) {
        return Err("The supplied Cargo diagnostic log must be a regular file.".into());
    }
    let mut log = String::new();
    File::open(path)
        .and_then(|file| file.take(LOG_LIMIT + 1).read_to_string(&mut log))
        .map_err(|error| format!("Could not read the Cargo diagnostic log ({error})."))?;
    if log.len() as u64 > LOG_LIMIT {
        return Err("The Cargo diagnostic log exceeds the supported byte limit.".into());
    }
    Ok(log)
}
