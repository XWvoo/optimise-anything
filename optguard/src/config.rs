//! `optguard.toml`: what to run and which source files to measure.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};

/// Default config file name.
pub const CONFIG_FILE: &str = "optguard.toml";

/// Template written by `optguard init`.
pub const TEMPLATE: &str = r#"# optguard: prove an optimisation didn't change behaviour.
#   optguard baseline   record what the code does now
#   optguard verify     after optimising: same behaviour? faster? smaller?

# Source files to measure (lines / bytes). Folders are searched recursively.
paths = ["src"]
# Only count files with these extensions (leave empty for all files).
extensions = []
# How many times to run each check when timing it (the median is used).
runs = 3

# One [[check]] per command whose behaviour must not change.
# compare = "output" (stdout + exit code, default) | "all" (+ stderr) | "exit" (exit code only)
# ignore  = regexes for parts of the output that legitimately change (timings, dates).

[[check]]
name = "tests"
run = "echo replace me with your test command, e.g. pytest -q / npm test / cargo test"
compare = "exit"

# [[check]]
# name = "cli output"
# run = "python app.py < examples/input.txt"
# ignore = ['\d+\.\d+s']
"#;

/// What part of a command's result must stay identical.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compare {
    /// stdout and exit code.
    #[default]
    Output,
    /// stdout, stderr and exit code.
    All,
    /// Exit code only (for test suites whose output contains timings).
    Exit,
}

/// One command whose behaviour must not change.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// Display name.
    pub name: String,
    /// Shell command to run (`sh -c` on Unix, `cmd /C` on Windows).
    pub run: String,
    /// What must stay identical.
    #[serde(default)]
    pub compare: Compare,
    /// Regexes; matches are replaced with `<ignored>` before comparing.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Kill the command after this many seconds.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_timeout() -> u64 {
    300
}

fn default_runs() -> u32 {
    3
}

/// The whole `optguard.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Source paths to measure.
    #[serde(default)]
    pub paths: Vec<PathBuf>,
    /// Extensions to include when measuring (empty = all).
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Timing runs per check.
    #[serde(default = "default_runs")]
    pub runs: u32,
    /// The checks.
    #[serde(default, rename = "check")]
    pub checks: Vec<Check>,
}

impl Config {
    /// Parse and validate config text.
    ///
    /// # Errors
    ///
    /// Fails on invalid TOML, no checks, duplicate names, or bad regexes.
    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(text).context("invalid optguard.toml")?;
        if cfg.checks.is_empty() {
            bail!("optguard.toml has no [[check]] entries");
        }
        if cfg.runs == 0 {
            bail!("`runs` must be at least 1");
        }
        let mut seen = std::collections::HashSet::new();
        for check in &cfg.checks {
            if !seen.insert(check.name.as_str()) {
                bail!("duplicate check name `{}`", check.name);
            }
            check.ignore_patterns()?;
        }
        Ok(cfg)
    }

    /// Load from a file.
    ///
    /// # Errors
    ///
    /// Fails if the file can't be read or is invalid.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| {
            format!(
                "reading {} (run `optguard init` to create one)",
                path.display()
            )
        })?;
        Self::parse(&text).with_context(|| format!("in {}", path.display()))
    }
}

impl Check {
    /// Compile the `ignore` regexes.
    ///
    /// # Errors
    ///
    /// Fails if a pattern is not a valid regex.
    pub fn ignore_patterns(&self) -> Result<Vec<Regex>> {
        self.ignore
            .iter()
            .map(|p| {
                Regex::new(p).with_context(|| format!("bad ignore regex `{p}` in `{}`", self.name))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_is_valid() {
        let cfg = Config::parse(TEMPLATE).expect("template parses");
        assert_eq!(cfg.checks.len(), 1);
        assert_eq!(cfg.checks[0].compare, Compare::Exit);
    }

    #[test]
    fn defaults_apply() {
        let cfg = Config::parse("[[check]]\nname='a'\nrun='true'").expect("parses");
        assert_eq!(cfg.runs, 3);
        assert_eq!(cfg.checks[0].compare, Compare::Output);
        assert_eq!(cfg.checks[0].timeout_secs, 300);
    }

    #[test]
    fn rejects_duplicate_names() {
        let err = Config::parse("[[check]]\nname='a'\nrun='x'\n[[check]]\nname='a'\nrun='y'")
            .expect_err("duplicate");
        assert!(err.to_string().contains("duplicate"));
    }

    #[test]
    fn rejects_bad_regex() {
        assert!(Config::parse("[[check]]\nname='a'\nrun='x'\nignore=['(']").is_err());
    }

    #[test]
    fn rejects_unknown_keys() {
        assert!(Config::parse("[[check]]\nname='a'\nrun='x'\ncompre='exit'").is_err());
    }

    #[test]
    fn rejects_empty_config() {
        assert!(Config::parse("paths = ['src']").is_err());
    }
}
