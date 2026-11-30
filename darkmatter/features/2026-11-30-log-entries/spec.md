---
kind: feature
created: 2026-11-30
status: draft-spec
area: darkmatter
needs-rulings: true
reviewed: false
review-iterations: 0
related:
    - 2026-11-30-one-error-renderer
    - 2026-11-22-better-errors-and-dry-run
    - 2026-07-10-logging-refactor
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Log entries: how Darkmatter and Claudine talk to an author

This is the larger design that `2026-11-22-better-errors-and-dry-run` was
meant to be followed by. That spec was intended as a small fix; the design for
how errors and warnings are classified, worded, and shown was deferred to "a
follow-up spec" that was never written. This is that spec.

It is a design record first. It is implemented in small slices, each planned
as its own spec when the one before it closes (see [Slices](#slices)), so
that no single implementation carries the whole design.

## Why

Error quality has been poor, and repeated attempts to improve it have made no
noticeable difference to what an author sees. The causes are structural:

- **Codes describe the implementation, not the mistake.** An author who
  writes `Hello {{ nmae }}` gets `dm.expression.undeclared_property`. `dm`
  means nothing to a Claudine user; "expression" names where the check runs,
  not what the author did; "undeclared property" describes a state, not what
  happened.
- **The category exists only as decoration.** Claudine prints
  `warning: [interpolation] line 5: …`. The word that matters,
  interpolation, is a bracketed prefix that no `when:` can match, and
  `warning:` is literal text where every other line uses an icon.
- **Message text is scattered through Rust.** Claudine's box bodies alone are
  about 3,500 lines of `format!` calls across `error/render/*.rs`, and the dry
  run rewrites some of them again. There is no one place to read, review, or
  improve what an author is told, so improving it means a code change per
  message.
- **One line is not enough.** A good message often needs several paragraphs,
  a list of likely causes, or a code block. Today's row and one-line styles
  cannot hold that, and the box style holds it only through hand-built
  `Prose` vectors.
- **Every kind of output looks different.** The error corpus gallery
  (`darkmatter/features/2026-11-30-one-error-renderer/corpus/gallery.md`)
  shows six styles for twelve mistakes.

## The picture

![reference](./reference.png)

Everything Darkmatter and Claudine report to a person is a **log entry**, and
every log entry has the same anatomy:

| Part | What it holds | Example |
|---|---|---|
| Marker | a colored square and a gutter bar running down the body; the color is the entry's level | orange for a warning |
| Title | a short name for what happened | **Undefined Value** |
| Classification | the entry's `type/subtype`, when it has one | `[ interpolate/undefined-value ]` |
| Timestamp | when it happened, right-aligned | `9:34am` |
| Body | Markdown: paragraphs, lists, links, code blocks | "While interpolating variables into…" |

Who owns which part:

![event sections](./event-sections.png)

The code draws the marker, the title line (title and classification), and the
block quote. The template supplies only the **message**, which the code wraps
in the block quote. The title's text comes from the template's `title`
property; the code decides where and how it is drawn.

Levels, each with its own color: **info**, **warn**, **error**,
**tool call**, **thinking**, and **handler** (what a lifecycle handler did in
response to an earlier entry; the reference shows a `Handler` entry answering
a `provider/plan-cap` error). **Human in the loop** may follow later. A tool
call usually has a title line only, with its arguments inline.

The look is close to biscuit-terminal's `StatusBlock`, which Claudine already
uses for `■ System Prompt` with its `┃` gutter. The log entry component is
built on it rather than invented beside it.

## Design

### 1. Classification: `type/subtype`

Every error and warning has a two-level classification, written in the
author's vocabulary:

- **type** names the activity the author recognizes: interpolating a value,
  transcluding a file, validating frontmatter against a schema, running a
  sequence step.
- **subtype** names what went wrong during it.

The classification carries no package prefix. A Claudine user never sees
`dm`; which package raised the entry is recorded separately, as its origin.
Classifications are unique across Darkmatter and Claudine together.

For lifecycle handlers, the classification is exposed so that an author can
handle a whole type as easily as one case:

```yaml
failure:
  - when: "err.type == 'interpolate'"
    say: "fix the template variables"
  - when: "err.code == 'transclude/missing-file'"
    say: "a ::file target is missing"
```

`err.code` is `type/subtype`, and `err.type` and `err.subtype` are its two
halves (see [Q4](#q4-the-shape-of-errcode)).

A first, unratified sketch of the types, to make the vocabulary concrete.
Agreeing on the real list is the first slice's job:

| type | covers, roughly | example subtypes | replaces codes like |
|---|---|---|---|
| `interpolate` | inline `{{ }}` values in body text | `undefined-value`, `syntax`, `wrong-type` | `dm.expression.undeclared_property`, `dm.expression.parse_failure` |
| `condition` | `::block when=` and lifecycle `when:` | `syntax`, `not-boolean` | `dm.expression.*` on a condition |
| `transclude` | `::file`, `::code`, prologue and epilogue | `missing-file`, `cycle` | `dm.transclusion.*`, `dm.reference.missing_document` |
| `directive` | the `::` directive grammar itself | `unterminated`, `unknown` | `dm.directive.parse_failure` |
| `frontmatter` | the YAML block | `syntax`, `unknown-key` | `dm.frontmatter.yaml_parse` |
| `schema` | values checked against `$schema` | `missing-required`, `wrong-type` | `dm.schema.*`, `composition.missing_properties` |
| `sequence` | sequence documents and steps | `missing-step`, `unnamed-step`, `unknown-input` | sequence `composition.*` codes |
| `provider` | the agent CLI at run time | `plan-cap`, `auth`, `timeout` | `cap.*`, `auth.*`, `provider.*`, `timeout.*` |
| `config` | Claudine and Darkmatter configuration | `syntax`, `unknown-key` | `config.*`, `dm.config.*` |

Today there are about 104 `dm.*` codes and 73 Claudine catalog codes. Most map
onto a handful of types; the mapping is part of each migration slice.

### 2. Every entry's text is a Markdown template

Darkmatter is, at heart, a templating engine. Its own messages are written the
way its users write documents: one Markdown file per classification, composed
by Darkmatter with the entry's typed detail as its frontmatter values.

**Location and naming.** Templates live in an `events/` folder in the package
that raises them, and the classification is the file name:

```text
darkmatter/lib/events/warn/interpolate_undefined-value.md
claudine/lib/events/error/sequence_unnamed-step.md
```

The type and subtype are joined by `_`; each is kebab-case. Whether the level
belongs in the path is open: see [Q1](#q1-severity-in-the-path-or-in-the-template).

**The classification list is a Rust enum, and the schema is generated from
it.** The list is enumerated and agreed first, before any template is
written (first draft: `./classification.md`). It is then a Rust enum, nested
so that the type and subtype are structural:

```rust
pub enum Classification {
    Interpolate(Interpolate),
    Provider(Provider),
    // …
}
pub enum Interpolate { UndefinedValue, WrongType /* … */ }
```

`Classification::as_schema()` produces a SimplifiedSchema type library, and
that output is committed so that DMLS and `md` can read it without the
binary:

```yaml
kind: schema
types:
    classification: |-
        enum(
            interpolate/undefined-value, interpolate/wrong-type,
            provider/weekly-cap, provider/not-authenticated
        ; required)
```

The event schema's `classification` property uses this type, so templates and
lifecycle handlers (`when: "err.code == '…'"`) are completed and checked
against the real list. A test fails when the committed file differs from
`as_schema()`, and the build checks that every enum variant has exactly one
template file and every template file names a variant.

**A template**, using the undefined-value warning:

```markdown
---
kind: event-template
title: Undefined Value
$schema:
    name: string(required) -> the variable as the author wrote it
    file: string(required) -> the document, relative to the launch directory
    file-uri: string(required) -> the document's absolute location, for the link
    suggestion: string -> a declared name close to `name`, when there is one
example:
    name: nmae
    file: doc.md
    file-uri: file:///work/doc.md
    suggestion: name
---

While interpolating variables into the Markdown content of
[{{ file }}]({{ file-uri }}) we found `{{ name }}`, which is neither declared
in the document's `$schema` nor given a value at run time.

- it may be a typo{{ suggestion ? " of `" + suggestion + "`" : "" }}
- or you meant `{{ name }}` to be optional, in which case a missing value is
  expected

To avoid this warning, fix the typo, or declare `{{ name }}` as optional in
the document's `$schema` so its type is known.
```

What each part does:

- **`title`** is the entry's title line.
- **`$schema`** declares the entry's typed detail. It is one declaration used
  four ways: the variables the body may use, the fields the Rust error must
  supply, the `err.*` detail a lifecycle handler can read, and what DMLS
  completes after `err.`. This meets the design principle that every error has
  registered, typed detail with DMLS guardrails, from one source.
- **`example`** is a realistic detail value. Tests render every template with
  it, and the gallery shows every entry an author can ever see, without having
  to provoke each one.
- **The body** is the message. It is composed with the same rules as any
  document, with undeclared names denied, so a template cannot reference
  detail it does not declare.

**Two schemas: the event and its detail.** Every event shares one envelope:
its severity, classification (and its `type` and `subtype` halves), source
location, origin, and disposition. That envelope is declared once, in a shared
event schema (first draft: `./event.md`), and every template extends it. A
template's own `$schema` declares only the detail particular to its
classification, so the undefined-value template above declares `name`,
`file`, and `suggestion` and nothing else. A message may branch on envelope
values, for example wording a warning and an error differently in one
template.

Claudine's catalog rows today (`claudine/lib/src/diagnostics/registry/codes.rs`)
carry category, disposition, origin, severity, and detail names. Those move
into template frontmatter, so the catalog and the text cannot disagree.

**Authoring support.** A `schema-trigger` matches `events/**/*.md` and applies
the `event-template` schema, so DMLS gives completion, hover, and validation
while a template is written, and `md` can validate the whole folder in one
command.

**Compiled in.** Templates are embedded in the Darkmatter and Claudine
binaries at build time, not read from disk at run time. Reasons:

- a single binary keeps working on every OS without an install path to find;
- the text always matches the binary's typed errors, with no version skew;
- the build can refuse a bad template before anyone sees it.

Build-time checks, all of which fail the build:

- every template passes the `event-template` schema;
- every template composes against its own `example` with undeclared names
  denied;
- every typed error variant maps to exactly one template, and every template
  is used by at least one variant;
- every variant's detail fields match the template's `$schema`;
- classifications are unique across both packages.

**When a template fails at run time anyway**, which after these checks is a
bug, the entry falls back to its title, classification, and raw detail, and
never recurses into reporting its own failure.

### 3. One log entry component

One component renders every entry, in both packages:

- **Terminal:** built on `StatusBlock`; the body is the template's composed
  Markdown, rendered by Darkmatter's terminal renderer, so lists, links (OSC 8),
  and code blocks work. `NO_COLOR` and non-TTY output are honored.
- **JSON:** each entry is a record with `level`, `code`, `type`, `subtype`,
  `title`, `detail`, `message` (the composed Markdown), source location, and
  timestamp.
- **Browser and DMLS hover:** the same composed Markdown, rendered as HTML.

A command reports a run as a sequence of entries: an `md compose` with two
problems prints two entries; a Claudine run interleaves its own entries with
the provider's tool calls and thinking as they happen.

### 4. What a message says

A body answers, in order:

1. **What happened**, in terms of what the author was doing ("while
   interpolating variables into…").
2. **Where**, as a link to the file and line.
3. **Why it might have happened.** Causes that are established are stated;
   causes that are only possible are offered as possibilities, never as fact.
4. **How to fix it**, or how to make the entry go away when the behavior was
   intended.

Several paragraphs are allowed, and expected for anything an author is likely
to meet for the first time.

## Relationship to other specs

- **`2026-11-30-one-error-renderer`** is the first step toward this: one
  projection per problem, and every route draws it the same way. As drafted it
  targets finding rows, which cannot hold this design's bodies; it should be
  recast to draw each problem as one `StatusBlock` entry, so its snapshots move
  once, toward this design.
- **`2026-07-10-logging-refactor`** stores and replicates log records in
  Rendezvous. This spec decides what an entry is and how it looks; the stored
  envelope should carry an entry's `level`, `code`, and `detail` so both agree.
- **`2026-11-22-better-errors-and-dry-run`** built the dry run and the shared
  finding record that the projection uses.

## Slices

Each slice is its own spec, created when the previous one closes, and each
shows its effect in the gallery.

1. **Classification and templates, proved on one type.** Agree the type list.
   Build the `event-template` schema and trigger, the build-time embedding and
   checks, and migrate the `interpolate` type end to end in both packages.
2. **The log entry component.** Title line, level colors, classification, and
   timestamp, in terminal, JSON, and HTML; `md` and Claudine errors and
   warnings use it.
3. **Migrate the remaining types**, one type per spec.
4. **Tool call, thinking, and handler entries** in Claudine's run output.

## Non-goals

- Templates that users override or add at run time.
- Translation into other languages.
- Changing which problems are detected, or their severity, except where a
  migration slice records the change explicitly.
- How entries are stored or replicated (`2026-07-10-logging-refactor`).

## Open questions

### Q1. Severity in the path, or in the template?

The design as first stated puts the level in the folder:
`events/warn/interpolate_undefined-value.md`. (It was written both as
`events/warning` and `events/warn`; one spelling must be chosen.)

The difficulty is that severity depends on context. An undefined value is a
warning in a normal compose but an error when undeclared names are denied, as
skill publication does; Claudine's catalog already has a per-code severity
override for the same reason.

| Option | Layout | Cost |
|---|---|---|
| **A. Level in the template (recommended)** | `events/interpolate/undefined-value.md`, with `severity: warn` as the default in frontmatter | The folder no longer shows at a glance which entries are errors; a listing tool does |
| B. Level in the folder | `events/warn/interpolate_undefined-value.md` | An entry that can be either level needs two files with the same text, or a rule that the folder is only the default |

Recommendation: A, because one mistake keeps one template whatever its
severity, and the classification alone identifies the file.

### Q2. One folder per type, or one flat folder?

`events/interpolate/undefined-value.md` versus
`events/interpolate_undefined-value.md`. Folders group a type's entries for
review; a flat folder keeps the file name equal to the code. Recommendation:
folders, which pair with Q1 option A.

### Q3. Compiled in, or read at run time?

Recommended above: compiled in. The alternative, shipping the folder beside
the binary, would allow editing messages without a rebuild, at the cost of an
install path on every OS and text that can drift from the binary. Run-time
overrides could be added later without changing the template format.

### Q4. The shape of `err.code`

Recommendation: `err.code` is `interpolate/undefined-value`, with `err.type`
and `err.subtype` as its halves and `err.origin` naming the package. Every
existing code changes. There are no outside users, so the old codes are
removed rather than kept as aliases; in-repo lifecycle examples, docs, and
DMLS completion are updated in the slice that migrates each type.

### Q5. Timestamps on one-shot commands

A timestamp helps in a long Claudine run and is noise on a one-second
`md compose`. Recommendation: Claudine runs show them; `md` does not unless
asked.

### Q6. The folder name `events/`

Claudine already uses "event" for lifecycle events (`failure`, `success`, …),
and a `failure` handler reads these same entries through `err.*`.
`events/` reads naturally for that reason, but `entries/` or `messages/` would
avoid the overloaded word. Recommendation: keep `events/` unless the author
finds it confusing.

### Q7. Is `handler` a severity?

Every error can be handled, so a handler entry follows its error: in the
reference, an error `Plan Cap [provider/plan-cap]` is followed by
`Handler [provider/plan-cap]`. The error keeps its own severity; the handler
entry is a second entry that names what it handled.

| Option | The handler entry | Cost |
|---|---|---|
| **A. One field for every entry (recommended)** | `level: handler`, beside `info`, `warn`, `error`, `tool-call`, `thinking` | Problem templates must restrict themselves to `error`, `warn`, `info`; one field to filter and color by |
| B. `handler` as a value of `severity` | `severity: handler` | Then `tool-call` and `thinking` need to be severities too, and `severity == 'error'` no longer means only problems |
| C. Two fields | `severity` for problems, `level` for the entry kind | Two fields that must agree; the most explicit |

Recommendation: A. It is the draft's single field, named for what it holds:
the kind of entry, which for a problem is its severity. The handler entry also
records which entry it answered, so a report can link the two.

## Scope boundary for review

A review of any slice reports defects in that slice's stated scope. Wording of
templates not migrated by the slice, types belonging to later slices, and new
checks are not findings.
