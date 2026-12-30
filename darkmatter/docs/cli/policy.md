---
kind: canonical-documentation
---

# Diagnostic Policy

Three verbs control how strict an `md` command is. Every command that has a
policy choice uses the same three, with the same identifiers:

| Option | What it does |
|---|---|
| `--allow <id\|all>` | permit a **recovery** (keep going past a known problem in a defined way), or reads from an explicitly named host |
| `--deny <id\|all>` | make the selected **diagnostics blocking**: the command fails when one is reported, and writes no document |
| `--disable <id>` | stop a **feature** from running |

```sh
# Keep the content when a hyperlink target is missing.
md compose doc.md --allow missing-hyperlinks

# Fail on any warning at all (CI), except the recovery named here.
md compose doc.md --deny all --allow shell-timeout

# Validate without the built-in baseline schema.
md schema validate doc.md --disable baseline-schema

# Fail when the `style:` frontmatter or a style file has an unknown or deprecated key.
md doc.md --deny style
md doc.md --style ./site.yaml --deny style
```

Each verb is repeatable (`--allow missing-hyperlinks --allow shell-timeout`),
and repeating the same selection is harmless.

## Which command takes what

| Command | `--allow` | `--deny` | `--disable` |
|---|---|---|---|
| `md compose` | every recovery, `host=HOST`, `all` | every recovery, `style`, a diagnostic code, `all` | `baseline-schema`, `schema-triggers`, `collection-blocks` |
| `md render`, `md FILE` | — | `style`, `style/unknown`, `style/deprecated`, `link/deprecated` and `link/malformed`, `all` | — |
| `md clean` | — | — | `baseline-schema`, `schema-triggers` |
| `md schema validate` | — | — | `baseline-schema`, `schema-triggers` |

A command that does not list a verb does not accept it, and an identifier a
command does not list is a usage error there. `md compose --help` lists every
identifier and code with a one-line description, and shell completion offers
them.

### Recoveries (`--allow`, `md compose`)

| Identifier | Recovery | Diagnostic code |
|---|---|---|
| `missing-hyperlinks` | keep the content when a hyperlink target is missing | `link/empty`, `link/missing-file` |
| `missing-image-refs` | keep the content when an image target is missing | `image/empty`, `image/missing-file` |
| `missing-transclusions` | remove a transclusion directive whose target is missing | `transclude/missing`, `transclude/missing-file` |
| `ctx-override` | replace a non-object `ctx` frontmatter value with the runtime context | `parameters/invalid-type` |
| `invalid-frontmatter-assignment` | skip an invalid `set=` assignment on a `::file` directive; valid siblings still apply | `transclude/invalid-option` |
| `reassigned-frontmatter-property` | when a `::file` directive assigns one property twice, the rightmost wins | `transclude/conflict` |
| `shell-timeout` | a shell command that times out becomes an empty string | `shell/timed-out` |
| `untyped-map-variables` | a `::map` source with no iterable declaration is accepted with a warning | `collection/untyped-source` |
| `untyped-filter-variables` | a `::filter` source with no iterable declaration is accepted with a warning | `collection/untyped-source` |

A missing target of any other kind (a CSS, script, or font import, a `<video>`,
`<audio>`, `<source>`, or `<iframe>`) has no recovery: `md compose` stops on it even
with `--allow all`.

The three `missing-*` recoveries cover a target that is **absent**: a
well-formed path that names no file (`failure: no-match`). A target that is
broken in any other way always fails the command, whatever is allowed:

| Target | Reported as | With the matching `--allow` |
|---|---|---|
| `[Guide](./gone.md)`, `![Logo](./gone.png)`, `::file ./gone.md` | `link/missing-file`, `image/missing-file`, or `transclude/missing-file`, with `detail.failure: no-match` | recovered |
| `prologue: ./gone.md`, or `./gone.md` as one entry of an `epilogue` list | `transclude/missing`, `transclude/missing-file`, `detail.failure: no-match` | recovered: the entry is left out and the other entries are still included |
| `prologue: ./notes.txt` (the file exists but cannot be transcluded) | the typed cause classification | fails, status 1 |
| `[Guide](@)`, `[Guide](<@>)`, `![Logo](@)`, the same in a `prologue` or `epilogue` | the typed cause classification, `failure: invalid-reference` | fails, status 1 |
| a path under a directory `md` cannot read | the typed cause classification, `failure: io` | fails, status 1 |
| `[Guide](http://[bad)` | the typed cause classification, reason `malformed URL` | fails, status 1 |
| `::file @`, `::code @`, `::url @`, `prologue: "@"` | the typed cause classification, `failure: invalid-reference` | fails, status 1 |

