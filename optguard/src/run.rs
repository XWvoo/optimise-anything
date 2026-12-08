//! Running checks and capturing what they do.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use wait_timeout::ChildExt;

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

/// Build the shell command. On Unix it runs in its own process group so a
/// timeout can stop everything it started, not just the shell.
fn shell(cmd: &str) -> Command {
    #[cfg(windows)]
    {
        let mut c = Command::new("cmd");
        c.args(["/C", cmd]);
        c
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new("sh");
        c.args(["-c", cmd]).process_group(0);
        c
    }
}

/// Stop the command and every process it started.
fn kill_tree(child: &mut Child) {
    let pid = child.id().to_string();
    // Best effort: the processes may already be gone.
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid])
        .output();
    #[cfg(not(windows))]
    let _ = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .output();
    let _ = child.kill();
    let _ = child.wait();
}

/// Read a pipe to the end on a background thread, sending the result back.
fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    match pipe {
        Some(mut pipe) => {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                // A read error just truncates the capture; the exit code still counts.
                let _ = pipe.read_to_end(&mut buf);
                let _ = tx.send(String::from_utf8_lossy(&buf).replace("\r\n", "\n"));
            });
        }
        None => {
            let _ = tx.send(String::new());
        }
    }
    rx
}

/// Run a check once in `dir`.
///
/// The timeout covers the whole run, including waiting for the output pipes
/// to close, so a background process that keeps them open can't hang optguard.
///
/// # Errors
///
/// Fails if the shell can't start, or if the command (or anything it started)
/// is still running when the timeout expires.
pub fn run_once(check: &Check, dir: &Path) -> Result<(Outcome, Duration)> {
    let limit = Duration::from_secs(check.timeout_secs);
    let start = Instant::now();
    let mut child = shell(&check.run)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting `{}`", check.run))?;

    // Drain pipes on threads so a chatty command can't deadlock on a full pipe.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());

    let Some(status) = child.wait_timeout(limit)? else {
        kill_tree(&mut child);
        bail!("`{}` timed out after {}s", check.name, check.timeout_secs);
    };
    let elapsed = start.elapsed();

    let mut collect = |rx: mpsc::Receiver<String>| -> Result<String> {
        let left = limit.saturating_sub(start.elapsed());
        rx.recv_timeout(left).or_else(|_| {
            kill_tree(&mut child);
            bail!(
                "`{}` exited, but a process it started in the background kept its output open past the {}s timeout",
                check.name,
                check.timeout_secs
            )
        })
    };
    let outcome = Outcome {
        exit_code: status.code().unwrap_or(-1),
        stdout: collect(stdout)?,
        stderr: collect(stderr)?,
    };
    Ok((outcome, elapsed))
}

/// Run a check `runs` times, returning the first outcome and the median time.
///
/// # Errors
///
/// Fails if any run fails to start or times out, or if the runs disagree
/// (the command is non-deterministic and needs `ignore` patterns).
pub fn measure(check: &Check, dir: &Path, runs: u32) -> Result<Measured> {
    let patterns = check.ignore_patterns()?;
    let (first, elapsed) = run_once(check, dir)?;
    let mut times = vec![elapsed.as_secs_f64() * 1000.0];

    for _ in 1..runs {
        let (outcome, elapsed) = run_once(check, dir)?;
        if crate::diff::compare(check.compare, &patterns, &first, &outcome).is_some() {
            bail!(
                "`{}` gives different results on repeated runs; add `ignore` patterns for the parts that change (timings, dates, random ids)",
                check.name
            );
        }
        times.push(elapsed.as_secs_f64() * 1000.0);
    }

    times.sort_by(f64::total_cmp);
    Ok(Measured {
        outcome: first,
        median_ms: times[times.len() / 2],
    })
}
