# Language notes

Idioms that compact code safely, and traps specific to each language. Always respect the project's minimum language version — don't use syntax it doesn't support.

## Python

**Compact safely:** comprehensions, `enumerate`, `zip`, `any`/`all`, `sum` with generators, `collections.Counter` / `defaultdict`, `dict.get`, f-strings, `with` for resources, `itertools` (`chain`, `groupby` on sorted data), `functools.cache` for pure functions.

**Traps:**
- `dict` keeps insertion order; `set` does not.
- `max`/`min`/`statistics` raise on empty input; pass `default=` to keep a manual loop's fallback.
- `a += b` mutates lists in place; `a = a + b` creates a new list.
- Mutable default arguments (`def f(x=[])`) are shared between calls — don't introduce them.
- `round(2.5) == 2` (banker's rounding).
- `is` vs `==`: never swap them.
- Generators are single-use.

**Speed:** `set`/`dict` membership, `str.join`, local variable caching in hot loops, `bisect` for sorted data, built-ins over manual loops. Profile with `cProfile` / `py-spy`; time with `timeit`.

## JavaScript / TypeScript

**Compact safely:** `map`/`filter`/`reduce`, destructuring, optional chaining `?.`, nullish coalescing `??`, spread, `Object.entries`, `Array.prototype.includes`, `Set`/`Map` for lookups, template literals.

**Traps:**
- `||` treats `0`, `""`, `false`, `NaN` as missing; `??` only treats `null`/`undefined` as missing. Swapping them changes behaviour.
- `==` vs `===` coercion.
- `Array.prototype.sort` sorts as **strings** by default and mutates; `toSorted` doesn't mutate.
- `forEach` ignores `await`; `for...of` with `await` is sequential; `Promise.all` is concurrent and fails fast — three different behaviours.
- Object key order: integer-like keys come first.
- `this` binding changes when converting `function` to arrow functions.
- In TypeScript, don't loosen types (`any`) to make code shorter.

**Speed:** `Map`/`Set` over objects/arrays for lookups, avoid repeated DOM queries, batch DOM writes, avoid creating closures in hot loops.

## Rust

**Compact safely:** iterator chains, `?`, `if let` / `let ... else`, `matches!`, `Option`/`Result` combinators (`map`, `and_then`, `unwrap_or_else`), `entry` API on maps, `#[derive]` for boilerplate traits.

**Traps:**
- `HashMap` iteration order is random; `BTreeMap` is sorted.
- Integer overflow panics in debug and wraps in release; `checked_*` / `wrapping_*` make intent explicit.
- `sort` is stable, `sort_unstable` is not.
- Removing a `.clone()` can change ownership and therefore drop order (and `Drop` side effects).
- `as` casts truncate silently.

**Speed:** fewer allocations (`with_capacity`, reuse buffers, borrow instead of clone), iterators over indexing, `FxHashMap` for non-adversarial keys. Always measure with `--release`.

## Go

**Compact safely:** `range`, multiple assignment, early returns, `strings.Builder`, `maps`/`slices` std packages (`slices.Contains`, `slices.Sort`).

**Traps:**
- Map iteration order is randomised on purpose.
- Slices share backing arrays: `append` may or may not copy.
- Loop variable capture changed in Go 1.22; check the module's `go` version.
- `nil` slice vs empty slice differ in JSON (`null` vs `[]`).
- Error wrapping: changing `%w` to `%v` breaks `errors.Is`.

**Speed:** pre-size slices/maps with `make(..., n)`, `strings.Builder`, avoid `fmt` in hot paths, `sync.Pool` only with profiling evidence. Profile with `pprof`.

## Java / Kotlin / C#

**Compact safely:** streams/LINQ for simple pipelines, enhanced for-loops, `var`, records/data classes for pure data holders, `Map.computeIfAbsent` / `getOrAdd` patterns, `try-with-resources` / `use` / `using`.

**Traps:**
- `HashMap` / `HashSet` order is unspecified; `LinkedHashMap` keeps insertion order.
- Streams/LINQ are lazy — side effects in them run later or not at all. LINQ queries re-run on every enumeration.
- `==` on objects/strings (Java) compares references.
- Boxed integer caching (`Integer` between -128 and 127).
- Parallel streams change ordering and thread-safety requirements.

## SQL

**Compact safely:** CTEs instead of repeated subqueries, `EXISTS` instead of `COUNT(*) > 0`, set-based updates instead of row-by-row loops.

**Traps:**
- Without `ORDER BY`, row order is undefined — a rewrite can change it.
- `NOT IN` with `NULL`s returns nothing; `NOT EXISTS` doesn't behave the same.
- `UNION` removes duplicates, `UNION ALL` doesn't.
- `COUNT(col)` skips `NULL`s, `COUNT(*)` doesn't.
- Check the query plan (`EXPLAIN`) before and after; add indexes only if asked.

## Shell

**Traps:** quoting, word splitting, `set -e` interactions with pipelines and `&&`, `[ ]` vs `[[ ]]`, GNU vs BSD tool flags. Prefer readability; compaction in shell often breaks on filenames with spaces.
