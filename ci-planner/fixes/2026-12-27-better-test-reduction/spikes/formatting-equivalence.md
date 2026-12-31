# Spike 1 — Which formatting changes can CI ignore?

**Recommendation.** Use Tree Hugger's Rust syntax tree to recognize specific
rewrites. Start with layout and optional separators in ordinary Rust lists.
Keep a separate check for observable bytes and positions before suppressing
work or accepting earlier evidence. Use `rustfmt` to generate regression
fixtures. Matching formatter output alone failed three executable controls.

## What happened on real files

At `5dccc3d796`, the probe sampled 300 of 7,101 tracked Rust files with
`/src/` or `/tests/` in their path, covering 30 top-level directories. It
took the first 300 paths ordered by SHA-256 of the repository-relative name.
It ran `rustfmt` on disposable copies with edition 2024, the root tab setting
and child traversal disabled. This samples formatting behavior across
packages without changing the working tree. It does not reproduce package
discovery, per-crate editions or nested settings of `cargo fmt --all`.

The formatter rewrote **221 files**. The other 79 were already stable.

| Comparator | Rewritten files classified as equivalent | Seconds for both sides |
|---|---:|---:|
| Parse as `proc_macro2::TokenStream` and compare display text | 25 / 221 (11.3%) | 1.13–2.04 |
| Compare Tree-sitter node kinds, nesting and leaves, retaining literals and doc comments | 25 / 221 (11.3%) | 1.80–2.89 |
| Run the same `rustfmt` again on both versions and compare bytes | 221 / 221 (100%) | 2.80 |

These are prototypes, independent of the production Tree Hugger and planner
code. The last row measures formatter stability on its own output. It
cannot establish equivalence or predict CI savings. The timing ranges cover two
local runs over 300 file pairs and 13 controls. Rust timings cover parsing
and serialization, excluding file I/O. Formatter timings include two batch
processes and file I/O. Use these only to size a follow-up benchmark.

Among the 196 pairs distinguished by both parsers, 85 differed only in
commas, 8 had equal token multisets in a different order, 16 had equal
multisets after dropping commas, and 87 had other differences. These bins
use flattened token text and delimiters. They do not prove which operations
are safe. Even if every comma-only pair were safe, the first two rules
would recognize at most 110 of 221 files in this sample. Log the remaining
rewrite types before promising zero work for every formatter run.

## Controls that change actual program output

The probe compiled both versions with `rustc` and ran the executables. Each
pair below produced different output. “Same” means the comparator missed it.

| Edit | Before → after | Tokens | Syntax | Formatter |
|---|---|---|---|---|
| Insert a blank line before `line!()` | 1 → 2 | Same | Same | Same |
| Insert two spaces before `column!()` | 25 → 27 | Same | Same | Same |
| Insert two spaces in a file measuring its own length via `include_str!` | 57 → 59 | Same | Same | Same |
| Remove a comma in a user-defined `vec!` matching `(1,)` and `(1)` separately | 1 → 2 | Different | Different | Different |

The shadowed macro demonstrates why normalizing every comma in a familiar
macro by name would introduce a new miss. Preserve unresolved macro inputs,
including those of procedural attributes. Keep the raw input identity
where a consumer reads bytes or positions. A change to those inputs may
require a check even when the declaration comparison reports no code edit.

All three comparators distinguished changes to literal content, docs,
conditional compilation, tuple arity and an arithmetic operator. All ignored
ordinary layout. Only the formatter preserved an ordinary comment edit, and
only the formatter ignored import sorting and an optional call comma.
These nine pairs exercise classification only.

## Reproduce

Run [the probe](formatting_probe.py) from `ci-planner/` with Python 3,
Git, rustup and matching prebuilt workspace dependencies in
`target/release/deps` or `target/debug/deps`. This run used Rust 1.98.1,
rustfmt 1.9.0, proc-macro2 1.0.106, tree-sitter 0.26.9 and tree-sitter-rust
0.24.2. The script prints the linked library paths. It uses a temporary
directory for the parser, source copies and four executable pairs.

```sh
RUSTUP_TOOLCHAIN=1.98.1 python3 fixes/2026-12-27-better-test-reduction/spikes/formatting_probe.py
```

Before enabling the [Phase 1 exclusion](../spec.md),
run these controls through the shared normalization and reader logic, then
compare both the resulting plan and the evidence decision for each pair.
The three missed controls must retain their affected checks.
