---
kind: canonical-documentation
---

# `md schema`

The `md schema` commands work with the
[SimplifiedSchema](../../../simplified-schema/README.md) language Darkmatter uses to
describe frontmatter and YAML documents: check a document against its schema, write
a schema from existing documents, find out which schemas apply to a file, and look up
the language itself.

```sh
md schema validate docs/post.md                # is this document valid?
md schema detect docs/*.md --merge --output yaml > schema.yaml   # write a schema
md schema triggers docs/post.md                # which schema triggers apply?
md schema about                                # the language reference
```

Every subcommand accepts both output families and `--width`, with the common streams
and exit statuses; see [Output and Width](./output-and-width.md). Each one defaults to
`terminal`, which falls back to the `plain` bytes on a pipe.

## `md schema validate`

Checks Markdown frontmatter, or whole YAML documents, against a schema, and reports
each file on its own row. How schemas are layered and what each message means is in
[the schema reference](../topics/schemas/definition.md#cli-md-schema-validate).

```text
$ md schema validate good.md bad.md
- ✔ the document good.md has a schema definition and is valid based on its inline $schema and the Darkmatter default schema.
- ✗ the document bad.md failed schema validation:
    - count is a required property
      ▶ $schema: { count: number(required) }
                   ^^^^^^^^^^^^^^^^^^^^^^^
```

Under each problem are the lines to look at, as you wrote them: the value that is
wrong or, for a missing property, the declaration that asks for it. `▶` marks the
line and `^^^` the text; a color terminal highlights the text instead. The report
never prints line or column numbers. They are in a data output, described below.

| `--output` | A problem is |
|---|---|
| `terminal`, `plain` | a row under the file, with the marked source lines |
| `markdown`, `markdown-plus` | a nested list item, with the lines in a fenced code block and the file's name as a link |
| `html` | the same nested list, with a highlighted code block |
| `json`, `json5`, `yaml`, `toml` | a record with `line` and `column` |

A problem whose schema lives in another file, or whose text could not be proven,
has no source lines.

| Argument or option | What it does |
|---|---|
| `<FILE_OR_PROP=VALUE>...` | Markdown or YAML files, and `prop=value` assignments applied to every Markdown document before validating |
| `--schema <PATH>` | use this baseline schema instead of the built-in one |
| `--disable <baseline-schema\|schema-triggers>` | stop a layer; see [Policy Flags](./policy.md) |
| `--quiet` | print only failures |
| `--composed` | judge a recognized Claudine prompt as a finished artifact; see [Claudine prompts](#claudine-prompts) |
| `-v`, `-vv` | `-v` adds each document's link; `-vv` also adds validation timings to stderr, in formatted outputs only |

The report is the deliverable, so a formatted output writes it to stdout. It exits 0
when every file is valid and 1 otherwise, including when a file cannot be opened or
parsed, or a schema cannot be loaded.

A data output is one object whose `files` array has one record per file argument, in
order. A failing run has `outcome: "failure"` and an empty run-level `diagnostics`:
the problems stay in each file's record, and only a problem with the invocation
itself is a run diagnostic. `-vv` timings are absent from data. A validated record whose
verdict relied on a `default(...)`, filling a missing or `null` value of a required or
optional property, lists each one in `defaults`, as
`{ "path": "greeting", "value": "hello", "schema_location": "/properties/greeting/default" }`
(`schema_location` is the JSON Pointer of the `default` keyword in the lowered
schema, and a `schema_file` is added when a schema file declares the default: a
referenced schema file, a trigger file, or the file a `Name@file` import read the
type from); the key is absent when there are none. The file itself is never changed.

A problem's `message` is the validator's own sentence, in English, and it is
the only place a problem is explained: a record in `problems` has no error
code and no typed detail (a [list document's](#list-documents) finding and a
[namespace category](#namespace-categories) failure are the exceptions, as is
a [refused lifecycle call](#refused-lifecycle-calls)). A value that must itself be a schema declaration
(a `type-definition` or `schema` property) therefore shows the schema
grammar's sentence there:

```json
{ "kind": "invalid", "path": "/field", "line": 4, "column": 8, "property": null,
  "message": "invalid SimplifiedSchema for property `<instance>`: unknown constraint `bogus`",
  "arm_index": null, "description": null }
```

Do not match on `message` text. `md compose` reports the same refusal as a
coded `parameters/invalid-value` event whose `detail.keyword` names the rule
(`grammar: unknown_option`, `option: bogus`); see
[user events](../errors/user-events.md).

A problem whose fix the schema proves also carries a `hint` (absent
otherwise), and the formatted output shows it on a `hint:` line under the
problem. A key the schema declares `removed(<replacement>)` is a removed-key
problem (`kind` `invalid`) whose hint is the replacement. An unknown key
can get ``did you mean `name`?`` when the authored object can take `name`.
Otherwise the hint offers removal and can list up to eight available keys
in declaration order, as in ``remove `zzz`, or use one of `name`, `tags` ``.

```json
{ "kind": "invalid", "property": "fail_fast", "path": "", "line": 3, "column": 1,
  "message": "key `fail_fast` has been removed",
  "hint": "set fail_fast on a group object", "arm_index": null, "description": null }
```

### Claudine prompts

A Markdown document that the registered `claudine` host runs as a prompt
(`claudine compose` or `claudine inline-compose`) is checked as a caller
launches it. A `required` property that is not `eager` is due only when the
run completes, so its absence never fails the file: at most it is an
`output/required-property` warning at its `$schema` declaration. A missing
`required; eager` input is a `parameters/missing` warning. Warnings never
change the exit status.

```text
$ md schema validate review.md
- ✔ the document review.md …
    - warning [output/required-property] The required property `ticket` may be missing at completion. …
      ▶   ticket: string(required)
          ^^^^^^^^^^^^^^^^^^^^^^^^
```

`--composed` checks a prompt that has finished running instead: every
`required` property must be present and valid in the stored frontmatter, and
the file fails (exit 1) otherwise. It cannot be combined with `prop=value`
assignments when any file is a recognized prompt; that run is refused before
anything is validated, with exit 2 and one `parameters/invalid-value`
diagnostic per assignment (`detail.reason` `composed_setter`). For any other
document `--composed` changes nothing. In a data output the warnings are in
the file record's `warnings`. See
[Validating a Claudine prompt](../topics/schemas/schema-validation.md#validating-a-claudine-prompt).

### Refused lifecycle calls

A lifecycle action written as a call, such as `merge_frontmatter('./x.md', 5)`
under `composed:`, is refused the way `md compose` refuses it: one problem on
the action's property, with the registered code the lifecycle classifies it
under, placed at the offending argument (or at the point where a missing one
belongs). The formatted output shows the code in brackets:

```text
$ md schema validate doc.md
- ✗ the document doc.md failed schema validation:
    - composed/0 [expression/arguments/invalid-type] merge_frontmatter: argument 2 (`obj`) is literal 5.0, expected object (category 5: no value of that type can bind)
      ▶   - merge_frontmatter('./x.md', 5)
                                        ^
```

The data record adds `code` and the call's facts in `detail`:

```json
{ "kind": "type", "path": "/composed/0", "line": 3, "column": 33, "property": null,
  "code": "expression/arguments/invalid-type",
  "message": "merge_frontmatter: argument 2 (`obj`) is literal 5.0, expected object (category 5: no value of that type can bind)",
  "detail": { "name": "merge_frontmatter", "reason": "type", "property": "composed[0]", "event": "composed", … } }
```

A wrong type inside a nested call (`warn(keys(true))`) is reported at that
call's argument under the code of that call; a wrong argument count is
`expression/arguments/missing` or `expression/arguments/too-many`.

Every action that holds a refused call gets its own row, in event order and
then in the order the actions are written, each with its own code and
position:

```yaml
composed:
  - merge_frontmatter('./x.md', 5)   # /composed/0, expression/arguments/invalid-type at the 5
  - warn(keys(true))                 # /composed/1, expression/arguments/invalid-type at true
failed:
  - keys(true)                       # /failed/0, expression/arguments/invalid-type at true
```

One limit applies to a call of the wrong shape or argument count, such as
`merge_frontmatter('./x.md')`: reading an event's actions stops at the first
such call, so within one event only that call is classified, and a later
refused call in the same event keeps its schema problem. Other events are
still read, so their refused calls are classified. A mapping-form action
(`- info: [1, 2]`) has no call to classify, so its schema problem stands.

A default is still checked with the rest of the value. When it fails a check that
needs the file system, such as `doc: file(required; eager; default(./note.md))` with
no `note.md`, the problem is the default's, not the document's: its record carries
the same `default` object, its `line` and `column` are `null`, and its message ends
by naming the default's schema location (and schema file). The formatted output
adds a `hint:` line under the problem saying the same: repair the default where
the schema declares it, or write the property in the document.

```json
{ "kind": "invalid", "property": null, "path": "/doc", "line": null, "column": null,
  "message": "no existing file matched reference `./note.md` while resolving from `/work` (the value is the schema default at schema location `/properties/doc/default`)",
  "default": { "path": "doc", "value": "./note.md", "schema_location": "/properties/doc/default" },
  "arm_index": null, "description": null }
```

```json
{
  "files": [
    {
      "file": "bad.md",
      "valid": false,
      "schema": null,
      "layers": { "baseline": { "form": "darkmatter" }, "document": { "form": "inline" }, "triggers": [] },
      "problems": [
        { "kind": "missing", "property": "count", "path": "", "line": 2, "column": 1,
          "message": "\"count\" is a required property", "arm_index": null, "description": null }
      ]
    }
  ],
  "outcome": "failure",
  "diagnostics": []
}
```

A baseline that cannot be loaded leaves nothing to validate. A formatted output
prints its record on stderr as a [log entry](../errors/README.md#log-entries)
and exits 1:

```text
$ md schema validate good.md --schema ./missing-schema.md

■ Error: Missing Schema File: ./missing-schema.md (schema/missing-file)
┃
┃ No file matches the schema reference `./missing-schema.md`. Check the path, or create the schema file it names.
```

A data output carries the same record:

```json
{
  "files": [],
  "outcome": "failure",
  "diagnostics": [{ "code": "schema/missing-file", "severity": "error", "...": "..." }]
}
```

A clean success has only `files`. A record that could not be validated names why in
`error`: `file_reference`, `frontmatter_parse`, `yaml_parse`, `schema`, or `slots`. See
[JSON Output](../topics/schemas/definition.md#json-output) for every record field.

### List documents

A [list document](../topics/list-documents.md) (`kind: list`, or a registered host's
list kind such as Claudine's `kind: sequence`) is judged by its definition and also gets
the structural list checks: the root keys, the rows property, each row's type, name, and
reserved keys, the shape of `template`, `$state`, and `$schema`, and each inline `$state` or
`$schema` mapping as the schema parser reads it (a malformed field is one problem at that
field, a bad union arm one at that arm, never repeated on the carrier). Nothing a
declaration names is read and no template runs, so a `$schema` requirement or a row's
`$state` is left to a `load_data` call. Each finding is a problem in the file's record,
labeled with its `dm.list.*` code and located at the token it is about:

```text
$ md schema validate roster.yaml
- ✗ the document roster.yaml failed schema validation:
    - list/1 [dm.list.invalid_row] row 2 must be a name or a mapping, got a number
      ▶   - 5
            ^
```

In a data output, a list problem retains its validation-result fields and
native list code. These per-file results are separate from classified event
records in `diagnostics`. Its `kind` is `missing` for a missing value, `type`
for a null or wrong-typed value, and `invalid` otherwise; `property` is set
only for a missing value:

```json
{
  "path": "/list/1",
  "property": null,
  "message": "row 2 must be a name or a mapping, got a number",
  "kind": "type",
  "line": 4,
  "column": 7,
  "code": "dm.list.invalid_row",
  "detail": {
    "source": "/work/roster.yaml",
    "property": "/list/1",
    "row": 2,
    "id": null,
    "key": null,
    "reason": "wrong_type"
  }
}
```

The definition's own problem at the same place is not repeated, and the run exits 1.

### Namespace categories

A namespace file (`kind: namespace-schema`) may list the categories its
annotations use:

```yaml
kind: namespace-schema
namespace: run
categories:
    - Pass
$schema:
    $extends: run@./library.yaml
```

Validating it checks the list the way a host's registration does: every entry
has a name, no entry repeats another, and every `category(...)` in the
namespace's schema is in the list, compared exactly (so `category(pass)` does
not match `Pass`). The annotation may sit in a library the namespace imports,
so a failure can involve two files. The problem stays in the validated file's
record, at the place in that file to look: the annotation or entry when the
file wrote it, otherwise its `categories:` list. The formatted output adds the
place to fix it (`at:`) and the place it was checked against (`related:`):

```text
$ md schema validate run.yaml
- ✗ the document run.yaml failed schema validation:
    - categories the namespace schema is invalid: `types.run.count`: category `pass` is not declared in the `categories:` list of `/work/run.yaml`
        at: /work/library.yaml
      ▶         count: number(category(pass))
                              ^^^^^^^^^^^^^^
        related: the namespace's `categories:` list (in /work/run.yaml)
      ▶     - Pass
            ^^^^^^
```

In a data output the problem keeps its usual fields (`line` and `column` are
still in the validated file) and adds four more, which no other schema problem
has:

| Field | What it holds |
|---|---|
| `code` | the event a host's registration sends for the same failure: `schema/unknown` for an undeclared category, `schema/conflict` for a repeated entry, `schema/malformed` for a blank name or description |
| `detail` | that event's detail: `reason` (`undeclared_category`, `duplicate_category`, `blank_category_name`, or `blank_category_description`) and `property`; an undeclared category adds `category` and `namespace_file`, a repeated entry adds `name` |
| `location` | where the author fixes it: `file`, `line`, and `column` (1-based, counted in characters) |
| `related` | the other place involved, as `{ "message", "file", "line", "column", "span" }`: the namespace's `categories:` list for an undeclared category, the first entry for a repeated one; empty for a blank entry |

```json
{
  "kind": "kind_check", "path": "/categories", "line": 4, "column": 5,
  "code": "schema/unknown",
  "detail": { "reason": "undeclared_category", "category": "pass",
              "property": "types.run.count", "namespace_file": "/work/run.yaml", "certain": true },
  "location": { "file": "/work/library.yaml", "line": 4, "column": 23 },
  "related": [{ "message": "the namespace's `categories:` list",
                "file": "/work/run.yaml", "line": 4, "column": 5, "span": { "start": 54, "end": 60 } }],
  "...": "..."
}
```

Match on `code` and `detail.reason`, never on `message`. An entry that is not
text at all, such as `- 5`, is an ordinary type problem at that entry, with
none of these fields.

### Schema templates

A schema whose definitions hold `{{ … }}` [slots](../topics/schemas/schema-slots.md)
(Claudine's sandboxing schema loads its `os` list from `os.yaml`) is always resolved
before anything is judged, whether the argument is the schema file or a document under
it. Both go through the same read approval:

- **A schema file argument** has its shape checked, then every slot it holds is
  resolved exactly as a document naming the file would resolve it, and the resolved
  schema is checked: a template type's returned definition, the imports that
  definition brings, and its suffix. A definition that is not a type, a data file that
  is gone, or a read nobody approved makes the check unavailable (`error: slots`,
  exit 1); the file is never reported valid as written.
- **A document** under the template is checked against the resolved schema. A
  `<prop>=<value>` assignment is converted by the resolved type, so `label=123` under a
  slot that returns `alphanumeric` arrives as the text `123`; when the template does not
  resolve, the assignment is never judged and the check is unavailable. A file
  your `permissions.file-read` pre-approves is read without asking (see
  [How a file read is decided](../topics/schemas/schema-slots.md#how-a-file-read-is-decided)). On a
  terminal, every other read whose target is written in the slot is asked about in one
  batch, just before that document's schema resolves, with the numbered prompt
  `md compose` shows (see [Prompts](../topics/schemas/schema-slots.md#prompts)); a read
  whose target is computed is asked about when its slot evaluates. An answer holds for
  every later file in the run. A data output never asks, and neither does a run without
  a terminal. A read nobody approved makes the file's check unavailable, so the run
  exits 1:

```json
{
  "file": "provider.md",
  "valid": false,
  "schema": null,
  "error": "slots",
  "message": "the schema's slots could not be resolved: …",
  "problems": [],
  "diagnostics": [{ "code": "schema/not-approved/non-interactive", "...": "..." }],
  "grants_needed": [
    { "kind": "file", "target": "/repo/claudine/docs/os.yaml", "scope": "once" },
    { "kind": "file", "target": "/repo/claudine/docs/os.yaml", "scope": "persisted" }
  ]
}
```

Adding an entry that matches `/repo/claudine/docs/os.yaml` to `permissions.file-read`
(for example `&claudine/docs/os.yaml` in your `~/.darkmatter.yaml`) approves the read in
every later run, as choosing "Always allow this file" at the prompt does; see
[What a slot may read](../topics/schemas/schema-slots.md#what-a-slot-may-read).
`md schema validate` takes no `--allow host=HOST`, so a slot's URL read needs
`permissions.network: allow` or an answer for this run here (see
[Schema slot reads](./policy.md#schema-slot-reads)).

In a formatted output, the file's row says its slots did not resolve, and each
slot problem is a [log entry](../errors/README.md#log-entries) under it. Here the
slot on line 3 of `provider.md` loads a data file that does not exist:

```text
$ md schema validate provider.md
- ✗ the document provider.md could not be checked: its schema's slots did not resolve:

    ■ Error: Missing File for Transclusion: ./data/gone.yaml (transclude/missing-file)
    ┃
    ┃ No file exists at `./data/gone.yaml`, which `load_data()` reads. Create the file, or correct the reference.
    ┃
    ┃ provider.md
```

## `md schema detect`

Infers a SimplifiedSchema from one or more documents' frontmatter. Use it to start a
schema from documents you already have.

To write a schema file, ask for the `yaml` output:

```sh
md schema detect a.md --output yaml > schema.yaml
md schema detect a.md b.md --merge --output yaml > schema.yaml
```

| `--output` | Prints |
|---|---|
| `terminal` (default) | the schema as a YAML code block, highlighted on a color terminal |
| `plain`, `markdown`, `markdown-plus` | the same YAML as a fenced ` ```yaml ` block |
| `html` | the same block as HTML |
| `yaml` | the SimplifiedSchema YAML, bare, with no comment header |
| `json`, `json5`, `toml` | the same SimplifiedSchema, in that format |
| `json-schema` | the schema as JSON Schema Draft 2020-12, a value only this command accepts |

The default is a fenced block, because `terminal` falls back to `plain` on a pipe, so
a plain redirect does not produce a loadable schema:

````text
$ md schema detect a.md
```yaml
$schema:
  title: string
  count: number(integer)
  tags: string[]
```

$ md schema detect a.md --output yaml
$schema:
  title: string
  count: number(integer)
  tags: string[]
````

**Several files.** `--merge` combines them into one schema, widening types that
disagree and marking a property required only when it appears in every file. Without
`--merge`, each file keeps its own schema: a data output is
`{ "files": [{ "file", "schema" }] }`, so that form is not itself a loadable schema,
and a formatted output separates them with `# --- a.md ---` comment lines.

**Failures and warnings.** A clean single or merged result is the bare schema. A run
with a warning or a failure wraps it, as `{ "outcome", "diagnostics", "value" }`, with
`value: null` on failure. See [Data Contracts](./data-contracts.md#other-commands).

## `md schema triggers`

Explains schema-trigger discovery for a document: the roots searched, in order,
envelopes shadowed by a nearer root, triggers skipped as invalid, the registered
host that identifies the document, and which triggers matched. See
[Schema Triggers](../topics/schemas/schema-triggers.md) and
[Host Registration](../topics/host-registration.md).

```text
$ md schema triggers notes.md
Document: /work/notes.md
Schema roots (search order):
1. SCHEMAS_DIR: unset
2. package root: none (the document is not in a package)
3. package-area root: none (the document is not in a package area)
4. file tree root: /work/schemas (absent)
5. home: /Users/me/schemas (absent)
Shadowed envelopes:
- none
Skipped invalid triggers:
- none
Registered host:
- none
Triggers:
- none
```

When a [registered host](../topics/host-registration.md) identifies the document,
the "Registered host" section names it, its version, the manifest it was loaded
from, and its content revision, then lists each of the host's triggers in manifest
order. Those triggers layer below the schema roots' triggers:

```text
Registered host:
- acme 1.2.0 (manifest /Users/me/.acme/darkmatter-host.yaml, revision 5b1c…)
- /Users/me/.acme/schemas/widget.yaml — matched
  - condition 1 — matched
- /Users/me/.acme/schemas/gadget.yaml — not matched
  - condition 1 — defeated: `gadget` is required but absent
```

When two matched triggers of the host
[cannot be layered as one](../topics/host-registration.md#when-two-triggers-declare-one-property),
the section lists both matches and then the conflict, naming both trigger files,
and the run fails with status 1: the same `integration/conflict` that
`md schema validate` and `md compose` refuse the document with. Matching
triggers whose declarations agree report success.

```text
Registered host:
- acme 1.2.0 (manifest /Users/me/.acme/darkmatter-host.yaml, revision 5b1c…)
- /Users/me/.acme/schemas/a.yaml — matched
  - condition 1 — matched
- /Users/me/.acme/schemas/b.yaml — matched
  - condition 1 — matched
- conflict [integration/conflict]: /Users/me/.acme/schemas/a.yaml and /Users/me/.acme/schemas/b.yaml conflict on agent: their types are incomparable
```

A trigger that declares a `name` is written `name (path)` in the conflict line
(`` `team-agent (/Users/me/.acme/schemas/a.yaml)` ``).

In a data output, `registered.conflict` holds `first`, `second`, their `name`
labels `first_name` and `second_name` (`null` for a trigger without one),
`subject` (the property, `null` for the root rules), and `reason`, and
`diagnostics` holds the
`integration/conflict` error; `outcome` is `failure`. A matched trigger whose
payload is a template is left out of this check, since listing it reads nothing.

A trigger whose payload holds `{{ … }}` slots is listed with
`(payload pending: holds schema slots)`, and its data record has `pending: true`:
it is valid, nothing is read to list or match it, and its slots resolve only when
a document it matches is composed (see
[Schema Slots](../topics/schemas/schema-slots.md#where-slots-may-appear)).

```text
Triggers:
- /work/schemas/sandbox.trigger.yaml — matched (payload pending: holds schema slots)
```

A document outside every repository fails with status 1. A data output has `file`,
`roots`, `shadowed`, `skipped`, `triggers`, `outcome`, and `diagnostics` on every
run, and `registered` (`host`, `version`, `manifest`, `revision`, the host's
`triggers`, and `conflict`), which is `null` when no single registered host identifies the
document; see [`schema-triggers.yaml`](../../cli/schemas/output/schema-triggers.yaml).

## `md schema about`

Prints the SimplifiedSchema language reference: schema shapes, the type vocabulary,
constraints, and what happens to values during validation and compose. It reads no
document and uses no network.

```sh
md schema about                  # a summary
md schema about -v               # with every detail
md schema about --output markdown > schema-language.md
md schema about --output json    # the whole catalog, for a tool
```

A formatted output depends on `-v`: the default is a summary, and `-v` adds the
details. A data output always holds the whole catalog in `sections`, whatever the
verbosity, with `outcome` and `diagnostics`. It paints only on a color terminal; on a
pipe it is plain text with no escape bytes.

The `ctx.*` reference (the Context Variables section) follows the same split:

- **Formatted outputs** (terminal, Markdown, HTML) show it only with `-v`. Each
  category of the built-in `ctx` namespace that has members becomes a `###`
  heading over a flat list, headings in the order of the `categories:` list in
  `darkmatter/registration/ctx.yaml` and members in the order they are declared.
- **Data outputs** (JSON, JSON5, YAML, TOML) always include it, as the section
  whose `id` is `context_variables`. Its `entries` are flat, one per variable,
  in the same order: by category, then by declaration. The category is a detail
  of each entry, not a level of nesting:

```json
{
  "name": "ctx.branch",
  "description": "Current local Git branch name, or null outside a repository or at detached HEAD.",
  "example": null,
  "constraints": [],
  "details": [
    { "name": "type", "value": "string" },
    { "name": "category", "value": "Repository" },
    { "name": "required", "value": "false" }
  ]
}
```

The order is stable but grows as variables are added, so a script finds an
entry by its `name` rather than its position:

```sh
md schema about --output json \
  | jq '.sections[] | select(.id == "context_variables") | .entries[] | select(.name == "ctx.branch")'
```

## Removed spellings

These are usage errors (exit status 2).

| Removed | Use instead |
|---|---|
| `md schema validate --format json` | `md schema validate --output json` |
| `md schema detect --format json` | `md schema detect --output json-schema`, which prints the same JSON Schema |
| `md schema detect --format yaml` | `md schema detect --output yaml` |
