//! Deciding whether two outcomes are behaviourally identical.

use regex::Regex;

use crate::config::Compare;
use crate::run::Outcome;

/// How an outcome differs from the baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Difference {
    /// Exit codes differ.
    ExitCode {
        /// Baseline exit code.
        expected: i32,
        /// New exit code.
        actual: i32,
    },
    /// A stream differs; `line` is 1-based.
    Stream {
        /// `"stdout"` or `"stderr"`.
        stream: &'static str,
        /// First differing line number.
        line: usize,
        /// Baseline line (`None` = stream ended).
        expected: Option<String>,
        /// New line (`None` = stream ended).
        actual: Option<String>,
    },
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let show = |s: &Option<String>| {
            s.as_deref()
                .map_or("<end of output>".to_owned(), |l| format!("{l:?}"))
        };
        match self {
            Self::ExitCode { expected, actual } => {
                write!(f, "exit code changed: {expected} → {actual}")
            }
            Self::Stream {
                stream,
                line,
                expected,
                actual,
            } => write!(
                f,
                "{stream} differs at line {line}:\n    expected: {}\n    actual:   {}",
                show(expected),
                show(actual)
            ),
        }
    }
}

/// Replace every match of the ignore patterns with `<ignored>`.
#[must_use]
pub fn normalize(text: &str, patterns: &[Regex]) -> String {
    patterns.iter().fold(text.to_owned(), |acc, re| {
        re.replace_all(&acc, "<ignored>").into_owned()
    })
}

fn first_diff(stream: &'static str, a: &str, b: &str) -> Option<Difference> {
    if a == b {
        return None;
    }
    let (mut la, mut lb) = (a.lines(), b.lines());
    let mut line = 0;
    loop {
        line += 1;
        let (x, y) = (la.next(), lb.next());
        if x != y || (x.is_none() && y.is_none()) {
            return Some(Difference::Stream {
                stream,
                line,
                expected: x.map(str::to_owned),
                actual: y.map(str::to_owned),
            });
        }
    }
}

/// Compare two outcomes under a [`Compare`] mode. `None` means identical.
#[must_use]
pub fn compare(
    mode: Compare,
    ignore: &[Regex],
    expected: &Outcome,
    actual: &Outcome,
) -> Option<Difference> {
    if expected.exit_code != actual.exit_code {
        return Some(Difference::ExitCode {
            expected: expected.exit_code,
            actual: actual.exit_code,
        });
    }
    if mode == Compare::Exit {
        return None;
    }
    let stdout = first_diff(
        "stdout",
        &normalize(&expected.stdout, ignore),
        &normalize(&actual.stdout, ignore),
    );
    if stdout.is_some() || mode == Compare::Output {
        return stdout;
    }
    first_diff(
        "stderr",
        &normalize(&expected.stderr, ignore),
        &normalize(&actual.stderr, ignore),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(code: i32, stdout: &str, stderr: &str) -> Outcome {
        Outcome {
            exit_code: code,
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }

    #[test]
    fn identical_outcomes_match() {
        let a = out(0, "a\nb\n", "");
        assert_eq!(compare(Compare::All, &[], &a, &a), None);
    }

    #[test]
    fn exit_code_always_compared() {
        let d = compare(Compare::Exit, &[], &out(0, "", ""), &out(1, "", ""));
        assert_eq!(
            d,
            Some(Difference::ExitCode {
                expected: 0,
                actual: 1
            })
        );
    }

    #[test]
    fn exit_mode_ignores_output() {
        assert_eq!(
            compare(Compare::Exit, &[], &out(0, "x", ""), &out(0, "y", "")),
            None
        );
    }

    #[test]
    fn output_mode_ignores_stderr() {
        assert_eq!(
            compare(Compare::Output, &[], &out(0, "x", "warn"), &out(0, "x", "")),
            None
        );
    }

    #[test]
    fn all_mode_checks_stderr() {
        assert!(compare(Compare::All, &[], &out(0, "x", "warn"), &out(0, "x", "")).is_some());
    }

    #[test]
    fn reports_first_differing_line() {
        let d = compare(
            Compare::Output,
            &[],
            &out(0, "a\nb\nc\n", ""),
            &out(0, "a\nB\nc\n", ""),
        );
        assert_eq!(
            d,
            Some(Difference::Stream {
                stream: "stdout",
                line: 2,
                expected: Some("b".into()),
                actual: Some("B".into())
            })
        );
    }

    #[test]
    fn reports_missing_lines() {
        let d = compare(
            Compare::Output,
            &[],
            &out(0, "a\nb\n", ""),
            &out(0, "a\n", ""),
        );
        assert!(matches!(
            d,
            Some(Difference::Stream {
                line: 2,
                actual: None,
                ..
            })
        ));
    }

    #[test]
    fn trailing_newline_difference_is_detected() {
        assert!(compare(Compare::Output, &[], &out(0, "a\n", ""), &out(0, "a", "")).is_some());
    }

    #[test]
    fn ignore_patterns_mask_timings() {
        let re = [Regex::new(r"\d+\.\d+s").expect("valid")];
        let a = out(0, "ok in 0.12s\n", "");
        let b = out(0, "ok in 3.40s\n", "");
        assert_eq!(compare(Compare::Output, &re, &a, &b), None);
    }
}
