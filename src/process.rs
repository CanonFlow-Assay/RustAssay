//! Linux CLI only. The CLI is single threaded and owns one child tree at a time.
use crate::verify::encode;
use nix::errno::Errno;
use nix::fcntl::{FcntlArg, OFlag, fcntl};
use nix::sys::prctl::set_child_subreaper;
use nix::sys::signal::{SigSet, Signal, kill, killpg};
use nix::sys::signalfd::{SfdFlags, SignalFd};
use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
use nix::unistd::Pid;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const POLL: Duration = Duration::from_millis(5);
const BYTE_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stop {
    Cancelled,
    TimedOut,
    Fault(String),
    Missing(String),
}
impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Self::Fault(error.to_string())
    }
}
impl From<Errno> for Stop {
    fn from(error: Errno) -> Self {
        Self::Fault(error.to_string())
    }
}

pub fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    argv: Vec<String>,
    started_ms: u128,
    elapsed_ms: u128,
    exit: Option<i32>,
    stdout_bytes: usize,
    stderr_bytes: usize,
    stdout_sha256: String,
    stderr_sha256: String,
    stderr_tail: String,
    interrupted: bool,
}

// Reuse the Cargo metadata ceiling for static producers. Git status and
// diagnostic output must also fit. Verification retains its own policy.
pub fn probe(command: &mut Command) -> io::Result<Output> {
    let mask = SigSet::thread_get_mask()?;
    let result = capture(command);
    mask.thread_set_mask()?;
    result
}

fn capture(command: &mut Command) -> io::Result<Output> {
    let supervisor = Supervisor::new(30_000).map_err(probe_error)?;
    supervisor.checkpoint().map_err(probe_error)?;
    let mut child = piped(command).spawn()?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let status = supervisor
        .finish(&mut child, &mut stdout, &mut stderr, 32 * 1024 * 1024)
        .map_err(probe_error)?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn probe_error(stop: Stop) -> io::Error {
    match stop {
        Stop::Cancelled => io::Error::new(io::ErrorKind::Interrupted, "cancelled"),
        Stop::TimedOut => io::Error::new(io::ErrorKind::TimedOut, "timed out after 30 s"),
        Stop::Missing(reason) => io::Error::new(io::ErrorKind::FileTooLarge, reason),
        Stop::Fault(reason) => io::Error::other(reason),
    }
}

fn piped(command: &mut Command) -> &mut Command {
    command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
}

pub struct Supervisor {
    signals: SignalFd,
    deadline: Instant,
    pub runs: Vec<Run>,
}

impl Supervisor {
    pub fn new(timeout_ms: u64) -> Result<Self, Stop> {
        let mut set = SigSet::empty();
        for signal in [Signal::SIGINT, Signal::SIGTERM, Signal::SIGHUP] {
            set.add(signal);
        }
        set.thread_block()?;
        let signals = SignalFd::with_flags(&set, SfdFlags::SFD_CLOEXEC | SfdFlags::SFD_NONBLOCK)?;
        set_child_subreaper(true)?;
        Ok(Self {
            signals,
            deadline: Instant::now() + Duration::from_millis(timeout_ms),
            runs: Vec::new(),
        })
    }
    pub fn checkpoint(&self) -> Result<(), Stop> {
        if self.signals.read_signal()?.is_some() {
            return Err(Stop::Cancelled);
        }
        if Instant::now() >= self.deadline {
            return Err(Stop::TimedOut);
        }
        Ok(())
    }
    pub fn run(&mut self, command: &mut Command) -> Result<(i32, String), Stop> {
        self.checkpoint()?;
        let argv = std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        piped(command)
            .env("CARGO_NET_OFFLINE", "true")
            .env("RUSTUP_TOOLCHAIN", "1.98.1")
            .env("LC_ALL", "C")
            .env_remove("RUST_TEST_NOCAPTURE")
            .env_remove("RUST_TEST_THREADS");
        let started_ms = now();
        let start = Instant::now();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = command.spawn().map_err(Stop::from).and_then(|mut child| {
            self.finish(&mut child, &mut out, &mut err, BYTE_LIMIT)
                .map_err(|stop| match stop {
                    Stop::Missing(message) => Stop::Fault(message),
                    other => other,
                })
        });
        let code = result.as_ref().ok().and_then(ExitStatus::code);
        let tail = err
            .get(err.len().saturating_sub(1024)..)
            .unwrap_or_default();
        self.runs.push(Run {
            argv,
            started_ms,
            elapsed_ms: start.elapsed().as_millis(),
            exit: code,
            stdout_bytes: out.len(),
            stderr_bytes: err.len(),
            stdout_sha256: encode(&Sha256::digest(&out)),
            stderr_sha256: encode(&Sha256::digest(&err)),
            stderr_tail: String::from_utf8_lossy(tail).into_owned(),
            interrupted: result.is_err(),
        });
        let status = result?;
        let exit = status
            .code()
            .ok_or_else(|| Stop::Fault(format!("producer terminated ({status})")))?;
        let text = String::from_utf8(out)
            .map_err(|_| Stop::Fault("producer stdout is not UTF-8".into()))?;
        Ok((exit, text))
    }

    fn finish(
        &self,
        child: &mut Child,
        out: &mut Vec<u8>,
        err: &mut Vec<u8>,
        limit: usize,
    ) -> Result<ExitStatus, Stop> {
        let status = self.collect(child, out, err, limit);
        let orphaned = cleanup(child)?;
        if orphaned && status.is_ok() {
            return Err(Stop::Fault("producer left descendants running".into()));
        }
        let status = status?;
        self.checkpoint()?;
        Ok(status)
    }

    fn collect(
        &self,
        child: &mut Child,
        out: &mut Vec<u8>,
        err: &mut Vec<u8>,
        limit: usize,
    ) -> Result<ExitStatus, Stop> {
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| Stop::Fault("no stdout".into()))?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| Stop::Fault("no stderr".into()))?;
        fcntl(&stdout, FcntlArg::F_SETFL(OFlag::O_NONBLOCK))?;
        fcntl(&stderr, FcntlArg::F_SETFL(OFlag::O_NONBLOCK))?;
        loop {
            self.checkpoint()?;
            let a = drain(&mut stdout, out, limit, "stdout")?;
            let b = drain(&mut stderr, err, limit, "stderr")?;
            if let Some(status) = child.try_wait()? {
                if (a || drain(&mut stdout, out, limit, "stdout")?)
                    && (b || drain(&mut stderr, err, limit, "stderr")?)
                {
                    return Ok(status);
                }
                return Err(Stop::Fault("producer left an output pipe open".into()));
            }
            sleep(POLL);
        }
    }
}