A document can also tolerate an inclusion it cannot make. When its
frontmatter sets `ignore_invalid: true`, a typed failure row
above becomes a warning with that code, at the value or directive that wrote
it: `prologue: ./notes.txt` or `::file ./notes.txt` is left out and reported,
and the document's other inclusions still compose. `--deny transclude/missing-file` makes it stop the run again.
The setting does not change the reference check's rows. An absent target
(`failure: no-match`) still needs `--allow missing-transclusions`, and an
invalid one (`::file @`) still fails the command.

```yaml
---
ignore_invalid: true
prologue: [./notes.txt, ./intro.md]   # notes.txt is left out with a warning
---
```

```sh
md compose doc.md --allow missing-hyperlinks   # [Guide](./gone.md): composes, reports the miss
md compose doc.md --allow missing-hyperlinks   # [Guide](@): fails, status 1, no document
```

A refused run writes no document, and in a document with lifecycle events
it stops before `composed` runs.

A recovered problem is still reported, carrying its code: on stderr in a Markdown
run, and in `diagnostics` in a [data output](./data-contracts.md). Without the
allowance the problem fails the command.

A hyperlink or image with an **empty** target (`[text]()`, `![alt]()`) carries the
same code but only warns, quoting the link, so it needs no allowance. Denying the
recovery (`--deny missing-hyperlinks`, `--deny missing-image-refs`), its code, or
`all` makes that warning fail the command:

```sh
md compose doc.md                              # warns: hyperlink `[Expression Engine]()` has no target
md compose doc.md --deny missing-hyperlinks    # fails, status 1
```

`--allow all` turns on every recovery above. It never grants a host and never
authorizes a shell command: shell approval and host consent are separate.

### Access (`--allow host=HOST`, `md compose`)

