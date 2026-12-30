---
kind: canonical-documentation
---
# Composition Problems

Use this page to decide how to read a failed `md compose`: whether fixing the
problem you see is likely to reveal another, and where each reported position
points. It applies to `md compose` and to library callers. The exact fields of a
data output are in [Data contracts](../cli/data-contracts.md#diagnostics), and the
exit statuses in [Output and width](../cli/output-and-width.md#exit-status).

JSON examples below are diagnostic excerpts showing classification and evidence;
the prepared title, message, and other occurrence fields are omitted. See the
complete record in [Data contracts](../cli/data-contracts.md#diagnostics).

## What stops a run

A run finds problems in **families**. Each family has a *stopping rule*, which
says whether the run keeps looking for more problems of that family after it
finds the first one. It tells you what to expect after a fix: a references report
is the whole list, while an expression error may have another behind it.

| Family | Stopping rule | What you see |
| --- | --- | --- |
| Setters | The run stops at the first setter that cannot be applied | One `command/malformed`, `parameters/ambiguous`, `parameters/invalid-type`, `parameters/invalid-value` error, before that document's stages run |
| References | Every problem is collected, then reported together; the checks that do not depend on a reference still run, without running anything | One grouped report, before anything is composed; one [combined report](#a-reference-stop-with-other-findings) when another check also finds something |
| Schema | Every problem in one document is collected, then the run stops | Every problem in that document, none from later documents |
| Transclusion | A fatal failure, such as a cycle, stops the run; a tolerated failure is reported and composition continues | A fatal error, or a notice in the document and a warning |
| Expression | The run stops at the first error it meets, which is not always the earliest in the document | One error |
| Data (`load_data`) | The run stops at the first failure that no explicit `try` recovers, which can come in the reference check before composition; see [Data failures](#data-failures) | One failure: one record, or one per violating value (up to 20) for a contract mismatch |
| Shell | The run stops at the first error | One error |
| Lifecycle | The run stops at the first error, then runs the [cleanup events](../topics/lifecycle/error-handling.md) | One error, plus what cleanup reports |

A warning never stops a run on its own. To make one stop it, name its code with
[`--deny`](../cli/policy.md).

For example, this document has two broken links and an expression that fails.
The first run reports both links, together, because references are checked
before anything is composed. The expression's error appears once they are
fixed; until then the report only notes that the empty-body check could not
run, because the document did not compose:

```md
[one](./missing-one.md)
[two](./missing-two.md)

{{ 1 / 0 }}
```

```text
$ md compose doc.md

doc.md

  ■ Error: Missing File for Link: ./missing-one.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing-one.md`. Create the file, or correct the link.
  ┃
  ┃ doc.md
  ┃
  ┃ ▶ [one](./missing-one.md)
  ┃   ^^^^^^^^^^^^^^^^^^^^^^^
  ┃   [two](./missing-two.md)

  ■ Error: Missing File for Link: ./missing-two.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing-two.md`. Create the file, or correct the link.
  ┃
  ┃ doc.md
  ┃
  ┃   [one](./missing-one.md)
  ┃ ▶ [two](./missing-two.md)
  ┃   ^^^^^^^^^^^^^^^^^^^^^^^
  ┃
  ┃   {{ 1 / 0 }}

  ℹ not checked: empty body (the document did not compose: Invalid Argument Value: division (expression/arguments/invalid-value))

Checked doc.md: 2 errors, 0 warnings, 1 check not run
```

Each problem is one log entry: its severity, title, and code, the message
with the fix, and the place with the line as you wrote it (see
[Error Rendering Conventions](./README.md#log-entries)). Only the reference
check groups its problems under the document that holds them. Every other
family prints its own entry, except where a reference stop combines them, as
described next.

### A reference stop with other findings

When a broken reference stops `md compose`, three checks that do not need the
reference still run, passively: nothing is executed, fetched, or written. They
are the call check (a call that can never succeed), the schema verdict on the
frontmatter, and whether the composed body would be empty. If none of them
finds anything, the run prints the reference report above, unchanged. If one
does, the run prints one report for the document instead, with every finding
in it, and exits 1. Here `notes.md` includes `changes.md` from a block whose
condition is false, and `changes.md` names a file that does not exist:

```md
---
title: Release notes
draft: false
---
::block when="draft"
::file ./changes.md
::end-block
```

```md
::file ./missing.md
```

```text
$ md compose notes.md

notes.md

  ■ Error: Missing File for Transclusion: ./missing.md (transclude/missing-file)
  ┃
  ┃ No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.
  ┃
  ┃ changes.md
  ┃
  ┃ ▶ ::file ./missing.md
  ┃   ^^^^^^^^^^^^^^^^^^^
  ┃
  ┃ included from notes.md

  ■ Warning: Empty Document Body (body/empty)
  ┃
  ┃ The body would be empty, so there is nothing to render or send.
  ┃
  ┃ Every block was left out because its condition was false:
  ┃
  ┃ - `draft`
  ┃
  ┃ Supply values that make a condition true, or add text outside the conditional blocks.
  ┃
  ┃ notes.md
  ┃
  ┃ ▶ ::block when="draft"
  ┃   ^
  ┃   ::file ./changes.md
  ┃   ::end-block

Checked notes.md: 1 error, 1 warning
```

The error is found even though the block is excluded. Before anything runs,
compose walks every child that exists, whatever its condition, to collect
its shell commands for approval, and that walk reads `changes.md` and finds
its broken reference. A guarded inclusion, one with its own `when=` or inside
a `::block when=…`, a `::filter`, or a `::map` with a selection, is otherwise
read only when composition reaches it with every guard holding. So had the
block named `./missing.md` directly, nothing would read it: the run would
print only the `body/empty` warning and exit 0.

A check that could not be decided is listed as `not checked` with its reason,
and counted in the closing line. For example, a condition that reads a
command's output (`draft: $(echo false)`) is not known until the document runs,
so the empty-body check is not run. A call refusal stops the schema and
empty-body checks; both are listed as not checked. An expression that fails
only when it is evaluated, such as `{{ 1 / 0 }}`, belongs to none of these
checks: it only leaves the empty body not checked, as in the example at the
top of this section.

The full output, and the same report in `--output json`, are in
[`md compose`](../cli/compose.md#the-combined-report).

### An empty body warns

A document that composes to an empty body is reported with the warning
`body/empty`. If false conditions excluded the entire body, the
warning points to the first excluded block at its authored position. If
other content also rendered empty, the warning names the file and suggests
adding text to the body, `prologue:`, or `epilogue:`. For example, when an
empty body has a prologue that rendered to nothing, write text in the
prologue or add it to the body. Add `--deny body/empty` to make
this warning fail the command.

`md validate refs --fail-fast` and the library's `fail_fast` option stop reference
checking at the first error. `md compose` always collects them.

## Data failures

A [`load_data`](../functions/load-data.md) call that fails stops the command,
unless an explicit [`try`](../functions/try.md) recovers it.
This section covers when that happens, which surrounding constructs pass the
failure on, what an explicit recovery reports, why a failure can stop the
run before composition starts, and how a loaded value that fails its
property's schema differs. The codes and fields of the failure are in
[Data errors](../cli/data-contracts.md#data-errors).

### An unguarded data failure is never recovered

Outside a `try`, no partial value stands in for data that did not load, and
nothing turns the failure into a warning:

- **Nothing later in the document runs.** No later expression, directive, or
  `::shell` command runs, and no document is written. The lifecycle's
  [cleanup events](../topics/lifecycle/error-handling.md) run as for any other
  failure.
- **`||` and the ternary do not absorb it.** `load_data("servers.yaml", "string[]") || []`
  fails when the file is missing; it does not yield `[]`. A ternary skips the call
  only when its condition sends it to the other branch, which is how an optional
  file is written:

  ```md
  {{ file_exists("servers.yaml") ? load_data("servers.yaml", "string[]") : [] }}
  ```

  The guard skips a missing file. It does not hide a malformed one: when the file
  exists, the call runs and its failure stops the command.
- **Every surface passes it on.** A failure inside a callback (`map(items, i => load_data(…))`),
  a `::map` or `::filter` body, frontmatter interpolation, a `::block` condition,
  or nested composition (`as_markdown(…)`) stops the command with its own
  `data/*` classification, located at the start of the `{{ … }}` interpolation that
  holds the call (a condition's failure at its directive). A failure inside a repeated body also carries its
  [iteration frame in `trail`](../cli/data-contracts.md#failures-inside-map-and-filter-bodies).

### What an explicit `try` reports

`try(expr, fallback)` returns its fallback when `expr` fails with a
*recoverable* read failure: a missing or unreadable file, a malformed file or
one that breaks its contract, or an allowed remote read that fails in transport.
Every other failure, such as an unsupported format, a denied host, or a failure
inside nested composition, still stops the run as above. Which causes are
recoverable is listed in
[Recovering from read failures](../topics/darkmatter-expressions.md#recovering-from-read-failures).

```md
{{ as_json(try(load_data("optional.yaml", "string[]"), [])) }}
```

With no `optional.yaml`, this composes `[]` and the run succeeds. What the run
reports follows from that:

- **A recovered cause is not reported.** It produces no error and no warning,
  neither in a terminal nor in the `--output json` envelope, whose
  `diagnostics` stays empty.
- **Other warnings are unaffected.** A warning raised elsewhere, including one
  inside the same `try` such as an undeclared property, is still reported, and
  naming its code with [`--deny`](../cli/policy.md) still stops the run.
- **A failing fallback is reported normally.** `try` does not catch its own
  fallback's failure. That failure keeps its own code, is located at the start
  of the `{{ … }}` interpolation that holds it, and keeps any iteration frame in `trail`
  when it happens inside a repeated directive body. The recovered cause leaves no trace in the
  record.

### It can stop the run in the reference check

`md compose` checks a file's references before composing it, and to do that it
prepares each document, which evaluates its expressions, transcluded documents
included. A data failure the check can prove on its own stops the command
there: composition never starts, the data output's `summary` is `null`, and its
`read_set` still lists the data file.
A recoverable failure inside a `try` does not stop it: the check takes the
fallback and continues, as composition will.

```mermaid
flowchart LR
    R[reference check] -->|data failure proven| X[stop: one failure, summary null]
    R -->|URL, or computed as that is not type syntax| C[composition]
    R -->|no failure| C
    C -->|any load_data failure| Y[stop: one failure]
    C --> D[document]
```

For example, `doc.md` holds the line `::file ./child.md`, and `child.md` loads a
JSON file that ends early (`bad.json` is `{"a": 1,`):

```md
{{ load_data("bad.json", "unknown[]") }}
```

The reference check fails on the child's data, and the record names the child
as its `location`:

```json
{
  "code": "data/malformed",
  "location": {
    "file": "/work/child.md",
    "line": 1,
    "column": 1
  },
  "detail": {
    "data_location": {
      "file": "/work/bad.json",
      "line": 2,
      "column": 1
    }
  }
}
```

The check proves every local `data/*` failure, a missing or unreadable data file,
and a contract that names a missing import or an unknown type. It leaves two
cases to composition, which reports them in the same way:

- **A URL.** The reference check does not fetch remote data, so a
  `load_data("https://…", …)` call is first tried, and fails if it is going to,
  during composition.
- **A computed `as` that is not type syntax**, such as a frontmatter value
  `"string[("`. A computed `as` that parses but is not a container
  (`"string"`) is proven in the check.

### A loaded value that fails its property's schema

A `load_data` call without `as` succeeds on any well-formed file, and the
schema of the frontmatter property that stores the result judges the value
afterward. A mismatch there is a **schema** problem, not a data failure: it
follows the schema family's stopping rule (every problem in the document is
collected), uses a `parameters/*` classification, and `try` around the call does not
recover it, because the call itself succeeded.

Such a problem has two locations when the value came straight from the file:

```md
---
$schema:
    direct: "{ name: string(required), age: number }[]"
direct: "{{ load_data('data.yaml') }}"
---
```

| Location | Where it points |
| --- | --- |
| `location` | the `{{` of the property's expression in the document (here line 4, column 10), not the property's key |
| `data_location` | the failing value in the data file, such as `data.yaml` line 4, column 8, pointer `/1/age` |

`data_location` appears for the call itself, the call in parentheses, and a
conditional whose selected arm is the call. A value built from the data, by
a callback, a spread, `try`, or `||`, has `location` alone. The record fields
are in [Destination schema failures](../cli/data-contracts.md#destination-schema-failures).

## Every problem names its fix

Each problem's message ends its opening paragraph with one next step, and the
step is part of the message, not a separate line. It is the same text
everywhere the problem appears: the body of the log entry, the `message`
field of `--output json`, the editor's hover, and the warning a recovered
failure becomes (`md compose` recovering a missing target, a lifecycle's
earlier warnings, a policy stop from `--deny`, a host's dry run such as
`claudine sequence --dry-run`, and the warning `claudine compose` prints
during a real run). A log entry has no separate `hint:` line.

The message is written in the event's template, which chooses its sentences
from the typed facts in `detail`, so the same code reads differently for
what you wrote:

| You wrote | What the message says |
| --- | --- |
| `::file ./notes.md`, and the file is missing | No file exists at `./notes.md`, which `::file` names. Create the file, or correct the reference. |
| `::file ./note*.md` | the same, and: A file reference reads `*`, `?`, and `[` literally. To include a set of files, use `::file-links`, which accepts a glob. |

A recovery that makes the usual step pointless selects a different sentence
the same way. A shell command that timed out under `--allow shell-timeout`
keeps running documents working, and its message says how to give the
command more time: a `::timeout:<seconds>` suffix on a `::shell` line or
`$( … )` value, `timeout=<seconds>` on a `::shell-block`, or the run's shell
timeout.

A section key that holds neither a string nor a list (`prologue:` with no
value) is fixed in that key: "write `prologue:` as a string (a file
reference or inline text) or a list of strings, or write `prologue: []`
(or remove the key) to include nothing". The event is
`parameters/invalid-type` with `detail.reason: section_shape` and the key in
`detail.property`, and its message gives the same `prologue: []` remedy. A
body that composes empty asks
for text after the frontmatter; a Claudine prompt file's empty body names
the prompt file.

To act on a problem in a script, read its `code` and `detail`; the `message`
is for the person reading the report and its wording can change.

## How a problem is located

In a data output, a problem's `location` says where to look. Its positions are always
**authored**: they point at the file as you wrote it, not at the text composition
was working on, so you can jump straight to them. Here `shared/intro.md` has a
broken `::code` target on line 9, and `types.md` pulled it in on line 8:

```json
{
  "code": "transclude/missing-file",
  "location": {
    "file": "/work/repo/shared/intro.md",
    "line": 9,
    "column": 1,
    "section": "getting-started"
  },
  "trail": [
    {
      "frame": "included",
      "file": "/work/repo/types.md",
      "line": 8
    }
  ],
  "detail": {
    "reason": "file not found",
    "reference": "./examples/basic.rs",
    "failure": "no-match",
    "property": "::code"
  }
}
```

| Field | Meaning |
| --- | --- |
| `location.line`, `location.column` | The authored position. Both are 1-based and count the complete file, frontmatter included. For a reference, the column counts characters rather than bytes, and CRLF line endings do not change either number. A `prologue:` or `epilogue:` reference reports its own value, so each entry of a list has its own position: in `prologue: [./a.md, ./b.md]`, `./b.md` is at column 20, and an entry on a later line of a multi-line list is on that line. Omitted when no position is proven: the document has no authored positions (built in memory or fetched from a URL), or the producer knows only the file. Never a placeholder. |
| display-only inserted-source evidence | `true` when an expression, a shell step, or a `replace:` value wrote the reference. It has no authored text of its own, so `line` and `column` name the construct that wrote it: the `{{ … }}`, the `$( … )`, or the replaced key. |
| `location.section` | The composed anchor slug of the innermost heading at or before the problem. `# Intro {{ title }}` with `title: Root` gives `intro-root`, the anchor that exists in the composed document. |
| `detail.reference`, `detail.construct`, `detail.failure` | Resolver evidence for a reference problem or file-reading expression: the reference as written, the construct that wrote it, and the [failure class](./file-reference-failures.md), each where available. A missing file also carries `detail.base`, `detail.resolved`, `detail.searched`, and `detail.suggestions` when the resolver established them. For a missing file read by `frontmatter()`, the code is `transclude/missing-file`, `detail.name` is `frontmatter`, and the failure class is `no-match`. |
| `trail` | Ordered context from the outside in. An inclusion frame can carry the including `file` and its authored `line`. A repeated body adds an iteration frame with its collection and original item label. |

A required property that has no value (`parameters/missing`) has no text of its
own to point at, so it is placed at what the document did write about it. When
the document's inline `$schema` declares the property, that declaration is the
location, with a line and no column:

```yaml
---
agent: goose
$schema:
  topic: string(required)   # ← doc.md:4
---
```

When the schema is declared in another file (`$schema: ./shape.yaml`, or a
trigger) and the property belongs inside a mapping the document wrote, the
location is that mapping's key (`cfg:` for a missing `cfg.name`). Otherwise
`location` names the file alone. It is never the first line of the frontmatter.

When a problem's position cannot be proven, `location` still names the file, when known and omits unproven coordinates. A line counted in text a stage rewrote is never published as
authored. A command `md compose` refuses before anything runs (its pre-flight approval
check) is placed like any other problem: a `::shell` line at the directive's
opener, a `::shell-block` command at its own line, and a `$( … )` frontmatter
command at its key's line with no column, each in the file that wrote it, which
may be a transcluded child. When that position cannot be proven (a stage wrote
the command, or a lifecycle action holds it), `location` names the file alone:

```json
{
  "code": "shell/not-approved/non-interactive",
  "type": "shell",
  "subtype": "not-approved",
  "kind": "non-interactive",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/notes.md",
    "line": 7,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {}
}
```

A `::shell-block` that same check cannot read is placed the same way. Here `echo "open` on line 10 has
no closing quote:

```json
{
  "code": "shell/malformed",
  "type": "shell",
  "subtype": "malformed",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/notes.md",
    "line": 10,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {}
}
```

A `::shell` command that fails while the document composes (a program that is not
installed, a refused approval, a non-zero exit) is placed at its directive, even
after a false `::block` above it removed lines from the body:

```json
{
  "code": "shell/failed",
  "type": "shell",
  "subtype": "failed",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/notes.md",
    "line": 11,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {}
}
```

What each family reports:

| Problem | `location` |
| --- | --- |
| A schema problem | the file, at its [location](../topics/schemas/definition.md#problem-locations) when it has one; a schema that could not be prepared has the file alone; for a property whose whole value is one `{{ … }}` expression, the expression, with a [`data_location`](#a-loaded-value-that-fails-its-propertys-schema) when the value came straight from a `load_data` call |
| A `load_data` failure | the start of the `{{ … }}` interpolation that holds the call; its `as` argument for a contract the call check rejects; its options argument for options the call check rejects; a position inside the data file is in [`data_location`](../cli/data-contracts.md#data-location) |
| A `when=` condition on `::block` or `::file` that fails or warns | the directive's opener, unless a stage rewrote it (then the file alone) |
| A `$( … )` frontmatter command | the file and the line of its key; the column is `null`. A [supplied](#a-value-the-document-did-not-write) value has the file alone |
| A `::file`, `::code`, `::url`, or `::shell` directive that does not parse | the directive's opener in the file as written; the file alone when a stage wrote the opener or the body no longer matches the file |
| A `::shell` command, or a `::shell-block` command, that fails while composing | the `::shell` directive's opener, or the block command's own line; also when the pre-flight approval check refuses it, in the file that wrote it, which may be a child rather than the named document; the file alone when its position cannot be proven |
| A malformed `::block`, an `::end-block` with no opener, or a `::block` or `::shell-block` with no `::end-block` | the marker's line in the file as written; the file alone when its position cannot be proven |
| A `prologue:` or `epilogue:` that is not a string or a list of strings (code `directive/invalid-option`, `directive/malformed`, `directive/unclosed`, `directive/unopened`, with a message naming the section's own fix: a string, a list of strings, or `[]`) | the file and the line of its key; the column is `null`. A value a caller supplied (`--set`, a `key=value` setter, a lifecycle `set`, a Claudine task's `with:`) is reported at the file alone, and the message names the supplier. An inline prompt's section is reported in the file that wrote the frontmatter |
| A `::file`, `::code`, `::url`, `prologue:`, or `epilogue:` whose target is invalid (a bare `@`), refused by its directive (a `::file`, `prologue:`, or `epilogue:` file that is not Markdown, a `::url` that is not an absolute URL), missing, unreadable, or refused by the network policy | the directive's opener, or the value (each list entry its own), in the file that wrote it, which may be a child rather than the named document; when a caller supplied the value instead (`--set`, a `key=value` setter, `--state` filling a key the document left out, a lifecycle `initialize` `set`, a Claudine task's `with:`), never the document's displaced value: the file alone, with the message ending `(the value came from …)` naming the supplier; the same from composition, its pre-flight check, `md graph`, and `md validate refs`, on the warning when a `::file` tolerates a child's failure, and on the warning, under the same code, when composition leaves the inclusion out instead (an absent target with `--allow missing-transclusions`, or any of these in a document that sets `ignore_invalid: true`); the file alone when its position cannot be proven |
| A `::shell-block` with an invalid option, or a block command that does not parse | the opener's line (an option) or the command's line in the file that holds the block, which may be a child rather than the named document, also when the pre-flight approval check finds it; the file alone when its position cannot be proven |
| A transclusion cycle | the document holding the directive that closes the cycle, which may be a child rather than the named document |
| A `::toc-linking` or `::file-links` directive that fails, or whose failure a `::file` tolerated as a warning | the directive's opener in the file that holds it, which may be a child rather than the named document; the file alone when its position cannot be proven. A `::toc-linking` target it selected that cannot be read (the typed cause classification, a warning when composing) is placed there too, and its message names the selected file |
| An undeclared property | the file and the line of its first read (for a read in frontmatter, its key's line; the file alone for a read in a [supplied](#a-value-the-document-did-not-write) value); the column is `null` |
| Another warning | the document that reported it |
| Any other failure that holds no file, such as a caller's `--set` value that could not bind | the document named on the command line |
| A schema problem, or near-miss key advice, on a value a `key.path=value` setter supplied | the file, with a `null` line and column; the message names the setter, because the value was never at the on-disk scalar; the event sends `via: setter` and `setter_argument` |
| A schema problem, or near-miss key advice, on a value [another supplier](#a-value-the-document-did-not-write) wrote | the file, with a `null` line and column; the message ends `(the value came from …)`; the event names the supplier as the `via` token, and its `validator_message` never carries that clause |
| A `command/malformed`, `parameters/ambiguous`, `parameters/invalid-type`, `parameters/invalid-value` setter that cannot be applied | `null`, whatever the document; the message names the argument, its path, and the document a path could not reach |

A value on the command line was never in a file, so neither form points into one.
Both name your argument in `detail.value`, and `detail.reason` says what went
wrong as a token, so you can tell which setter to fix (records abridged):

```text
$ md compose doc.md items.9=z --output json
"code": "parameters/invalid-value",
"detail": { "reason": "index_out_of_range", "property": "items.9", "value": "items.9=z", "length": 2, "via": "setter", "file": "/work/doc.md" },
"location": null

$ md compose doc.md count=abc --output json
"code": "parameters/invalid-type",
"detail": { "reason": "type_mismatch", "value": "count=abc", "via": "setter", "validator_message": "\"abc\" is not of type \"number\"" },
"location": { "file": "doc.md" }
```

The message is written from those facts: the first says the setter path
names a list position past the end of a list that holds 2 items, and the
second quotes the validator and names `count=abc`.

Apart from `command/malformed`, `parameters/ambiguous`, `parameters/invalid-type`, `parameters/invalid-value`, `location` is omitted when no file is known: input read from stdin or built in
memory, or a lifecycle `error:` step, whose message is the author's own text.

### A value the document did not write

A caller can replace a frontmatter value the document writes: with `--set`, a
`key=value` setter, `--state` (which fills only a key the document leaves out
or sets to `null`), an `initialize` stack's `set` action, or, in Claudine, a
task's `with:` or a `proxy.with:`. A problem with that value never points at
the line it replaced. It names the file alone, and its message or error block
says who supplied the value. Given a `doc.md` with `$schema: { count: number }`
and `count: 3`:

```text
$ md compose doc.md --set '{"count":"abc"}' --output json
"code": "parameters/invalid-type",
"detail": { "reason": "type_mismatch", "property": "/count", "via": "caller", "validator_message": "\"abc\" is not of type \"number\"" },
"location": { "file": "doc.md" }
```

Without the override, the same value written in `doc.md` is reported at its
line and column. A failure of a supplied frontmatter command or expression is
likewise reported without a line.

### Telling directive failures apart

Every failure has its own code and, in `detail.reason`, a token that names
what went wrong, so a script branches on those and never on the message. A
`::toc-linking` or `::file-links` directive reports what was wrong with it:
a level outside `h1`–`h6` is `directive/invalid-option` with
`detail.reason: invalid_level`, and a `--depth` that is not a number is
`directive/invalid-option` with `invalid_depth`. `detail.option` names the
option and `detail.value` the value as written. The full list of codes is in
[Data contracts](../cli/data-contracts.md#codes).

```md
::toc-linking ./guide.md level=h9
```

```json
{
  "code": "directive/invalid-option",
  "type": "directive",
  "subtype": "invalid-option",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/doc.md",
    "line": 3,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "invalid_level",
    "option": "level",
    "value": "h9",
    "directive": "toc-linking",
    "certain": true
  }
}
```

A CI step that explains a bad level or depth but stops on anything else can
read the code and the reason from the data output:

```sh
md compose doc.md --output json > result.json || {
    first='.diagnostics[0] | .code + " " + (.detail.reason // "")'
    case "$(jq -r "$first" result.json)" in
        "directive/invalid-option invalid_level") echo "use a level from h1 to h6 in ::toc-linking" ;;
        "directive/invalid-option invalid_depth") echo "give ::file-links --depth a whole number" ;;
        *) jq -r '.diagnostics[0].message' result.json ;;
    esac
    exit 1
}
```

`md validate refs` and `md graph` report the same codes for the same
directives.

Some of these failures do not stop `md compose`. A `::toc-linking` whose
`filter=` does not compile, or a `::file-links` whose glob is invalid, whose
`--dir` is missing, is a file, or cannot be read, or that sits in text read
from stdin, is left out of the document, and composition continues. The
failure is still reported, as a `warning`, under the same code it has when it
stops a run, so the script above works for both:

```md
::file-links ./notes/[.md
```

```json
{
  "code": "directive/invalid-option",
  "type": "directive",
  "subtype": "invalid-option",
  "severity": "warn",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/doc.md",
    "line": 3,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "invalid_glob",
    "parser_message": "unclosed character class; missing ']'",
    "reference": "./notes/[.md",
    "option": "glob",
    "directive": "file-links",
    "certain": true
  }
}
```

`detail.parser_message` quotes the glob parser in its own words.

To make such a failure stop the run instead, deny its code:
`md compose doc.md --deny directive/invalid-option --deny directive/not-allowed`. See
[Policy](../cli/policy.md#diagnostics---deny).

A directive's line is always its line in the file as you wrote it. The
frontmatter header and a `::block` that composition removes do not shift it:
here the bad `::file` is reported at line 7 by `md compose`, `md graph`, and
`md validate refs` alike, although it is the third line of the body and the
block before it is dropped.

```md
---
title: Notes
---
::block when="false"
draft
::end-block
::file
```

```json
{
  "code": "directive/malformed",
  "type": "directive",
  "subtype": "malformed",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/doc.md",
    "line": 7,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "parse_directive",
    "parser_message": "Expected value, found end of directive",
    "certain": true
  }
}
```

When Darkmatter cannot prove where the directive was written (a stage wrote
it, or a caller changed the text after loading the file), the message names
no line and `location.line` is `null`.

A directive that parses but names a target that cannot be used is reported at
the same place: the record's `location` holds its line and column, and the entry
shows the directive.
Here `nested.md`, which `doc.md` includes, writes `::file @` on line 7, and a
bare `@` names no file:

```json
{
  "code": "transclude/malformed-path",
  "type": "transclude",
  "subtype": "malformed-path",
  "severity": "error",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/nested.md",
    "line": 7,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "invalid_syntax",
    "failure": "invalid-reference",
    "certain": true
  }
}
```

A `prologue: "@"` on line 3 is reported at its value, `line: 3` and
`column: 11`. A target that does not exist keeps
`transclude/missing`, `transclude/missing-file`, at the same place.

When a caller supplies the value, the document's own line no longer holds it.
`md compose doc.md --set '{"prologue":"./clip.md"}'` over a document that
writes `prologue: ./old.md` reports the missing `./clip.md` at the file alone,
never at the `./old.md` it replaced, and names who supplied it:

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
    "file": "/work/repo/doc.md"
  },
  "trail": [],
  "related": [],
  "detail": {}
}
```

Remove the override and the same missing target is the document's again,
reported at its value. Other suppliers are named the same way: a `key=value`
setter, the `initialize` stack's `set` action, the composition state
(`--state`, when it fills a value the document left out), the including
document (for a value a `::file` child inherits), and, in Claudine, the
task's `with.prologue`.

This holds for a value filled inside a mapping the document wrote, too. With
`meta: {label: x}` in the document,
`md compose doc.md --state '{"meta":{"qty":"abc"}}'` reports a wrong
`meta.qty` at the file alone and names `--state`; a wrong `meta.qty` the
document writes is reported at its line. A warning about a value read anywhere
under such a mapping gives no line.

When composition leaves such an inclusion out instead of failing (a missing
`::code ./gone.rs` on line 6 under `--allow missing-transclusions`, or a
`::file ./notes.txt` in a document that sets `ignore_invalid: true`), its
warning has the code, the place, and the message the failure would have had. A missing target's warning also keeps what the reference
check knows about it:

```json
{
  "code": "transclude/missing-file",
  "type": "transclude",
  "subtype": "missing-file",
  "severity": "warn",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/doc.md",
    "line": 6,
    "column": 1
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "file not found",
    "construct": "::code",
    "reference": "./gone.rs",
    "failure": "no-match",
    "base": "/work/repo",
    "resolved": "/work/repo/gone.rs"
  }
}
```

`md compose` checks references before it composes, so for a named file it
reports that miss once, as its reference-check record. You see the
composition warning above where only composition can report the miss, such as
a document read from stdin (with a `null` `location`) or a host's dry run.

In a terminal, the entry for such a failure names the file, with the directive's
line marked under it:

```text
$ md compose doc.md

■ Error: Malformed Path for Transclusion (transclude/malformed-path)
┃
┃ The reference cannot name a file.
┃
┃ Its syntax is not a file reference. Write a relative path such as `./notes.md`, a repository path such as `/docs/notes.md`, or another supported reference form.
┃
┃ nested.md
┃
┃   b
┃
┃ ▶ ::file @
┃   ^
```

A link or image is not an inclusion: an invalid target such as `[setup](@)`
does not stop the reference check part-way. The check reports it as a broken
reference at the link, code `link/malformed`, beside
every other broken reference it finds, and
`md compose` then fails with status 1, as it does for a missing link target.

Reference graphs keep a second set of numbers. `ReferenceOrigin::line` and `span`
count lines in the prepared body, after frontmatter removal and expansion, because
code that walks the graph works on that text. No report or data output shows them.

### Headings pushed past H6

Markdown has six heading levels. When a heading would have to move deeper
than H6, Darkmatter reports it under a code of its own, so a script can tell
it apart from every other problem.

A `::file` child's headings are shifted to sit under the heading before the
directive. A child heading that would land past H6 is written as bold text
instead, and composition continues with a `warning`:

```md
###### Setup

::file ./steps.md
```

Here `steps.md` starts with `## Steps` and has a `### Details` heading.
`## Steps` becomes `###### Steps`, and `### Details`, which would become
H7, becomes `**Details**`:

```json
{
  "code": "heading/invalid-value",
  "type": "heading",
  "subtype": "invalid-value",
  "severity": "warn",
  "at": "2026-11-30T09:34:00Z",
  "origin": "author",
  "disposition": "correctable",
  "location": {
    "file": "/work/repo/doc.md"
  },
  "trail": [],
  "related": [],
  "detail": {
    "reason": "transclusion_overflow",
    "name": "Details",
    "would_become": 7,
    "certain": true
  }
}
```

`detail.name` is the heading's text and `detail.would_become` the level it
would have had. The line in the message is the heading's line in `steps.md`; `location` names
the composed document, with no line, because the bold text is not where the
author wrote the heading. To stop the run instead, deny the code:
`md compose doc.md --deny heading/invalid-value`.

The library's `Markdown::normalize` and `Markdown::relevel` return a
`NormalizationError` when a target level would push a heading past H6.
`error_diagnostics` reports it as `heading/invalid-value` with
`detail.reason: level_overflow`. A heading structure rule that failed is
`heading/conflict` with `multiple_h1`, or `heading/invalid-value` with
`hierarchy_violation` or `skipped_level`; `detail.level` is the heading's
level and `detail.root_level` or `detail.previous_level` the level it is
measured against. A caller branches on the code and the reason, never on the
message:

```rust
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::{HeadingLevel, Markdown};

let doc = Markdown::from("#### Four\n\n###### Six\n".to_string());
let error = doc.relevel(HeadingLevel::H5).unwrap_err();
assert_eq!(error_diagnostics(&error)[0].code, "heading/invalid-value");
```
