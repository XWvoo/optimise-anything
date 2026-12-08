# optimise-anything

**Make code faster and shorter, with proof that it still does exactly the same thing.**

[![CI](https://github.com/XWvoo/optimise-anything/actions/workflows/ci.yml/badge.svg)](https://github.com/XWvoo/optimise-anything/actions/workflows/ci.yml)
![language](https://img.shields.io/badge/optguard-Rust-orange)
![license](https://img.shields.io/badge/license-MIT-blue)

Ask an AI agent to "optimise this" and you often get code that is shorter, faster… and subtly different. A `list` becomes a `set` and the output order changes. `||` becomes `??`. A regex "simplification" starts counting numbers as words. The tests that would catch it don't exist.

This repo fixes that with two parts:

| | What it is | What it does |
|---|---|---|
| 🧠 **[The skill](skills/optimise-anything/SKILL.md)** | An Agent Skill for Claude Code and other coding agents | Teaches the agent a strict method: lock behaviour down first, use only safe transformations, check every change against a list of equivalence traps, measure, report |
| 🛡️ **[optguard](optguard)** | A Rust CLI, works with any language | Records what your code does (outputs, exit codes, errors), then after optimising proves it still does exactly that, and shows how much faster and smaller it got |

## See it work

Two real examples in [`examples/`](examples). Each has the original code, an optimised version, and an optguard config. CI runs them on every push.

**Python: a sales report** ([before](examples/python-sales-report/before/report.py) → [after](examples/python-sales-report/after/report.py))

```text
$ examples/demo.sh python-sales-report
verifying 3 checks against baseline

  ✔ full report              same     234ms → 21ms  11.4x faster
  ✔ usage error              same     15ms → 19ms  (too fast to compare)
  ✔ empty file               same     15ms → 16ms  (too fast to compare)

  code   105 → 47 code lines (-55.2%), 2.9 KB → 2.0 KB

BEHAVIOUR UNCHANGED — all checks identical
```

**JavaScript: word statistics** ([before](examples/js-word-stats/before/wordstats.js) → [after](examples/js-word-stats/after/wordstats.js)): 86 → 25 code lines (-71%), identical output.

**And when an "optimisation" breaks something:** [this version](examples/js-word-stats/broken/wordstats.js) swaps `/[a-z]+/` for the shorter `/\w+/`. It looks harmless and even gives the same result on the main data, but `\w` also matches digits:

```text
$ examples/demo.sh js-word-stats broken
  ✔ word stats               same     47ms → 38ms  1.2x faster
  ✔ usage error              same     26ms → 26ms  ≈ same speed
  ✘ empty and odd input      CHANGED
      stdout differs at line 5:
          expected: "total words: 5"
          actual:   "total words: 6"

BEHAVIOUR CHANGED — 1 of 3 checks differ          (exit code 1)
```

## Install

**The skill** (Claude Code, all projects):

```bash
curl -fsSL https://raw.githubusercontent.com/XWvoo/optimise-anything/main/install.sh | sh
```

Just this project: `./install.sh --project`. Other agents: `./install.sh --dir path/to/skills`, or paste [`SKILL.md`](skills/optimise-anything/SKILL.md) into your project rules / `AGENTS.md`.

**optguard** (needs [Rust](https://rustup.rs)):

```bash
cargo install --git https://github.com/XWvoo/optimise-anything optguard
```

Then just ask your agent: *"optimise `src/report.py`"*. The skill loads automatically, and it uses optguard if it's installed.

## How the skill keeps code working

The one rule: **change *how* the code works, never *what* it does.**

1. **Understand the contract.** Inputs, outputs, side effects, errors, ordering.
2. **Lock behaviour down** before touching anything: existing tests, an optguard baseline, or new characterisation tests that capture current behaviour, edge cases included.
3. **Small verified steps.** One kind of change at a time, checks after each, revert on failure.
4. **Only safe transformations** ([catalogue](skills/optimise-anything/references/safe-transforms.md)), each checked against the **[equivalence traps](skills/optimise-anything/references/equivalence-traps.md)**: ordering, short-circuiting, float associativity, empty input, aliasing, error types, and more. There are also **[per-language notes](skills/optimise-anything/references/languages.md)** for Python, JS/TS, Rust, Go, Java/Kotlin/C#, SQL and shell.
5. **Measure and report.** Numbers, not vibes, plus a list of anything left alone because it would change behaviour.

It also has a hard **out-of-scope list**: no renaming public APIs, no changing output formats or error messages, no dependency changes, no silent bug fixes, no touching tests to make them pass.

## optguard

```bash
optguard init        # create optguard.toml
optguard baseline    # record current behaviour, timing and code size
# ...optimise...
optguard verify      # exit 0 = identical, 1 = behaviour changed, 2 = error
```

```toml
# optguard.toml
paths = ["src"]          # source to measure
extensions = ["py"]
runs = 3                 # timing runs per check (median)

[[check]]
name = "tests"
run = "pytest -q"
compare = "exit"         # test output has timings, so only pass/fail matters

[[check]]
name = "cli output"
run = "python app.py < fixtures/input.txt"
ignore = ['\d+\.\d+s']   # mask parts that legitimately change

[[check]]
name = "bad input"
run = "python app.py --bogus"
compare = "all"          # stdout + stderr + exit code must all match
```

- **Compare modes:** `output` (stdout + exit code, default), `all` (+ stderr), `exit`.
- **Catches flaky checks:** if a command gives different results on repeated runs during `baseline`, optguard refuses and tells you to add `ignore` patterns. A baseline you can't trust is worse than none.
- **Shows the first differing line,** with expected vs actual.
- **Timeouts** per check (`timeout_secs`, default 300) that stop the command *and everything it started*, so a stray background process can never hang optguard.
- **Flags checks that already fail** when recording the baseline, because you can't prove you didn't break something that was already broken.
- **`--json`** output for CI and agents.
- Language-agnostic: anything you can run from a shell works.

Built in Rust: one small binary, no runtime. 29 tests (unit and end-to-end), clippy-clean, CI on Linux, macOS and Windows. Prebuilt binaries are attached to each [release](https://github.com/XWvoo/optimise-anything/releases).

## Repository layout

```
skills/optimise-anything/     the Agent Skill
  SKILL.md                    workflow, scope rules, checklist
  references/                 safe transforms, equivalence traps, language notes
optguard/                     the Rust CLI
examples/                     before / after / broken demos + optguard configs
```

## Contributing

New equivalence traps and language notes are the most valuable contributions. Each trap should include a concrete "looks the same but isn't" example. New examples need a `before/`, an `after/`, and an `optguard.toml` that passes in CI.

## License

MIT
