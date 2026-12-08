# Safe transformations

Changes that preserve behaviour **when their conditions hold**. Always check the condition — it's where the bugs hide.

## Algorithmic (biggest wins)

| Transformation | Safe when |
|---|---|
| Repeated linear search (`x in list` inside a loop) → hash set/map lookup | Elements are hashable and equality matches hashing; order of results doesn't depend on the search order |
| Nested loop join → build an index (dict/map) once, then look up | Same as above; duplicates handled the same way (first match vs last match!) |
| Sort then take first k → heap / partial sort / single min/max pass | Ties are broken the same way (stable order matters if the original sorted stably) |
| Recompute in loop → compute once before the loop (hoisting) | The expression has no side effects and its inputs don't change inside the loop |
| Recursive recomputation → memoisation | Function is pure; arguments are hashable; cache can't grow unbounded in a way that matters |
| Multiple passes over the same data → one pass | Passes don't depend on each other's complete results; side effects stay in the same order |
| String concatenation in a loop → join / builder | Always safe for the result; check nothing reads the partial string mid-loop |
| Repeated I/O / queries in a loop → batch | Ordering, transactions, and error behaviour on partial failure stay the same |

## Compaction (shorter, same meaning)

| From | To | Safe when |
|---|---|---|
| Loop that builds a list | Comprehension / `map` / `filter` / iterator chain | Loop has no other side effects or early exits you'd lose |
| `if c: return True else: return False` | `return c` | `c` is already a boolean (not a truthy object the caller inspects) |
| Nested `if a: if b:` | `if a and b:` | No `else` attached to the inner `if` |
| Deep nesting | Early returns / guard clauses | Every path still returns the same value and runs the same cleanup |
| Manual index loop | `for x in items` / `enumerate` / `zip` | Index isn't used for mutation of the same collection |
| Duplicate blocks | One helper function | Blocks are truly identical, including error handling |
| Temporary variable used once | Inline it | Evaluation order and number of evaluations stay the same |
| Manual min/max/sum/any/all loops | Built-in | Empty-input behaviour is the same (built-ins may raise or return defaults!) |
| `x = x + 1` style | `x += 1` | For mutable types in some languages `+=` mutates in place — check aliasing |

## Removing code

| Removal | Safe when |
|---|---|
| Unused local variable | Its initialiser has no side effects |
| Unused private function | Search the **whole** repo, including strings, reflection, decorators, routing tables, templates, config, and `__all__`/exports |
| Unreachable branch | You can prove the condition is impossible, not just unlikely |
| Redundant check | An earlier check *in the same path* guarantees it; type systems or callers outside your view don't count |
| Commented-out code | Usually safe, but ask if it looks like a deliberate note |

## Performance micro-steps (only when profiling says so)

- Avoid repeated attribute/property lookups in hot loops (cache in a local) — if the value can't change.
- Pre-size arrays/buffers when the final size is known.
- Use buffered I/O; write output once instead of many small writes — if output interleaving with stderr or other processes doesn't matter.
- Move invariant regex compilation, parsing, or object construction out of loops.
