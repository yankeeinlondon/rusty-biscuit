---
kind: canonical-documentation
---

# Data Contracts

Every `md` command can print its result as data, so a script, a CI job, or an
editor can read the outcome and every problem as one value instead of parsing
text. This page says what that value holds for each command.

```sh
md compose notes.md --output json
```

```json
{
  "file": "notes.md",
  "outcome": "failure",
  "document": null,
  "diagnostics": [
    {
      "code": "dm.reference.missing_hyperlink",
      "severity": "error",
      "message": "Missing local target: ./missing.md",
      "source": { "file": "/work/notes.md", "line": 3, "column": 5, "section": "notes", "inserted": false },
      "expected_type": null,
      "actual_type": null,
      "span": { "start": 14, "end": 39 },
      "iteration_path": [],
      "reason": "file not found",
      "construct": "hyperlink",
      "reference": "./missing.md",
      "failure": "no-match",
      "included_via": []
    }
  ],
  "summary": { "references": 2, "documents": 1, "ok": 1, "broken": 1 },
  "lifecycle_output": [],
  "read_set": []
}
```

`json`, `json5`, `yaml`, and `toml` all carry the same value; the examples here
use JSON. How to choose an output, and how the families differ, is on
[Output and Width](./output-and-width.md).

## Streams and exit status

A data output writes exactly one value to stdout and nothing to stderr. Anything a
run has to say is in that value or is not said. That includes warnings, `--perf`
timings, and the output of lifecycle actions and shell steps.

| Status | Meaning | stdout | stderr |
|---|---|---|---|
| 0 | the command ran and succeeded | one value | nothing |
| 1 | the command ran and failed | one value that says so | nothing |
| 2 | a usage error: no command ran | empty | the parser's message |
| 130 | interrupted with Ctrl-C | empty | nothing |

