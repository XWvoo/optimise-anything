//! optguard: prove that an optimisation didn't change behaviour.
//!
//! 1. `baseline` runs every check in `optguard.toml` and records what it did
//!    (exit code, output), how long it took, and how big the source code is.
//! 2. You (or your AI agent) optimise the code.
//! 3. `verify` runs the checks again: any behavioural difference fails, and
//!    the speed and size changes are reported.

pub mod config;
pub mod diff;
pub mod run;
pub mod size;

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use config::{Compare, Config};
use diff::Difference;
use run::Measured;
use size::CodeSize;

/// Folder where the baseline is stored.
pub const STATE_DIR: &str = ".optguard";
/// Baseline file name inside [`STATE_DIR`].
pub const BASELINE_FILE: &str = "baseline.json";

/// A check as recorded in the baseline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedCheck {
    /// Check name.
    pub name: String,
    /// Command that was run.
    pub run: String,
    /// Compare mode used.
    pub compare: Compare,
    /// What it produced and how long it took.
    pub measured: Measured,
}

/// Everything `optguard baseline` records.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Baseline {
    /// Format version.
    pub version: u32,
    /// Recorded checks, in config order.
    pub checks: Vec<RecordedCheck>,
    /// Source size at baseline time.
    pub size: CodeSize,
}

impl Baseline {
    /// Record a new baseline by running every check.
    ///
    /// `on_check` is called after each check with its name and result, for
    /// progress output.
    ///
    /// # Errors
    ///
    /// Fails if a check can't run, times out, or is non-deterministic.
    pub fn record(
        cfg: &Config,
        root: &Path,
        mut on_check: impl FnMut(&str, &Measured),
    ) -> Result<Self> {
        let mut checks = Vec::with_capacity(cfg.checks.len());
        for check in &cfg.checks {
            let measured = run::measure(check, root, cfg.runs)
                .with_context(|| format!("recording `{}`", check.name))?;
            on_check(&check.name, &measured);
            checks.push(RecordedCheck {
                name: check.name.clone(),
                run: check.run.clone(),
                compare: check.compare,
                measured,
            });
        }
        let size = size::measure(root, &cfg.paths, &cfg.extensions)?;
        Ok(Self {
            version: 1,
            checks,
            size,
        })
    }

    /// Save to `<root>/.optguard/baseline.json`.
    ///
    /// # Errors
    ///
    /// Fails if the file can't be written.
    pub fn save(&self, root: &Path) -> Result<()> {
        let dir = root.join(STATE_DIR);
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        std::fs::write(dir.join(".gitignore"), "*\n")?;
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(dir.join(BASELINE_FILE), json).context("writing baseline")
    }

    /// Load from `<root>/.optguard/baseline.json`.
    ///
    /// # Errors
    ///
    /// Fails if there is no baseline or it can't be parsed.
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join(STATE_DIR).join(BASELINE_FILE);
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!(
                "no baseline at {} — run `optguard baseline` first",
                path.display()
            )
        })?;
        serde_json::from_str(&text)
            .context("baseline file is corrupt; run `optguard baseline` again")
    }
}

/// The verdict for one check.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Verdict {
    /// Behaviour identical.
    Same,
    /// Behaviour changed.
    Changed {
        /// Human-readable description of the first difference.
        difference: String,
    },
    /// Could not run (timeout, crash of the shell, …).
    Failed {
        /// Why.
        error: String,
    },
    /// The check is in the config but not in the baseline.
    NotInBaseline,
}

/// Result of verifying one check.
#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    /// Check name.
    pub name: String,
    /// The verdict.
    #[serde(flatten)]
    pub verdict: Verdict,
    /// Median time at baseline, ms.
    pub before_ms: Option<f64>,
    /// Median time now, ms.
    pub after_ms: Option<f64>,
    /// The command differs from the one in the baseline.
    pub command_changed: bool,
}

/// Result of `optguard verify`.
#[derive(Debug, Clone, Serialize)]
pub struct Verification {
    /// One entry per configured check.
    pub checks: Vec<CheckResult>,
    /// Code size at baseline.
    pub size_before: CodeSize,
    /// Code size now.
    pub size_after: CodeSize,
}

impl Verification {
    /// True when every check behaved identically.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.checks
            .iter()
            .all(|c| matches!(c.verdict, Verdict::Same))
    }
}

/// Re-run every check and compare against the baseline.
///
/// # Errors
///
/// Fails only on config problems; check failures are reported as [`Verdict`]s.
pub fn verify(
    cfg: &Config,
    root: &Path,
    baseline: &Baseline,
    mut on_check: impl FnMut(&CheckResult),
) -> Result<Verification> {
    let mut checks = Vec::with_capacity(cfg.checks.len());
    for check in &cfg.checks {
        let recorded = baseline.checks.iter().find(|r| r.name == check.name);
        let result = match recorded {
            None => CheckResult {
                name: check.name.clone(),
                verdict: Verdict::NotInBaseline,
                before_ms: None,
                after_ms: None,
                command_changed: false,
            },
            Some(rec) => {
                let patterns = check.ignore_patterns()?;
                let (verdict, after_ms) = match run::measure(check, root, cfg.runs) {
                    Ok(now) => {
                        let verdict = match diff::compare(
                            check.compare,
                            &patterns,
                            &rec.measured.outcome,
                            &now.outcome,
                        ) {
                            None => Verdict::Same,
                            Some(d) => Verdict::Changed {
                                difference: describe(&d),
                            },
                        };
                        (verdict, Some(now.median_ms))
                    }
                    Err(e) => (
                        Verdict::Failed {
                            error: format!("{e:#}"),
                        },
                        None,
                    ),
                };
                CheckResult {
                    name: check.name.clone(),
                    verdict,
                    before_ms: Some(rec.measured.median_ms),
                    after_ms,
                    command_changed: rec.run != check.run,
                }
            }
        };
        on_check(&result);
        checks.push(result);
    }
    let size_after = size::measure(root, &cfg.paths, &cfg.extensions)?;
    Ok(Verification {
        checks,
        size_before: baseline.size,
        size_after,
    })
}

fn describe(d: &Difference) -> String {
    d.to_string()
}
