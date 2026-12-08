---
name: optimise-anything
description: Optimise code in any language — make it faster, shorter, and more compact — while keeping its behaviour exactly the same. Use when asked to optimise, speed up, shorten, compact, simplify, clean up, or refactor code without changing what it does.
---

# Optimise anything (without breaking anything)

**The one rule: the optimised code must do exactly what the original did.** Same outputs, same return values, same errors, same side effects, same public names — for every input, including the weird ones. Faster or shorter code that behaves differently is not an optimisation; it is a bug.

You may change *how* the code works. You may not change *what* it does.

## Scope: what you may and may not touch

**In scope**
- Algorithms and data structures (O(n²) → O(n)).
- Removing duplicated logic, redundant work, and truly dead code.
- Replacing verbose code with equivalent idiomatic constructs.
- Fewer allocations, copies, passes, and I/O calls.
- Collapsing needless variables, branches, and nesting.

**Out of scope — never do these unless the user explicitly asks**
- Changing behaviour, outputs, output format, error messages, or exit codes.
- Renaming or removing anything public: exported functions, classes, CLI flags, config keys, API routes, database columns.
- Changing function signatures used outside the file.
- Adding, removing, or upgrading dependencies.
- Reformatting or "tidying" code you are not otherwise optimising.
- "Fixing" bugs you notice. Report them separately; a silent fix is a behaviour change.
- Deleting comments that explain *why*, licence headers, or type annotations.
- Touching tests to make them pass.

When something is borderline, **leave it as is and mention it** in your report.

## Workflow

### 1. Understand before you touch

- Read the whole unit you will optimise and everything that calls it.
- Identify the **contract**: inputs, outputs, side effects (files, network, logs, globals, mutation of arguments), errors raised, and ordering guarantees.
- Ask yourself what "optimise" means here: speed, memory, size/compactness, or readability. If unclear, default to **compactness and clarity first, speed where it's free**, and never at the expense of correctness.

### 2. Lock the behaviour down (do not skip)

You need proof that behaviour is unchanged. In order of preference:

1. **Existing tests.** Run them now and record the result. If they fail before you start, stop and tell the user — you cannot prove you didn't break something that was already broken.
2. **optguard** (if available): record a baseline of what the code does, then verify after each change.
   ```bash
   optguard init          # creates optguard.toml — edit the checks
   optguard baseline      # record outputs, exit codes, timing, code size
   # ...optimise...
   optguard verify        # fails if any behaviour changed
   ```
3. **Characterisation tests.** If there are no tests, write a few that capture current behaviour — including edge cases: empty input, one element, duplicates, very large values, `None`/`null`, unicode, negative numbers, error paths. Assert on what the code *does*, even if it looks wrong.

### 3. Optimise in small, verified steps

- One kind of change at a time. After each one, run the checks.
- If a check fails, **revert that step** rather than patching around it.
- Prefer the transformations in [references/safe-transforms.md](references/safe-transforms.md).
- Before every change, check it against [references/equivalence-traps.md](references/equivalence-traps.md) — the changes that *look* equivalent but aren't.
- For language-specific idioms and traps see [references/languages.md](references/languages.md).

### 4. Measure, don't guess

- For speed claims, time the code before and after on realistic input (optguard does this; otherwise use the language's benchmark tool). Use release/optimised builds.
- For compactness, compare line counts of the code you changed.
- If a change makes the code longer **and** isn't measurably faster, don't make it.
- Don't trade readability for gains under ~5% unless the user asked for maximum speed.

### 5. Report

Finish with a short report:

```
## Optimisation report
Behaviour: unchanged — 42/42 tests pass, optguard verify: 6/6 checks identical
Size:      214 → 131 lines (-39%)
Speed:     report job 1.84s → 0.21s (8.8x) on 10k rows

Changes
1. Replaced nested loop lookup with a dict (O(n²) → O(n)).
2. Merged three passes over `orders` into one.
3. Removed unused helper `_legacy_fmt` (no references, not exported).

Left alone (needs your decision)
- `parse_date` swallows all exceptions; changing that would change behaviour.
```

Never claim behaviour is unchanged without having run something that shows it.

## Final checklist

- [ ] Tests / optguard baseline recorded **before** the first change.
- [ ] Every public name, signature, output format, and error is unchanged.
- [ ] No dependency, config, or test changes.
- [ ] All checks pass **after** the last change.
- [ ] Each change was checked against the equivalence traps.
- [ ] Speed claims are backed by measurements.
- [ ] Report lists changes, numbers, and anything left alone.
