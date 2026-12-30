---
kind: canonical-documentation
---
# The Error-Message Standard

Most people who meet a Darkmatter or Claudine error are writing a document: a
prompt, a sequence, a schema. The message is the only thing between them and
a fix. This page is the standard every new or revised error and finding is
written to, in both packages, so that a reader can always answer the same
four questions from the same places. It applies to a log entry in the
terminal, whether alone or in a report such as `md compose`'s
[combined report](../cli/compose.md#the-combined-report) or Claudine's
`--dry-run` report, to an error block, and to the JSON record an entry is
drawn from (see
[Data contracts — Diagnostics](../cli/data-contracts.md#diagnostics)).

## The four parts

Every message states four things:

1. **What failed, in the author's terms.** Name the construct by the word the
   author wrote (`prompt:` of task `metadata`, `::file`), the value as written,
   and the resolved form when there is one.
2. **Where.** The file and the position. Show a position only when it is
   proven to be where the author wrote the construct; otherwise name the file
   alone, and never guess a line.
3. **Why.** The cause that actually applies. A message never lists causes it
   has not established ("missing, or not readable, or excluded by a
   condition"). When one error can have several causes, the cause is carried
   as data and only the one that applies is rendered.
4. **How to fix it.** One concrete next step, specific to this code, written
   in the message by the code's template. A classified entry has no separate
   `hint:` line.

The words come from the code's message template, not from the code that
found the problem; see [The template writes the words](#the-template-writes-the-words).

### An example

A Claudine sequence task names a prompt file that does not exist:

```text
task metadata (sequence[1])

  ■ Error: Sequence Target Is Missing: ./_frontmatter.md (sequence/missing-file)
  ┃
  ┃ The `prompt:` reference `./_frontmatter.md` names no document. Create the
  ┃ document before a real run, or correct the reference.
  ┃
  ┃ renderers/_fleet.yaml
  ┃
  ┃ ▶       prompt: ./_frontmatter.md
  ┃                 ^^^^^^^^^^^^^^^^^
  ┃
  ┃ prompt: ./_frontmatter.md
  ┃ resolved to renderers/_frontmatter.md (relative to renderers/_fleet.yaml)
  ┃ failure: no-match
```

| Part | Where it is |
| --- | --- |
| What | the `prompt:` reference `./_frontmatter.md`, under the subject `task metadata` |
| Where | `renderers/_fleet.yaml`, with the line as written and the value marked; the line and column are only in the JSON record |
| Why | `names no document`, with the path it resolved to and the file it was resolved against; nothing about permissions, because no permission problem was found |
| Fix | the message's last sentence: create the document, or correct the reference |

The same finding as JSON (abridged) keeps each part in its own field, so a
program never has to parse the prose:

```json
{
  "code": "sequence/missing-file",
  "type": "sequence",
  "subtype": "missing-file",
  "severity": "error",
  "title": "Sequence Target Is Missing: ./_frontmatter.md",
  "message": "The `prompt:` reference `./_frontmatter.md` names no document. Create the document before a real run, or correct the reference.",
  "origin": "author",
  "disposition": "correctable",
  "at": "2026-11-30T09:34:00Z",
  "location": { "file": "/work/renderers/_fleet.yaml", "line": 12, "column": 15 },
  "detail": { "reason": "missing_document", "property": "prompt:", "reference": "./_frontmatter.md", "failure": "no-match" },
  "trail": [{ "frame": "task", "label": "metadata", "property": "sequence[1].prompt" }],
  "related": []
}
```

When the position is not proven, the entry names the file alone:

```text
  ■ Error: Missing Parameter: /topic (parameters/missing)
  ┃
  ┃ The schema requires `/topic`, but no value was given for it. Supply a value, or
  ┃ give its declaration a default.
  ┃
  ┃ needs.md
```

## The rules that go with it

### The template writes the words

Each classified code has a Markdown message template (see
[User events — Author and verify a template](./user-events.md#author-and-verify-a-template)).
The producer, the code that detects the problem, supplies facts: a name, a
count, a type, a location, or a reason token such as `action_placement`. The
template's title and body turn those facts into the message, so rewording a
message means editing Markdown, not Rust.

- **No producer prose.** A producer never sends a sentence for the message to
  print: no explanation, remedy, or supporting remark in `reason`, `hint`,
  `notes`, `explanation`, or a field renamed to look like a fact. A reason is
  a token the template chooses wording from, and the wording is selected by
  matching the token, never by matching text. A finding's hint and notes do
  not reach a classified entry, so prose sent that way is simply not shown.
- **Quote outside text as evidence.** Text from outside the tool, or text an
  author wrote, such as an operating-system error, a provider's message, or
  a third-party parser's complaint, is a fact. Declare it under a name that
  says what it is (`os_error`, `provider_message`, `parser_message`,
  `validator_message`, `authored_message`, or `description` for a schema
  author's description) and show it after the template's own explanation.
- **A quotation is never the tool's own sentence.** When Darkmatter's own
  parser, grammar, or validator refuses something, the producer sends the
  rule it broke as a token with its operands (`syntax: unexpected_end`,
  `failure: missing_target`, `rule: stack_type` with `actual_type: number`)
  and the template writes the explanation and the remedy for that token. A
  sentence the tool generated, including a lead-in or a note added around a
  third-party parser's words, never travels under a quotation name. A test
  over the shipped templates lists every sentence-shaped detail field with
  whose words it carries, and fails on a new one.
- **Every declared fact has a reader.** A template declares only the facts
  its producers send, and each one is either read by the title or body or
  listed under `detail-usage` with the reader that needs it (`lifecycle` or
  `report`). See
  [Account for every declared fact](./user-events.md#account-for-every-declared-fact).
- **A remedy belongs to one code.** A closing sentence shared word for word
  by unrelated codes ("Correct the indicated input or its declaration") is a
  defect; write the step that fixes this code's problem.
- **The title names the thing.** When the event knows it, the title names the
  construct involved: "Removed Parameter: pre_checks", not "Removed
  Parameter".
- **Lists come from data.** Several changed settings or problems are a list
  fact rendered with `::map`, one line per item, so none is hidden in a
  summary sentence.
- **The excerpt is placed, not appended.** A template shows the authored
  site with `::code {{ err.location }}` where the message needs it; an entry
  whose template places none shows its location and no source lines. See
  [Excerpts an event message places](./README.md#excerpts-an-event-message-places).
- **A person sees text, a program reads numbers.** Never write a line or column
  number in a template or in a title. An entry names the file and marks the
  authored text; `location.line` and `location.column` in the JSON record and in
  a lifecycle handler's `err.location` are for programs.
- **Machine text is prose only.** The JSON record's `message` and a lifecycle
  handler's `err.message` hold the template's prose, never a source excerpt.
  See [What each reader receives](./user-events.md#what-each-reader-receives).

For example, the template for a resume refused after a refresh lists every
changed setting from typed facts and gives the one remedy that applies:

```text
■ Error: Resume Refused After Launch Settings Changed (lifecycle/not-allowed/resume)
┃
┃ `resume` was refused: the refreshed document no longer matches the session
┃ it would continue, because these launch settings changed:
┃
┃ - the model: `claude-sonnet` became `claude-opus`
┃ - the system prompt
┃
┃ A live session keeps the settings it was opened with, so it cannot continue
┃ under these. Use `retry` instead of `resume` to start a new session with the
┃ refreshed settings.
```

### Nouns come from the construct

The noun in a message is the one for the construct the author wrote, never
the name of the code path that failed. A `prompt:` reference is "the prompt
file", a `sequence:` reference "the sequence file", and a `::file` target a
file "in `::file`", even when the same loader reads all three. Each side
supplies the nouns it owns: Claudine for its task fields (`prompt:`,
`task:`, `group:`, `sequence:`), Darkmatter for its directives and
frontmatter keys. A message that hard-codes a noun such as "external
sequence file" is a defect.

### Context travels as data

The task, key, transclusion, or `::map` item that led to a problem is not
glued onto the front of the message. It rides on the record as typed data:

- the **trail**, outermost first: an `included` frame per transclusion, an
  `iteration` frame per `::map`/`::filter` item, and a task, group or sequence frame per host
  construct, such as a Claudine task (see
  [Trail](../cli/data-contracts.md#trail));
- **related** locations, such as the finding that stopped a later check,
  each with a neutral label ("previous declaration");
- **typed facts** in `detail`, for anything the message must say, such as
  the files on a transclusion cycle as a `chain` list the template renders
  with `::map`.

A report renders that context once, as the heading the entries are grouped
under (`task first → inner (sequence[0])`), or, for an entry on its own, as
an `included from guide.md → part.md` line in its body, so the same
message reads the same wherever it is reached from.

### Severity belongs to the finding

The selected template supplies a default severity; a typed producer can
override it when the existing check requires it. Policy decides whether to
stop independently. The finished event keeps that severity for every reader:

| Severity | Means |
| --- | --- |
| `error` | a proven failure of the run being checked |
| `warn` | an actionable concern, or a problem the real run could still resolve by asking |
| `info` | context, including a check that could not run (`dm.check.not_checked`) |

A message never says "error" when its severity is a warning, and its words
match the verdict: a missing input reads "an interactive run asks for it"
as a warning and "a non-interactive run fails here" as an error.

A caller's policy decides what *blocks*, never what a finding *is*. In
`md compose`, [`--deny`](../cli/policy.md) makes a warning fail the run and
`--allow` recovers a problem, and both leave `severity` as it was (the one
exception, a `style` key made blocking on `md render`, is listed in
[Data contracts — Diagnostics](../cli/data-contracts.md#diagnostics)); a
Claudine dry run exits `2` on any error or warning without changing either.

### Advice is not a failure

Some findings are **advisory**: a typo for an available field
(`wth` on a prompt step, `parameters/unknown`), or a step's own
`agent:` that a Claudine task reads as data rather than as its provider. An
advisory is a warning beside a value that is still accepted. It is never
among a strict validation failure's problems, it never makes a document
invalid, and a run that would otherwise succeed still runs.

### Origins are honest

A value the document did not write is never blamed on the document. When a
value came from a command-line `--set`, a setter, or a host, the message says
where it came from (`The value came from a command-line override (--set), not
from the document.`) and shows no excerpt of the document. In JSON such a
problem names the document with a `null` line and column.

The same honesty decides when an entry shows a source excerpt. A classified
entry shows one only where its template places it, and only when the
producer captured the authored text of that site:

- a captured site shows every line of it, flagged, with the context the
  template asks for (two lines by default) and no line numbers;
- a file with no proven position shows the path alone;
- a value supplied from outside the document, a construct a stage inserted,
  and a position proven only in rewritten text show no excerpt at all.

An excerpt is always text of the file as written, never a line of
rewritten text, so it cannot point at text the author never saw. A
location with no excerpt still appears when the check that found the
problem did not keep the authored line. Claudine's own findings keep it
where they can: the missing prompt file above shows the `prompt:` line of
the sequence file under its location.

### Rendering is separate

The standard decides *what* a message says. How it is laid out (the log
entry every coded finding becomes on a terminal, its excerpt, and the
headings and `not checked` rows a report keeps around it, as well as the
typed error blocks built from `StatusBlock`) is in
[Error Rendering Conventions](./README.md). An excerpt's line number counts
lines of the file as written; a placed excerpt has none, and the line number
appears only in its location.

Write new messages in plain text. Reports print each message literally, so
the backslash in `prompts/\_add.md` appears on screen. The existing
`interpolate/undefined-untyped` or `condition/undefined-untyped` message keeps the path and key escapes
that data consumers already receive.

## How the standard is enforced

Rules that only live in a document decay, so each one has a test that fails
when it is broken:

| Mechanism | Owner | Fails when |
| --- | --- | --- |
| Finding builder: `Diagnostic::actionable(code, severity, message, hint)` takes the hint as a required argument | Darkmatter | a new actionable finding has no fix step |
| Template verifier: `just user-event-catalog --check` and the catalog's L1 tests prepare every message template; `md schema validate` and the editor run the same check on the template being edited | Darkmatter | a template reads an undeclared fact, reads outside `err`, reads a line or column, calls a host or effectful function, uses a directive other than `::block`, `::map`, or `::code`, declares a fact it neither reads nor names in `detail-usage`, or names in `detail-usage` a fact no active producer supplies |
| One catalog per code: each finding code is declared once, in `md compose`'s catalog when `md` emits it, else in the findings catalog | Darkmatter | a finding code is declared in both, or a code `md compose` emits is missing from its catalog |
| Catalog snapshots: every Claudine dry-run code has a fixture, a control that produces nothing, and plain-text and JSON snapshots | Claudine | a code has no snapshot, or a snapshot names no code |
| Site guard: every Claudine `Sequence…` error variant carries its site (file and authored property) | Claudine | a sequence error loses its task and key |
| Noun guard: construct nouns are refused in error texts outside the noun table | Claudine | a message hard-codes a noun |
| Catch-all guard: only listed variants may reach the generic "composition failed" block | Claudine | a new sequence error falls through to it |
| Mapping guard: a preflight report keeps the typed error a lifecycle handler matches on | Claudine | a report changes which `err.*` a `when:` clause sees |

Claudine's guards are described in
[Claudine's error architecture](claudine/docs/topics/error-architecture.md#the-lossy-boundary-audit).

## See also

- [Composition problems](./composition-problems.md): what stops a run, and
  how a problem is located
- [File reference failures](./file-reference-failures.md): the class every
  failed file reference carries
- [Data contracts — Codes](../cli/data-contracts.md#codes): all classified code families and routine notices
