//! The `optguard` command-line tool.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use optguard::config::{CONFIG_FILE, Config, TEMPLATE};
use optguard::size::CodeSize;
use optguard::{Baseline, CheckResult, Verdict};

/// Prove an optimisation didn't change behaviour.
///
/// Record what your code does, optimise it, then verify it still does exactly
/// that — and see how much faster and smaller it got.
#[derive(Debug, Parser)]
#[command(
    version,
    about,
    after_help = "WORKFLOW:\n  optguard init        create optguard.toml, then edit the checks\n  optguard baseline    record current behaviour\n  ...optimise...\n  optguard verify      exit 0 = same behaviour, 1 = changed, 2 = error"
)]
struct Cli {
    /// Path to the config file
    #[arg(short, long, global = true, default_value = CONFIG_FILE)]
    config: PathBuf,

    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Create a starter optguard.toml
    Init {
        /// Overwrite an existing config
        #[arg(long)]
        force: bool,
    },
    /// Record what every check does right now
    Baseline {
        /// Timing runs per check (overrides the config)
        #[arg(long)]
        runs: Option<u32>,
    },
    /// Re-run the checks and compare against the baseline
    Verify {
        /// Timing runs per check (overrides the config)
        #[arg(long)]
        runs: Option<u32>,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(2)
        }
    }
}

struct Style(bool);

impl Style {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.0 {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

fn root_of(config: &Path) -> PathBuf {
    match config.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn load(path: &Path, runs: Option<u32>) -> Result<Config> {
    let mut cfg = Config::load(path)?;
    if let Some(r) = runs {
        if r == 0 {
            bail!("--runs must be at least 1");
        }
        cfg.runs = r;
    }
    Ok(cfg)
}

fn run(cli: Cli) -> Result<bool> {
    let style = Style(std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none());
    let root = root_of(&cli.config);

    match cli.command {
        Cmd::Init { force } => {
            if cli.config.exists() && !force {
                bail!(
                    "{} already exists (use --force to overwrite)",
                    cli.config.display()
                );
            }
            std::fs::write(&cli.config, TEMPLATE)
                .with_context(|| format!("writing {}", cli.config.display()))?;
            eprintln!(
                "created {} — edit the [[check]] entries, then run `optguard baseline`",
                cli.config.display()
            );
            Ok(true)
        }
        Cmd::Baseline { runs } => {
            let cfg = load(&cli.config, runs)?;
            eprintln!(
                "recording baseline ({}, {} each)\n",
                plural(cfg.checks.len(), "check"),
                plural(cfg.runs as usize, "run")
            );
            let mut failing = 0;
            let baseline = Baseline::record(&cfg, &root, |name, m| {
                let code = m.outcome.exit_code;
                let exit = if code == 0 {
                    "exit 0".to_owned()
                } else {
                    failing += 1;
                    style.paint("33", &format!("exit {code}"))
                };
                eprintln!(
                    "  {} {name:<24} {exit}  {}",
                    style.paint("32", "●"),
                    fmt_ms(m.median_ms)
                );
            })?;
            if failing > 0 {
                eprintln!(
                    "\n  {} {} exited non-zero. That is now the expected behaviour; if a test suite is already failing, fix it before optimising.",
                    style.paint("33", "note:"),
                    plural(failing, "check")
                );
            }
            baseline.save(&root)?;
            eprintln!("\n  code   {}", fmt_size(&baseline.size));
            eprintln!("\nbaseline saved. Optimise, then run `optguard verify`.");
            Ok(true)
        }
        Cmd::Verify { runs, json } => {
            let cfg = load(&cli.config, runs)?;
            let baseline = Baseline::load(&root)?;
            if !json {
                eprintln!(
                    "verifying {} against baseline\n",
                    plural(cfg.checks.len(), "check")
                );
            }
            let result = optguard::verify(&cfg, &root, &baseline, |c| {
                if !json {
                    print_check(&style, c);
                }
            })?;

            if json {
                let mut out = std::io::stdout().lock();
                serde_json::to_writer_pretty(&mut out, &result)?;
                writeln!(out)?;
            } else {
                eprintln!(
                    "\n  code   {}",
                    fmt_size_change(&result.size_before, &result.size_after)
                );
                let changed = result
                    .checks
                    .iter()
                    .filter(|c| !matches!(c.verdict, Verdict::Same))
                    .count();
                if result.passed() {
                    eprintln!(
                        "\n{}",
                        style.paint("1;32", "BEHAVIOUR UNCHANGED — all checks identical")
                    );
                } else {
                    eprintln!(
                        "\n{}",
                        style.paint(
                            "1;31",
                            &format!(
                                "BEHAVIOUR CHANGED — {changed} of {} checks differ",
                                result.checks.len()
                            )
                        )
                    );
                }
            }
            Ok(result.passed())
        }
    }
}

fn print_check(style: &Style, c: &CheckResult) {
    let timing = match (c.before_ms, c.after_ms) {
        (Some(b), Some(a)) => format!("{} → {}  {}", fmt_ms(b), fmt_ms(a), speedup(b, a)),
        _ => String::new(),
    };
    match &c.verdict {
        Verdict::Same => eprintln!(
            "  {} {:<24} same     {timing}",
            style.paint("32", "✔"),
            c.name
        ),
        Verdict::Changed { difference } => {
            eprintln!(
                "  {} {:<24} {}",
                style.paint("31", "✘"),
                c.name,
                style.paint("31", "CHANGED")
            );
            for line in difference.lines() {
                eprintln!("      {line}");
            }
        }
        Verdict::Failed { error } => {
            eprintln!(
                "  {} {:<24} {}  {error}",
                style.paint("31", "✘"),
                c.name,
                style.paint("31", "FAILED")
            );
        }
        Verdict::NotInBaseline => eprintln!(
            "  {} {:<24} not in baseline — run `optguard baseline` again",
            style.paint("33", "?"),
            c.name
        ),
    }
    if c.command_changed {
        eprintln!(
            "      {}",
            style.paint("33", "note: command changed since baseline")
        );
    }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn fmt_ms(ms: f64) -> String {
    if ms >= 1000.0 {
        format!("{:.2}s", ms / 1000.0)
    } else {
        format!("{ms:.0}ms")
    }
}

fn speedup(before: f64, after: f64) -> String {
    if before < 20.0 || after <= 0.0 {
        return "(too fast to compare)".to_owned();
    }
    let ratio = before / after;
    if (0.95..=1.05).contains(&ratio) {
        "≈ same speed".to_owned()
    } else if ratio > 1.0 {
        format!("{ratio:.1}x faster")
    } else {
        format!("{:.1}x slower", 1.0 / ratio)
    }
}

fn fmt_bytes(b: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let kb = b as f64 / 1024.0;
    if kb >= 1.0 {
        format!("{kb:.1} KB")
    } else {
        format!("{b} B")
    }
}

fn fmt_size(s: &CodeSize) -> String {
    format!(
        "{} files, {} lines ({} code), {}",
        s.files,
        s.lines,
        s.code_lines,
        fmt_bytes(s.bytes)
    )
}

fn fmt_size_change(a: &CodeSize, b: &CodeSize) -> String {
    #[allow(clippy::cast_precision_loss)]
    let pct = if a.code_lines == 0 {
        0.0
    } else {
        (b.code_lines as f64 - a.code_lines as f64) / a.code_lines as f64 * 100.0
    };
    format!(
        "{} → {} code lines ({pct:+.1}%), {} → {}",
        a.code_lines,
        b.code_lines,
        fmt_bytes(a.bytes),
        fmt_bytes(b.bytes)
    )
}
