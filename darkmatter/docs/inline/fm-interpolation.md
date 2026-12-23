---
kind: canonical-documentation
blast_radius:
  - darkmatter/lib/src/markdown/compose/mod.rs
  - darkmatter/lib/src/markdown/compose/types.rs
  - darkmatter/lib/src/markdown/compose/state.rs
  - darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs
  - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
  - darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs
  - darkmatter/lib/src/markdown/compose/interpolation/lexer.rs
  - darkmatter/lib/src/markdown/compose/context/capture.rs
  - darkmatter/lib/src/markdown/compose/context/mod.rs
  - darkmatter/cli/src/commands.rs
---

# Frontmatter Interpolation

Frontmatter interpolation resolves `{{ ... }}` expressions inside frontmatter values before the final compose-time state is built. This allows computed frontmatter values to participate in later stages such as:

- body interpolation
- frontmatter transclusion targets like `prologue` and `epilogue`
- page-block conditions
- inherited state passed into child transclusions

## Why It Exists

Darkmatter has long supported interpolation in the markdown body:

```md
The spec is at {{ spec }}.
```

But frontmatter can also contain compose-time configuration:

```yaml
---
base: /tmp/project
spec: "{{base}}/spec.md"
prologue: "{{base}}/intro.md"
---
```

Without frontmatter interpolation, `spec` and `prologue` remain literal strings and downstream pipeline stages cannot use the resolved values.

## Pipeline Position

`FrontmatterInterpolation` is the first Inline Pre operation.

It runs:

1. After external-state defaults are applied
2. After `--set` overrides are applied
3. After caller-owned values selected as eager or non-recursive lazy `file`
   parameters are materialized from their captured per-property origins
4. Before the final `EffectiveState` is built

That ordering matters because frontmatter interpolation shapes the state that later stages consume.

The caller-file step is a schema-aware input projection, not an early
validation pass. It binds each selected file's spelling and identity before
expressions build their dependency graph, so `{{ spec }}`, `dirname(spec)`,
and `absolute(spec)` all see the caller's file from their first lookup. Full
binding, coercion, validation, and document-owned eager-file normalization
still run after interpolation pass 1.

## Core Rule: Seed-Only Semantics

Frontmatter interpolation is a single-pass transform over top-level frontmatter keys.

Each top-level key is classified as one of:

- **Seed value**: the value tree contains no authored interpolation expressions anywhere. A data value (an expression's result, a data override, a decoded [literal token](./interpolation.md#literal-tokens), or state inherited from a parent document) is always a seed, even when its text contains `{{`
- **Templated value**: the value tree contains at least one authored interpolation expression somewhere

Only seed values participate in lookup for the frontmatter interpolation pass.
A templated key joins them once it has resolved — see
[Chained References](#chained-references).

### What Counts As Templated

Classification happens at the top-level key, not at the individual leaf:

```yaml
---
base: /tmp/project
author: Alice
spec: "{{base}}/spec.md"
metadata:
  home: "{{base}}/docs"
  owner: Alice
---
```

In this example:

- `base` is a seed value
- `author` is a seed value
- `spec` is templated
- `metadata` is templated because one nested string contains `{{ ... }}`


### Two-Pass Interpolation

Frontmatter interpolation runs in **two passes** that bracket Frontmatter Shell
Expansion. Pass 1 runs _first_ — before Schema Validation and shell expansion —
and **defers** any templated key that references a whole-value `$(...)` shell
value, since that literal form must survive into shell expansion. Pass 2 runs
_after_ shell expansion and resolves the deferred keys against the now-concrete
values.

```yaml
---
sha: "$(git rev-parse --short HEAD)"
label: "build {{ sha }}"   # deferred by pass 1, resolved by pass 2
title: "{{ ctx.repo }}"    # resolved by pass 1
---
```

Pass 2 scans **only the keys pass 1 deferred**, each once, from the value the
author wrote. It never re-reads a value pass 1 already produced, and it never
scans shell output. Both are data, so a result that happens to contain
`{{ … }}` stays that text:

```yaml
---
c: C
sh: "$(printf %s%s 'x {' '{ c }}')"   # prints, and sh is, the text `x {{ c }}`
pre: "pre {{ sh }}"                   # pre is `pre x {{ c }}`
---
```

Earlier releases re-partitioned every key after shell expansion and evaluated
such results again (`sh` became `x C`). See
[Migrating from Rescanning](./interpolation.md#migrating-from-rescanning) for
the rewrite that keeps an old document's output.

### Literal Tokens Are Decoded First

Before classification, pass 1 replaces each whole-value
[literal token](./interpolation.md#literal-tokens) (`"{{!data:v1:…}}"`), at any
depth, with the string it holds and marks it as data. That value is a seed: it
is never evaluated, converted, or run as a shell command. A malformed token, or
a token that is only part of a value, fails composition at its line and column.


## Available Variables

Frontmatter interpolation resolves against these sources:

| Prefix | Source | Example |
|---|---|---|
| *(none)* | Non-templated frontmatter seed values (plus already-resolved keys) | `{{ base }}` |
| `fm` / `fm.` | The current document's frontmatter object / a property of it | `{{ fm.base }}` |
| `ctx.` | Runtime context (demand-driven) | `{{ ctx.today }}` |
| `env.` | Environment variables | `{{ env.HOME }}` |

Bare `fm` is the whole frontmatter object resolved so far; `fm.<path>` reads a
property, and a property literally named `fm` is reached as `fm.fm`. A key named
after a reserved root (`env`, `ctx`, …) is read only through `fm.`: `{{ env }}`
is the environment, `{{ fm.env }}` the property. `doc` is an ordinary property
name. See
[Namespaces](../topics/darkmatter-expressions.md#namespaces).

### Read-Side Functions

The [read-side functions](../topics/darkmatter-expressions.md#read-side-functions)
(`file_exists`, `frontmatter`, `markdown_title`, `markdown_body_empty`,
`validate_schema`, [`load_data`](../topics/loading-data.md), `absolute`,
`relative`) resolve in frontmatter interpolation
just as they do in body interpolation — both passes carry a resolution context
anchored on the source document's directory and its repository root (implicit
paths resolve from the document directory first, then the repository root). The motivating pattern relies on this:

```yaml
possible_spec: "{{dir}}/spec.md"
spec: "{{ file_exists(possible_spec) ? possible_spec : '' }}"
```

The frontmatter context is local-filesystem only — this holds for both the
pre-shell and post-shell interpolation passes, and for the `$()` shell ternary
condition/branch: a remote URL argument fails loudly here (use body
interpolation for remote reads).

Dotted access into nested seed values is supported:

```yaml
---
meta:
  owner:
    name: Alice
path: "{{meta.owner.name}}"
---
```

### Context Variable Groups

The `ctx.*` namespace provides 70+ runtime variables organized into demand-driven groups. Only groups whose variables are actually referenced in the document are captured, avoiding unnecessary work (e.g., git queries, subprocess calls).

| Group | Variables (examples) |
|---|---|
| DateTime | `today`, `yesterday`, `tomorrow`, `now`, `now_utc`, `year`, `month`, `month_name`, `day`, `day_abbr`, `time`, `timezone`, `season`, `timestamp` |
| Repo | `repo`, `repo_root`, `is_monorepo`, `packages`, `current_package`, `current_package_area` |
| FileChanges | `dirty_files`, `staged_files`, `untracked_files`, `dirty_packages`, `staged_packages` |
| Languages | `programming_language`, `programming_languages_in_repo`, `package_manager` |
| Documents | `docs_readme`, `docs_blast_radius`, `docs_drift`, `docs_skill` |
| Os | `os`, `os_distro`, `os_version`, `os_package_manager` |
| Hardware | `memory_total`, `memory_used`, `memory_avail`, `cpu_cores`, `cpu_arch` |
| Gpu | `gpu` |

List-valued variables (e.g. `packages`, `dirty_files`) are captured as real
arrays. Embedded in surrounding text, a bare `{{ ctx.foo }}` renders as compact
JSON (`["a","b","c"]`, and `[]` when empty); `as_json` is the explicit spelling
of that default, and the other list-formatting functions (`as_csv`,
`as_line_separated`, `as_unordered_list`, `as_ordered_list`, `as_json5`, …)
render the other shapes. A value that is _exactly_ one span is unaffected — see
the [whole-value exception](#whole-values-keep-their-type), which keeps the
array typed rather than stringifying it. DateTime variables have `_utc`
counterparts.

> **Migration.** A bare `{{ ctx.foo }}` in text previously rendered
> newline-joined. Documents that relied on that move to
> `{{ as_line_separated(ctx.foo) }}`, which is unchanged, or to whichever
> explicit function matches the intent — `as_unordered_list` for Markdown
> bullets, `as_csv` for a prose list, `as_json` / `as_json5` when the structure
> is the point.

## Supported Value Shapes

Frontmatter interpolation walks the full JSON/YAML value tree for each templated top-level key:

- `String`: rewritten if it contains interpolation expressions
- `Array`: each element is visited recursively
- `Object`: each field value is visited recursively
- `Number`, `Bool`, `Null`: preserved unchanged

Only string leaves are rewritten. The surrounding structure is preserved.

## Example

```yaml
---
base: /path/to/something
spec: "{{base}}/spec.md"
plan: "{{base}}/plan.md"
---
# My Document

The spec is located at: {{spec}}
The plan is located at: {{plan}}
```

After frontmatter interpolation, the frontmatter becomes:

```yaml
---
base: /path/to/something
spec: /path/to/something/spec.md
plan: /path/to/something/plan.md
---
```

Later, the normal body interpolation stage sees those resolved values and produces:

```md
# My Document

The spec is located at: /path/to/something/spec.md
The plan is located at: /path/to/something/plan.md
```

## Interaction With `--state` And `--set`

Because frontmatter interpolation runs after frontmatter has been initialized, both of these can influence the result:

- `--state` can fill missing or null frontmatter values before interpolation runs
- `--set` can override frontmatter values before interpolation runs

When a caller property carries an immutable raw value and file-resolution
origin, Darkmatter applies the effective schema before interpolation pass 1.
The exactly selected eager or non-recursive lazy `file` arm selects the file
from that origin: eager requires an existing file, while lazy binds the first
ordered candidate without probing it. The value then reads as the file's
repository-relative path in the launch checkout, with `/` separators on every
OS, in frontmatter and body alike, while file operands such as `absolute(spec)`
use the selected file itself (see
[File values in expressions](darkmatter/docs/topics/darkmatter-expressions.md#file-values-in-expressions)).
The raw value remains available for fresh preparation against another
document's schema. Ordinary strings and document-authored file references are
not caller-projected and retain their existing source-relative and
repository-aware rules.

Because a selected file reads the way Git lists it, a frontmatter value can
compare it with the Git file lists directly:

```yaml
---
$schema:
    spec: file(required; eager)
dirty: "{{ contains(ctx.dirty_files, spec) }}"
---
```

Run from `sub/` with `spec=mod.md`, `spec` is `sub/mod.md` and `dirty` is
`true` when Git reports `sub/mod.md` as changed. The same holds for
`ctx.staged_files`, `ctx.untracked_files`, and `ctx.dirty_source_code_files`,
and for `spec=./mod.md` or an absolute path to the same file. The Git lists keep
the names and case Git reports, and the comparison is case-sensitive text.

That means patterns like this are supported:

```yaml
---
spec: "{{base}}/spec.md"
---
```

```bash
md compose doc.md --set '{base: "/tmp/project"}'
```

The resulting `spec` value becomes `/tmp/project/spec.md`.

`--set` and `--state` values are **authored**: a person typed them, so they are
scanned exactly like frontmatter the document wrote. `--set '{note: "{{ base }}/x"}'`
evaluates. A library caller that passes a value it did not author, such as
captured program output, uses `ComposeOptions::with_data_overrides` or a
`OverrideLayer::data(...)` layer in `with_override_layers`; those values are
never scanned (see
[Inserted Text Is Data](./interpolation.md#inserted-text-is-data)).

## Missing Variables And Errors

Frontmatter interpolation uses the same expression grammar and evaluator as body interpolation.

That means:

- missing variables are absent properties: `null` as a whole value and the
  empty string in mixed text, and a root that nothing declares raises the
  advisory `interpolate/undefined-untyped` or `condition/undefined-untyped` (see
  [Interpolation § Missing Variables](./interpolation.md#missing-variables)).
  A candidate from pass 1 is only reported if the name is still unknown after
  schema validation and pass 2, so a key that shell expansion or the schema
  supplies never warns
- a misspelled member of a typed value (`{{ server.nmae }}` when the schema
  types `server` as `{ name: string }`) raises the advisory
  `interpolate/undefined-untyped` or `condition/undefined-untyped` once per authored site, judged against
  the prepared schema, never a provisional one (see
  [Misspelled members](../topics/darkmatter-expressions.md#misspelled-members))
- fallbacks work: `{{ color || "unknown" }}`
- ternaries work: `{{ enabled ? "yes" : "no" }}`
- helper functions work: `{{ length(items) }}`

A parse or evaluation failure stops the compose run, whatever `fail_fast` is
set to, in mixed text and whole values alike. The error names the document,
the frontmatter key's line, and the expression. When the failing value came
from a `--set` override, the error says so ("The value came from a
command-line override (`--set`), not from the document.") and shows no
document excerpt, because the document never defined it.

### Whole Values Keep Their Type

When a frontmatter value's trimmed content is **exactly one** `{{ ... }}` span
(only whitespace before and after it), the value is treated as executable
state, not text:

- The expression is parsed and evaluated directly, and the typed
  `serde_json::Value` result is preserved (so `{{ false }}` stays the boolean
  `false`, a numeric expression stays a number, and an array/object result keeps
  its type).
- An absent document property is not an error: a whole-value `{{ missing }}`
  resolves to `null` (and warns as described above).

Mixed text (`"a {{ x }}"`) and strings holding more than one expression
interpolate to a string instead.

A `}}` inside a quoted string or a nested `{ … }` does not end the span (see
[Where an Expression Ends](./interpolation.md#where-an-expression-ends)), so
a whole value can hold a nested type or object literal and still keep its
type:

```yaml
hosts: "{{ load_data('hosts.yaml', '{ name: string, tags: { <string>: string }}[]') }}"
```

## Chained References

Templated top-level keys resolve in dependency order: a key is processed once
every templated key it references has resolved, so chains work regardless of
source order.

```yaml
---
base: /root
spec: "{{base}}/spec.md"
plan: "{{spec}}.plan.md"
---
```

Here `plan` is `/root/spec.md.plan.md`. A reference cycle terminates rather
than hanging: its keys resolve in map order, and the first reads the other as
missing. With `a: "{{b}}x"` and `b: "{{a}}y"`, `a` is `x` and `b` is `xy`. Both
names are frontmatter keys, so neither read warns. A key that reads itself is
not an error either: with `a: "x{{ a }}/tail"` the inner read is missing and `a`
is `x/tail`, and `{{ fm.a }}` or `{{ fm['a'] }}` in place of `{{ a }}` gives
the same result.

## Downstream Effects

Once frontmatter interpolation has run, later compose stages see the rewritten frontmatter values.

That means it directly affects:

- body `{{ ... }}` interpolation
- `prologue` and `epilogue` references
- page-block `when="..."`
- child-document inherited state during transclusion

Each of these reads the resolved values as data. Body interpolation inserts
`{{ spec }}` as text and never evaluates braces inside it, and a transcluded
child does not re-evaluate an inherited value.

## Compose Reporting

The compose report tracks frontmatter interpolation separately from body interpolation.

- `ComposeOperation` variant: `FrontmatterInterpolation`
- Phase: `InlinePre`
- Report field: `frontmatter_interpolations_applied`
- Perf metric name: `frontmatter interpolation`

## Drift Detection

This document may need review when any of these files change:

- `darkmatter/lib/src/markdown/compose/mod.rs`
- `darkmatter/lib/src/markdown/compose/types.rs`
- `darkmatter/lib/src/markdown/compose/state.rs`
- `darkmatter/lib/src/markdown/compose/frontmatter_interpolation.rs`
- `darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs`
- `darkmatter/lib/src/markdown/compose/interpolation/evaluator.rs`
- `darkmatter/lib/src/markdown/compose/interpolation/lexer.rs`
- `darkmatter/lib/src/markdown/compose/context/capture.rs`
- `darkmatter/lib/src/markdown/compose/context/mod.rs`
- `darkmatter/cli/src/commands.rs`