fn drain(
    stream: &mut impl Read,
    bytes: &mut Vec<u8>,
    limit: usize,
    name: &str,
) -> Result<bool, Stop> {
    let mut buf = [0; 8192];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return Ok(true),
            Ok(n) if bytes.len() + n <= limit => bytes.extend(buf.iter().take(n)),
            Ok(_) => {
                return Err(Stop::Missing(format!(
                    "producer exceeded output limit ({name}, {limit} bytes)"
                )));
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
}

// The subreaper adopts double-forked or detached descendants. Do not signal
// an already reaped group ID. Only direct, unreaped children are ours to kill.
fn cleanup(child: &mut Child) -> Result<bool, Stop> {
    if child.try_wait()?.is_none() {
        let pid = i32::try_from(child.id()).map_err(|_| Stop::Fault("invalid child pid".into()))?;
        let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
        let _ = child.kill();
        child.wait()?;
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut orphaned = false;
    loop {
        match waitpid(None, Some(WaitPidFlag::WNOHANG)) {
            Err(Errno::ECHILD) => return Ok(orphaned),
            Err(error) => return Err(error.into()),
            Ok(WaitStatus::StillAlive) => {}
            Ok(_) => continue,
        }
        orphaned = true;
        if Instant::now() >= deadline {
            return Err(Stop::Fault("could not reap descendants".into()));
        }
        let children = std::fs::read_to_string("/proc/thread-self/children")?;
        for pid in children
            .split_whitespace()
            .filter_map(|p| p.parse::<i32>().ok())
            .filter(|p| *p > 0)
        {
            if let Err(error) = kill(Pid::from_raw(pid), Signal::SIGKILL)
                && error != Errno::ESRCH
            {
                return Err(error.into());
            }
        }
        sleep(POLL);
    }
}
