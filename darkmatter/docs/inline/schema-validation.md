---
kind: canonical-documentation
---
# Schema Validation

Schema validation lets a Markdown document declare the **shape of its frontmatter** and have Darkmatter enforce it. You describe the expected properties once — using a friendly single-line grammar called **SimplifiedSchema** — and Darkmatter checks every document against it, reporting a styled error that names the offending property instead of letting a downstream tool fail cryptically.

The same machinery powers three surfaces:

- the `md schema validate` and `md schema detect` CLI subcommands,
- the `DarkmatterSchemas` library API, and
- an always-on stage inside the **compose pipeline** that validates (and lightly **coerces**) frontmatter before any shell expansion runs.

This guide covers all three from a user's perspective. For the complete grammar reference — every type, every constraint, and the full JSON Schema mapping — see [`docs/topics/schemas/definition.md`](../topics/schemas/definition.md).

## Why It Exists

A document that needs a `spec` path or a `total_phases` count has no way, on its own, to insist that those values are present and well-typed. Without a schema, a missing or malformed value silently flows downstream and breaks something far from the cause:

```yaml
---
spec: ""                       # author forgot to fill this in
dir:  "$(dirname '{{ spec }}')"
---
```

Here `{{ spec }}` interpolates to an empty string, `dirname ''` exits 1, and the compose run dies with a shell error that says nothing about `spec`. Declaring a schema turns that into a fail-fast, human-readable error at the right layer:

```yaml
---
$schema:
    spec: "file(required)"
---
```

Now compose aborts *before* the shell command ever runs, with a message that points straight at `spec`.

## Declaring a Schema

The `$schema` property is reserved by Darkmatter inside frontmatter. Its value can take three forms.

### 1. Inline SimplifiedSchema

A mapping from property names to a `{type}({constraints}) -> {description}` string:

```yaml
---
$schema:
    title:  "string(required; not-empty)"
    tags:   "string[]"
    rating: "number(min(0); max(5); default(3))"
    status: "enum(draft, published, archived; default(draft))"
    spec:   "file(match('*.md'); required) -> The spec this prompt implements"
---
```

