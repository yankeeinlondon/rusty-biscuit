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
      "code": "link/missing-file",
      "type": "link",
      "subtype": "missing-file",
      "severity": "error",
      "title": "Missing File for Link: hyperlink",
      "message": "file not found\n\nCorrect the link target or the heading it names.",
      "at": "2026-11-30T09:34:00Z",
      "origin": "author",
      "disposition": "correctable",
      "location": {
        "file": "/work/notes.md",
        "line": 3,
        "column": 5,
        "section": "notes"
      },
      "trail": [],
      "related": [],
      "detail": {
        "reason": "file not found",
        "property": "hyperlink",
        "reference": "./missing.md",
        "failure": "no-match"
      }
    }
  ],
  "summary": {
    "references": 2,
    "documents": 1,
    "ok": 1,
    "broken": 1
  },
  "lifecycle_output": [],
  "read_set": []
}
```

`json`, `json5`, `yaml`, and `toml` all carry the same value; the examples here
use JSON. How to choose an output, and how the families differ, is on
[Output and Width](./output-and-width.md).

Later diagnostic examples are excerpts; presentation fields may be omitted.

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
to stdout adds. Its frontmatter shows each `file` value with the spelling the run
used (`spec: sub/mod.md`), with the same limits as a printed copy; see
[Output Behavior](./compose.md#output-behavior).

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

Each classified problem occupies its existing diagnostic slot as a finished
user event. JSON, JSON5, YAML and TOML serialize the same event and retain the
command's envelope. Routine records such as `dm.check.not_checked` retain
their existing shape. A command still writes one data value on stdout and
nothing on stderr after argument parsing.

| Field | Value |
| --- | --- |
| `code` | exact slash-separated raisable classification, such as `link/missing-file` |
| `type`, `subtype`, `kind` | derived segments; `kind` is omitted on a two-segment code |
| `severity` | `error`, `warn`, `info` or `debug`, independent of the command verdict |
| `app` | the reporting tool: `md`, `claudine` or `dmls` |
| `title`, `message` | prepared single-line title and Markdown explanation, without any source excerpt |
| `at`, `retry_at` | UTC observation time and optional advised retry bound |
| `origin`, `disposition` | who can address the problem and how it can resolve |
| `location` | proven file, with optional one-based line, column and section |
| `trail` | always a list, outermost run context first |
| `related` | always a list; each item has file, optional coordinates and a `note` |
| `cause` | optional immediate classified event, with no nested cause |
| `detail` | always an object, validated against the chosen template's closed schema |

Unknown optional fields are omitted rather than emitted as null. A value
supplied by a caller without an authored position does not borrow the line
of the document's displaced value. Display-only byte spans and excerpts are
not public event fields. A warning denied by policy remains `warn` even if
`outcome` is `failure`.

### Trail

Trail frames use `frame` as their discriminator. An `included` frame carries
an optional file and line. An `iteration` frame carries `collection` and its
original zero-based numeric index or mapping key as `label`. Host frames use
`frame: task`, `group` or `sequence`, with `label`, `property` and optional
file coordinates. There is one ordered trail, including on reference commands.

```json
{
  "trail": [
    { "frame": "task", "label": "metadata", "property": "sequence[1].prompt" },
    { "frame": "iteration", "collection": "teams", "label": 2 }
  ],
  "related": [{ "file": "/work/other.md", "line": 3, "note": "first declaration" }]
}
```

### Reference details

Classification-specific facts live in `detail`: for example `reference`,
`property`, `expected_type`, `actual_type`, `data_location`, `schema_default`
and `grants_needed`. No code declares a nested `reference_details` object, a
`hint`, or `notes`. A reference problem carries the reference as written in
`detail.reference` and its failure class in `detail.failure`. The `link/*`,
`transclude/*`, and `image/*` codes add the checked candidates and spelling
suggestions as `detail.base`, `detail.resolved`, `detail.searched`, and
`detail.suggestions`; other codes that keep the resolver's probe list its
candidates in `detail.resolution`. Every code that distinguishes cases has a
snake_case token in `detail.reason` (`no_match`, `unknown_key`,
`yaml_syntax`). Optional detail fields are absent when unknown;
an explicitly supplied null is valid only where the declaration permits it.
The chosen template is the authority for which fields are available.

### Migrate an existing reader

Replace dotted selectors with the complete exact replacement set in
`user_events::migration::CROSSWALK`. `dm.expression.undeclared_property` and
its member counterpart each expand to both `interpolate/undefined-untyped`
and `condition/undefined-untyped`. Repeat `--deny` for both codes. Named
recoveries such as `missing-hyperlinks` keep their spelling and policy role.

Read `location` instead of `source`, and classification-specific facts from
`detail` instead of flattened fields. Replace `warning` with `warn`. Replace
`iteration_path` and `included_via` with the ordered `trail`. In handlers,
read `err.message`, `err.location`, `err.disposition` and `err.retry_at`;
there are no old category, variant or boolean convenience aliases.
See [user events](../errors/user-events.md) for exact and family conditions,
cause handling, templates and editor support.

## Which diagnostics, in which order

- **Warnings** come in the order the run found them: passive checks first,
  then what composition reports while it runs. The passive checks report a
  lifecycle stack's calls (event by event, each surface in authored order),
  then the document's calls by authored position: frontmatter first, then
  the body top to bottom, with `{{ … }}` expressions and `::block`/`::file`
  conditions interleaved where they are written. A call warning inside a
  guarded inclusion target is not a passive one: it is reported when
  composition reaches that target, just before the target is read
  ([Calls in a guarded inclusion target](../inline/call-check.md#calls-in-a-guarded-inclusion-target)).
  Transcluded documents report in the order their directives appear.
- **A failure** comes after the warnings reported before it. Earlier warnings
  are kept: a category 3 call reported before a failing `{{ 1 / 0 }}` is in
  the failure value too. A rejected call keeps the passive warnings found
  before it in that order, including an earlier call in its own expression.
  A finding after the rejected call is not reported, since the check stops
  there. A static `::map`/`::filter` defect (an invalid source, a pattern, a
  sort key, a protected parameter name) is rejected the same way: a recovered
  untyped source written before it keeps its `collection/untyped-source` warning in the value. A failure in a transcluded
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

  reports `expression/arguments/invalid-value` at `parent.md` lines 1 and 5,
  then at `child.md` line 1. The `expression/arguments/invalid-type` error
  at `child.md` line 3 appears last.

- **A policy stop** (`--deny`) lists each warning once, with its own severity:
  a warning denied by exact code still has severity `warn`. Render can also
  grade a style finding as `error` during grouped style preparation.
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

  The report contains these fields:

  ```json
  {
    "code": "expression/arguments/invalid-type",
    "type": "expression",
    "subtype": "arguments",
    "kind": "invalid-type",
    "severity": "error",
    "location": { "file": "/work/doc.md", "line": 3, "column": 21 },
    "trail": [],
    "related": [],
    "detail": {
      "name": "min",
      "property": "a",
      "position": 0,
      "expected_type": "number",
      "actual_type": "literal true",
      "value": true
    }
  }
  ```

## Codes

Call findings share classifications such as `expression/arguments/invalid-type`
with the editor. Schema preparation failures use codes such as
`schema/malformed`, and values that fail a declaration use codes such as
`parameters/invalid-type` or `parameters/missing`. The policy guide lists
which codes [`--deny`](./policy.md) accepts. A failure is
classified by what failed:

| Code | Failure |
|---|---|
| `frontmatter/malformed` | the frontmatter YAML, or its `---` fence, does not parse; located |
| the typed cause classification | the input, or a file it needs, cannot be read |
| `expression/malformed` | an expression does not parse, including a `when=` condition on `::file` or `::block`; located at the directive's opener |
| `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/not-allowed`, `expression/unknown` | an expression fails to evaluate; located when the expression is authored in the file |
| `expression/unknown` | an expression calls a function that does not exist |
| `expression/unknown` | an expression reads a `current` member the document's host does not have, such as `current.claudine_pidd` or the removed `current.ctx.cwd`, in a body span, a `when=` condition, frontmatter, or a `::map`/`::filter` callback (which keeps its iteration `trail`); DMLS reports the same code as you type |
| `data/*` | a `load_data` call fails on its data, contract, or options. A missing data file uses `transclude/missing-file`. See [Data errors](#data-errors) and [File errors](#file-errors). |
| `list/*` or the underlying schema or expression classification | a `load_data` call read a [list document](../topics/list-documents.md) that cannot be rendered. See [List errors](../topics/loading-data.md#list-errors). |
| `directive/invalid-option`, `directive/malformed`, `directive/unclosed`, `directive/unopened` | a `::` directive does not parse (located at its opener in the file as written; a `::shell-block`'s own option or command is `shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out`), a block marker has no partner (located at the marker), or a `prologue`/`epilogue` is not a string or a list of strings (located at its key's line) |
| `directive/invalid-option`, `directive/invalid-option`, `directive/invalid-option` | a `::toc-linking` `level=` names no level from `h1` to `h6`, a `cleanup=` names an unknown service, or a `keep=`/`filter=` pattern does not compile; a target chain that resolves nothing is the typed cause classification, and a target that cannot be read the typed cause classification |
| `directive/invalid-option`, `directive/not-allowed`, `directive/invalid-option`, `directive/invalid-option`, `directive/not-allowed` | a `::file-links` `--depth` is not a non-negative integer, the directive is in a document with no source file, a `--dir` target is not a directory, or its glob is invalid, leaves the file tree, or cannot be rooted; a `--dir` target that does not exist is the typed cause classification, and a directory that cannot be read the typed cause classification |
| `collection/*`, or the callback's typed expression code | a `::map` or `::filter` fails, located at its directive opener or failing callback; an unknown `current` member is `expression/unknown`; a static defect has no iteration frame |
| `expression/runaway`, `expression/runaway` | a request ran past `--max-iteration-visits` or `--max-expansion-bytes`; located at the authored text whose work was being paid for: the collection opener for a visit, the copied body text, or the `{{ }}`, `::shell`, `::shell-block`, or `::file` whose output was being inserted (a cached child that is included again is located at the including `::file`) |
| `shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out` | a shell command fails, times out, or is refused, or a `::shell-block`'s option or command does not parse (located at that line in the file that holds the block) |
| `transclude/missing`, `transclude/missing-file` | a `::file` or `::code` target matches no file; a target that exists but cannot be read is the typed cause classification |
| `transclude/not-approved` | a remote `::file`, `::code`, or `prologue`/`epilogue` URL was not fetched because `permissions.network` is `ask` and the run did not allow its host (`--allow host=HOST`); no request is sent |
| `transclude/not-ready` | a `prologue:` or `epilogue:` target depends on frontmatter command output, which is unavailable to shell approval preflight |
| the typed cause classification | a transclusion fails for another reason (such as a cycle, an unsupported file type, or a URL while remote execution is disabled); a warning under `ignore_invalid: true`, located at the directive or value that wrote the target. A tolerated child failure that has no code of its own (such as a child whose frontmatter does not parse) is reported with this code too, at the including directive |
| the typed cause classification | a file reference does not resolve or is invalid (such as a bare `@`), from `md compose`, `md validate refs`, and `md graph` alike; a link's or image's record (`[x](@)`, reason `invalid file reference`) names the link's line and column; an inclusion's record names the directive or `prologue`/`epilogue` value that wrote the target, in the file that wrote it (a child's included), and so does the warning when a `::file` tolerates a child's failure |
| `parameters/invalid-value` | a supplied value does not bind to its parameter |
| `command/malformed`, `parameters/ambiguous`, `parameters/invalid-type`, `parameters/invalid-value` | a `key.path=value` setter cannot be applied: its value is an invalid container, its path meets a scalar parent or an index out of range in a document, or a scalar setter overlaps a setter below it. The message names the argument and its path; a scalar parent is `parameters/invalid-type` with `detail.reason: parent_not_container`, `detail.parent` (the parent path as written), and `detail.actual_type` (what the parent holds: `text`, `number`, `boolean`, or `null`). Any `location` identifies the receiving file without borrowing the displaced value's coordinates. |
| the typed cause classification | a lifecycle event fails (an `error:` action, a failed action) |
| `dm.hash.no_stored_hash` | `md hash --diff` found no stored hash to compare against |
| `dm.hash.changed` | `md hash --diff` found the document differs from its stored hash |
| the typed cause classification | `md schema validate --schema` could not load the baseline schema |
| `dm.output.serialization_failed` | the value cannot be written in the requested format; see [TOML](#toml) |
| `system/program/launch-failed` | `--show` could not open the file |
| `config/invalid-value`, `config/malformed-path`, `config/missing-file`, `shell/allowlist/malformed`, `shell/allowlist/missing-file` | `~/.darkmatter.yaml` or the repository's `.darkmatter.yaml` does not load, for a command that reads the configuration (`md compose`, `md graph`, `md validate refs`); one record per problem, with the file, line, and column. See [Configuration Files](../topics/configuration.md#how-md-and-claudine-report-configuration) |
| `config/invalid-value` | `md init` has nowhere to write: no home directory can be found (`detail.reason: no_home_directory`), or `--repo` runs outside a repository (`not_in_repository`). See [`md init`](./init.md#exit-status) |
| `style/*`, `parameters/*`, or the underlying file classification | `md render` could not use a style setter, a `--style` file, or the merged style; see [Style input errors](#style-input-errors) |
| `heading/invalid-value`, `heading/conflict`, `heading/invalid-value` | heading normalization would push a heading past H6, or a heading structure rule failed; `Markdown::normalize` and `Markdown::relevel` return these too. See [Headings pushed past H6](../errors/composition-problems.md#headings-pushed-past-h6) |
| the typed cause classification | anything else, on any command |

A `::toc-linking` or `::file-links` failure that `md compose` tolerates (it
leaves the directive out and continues) is a `warn` event with the code from the
table above, never a generic one.

A heading that composition cannot place within H6 is a `warn` event with its own
code too: `heading/invalid-value` when a `::file` child's heading
is written as bold text instead, and `heading/invalid-value` when
heading normalization is skipped.

A warning whose producer declares no code reports `internal/bug`. These
warnings belong to the run's output rather than to composition:

| Code | Warning |
|---|---|
| `dm.output.fractional_width` | `--width` was fractional and was rounded down |
| `dm.config.created` | `info`: `~/.darkmatter.yaml` did not exist, so this run created it with every setting at its default; names the file. Reported once, by the run that created it, for every command except `md init` |
| `dm.config.missing` | `~/.darkmatter.yaml` does not exist and could not be created (or there is no home directory), so every setting takes its default; names the file and why. Reported once per run by every command (a repository without `.darkmatter.yaml` is not reported) |
| `dm.config.migration` | a legacy policy file (`.darkmatter-shell-whitelist`, `.darkmatter-shell-blacklist`, `.config/darkmatter/schema-read-policy`) was converted into the configuration, a line of it was dropped, a blacklist rule became a `!` exclusion, or a source was kept; one record per notice. See [Migrating Legacy Policy Files](../topics/configuration.md#migrating-legacy-policy-files-temporary) |
| `system/file/not-writable` | an "always allow" answer could not be saved to the user's `permissions`; the operation is still approved for this run. See [Saving an "Always Allow" Approval](../topics/configuration.md#saving-an-always-allow-approval) |
| `integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown`, `integration/always-true`, `integration/ambiguous` | a `register` entry's host could not be used, or a document's host could not be chosen; each distinct warning once per run. See [Host Registration](../topics/host-registration.md#diagnostics) |
| `link/malformed` | a link title starts with `{` but is not a JSON5 object, so it is read as plain text |
| `link/deprecated` | a link title uses the removed `key=value` syntax; [`md clean`](./clean.md#migrating-link-titles) migrates it |
| `style/unknown` | `md render` found an unknown `style:` key |
| `style/deprecated` | `md render` found a deprecated `style:` key or inline rule style |

`md compose` of a document a registered host identifies also reports one
`dm.host.foreign_document` record with `"severity": "info"`, naming the
host's own command (see
[`md compose` of a host's document](../topics/host-registration.md#md-compose-of-a-hosts-document)).

### Finding codes for checks that keep going

A check that reports every problem instead of stopping at the first, such as
Claudine's passive document check, uses three more codes from the library's
`darkmatter::findings` module. `md compose` emits two of them:

- `body/empty` as a `warn` event whenever the composed body is empty,
  or when a broken reference stopped the run and a passive
  composition proves the body *would* be empty (see
  [the combined report](./compose.md#the-combined-report));
- `dm.check.not_checked` in that combined report, for a check the stop or an
  undecided value kept from running.

Both are in the codes [`--deny`](./policy.md) takes on `md compose`:
`--deny body/empty` fails a run whose body composes to nothing.
`sequence/missing-file` is reported only by a host, so `md` never
takes it.

| Code | Severity | Meaning |
|---|---|---|
| `sequence/missing-file` | `error` | a document-valued reference, such as a Claudine task's `prompt:`, names a file that does not exist; `detail.reason` is `missing_document`, `detail.property` names the host field, `detail.reference` is the reference as written, and `detail` also carries `base`, `resolved`, `searched`, and `suggestions` when the resolver proved them |
| `body/empty` | `warn` in `md`; `error` for a Claudine provider prompt | a document composed (or would compose) to an empty body. `detail.reason` says why: `authored_empty` (nothing after the frontmatter), `whitespace`, `excluded_blocks` (every block left out by a false condition, each listed in `detail.blocks` with its `line` and `condition`), or `empty_rendered` (the body rendered to nothing). `detail.certain` is `false` when a passive check predicts it; the message gives the next step, and `location` is the first excluded block when blocks account for it. A Claudine inline prompt adds `detail.input`, what supplied the prompt (`frontmatter`, `caller`, `overlay`, `lifecycle_overlay`, or `task_with`) |
| `dm.check.not_checked` | `info` | a check could not run, and why, as `"not checked: provider (no executable)"` or, in `md compose`, `"not checked: empty body (…)"` with the reason the body could not be judged; `related` names the finding that stopped it, when it has a location |

```json
{
  "code": "dm.check.not_checked",
  "severity": "info",
  "message": "not checked: provider (the prompt file could not be read)",
  "source": null,
  "related": [{ "message": "The `prompt:` reference `./_frontmatter.md` names no document. Create the document before a real run, or correct the reference.",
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
      "code": "parameters/unknown",
      "type": "parameters",
      "subtype": "unknown",
      "severity": "error",
      "at": "2026-11-30T09:34:00Z",
      "origin": "caller",
      "disposition": "correctable",
      "trail": [],
      "related": [],
      "detail": {
        "reason": "unknown_key",
        "property": "style.magin",
        "value": "style.magin=4",
        "suggestions": ["style.margin"],
        "via": "caller"
      }
    }
  ],
  "summary": null,
  "lifecycle_output": [],
  "read_set": []
}
```

Read `detail.property` for the style path, `detail.suggestions` for the key
it most likely meant, and `detail.via` for the source of the input.
`detail.reason` is a token (`unknown_key` here) that a handler can match. A command-line style setter omits `location`. A style-file
record's `location` names that file and includes the key or value's proven
coordinates. The document's own style problems name the document.

| Code | Severity | When |
|---|---|---|
| `parameters/unknown` | error | a setter names a key the document's schema does not declare (`style.magin=4`, `style.table.border.glow=1`, or a whole-object setter holding one); the message suggests a renamed key's new name, or else the nearest sibling key within two edits, as in ``did you mean `style.margin`?``; an unrelated word gets no suggestion, and a suggestion only ever names a key the same schema accepts, so under `$schema: { style: { accent: string } }` `style.acent=blue` suggests `style.accent` and `style.magin=4` suggests nothing |
| `parameters/invalid-type`, `parameters/invalid-value` | error | a setter or style file gives a declared key a value its schema refuses (`style.margin=abc`, `max-width: abc` in a file), or a whole-style setter is not a mapping (`style='{ margin: '`, `style=4`, `style=null`, `style=[]`), with a message naming `style` |
| `style/unknown` | warning | a style file holds a key the schema does not declare; the key is left out and the rest applies. The document's own `style:` reports its unknown keys the same way. `detail.reason: unknown_key`, the key in `detail.property`, and the intended key in `detail.suggestions` when it is known |
| `style/deprecated` | warning | the document's `style:` uses a deprecated key or inline rule style. `detail.reason: deprecated_key`, the key in `detail.property`, and its replacement in `detail.suggestions` |
| `style/invalid-value` | error | a value the schema admits but rendering cannot use, such as a color (`style.page.bg-color=currentColor`) or a length with an unsupported unit. `detail.reason` is `invalid_length`, `invalid_percent`, `invalid_color`, `invalid_name`, `invalid_rule`, `structure`, or `not_a_mapping`; `detail.value` is the value as written and `detail.validator_message` the validator's own words |
| `style/conflict` | error | one layer sets one field twice under different spellings (`style.ml=2 style.page.margin-left=3`; `detail.reason: spelling_conflict` with `detail.first` and `detail.second`), or sets both `width` and `max-width` on one component (`width_conflict`) |
| `style/invalid-type` | error | a style file is not a mapping (a file holding an array or a number; `detail.reason: root_not_a_mapping` with `detail.actual_type`), or a `KEY@FILE` offset is missing (`offset_missing`) or not a mapping (`offset_not_a_mapping`), with the offset in `detail.name` and the argument in `detail.reference` |
| `style/empty` | error | a style file sets no value once unknown keys and nulls are removed (`{}`, or only unknown keys; `detail.reason: empty_file`); an inline `style='{}'` is a valid no-op |
| `style/invalid-value` | error | a setter's key is not a property path (`style..x=1`; `detail.reason: setter_path`, the key in `detail.property`, and the path parser's words in `detail.parser_message`), or a `--style` file's extension names no style format (`unsupported_format`, the argument in `detail.reference`) |
| `data/malformed` | error | a style file is not valid in its format, located at the parser's line and column |
| the typed cause classification | error | a `--style` argument that names no usable file: missing (with its `failure:` class, such as `no-match`), a URL, `-`, an inline object, or an extension other than `.json`, `.json5`, `.yaml`, `.yml`, and `.toml` |

Two cases are easy to confuse:

- **An unknown member of a compound value** is an unknown key, whichever
  arm of the value it sits in: `table.border: { weight: thick, glow: 1 }`
  drops `glow` with a `style/unknown` warning in a style file or the
  document, and is a `parameters/unknown` error in a setter. The rest of
  the value still applies.
- **Unknown-key warnings block under `--deny style`, `--deny all`, or
  `--deny style/unknown`.** The style group and `all` grade the finding as
  `error` during style preparation. The exact code denies the run and
  retains `warn`. See [Policy Flags](./policy.md#diagnostics-deny).

A failure is reported with the warnings found before it, so a run whose
style file is empty after its unknown keys are dropped reports the
`style/empty` error followed by each `style/unknown`
warning.

### Failures inside `::map` and `::filter` bodies

A failure of any kind while a repeated body was being processed (a callback,
a `when=` gate, a `{{ }}` expression, a `::shell` or `::shell-block`
argument, a `::file` target or condition, a child document, or an allowance)
keeps its own `code`. `location` names the authored site, and the iteration
frame in `trail` names the original item. For a shell-block command failure, the site is the command's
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

the missing file produces a diagnostic on line 7. Relevant fields:

```json
{
  "code": "transclude/missing-file",
  "type": "transclude",
  "subtype": "missing-file",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/doc.md",
    "line": 7,
    "column": 1
  },
  "trail": [
    {
      "frame": "iteration",
      "collection": "data",
      "label": 1
    }
  ],
  "related": [],
  "detail": {
    "reason": "not_found",
    "name": "frontmatter",
    "reference": "./missing.md",
    "failure": "no-match"
  }
}
```

Positions are the items' places in the original source, before any filter or
sort. A failure inside a child document that a repeated `::file` included
joins both paths, outer first (`data[1] → d[0]`), and keeps the child's own
`location`.

### Schema triggers skipped as invalid

A [schema trigger skipped because it failed to load](../topics/schemas/schema-triggers.md#invalid-discovered-triggers)
is a typed failure warning. It belongs to the trigger, not to
the composed document. Its `message` names the trigger file (or
`embedded:{bundle}/{file name}`) and the reason, and, when the failure is
inside a payload or import file, that file too. The value lists each
trigger once, even when transcluded documents discover it again.

Its `location` points into the trigger file only where the failure has a
known position there, which is a trigger file that is not valid YAML:

```json
{
  "code": "schema/malformed",
  "type": "schema",
  "subtype": "malformed",
  "severity": "warn",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/repo/schemas/broken.yaml",
    "line": 3,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "trigger_envelope_yaml",
    "parser_message": "did not find expected key at line 3 column 1"
  }
}
```

A trigger with no proven coordinates reports the file alone. When a
payload or import fails to load, the message identifies the referenced
file. An embedded trigger with no proven file omits `location`. A local
trigger may report these fields:

```json
{
  "code": "schema/malformed",
  "type": "schema",
  "subtype": "malformed",
  "severity": "warn",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/repo/schemas/memory.yaml"
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "trigger_vacuous_match"
  }
}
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
    O -->|no| OE["data/invalid-option"]
    O -->|yes| K{"if as is given:<br/>is it a container contract?"}
    K -->|no| KE["contract errors"]
    K -->|yes| F{"can the file be found,<br/>read, or fetched?"}
    F -->|no| FE["typed file failure<br/>with resolver evidence"]
    F -->|yes| A{"do the options apply<br/>to the format read?"}
    A -->|no| OE
    A -->|yes| P{"supported format,<br/>and does it parse?"}
    P -->|no| PE["data/unsupported<br/>data/malformed"]
    P -->|yes| M{"if as is given:<br/>does the data fit it?"}
    M -->|no| ME["data/invalid-type,<br/>one record per violation"]
    M -->|yes| V["the value"]
```

| Code | What triggers it | `detail.data_location` |
|---|---|---|
| `data/invalid-type` | a computed `as` does not describe a [container](../topics/schemas/definition.md#container-types): a scalar such as `"string"`, `"unknown"` or `"null"` alone, a union with a scalar arm, or a named import that resolves to a scalar (`detail.reason: not_a_container`). A literal `as` of that kind does not fit the `as` parameter at all, so the call check reports `expression/arguments/invalid-type` at that argument | no |
| `data/not-allowed` | `as` names a type of the calling document (`Os@this`, or a bare name such as `Os`). An inline contract has no types of its own, so import the type from a file (`Os@./types.yaml`). A misspelled type keyword reads as a bare name: `"strng[]"` fails here | no |
| `data/ambiguous` | the file is CSV or TSV and `as` cannot choose one row shape: one arm reads rows as objects and another as lists, or an element is not a row; or `header: false` is given and `as` describes object rows; or a `header` list is given and `as` describes list rows | no |
| `data/unsupported` | no `format` option is given and the file's extension names none of the [supported formats](../topics/loading-data.md#formats) (`.txt`, `.md`, no extension), whether or not the file exists | no |
| `data/invalid-option` | an [option](../topics/loading-data.md#options) value cannot be used (a `delimiter` that is not one ASCII character other than a double quote, CR, or LF), a TSV read is given a delimiter other than a tab, a `header` list is empty or holds an empty or repeated name, or `delimiter` or `header` is given for a format other than CSV and TSV. The message names the key | no |
| `data/malformed` | the content does not parse under its format's rules: invalid syntax, trailing text, an empty JSON or JSON5 file, a number the format cannot hold exactly, several YAML documents, a YAML duplicate key, non-string key, or tag, a TOML duplicate key, a CSV or TSV quote error or ragged row, CSV or TSV header names that collide or convert to nothing as camelCase keys, a `header` list whose length is not the first record's width, or a local file that is not valid UTF-8 | yes |
| `data/invalid-type` | the data parsed but does not fit `as` | yes, on each record but the overflow record |

A [list](../topics/loading-data.md#lists) that cannot be rendered fails with
its underlying classification, such as `list/invalid-type` (see
[List errors](../topics/loading-data.md#list-errors)). Its record's
`detail.data_location` names the list file and the authored property's pointer
(`/list/1`, `/template/slug`), with a `line` and `column` when the pointer
names a value written in that file, and a row failure also gives the
one-based `detail.row`. `detail.reason` is a token such as `wrong_type` or
`unknown_key`. Its `location` is the `load_data` call, as for any
expression failure (fields not about the list are left out here):

```json
{
  "code": "list/invalid-type",
  "type": "list",
  "subtype": "invalid-type",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "doc.md",
    "line": 1,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "wrong_type",
    "property": "/list/1",
    "data_location": {
      "file": "rows.yaml",
      "pointer": "/list/1",
      "line": 4,
      "column": 7
    }
  }
}
```

A `data/invalid-type` on a rendered list points at what produced
each value: the row field as written, the template key, or the row of a
generated field. The read set lists the list file and every file its
templates and declarations read, on success and on failure. How a list
renders and fails is on [List Documents](../topics/list-documents.md).

### Contract errors

A contract problem is reported in one of two places, depending on whether `as` is
written in the call or computed:

- **A literal `as`** is judged by the call check before anything runs, so no file
  is read and no `::shell` command runs. The record is located at the `as`
  argument, and `detail.expected_type` and `detail.actual_type` name the parameter and the
  argument, as for any [rejected call](#which-diagnostics-in-which-order).
- **A computed `as`**, such as a frontmatter value, is judged when the call runs.
  The record is located at the expression, with `null` types.

Every `data/*` record carries `detail.reason`, a token naming what went
wrong, and typed facts about it; [Loading Data](../topics/loading-data.md#handling-a-data-failure)
lists each token and its facts. A handler matches the token, never the
message.

`data/ambiguous` needs the format as well, so it is found before
anything runs only when the format is provable: a literal `format` option, or
a literal `file` and no computed value that could set `format`.
`data/unsupported` is always found when the call runs.

Given `t: string` in the frontmatter, `{{ load_data("os.json", t) }}`
reports:

```json
{
  "code": "data/invalid-type",
  "type": "data",
  "subtype": "invalid-type",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/doc.md",
    "line": 4,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "not_a_container",
    "contract": "string",
    "expression": "load_data(\"os.json\", t)",
    "via": "body",
    "certain": true
  }
}
```

An invalid type expression in `as`, such as `"[string,"`, reports
`expression/arguments/invalid-type`. An authored literal is checked
before composition. A computed value is checked when it reaches the call.
If an existing schema does not declare the named import, the code is
`schema/unknown`. A missing import file reports `schema/missing-file`
and includes resolver evidence (see [File errors](#file-errors)).

For example, a named import missing from an existing type library can report
these fields:

```json
{
  "code": "schema/unknown",
  "detail": {
    "reason": "unknown_named_type",
    "name": "Nope",
    "property": "as"
  }
}
```

### Option errors

An options problem is found before the data file is read, so its record never
has a `detail.data_location`. Like a contract problem, where it is reported depends
on whether the options are written in the call:

- **Literal options** are judged by the call check before anything runs. The
  record is located at the options argument, and `detail.expected_type` and
  `detail.actual_type` name the parameter and the argument.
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
is not in the list is not `data/invalid-option`: the argument does not fit
the parameter at all, so it is `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` at the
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
      "code": "data/invalid-option",
      "type": "data",
      "subtype": "invalid-option",
      "severity": "error",
      "at": "2026-11-30T09:34:00Z",
      "origin": "author",
      "disposition": "correctable",
      "location": {
        "file": "/work/doc.md",
        "line": 1,
        "column": 55
      },
      "trail": [],
      "related": [],
      "detail": {
        "reason": "invalid_delimiter",
        "option": "delimiter",
        "name": "load_data",
        "expression": "load_data(\"rows.csv\", \"tuple([string, number])[]\", {delimiter: \",,\"})",
        "via": "body",
        "certain": true,
        "expected_type": "{format: enum(yaml,yml,json,jsonl,ndjson,csv,tsv,toml,json5),delimiter: string,header: boolean | string[]} | null",
        "actual_type": "literal {\"delimiter\":\",,\"}"
      }
    }
  ],
  "summary": null,
  "lifecycle_output": [],
  "read_set": []
}
```

Field by field:

- `code` and `severity`: an error, which `--allow` cannot recover.
- `detail.reason` and `detail.option`: the problem as a token
  (`invalid_delimiter`) and the option it concerns (`delimiter`); the
  message says what a valid value is.
- `detail.name`: the checked function, since the call check judged it.
- `location`: line 1, column 55, the `{` that opens the options argument.
- `detail.expected_type` and `detail.actual_type`: the declared options parameter and the
  literal that was passed.
- no `detail.data_location`: no data file was read.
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

A malformed file is one record. Its `detail.data_location` points into the
file where the parser proves a position. The example shows the location
fields. See [Data location](#data-location).

```json
{
  "code": "data/malformed",
  "type": "data",
  "subtype": "malformed",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/doc.md",
    "line": 1,
    "column": 3
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "syntax",
    "file": "/work/bad.json",
    "format": "json",
    "parser_error": "expected value",
    "expression": "load_data(\"bad.json\")",
    "via": "body",
    "certain": true,
    "data_location": {
      "file": "/work/bad.json",
      "line": 1,
      "column": 7
    }
  }
}
```

`detail.parser_error` quotes the parser in its own words, and only for
`reason: syntax`; the other reasons (`not_utf8`, `header_width`,
`header_names`, …) carry typed facts instead.

A contract mismatch is one failure, but it is reported as one record per
violating value, so a script can show every bad row at once. Each record has:

- `detail.reason`: `contract_mismatch`, with `detail.file`, `detail.contract`
  (the `as` as written), and `detail.format`. The value found is never
  copied into a field.
- `detail.expected_type`: the type the value should have had (`number`), the whole `as`
  as written for a record at the data's root (pointer `""`), or `absent` for a
  key or tuple element the contract does not allow.
- `detail.actual_type`: the kind of value found (`string`, `number`, `boolean`, `null`,
  `array`, `object`), or `missing` for a required value that is not there.
- `detail.violation`: the rule the value broke, which decides the correction:
  `wrong_type`, `malformed_text`, `number_not_admitted`, `constraint`,
  `missing_required`, `unexpected_element`, `unexpected_property`,
  `ambiguous_union`, `conflicting_declarations`, `no_option_accepts`,
  `assertion_failed`, or `resource_limit`. For `constraint`,
  `detail.constraint` holds the rule as the contract wrote it (`min(0)`).
- `location` identifies the authored call on each record. Any enclosing frames appear in `trail`.

Given `os.yaml` holding `- macOS` and `- Linux`, the call
`{{ load_data("os.yaml", "number[]") }}` reports:

```json
[
  {
    "code": "data/invalid-type",
    "type": "data",
    "subtype": "invalid-type",
    "severity": "error",
    "at": "2026-11-30T09:34:00Z",
    "origin": "author",
    "disposition": "correctable",
    "location": {
      "file": "/work/doc.md",
      "line": 1,
      "column": 12
    },
    "trail": [],
    "related": [],
    "detail": {
      "reason": "contract_mismatch",
      "file": "/work/os.yaml",
      "contract": "number[]",
      "format": "yaml",
      "expected_type": "number",
      "actual_type": "string",
      "violation": "malformed_text",
      "expression": "load_data(\"os.yaml\", \"number[]\")",
      "via": "body",
      "certain": true,
      "data_location": {
        "file": "/work/os.yaml",
        "pointer": "/0",
        "line": 1,
        "column": 3
      }
    }
  },
  {
    "code": "data/invalid-type",
    "type": "data",
    "subtype": "invalid-type",
    "severity": "error",
    "at": "2026-11-30T09:34:00Z",
    "origin": "author",
    "disposition": "correctable",
    "location": {
      "file": "/work/doc.md",
      "line": 1,
      "column": 12
    },
    "trail": [],
    "related": [],
    "detail": {
      "reason": "contract_mismatch",
      "file": "/work/os.yaml",
      "contract": "number[]",
      "format": "yaml",
      "expected_type": "number",
      "actual_type": "string",
      "violation": "malformed_text",
      "expression": "load_data(\"os.yaml\", \"number[]\")",
      "via": "body",
      "certain": true,
      "data_location": {
        "file": "/work/os.yaml",
        "pointer": "/1",
        "line": 2,
        "column": 3
      }
    }
  }
]
```

Records are in **file order**: array items by index, object keys in the order
the file writes them, and a missing member after the members that are present.
At most **20** violations are listed. When there are more, one further record
with the same code counts the rest. It is located at the call, has no
`detail.data_location` and omits unknown type facts. A CSV file with 25 bad rows reports rows
0 to 19 and then one record at the call counting the final five.

When two arms of a union are containers of the same kind
(`{a: string}[] | {b: number}[]`), nothing in the data says which arm was meant,
so data that fits neither is one record at pointer `""` rather than one per row.
Its message carries each arm's failure, cut to a few lines.

### Destination schema failures

A `load_data` call without `as` returns the data unchecked. When its result
is stored in a frontmatter property that the schema declares, frontmatter
validation judges it, and a value that does not fit is an ordinary schema
problem, with a parameter classification such as `parameters/invalid-type`.
A mismatch against an explicit `as` contract uses `data/invalid-type`.

When the property's whole value is one `{{ … }}` expression, the record is
placed at that expression. `location.line` and `location.column` mark its
opening `{{`. When the expression is the `load_data` call
itself, the call in parentheses, or a conditional whose selected arm is the
call, the record also carries `detail.data_location`. A value built from the data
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
{
  "code": "parameters/invalid-type",
  "type": "parameters",
  "subtype": "invalid-type",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/doc.md",
    "line": 4,
    "column": 10
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "type_mismatch",
    "property": "/direct/1/age",
    "validator_message": "\"old\" is not of type \"number\"",
    "data_location": {
      "file": "/work/data.yaml",
      "pointer": "/1/age",
      "line": 4,
      "column": 8
    }
  }
}
```

- `location` is the `{{` of the `direct` expression, line 4, column 10, not the
  `direct:` key.
- `detail.data_location.pointer` is the value's place in the loaded data
  (`/1/age`). `detail.property` is its frontmatter pointer (`/direct/1/age`).
- `detail.data_location` follows the same rules as for a data error (see
  [Which value a record points at](#which-value-a-record-points-at)); a
  wrapped scalar's element is the file's root, pointer `""`, and a CSV cell is
  found through its camelCase or explicit key.

The human-readable report shows the same two places without numbers: the
marked line of the document and a row `data: data.yaml (/1/age)`. See
[Typing data with the destination schema](../topics/loading-data.md#typing-data-with-the-destination-schema).

### File errors

Reading a file can fail before the data parser runs. A missing data file
reports `transclude/missing-file`, whose `detail` identifies the specific
reference and how resolution failed (abridged):

```json
{
  "code": "transclude/missing-file",
  "location": { "file": "/work/doc.md", "line": 1, "column": 1 },
  "detail": {
    "reason": "not_found",
    "name": "load_data",
    "reference": "./gone.yaml",
    "failure": "no-match"
  }
}
```

An unreadable file or a remote read has a code of its own
(`transclude/not-readable`, `transclude/not-approved/*`). The code and its
`detail.reason` distinguish refused network
access from an attempted fetch that failed. File resolution failures omit
`detail.data_location` because validation reached no data value.

A missing type import in `as` reports `schema/missing-file`:
`detail.reference` is the import as written,
`detail.reason` is a token (`no_match` for a file that does not exist,
`found_elsewhere` when a file of that name exists nearby), and, when the
resolver kept its probe, `detail.resolution` lists the checked candidates:

```json
{
  "code": "schema/missing-file",
  "location": { "file": "/work/doc.md", "line": 1, "column": 1 },
  "detail": {
    "reason": "no_match",
    "reference": "./missing-types.yaml",
    "certain": true
  }
}
```

`validate_schema` reads more than its argument: the `$schema` file its
subject document names, and every file that schema imports a named type
from. When one of those is missing or unreadable, the record carries the
resolver evidence with `construct: validate_schema()` and `reference` naming the schema
reference as written (`./missing-types.yaml` for
`name: Name@./missing-types.yaml`): `file not found`/`no-match` for a file
that does not exist, `io` with no `reason` for one that cannot be read. A
schema file that reads but is not a valid schema (a grammar error, an
unknown named type) is not a file failure and has no reference fields. A
remote `$schema` is never fetched, so it has none either. The `message` is
the same in every case, for example:

```json
{
  "code": "expression/arguments/invalid-value",
  "type": "expression",
  "subtype": "arguments",
  "kind": "invalid-value",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/doc.md",
    "line": 1,
    "column": 3
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "file not found",
    "construct": "validate_schema()",
    "reference": "./missing-types.yaml",
    "failure": "no-match"
  }
}
```

A data failure stops the command; it can stop it in the reference check, before
composition starts. See [Data failures](../errors/composition-problems.md#data-failures).
`md graph` and `md validate refs` report the same records when the documents they
prepare call `load_data`.

## Data location

`detail.data_location` says where in a loaded data file a problem is, so an editor or a
script can open the data at the right line. `location` still points at the
`load_data` call, or the expression that holds it, in the Markdown document.
It is present only on `data/malformed` and `data/invalid-type`
records (other than the overflow record) and on the
[destination schema failures](#destination-schema-failures) of a directly
loaded value, and absent on every other diagnostic.

| `detail.data_location` field | Value |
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

`location.file` and `detail.data_location.file` both use `/` separators on every OS
(`C:/work/ports.json` on Windows). `data_location.file` is also spelled exactly
as its `read_set` entry, so a script that compares a data file with its
`read_set` entry can compare the strings directly; `location.file` is the path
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

Positions use the same convention as `location`, so both open the same way in an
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
{
  "version": 1,
  "source": {
    "kind": "file",
    "path": "/work/doc.md"
  },
  "frontmatter": {
    "present": false
  },
  "diagnostics": [],
  "applied": [],
  "changed": false,
  "warnings": [],
  "outcome": "success",
  "run_diagnostics": [
    {
      "code": "dm.output.fractional_width",
      "severity": "warning",
      "message": "…"
    }
  ]
}
```

`md edit` reports configured or launched editor failures as
`system/program/launch-failed`, preserving the editor argument or exit code in
`detail`. A deleted edited file is `system/file/not-readable`; an empty edited
file is `output/empty`. These failures preserve the command's cleanup behavior:
a new empty file is removed, and existing content is kept.

**`md schema validate`** is one object, so that it has a YAML and a TOML form. A
failing run has `outcome: "failure"` and an empty run-level `diagnostics`: each
problem stays in its file's record. Only a problem with the invocation itself (a
baseline that cannot be loaded, the typed cause classification) is a run diagnostic, and then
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

A record can also carry `warnings`, findings that never fail the file; the
key is absent when there are none. For a
[Claudine prompt](../topics/schemas/schema-validation.md#validating-a-claudine-prompt)
checked in the default view, each missing `required; eager` input and each
completion finding is one classified record, in that order, with the fields
listed under [Diagnostics](#diagnostics). A completion finding's `detail` is
`property`, `problem` (`missing` or `invalid`), and `certainty` (`certain` or
`possible`), and its `location` is the property's declaration under the
document's `$schema`. For a property a referenced schema file declares,
`location` is the `$schema` entry that names the file and `related` holds the
declaration in that file; when the baseline or a trigger declares it,
`location` is the file alone (see
[Validating a Claudine prompt](../topics/schemas/schema-validation.md#validating-a-claudine-prompt)).
Its `severity` is `warn` and the run still exits 0:

```json
{ "files": [
    { "file": "review.md", "valid": true, "problems": [], "…": "…",
      "warnings": [
        { "code": "parameters/missing", "severity": "warn", "detail": { "property": "/spec", "…": "…" }, "…": "…" },
        { "code": "output/required-property", "type": "output", "subtype": "required-property",
          "severity": "warn", "location": { "file": "review.md", "line": 6, "column": 3 },
          "message": "The required property `ticket` may be missing at completion. …",
          "detail": { "property": "ticket", "problem": "missing", "certainty": "possible" }, "…": "…" }
      ] }
  ] }
```

With `--composed`, a prompt is judged as a finished artifact and has no such
warnings: a missing `required` property is an ordinary `missing` problem. A
`prop=value` assignment combined with `--composed` on a recognized prompt is a
problem with the invocation: `files` is `[]`, `diagnostics` has one
`parameters/invalid-value` record per assignment, whose `detail` carries
`reason: "composed_setter"`, `property`, `setter_argument`, and `file`, and
the run exits 2.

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
  "diagnostics": [{ "code": "command/invalid-value", "…": "…" }],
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
