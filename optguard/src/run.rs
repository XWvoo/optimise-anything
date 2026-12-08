//! Running checks and capturing what they do.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::Check;

/// What one execution of a check produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// Exit code (`-1` if killed by a signal).
    pub exit_code: i32,
    /// Captured stdout (lossy UTF-8, CRLF normalised).
    pub stdout: String,
    /// Captured stderr (lossy UTF-8, CRLF normalised).
    pub stderr: String,
}

/// A check's outcome plus its timing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measured {
    /// Result of the first run (all runs must agree).
    pub outcome: Outcome,
    /// Median wall-clock time in milliseconds.
    pub median_ms: f64,
}

fn shell(cmd: &str) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", cmd]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", cmd]);
        c
    }
}

fn read_all(mut r: impl Read) -> String {
    let mut buf = Vec::new();
    // A read error mid-stream just truncates the capture; the exit code still counts.
    let _ = r.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).replace("\r\n", "\n")
}

/// Run a check once in `dir`.
///
/// # Errors
///
/// Fails if the shell can't start or the command exceeds its timeout.
pub fn run_once(check: &Check, dir: &Path) -> Result<(Outcome, Duration)> {
    let start = Instant::now();
    let mut child = shell(&check.run)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting `{}`", check.run))?;

    // Drain pipes on threads so a chatty command can't deadlock on a full pipe.
    let out = child
        .stdout
        .take()
        .map(|s| std::thread::spawn(move || read_all(s)));
    let err = child
        .stderr
        .take()
        .map(|s| std::thread::spawn(move || read_all(s)));

    let limit = Duration::from_secs(check.timeout_secs);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            bail!("`{}` timed out after {}s", check.name, check.timeout_secs);
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let elapsed = start.elapsed();

    let join = |h: Option<std::thread::JoinHandle<String>>| {
        h.map(|h| h.join().unwrap_or_default()).unwrap_or_default()
    };
    Ok((
        Outcome {
            exit_code: status.code().unwrap_or(-1),
            stdout: join(out),
            stderr: join(err),
        },
        elapsed,
    ))
}

/// Run a check `runs` times, returning the first outcome and the median time.
///
/// # Errors
///
/// Fails if any run fails to start or times out, or if the runs disagree
/// (the command is non-deterministic and needs `ignore` patterns).
pub fn measure(check: &Check, dir: &Path, runs: u32) -> Result<Measured> {
    let patterns = check.ignore_patterns()?;
    let mut times = Vec::with_capacity(runs as usize);
    let mut first: Option<Outcome> = None;

    for _ in 0..runs.max(1) {
        let (outcome, elapsed) = run_once(check, dir)?;
        times.push(elapsed.as_secs_f64() * 1000.0);
        match &first {
            None => first = Some(outcome),
            Some(f) => {
                if crate::diff::compare(check.compare, &patterns, f, &outcome).is_some() {
                    bail!(
                        "`{}` gives different results on repeated runs; add `ignore` patterns for the parts that change (timings, dates, random ids)",
                        check.name
                    );
                }
            }
        }
    }

    times.sort_by(f64::total_cmp);
    let median_ms = times[times.len() / 2];
    Ok(Measured {
        outcome: first.unwrap_or_else(|| unreachable!("runs >= 1")),
        median_ms,
    })
}