All properties are **optional** unless marked `required`. A missing key and an explicit `null` are the same value, `null`, with one difference: `required` asks whether the key was **written**. So `n: null` meets `required`, and then the value must satisfy the type, which `number` rejects and `unknown`, `null`, or a union with a `null` arm accepts. A `default(...)` fills a missing or `null` value before that check (see [Properties with a default](#properties-with-a-default)):

| Declaration | Key missing | `n: null` |
|---|---|---|
| `n: number` | valid; reads as `null` | valid; stays `null` |
| `n: number(default(3))` | valid; `n` is `3` | valid; `n` is `3` |
| `n: number(required)` | error: required key missing | error: `null` is not a number |
| `n: number(required; default(3))` | valid; `n` is `3` | valid; `n` is `3` |
| `n: unknown(required)` | error: required key missing | valid |

Any type gains an array form with a `[]` suffix (`string[]`), and item constraints versus array-level constraints are written in separate parenthesised lists (`"string(min(1))[](max(5); unique)"`). The full type vocabulary — `string`, `date`, `datetime`, `time`, `number`, `numberlike`, `boolean`, `boolish`, `object`, `file`, `enum`, `literal`, `url`, `email`, `yaml`, `json`, `expression`, `shell`, `alphanumeric`, `unknown` (alias `any`), `null` — and every constraint is tabulated in [the topic reference](../../../simplified-schema/docs/topics/language/types.md#types).

### 2. File reference

Point `$schema` at a local file. **Relative paths resolve from the document's parent directory.**

```yaml
---
$schema: ./schemas/post.yaml
---
```

The referenced file may be:

- a YAML file whose root uses a SimplifiedSchema envelope with a top-level
  `$schema`, or
- a `.json` file that is a JSON Schema object declaring
  `"$schema": "https://json-schema.org/draft/2020-12/schema"`.

The YAML envelope is a root `$schema:` mapping, optionally beside a `types:`
mapping of reusable definitions and a `description:` string, or the same keys
under `kind: schema`:

```yaml
description: A blog post
$schema:
    title: string(required)
```

Every other file is an error naming it: a YAML map without `$schema` (wrap its
properties under `$schema:`), a `kind: schema` file with only `types:` (import
its types with `Name@file.yaml` instead), raw JSON Schema written as YAML
(write it as a `.json` file declaring the 2020-12 dialect), or a `.json` file
without that exact dialect. See
[What a Schema Reference May Target](../../../simplified-schema/docs/topics/language/schema-documents.md#what-a-schema-reference-may-target).
Remote (`http(s)://`) references are **not** supported — download the schema
locally first.

### 3. Root-level union

Make `$schema` a YAML sequence to accept *any one of* several shapes. Each arm may be an inline schema or a file reference:

```yaml
---
$schema:
  - ./schemas/post.yaml      # arm 0
  - ./schemas/page.yaml      # arm 1
  - title: string            # arm 2: inline
    body:  string
---
```

The document is valid if its frontmatter matches at least one arm. When it matches none, the CLI reports the *closest* arm (fewest problems) and prefixes each problem with its arm index, e.g. `schema arm 1: title is required`.

## How Validation Works

Every SimplifiedSchema is compiled to a single Draft 2020-12 JSON Schema and validated with the `jsonschema` crate — SimplifiedSchema is purely an authoring surface, never a parallel validator. Compiled validators are cached (keyed by schema content), so validating a whole corpus does not rebuild the same validator hundreds of times.

A few behaviours worth knowing:

- `additionalProperties` is `true` — documents may carry extra tooling-specific frontmatter without tripping the schema.
- Defaults are applied **before** the verdict, as a separate step: a missing or `null` value with a `default(...)` is filled, then the completed value is converted and judged. Validation itself never sets a value; see [Properties with a default](#properties-with-a-default).
- Unrecognized constraints are a **hard error at compile time**, so typos surface immediately rather than being silently ignored.
- Conversion collects **every** independent per-property failure into one aggregate rather than stopping at the first, so a schema with two bad definitions reports two problems (and DMLS anchors one diagnostic per property). A structural failure that makes further traversal meaningless is still a single error.
- `file` is **lazy by default**: it builds the reference's candidate plan and selects the first candidate without probing the filesystem. Add `eager` (`file(eager)`) to require an existing regular file and select the first matching candidate. Composition shows a selected file by its [repository-relative spelling](#schema-selected-file-value-materialization). For document-backed validation, an implicit reference such as `spec.md` checks the prompt document's directory before the repository root; an explicit `./spec.md` or `../spec.md` is source-relative only. A default resolves from the schema file that declared it, for union arms and `match()` too. When arms in different files declare the same default (two tagged types that both say `default(./note.md)`), the arm the value matches supplies the file, and a problem with the default names that arm's declaration; if it matches several, or only an arm that declares no default, the first listed declaration does. Caller-supplied values, at any depth, use the captured launch context, while the captured launch area is retained only as diagnostics for document-authored values. `match(...)` shapes path *suggestions* in a single schema; in a root union an existing file outside an arm's declared globs rules that arm out (see [Root unions](#root-unions-and-file-match)).

## Validation Phases

The APIs above answer "is this document well-formed as authored?". A *runtime*
consumer — a tool that starts a process, lets other actors write, and then
judges the result — needs two different answers at two different moments, so
`EffectiveSchema` also exposes a phase-aware entry point:

```rust
use darkmatter::markdown::schemas::SchemaPhase;

let launch = effective.validate_for_phase(&frontmatter, SchemaPhase::Launch)?;
let done   = effective.validate_for_phase(&frontmatter, SchemaPhase::Completion)?;
```

| Constraint | `Launch` | `Completion` |
|------------|----------|--------------|
| `eager` | valid when present; absence is allowed | valid when present; absence is allowed |
| `required; eager` | must be present and valid | must be present and valid |
| `required` | may be absent; a present value is still type-checked | must be present and valid |
| `generated; required` | may be absent while the host can still supply it | must be present and valid |
| `generated; eager; required` | may be absent while the host can still supply it; a present value is validated | must be present and valid |
| none | may be absent; a present value is still type-checked | may be absent; a present value is still type-checked |

- **`Launch` is the stabilized pre-provider seam**, not the instant the process
  started: caller overrides, interpolation, coercion, and deferred frontmatter
  shell expressions have all run.
- A phase relaxes only **whether the key must be written**, never the value's
  type. A required, non-eager property may be missing at launch, but a
  written `null` is judged by its type at both phases: with
  `n: number(required)`, `n: null` fails at launch and at completion, because
  `null` is not a number. An optional eager property (`eager` alone) accepts
  `null` at both phases, as every optional property does. A null-admitting
  type (`null`, `unknown`, or a union with a `null` arm) accepts a written
  `null`, but its `required` still asks for the key at the phases that
  demand it: `p: unknown(required)` may be missing at launch and must be
  written by completion.
- Both phases are **passive**: no mutation, no coercion, no expression or shell
  execution, no schema resolution, and no filesystem access. The eager-`file`
  existence probe belongs to ordinary schema preparation, not to phase
  validation.
- Phase constraints are projected recursively from the resolved
  SimplifiedSchema. Array placement decides ownership: `file(eager)[]`
  constrains each present item, while `file[](eager)` validates the array
  property at launch when present. `required` independently controls whether
  the property must exist.
- A named union's arms are not items in this sense, even under `[]`: an arm's
  `required`, `generated`, and `eager` belong to the property holding the
  reference. With `choice: ["string(required; eager)", number]`, both
  `p: choice` and `p: choice[]` must be supplied at launch. An arm's `eager`
  never adds an existence check to a lazy `file` arm.
- The table applies to every SimplifiedSchema layer of the effective schema,
  not only the document's `$schema`: a property only the baseline or a
  matched trigger declares as `required` may be missing at launch unless it
  is also `eager`, and must be present at completion. A layer that
  redeclares the property decides it, as it does for the unphased schema:
  with a baseline `owner: string(required)` and a document
  `owner: string(required; eager)`, `owner` must be present at launch.
- Raw JSON Schema has no phase vocabulary and keeps its authored `required`
  behavior at both phases, whether it is the document's `$schema`, the
  baseline, or a trigger payload. Trigger match conditions reject `eager` outright,
  because matching is passive and has no launch.
- The unphased `validate` / `validate_with_positions` methods are unchanged,
  including their `generated` exemption — phases are an addition, not a
  redefinition.

`claudine compose` and `claudine inline-compose` are the first consumers: they
validate at `Launch` before starting a provider and at `Completion` before
choosing between the `success` and `failure` lifecycle events.

### Agent prompt launch placeholders

A host about to start an agent with a prompt document can let the document
write `null` for a value that a later actor fills in. Such a `null` is a
**launch placeholder**: the launch verdict treats it as absent, and the
completion verdict still requires a real value.

```yaml
---
$schema:
  owner: string(required)
owner: "{{ spec ? frontmatter(spec, 'owner') : null }}"
---
```

When `spec` is not supplied, `owner` resolves to `null`. Judged as a prompt
launch, `owner` is deferred like any absent non-eager property; at completion,
`null` is not a string and fails.

A top-level `null` is a placeholder only when all of these hold:

- the document's own frontmatter wrote the winning value, as a literal `null`
  or as an expression that resolved to `null`. A `null` from `--set`, a
  `key=value` setter, a data override (a sequence's `with:`), `--state`, or
  inherited live state is a value the caller passed and keeps its type check.
  The winner decides, not which inputs hold the key: the document's
  expression wins over a `--state` or inherited `owner: parent`, so the `null`
  it renders is still a placeholder, while a document's literal `null` meeting
  an inherited or `--state` `null` is the caller's `null`;
- no `default(...)` fills it (defaults are applied first);
- the winning declaration comes from a SimplifiedSchema layer (raw JSON
  Schema has no placeholders);
- every root-union arm that can still apply requires the property and rejects
  `null`. With arms `owner: string(required)` and `owner: unknown(required)`
  and no known discriminator, `null` stays a valid value. A literal
  discriminator the document set to a known value (`kind: a`) rules out the
  other arms; a pending value or another placeholder rules out none.

A placeholder for a `required; eager` property is reported as a missing
property, which a host can collect from the caller, never as a type error. A
`null` below a top-level value is never a placeholder. Unlike the phase
verdicts above, the prompt launch verdict still checks that an eager `file`
value names an existing file.

```rust
use std::collections::BTreeSet;
use darkmatter::markdown::schemas::PositionMap;

// `document_keys`: the top-level keys whose value the document itself wrote.
let launch = effective.validate_prompt_launch(&stored, &document_keys, &PositionMap::new())?;
assert!(launch.report.valid);
assert!(launch.placeholders.contains("owner"));
```

`validate_prompt_launch_completed` judges a value a composition already
completed, and `prompt_launch_instance` returns the candidate and placeholders
without judging. Composition applies the same rule to its launch verdict when
the caller sets `ComposeOptions::with_schema_phase(Some(SchemaPhase::Launch))`
and `with_prompt_launch_validation(true)`; the composed frontmatter keeps the
`null` as written, and a transcluded child is judged without the rule. `md
compose` never sets it.

## Baseline Schemas

A **baseline** is a schema that every validated document inherits — useful for a workspace-wide convention without editing each file. The effective schema is `baseline ⊕ document`, a deep merge keyed by property name in which the **document side wins** on any conflict.

Darkmatter ships a **built-in baseline** that types its own frontmatter
properties (`title`, `last_updated`, `style`, `ctx`, …) and, through Content
Policy's editor schema, `content_policy`. It is compiled into the library, so
an installed `md` or `dmls` uses it outside a checkout with no schema files on
disk. `md compose`, `md schema validate`, and DMLS all apply it by default.

For example, this document needs no `$schema` declaration:

```yaml
---
content_policy:
  - rule: ValidFor(3mo)
    action: archive
---
```

`md schema validate notes.md` accepts it and rejects `action: delete` at that
field's location. This is a passive declaration check: it does not assess
freshness, read a watched file, or change `last_updated`. Content Policy's
[editor guide](../../../content-policy/docs/topics/policy-lifecycle.md#get-help-in-the-editor)
explains the accepted forms and the additional rules its declaration parser
enforces.

`md schema validate` picks its baseline from the first rule that applies:

| # | Input | Baseline | Example |
|---|-------|----------|---------|
| 1 | `--disable baseline-schema` | none | `md schema validate post.md --disable baseline-schema` |
| 2 | `--schema <path>` | that file, even when the opt-out variable is set | `md schema validate post.md --schema ./schemas/baseline.yaml` |
| 3 | `DARKMATTER_NO_BASELINE_SCHEMA` is `1`, `true`, `TRUE`, `yes`, or `YES` | none; `BASELINE_SCHEMA` is ignored | `DARKMATTER_NO_BASELINE_SCHEMA=1 md schema validate post.md` |
| 4 | `BASELINE_SCHEMA=<path>` | that file | `BASELINE_SCHEMA=./schemas/baseline.yaml md schema validate post.md` |
| 5 | nothing | the built-in baseline | `md schema validate post.md` |

`--disable baseline-schema` and `--schema` cannot be combined (a usage error, exit
`2`). A custom path resolves from the directory you ran the command in, and a
custom baseline that cannot be loaded exits `1`; it never falls back. Opting
out removes only the baseline: the document's own `$schema` and matching
trigger schemas still apply, and `--disable schema-triggers` controls triggers
separately. See
[Selecting the Baseline](../topics/schemas/definition.md#selecting-the-baseline)
for the precedence flowchart, and [Policy Flags](../cli/policy.md) for the
`--disable` verb.

Because the built-in baseline is the default, a document with no `$schema` is
checked the same way by `md schema validate` and `md compose`:

```bash
printf -- '---\nlast_updated: not-a-date\n---\n' > post.md
md schema validate post.md                       # exit 1: last_updated is a date
md schema validate post.md --disable baseline-schema  # exit 0
```

`md compose` keeps its own flags: `--baseline-schema <path>` replaces the
built-in baseline, and `--disable baseline-schema` or
`DARKMATTER_NO_BASELINE_SCHEMA=1` removes it.

A library caller starts with no baseline and attaches one explicitly, either a
file or the built-in baseline (`with_darkmatter_baseline_json_schema()`):

```rust
let api = DarkmatterSchemas::new(context)
    .with_baseline_from_file("./schemas/baseline.yaml")?;
```

Because a whole property is replaced when both sides declare it, replacing a baseline property also drops any inherited `required` — restate `required` in the document if you need to keep it. When the baseline is a *JSON Schema* (rather than SimplifiedSchema) it must be a simple object schema (top-level `properties` / `required` only); `$ref`, `allOf`, `if/then/else`, and similar constructs are rejected, because the merge operates on property names.

## CLI: `md schema validate`

```bash
md schema validate <file>... [--schema <path> | --disable baseline-schema] [--disable schema-triggers] [--output <target>] [--quiet] [-vv]
```

Terminal output (the default) renders one styled block per file:

```
- ✔ the document post.md has a schema definition and is valid based on its $schema ./schemas/post.yaml and the Darkmatter default schema.
- ✗ the document draft.md failed schema validation:
    - title is a required property
    - tags/1 {"name":"cli"} is not of type "string"
      ▶   - { name: cli }
            ^^^^^^^^^^^^^
```

The marked line holds the offending YAML node: the value, unknown key, or mapping
that is wrong. A data output (`--output json`) gives the same place as numbers:
lines of the complete file (the opening `---` is line 1) and 1-based UTF-8 byte
columns. Above, `tags/1` is the second item of a block list on line 6, so its value
starts at column 5, after the `- `. See [Problem Locations](../topics/schemas/definition.md#problem-locations)
for the full rules and fallbacks.

`--output json` prints one JSON document with one record per file under `files`, for piping into other tools (`json5`, `yaml`, and `toml` carry the same data), and `--quiet` suppresses the success lines.

| Exit code | Meaning |
|-----------|---------|
| 0 | All files valid. |
| 1 | A file failed validation, could not be opened or parsed, or a schema or baseline could not be loaded. |
| 2 | Usage error. |

A document can be judged by up to three schema layers, merged in this order: the baseline, any matching schema triggers, then the document's own `$schema`. The pretty success line names every layer that applied, in the order document, triggers, baseline:

| Layer | Named as |
| --- | --- |
| An inline `$schema` mapping | `its inline $schema` |
| A `$schema` file reference or bare name | `its $schema ./schemas/post.yaml` |
| A `$schema` root union | `its $schema union` |
| Matching schema triggers | `the trigger schema post.trigger.yaml` (or `the trigger schemas a.trigger.yaml and b.trigger.yaml`) |
| The built-in baseline | `the Darkmatter default schema` |
| A custom baseline (`--schema` or `BASELINE_SCHEMA`) | `the baseline schema ./my-baseline.yaml` |

The line opens with `has a schema definition and is valid based on …` when the document has its own `$schema`, and with `does not have an explicit schema definition but it is valid based on …` when only triggers or the baseline applied:

```
- ✔ the document post.md has a schema definition and is valid based on its $schema ./schemas/post.yaml, the trigger schema post.trigger.yaml, and the Darkmatter default schema.
- ✔ the document README.md does not have an explicit schema definition but it is valid based on the Darkmatter default schema.
```

With no layer at all (baseline turned off, no `$schema`, no matching trigger) the line is `doesn't have a schema definition so is valid by default.`

JSON output carries the same facts in each validated record's `layers` object (see [JSON Output](../topics/schemas/definition.md#json-output)). Its `schema` field still names only the document's own `$schema`, so it is `null` whenever the document has none.

### Stage timings (`-vv`)

To see where a slow validation spends its time, pass `-v` twice. After each
document's normal output, `md` prints a stage breakdown to **stderr**; stdout
(terminal or data) and the exit code are exactly what they are without it. A
single `-v` changes nothing, and neither `--debug` nor `RUST_LOG` is needed.

```console
$ md schema validate docs/prompt.md -vv
- ✔ the document docs/prompt.md does not have an explicit schema definition but it is valid based on the trigger schema prompt.trigger.yaml and the Darkmatter default schema.
Validation timings for docs/prompt.md
matched triggers: prompt.trigger.yaml
compile cache: miss
┌────────────┬───────────┐
│ stage      │ time      │
├────────────┼───────────┤
│ discover   │ 2.13 ms   │
│ match      │ 0.02 ms   │
│ resolve    │ 17.14 ms  │
│ compile    │ 84.65 ms  │
│ validate   │ 0.07 ms   │
│ unassigned │ 0.09 ms   │
│ total      │ 104.09 ms │
└────────────┴───────────┘
```

The stages never overlap; each one's time is work done in it and nowhere else:

| Stage | Work it covers |
|-------|----------------|
| `discover` | Scanning the schema roots for trigger files and checking each trigger's envelope and `match:` definition. Zero when trigger discovery does not run (outside a repository, or with `--disable schema-triggers`). |
| `match` | Judging each trigger's `match:` conditions against the document. |
| `resolve` | Resolving `$schema` and trigger payloads, lowering SimplifiedSchema to JSON Schema, and merging the baseline, trigger, and document layers. |
| `compile` | Building validators. A validator reused from the cache costs nothing here, so this time is taken out of the stage that asked for it. |
| `validate` | Checking the frontmatter against the compiled schema, including the conversion of its values. |
| `unassigned` | The rest of `total`: reading the frontmatter and other bookkeeping no stage claims. |

`compile cache` says whether the validators were already built:

| State | Meaning |
|-------|---------|
| `hit` | Validators were looked up and every one was cached. |
| `miss` | At least one validator was built for this document. |
| `not requested` | No validator was needed: the document has no schema at all, or validation stopped earlier. |

When a document fails before validating, for example because its `$schema`
does not resolve, the error is printed as usual and the breakdown that follows
covers the work done before the failure. Documents that cannot be opened or
parsed get no breakdown.

The breakdown covers all of the document's schema work, not just the final
check. Without assignments the schema is resolved once: that one resolution
produces the report and also decides which schema layers the success line
names. With `key=value` assignments, `md` first resolves the schema to
coerce the assigned values, then resolves it again after assigning them,
because an assignment can change which triggers match; the second resolution
alone decides the report and the wording. Both resolutions are counted, so a
validator first built while preparing the assignments is still a `miss`:

```console
$ md schema validate --disable baseline-schema review_counter=2 doc.md -vv
- ✔ the document doc.md has a schema definition and is valid based on its inline $schema.
Validation timings for doc.md
matched triggers: none
compile cache: miss
...
```

If that first resolution fails, its error is printed as usual and the breakdown
covers the work done up to it.

### Comparing cold and warm validation

From `darkmatter/`, run the schema-only benchmark to investigate a change:

```sh
just bench-schema --save-baseline local-before
# Make the change, then compare the same cases.
just bench-schema --baseline local-before
```

The `schema_validation/claudine_cold` and `claudine_warm` groups each cover
three cases: no matching trigger, document lifecycle events, and a sequence
with a nested group. They use frozen schemas under
`lib/benches/fixtures/claudine-schemas/`, rather than the live Claudine bundle,
so changing the application does not quietly change the workload. The
`resolve_frozen` cases compare recursive and depth-five unrolled lifecycle
schemas, with resolution, file reads, and validator compilation measured
separately. Existing corpus cases remain available in the same benchmark.

A cold iteration clears the relevant process caches outside the measured
work; constructing a fresh `DarkmatterSchemas` alone would still reuse those
caches. A warm iteration reuses prior work. The benchmark checks that the two
paths give the same verdict and that cold work builds validators where needed,
while warm work reuses them. Ordinary filesystem caches may stay warm.

Use the stage report above to explain a difference before treating it as an
improvement. A structural validator may be shared between documents, but a
schema that judges files or `match()` conditions must retain its document's
resolution context, including below references. Editing dependencies or
adding a nearer schema candidate must invalidate affected resolution. Reuse
never transfers source locations from one document's diagnostics to another.
Elapsed-time comparisons are development measurements, not test thresholds.

## CLI: `md schema detect`

`detect` is a productivity aid for adopting schemas on an existing corpus — it infers a starting SimplifiedSchema from real documents.

```bash
md schema detect <file>... [--output <target>] [--merge]
```

The default prints the schema in a fenced `yaml` block. To save it as a file, ask
for the bare schema:

```bash
md schema detect post.md --output yaml > schema.yaml
```

It infers only **base types** from each value (e.g. an integer → `number(integer)`, an ISO date string → `date`, a resolvable path → `file`). It never synthesises constraints, and every detected property is marked optional — a single sample cannot prove requiredness. With `--merge` across several files, a property is required only if present in *every* file, disagreeing types widen to a common ancestor (or become a union when genuinely disjoint), and enum members accumulate. Treat the output as a draft to refine, not a finished schema.

## Compose Pipeline Integration

Schema validation also runs as an **always-on stage inside the compose pipeline**. It sits between Frontmatter Interpolation and Frontmatter Shell Expansion:

```
Apply --set / --state overrides
  └─ Materialize schema-selected caller files (captured per-property origin)
      └─ Call Check (declared types only; nothing evaluated)
          └─ Frontmatter Interpolation ({{ var }})
              └─ Schema Validation      ◄── here (bind + default + coerce + validate)
                  └─ Frontmatter Shell Expansion ($(cmd))
                      └─ … rest of pipeline
```

The [call check](./call-check.md) rejects a document whose calls its declared
types prove wrong before any of these stages computes a value.

This placement is deliberate:

- Before interpolation, the narrow projection prelude materializes
  caller-owned values selected as eager or non-recursive lazy files from each
  property's captured origin. It does not bind, coerce, validate, or normalize
  document-authored values. This gives frontmatter expressions one stable
  semantic value from their first lookup. Selection reads through named and
  recursive types the way validation does, so with
  `node: "file(eager) | { children: node[] }"`, both `spec: node` and
  `spec: node[]` select a caller's `--set spec=spec.md` (or `["spec.md"]`) as
  an eager file and materialize the launch directory's `spec.md`, exactly as
  `spec: file(eager)` would. A value that more than one alternative accepts
  (`file(eager) | string`) is not selected and stays raw, and only a string
  or a list of strings is a caller file: an object value such as
  `{ children: [spec.md] }` is kept as supplied.
- Full validation runs **after** `--set` / `--state` and interpolation, so a schema-required field can be satisfied by an override or a template. A document with `spec: ""` plus `--set spec=design.md` validates fine — validation sees the *effective* frontmatter.
- It runs **before** shell expansion, preserving fail-fast: an invalid schema aborts the run before any side-effecting `$(...)` command executes. It does not run before a lifecycle `initialize` stack, though: `initialize` fires first, and its effects (such as a file an `edit` created) stay done when validation then refuses the document. The refusal is a composition failure, so `failed` and `finalize` run next (see [Lifecycle Error Handling](../topics/lifecycle/error-handling.md)). Put a side effect that must not happen for an invalid document in `composed`.

By default, `md compose` validates documents with no `$schema` against the
Darkmatter base frontmatter schema. Use `--disable baseline-schema` or
`DARKMATTER_NO_BASELINE_SCHEMA=1` for raw compose behavior; with no document
`$schema` and no baseline, the stage is a complete no-op. Use
`--baseline-schema <path>` to replace the default baseline for that invocation.
Library callers can inject a workspace-wide baseline directly:

```rust
let opts = ComposeOptions::default()
    .with_baseline_schema(my_baseline);   // SimplifiedSchema
```

### Properties with a default

A property whose definition has a `default(...)`, required or not, takes that
default when its value is missing or `null`. A required property with a
default may therefore be absent. Every validation entry point (`md schema validate`, `DarkmatterSchemas::validate`,
`EffectiveSchema::validate*`, whole YAML documents, DMLS) accepts the
document as if the default were written there and lists what it relied on in
`ValidationReport::defaults`, without changing the value it was given.
`md schema validate --output json` lists them in each file record's
`defaults` array (`[{ "path": "greeting", "value": "hello" }]`).

Composition goes one step further: it writes those defaults into the
composed frontmatter before anything reads them, so frontmatter expressions in
both interpolation passes, frontmatter shell expansion, the body, and the
composed output all see them. A value that is not final yet (a `{{ … }}`
template or a `$(...)` command) gets its defaults as soon as it resolves,
before the values that read it; the schema stage then fills any default still
missing (one a newly matched trigger supplies) before it converts and judges
the frontmatter. What the author wrote is kept alongside, unchanged: the
source file, what `md set` writes back, and the lifecycle stacks `md compose`
parses all come from the authored values, never from the completed copy.

A default for an eager `file` is also bound to the file it selects, from the
schema file that declared it, when it is filled (see
[Schema-selected `file` value materialization](#schema-selected-file-value-materialization));
union arms, `match()`, and the verdict judge that file. One that selects no
file is left for the schema stage, which reports it at the schema's
`default(...)`.

```mermaid
flowchart LR
    S["Authored values<br/>(after --set, --state)"] --> P1["Interpolation pass 1<br/>(defaults are filled before any reader,<br/>and as each value becomes final)"]
    P1 --> A["Pass 1 values"]
    A --> B["Apply any default<br/>still missing"]
    B --> C["Convert values to<br/>their declared types"]
    C --> D["Validate the<br/>completed value"]
    D -->|"a newly matched trigger<br/>adds more defaults"| B
    D -->|valid| E["Composed frontmatter:<br/>written values + defaults"]
    D -->|invalid| X["Schema error"]
    A -.->|"kept as written"| K["Source file, md set,<br/>lifecycle stacks"]
```

For example, with this document:

```yaml
---
$schema:
  retries: number(default(3))            # optional, with a default
  mode: string(required; default(auto))  # required, with a default
  note: string                           # optional, no default
mode: null
---
[{{ retries }}][{{ mode }}][{{ note }}]
```

`md compose` renders `[3][auto][]` and `md compose --frontmatter` shows
`retries: 3` and `mode: auto` (and no `note` key), while the file on disk
still says `mode: null` and has no `retries`. `md schema validate --output
json` lists both defaults in the file's `defaults` array.

Where each surface stands:

| Surface | Defaults |
|---|---|
| `md compose` output, the body, shell expansion, both frontmatter interpolation passes | present: the composed copy holds them |
| `md schema validate`, `DarkmatterSchemas::validate`, DMLS | judged as if written, listed in `defaults`; nothing is changed |
| Expressions, the call check, and DMLS typing | a property with a non-null literal default is never `null`: `retries` above is a `number`, so it needs no null guard. A default written as a `{{ }}` template does not count |
| The source file | never edited |
| `md set` | never writes a default. Under `server: "{ name: string(default(web)), port: number }"`, `md set doc.md server '{port: 80}'` writes `server: { port: 80 }` without `name: web` |

Rules:

- A **missing or `null`** property is filled. Any other written value wins,
  including `0`, `false`, `""`, `[]`, and `{}`.
- A `default(null)` on an optional property does nothing.
- A default inside an object applies only when that object exists:
  `server: { port: 80 }` gains `name: web` under
  `server: "{ name: string(required; default(web)), port: number }"`, while a
  document with no `server` gains nothing.
- A default is never inserted into a value a later stage still resolves (a
  whole-value `$(...)`, a value holding a `{{ }}` template) until it has
  resolved, nor into a key the caller owns. A default below a container a caller supplied fills the member
  the caller left out, and is the schema's value, not the caller's.
- A trigger whose match a default satisfies is applied, and its own
  defaults are inserted too.
- The source file is never edited. The inserted value is data: its text is
  never scanned for `{{ }}` or `$(...)`.
- Every reader sees the default, in either interpolation pass: with
  `x: string(default(hello))` and no `x`, `y: "{{ x }}"` composes to
  `y: hello`. A default inside a value that a template or a `$(...)` command
  produces is filled as soon as that value resolves, before the keys that read
  it.
- A default that breaks its own definition (`n: number(required; default("x"))`)
  is a schema problem at the default. Its message names the property and the
  schema location (`/properties/n/default`); it has no line or column in the
  document, because no document text holds it.
- An inserted default is judged with the rest of the frontmatter, in every
  pass, so a check that needs the file system can still fail on it: with
  `doc: file(required; eager; default(./note.md))` and no `note.md`, the
  document fails with `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing-file`, `system/file/not-readable`. That problem is the
  default's too. Its message ends with
  `(the value is the schema default at schema location `/properties/doc/default`)`,
  adding `in `<schema file>`` when a schema file declares the default (a
  referenced schema file, a trigger file, or the file a `Name@file` import
  read the type from), and it has no line or column. The error's hint names
  that default to repair instead of asking for a frontmatter correction. In a
  data output the diagnostic's `schema_default` gives the same path, schema
  location, and schema file. A problem with a value the document wrote keeps
  its own position.

### Declared but unset properties

A property the schema declares but the author did not write stays absent.
Composition never writes a `null` key for it. Reading it still gives `null`,
which interpolates as empty text, and it produces no "undeclared name" warning:
that warning asks the schema which names it declares, not the data.

```yaml
---
$schema:
  title: string        # optional, no default
---
[{{ title }}]          # renders "[]", no warning
```

Because nothing is added, every later reader sees only what was written: a
transcluded child, `--frontmatter` output, lifecycle actions, and `required`
checks. A child that declares `title: unknown(required)` therefore reports
`title` as missing when its parent never wrote it, and accepts it when the
parent wrote `title: null`.

A property with a default is different: composition writes the default, so the
composed frontmatter holds it, and expressions type it as present (see the
section above).

### The shell-deferral contract

A property whose value a later stage will compute has not been computed yet at validation time. Such a problem is **deferred**: once shell expansion and the second interpolation pass have run, compose validates the resolved frontmatter against the same effective schema and reports what remains. Deferral follows what a later stage will actually resolve, not what the text looks like:

| Value before shell expansion | First pass |
| --- | --- |
| `rule: "$(echo TimeSensitive)"` — a whole-value command, run in the shell stage | deferred |
| `content_policy: ["{{ rule }}"]` or `"{{ [rule] }}"`, reading that command's value | deferred, then judged as `[TimeSensitive]` |
| `content_policy: ["$(echo X)", TimeSensitive]` — `$(...)` inside a list is never run | judged as written, so rejected |
| `title: "see $(date)"` — `$(...)` after other text is never run | judged as written |

Deferral is decided per problem, at the problem's own path. A wholly later-resolved key — a whole-value command, or a value read from one — defers every problem beneath it. Otherwise a problem waits only when the value at its path (or, for a missing node, its nearest existing parent) still holds a `{{ … }}` template: rendering a template changes only its own value, so it can fix a problem there or on a parent that contains it, never one on a literal sibling. Two problems never wait: an unknown or missing key on a mapping (rendering changes values, not keys), and a problem beside a template the schema already accepted at a place marked `deferred` (that template's value was already allowed for, so what remains is a real mistake).

```yaml
$schema:
  cfg: "{ counts: number[] }"
cfg:
  counts: [three, "{{ x }}"]   # fails fast at /cfg/counts/0; /cfg/counts/1 waits
```

Any schema problem that does not depend on a later stage still fails fast, before a command runs. The post-shell check defers nothing except schema locations marked `deferred`: no later stage of compose resolves frontmatter, so a value that still holds `$(...)` or `{{ … }}` text there is judged as that text. The one exception is a `{{ … }}` template nested below a top-level key at a place the schema marks [`deferred`](../../../simplified-schema/docs/topics/language/types.md#universal-constraints); its consumer renders it later (a lifecycle event, for example), so every validation pass accepts it without judging it, while its literal siblings are still checked. When shell expansion is disabled, nothing else can be deferred and those problems fail immediately.

The post-shell check applies whichever schemas are in effect — the document's `$schema`, the baseline, and any matched trigger schema. `--disable schema-triggers` only removes trigger schemas from that set; it does not skip the check. Shell output is text, so with the built-in baseline:

```yaml
content_policy: "$(cat policy.txt)"   # policy.txt holds ["Duration(3mo)"]
```

fails `md compose` and `md compose --disable schema-triggers` alike: the resolved value is a string, not a list. Only with no effective schema at all (`--disable baseline-schema` and no `$schema` or matching trigger) is the expanded value left unchecked.

A library caller that validates the composed frontmatter itself can take this verdict over with `ComposeOptions::with_caller_owned_post_shell_verdict(true)` (Claudine does, so it can drop an optional value that shell output made invalid). Compose then still judges what that caller does not: values a result suffix (`::ok`, `::exit-code`, `::result`) typed, and, when trigger schemas are enabled, the full post-shell pass. A `{{ … }}` template that does not depend on a shell value has resolved by the time the first pass runs, so its value is checked like any authored value.

### Error rendering

A compose schema failure renders as a styled `BlockError` with an OSC8 link to the source file, the document's `description:` for context, and one bullet per problem:

- `missing {property}: required but not provided`
- `type {property}: {message}`
- `invalid {property}: {message}` (format/constraint failures such as `darkmatter-file`)

Each bullet shows the authored YAML line when it is known, and root-union failures include the matched arm index. Crucially, the error names the *property* — not the downstream tool that would otherwise have blown up.

## Type Coercion

Strict JSON Schema rejects a string where a boolean is declared — but many value sources can only ever produce strings. Shell expansion always yields a string; a ternary like `"{{ spec ? true : false }}"` renders the literal into a **quoted** scalar, so the stored value is the string `"true"`, not a real boolean. Coercion fixes this class of mismatch.

When a frontmatter value is not the declared type but converts to it without
changing its meaning, Darkmatter converts the stored value and accepts it:
`"yes"` against `boolean` becomes `true`, `"4"` against `number` becomes `4`,
and `"pear"` against `number` is an error. Conversion is always on, and
function arguments use the same engine. The rules (what converts, what never
converts, unions, nested values, raw JSON Schema, and the changes from
earlier releases) are described once, in
[Type Coercion](../../../simplified-schema/docs/topics/conversion.md#type-coercion).

Two consequences matter:

- **Conversion changes the stored value, not just the verdict.** A `has_spec`
  field holding the text `"false"` becomes a real `false`. Condition
  evaluators (`::block when="!has_spec"`, init-stack `when:`) treat any
  non-empty string as truthy, so leaving `"false"` as text would be a latent
  logic bug.
- **`numberlike` and `boolish` do not normalize.** They exist for values whose
  written form matters, such as a ZIP code.

### Where conversion runs

- **Library validation** converts a *working copy* of the instance, then
  validates it. It reports validity after conversion but performs **no
  document mutation**: `md schema validate` does not rewrite files.
- **The compose stage** writes converted top-level properties back into the
  frontmatter, so the real boolean, number, or text flows to every later
  stage and into the composed output. Each top-level property is converted on
  its own: one failing property does not stop its siblings. Values deferred
  to the post-shell check are skipped here and converted there. Conversion is
  idempotent.

A union keeps a value one option already accepts; otherwise the one
reachable option wins, a number beats a boolean, and JSON beats YAML. Any
other tie is an error naming each reading, and option order never matters,
including for root unions.

### Schema-selected `file` value materialization

File materialization is a sibling of coercion. It runs only when the effective
schema selects a `file` or `file(eager)` arm; an ordinary string is never parsed
or probed merely because it looks path-shaped.

A resolved local `file` value has two parts:

- its **spelling**, the text every reader sees: effective frontmatter, body
  prose, lifecycle messages, comparisons, string functions, and shell
  arguments;
- its **identity**, the file the schema selected plus the context that
  selected it, which every consumer that opens, probes, or links the file
  uses instead of looking the spelling up again.

The spelling is the file's path inside the **launch checkout** (the Git
repository or worktree the command was run in, the same one that supplies
`ctx.repo_root` and the Git file lists), written the way Git writes it: relative
to the checkout's root, with `/` separators. A linked worktree uses its own
root. Launched in the checkout `/work/repo`:

| Value | Selected file | Spelling |
|---|---|---|
| a caller in `/work/repo/sub` passes `spec=mod.md` | `/work/repo/sub/mod.md` | `sub/mod.md` |
| a caller in `/work/repo` passes `spec=sub/mod.md` | `/work/repo/sub/mod.md` | `sub/mod.md` |
| `docs/prompt.md` writes `spec: ../sub/mod.md` under `file(eager)` | `/work/repo/sub/mod.md` | `sub/mod.md` |
| a caller passes `spec=/tmp/notes.md` | `/tmp/notes.md` | `/tmp/notes.md` |

A file outside the launch checkout, a file in another checkout the request
knows of (a nested repository or a submodule), and every file of a run with no
checkout keep an absolute spelling. Windows drive-letter paths use `/` too
(`C:/work/notes.md`) wherever that keeps the name unchanged. A checkout
reached through another spelling of its path, such as macOS's `/var` for
`/private/var` or a symlinked parent folder, still gives the repository-relative
spelling, and a symlink inside the checkout keeps its own name. The spelling
grants no access: a consumer still checks where the file leads before it
reads. How a reference selects its file is described in
[Keep the selected entry, not just its text](biscuit-file/docs/topics/file-references.md#keep-the-selected-entry-not-just-its-text).

Because the spelling is the text Git reports, asking whether an input file has
uncommitted changes is a plain comparison, whichever way and from whichever
folder the caller named the file:

```yaml
$schema:
    spec: file(required; eager)
dirty: "{{ contains(ctx.dirty_files, spec) }}"
```

Which consumers use the spelling and which use the identity is listed in
[File values in expressions](darkmatter/docs/topics/darkmatter-expressions.md#file-values-in-expressions).

The materialization pass is idempotent: re-validating an already-materialized
value is a fixpoint, so compose → re-compose never drifts.

**Triggered on:**

- a present, non-null string selected by `file` or `file(eager)`, including
  top-level properties, inline-object sub-properties, arrays, pattern
  dictionaries (`"<string>": file(eager)`, under a property or directly
  under `$schema`), and the committed arm of a root or
  property union;
- a document value that an expression or a `$(...)` command produces. It is
  materialized as soon as it holds final text, before any expression that
  reads it runs, so a reader sees the launch-checkout spelling and opens the
  selected file:

  ```yaml
  $schema:
      spec: file(required; eager)
  base: ../sub
  spec: "{{ base + '/mod.md' }}"
  dirty: "{{ contains(ctx.dirty_files, spec) }}" # reads `sub/mod.md`
  ```
- a schema default for an eager `file`, at any depth: a top-level property, a
  mapping member, each list item, a dictionary value, a member of a container
  a caller supplied, and the default of the root-union arm a value selects.
  The default is filled and its file selected as soon as the value holding it
  is final: before the first expression runs, or, when an expression or
  command produces that value, right after it does. Every reader sees it:

  ```yaml
  $schema:
      paths: "{ spec: file(eager; default(../sub/mod.md)), label: string }[]"
  paths:
      - label: the spec
  dirty: "{{ contains(ctx.dirty_files, paths[0].spec) }}" # true
  copy: "{{ paths[0].spec }}"                             # sub/mod.md
  ```

  A default still waits while the value holding it does (a `{{ }}` template
  or `$(...)` command not yet resolved), and one that selects no existing file
  is left for the schema stage to insert and report.
- each item of an array of a union (`assets: asset[]`), judged on its own by
  the property-union rule: the value is rewritten through the one validating
  arm that carries an eager `file`, either as the item itself or as a field of
  an object arm. With `asset: [file(eager), number]`, the item list
  `["./a.md", 3]` normalizes to `["a.md", 3]`;
- eager values probe the ordered plan and require the first existing regular
  file; a caller's lazy value binds the first planned candidate without
  checking that it exists;
- caller-originated values use the captured launch context, document values
  use that document's source context, `with:` values and proxy overlays use
  the document that wrote them, and sequence parameters use the sequence
  document. Values that reach the same file in the launch checkout show the
  same spelling, whoever supplied them.
- a default resolves from the file that declared it: the document for its
  own inline `$schema`, the types file of a `Name@file` import, a referenced
  `$schema` file, or the trigger file whose layer added it. Every check of
  the default judges the file it selects from there: the choice of a union
  arm or branch, a `match()` glob (read from that file's folder), and the
  final verdict. A same-named file beside the receiving document neither
  satisfies nor replaces it:

  ```yaml
  # types/types.yaml (types/note.md exists; docs/note.md does not)
  kind: schema
  types:
      Paths:
          spec: "file(eager; default(./note.md)) | literal(none)"
          label: string
  ```

  ```yaml
  # docs/prompt.md
  $schema:
      paths: Paths@../types/types.yaml
  paths:
      label: the note
  copy: "{{ paths.spec }}" # types/note.md
  ```

  When the declaring folder has no regular file there (`types/note.md` is
  missing, or is a folder), the default is refused even if `docs/note.md`
  exists: composition and `md schema validate` fail before any reader,
  `::file`, or shell pre-flight reaches the receiver's note. The problem is
  the default's, and a plain `file(eager)` leaf reports the folder it
  searched:

  ```text
  no existing file matched reference `./note.md` while resolving from `…/types`
  (the value is the schema default at schema location
  `/$defs/Paths/properties/spec/default` in `…/types/types.yaml`)
  ```

  A string arm that the union selects instead still judges the default as
  the text it is, as below.

**Left verbatim (never rewritten):**

- `string`-typed properties, even when their value looks path-shaped — `string` is the literal-text contract.
- document-owned bare (lazy) `file` properties — `format: darkmatter-file-reference` is syntax-only and may legitimately name a file that does not exist yet (e.g. a `review_file` this run is about to produce). The value keeps its authored text (`out: ./out/new.md`) and resolves, from the document, when a consumer uses it. A comparison against a Git list therefore sees that authored text: `out: ./notes.md` in `docs/` never equals the Git entry `docs/notes.md`. Declare `file(eager)` for a file that must exist, or write the path from the repository root, when the comparison matters. Caller records selected by a lazy file arm are materialized in the pre-interpolation input prelude without adding an existence check.
- recursive lazy `file` values — they fail with a typed binding error because a
  recursive plan has no single path shape without I/O; use `file(eager)`;
- a value that resolves to a remote URL — there is no local path to project.
- an absent or `null` optional `file(eager)` property.
- a default or caller value at a position that only an unselected union arm
  types as an eager `file`. The arm that applies judges it as the text it is,
  whether or not a file of that name exists. With
  `paths: "{ kind: literal(file), spec: file(eager) } | { kind: literal(text), spec: string(max(12); default(./note.md)) }"`
  and `paths: { kind: text }`, `paths.spec` is the nine-character string
  `./note.md`, even beside a `note.md`, and so is `paths.spec=./note.md`
  set by a caller.
- a property or union item that two eager-`file` arms both accept, such as
  `{ path: ./a.md }` against overlapping object arms that each declare
  `path: file(eager)`; the rewrite never picks the closest arm.
- a lazy `file` arm under `eager` written on the union or its array
  (`lazy_asset[](eager)`): that `eager` is property timing and does not make
  the arm eager.
- a value still holding a `$(...)` shell expression or unresolved `{{ ... }}` template, until it expands; it is materialized then, as above.

**Read-only validation contract.** Library callers that use `validate` / `validate_with_positions` keep their current contract: validation coerces on a working copy and **does not mutate** the caller's `serde_json::Value`. Composition materializes eager values itself, so the spelling and identity described above are what interpolation, lifecycle events, and `inline-compose` see, and `ComposeReport::file_values` lists each selected file. The separate [`EffectiveSchema::normalize_frontmatter`](../../lib/src/markdown/schemas/mod.rs) API rewrites eager values to text only: inside the repository it gives the same checkout-relative spelling, but outside one it gives a path relative to the document's folder or the home (`~/…`) where composition gives the absolute path, and it records no selected file.

Stored values use `/` path separators on every OS, so a committed eager-`file` reference is portable across macOS, Linux, and Windows.

Caller records are the exception to the document-authored rewrite. Each record
retains its raw value and captured file-resolution origin. Before frontmatter
interpolation pass 1, an exactly selected eager or non-recursive lazy file arm
selects the file from that origin and binds its spelling and identity. Eager
local files must exist; lazy local files bind the first ordered candidate
without probing, HTTP(S) values remain typed remote identities, and recursive
lazy references fail because no single unprobed file exists. Frontmatter
expressions, the body, and lifecycle state all read the same spelling, for a
file at any depth below a top-level property too. The raw record remains
unchanged so fresh preparation can apply another active document's schema
without recapturing ambient state.

A root union selects a file arm without committing to one. When several arms
accept the caller's values, or none does, a caller property is still
materialized when every contending arm declares it as the same kind of file,
because the value resolves from the caller's origin whichever arm applies:

```yaml
$schema:
  - kind: 'literal(feature)'
    spec: 'file(required;eager;match(**/features/**/spec.md))'
  - kind: 'literal(fix)'
    spec: 'file(required;eager;match(**/fixes/**/spec.md))'
```

`--set spec=fixes/x/spec.md` from the repository root resolves from the root,
and its glob then selects the `fix` arm (below). When the arms disagree on
the file mode (`spec: string` in one, `spec: file` in the other) or one omits
the property, the caller value stays raw, and the eager-`file` rewrite leaves
it raw too rather than re-anchor it as though the document had authored it.
Refusing a caller's file value that no arm accepts names the launch directory
it was judged from, at any depth, whether the file is missing there or found
there but excluded by every arm.

A raw JSON Schema root may declare `properties` beside its `anyOf`. They
apply whichever arm is chosen, exactly as they do without the union:

```json
{
  "type": "object",
  "properties": { "count": { "type": "integer" }, "notes": { "type": "string", "format": "darkmatter-file" } },
  "anyOf": [
    { "properties": { "kind": { "const": "a" } }, "required": ["kind"] },
    { "properties": { "kind": { "const": "b" } }, "required": ["kind"] }
  ]
}
```

A caller's `--set count=3` converts to the integer before an arm is judged,
so the arm that applies is still found and a caller file it declares
resolves from the caller's origin; an
eager `notes` is normalized like one an arm declares; and `md clean` quotes
and suggests keys against `count` and `notes` too.

A root `unevaluatedProperties: false` beside the `anyOf` reads every
accepting arm. With arms requiring `name` and `age` respectively,
frontmatter declaring both is valid, its eager files are normalized, and a
caller's values compose; a key no arm and no root `properties` declares is
still rejected.

### Root unions and file `match`

Each simplified arm's declared glob is compiled into that arm as
`x-darkmatter-match`, and an existing file outside it rules the arm out. An
arm with several `match(...)` groups, as when a reused named type adds its
own, keeps every group, and a file must satisfy each one. The glob is
enforced on a property whose type is `file` or `file[]` (directly or through
a named type that is just that file) and on every file inside a recursive
named type the arm uses, at every depth of the value. Any other file in the
arm (a union alternative such as `file(match(…)) | number`, a file in an
inline object, a dictionary value, a tuple slot, a list of a union) only
suggests, as it does in a single schema:

| Value | Result |
|---|---|
| `spec=fixes/x/spec.md` | the `feature` arm is ruled out; the `fix` arm applies |
| `spec=features/x/spec.md` | the `fix` arm is ruled out; the `feature` arm applies |
| `kind=fix spec=features/x/spec.md` | invalid: `` `…/features/x/spec.md` is outside this schema arm's `match(**/fixes/**/spec.md)` `` |

A recursive type is not changed for its other uses: the arm compiles its own
copy of each definition that reaches a glob (`$defs` key
`<name>@match:<property>`), and the shared definition keeps the
suggestion-only body a single schema or a merged trigger payload uses. A
glob reached through a definition makes the schema depend on where the
document lives, so its validator is never shared between documents in
different folders.

```yaml
$schema:
  - node: "file(match('./notes/*.md')) | { children: node[] }"
    spec: node(required)
  - spec: number
```

| Document | `spec` | Result |
|---|---|---|
| `a/doc.md` | `./notes/x.md` (exists) | valid |
| `b/doc.md` | `../a/notes/x.md` (the same file) | invalid: outside `b/notes` |
| `b/doc.md` | `{ children: [../a/notes/x.md] }` | invalid: the nested file is judged too |

With `spec: "file(match('./notes/*.md')) | number"` in place of `node`, the
same `b/doc.md` with `spec: ../a/notes/x.md` is valid: that glob only
suggests.

The same judgment runs wherever an arm is chosen: caller-file projection,
coercion, and the final verdict. When every arm fails, an arm ruled out by its
glob is reported only if all of them were, so the reader sees the requirement
of the arm the path selected. Identical globs and globs declared in just one
arm are enforced too, including beside a raw JSON Schema arm. A missing file
and template or shell syntax are never judged; the comparison uses `/`
spelling relative to the launch directory, where completion walks the glob.
The full rule is in [Defining Schemas — Files](../../../simplified-schema/docs/topics/language/types.md#files).

## Interaction With `--set` and `--state`

Because the compose stage validates the *effective* frontmatter, overrides participate fully:

```bash
md compose doc.md --set '{spec: "design.md"}'
```

- `--state` fills missing or null values before validation.
- `--set` overrides values before validation.
- A caller `--set` value selected as an eager or non-recursive lazy file shows
  its repository-relative [spelling](#schema-selected-file-value-materialization)
  in effective frontmatter and the body alike: from `sub/`,
  `--set '{spec: "mod.md"}'` reads as `sub/mod.md`.

So `spec: ""` + `--set spec=design.md` validates, while `spec: "design.md"` + `--set spec=""` fails. The same applies to transcluded children: a parent's `::file set=` overlay is applied before the child's schema stage, so the parent can satisfy a child's required property.

## Library API

```rust
use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
use darkmatter::markdown::schemas::DarkmatterSchemas;

// The context resolves `$schema` references and `file` values; build it for
// the directory the documents belong to.
let context = build_resolution_context(&RequestSnapshot::new("/work/project"))?;
let api = DarkmatterSchemas::new(context)
    .with_baseline_from_file("./schemas/baseline.yaml")?;

let report = api.validate(&markdown)?;
if !report.valid {
    for problem in &report.problems {
        eprintln!("{}: {}", problem.path, problem.message);
    }
}
```

`DarkmatterSchemas` also exposes `effective_for(&Markdown)` (resolve + merge into an `EffectiveSchema`) and `detect(&[&Markdown], DetectOptions)`.

`validate_summarized(&Markdown)` returns the same report as `validate`
together with a `PreparationSummary` from the same schema resolution. Its
`layers` (a `SchemaLayers`) says which layers applied: `document` (the
document's own `$schema`), `triggers` (the matching triggers that layered a
payload, as `TriggerSource`s in layering order), and `baseline`.
`has_schema()` is `false` when none did, and the report is then vacuously
valid. Use it instead of calling `effective_for` again just to learn which
schema applied; an `EffectiveSchema` you already hold answers the same through
`layers()`:

```rust
let (report, summary) = api.validate_summarized(&markdown)?;
if report.valid && !summary.has_schema() {
    println!("no schema applies; valid by default");
} else if !summary.layers.document {
    println!("judged only by {} trigger(s) and the baseline", summary.layers.triggers.len());
}
```

`validate_timed(&Markdown)` returns the same result as `validate` together
with a `ValidationTimings` (the stages above, `total()`, `unassigned()`,
`compile_cache()`, and `matched_triggers()`), on failure too. Trigger
discovery happens when the instance is built, so record it separately and fold
it in:

```rust
use darkmatter::markdown::schemas::{ValidationStage, ValidationTimings};

let (api, discovery) = ValidationTimings::record(|| api.with_trigger_discovery());
let (report, mut timings) = api?.validate_timed(&markdown);
timings.absorb(discovery);
for (stage, elapsed) in timings.stages() {
    eprintln!("{}: {elapsed:?}", stage.name());
}
```

`ValidationTimings::record` times any span of work on the calling thread, and
`ValidationStage::time` lets a host attribute its own work (such as checking
whether a cached trigger registry is still fresh) to a stage. Timings carry
durations, trigger file names, and the cache state, never document values or
schema bodies. See [the topic reference](../topics/schemas/definition.md#library-api) for the full type surface.

## Limitations (v1)

- No remote `$schema` references.
- No nested object schemas — `object` accepts any shape; use a referenced sub-schema for stronger typing.
- Arrays whose items may be one of several types cannot be expressed in SimplifiedSchema; reference a JSON Schema file instead.
- No `additionalProperties: false` opt-in, no `--no-coerce` strict mode, and no `md schema validate --write` to persist coerced values to disk.

## See Also

- [`docs/topics/schemas/definition.md`](../topics/schemas/definition.md) — the complete grammar, type, and constraint reference.
- [`docs/inline/fm-interpolation.md`](./fm-interpolation.md) — the stage that runs immediately before schema validation.
- [`docs/inline/fm-shell-expansion.md`](./fm-shell-expansion.md) — the stage that runs immediately after.
