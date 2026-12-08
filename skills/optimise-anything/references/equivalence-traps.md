# Equivalence traps

Changes that **look** behaviour-preserving but are not. Check every change against this list.

## Ordering

- **Hash set/map iteration order.** Replacing a list with a set loses order and duplicates. Replacing `dict` with `set` in languages where sets are unordered changes output order.
- **Sort stability.** A stable sort keeps equal elements in input order; switching to an unstable sort, a heap, or a different key changes tie order.
- **Side-effect order.** Merging loops, reordering statements, or batching calls can reorder logs, writes, network calls, and exceptions.
- **Which duplicate wins.** Building a dict from pairs keeps the *last* value; a linear search finds the *first*.

## Evaluation

- **Short-circuiting.** `a() and b()` doesn't call `b` when `a` is false; `all([a(), b()])` calls both.
- **Lazy vs eager.** Generators/iterators are lazy and single-use; lists are eager and reusable. Swapping them changes when side effects happen and whether a second iteration sees data.
- **Number of evaluations.** Inlining a variable that held a function call can call it twice; hoisting can call it zero times when the loop body never runs.
- **Default arguments / closures.** Late binding in closures inside loops (`lambda: i`) captures the final value.

## Numbers

- **Floating point is not associative.** `(a + b) + c != a + (b + c)`. Reordering sums, using `sum()` vs manual loops with different order, or vectorising can change results in the last digits — and those digits may be printed.
- **Integer overflow.** Fixed-width integers (C, Java, Go, Rust release builds) wrap or panic; combining or reordering arithmetic can overflow where the original didn't.
- **Integer vs float division** (`/` vs `//`, `int` truncation toward zero vs floor for negatives).
- **Rounding** (`round()` banker's rounding in Python vs half-up elsewhere).

## Empty, missing, and edge input

- `max([])` raises; a manual loop with `best = 0` returns 0.
- `"".split(",")` returns `[""]`, not `[]`.
- `None` / `null` / `undefined` / `NaN` handling: `x or default` treats `0`, `""`, and `False` as missing too.
- Truthiness: `if items:` vs `if items is not None:` differ for empty collections.

## Mutation and aliasing

- Replacing a copy with a reference: callers may mutate the result and now corrupt your cache or input.
- In-place vs new object: `list.sort()` vs `sorted()`, `a += b` (mutates lists in Python) vs `a = a + b` (new list).
- Functions that mutated their arguments as a side effect — someone may rely on it.

## Errors

- **Exception type and message** are behaviour. Callers catch specific types; tests and users read messages.
- **When** an error is raised: validating up front vs failing halfway through changes partial side effects.
- Catch-all handlers (`except Exception`, `catch (e)`) that you narrow or widen.

## Environment

- Locale, time zones, current time, randomness, environment variables, current working directory, file-system case sensitivity.
- Concurrency: removing a lock, a copy, or an `await` can introduce races that tests rarely catch.
- Recursion depth: rewriting a loop as recursion can hit stack limits on large input.

## Public surface

- Exported names, `__all__`, module-level side effects on import, decorators that register functions, reflection/`getattr` by string, serialization field names, CLI output consumed by scripts.