Once the arguments parse, the command writes one value, including when the input
cannot be read. `--show` combines with a data output: the value is printed and
also opened (see [Opening the output in an app](./output-and-width.md#opening-the-output-in-an-app)). `--shell` prints its
own report and cannot be combined with one.

```mermaid
flowchart LR
    A[arguments parse] -->|usage error| U[stderr, exit 2, no value]
    A --> R[read input, prepare, run]
    R -->|each warning| D[(diagnostics)]
    R -->|success| S[exit 0]
    R -->|failure| F[exit 1]
    D --> S
    D --> F
    S --> O[one value on stdout]
    F --> O
```

## `md compose` and `md render`

`md compose` and `md render` (and `md FILE`) print the same envelope, defined by
[`compose.yaml`](../../cli/schemas/output/compose.yaml) and
[`render.yaml`](../../cli/schemas/output/render.yaml).

| Field | Value |
|---|---|
| `file` | the file as given on the command line; `null` for stdin |
| `outcome` | `"success"` or `"failure"` |
| `document` | the document as a Markdown string; `null` on failure |
| `diagnostics` | every diagnostic the run reported, in [this order](#which-diagnostics-in-which-order); `[]` when there were none |
| `summary` | the reference check's totals; `null` when no check ran |
| `perf` | `md compose --perf` [timings](#timings); absent without that flag |
| `lifecycle_output` | what [lifecycle and shell steps](#lifecycle-output) printed, in run order; `[]` when there was nothing |
| `read_set` | the files and URLs the run's expressions [read](#read-set), sorted; `[]` when there were none |

`document` is always Markdown, even though `md render` defaults to terminal text.
It is the Markdown the same command's `--output markdown` would print, with
`--frontmatter` and `--width` honored, and without the final newline that printing
to stdout adds.

`summary` counts what the reference check saw. `md compose` runs the check on a
file argument; stdin has no base directory to resolve against, and `md render`
does not run it, so both report `null`.

| `summary` field | Value |
|---|---|
| `references` | references checked |
| `documents` | documents checked, the named one included |
| `ok` | references that resolved |
| `broken` | references that did not |

### Timings

`--perf` places timings in the value instead of on stderr. There is one entry per
command-level and pipeline stage, in run order.

```json
"perf": {
  "stages": [
    { "name": "resolve input", "milliseconds": 6.19 },
    { "name": "load input", "milliseconds": 0.2 },
    { "name": "capture context", "milliseconds": 2.36 }
  ]
}
```

### Lifecycle output

A formatted run writes lifecycle output to stderr. A data run captures it here, one
entry per step, so nothing is dropped and stdout stays one value. `stage` is the
lifecycle event, `step` is the action or the shell command, and `text` is what it
printed, exactly.

```yaml
---
composed:
    - stdout: "hello **bold**"
    - shell: "echo from-shell"
finalize:
    - info: "done"
---
```

```json
"lifecycle_output": [
  { "stage": "composed", "step": "stdout", "text": "hello **bold**" },
  { "stage": "composed", "step": "echo from-shell", "text": "from-shell\n" },
  { "stage": "finalize", "step": "info", "text": "done" }
]
```

### Read set

`read_set` lists every file and URL an expression read during the run, so a
script can tell which inputs a composed document depends on (for example, to
rebuild it when one of them changes). It is always present, success or failure.

```markdown
---
title: Release
---
Owner: {{ frontmatter("team.md").owner }}
{{ file_exists("CHANGELOG.md") }}
{{ load_data("servers.yaml", "string[]") }}
```

```json
"read_set": [
  "/work/CHANGELOG.md",
  "/work/servers.yaml",
  "/work/team.md"
]
```

- **What counts.** Each read-side function records the file it reads:
  `load_data`, `frontmatter`, `try_frontmatter`, `file_exists`,
  `markdown_title`, `markdown_body_empty`, and `validate_schema`. Schema files a
  `load_data` contract or `validate_schema` imports count too, at any depth,
  including every one read before an import failed. The path functions
  (`absolute`, `basename`, `join`, `link`, …) and `has_skill` record the
  candidates they probed, and `find_first_index`/`find_last_index` the folder
  they listed. Links, transclusions, `find_files` glob listings, and other
  files the run touches without an expression do not.
- **Every pass counts.** A read during the reference check, the lifecycle,
  pre-flight, or composition is reported, including a read in a transcluded
  document. A run that fails reports the reads made before it stopped, the file
  that failed to read or parse included, even when the failure came in the
  reference check before composition started.
- **Misses count.** A missing file records every path it was looked for:
  `file_exists`, `load_data`, and `frontmatter` on a missing file, and a
  contract import that does not exist. So `CHANGELOG.md` above appears whether
  or not it exists. A reference that names no concrete file, such as an empty
  string, records nothing.
- **Form.** Local files are absolute paths with `/` separators; URLs are
  written as the remote cache normalizes them, query included. A URL a host
  policy refused is still listed. Each entry appears once, in lexical order.
- **`md render`** runs no expressions, so its `read_set` is always `[]`.

## Diagnostics

A diagnostic is one reported problem. The same problem has the same fields
everywhere: a call the editor (DMLS) marks with `dm.expression.incompatible_call`
at `notes.md:4:18` is the record `md compose` rejects the document with and the
record this output prints.

| Field | Value |
|---|---|
| `code` | a stable `dm.<family>.<kind>` code, shared with DMLS; see [Codes](#codes) |
| `severity` | `"error"`, `"warning"`, or `"info"` |
| `message` | the problem in words |
| `source` | where the problem is, as below, or `null` when no file is known |
| `expected_type` | for a call argument, the parameter's declared type; for a [contract mismatch](#data-errors), the type the offending value should have had; otherwise `null` |
| `actual_type` | for a call argument, the argument's type; for a contract mismatch, the kind of value found; otherwise `null` |
| `span` | `{ "start", "end" }`, the byte range of the failing construct in `source.file`; otherwise `null` |
| `iteration_path` | for a failure while a `::map` or `::filter` body was being processed, the position of each item, outermost first, as `{ "collection", "position" }` (a number for an index, a string for a key), one per iteration frame of the [trail](#trail); otherwise `[]` |
| `data_location` | for `dm.data.malformed`, `dm.data.contract_mismatch`, and a `dm.list.*` failure of a rendered list, and for a `dm.schema.*` problem on a frontmatter property whose value one `load_data` call returned directly, where in the loaded data file the problem is; see [Data location](#data-location). Absent, not `null`, on every other diagnostic |
| `grants_needed` | for `dm.schema.slot_approval_required`, the approvals any one of which would allow the schema slot's read, in prompt order, as `{ "kind", "target", "scope" }` (`kind` is `file` or `url`; `target` is the file's path or the exact URL; `scope` is `once`, allow for this run, or `persisted`, "always allow" a file by saving it to `permissions.file-read`); see [Schema Slots](../topics/schemas/schema-slots.md#failures). Absent, not `null`, on every other diagnostic |
| `schema_default` | for a `dm.schema.*` problem with a value a schema default supplied (a required property the document left out, filled from its `default(...)`), where that default is declared, as `{ "path", "schema_location", "schema_file" }`: `path` is the dotted property path, `schema_location` the JSON Pointer of the `default` keyword (for example `/properties/doc/default`), and `schema_file` the schema file that declares the default (for a default inside a type imported with `Name@file`, that import's file, not the importing schema), omitted for the document's inline schema or a compiled-in one. No authored text holds such a value, so `source` names the document with a `null` line and column. Absent, not `null`, on every other diagnostic |
| `related` | other locations involved in the problem, as `{ "message", "source" }`: the other declarations of a host registration conflict, or the finding that stopped a `dm.check.not_checked` record's check. Each `source` carries its own file and coordinates. Omitted when the diagnostic has no related location |
| `hint` | how to fix the problem, as one sentence, such as `"create renderers/_frontmatter.md before a real run, or correct the `prompt:` reference"`. Omitted when the producer has no fix to suggest |
| `notes` | supporting lines a person reads under the message, in order, such as each link of a provider selection chain. Unlike `related`, a note has no location of its own. Omitted when empty |
| `trail` | how the problem was reached, outermost first: the transclusions, `::map`/`::filter` items, and host constructs (such as a Claudine task) on the way to it; see [Trail](#trail). Omitted when there are none, and on commands other than `md compose` and `md render` unless a host frame is in it |

`related` is the field for any other location that explains a problem.
`notes` is an addition to that record: it holds facts with no location of
their own, so a reader who only wants locations can ignore it.

Severity describes the problem, and `outcome` describes the run. A problem an
`--allow` recovered keeps its severity while the run succeeds, so `severity: "error"`
can appear with `outcome: "success"`. A warning a `--deny` made blocking stays
`"warning"` while the run fails, with one exception: a `style` key that
`--deny` made blocking on `md render` (`dm.style.unknown_key`,
`dm.style.deprecated`) is reported as `"error"`.

`source` locates the problem in the document that was written, not in the composed
result, so transclusion cannot shift it:

| `source` field | Value |
|---|---|
| `file` | the resolved path of the file that holds the problem, with `/` separators on every OS (`C:/work/doc.md` on Windows), or the URL of a remote document; `null` for stdin |
| `line` | the authored line, one-based; `null` when no authored position is proven, as for a document built in memory or a line counted in rewritten text |
| `column` | the authored column, one-based and counting characters; `null` as for `line`, and for a problem whose producer knows only the line. One exception: a frontmatter property that fails schema validation (a `dm.schema.*` validation problem, not a slot record) keeps the validator's UTF-8 byte column (a `😀` before the node counts as 4), as described in [Problem Locations](../topics/schemas/definition.md#problem-locations) |
| `section` | the composed anchor slug of the innermost heading at or before the problem; absent above the first heading, and on diagnostics that do not compute it |
| `inserted` | `true` when an expression, a shell step, or a `replace:` value created the reference, so `line` and `column` point at the construct that created it |

A problem inside transcluded content points at the transcluded file, not at the
`::file` directive that included it. A problem whose producer knows no file falls back
to the document the command named, with a `null` line and column. See
[what each family reports](../errors/composition-problems.md#how-a-problem-is-located).

### Trail

A diagnostic records how its problem was reached as one trail of frames,
outermost first. Three kinds of frame exist:

| Frame | Fields | Written by |
|---|---|---|
| `{ "kind": "host", "host", "label", "property", "source" }` | the host's noun for the construct (`"task"`, `"group"`, `"sequence"`), its display label, the authored property path such as `"sequence[1].prompt"`, and, when proven, where the construct is authored | a host, such as Claudine's document check |
| `{ "kind": "included", "file", "line" }` | the including document and the authored line of its `::file` or `::toc-linking` directive (absent when unknown) | Darkmatter, for a reference problem in a transcluded document |
| `{ "kind": "iteration", "collection", "position" }` | the source reference as written and the item's original position (a number for an index, a string for a key) | Darkmatter, for a failure inside a `::map` or `::filter` item |

Every diagnostic shows Darkmatter's own frames in two fixed fields:
`iteration_path` lists the iteration frames (`[]` when there are none), and a
reference problem's `included_via` lists the included frames (`[]` for a
problem in the root document). `md compose` (and `md render`) write the
`trail` field whenever the trail has a frame, holding every frame in order,
so a problem in a transcluded file or a `::map` item carries both its fixed
field and its `trail`. Every other command (`md validate refs`, `md graph`,
`md schema validate`, …) keeps the form it published before trails existed:
it writes `trail` only when the trail holds a host frame, which `md` never
pushes, so those commands never write it.

```json
{
  "code": "dm.collection.callback_failed",
  "severity": "error",
  "message": "… at teams[2]",
  "iteration_path": [{ "collection": "teams", "position": 2 }],
  "trail": [
    { "kind": "host", "host": "task", "label": "metadata", "property": "sequence[1].prompt" },
    { "kind": "iteration", "collection": "teams", "position": 2 }
  ]
}
```

The record above, reported by a Claudine dry run, carries the task that
reached the failure. The same failure from `md compose` has the same
`iteration_path` and a `trail` of only the iteration frame:

```json
{
  "code": "dm.collection.callback_failed",
  "iteration_path": [{ "collection": "teams", "position": 2 }],
  "trail": [{ "kind": "iteration", "collection": "teams", "position": 2 }]
}
```

A missing link in a transcluded file, from `md compose`, has an
`included_via` step and the matching `included` frame:

```json
{
  "code": "dm.reference.missing_hyperlink",
  "included_via": [{ "file": "/work/docs/root.md", "line": 3 }],
  "trail": [{ "kind": "included", "file": "/work/docs/root.md", "line": 3 }]
}
```

`md validate refs --output json` reports the same problem with the same
`included_via` and no `trail`.

### Reference details

A reference problem also carries what the [reference report](./validate.md#the-reference-report)
shows in its rows, as separate fields. So does an expression that failed because
the file a read-side function names could not be read, such as
`frontmatter("missing.md")`: its `construct` is the function, as in
`"frontmatter()"`, and its `reference` is the argument as written. A remote
fetch that fails after its host was allowed (the request fails, or the response
is not UTF-8 text) carries them too, with reason `"unreachable"` and failure
`"io"`; its `message` keeps the remote runtime's wording. Other diagnostics
omit these fields. The cases `load_data` meets are
listed under [Data errors](#data-errors).

| Field | Value |
|---|---|
| `reason` | the reason phrase, such as `"file not found"` or `"no matching heading"` |
| `construct` | the construct phrase, such as `"hyperlink"`, `"image"`, or `"::code"` |
| `reference` | the reference as written |
| `failure` | the [file-reference failure class](../errors/file-reference-failures.md), such as `"no-match"`, when the reference failed to resolve |
| `included_via` | the transclusion path, outermost first, as `{ "file", "line" }` steps, one per included frame of the [trail](#trail); each `line` is the authored line of the `::file` or `::toc-linking` directive, or `null`. `[]` for a problem in the root document. Written on a reference problem; a failure with no single reference (such as a read-side function's file) omits it |
| `base` | for a missing document (`dm.reference.missing_document`) or a missing target `md compose` reports, the file or directory the reference was resolved against. `md validate refs` and `md graph --validate` keep their earlier records and never write `base`, `resolved`, `searched`, `suggestions`, or a missing target's `hint` |
| `resolved` | for a missing document or target, the one path the reference resolved to |
| `searched` | for a missing document whose reference was looked for in more than one place, or searched recursively (`%`), every path checked, and every directory a recursive search walked, in search order |
| `suggestions` | up to three existing files near the reference's file name, from the searched directories, in search order. A directory the host's permissions refuse is never read. A name that differs only by case is offered when it is a different file (on a case-sensitive volume, `Notes.md` beside a missing `notes.md`) and never when it is the same directory entry. A suggestion is shown, never used |

## Which diagnostics, in which order

- **Warnings** come in the order the run found them: passive checks first,
  then what composition reports while it runs. The passive checks report a
  lifecycle stack's calls (event by event, each surface in authored order),
  then the document's calls by authored position: frontmatter first, then
  the body top to bottom, with `{{ … }}` expressions and `::block`/`::file`
  conditions interleaved where they are written. Transcluded documents report
  in the order their directives appear.
- **A failure** comes after the warnings reported before it. Earlier warnings
  are kept: a category 3 call reported before a failing `{{ 1 / 0 }}` is in
  the failure value too. A rejected call keeps the passive warnings found
  before it in that order, including an earlier call in its own expression;
  a finding after the rejected call is not reported, since the check stops
  there. A static `::map`/`::filter` defect (an invalid source, a pattern, a
  sort key, a protected parameter name) is rejected the same way: a recovered
  untyped source written before it keeps its `untyped_map_source` or
  `untyped_filter_source` warning in the value. A failure in a transcluded
  document comes after every warning of the documents that transclude it,
  outermost first, then its own: a parent's passive check covers the whole
  parent before any child composes, so a parent warning written after the
  `::file` line is reported too.

  ```text
  parent.md                         child.md
  1 {{ file_exists("") }}           1 {{ file_exists("https://") }}
  3 ::file ./child.md               3 {{ min(true, 5) }}
  5 {{ file_exists("http://") }}
  ```

  reports `always_false_call` at `parent.md` lines 1 and 5, then at
  `child.md` line 1, then `incompatible_call` at `child.md` line 3.

- **A policy stop** (`--deny`) lists each warning once, with its own severity:
  a denied `warning` is still `"warning"`. The policy decides the outcome, not
  the diagnostic.
- A check that stops a run before composition starts reports what that
  check found. A rejected call the pre-flight walk finds (the walk checks
  each document before it runs a shell) reports the same warnings ahead of
  it as the compose pass would: those of the document that holds it, after
  those of every document that transcludes it.
- **A rejected call** reports the call's own record wherever it is authored:
  in the body, in frontmatter, in a `::block` or `::file` condition, or on a
  lifecycle surface (an action's text, a `when:` condition, a `shell:`
  command, a side-effect argument such as `ensure_file:`, a `set:` value, or
  a control reason such as `error:`). The record is the one DMLS shows for
  the same bytes, located in the file as written. A lifecycle rejection stops
  the run before `initialize`, so no lifecycle effect runs; the lifecycle
  warnings found before it come first.

  ```yaml
  ---
  composed:
    - stdout: "{{ min(true, 5) }}"
  ---
  ```

  ```json
  { "code": "dm.expression.incompatible_call", "severity": "error",
    "message": "min: argument 1 (`a`) is literal true, expected number (…)",
    "source": { "file": "/work/doc.md", "line": 3, "column": 21, "inserted": false },
    "expected_type": "number", "actual_type": "literal true",
    "span": null, "iteration_path": [] }
  ```

## Codes

Call findings use the editor's codes (`dm.expression.incompatible_call`,
`uncertain_call`, `always_false_call`, `incomplete_analysis`), schema problems
the editor's schema codes (`dm.schema.type_mismatch`, `constraint`,
`missing_required`, `unknown_key`, `invalid_file_reference`, `prepare`), and a
recovered problem the code [`--deny`](./policy.md) takes for it. A failure is
classified by what failed:

| Code | Failure |
|---|---|
| `dm.frontmatter.yaml_parse` | the frontmatter YAML, or its `---` fence, does not parse; located |
| `dm.input.read_failure` | the input, or a file it needs, cannot be read |
| `dm.expression.parse_failure` | an expression does not parse, including a `when=` condition on `::file` or `::block`; located at the directive's opener |
| `dm.expression.evaluation_failure` | an expression fails to evaluate; located when the expression is authored in the file |
| `dm.expression.unknown_function` | an expression calls a function that does not exist |
| `dm.expression.unknown_current_member` | an expression reads a `current` member the document's host does not have, such as `current.claudine_pidd` or the removed `current.ctx.cwd`, in a body span, a `when=` condition, frontmatter, or a `::map`/`::filter` callback (which keeps its `iteration_path`); DMLS reports the same code as you type |
| `dm.data.*` | a `load_data` call fails on its data or its contract (`malformed`, `contract_mismatch`, `not_a_container`, `row_shape_conflict`, `unsupported_format`, `this_import_rejected`, `invalid_options`); a missing or unreadable data file is `dm.expression.evaluation_failure`, as for any read-side function; see [Data errors](#data-errors) |
| `dm.list.*` | a `load_data` call read a [list document](../topics/list-documents.md) that cannot be rendered; see [List errors](../topics/loading-data.md#list-errors) |
| `dm.directive.parse_failure` | a `::` directive does not parse (located at its opener in the file as written; a `::shell-block`'s own option or command is `dm.shell.failure`), a block marker has no partner (located at the marker), or a `prologue`/`epilogue` is not a string or a list of strings (located at its key's line) |
| `dm.toc_linking.invalid_level`, `dm.toc_linking.invalid_cleanup`, `dm.toc_linking.invalid_filter` | a `::toc-linking` `level=` names no level from `h1` to `h6`, a `cleanup=` names an unknown service, or a `keep=`/`filter=` pattern does not compile; a target chain that resolves nothing is `dm.reference.failure`, and a target that cannot be read `dm.input.read_failure` |
| `dm.file_links.invalid_depth`, `dm.file_links.missing_source`, `dm.file_links.not_a_directory`, `dm.file_links.invalid_glob` | a `::file-links` `--depth` is not a non-negative integer, the directive is in a document with no source file, a `--dir` target is not a directory, or its glob is invalid, leaves the file tree, or cannot be rooted; a `--dir` target that does not exist is `dm.reference.failure`, and a directory that cannot be read `dm.input.read_failure` |
| `dm.collection.*` | a `::map` or `::filter` fails (`malformed`, `untyped_map_source`, `untyped_filter_source`, `invalid_source`, `pattern_mismatch`, `invalid_sort_key`, `callback_failed`), located at the directive opener or the failing callback; a callback that fails on an unknown `current` member is `dm.expression.unknown_current_member` instead; a static defect is reported once, with `iteration_path: []` |
| `dm.iteration.visit_limit`, `dm.iteration.expansion_limit` | a request ran past `--max-iteration-visits` or `--max-expansion-bytes`; located at the authored text whose work was being paid for: the collection opener for a visit, the copied body text, or the `{{ }}`, `::shell`, `::shell-block`, or `::file` whose output was being inserted (a cached child that is included again is located at the including `::file`) |
| `dm.shell.failure` | a shell command fails, times out, or is refused, or a `::shell-block`'s option or command does not parse (located at that line in the file that holds the block) |
| `dm.reference.missing_transclusion` | a `::file` or `::code` target matches no file; a target that exists but cannot be read is `dm.input.read_failure` |
| `dm.transclusion.remote_needs_approval` | a remote `::file`, `::code`, or `prologue`/`epilogue` URL was not fetched because `permissions.network` is `ask` and the run did not allow its host (`--allow host=HOST`); no request is sent |
| `dm.transclusion.pending_section_target` | a `prologue:` or `epilogue:` target depends on frontmatter command output, which is unavailable to shell approval preflight |
| `dm.transclusion.failure` | a transclusion fails for another reason (such as a cycle, an unsupported file type, or a URL while remote execution is disabled); a warning under `ignore_invalid: true`, located at the directive or value that wrote the target. A tolerated child failure that has no code of its own (such as a child whose frontmatter does not parse) is reported with this code too, at the including directive |
| `dm.reference.failure` | a file reference does not resolve or is invalid (such as a bare `@`), from `md compose`, `md validate refs`, and `md graph` alike; a link's or image's record (`[x](@)`, reason `invalid file reference`) names the link's line and column; an inclusion's record names the directive or `prologue`/`epilogue` value that wrote the target, in the file that wrote it (a child's included), and so does the warning when a `::file` tolerates a child's failure |
| `dm.compose.parameter_binding` | a supplied value does not bind to its parameter |
| `dm.setter.invalid` | a `key.path=value` setter cannot be applied: its value is an invalid container, its path meets a scalar parent or an index out of range in a document, or a scalar setter overlaps a setter below it. The message names the argument and its path; `source` is null, because a command-line value is in no file |
| `dm.lifecycle.failure` | a lifecycle event fails (an `error:` action, a failed action) |
| `dm.hash.no_stored_hash` | `md hash --diff` found no stored hash to compare against |
| `dm.hash.changed` | `md hash --diff` found the document differs from its stored hash |
| `dm.schema.baseline` | `md schema validate --schema` could not load the baseline schema |
| `dm.output.serialization_failed` | the value cannot be written in the requested format; see [TOML](#toml) |
| `dm.output.open_failed` | `--show` could not open the file |
| `dm.config.invalid`, `dm.config.reference` | `~/.darkmatter.yaml` or the repository's `.darkmatter.yaml` does not load, for a command that reads the configuration (`md compose`, `md graph`, `md validate refs`); one record per problem, with the file, line, and column. See [Configuration Files](../topics/configuration.md#how-md-and-claudine-report-configuration) |
| `dm.config.not_saved` | `md init` has nowhere to write: no home directory can be found. See [`md init`](./init.md#exit-status) |
| `dm.style.*`, and `dm.schema.*` for a style | `md render` could not use a style setter, a `--style` file, or the merged style; see [Style input errors](#style-input-errors) |
| `dm.normalization.level_overflow`, `dm.normalization.validation_failed` | heading normalization would push a heading past H6, or a heading structure rule failed; `Markdown::normalize` and `Markdown::relevel` return these too. See [Headings pushed past H6](../errors/composition-problems.md#headings-pushed-past-h6) |
| `dm.compose.failure` | anything else, on any command |

A `::toc-linking` or `::file-links` failure that `md compose` tolerates (it
leaves the directive out and continues) is a `warning` with the code from the
table above, never a generic one.

A heading that composition cannot place within H6 is a `warning` with its own
code too: `dm.transclusion.heading_overflow` when a `::file` child's heading
is written as bold text instead, and `dm.normalization.level_overflow` when
heading normalization is skipped.

A warning whose producer declares no code reports `dm.compose.warning`. These
warnings belong to the run's output rather than to composition:

| Code | Warning |
|---|---|
| `dm.output.fractional_width` | `--width` was fractional and was rounded down |
| `dm.config.created` | `info`: `~/.darkmatter.yaml` did not exist, so this run created it with every setting at its default; names the file. Reported once, by the run that created it, for every command except `md init` |
| `dm.config.missing` | `~/.darkmatter.yaml` does not exist and could not be created (or there is no home directory), so every setting takes its default; names the file and why. Reported once per run by every command (a repository without `.darkmatter.yaml` is not reported) |
| `dm.config.migration` | a legacy policy file (`.darkmatter-shell-whitelist`, `.darkmatter-shell-blacklist`, `.config/darkmatter/schema-read-policy`) was converted into the configuration, a line of it was dropped, a blacklist rule became a `!` exclusion, or a source was kept; one record per notice. See [Migrating Legacy Policy Files](../topics/configuration.md#migrating-legacy-policy-files-temporary) |
| `dm.config.not_saved` | an "always allow" answer could not be saved to the user's `permissions`; the operation is still approved for this run. See [Saving an "Always Allow" Approval](../topics/configuration.md#saving-an-always-allow-approval) |
| `dm.host.registration`, `dm.host.identify_too_broad`, `dm.host.ambiguous` | a `register` entry's host could not be used, or a document's host could not be chosen; each distinct warning once per run. See [Host Registration](../topics/host-registration.md#diagnostics) |
| `dm.link.malformed_structured_title` | a link title starts with `{` but is not a JSON5 object, so it is read as plain text |
| `dm.link.legacy_structured_title` | a link title uses the removed `key=value` syntax; [`md clean`](./clean.md#migrating-link-titles) migrates it |
| `dm.style.unknown_key` | `md render` found an unknown `style:` key |
| `dm.style.deprecated` | `md render` found a deprecated `style:` key or inline rule style |

`md compose` of a document a registered host identifies also reports one
`dm.host.foreign_document` record with `"severity": "info"`, naming the
host's own command (see
[`md compose` of a host's document](../topics/host-registration.md#md-compose-of-a-hosts-document)).

### Finding codes for checks that keep going

A check that reports every problem instead of stopping at the first, such as
Claudine's passive document check, uses three more codes from the library's
`darkmatter::findings` module. `md compose` emits two of them:

- `dm.compose.empty_body` as a `warning` whenever the composed body is empty,
  and as a `warning` when a broken reference stopped the run and a passive
  composition proves the body *would* be empty (see
  [the combined report](./compose.md#the-combined-report));
- `dm.check.not_checked` in that combined report, for a check the stop or an
  undecided value kept from running.

Both are in the codes [`--deny`](./policy.md) takes on `md compose`:
`--deny dm.compose.empty_body` fails a run whose body composes to nothing.
`dm.reference.missing_document` is reported only by a host, so `md` never
takes it.

| Code | Severity | Meaning |
|---|---|---|
| `dm.reference.missing_document` | `error` | a document-valued reference, such as a Claudine task's `prompt:`, names a file that does not exist; carries the [reference details](#reference-details) including `base`, `resolved`, `searched`, and `suggestions` |
| `dm.compose.empty_body` | `warning` in `md`; `error` for a Claudine provider prompt | a document composed (or would compose) to an empty body; `message` says why (no body, a whitespace-only body, every block left out by a false condition, or a body that rendered to nothing), `hint` gives the next step, and `source` is the first excluded block when blocks account for it |
| `dm.check.not_checked` | `info` | a check could not run, and why, as `"not checked: provider (no executable)"` or, in `md compose`, `"not checked: empty body (…)"` with the reason the body could not be judged; `related` names the finding that stopped it, when it has a location |

```json
{
  "code": "dm.check.not_checked",
  "severity": "info",
  "message": "not checked: provider (the prompt file could not be read)",
  "source": null,
  "related": [{ "message": "the prompt file does not exist",
                "source": { "file": "/work/renderers/_fleet.yaml", "line": 12, "column": 15, "inserted": false } }]
}
```

### Style input errors

`md render` (and `md FILE`) checks every [style it is given on the command
line](./render.md#styling-from-the-command-line), setters and `--style`
files, before it prints or opens anything, for every `--output`. A rejected
style fails the run with exit status 1, and a data output carries the
records in its one value with stderr empty. For a misspelled setter:

```text
$ md render doc.md style.magin=4 --output json
```

```json
{
  "file": "doc.md",
  "outcome": "failure",
  "document": null,
  "diagnostics": [
    {
      "code": "dm.schema.unknown_key",
      "severity": "error",
      "message": "`style.magin`: `magin` is not a valid property under `style`; did you mean `style.margin`? (from the setter `style.magin=4`)",
      "source": null,
      "expected_type": null,
      "actual_type": null,
      "span": null,
      "iteration_path": []
    }
  ],
  "summary": null,
  "lifecycle_output": [],
  "read_set": []
}
```

A schema problem's message starts with the property it is about,
`` `style.<path>`: ``, and other messages about one property name it too. A
problem with a value ends by naming where the value came from:
`(from the setter …)`, `(in the style file … at line L, column C)`, or the
document. A setter is in
no file, so its `source` is `null`; a style-file record's `source` is that
file, with the key's line and column when the format proves them, never the
Markdown document.

| Code | Severity | When |
|---|---|---|
| `dm.schema.unknown_key` | error | a setter names a key the document's schema does not declare (`style.magin=4`, `style.table.border.glow=1`, or a whole-object setter holding one); the message suggests a renamed key's new name, or else the nearest sibling key within two edits, as in ``did you mean `style.margin`?``; an unrelated word gets no suggestion, and a suggestion only ever names a key the same schema accepts, so under `$schema: { style: { accent: string } }` `style.acent=blue` suggests `style.accent` and `style.magin=4` suggests nothing |
| `dm.schema.type_mismatch`, `dm.schema.constraint` | error | a setter or style file gives a declared key a value its schema refuses (`style.margin=abc`, `max-width: abc` in a file), or a whole-style setter is not a mapping (`style='{ margin: '`, `style=4`, `style=null`, `style=[]`), with a message naming `style` |
| `dm.style.unknown_key` | warning | a style file holds a key the schema does not declare; the key is left out and the rest applies. The document's own `style:` reports its unknown keys the same way |
| `dm.style.deprecated` | warning | the document's `style:` uses a deprecated key or inline rule style |
| `dm.style.invalid_value` | error | a value the schema admits but rendering cannot use, such as a color (`style.page.bg-color=currentColor`) or a length with an unsupported unit |
| `dm.style.conflict` | error | one layer sets one field twice under different spellings (`style.ml=2 style.page.margin-left=3`), or sets both `width` and `max-width` on one component |
| `dm.style.invalid_root` | error | a style file is not a mapping (a file holding an array or a number), or a `KEY@FILE` offset is missing or not a mapping |
| `dm.style.empty_file` | error | a style file sets no value once unknown keys and nulls are removed (`{}`, or only unknown keys); an inline `style='{}'` is a valid no-op |
| `dm.style.invalid_setter` | error | a setter's key is not a property path (`style..x=1`) |
| `dm.data.malformed` | error | a style file is not valid in its format, located at the parser's line and column |
| `dm.input.read_failure` | error | a `--style` argument that names no usable file: missing (with its `failure:` class, such as `no-match`), a URL, `-`, an inline object, or an extension other than `.json`, `.json5`, `.yaml`, `.yml`, and `.toml` |

Two cases are easy to confuse:

- **An unknown member of a compound value** is an unknown key, whichever
  arm of the value it sits in: `table.border: { weight: thick, glow: 1 }`
  drops `glow` with a `dm.style.unknown_key` warning in a style file or the
  document, and is a `dm.schema.unknown_key` error in a setter. The rest of
  the value still applies.
- **Unknown-key warnings become errors under `--deny style`** (or
  `--deny dm.style.unknown_key`, or `--deny all`), in a style file and in the
  document alike; see [Policy Flags](./policy.md#diagnostics---deny). A setter
  is already an error.

A failure is reported with the warnings found before it, so a run whose
style file is empty after its unknown keys are dropped reports the
`dm.style.empty_file` error followed by each `dm.style.unknown_key`
warning.

### Failures inside `::map` and `::filter` bodies

A failure of any kind while a repeated body was being processed (a callback,
a `when=` gate, a `{{ }}` expression, a `::shell` or `::shell-block`
argument, a `::file` target or condition, a child document, or an allowance)
keeps its own `code` and `message`, and adds where it happened: `source` and
`span` locate the authored site in the file (not in the expanded text), and
`iteration_path` names the item whose copy ran it. The `message` ends with
`at <path>`. For a shell-block command failure, the site is the command's
authored line, including when an earlier command succeeded; for the block's
combined-output allowance, it is the block opener.

Given this `doc.md`, where only `ok.md` exists:

```md
---
$schema:
  data: string[](required)
data: [./ok.md, ./missing.md]
---
::map data
{{ frontmatter(i, 'title') }}
::end-map
```

the second item fails on line 7:

```json
{ "code": "dm.expression.evaluation_failure", "severity": "error",
  "message": "interpolation of `frontmatter(i, 'title')` failed: invalid file path: ./missing.md at data[1]",
  "source": { "file": "/work/doc.md", "line": 7, "column": 1, "inserted": false },
  "expected_type": null, "actual_type": null,
  "span": { "start": 85, "end": 114 },
  "iteration_path": [{ "collection": "data", "position": 1 }] }
```

Positions are the items' places in the original source, before any filter or
sort. A failure inside a child document that a repeated `::file` included
joins both paths, outer first (`data[1] → d[0]`), and keeps the child's own
`source`.

### Schema triggers skipped as invalid

A [schema trigger skipped because it failed to load](../topics/schemas/schema-triggers.md#invalid-discovered-triggers)
is a `dm.schema.invalid_trigger` warning. It belongs to the trigger, not to
the composed document. Its `message` names the trigger file (or
`embedded:{bundle}/{file name}`) and the reason, and, when the failure is
inside a payload or import file, that file too. The value lists each
trigger once, even when transcluded documents discover it again.

Its `source` points into the trigger file only where the failure has a
known position there, which is a trigger file that is not valid YAML:

```json
{ "code": "dm.schema.invalid_trigger", "severity": "warning",
  "message": "ignoring invalid schema trigger /repo/schemas/broken.yaml: not valid YAML at line 3, column 1: …",
  "source": { "file": "/repo/schemas/broken.yaml", "line": 3, "column": 1, "inserted": false },
  "expected_type": null, "actual_type": null }
```

Every other cause names the trigger file with a `null` line and column, since
no position is invented: an envelope with unsupported keys, or a payload or
import that fails to load (a position inside that file is never placed on the
trigger; the message names the file instead). An embedded trigger names no local
file, so its `source` is `null`:

```json
{ "code": "dm.schema.invalid_trigger", "severity": "warning",
  "message": "ignoring invalid schema trigger /repo/schemas/memory.yaml: invalid schema-trigger: …",
  "source": { "file": "/repo/schemas/memory.yaml", "line": null, "column": null, "inserted": false },
  "expected_type": null, "actual_type": null }
```

`md schema validate --output json`, which reports several files, puts a
trigger warning that files share in the `warnings` of the first file that
discovers it, once per invocation, and not in the later files' records.

## Data errors

[`load_data(file, as, options)`](../functions/load-data.md) reads a data file
and, when the optional contract `as` is given, checks it against `as`; the
optional [options](../topics/loading-data.md#options) choose the format, the
CSV delimiter, and how a CSV file names its columns. When the call fails, its
diagnostic tells a script which part failed: the options, the contract, the
data, or the file itself. This section lists
every case, what each record carries, and how many records one failure produces.
Every case is an error. None is a warning, so `--allow` and `--deny` do not
apply to them.

```mermaid
flowchart TD
    C["load_data(file, as, options)"] --> O{"are the option<br/>values usable?"}
    O -->|no| OE["dm.data.invalid_options"]
    O -->|yes| K{"if as is given:<br/>is it a container contract?"}
    K -->|no| KE["contract errors"]
    K -->|yes| F{"can the file be found,<br/>read, or fetched?"}
    F -->|no| FE["dm.expression.evaluation_failure<br/>with reference fields"]
    F -->|yes| A{"do the options apply<br/>to the format read?"}
    A -->|no| OE
    A -->|yes| P{"supported format,<br/>and does it parse?"}
    P -->|no| PE["dm.data.unsupported_format<br/>dm.data.malformed"]
    P -->|yes| M{"if as is given:<br/>does the data fit it?"}
    M -->|no| ME["dm.data.contract_mismatch,<br/>one record per violation"]
    M -->|yes| V["the value"]
```

| Code | What triggers it | `data_location` |
|---|---|---|
| `dm.data.not_a_container` | `as` does not describe a [container](../topics/schemas/definition.md#container-types): a scalar such as `"string"`, `"unknown"` or `"null"` alone, a union with a scalar arm, or a named import that resolves to a scalar | no |
| `dm.data.this_import_rejected` | `as` names a type of the calling document (`Os@this`, or a bare name such as `Os`). An inline contract has no types of its own, so import the type from a file (`Os@./types.yaml`). A misspelled type keyword reads as a bare name: `"strng[]"` fails here | no |
| `dm.data.row_shape_conflict` | the file is CSV or TSV and `as` cannot choose one row shape: one arm reads rows as objects and another as lists, or an element is not a row; or `header: false` is given and `as` describes object rows; or a `header` list is given and `as` describes list rows | no |
| `dm.data.unsupported_format` | no `format` option is given and the file's extension names none of the [supported formats](../topics/loading-data.md#formats) (`.txt`, `.md`, no extension), whether or not the file exists | no |
| `dm.data.invalid_options` | an [option](../topics/loading-data.md#options) value cannot be used (a `delimiter` that is not one ASCII character other than a double quote, CR, or LF), a TSV read is given a delimiter other than a tab, a `header` list is empty or holds an empty or repeated name, or `delimiter` or `header` is given for a format other than CSV and TSV. The message names the key | no |
| `dm.data.malformed` | the content does not parse under its format's rules: invalid syntax, trailing text, an empty JSON or JSON5 file, a number the format cannot hold exactly, several YAML documents, a YAML duplicate key, non-string key, or tag, a TOML duplicate key, a CSV or TSV quote error or ragged row, CSV or TSV header names that collide or convert to nothing as camelCase keys, a `header` list whose length is not the first record's width, or a local file that is not valid UTF-8 | yes |
| `dm.data.contract_mismatch` | the data parsed but does not fit `as` | yes, on each record but the overflow record |

A [list](../topics/loading-data.md#lists) that cannot be rendered fails with
a `dm.list.*` code (listed on
[List errors](../topics/loading-data.md#list-errors)). Its record's
`data_location` names the list file and the authored property's pointer
(`/list/1`, `/template/slug`), with a `line` and `column` when the pointer
names a value written in that file, and a row failure adds the note
`row N of the list`. Its `source` is the `load_data` call, as for any
expression failure (fields not about the list are left out here):

```json
{
  "code": "dm.list.invalid_row",
  "severity": "error",
  "source": { "file": "doc.md", "line": 1, "column": 1 },
  "data_location": { "file": "rows.yaml", "pointer": "/list/1", "line": 4, "column": 7 },
  "notes": ["row 2 of the list"]
}
```

A `dm.data.contract_mismatch` on a rendered list points at what produced
each value: the row field as written, the template key, or the row of a
generated field. The read set lists the list file and every file its
templates and declarations read, on success and on failure. How a list
renders and fails is on [List Documents](../topics/list-documents.md).

### Contract errors

A contract problem is reported in one of two places, depending on whether `as` is
written in the call or computed:

- **A literal `as`** is judged by the call check before anything runs, so no file
  is read and no `::shell` command runs. The record is located at the `as`
  argument, and `expected_type` and `actual_type` name the parameter and the
  argument, as for any [rejected call](#which-diagnostics-in-which-order).
- **A computed `as`**, such as a frontmatter value, is judged when the call runs.
  The record is located at the expression, with `null` types.

`dm.data.row_shape_conflict` needs the format as well, so it is found before
anything runs only when the format is provable: a literal `format` option, or
a literal `file` and no computed value that could set `format`.
`dm.data.unsupported_format` is always found when the call runs.

```json
{ "code": "dm.data.not_a_container",
  "message": "load_data(): the contract `string` does not describe a container (an array, tuple, object, or dictionary)",
  "source": { "file": "/work/doc.md", "line": 1, "column": 27, "inserted": false },
  "expected_type": "type-definition(container)", "actual_type": "literal \"string\"" }
```

Two contract problems keep a general code:

- `as` text that is not type syntax at all, such as `"[string,"` or
  `"string[("`, is `dm.expression.incompatible_call` at the `as` argument when it
  is a literal, and `dm.expression.evaluation_failure` when it is computed.
- A contract whose named type cannot be resolved (the import file exists but
  does not export the name, or is not a schema document) is
  `dm.expression.evaluation_failure`, located at the expression, with no
  `data_location` and no reference fields. A missing import file is a
  [file error](#file-errors) that names the import.

```json
{ "code": "dm.expression.evaluation_failure",
  "message": "interpolation of `load_data(\"os.yaml\", \"Nope@./types.yaml\")` failed: load_data(): the contract `Nope@./types.yaml` is invalid: as: unknown named type `Nope` in `/work/types.yaml`",
  "source": { "file": "/work/doc.md", "line": 1, "column": 3, "inserted": false } }
```

### Option errors

An options problem is found before the data file is read, so its record never
has a `data_location`. Like a contract problem, where it is reported depends
on whether the options are written in the call:

- **Literal options** are judged by the call check before anything runs. The
  record is located at the options argument, and `expected_type` and
  `actual_type` name the parameter and the argument.
- **Computed options**, such as `load_data(f, t, opts)` with `opts` from
  frontmatter, are judged when the call runs. The record is located at the
  call expression, with `null` types.

Literal options are judged even when `as` is computed, because whether an
option applies to a format never depends on the contract:
`load_data("rows.json", t, {header: true})` is refused before anything runs,
whatever `t` holds. Only the CSV and TSV row rules wait for a contract the
call check can read. When the call check refuses a literal `as` itself, that
contract error is the one reported, ahead of any option error.

A key that is not an option, a value of the wrong type, or a format name that
is not in the list is not `dm.data.invalid_options`: the argument does not fit
the parameter at all, so it is `dm.expression.incompatible_call` at the
options argument.

Given `rows.csv` and this document, `doc.md`:

```md
{{ load_data("rows.csv", "tuple([string, number])[]", {delimiter: ",,"}) }}
```

`md compose doc.md --output json` exits with status 1, writes nothing to
stderr, and prints:

```json
{
  "file": "doc.md",
  "outcome": "failure",
  "document": null,
  "diagnostics": [
    {
      "code": "dm.data.invalid_options",
      "severity": "error",
      "message": "load_data(): option `delimiter` is invalid: must be one ASCII character other than a double quote, CR, or LF (write a tab as \"\\t\")",
      "source": { "file": "/work/doc.md", "line": 1, "column": 55, "inserted": false },
      "expected_type": "{format: enum(yaml,yml,json,jsonl,ndjson,csv,tsv,toml,json5),delimiter: string,header: boolean | string[]} | null",
      "actual_type": "literal {\"delimiter\":\",,\"}",
      "span": null,
      "iteration_path": []
    }
  ],
  "summary": null,
  "lifecycle_output": [],
  "read_set": []
}
```

Field by field:

- `code` and `severity`: an error, which `--allow` cannot recover.
- `message`: names the key (`delimiter`) and what a valid value is.
- `source`: line 1, column 55, the `{` that opens the options argument.
- `expected_type` and `actual_type`: the declared options parameter and the
  literal that was passed.
- no `data_location`: no data file was read.
- `read_set` is empty: the call check rejected the document before any
  expression ran, so `rows.csv` was never resolved.

Given the same `rows.csv` (`web,8080` and `db,5432`, no header row), a
headerless read succeeds:

```md
Ports: {{ load_data("rows.csv", "tuple([string, number])[]", {header: false}) }}
```

```text
Ports: [["web",8080],["db",5432]]
```

### Malformed data and contract mismatches

A malformed file is one record. Its `data_location` points into the file where
the parser proves a position; see [Data location](#data-location).

```json
{ "code": "dm.data.malformed",
  "message": "interpolation of `load_data(\"bad.json\", \"unknown[]\")` failed: load_data(): `/work/bad.json` is not valid JSON: EOF while parsing a list",
  "source": { "file": "/work/doc.md", "line": 1, "column": 3, "inserted": false },
  "expected_type": null, "actual_type": null,
  "data_location": { "file": "/work/bad.json", "line": 1, "column": 7 } }
```

A contract mismatch is one failure, but it is reported as one record per
violating value, so a script can show every bad row at once. Each record has:

- `message`: ``load_data(): `<file>` does not match `<as>`:`` followed by what
  is wrong with that value, including the value found (`"macOS"`). The value
  appears only in the message, never in a field.
- `expected_type`: the type the value should have had (`number`), the whole `as`
  as written for a record at the data's root (pointer `""`), or `absent` for a
  key or tuple element the contract does not allow.
- `actual_type`: the kind of value found (`string`, `number`, `boolean`, `null`,
  `array`, `object`), or `missing` for a required value that is not there.
- `source`, `span`, and `iteration_path`: the call, the same on every record.

Given `os.yaml` holding `- macOS` and `- Linux`, the call
`{{ load_data("os.yaml", "number[]") }}` reports:

```json
[
  { "code": "dm.data.contract_mismatch",
    "message": "load_data(): `/work/os.yaml` does not match `number[]`: [0]: expected number; received text \"macOS\"; conversion failed: not a number",
    "source": { "file": "/work/doc.md", "line": 1, "column": 12, "inserted": false },
    "expected_type": "number", "actual_type": "string",
    "data_location": { "file": "/work/os.yaml", "pointer": "/0", "line": 1, "column": 3 } },
  { "code": "dm.data.contract_mismatch",
    "message": "load_data(): `/work/os.yaml` does not match `number[]`: [1]: expected number; received text \"Linux\"; conversion failed: not a number",
    "source": { "file": "/work/doc.md", "line": 1, "column": 12, "inserted": false },
    "expected_type": "number", "actual_type": "string",
    "data_location": { "file": "/work/os.yaml", "pointer": "/1", "line": 2, "column": 3 } }
]
```

Records are in **file order**: array items by index, object keys in the order
the file writes them, and a missing member after the members that are present.
At most **20** violations are listed. When there are more, one further record
with the same code counts the rest. It is located at the call, has no
`data_location`, and has `null` types. A CSV file with 25 bad rows reports rows
0 to 19, then:

```json
{ "code": "dm.data.contract_mismatch",
  "message": "load_data(): `/work/rows.csv` does not match `{port: number}[]`: 5 more violations are not listed",
  "source": { "file": "/work/doc.md", "line": 1, "column": 8, "inserted": false },
  "expected_type": null, "actual_type": null }
```

When two arms of a union are containers of the same kind
(`{a: string}[] | {b: number}[]`), nothing in the data says which arm was meant,
so data that fits neither is one record at pointer `""` rather than one per row.
Its message carries each arm's failure, cut to a few lines.

### Destination schema failures

A `load_data` call without `as` returns the data unchecked. When its result
is stored in a frontmatter property that the schema declares, frontmatter
validation judges it, and a value that does not fit is an ordinary schema
problem, with a `dm.schema.*` code such as `dm.schema.type_mismatch`, never a
`dm.data.*` code. That keeps a destination failure apart from a contract the
call itself was given.

When the property's whole value is one `{{ … }}` expression, the record is
placed at that expression: `source.line` and `source.column` are the `{{`, and
`span` is its authored range. When the expression is the `load_data` call
itself, the call in parentheses, or a conditional whose selected arm is the
call, the record also carries `data_location`. A value built from the data
(by a callback, an object spread, `try`, `||`, or an index) has the expression
location alone, as does a value a schema default supplied.

Given `data.yaml`, whose line 4 is `  age: "old"`:

```yaml
- name: Ada
  age: 36
- name: Grace
  age: "old"
```

and `doc.md`:

```md
---
$schema:
    direct: "{ name: string(required), age: number }[]"
direct: "{{ load_data('data.yaml') }}"
---
Body
```

`md compose doc.md --output json` exits with status 1 and reports one record
(abridged):

```json
{ "code": "dm.schema.type_mismatch",
  "severity": "error",
  "source": { "file": "/work/doc.md", "line": 4, "column": 10 },
  "data_location": { "file": "/work/data.yaml", "pointer": "/1/age", "line": 4, "column": 8 } }
```

- `source` is the `{{` of the `direct` expression, line 4, column 10, not the
  `direct:` key.
- `data_location.pointer` is the value's place in the loaded data (`/1/age`),
  without the property name; the problem's path in the frontmatter is
  `/direct/1/age`.
- `data_location` follows the same rules as for a data error (see
  [Which value a record points at](#which-value-a-record-points-at)); a
  wrapped scalar's element is the file's root, pointer `""`, and a CSV cell is
  found through its camelCase or explicit key.

The human-readable report shows the same two places: the problem's ` at 4:10`
and a line `data: /work/data.yaml:4:8 (/1/age)`. See
[Typing data with the destination schema](../topics/loading-data.md#typing-data-with-the-destination-schema).

### File errors

A data file that cannot be found or read is not a `dm.data.*` problem. It keeps
the code every read-side function uses, `dm.expression.evaluation_failure`, and
its `message` and terminal output are those of any expression failure.
Most such records also carry the [reference details](#reference-details), so a
script can tell what went wrong without parsing the message:

| Failure | `reason` | `construct` | `reference` | `failure` |
|---|---|---|---|---|
| the local file does not exist | `file not found` | `load_data()` | the `file` argument as written | `no-match` |
| an import named in `as` does not exist | `file not found` | `load_data()` | the import, such as `./missing-types.yaml` | `no-match` |
| the local file exists but cannot be read | omitted | `load_data()` | the `file` argument as written | [`io`](../errors/file-reference-failures.md) |
| the URL's host is not allowed | `remote check disabled` | `load_data()` | the URL as written | `unsupported-remote` |
| the host is allowed, but the request fails (no connection, an HTTP error status) or the response is not UTF-8 text | `unreachable` | `load_data()` | the URL as written | `io` |

```json
{ "code": "dm.expression.evaluation_failure",
  "message": "interpolation of `load_data(\"gone.json\", \"unknown[]\")` failed: invalid file path: gone.json",
  "source": { "file": "/work/doc.md", "line": 1, "column": 3, "inserted": false },
  "reason": "file not found", "construct": "load_data()",
  "reference": "gone.json", "failure": "no-match" }
```

A fetch from an allowed host that fails keeps the remote runtime's wording in
`message`, such as `HTTP error status 500 from <url>` or `invalid UTF-8 in
response body: …`. Its `failure` is `io`, never `unsupported-remote`, because
the host was allowed and contacted:

```json
{ "code": "dm.expression.evaluation_failure",
  "message": "interpolation of `load_data(\"https://data.example.com/hosts.json\", \"object\")` failed: load_data(): HTTP error status 500 from https://data.example.com/hosts.json",
  "source": { "file": "/work/doc.md", "line": 1, "column": 3, "inserted": false },
  "reason": "unreachable", "construct": "load_data()",
  "reference": "https://data.example.com/hosts.json", "failure": "io" }
```

No file error has a `data_location`. The other read-side functions (`frontmatter`, `markdown_title`,
`markdown_body_empty`, `validate_schema`, `file_exists`) report their file
failures the same way, each naming itself in `construct`.

`validate_schema` reads more than its argument: the `$schema` file its
subject document names, and every file that schema imports a named type
from. When one of those is missing or unreadable, the record carries the
same fields with `construct` `validate_schema()` and `reference` the schema
reference as written (`./missing-types.yaml` for
`name: Name@./missing-types.yaml`): `file not found`/`no-match` for a file
that does not exist, `io` with no `reason` for one that cannot be read. A
schema file that reads but is not a valid schema (a grammar error, an
unknown named type) is not a file failure and has no reference fields. A
remote `$schema` is never fetched, so it has none either. The `message` is
the same in every case, for example:

```json
{ "code": "dm.expression.evaluation_failure",
  "message": "interpolation of `validate_schema(\"subject.md\")` failed: validate_schema(): validate_schema() error for \"subject.md\": could not resolve $schema reference `./missing-types.yaml`",
  "source": { "file": "/work/doc.md", "line": 1, "column": 3, "inserted": false },
  "reason": "file not found", "construct": "validate_schema()",
  "reference": "./missing-types.yaml", "failure": "no-match" }
```

A data failure stops the command; it can stop it in the reference check, before
composition starts. See [Data failures](../errors/composition-problems.md#data-failures).
`md graph` and `md validate refs` report the same records when the documents they
prepare call `load_data`.

## Data location

`data_location` says where in a loaded data file a problem is, so an editor or a
script can open the data at the right line. `source` still points at the
`load_data` call, or the expression that holds it, in the Markdown document.
It is present only on `dm.data.malformed` and `dm.data.contract_mismatch`
records (other than the overflow record) and on the
[destination schema failures](#destination-schema-failures) of a directly
loaded value, and absent on every other diagnostic.

| `data_location` field | Value |
|---|---|
| `file` | the data file as a portable absolute path, always with `/` separators, or the URL it was fetched from; the same spelling as its [`read_set`](#read-set) entry |
| `pointer` | the [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901) (RFC 6901) of the offending value, such as `/servers/1/port`; `""` is the whole document, and `/` and `~` in a key are written `~1` and `~0` |
| `line` | the one-based line of that value |
| `column` | the one-based column of that value, counting characters, not bytes |
| `byte_offset` | for a local file that is not valid UTF-8, the zero-based offset of the first invalid byte, counted in the file's original bytes |

A field that is not known is **omitted**, never `null` and never a guess. The
object has `file` and whichever of the others were proven:

```json
"data_location": { "file": "/work/ports.json", "pointer": "/1", "line": 1, "column": 5 }
"data_location": { "file": "/work/bad.json", "line": 2, "column": 1 }
"data_location": { "file": "/work/data.json", "byte_offset": 1 }
"data_location": { "file": "/work/p.yaml", "pointer": "/items/0" }
```

`source.file` and `data_location.file` both use `/` separators on every OS
(`C:/work/ports.json` on Windows). `data_location.file` is also spelled exactly
as its `read_set` entry, so a script that compares a data file with its
`read_set` entry can compare the strings directly; `source.file` is the path
the problem's file resolved to, which need not be canonical.

### Which value a record points at

- **A contract mismatch always has a pointer.** It names the offending value.
- **A missing value keeps its own pointer.** A required member `port` that is
  absent from the first row is `/0/port`, but its `line` and `column` are those
  of the nearest value that exists, the row `/0`.
- **An unexpected key or tuple element** is located at its value, not at its key.
  In `[{"a": "x", "z": 1}]` against `{a: string}[]`, `/0/z` is at the `1`.
- **A CSV or TSV cell** is located at its raw start, including an opening quote;
  a problem with a whole row is located at the start of its record.
- **A malformed document has no pointer** unless the parser proves which value
  failed, because there is no value tree to point into. Its `line` and `column`
  are the parser's.
- **A local file that is not valid UTF-8** reports `file` and `byte_offset`
  only. A line means nothing in text that cannot be decoded.

### How lines and columns are counted

Positions use the same convention as `source`, so both open the same way in an
editor:

- Lines and columns are one-based, and a column counts characters: an `é` before
  the value moves the column by one, not two.
- LF and CRLF end a line. A lone CR, not followed by LF, does not, so a CRLF file
  reports the same positions as its LF copy.
- One leading UTF-8 byte-order mark is removed before counting, so it never
  shifts a column. `byte_offset` is the exception: it counts the file's
  original bytes, the mark included.
- Data fetched from a URL gets lines and columns too, counted in the fetched
  text.

### YAML anchors, aliases, and merge keys

YAML lets you name a value with an **anchor** (`&name`) and reuse it later with
an **alias** (`*name`). The alias is not a copy written in the file: the parser
expands it into the anchored value. A value reached through an alias therefore
has no text of its own, so its record is located at the alias token that
brought it in. Its pointer still names the expanded value.

With a contract that requires numeric `port` values:

```yaml
base: &b {port: x}
one: *b
two: *b
```

| Pointer | Line | Column | Located at |
| ------- | ---- | ------ | ---------- |
| `/base/port` | 1 | 17 | the `x` inside the anchored mapping |
| `/one/port` | 2 | 6 | the alias `*b` on line 2 |
| `/two/port` | 3 | 6 | the alias `*b` on line 3 |

Each use is its own record, in file order. Several failing values under one
alias share its position but keep their own pointers, and a missing member
under an alias is located at the alias too. An alias does not affect any
other value in the file. Below, `/servers/1/port` is still line 4, column 12,
the `x`:

```yaml
base: &b {port: 1}
servers:
  - *b
  - {port: x}
```

A flow collection written across several lines is located like any other
value, inside it and after it:

```yaml
items: [
  {port: 1},
  {port: x}
]
```

`/items/1/port` is line 3, column 10.

**Merge keys are not applied.** Some YAML tools read `<<: *b` as "inherit the
members of `b`". `load_data` does not: `<<` is an ordinary key whose value is
the expanded alias, so `server: {<<: *b, port: 2}` has the members `<<` and
`port`, and nothing is inherited. A failure inside it, such as
`/server/<</port`, is located at the `*b` after `<<`. A contract that does not
allow a `<<` member reports it as an unexpected property and adds one
sentence (the message is one line, wrapped here):

```text
load_data(): `/work/h.yaml` does not match
`{ base: { port: number }, server: { port: number } }`: server["<<"]: expected { port?: null | number, no other keys }; received
object {"port":1}; unexpected property. YAML merge keys are not applied, so
`<<` is read as an ordinary key.
```

The sentence is added only for a YAML file and only for a key that is exactly
`<<`, written plain or quoted.

### YAML positions that cannot be proven

Most YAML problems have a line and column. A few have less, because the parser
or the position map cannot prove one:

- **Pointer only.** When a file's layout is one the position map cannot match
  to the parsed value, contract-mismatch records in that file have `file` and
  `pointer` but no `line` or `column`. An anchor on a key (`&k a: 1`) is an
  example: `b: x` on the next line is reported as `/b` with no position. A
  guessed position is never reported in its place. A parser error in such a
  file keeps the parser's line and column.
- **A duplicate key** is located at its second spelling: `a: 1` then `a: 2`
  at the top of a file is line 2, column 1, with no pointer.

These are always located, because they are problems in the YAML itself, not
contract mismatches:

- **A second YAML document** is located at the `---` that starts it
  (`a: ok`, `---`, `a: next` is line 2, column 1), or at its first value when
  no `---` introduces it (after a `...` end marker).
- **A non-string key** is located at the key: `42: text` at the top of a file
  is line 1, column 1, with no pointer.
- **A tag** (`b: !tag text`) is located at the tag (line 1, column 4), with
  the pointer of the tagged value (`/b`).

## Other commands

Each command has its own shape. Three rules cover how a command reports its
outcome, depending on whether its shape was published before `outcome` existed:

- **A command whose result always has an outcome** includes `outcome` and
  `diagnostics` on every run. That is `md set`, `md hash`, `md edit`,
  `md code-block`, `md schema triggers`, and `md schema about`. On failure its
  result fields are `null` or empty.
- **A command with an existing object** adds `outcome` and `diagnostics` only when
  the run failed or has a run-level warning, so a clean success reads as it always
  has. That is `md toc`, `md delta`, `md rm`, `md graph`, `md validate refs`, and
  `md schema validate`. When a failure leaves no result at all, such as a missing
  input, the value is `{ "outcome": "failure", "diagnostics": [...], "value": null }`.
- **A command whose value is the user's own data** never adds fields to it, because
  a frontmatter property called `outcome` would be overwritten. That is `md get` and
  a single or merged `md schema detect`. A clean success is the bare value, and a
  run with something to say wraps it:
  `{ "outcome": "...", "diagnostics": [...], "value": ... }`.

| Command | Schema | Value |
|---|---|---|
| [`md clean`](./clean.md#version-1-json-envelope) | [`clean.yaml`](../../cli/schemas/output/clean.yaml) | the version-1 object: `version`, `source`, `frontmatter`, `diagnostics`, `applied`, `changed`, `warnings`; see below for its run-level records |
| [`md init`](./init.md) | [`init.yaml`](../../cli/schemas/output/init.yaml) | `{ "files", "notices", "outcome", "diagnostics" }`: one `{ path, scope, action }` row per configuration file (`action` is `created`, `updated`, or `unchanged`); a failure before any write has empty lists |
| [`md list-themes`](./list-themes.md) | [`list-themes.yaml`](../../cli/schemas/output/list-themes.yaml) | a bare array of `{ name, description }`, one per theme in canonical order; a run with a diagnostic is `{ "outcome", "diagnostics", "value" }`, as for `md get` |
| [`md toc`](./toc.md) | [`toc.yaml`](../../cli/schemas/output/toc.yaml) | `title`, the hashes, `preamble`, `structure` (the heading tree), `code_blocks`, `internal_links`, `slug_index` |
| [`md delta`](./delta.md) | [`delta.yaml`](../../cli/schemas/output/delta.yaml) | `classification`, `statistics`, the frontmatter and preamble flags, `added`, `removed`, `modified`, `moved`, `code_block_changes`, `broken_links` |
| [`md get`](./get.md) | [`get.yaml`](../../cli/schemas/output/get.yaml) | one path's value, or a flat object keyed by the [paths](./index.md#property-paths) as written; a missing path is `""` |
| [`md set`](./set.md) | [`set.yaml`](../../cli/schemas/output/set.yaml) | `file`, `property` (the path as written), `value`, `document`, `saved`, plus outcome |
| [`md rm`](./rm.md) | [`rm.yaml`](../../cli/schemas/output/rm.yaml) | `removed` (the paths as written), `remaining` (surviving top-level keys), `filename` |
| [`md edit`](./edit.md) | [`edit.yaml`](../../cli/schemas/output/edit.yaml) | `file`, `editor`, `created`, plus outcome |
| [`md hash`](./hash.md) | [`hash.yaml`](../../cli/schemas/output/hash.yaml) | `mode`, `file`, `kind`, `computed`, `stored`, `comparison`, `saved`, plus outcome |
| [`md graph`](./graph.md) | [`graph.yaml`](../../cli/schemas/output/graph.yaml) | `file`, `source`, `references`, `transclusions`, and with `--validate`, `validation` |
| [`md code-block`](./code-block.md) | [`code-block.yaml`](../../cli/schemas/output/code-block.yaml) | `file`, `code`, `language`, `title`, `line_numbering`, `highlight`, plus outcome |
| [`md validate refs`](./validate.md) | [`validate-refs.yaml`](../../cli/schemas/output/validate-refs.yaml) | `valid`, `references_scanned`, `references_valid`, `issues`, `warnings`, and with `--show-all`, `references`; with `--graph`, `{ "graph": { "format", "source" } }` alone |
| [`md schema validate`](./schema.md#md-schema-validate) | [`schema-validate.yaml`](../../cli/schemas/output/schema-validate.yaml) | `{ "files": [...] }`, one record per file argument |
| [`md schema detect`](./schema.md#md-schema-detect) | [`schema-detect.yaml`](../../cli/schemas/output/schema-detect.yaml) | the inferred schema; for several files without `--merge`, `{ "files": [{ "file", "schema" }] }` |
| [`md schema triggers`](./schema.md#md-schema-triggers) | [`schema-triggers.yaml`](../../cli/schemas/output/schema-triggers.yaml) | `file`, `roots`, `shadowed`, `skipped`, `triggers`, `registered`, plus outcome |
| [`md schema about`](./schema.md#md-schema-about) | [`schema-about.yaml`](../../cli/schemas/output/schema-about.yaml) | `sections`, the whole catalog at any verbosity, plus outcome |

A malformed [property path](./index.md#property-paths) given to `md get`, `md set`, or `md rm` is a usage error: exit status 2, nothing read, and no value printed. A path that is well formed but cannot be edited, or a value the schema refuses, is a failure with exit status 1 and a diagnostic.

Three of these have details a script should know:

**`md clean`** already had a `diagnostics` array, whose rows are positions in the
document. It keeps that array, and its run-level records (a fractional `--width`)
are in `run_diagnostics` instead. On a failure the object gains `outcome` and
`run_diagnostics`; on a missing input it is the `value: null` form above.

```json
{ "version": 1, "source": { "kind": "file", "path": "/work/doc.md" }, "frontmatter": { "present": false },
  "diagnostics": [], "applied": [], "changed": false, "warnings": [],
  "outcome": "success",
  "run_diagnostics": [{ "code": "dm.output.fractional_width", "severity": "warning", "…": "…" }] }
```

**`md schema validate`** is one object, so that it has a YAML and a TOML form. A
failing run has `outcome: "failure"` and an empty run-level `diagnostics`: each
problem stays in its file's record. Only a problem with the invocation itself (a
baseline that cannot be loaded, `dm.schema.baseline`) is a run diagnostic, and then
`files` is `[]`.

```json
{ "files": [
    { "file": "doc.md", "valid": false, "schema": null, "layers": { "…": "…" },
      "problems": [{ "kind": "missing", "property": "count", "path": "",
                     "line": 2, "column": 1, "message": "\"count\" is a required property" }] }
  ],
  "outcome": "failure",
  "diagnostics": [] }
```

A record that could not be validated names why in `error`: `file_reference`,
`frontmatter_parse`, `yaml_parse`, or `schema`. See
[JSON Output](../topics/schemas/definition.md#json-output) for the record's fields
and its YAML-document values.

**`md get`** and a single or merged **`md schema detect`** read as the bare value
until a run has something to say:

```text
$ md get doc.md title
"Notes"

$ md get doc.md title --width 72.9
{
  "outcome": "success",
  "diagnostics": [{ "code": "dm.output.fractional_width", "…": "…" }],
  "value": "Notes"
}
```

## TOML

TOML has no `null` and needs a table at the root, so a TOML output differs from the
other three formats in three ways:

- A field whose value is `null` is omitted.
- A `null` inside an array cannot be omitted without changing the array, so the run
  fails with status 1 and a `dm.output.serialization_failed` diagnostic naming the
  path to the value.
- A value that is not an object is wrapped as `value = ...`.

```text
$ md get doc.md title --output toml
value = "Notes"

$ md get doc.md tags --output toml        # tags: [1, null]
outcome = "failure"

[[diagnostics]]
code = "dm.output.serialization_failed"
iteration_path = []
message = "could not write toml output at `/value/1`: TOML cannot represent a null inside an array"
severity = "error"
```

A property whose whole value is `null` therefore prints nothing in TOML. TOML
integers are signed 64-bit, so a larger number is written as its decimal text;
[`md toc`](./toc.md#output)'s unsigned hashes are the case you will meet.

## How the shapes are enforced

Each command's shape is a [SimplifiedSchema](../../../simplified-schema/README.md)
file under `darkmatter/cli/schemas/output/`, and the tests keep the code and the
files together:

- Conformance tests run the real `md` with `--output json` and validate stdout
  strictly against the command's file, covering success, failure, and warnings.
  They live in `cli/tests/l1/output_commands.rs` and, for the envelope,
  `cli/tests/l1/output_envelope.rs`.
- `COMMAND_LEAVES` in `cli/src/args/output.rs` records every runnable command with
  its default and schema file. A guard test in `output_commands.rs` holds that table
  to the command-line definitions and the schema directory, and fails when a command
  has no row, no schema file, or no conformance test.
- A format-parity test checks that `json5`, `yaml`, and `toml` carry the same data
  as `json`.

When you add a command or change a shape, change the file and the code together; the
tests fail otherwise.

## Privacy

A diagnostic never contains an evaluated argument value, an environment
value, or a file's contents, and producing the value evaluates, renders, and
reads nothing again. Messages can still quote authored source text, as the
terminal output does.

## Effects are not rolled back

The value waits for the outcome, so no partial document is printed and
nothing is published before blocking checks pass. It is not a transaction:
a lifecycle effect or cache write that already happened stays done when the
run later fails.

## Removed spellings

| Removed | Use instead |
|---|---|
| `md compose --output report-json` | `md compose --output json` |
| `md schema validate --format json` | `md schema validate --output json` |
| `--json` on any command | `--output json` |