`--allow host=example.com` lets composition read remote content from exactly
that host (a hostname, an IP address, or a CIDR range for ICMP probes), on top
of the configured `network` permission; under `network: allow` every HTTP(S)
host is readable already.
`host=HOST` is an allowance only: `--deny host=…` and `--disable host=…` are
usage errors, and `--deny all` does not take a named host away. A named host
also allows schema slot reads of URLs on it; see
[Schema slot reads](#schema-slot-reads).

### Features (`--disable`)

| Identifier | What stops |
|---|---|
| `baseline-schema` | the built-in Darkmatter baseline frontmatter schema (and `BASELINE_SCHEMA`) |
| `schema-triggers` | schema-trigger discovery (a bare `$schema` name or `Name@file` import is still looked up in the schema roots) |
| `collection-blocks` | the `::map` and `::filter` directive stage (`md compose` only) |

A disabled feature produces no diagnostics, and `--deny` does not turn it back
on. `md schema validate --disable baseline-schema` reports a document with no
remaining schema as "valid by default", never as passing the baseline.
`--disable baseline-schema` together with an explicit baseline
(`--baseline-schema PATH` on `md compose` and `md clean`, `--schema PATH` on
`md schema validate`) is a usage error.

A YAML file given to `md schema validate` never uses a baseline or trigger
schemas, so both identifiers are accepted there and change nothing for it;
its kind definitions come from the schema roots whatever `schema-triggers`
says. See
[YAML documents on the command line](../topics/schemas/definition.md#yaml-documents-on-the-command-line).

### Diagnostics (`--deny`)

- **`style`**: fail rendering (`md FILE` and `md render`) on a style key that
  would otherwise only warn:
    - an unknown or deprecated key in the document's `style:` frontmatter, and
      a deprecated inline horizontal-rule style in the body;
    - an unknown key in a `--style` file, which is otherwise left out with a
      warning.

  A [style setter](./render.md#style-setters) needs no denial: an unknown key
  or a wrong value there is already an error. Informational notices never
  block. See [When a style is rejected](./render.md#when-a-style-is-rejected).
- **A recovery identifier**: that recovery does not apply, and its warning
  blocks.
- **A diagnostic code**, such as `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many`,
  `interpolate/undefined-untyped` or `condition/undefined-untyped` (an unhandled read of a name nothing
  declares), or `interpolate/undefined-untyped` or `condition/undefined-untyped` (an unhandled read of a
  member its value's known object type does not declare, such as
  `server.nmae`; see
  [Misspelled members](../topics/darkmatter-expressions.md#misspelled-members)):
  a warning with that code blocks.
  `md compose --help` lists every code; `md render` takes
  `link/malformed`, `link/deprecated`,
  `style/unknown`, and `style/deprecated`.
- **`all`**: every reported warning and error blocks, except a recovery named
  by `--allow`.

A policy stop shows the selected warning's code and keeps its authored location
and suggested edit when available. The warning keeps its severity in JSON.
For example, `md compose notes.md --deny body/empty` exits 1 if
the body is empty and still tells you where to look and what to change.

the typed cause classification, the warning for a
[schema trigger skipped because it failed to load](../topics/schemas/schema-triggers.md#invalid-discovered-triggers),
is one of those codes. Denied by name or through `--deny all`, it stops
composition once the document's schemas are prepared, before any of its
expressions, shell commands, or transcluded children run. The warning keeps
its `warn` severity and names the trigger that failed.
`md schema validate` and `md clean` report the same warning but take no
`--deny`, so there it never blocks.

The codes of a `::toc-linking` or `::file-links` failure that `md compose`
tolerates as a warning (such as `directive/invalid-option` for an invalid option
or the file failure classification for a `--dir` it cannot use) are among them too: denying one makes that failure stop the
run. See
[Telling directive failures apart](../errors/composition-problems.md#telling-directive-failures-apart).

So are `heading/invalid-value`, for a `::file` child's heading
written as bold text because it would land past H6, and
`heading/invalid-value`, for heading normalization skipped for the
same reason. See
[Headings pushed past H6](../errors/composition-problems.md#headings-pushed-past-h6).

`--allow` never takes a diagnostic code, and some problems cannot be allowed
at all: a call proven wrong, a parse error, or an unavailable global always
fails.

## Precedence and conflicts

A specific identifier beats `all`, whichever comes first on the command line:

```sh
# Every recovery except missing hyperlinks.
md compose doc.md --allow all --deny missing-hyperlinks
md compose doc.md --deny missing-hyperlinks --allow all   # same

# Every warning blocks except a recovered context override.
md compose doc.md --deny all --allow ctx-override
```

The conflict check runs first, over the whole command line; then each
recoverable problem is decided like this:

```mermaid
flowchart TD
    O[Parse options] --> C{"the same identifier (or its code)<br/>in --allow and --deny,<br/>or --allow all with --deny all?"}
    C -- yes --> U[Usage error, exit 2; nothing runs]
    C -- no --> P[A recoverable problem is found]
    P --> D{"named by --deny?"}
    D -- yes --> B[Not recovered: the warning blocks]
    D -- no --> A{"named by --allow?"}
    A -- yes --> R[Recovered: reported, never blocks]
    A -- no --> AD{"--deny all?"}
    AD -- yes --> B
    AD -- no --> AL{"--allow all?"}
    AL -- yes --> R
    AL -- no --> F[Not recovered: the command fails]
```

Opposite selections of the same specificity are usage errors (exit status 2),
reported before the command reads its input or runs anything:

```sh
md compose doc.md --allow all --deny all                      # error
md compose doc.md --allow ctx-override --deny ctx-override    # error
# A recovery's code names the same recovery, so this is an error too.
md compose doc.md --allow missing-hyperlinks --deny link/empty --deny link/missing-file
```

An allowance controls **recovery** only; a denial controls **blocking**. They
combine: `--allow all --deny expression/arguments/ambiguous --deny expression/arguments/invalid-type --deny expression/arguments/missing --deny expression/arguments/too-many` recovers every
recoverable problem and still fails on an uncertain call.

An exact denial checks the reported classification. For example,
`--deny link/missing-file` still lets you compose a document containing an empty
link, and `--allow all --deny link/empty` still recovers a missing hyperlink
target. `--deny missing-hyperlinks` selects both classifications.

## When a blocking diagnostic stops the command

An exact denial changes the run verdict while the event retains its code,
severity, and message. On `md render`, the `style` group and `all` grade
unknown style keys as `error` during preparation. See
[Diagnostics](./data-contracts.md#diagnostics). The command stops as soon as the
diagnostic is known, without reordering its steps or undoing work already
done.

```mermaid
flowchart TD
    A[Parse options] -->|conflict| U[Usage error, exit 2]
    A --> B[Passive checks: lifecycle calls, reference validation]
    B -->|blocking| F1[Fail before anything runs]
    B --> C[initialize event, when the document has a lifecycle]
    C --> S[Shell preparation walks every document]
    S -->|blocking| F5[Fail before any command is approved or runs]
    S --> D[Each document's call check, before its expressions run]
    D -->|blocking| F2[Fail; earlier effects stay]
    D --> E[Compose: each stage, command, expression, condition, and child in order]
    E -->|blocking warning| F3[Fail before the next one runs; effects stay]
    E --> L[Last stages: undeclared reads judged, links normalized]
    L -->|blocking warning| F4[Fail before writing]
    L --> W[Write the document, open a viewer for --show]
```

- **Passive checks** read the document without running it. A blocking
  finding there fails the command before `initialize`, any shell, or any
  expression runs. A blocking reference issue exits with status 1, like an
  unrecovered missing reference.
- **Shell preparation** walks every document the composition could reach,
  a `::file` whose `when=` is false included, before any shell command is
  approved or prompted for. A blocking warning only that walk finds (an
  invalid schema trigger in a skipped child) fails the command there, before
  any command runs; in a lifecycle run, effects of `initialize` stay.
- **The call check** runs for each document (each transcluded child too) just
  before its expressions are evaluated, so a blocking call warning stops that
  document before it runs anything.
- **Runtime warnings** (an undeclared property, an unknown `ctx` group, the
  notice that a repeated volatile command reused its result) are found while
  composing. A blocking one stops the document before its next stage,
  command, expression, or condition: a `::shell` after the read never runs, a
  `::file` whose `when=` warned composes no child, a transcluded child stops
  before its own shells, and an expression or condition evaluated after the
  read never runs, so an `as_markdown(…)` there composes nothing. A nested
  `as_markdown` child that stops stops the calling document too, even inside
  an `||` fallback. In a lifecycle run the failure goes to `failed`;
  `composed` and the write never happen.
- **"Next" follows evaluation order, which is not always reading order.**
  Body `{{ … }}` spans, and the spans inside one frontmatter value, are
  evaluated from the end of the text backward; frontmatter keys (a key that
  reads another waits for it), `::block` conditions, and `::file` `when=`
  conditions in document order. An expression evaluated before the warning
  is known still runs.
- **A misspelled member is judged where it is read.** A
  `interpolate/undefined-untyped` or `condition/undefined-untyped` warning is known as soon as the read is
  evaluated, so it stops the next expression, condition, or stage. A `when=`
  condition that warns composes no child, and a frontmatter `$( … )` ternary
  that warns runs no command. A read inside a callback (`map(…)`, a `::map`
  or `::filter` callback) is judged at the collection's next gate or when the
  collection finishes, not between items. A read that is never evaluated,
  such as an unchosen ternary branch, never warns and never blocks.
- **A frontmatter read is judged when the frontmatter is final**, after its
  `$( … )` commands and the schema that may declare the property. A blocking
  undeclared read in frontmatter therefore stops the body, not the frontmatter
  commands or expressions that run beside it.
- **Nothing is undone or interrupted.** Commands that already ran stay done,
  and a transcluded child already composing beside the one that stopped
  finishes. A warning from the last stages (an undeclared read only
  reconciled at the end, link normalization) stops the command before the
  document is written.

```sh
# ~/.darkmatter.yaml allows it: permissions: { shell-commands: [prefix touch] }
printf '{{ missing }}\n\n::shell touch marker\n' > doc.md
md compose doc.md --deny all   # fails on interpolate/undefined-untyped; no marker
md compose doc.md              # succeeds with the warning; creates marker

# The later span is evaluated first, so the nested shell never runs either.
printf '{{ as_markdown("::shell touch marker") }}\n\n{{ missing }}\n' > doc.md
md compose doc.md --deny all   # fails on interpolate/undefined-untyped; no marker
```

A misspelled member blocks only when you deny it; the same document
composes, with the warning, under the default policy:

```sh
cat > doc.md <<'MD'
---
$schema:
  server: "{ name: string, port: number }"
server: { name: web, port: 80 }
---
{{ server.nmae }}

::shell touch marker
MD
md compose doc.md                                          # succeeds; warns, creates marker
md compose doc.md --deny condition/undefined-untyped --deny interpolate/undefined-untyped   # exit 1; no marker
```

```text
■ Warning: Undefined Member: nmae of server (interpolate/undefined-untyped)
┃
┃ …
┃
┃ doc.md
```

The warning keeps its `warning` severity in either run; `--deny` changes only
the outcome. With `--output json` it is one record in `diagnostics`, with
`code`, `severity`, and `source.line`/`source.column` at the member name, and
stderr stays empty.

A failed command never writes the composed document to stdout, in any
`--output` mode, and exits with status 1. With `--show`, a failed Markdown run opens
no viewer; a failed data output still opens its failure value, which holds no
document. See [Exit status](./output-and-width.md#exit-status).

## Schema slot reads

A schema can load values from data with a `{{ … }}`
[slot](../topics/schemas/schema-slots.md), such as
`enum({{ load_data("../os.yaml", "string[]") }})`. Whether a slot may read a
file or URL is decided by your `permissions.file-read` configuration and
this run's approvals, not by the verbs on this page, and not by the shell
command rules either:

- **`--allow host=HOST` is the only flag that affects a slot read.** On
  `md compose` it also allows a slot's `http` and `https` reads on that host
  for the run, unless the read was denied for this run. (The configured
  `network: allow` allows every such read the same way; under
  `network: deny` any other URL read is refused with
  `schema/not-approved/rejected` without asking, with
  `detail.remedy: per_run_host` because `md` offers this flag, and only
  under `network: ask` is it asked about.) No other `--allow`,
  `--deny`, or `--disable` identifier governs a slot, and no
  recovery applies to a slot failure. A schema read refusal is already
  blocking, and `--allow all` cannot grant a read.
- **`permissions.file-read` pre-approves file reads.** A file it matches is
  read without asking; by default that is a file with a common data or text
  extension beside the schema, or anywhere in its repository. See
  [Permissions](../topics/permissions.md#file-read) for the list and
  [How a file read is decided](../topics/schemas/schema-slots.md#how-a-file-read-is-decided)
  for the order of the checks.
- **On a terminal**, any other read is asked about with a numbered prompt:
  allow this file (or URL) for this run, always allow this file (saved to
  your `permissions.file-read`), or deny for this run (see
  [Prompts](../topics/schemas/schema-slots.md#prompts)).
- **A data output never asks.** An unapproved read fails with
  `schema/not-approved/non-interactive`, whose `grants_needed` lists the
  approvals any one of which would allow it:

  ```json
  { "code": "schema/not-approved/non-interactive",
    "grants_needed": [
      { "kind": "file", "target": "/repo/data/os.yaml", "scope": "once" },
      { "kind": "file", "target": "/repo/data/os.yaml", "scope": "persisted" }
    ] }
  ```

  A `persisted` entry is "always allow": a script gives it by adding the file
  to `permissions.file-read` and running again. A `once` entry can only be
  given at a prompt.

## Removed flags

The verbs replace these flags. Each old spelling is a usage error that names
its replacement; there are no aliases.

| Removed | Replacement |
|---|---|
| `--allow-missing-hyperlinks` | `--allow missing-hyperlinks` |
| `--allow-missing-image-refs` | `--allow missing-image-refs` |
| `--allow-missing-transclusions` | `--allow missing-transclusions` |
| `--allow-any-missing-reference` | `--allow missing-hyperlinks --allow missing-image-refs --allow missing-transclusions` |
| `--allow-ctx-override` | `--allow ctx-override` |
| `--allow-invalid-frontmatter-assignment` | `--allow invalid-frontmatter-assignment` |
| `--allow-reassigned-frontmatter-property` | `--allow reassigned-frontmatter-property` |
| `--allow-shell-timeout` | `--allow shell-timeout` |
| `--allow-host HOST` | `--allow host=HOST` |
| `--no-baseline-schema` | `--disable baseline-schema` |
| `--no-schema-triggers` | `--disable schema-triggers` |
| `--strict-style` | `--deny style` |

## For library callers

The registry of identifiers lives in `darkmatter-cli`
(`darkmatter/cli/src/args/policy.rs`). The library owns what the
identifiers mean: `darkmatter::markdown::compose::policy` holds the
diagnostic codes (`COMPOSE_DIAGNOSTIC_CODES`) and the `BlockingPolicy` a
caller installs with `ComposeOptions::with_blocking_policy`. A composition
under a policy that blocks a call warning, or a runtime warning before its
next stage, command, or child, fails there with
`MarkdownError::BlockedDiagnostics`, which carries the blocking warnings and
the earlier non-blocking ones. A warning reported by the last stages is left
in the report for the caller to check, as `md` does before writing.
