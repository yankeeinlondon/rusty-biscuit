---
kind: canonical-documentation
---
# DMLS Diagnostics

Diagnostics are how DMLS reports problems in a document — broken links, missing
anchors, schema violations, malformed directives, disallowed shell commands, and
more. They surface as the squiggly underlines and Problems-panel entries in your
editor.

DMLS uses **push diagnostics**: the server computes them itself and sends
`textDocument/publishDiagnostics` whenever a document's analysis changes. It does
not wait for the editor to pull them.

Classified diagnostics use the shared slash-separated code, such as
`interpolate/undefined-untyped`. Their `data.user_event` contains the finished
record, including its occurrence time and typed detail. The inline diagnostic
keeps its compact checker summary; hovering a classified finding shows the
shared entry in the editor's negotiated Markdown or plain-text format. Ranges,
protocol severity, related locations, and quick-fix payloads are preserved.
Routine notices, including pending schema resolution and incomplete host
analysis metadata, keep their existing contracts.

Markdown sequence checks publish the same record on an open state file and the
document that refers to it. For example, `sequence: [{name: draft, shell: null}]`
reports `sequence/not-allowed` with `detail.reason: markdown_row_action` (a task
option such as `with` in a row is `markdown_row_option`); a sequence with no
prompt, body, prologue, or epilogue reports `sequence/missing` with
`detail.reason: markdown_sequence_without_action`. A YAML task that dispatches a
whole list reports `sequence/not-allowed` with `detail.reason: list_not_runnable`.
The event keeps the authored source location,
while each editor underline stays at its own source or reference. Passive
findings carry `detail.certain: false`; an observed row or name appears only
when known. Existing raw host metadata stays in `data.detail`.

Predicate sites use `condition/undefined-untyped`; value substitution sites use
`interpolate/undefined-untyped`. For example, in
`pick: "$( server.nmae == 'x' ? echo yes : '' )"`, the undeclared member is in
the predicate and has the condition classification. The same member read in
either value branch has the interpolation classification. Single and double
YAML quotes preserve this distinction; the required ternary colon-space must
not appear in an unquoted YAML scalar. A positional `::filter` callback is
also a predicate; a positional `::map` callback produces a value. Both the
runtime and editor use the collection site's typed operation to distinguish
them.

## Guiding principle: diagnose edit-time problems, not compose-time ones

A Darkmatter/Claudine document is a **template**. Values arrive at *compose time*
— via CLI `--set`, seed values, `$(...)` shell expansion, `{{ }}` interpolation,
or Claudine's interactive prompt. None of that exists while you are *editing* the
file.

So DMLS deliberately **does not diagnose things that are resolved at compose
time**, because it cannot know statically whether they are actually wrong:

- A frontmatter value holding a deferred `{{ }}` or `$(...)` construct is **not**
  flagged (its type can't be checked until the value is real). The one
  exception is a top-level value that is a single `{{ … }}` loading data
  without a contract: the editor loads it in the background and judges the
  value it actually gets (see [Observed property values](#observed-property-values)).
- A schema-`required` key that is absent from the document is **not** flagged in
  the default mode — it is expected to be injected at launch. (Strict mode
  re-enables it; see [Severity](#severity).)

The real enforcement for those lives in the right phase: `md compose` and
`md schema validate` run *with* the injected values and catch genuine
violations there. This keeps the editor free of false positives.

## Passivity

Computing diagnostics is read-only. DMLS resolves local paths through each
repository's file-resolution context (see [File references](./file-references.md))
and reads its in-memory workspace graph; the only filesystem touches are the
existence probes resolution makes and the one repository discovery per context
build. It never executes a shell command (`$(...)`, `::shell`),
fetches a remote URL, or mutates a file. Shell and remote content is *explained*
statically (see the `darkmatter.security` source), never run. The reads behind
schema slots and [observed property values](#observed-property-values) happen
on the background slot worker, never during a diagnostics pass, and they too
never prompt, fetch, or write.

## Frontmatter typing is shared with later requests

Diagnostics needs to know what the schema says about every frontmatter
scalar (is it an `expression`, a `file`?). The first diagnostics pass on a
buffer classifies every scalar entry once and keeps the result with the
document's current analysis; a second pass on the same buffer and schema,
and every hover or document-links request after it, reads the stored result
instead of walking the frontmatter again. Hover and completion before any
diagnostics type only the cursor's path and never start the walk.

The stored result is replaced on an edit, a new buffer version, a changed
schema file, a configuration, trigger, or context change, and dropped on
close. See [Frontmatter typing and its reuse](./hover.md#frontmatter-typing-and-its-reuse)
for the full list, an example, and the lifecycle.

## The document's host is selected once

Every Markdown document is analyzed as exactly one **host**: the program
whose frontmatter keys, lifecycle events, globals, and functions it uses. The
frontmatter checks of lifecycle stacks, host function typing, host-global
completion and hover, and the registration and lifecycle warnings all
read that one choice. DMLS makes it when it prepares the document's schema,
in this order:

```mermaid
flowchart TD
    D[document with frontmatter] --> R{how many registered hosts<br/>identify it?}
    R -- one --> H[that host: its schemas, globals,<br/>functions, and lifecycle]
    R -- several, or a host whose<br/>two manifests disagree --> A[md, with a registration warning]
    R -- none --> M[md]
```

- **Registered hosts** come from the `register` entries of the document's
  configuration (the home's `.darkmatter.yaml` and the repository's), loaded
  read-only off the request thread, once per configuration. See
  [Host Registration](../../docs/topics/host-registration.md).
- Nothing in a schema root supplies a host: a lifecycle artifact or
  function catalog found there is an ordinary file. A host is chosen only
  by the ordinary `match:` of a registered trigger; with no match the
  document stays an `md` document.
- A document with no frontmatter is selected the same way, as if its
  frontmatter were empty. It never waits for its configuration's
  registrations to load (startup loads every workspace folder's); until
  they have, it is analyzed as `md`, and it is refreshed when they load.

The choice is kept with the document's schema and made again only when an
input changes: the text, a schema file, the trigger registry, the
context, or the configuration's registrations. A registration whose files
change but whose content does not (a save with the same bytes) keeps every
document's choice. A changed or broken registration replaces it once its
files have been quiet for 300 ms and the reload completes. A publish
rewrites about a dozen files and the editor reports them in several
batches, so every reported change restarts the 300 ms wait and the burst
gives one reload. While DMLS waits, open Markdown and YAML documents keep
the last loaded view; when the reload completes, the latest completed view
is installed for both. After that, a document is never analyzed under the
host a broken registration used to give, the new failure is reported on
the file that is wrong, and once the files are repaired the next reload
clears the warning without a restart. An editor that cannot watch the
registration's folders gets the same wait after each save instead. Every file
a registration reads is watched, so a deleted, recreated, or replaced file,
and a commit or checkout in the repository, take effect without a restart;
see [Host Registration](../../docs/topics/host-registration.md#changes-are-followed-without-a-restart).

If reading the selected host fails unexpectedly (an internal panic), the
error is logged as a panic of the frontmatter and DSL providers and their
diagnostics are left out of that pass; every other provider's diagnostics
are still published.

## Pipeline

This section explains when diagnostics appear after you change something,
and for which documents.

```mermaid
flowchart TD
    C["you open, edit, or save a document,<br/>or a file changes on disk"] --> D["mark the open documents<br/>the change can affect"]
    D --> Q{"more messages<br/>waiting?"}
    Q -- "yes, for less than 500 ms" --> N["handle the next message"] --> Q
    Q -- "no, or it has been 500 ms" --> P["every provider checks<br/>each marked document"]
    P --> V["publish the findings,<br/>stamped with the version checked"]
```

For example, with `guide.md`, `install.md`, and `notes.md` open, where
`guide.md` links to `install.md#setup`, renaming that heading publishes
`install.md` and `guide.md`. `notes.md` is not checked again.

- **A burst of edits publishes once,** for the last text. If messages never
  stop arriving, DMLS publishes anyway once the oldest change has waited
  500 ms. Nothing configures this wait.
- **A hover or completion can answer before the diagnostics do.** It always
  sees your latest edit; only the diagnostics wait.
- **The findings are computed once and reused.** Hover and code actions use
  the findings just published until the next edit, notification, or
  background result. (A host's finished hover wording is the exception: it
  changes hover text, and no finding is computed again.) A file changed
  outside the editor, by a tool the editor does not watch for, is therefore
  noticed at your next edit or save.
- See [When diagnostics are published](../../docs/lsp/architecture.md#when-diagnostics-are-published)
  for how the server decides which documents a change affects.
- The publisher emits `publishDiagnostics` — including an **empty** array when a
  document becomes clean, so the editor clears old markers.
- A configuration reload (new editor settings, or an edited `.dmls.toml`)
  re-publishes diagnostics for all open documents without a restart.

## Sources and codes

The LSP `source` identifies the feature that found a problem, such as
`darkmatter.schema`. For a classified diagnostic, use `code` to match
the condition and `data.user_event` to read the finished event with its
title, Markdown message, and typed detail. The protocol retains the
diagnostic's severity, message, range, and any metadata needed by editor
features. For example, `parameters/invalid-type` can have different
severity in an editor and during composition. Check `detail.certain` for
the certainty of the reported occurrence.

The public classification is defined once in the shared user-event registry.
Internal constants in [`codes.rs`](../src/diagnostics/codes.rs) still
identify producers and code actions. Routine diagnostics such as
`dm.context.build_failure` keep their own codes and metadata.

### File-resolution context (`source: darkmatter.context`)

| Code | Meaning |
|------|---------|
| `dm.context.build_failure` | **Error**, at line 0, column 0. The document's file-resolution context could not be built (for example, repository discovery failed on a corrupt `.git/config`), or an untitled buffer's workspace folders do not lie in exactly one repository. No file reference in the document is resolved, including its `$schema`, so no link, transclusion, or schema diagnostic appears beside it. See [File references](./file-references.md#when-a-context-cannot-be-built). |

How the context-failure diagnostic behaves:

- **One per document.** It is the document's only file-reference
  diagnostic, zero-width at line 0, column 0, however many references the
  document holds.
- **The message names the failure.** It gives the failure class and the
  typed error, whose text names the directory the build was anchored at.
  When discovery fails, that is the document's own folder, because no
  repository root could be found:

  ```text
  file references are not resolved in this document (MissingContext):
  repository discovery failed at `/work/repo/docs`: …
  ```

  An untitled buffer's message counts the repositories its workspace
  folders lie in and lists the folders.
- **Reference features are skipped.** Document links, go-to-definition,
  link and transclusion diagnostics, anchor completion for another
  document, and schema validation, hover, and completion all return nothing
  for the document, since its `$schema` resolves through the same context. Features that need
  no path (folding, symbols, expression diagnostics) keep working.
- **Logged once.** The failed build is logged at `error` level with the
  directory and class. The failure is cached in place of the context, so it
  is neither rebuilt nor logged again on later requests.
- **Clearing it.** The cached failure is dropped, and the diagnostic
  re-evaluated, when the editor reports a change inside the repository's
  `.git/` (a repaired `.git/config`, say), or on any configuration change.
  Saving an ordinary document does not retry it. With an editor that has no
  file watcher, change a DMLS setting or restart the server after repairing
  `.git/config`.

Every diagnostic about a reference that did not resolve (`link/missing-file`,
`transclude/missing-file`, `parameters/invalid-value` or `parameters/malformed-path` or `parameters/missing-file` or `system/file/not-readable`, and
`dm.context.build_failure`) carries `data: {"resolution_failure": "<Class>"}`,
the biscuit-file failure class (`InvalidReference`, `MissingContext`,
`NoMatch`, `Io`, `UnsupportedRemote`).

### Layer 0 — Markdown links (`source: darkmatter.links`)

| Code | Meaning |
|------|---------|
| `link/missing-file` | A link path matched no existing file and no open document, resolving `&`, `^`, `@`, `~`, and relative paths as `md compose` does. A file outside the workspace folder is not broken. |
| `link/missing-anchor` | The link resolved to a workspace document, but its `#fragment` anchor does not exist there. The target is parsed for the check; fragments on files outside the workspace file list are not checked. |
| `heading/conflict` | Two or more headings generate the same GitHub anchor slug (carries `relatedInformation` linking the twins). |

### Layer 1 — Wiki links (`source: darkmatter.wiki`)

| Code | Meaning |
|------|---------|
| `link/missing-file` | A `[[target]]` matched no document. |
| `link/malformed` | A `[[target]]` matched multiple documents. |
| `link/missing-anchor` | The file resolved but its `#heading` fragment did not. |
| `link/empty` | An empty target (`[[]]` / `[[\|alias]]`). |
| `link/empty` | An empty heading query (`[[target#]]`). |
| `link/malformed` | A v1-unsupported form (embed, block ref, interwiki). |
| `link/malformed` | Paths in the workspace file list collide under case-fold / NFC normalization (workspace-scope). |
| `link/malformed` | A malformed percent escape, treated literally. |
| `link/malformed` | Resolved to a visually confusing name (e.g. `note.md.md`). |
| `link/malformed` | Resolved by exact text, but a different heading would match by slug. |
| `link/malformed` | A file rename would leave a wiki link with no unique replacement spelling. |

Findings that depend on which files exist wait for the workspace file list,
which DMLS builds in the background after startup: `link/missing-file`,
`link/missing-anchor`, `transclude/missing-file`,
`transclude/cycle`, `link/missing-file`, `link/malformed`,
and `link/missing-anchor` are withheld until the list is ready,
then published. If the walk hit an error, the list is incomplete and the
three `wiki.*` codes stay withheld, since wiki resolution is decided by the
list alone. See [DMLS Indexing](../../docs/lsp/indexing.md).

### Layer 2 — Frontmatter & schema (`source: darkmatter.frontmatter` / `darkmatter.schema` / `darkmatter.style`)

| Code | Meaning |
|------|---------|
| `frontmatter/malformed` | The frontmatter YAML could not be parsed, or a whole YAML document is not one admissible YAML document (see [Whole YAML documents](#whole-yaml-documents)). |
| `schema/malformed` | The `$schema` value is not a valid schema shape. In a standalone schema document this also covers a rejected **outer** declaration — an empty root union, an arm of the wrong type, or an invalid whole-file reference — ranged at that value or arm. An invalid definition *inside* a root-union mapping arm (`count: number(bogus(1))` in `$schema: [{…}]`) is a `schema/conflict` or `schema/cycle` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-readable` or `schema/unknown` at its token instead, like any other definition. |
| `expression/malformed` or `expression/not-allowed` or `internal/bug` or `schema/conflict` or `schema/cycle` or `schema/empty` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-approved/non-interactive` or `schema/not-approved/rejected` or `schema/not-readable` or `schema/unknown` | The schema could not be resolved, merged, or compiled. |
| `expression/malformed` or `expression/not-allowed` or `internal/bug` or `schema/conflict` or `schema/cycle` or `schema/empty` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-approved/non-interactive` or `schema/not-approved/rejected` or `schema/not-readable` or `schema/unknown` | **Warning**, on a schema-trigger file. Discovery skipped the trigger because its envelope or payload failed to load; the other triggers still apply. See below. |
| `parameters/invalid-type` | A value did not match its declared type. |
| `parameters/invalid-value` | A non-type constraint failed (range, length, pattern, enum, …). |
| `parameters/missing` | A required key is absent. **Strict mode only** in frontmatter; always in a whole YAML document; in a Claudine prompt, only a missing `required; eager` input, as a **warning** with or without strict mode — see [Severity](#severity). |
| `output/required-property` | **Warning**, in a Claudine prompt only: a `required` property that is not `eager` is, or may be, missing or invalid when the provider's completion check runs, and nothing the document shows supplies it. Ranged on the property's key under `$schema` (or the `$schema` reference, or the frontmatter mapping, with the declaring file as related information). Source `darkmatter.schema`. See [Claudine prompts](darkmatter/docs/topics/schemas/dmls-schema-support.md#claudine-prompts). |
| `parameters/unknown` | A key the schema does not declare is present. When one declared key is near it, the message ends ``; did you mean `name`?``. |
| `parameters/removed` | A key the schema declares `removed(<replacement>)` is present, whatever its value. Ranged on the key; the message ends with the replacement (``key `fail_fast` has been removed; set fail_fast on a group object``). |
| `parameters/unknown` | **Warning**, on an open object that opts in with `$advise-unknown-keys`: an undeclared key is near exactly one declared key (`promt` beside `prompt`). The value is still accepted; ranged on the key. |
| `parameters/invalid-value` or `parameters/malformed-path` or `parameters/missing-file` or `system/file/not-readable` | A `file(...)`-typed value failed to parse, resolve, or match a file. |
| `schema/malformed` | A callable catalog (`kind: expression-schema` or `kind: mutation-schema`) fails the catalog reader `md schema validate` also runs. The error marks the failing declaration. An invalid type reference marks the reference or its enclosing expression, such as the signature of the failing overload. For an aliased YAML arm, the error marks the alias token. Conflicts and references to a callable used as a type link the other declaration when its source is available. For an embedded built-in without matching local source, the message gives the embedded file label, line, and column. |
| `parameters/invalid-value` | A YAML document of one of Darkmatter's kinds (`schema`, `schema-trigger`, `yaml-schema`) fails a check its definition cannot state, such as an invalid trigger `$path` glob. Ranged on the node the library located. |
| `schema/malformed` | A `suggest(...)` candidate is invalid metadata for its target schema (type, range, integer, length, not-empty, or pattern violation, or unrepresentable number syntax). **Warning.** |
| `schema/malformed` | A recognized standalone SimplifiedSchema envelope is malformed (missing or non-mapping `types`, unsupported tagged-envelope keys, or an invalid payload) and no more precise declaration or definition diagnostic claims the failure. Ranged over the whole schema document. An envelope error comes first: a tagged envelope with an unsupported key reports this code even when a definition inside it is also invalid, matching `md schema validate`. |
| `integration/conflict`, `integration/malformed`, or `integration/missing-file` | **Warning**, on the file whose problem keeps a `register` entry from being used, at the problem's line and column (the top when it has none), whether that file is open or not: the configuration file, at the entry, when the manifest cannot be found, the manifest for its own shape or a member it cannot resolve, otherwise the member (missing, invalid, or remote, or an artifact that is refused). Two manifests that claim one host with different content put it on each manifest, and again at the top of every document such a host identifies. Nothing of that entry is used. An open file keeps its own diagnostics beside it, and the warning is cleared once the problem is fixed. Source `darkmatter.schema`. |
| `integration/always-true` | **Warning**, on the identifying trigger, like `integration/conflict`, `integration/malformed`, or `integration/missing-file`: a registered host's identifying trigger could match on keys `md` owns alone, so the host is not used. |
| `schema/conflict` | **Error**, on the document's frontmatter: two of the selected host's triggers that match it declare a property, or the root rules, in ways that cannot be layered as one host layer ([When two triggers declare one property](../../docs/topics/host-registration.md#when-two-triggers-declare-one-property)). The message names the host, the property or "the root rules", and both trigger files, and each trigger file is related information. No schema applies to the document until the bundle is fixed; a higher layer does not clear it. Source `darkmatter.schema`. |
| `integration/ambiguous` | **Warning**, at the top of the document: two or more registered hosts identify it. It is analyzed as an `md` document; no host's schemas, globals, functions, or lifecycle apply. Source `darkmatter.schema`. |
| `lifecycle/unknown` | **Warning**, at the key. A root key is a lifecycle event only a registered host has (Claudine's `success`, say), but that host does not identify the document, so the key is ordinary data here and its stack never runs as one. The message names the host. A key no registered host uses as an event is never reported. Source `darkmatter.schema`. |
| `lifecycle/invalid-value/duration` | **Error**, at the `delay` key. A `retry` or `resume` long form's `delay` is a literal the duration grammar refuses (`delay: "2 mins"`, `delay: 0s`), so the host refuses the document before its recovery can run. A value is a number with a unit of seconds, minutes, or hours (`30s`, `0.5s`, `2 min`, `1 hour`); a `{{ … }}` delay is checked only when the action fires. `detail.reason` is `malformed`, `non_positive`, or `out_of_range`, `detail.property` names the authored path (`failure[0].resume.delay`), and a malformed value's `detail.duration_fault` says which rule it breaks. Checked by the host's own lifecycle parser, in Markdown frontmatter and YAML sequences alike. Source `darkmatter.frontmatter`. |
| `style/unknown` | A `style:` key the style schema does not recognize. |
| `style/deprecated` | A deprecated `style:` key (a canonical replacement exists). |
| `expression/malformed` | An `expression`-typed value that does not parse. Emitted only for untagged single-line plain and quoted scalars; block and tagged values keep the schema problem. Pending `{{ … }}` / `$(…)` values are deferred. |
| `expression/malformed` or `lifecycle/invalid-value/call-shape` or `lifecycle/unknown` or `expression/arguments/missing` or `expression/arguments/too-many` or `expression/arguments/invalid-type` or `lifecycle/invalid-value/set-destination` or `lifecycle/not-allowed/shell-call` | **Error.** A lifecycle action written as one call (`- info('done')`, `finalize: stop()`) that the document's host refuses before anything runs. One finding per refused scalar, ranged on what went wrong. See [Lifecycle actions written as calls](#lifecycle-actions-written-as-calls). Source `darkmatter.frontmatter`. |
| `condition/undefined-untyped` or `interpolate/undefined-untyped` | **Warning (advisory).** A bare root of an `expression`-typed value that is an undeclared document property: valid, of unknown type, and `null` unless supplied at runtime. A root is classified against the binding view of its site: inside a lifecycle stack of the document's host (md's `initialize`, `composed`, `failed`, `cancelled`, `finalize`, or a host's events from its [lifecycle artifact](../../docs/topics/lifecycle/host-artifact.md), such as Claudine's `start` and `success`) that event's view, which declares `err` and `timing`; elsewhere Darkmatter's baseline view, where `err` and `timing` are document properties like any other. A global the document's host declares (a registered host's global catalog, its `namespace-schema` files: Claudine's `seq`, `loop`, and `group`) is never reported, inside a stack or not. `current` is a reserved namespace and is never reported. |
| `condition/undefined-untyped` or `interpolate/undefined-untyped` | **Warning (advisory)**, matching `md compose`'s code, message, and severity, under both `expressions.strict` settings. A constant member read (`server.nmae`, `fm.server.nmae`, `server["nmae"]`) whose base's known type is a closed object, or a union of closed objects and `null`, that does not declare the member, in a frontmatter `{{ … }}` span, an `expression`-typed value, or the condition or either value branch of a top-level frontmatter `$( … )` ternary. Ranged on the member name (on the quoted key of a bracket read). Every branch and callback body is checked, including ones composition would not run, by the same classifier and absence rules as `md compose` (see [Misspelled members](../../docs/topics/darkmatter-expressions.md#misspelled-members)). While the document's schema still has unresolved slots and no resolved schema has been published, members are checked against the unresolved schema, whose declarations slots never change. Both value branches of a `$( … )` ternary are checked without running anything, as is a piece holding a `{{ … }}` placeholder inside a quoted string (the placeholder is checked as its own span, once); a piece whose placeholder sits outside a string is skipped, as composition skips it. Ternary pieces get member warnings only, never call findings, as in composition. Not reported inside a lifecycle stack, with one exception: in a stack of a host whose lifecycle artifact publishes its error codes, an `err.detail.<field>` read where a guard proves the code (`err.code == '<code>'` before it in a `&&` chain, in a ternary's condition when the read is in its `then` branch, or in the `when` of an enclosing item whose `then:` holds it) is reported, on the field name (the quoted key of `err.detail['<field>']`), when no proven code declares the field; `err.cause.detail.<field>` is checked the same way under a guard proving `err.cause.code` ([Error codes in a handler](darkmatter/docs/topics/lifecycle/host-artifact.md#error-codes-in-a-handler)). |
| `expression/unknown` | **Error.** A call to a function outside Darkmatter's closed catalog, ranged on the function name, in every branch. Compose fails on the call. Also checked in every `{{ … }}` span and `when` condition inside a lifecycle stack of the document's host. |
| `expression/unknown` | **Error**, under both `expressions.strict` settings. A dotted `current` read whose first member the document's host does not have, which `md compose` (or the host, such as Claudine) fails on when it evaluates the read; `md compose` reports that failure under this same code in both Darkmatter and Claudine. Under Claudine, `current.claudine_pidd` (a misspelled PID) and a read through the removed `ctx` nesting under `current` are reported; `current.claudine_pid` is not. Under `md`, or a host that does not extend `current`, `current.claudine_pid` is reported too. Ranged on the member name, with the message composition gives. Checked wherever call diagnostics are, lifecycle stacks included: every frontmatter `{{ … }}` span, expression-typed values (lifecycle `when` guards, loop predicates, sequence task guards), and both branches of a `$( … )` ternary. Bare `current`, a member a known member returns (`current.branch.name`), and a member or bracket step on bare `current` (`(current).x`, `current['x']`, which read the key listing's `null` placeholder) are never reported. |
| `expression/not-allowed` | **Error.** A read, inside a lifecycle stack of the document's host, of a global the event's binding view declares unavailable: `err` in md's `initialize` or `composed` (Claudine's `initialize`, `start`, `success`, or `loop`), which handle no failure. The message names the event and the view's reason. Checked in `{{ … }}` spans at any depth of the stack, `when` conditions, and expression-typed values. It never falls back to a frontmatter key of the same name, so an `err:` key does not silence it. A global from the host's namespace catalog is never reported, because the editor cannot know whether the stack runs inside a loop or a group. |
| `expression/unknown` | **Warning.** A string compared with `err.code` or `err.cause.code` is outside the selected host's active surface. Built-in `md` and Claudine use closed inventories, so retired, unknown, and out-of-surface codes are reported. Detail carries `what: error-code` and the compared `name`. A proven classification also checks detail members; an undeclared member uses `what: member`. External hosts retain their published code inventories and the open fallback when none was supplied. Completion uses the same surface, while `type`, `subtype`, and `kind` conditions narrow the common template detail independently for error and cause. |
| `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many` | **Error.** A function call Darkmatter's design-time check proves wrong, so `md compose` rejects the document: an argument that can never bind (`min(flag, 5)` with `flag: boolean(required)`), a wrong argument count, or an ambiguous overload. Ranged on the argument, or on the whole call for a count or overload problem. Checked in every branch, including ones that never run. Emitted on Expression-typed values, every frontmatter `{{ … }}` span, and `when` conditions inside lifecycle stacks. Inside a lifecycle stack each call is typed at its site exactly as the document's host types it before launch (`md compose`, or a host such as Claudine through its [lifecycle artifact](../../docs/topics/lifecycle/host-artifact.md)): narrowed by the enclosing `when:` items, until a `set` writes the guarded property, and never across events. Under a host, its own events (Claudine's `start`, `success`, `blocked`, `failure`, and `loop` gate) and its verbs' operands (`say`, `speak`, `effect`, `notify`, `retry`/`proxy`/`prep` `with:` values, `resume`, `break`, `defer`) are such sites; a Darkmatter spelling the host renamed (`composed` under Claudine) is not a stack, and the host refuses the document before launch. |
| `directive/invalid-option` or `directive/malformed` or `directive/unclosed` or `directive/unopened` | A malformed `::map` / `::filter` region or opener: an unpaired or crossed wrapper, a bad source, an unknown or duplicate option, a bare flag, an unquoted or empty value, `while` with `until`, or `sort-order` without `sort`. Ranged on the offending token. |
| `collection/untyped-source` / `collection/untyped-source` | A source with no iterable declaration in the effective schema. An error unless the untyped-source recovery is allowed, which the editor does not assume. |
| `collection/not-iterable` | A source known not to be iterable. |
| `expression/malformed` or `expression/not-allowed` | A callback that does not parse or binds a protected name (`ctx`, `null`, a host global). |
| `expression/invalid-type` | **Error**, under both `expressions.strict` settings, matching `md compose`, which rejects the document under the same code. An object spread (`{ ...base, key: value }` copies the fields of `base`, then sets `key`) whose operand can never be an object or `null`: `{{ { ...5 } }}` or `{{ { a: 1, ...[1, 2] } }}` is reported with the message `object spread requires an object or null, found number` (or `array`), ranged on the operand alone (`5`, `[1, 2]`). An operand that is an object, `null`, or of unknown type (an undeclared property) is not reported, and nothing is evaluated to decide it. Checked everywhere call diagnostics are: body `{{ … }}` spans, frontmatter `{{ … }}` values, expression-typed values, and `when` conditions. Every spread operand is still analyzed when a later field overwrites the keys it supplies, so a bad call inside it is reported too. |
| `collection/invalid-type` | A pattern that cannot bind its entry, or a mapped result the body pattern cannot bind. |
| `directive/invalid-option` | A `sort=` key that is provably not a number or a string. |
| `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many` | **Warning.** A call argument that might not bind, such as typed text passed to a number (`min(count, 5)` with `count: string`). With `expressions.strict`, also an argument that may be `null` where the parameter rejects it, or whose type is unknown. |
| `expression/arguments/invalid-value` | **Warning**, matching `md compose`, which reports the same warning and still composes. A `file_exists` (or `fileexists`) call whose argument is literal text that is not a well-formed file reference (`file_exists("https://")`, `file_exists("")`), so the call can only return `false`; ranged at the literal. A variable argument, even one of type `string`, never warns, and nothing is read to decide it. Shown under both `expressions.strict` settings. |
| `dm.expression.incomplete_analysis` | **Warning**, under both `expressions.strict` settings. A call to a host function whose facts cannot be trusted: the facts artifact is absent, unreadable, invalid, generated from another version of the catalog, or lacks a valid entry for the function. A registered host never produces it in the editor: a registration whose facts artifact has any of these problems is refused whole with `integration/conflict`, `integration/malformed`, or `integration/missing-file`, so none of its functions applies. It comes from a host function set a tool builds for analysis only. The call is still a known function, but it gets no argument-type category and its guard narrows nothing, because only the host's runtime knows its facts. The message names the function and the reason. Ranged on the whole call, on every surface that gets call diagnostics. Regenerating the artifact clears it. See [Host Expression Functions](../../docs/topics/host-functions.md). |
| `expression/not-allowed` | A `{{ … }}` inside a quoted string literal on a single-pass lifecycle surface — a whole-value verb operand (in a list item, a `then`/`else` body, a dictionary event, or `loop.gate`), a `set` or `with` value, or a `when` / `while` / `until` predicate — where it is never interpolated. A `when` is checked wherever the selected host's recursive lifecycle schema types it as an expression, including nested `then`/`else` bodies. The editor does not enforce the five-level conditional limit; the runtime parser rejects a sixth level before launch. Offers **Rewrite with + concatenation** when a safe rewrite exists (not for folded or tagged scalars, or a literal that spans lines). |

Every schema-validation diagnostic, including parameter type/value checks,
required or unknown properties, file references, and `type-definition`/`schema`
meta-type failures, carries
the validator's JSON Pointer in `data.instance_path`, beside its range. The
range alone does not say which list item or field failed: a list item shares
its line with its first field, and a missing key ranges its parent mapping.
The message is the validator's own text; unlike `md schema validate`, it does
not append the failing property's schema description. Hover on the key shows
that description (for example, the guidance Claudine's schema gives on
`composed`).

```yaml
content_policy:
  - TimeSensitive
  - rule: TimeSensitive
    action: delete   # parameters/invalid-value, data: {"instance_path": "/content_policy/1/action"}
  - action: archive  # data: {"instance_path": "/content_policy/2"}
```

The pointer is the same one `md schema validate --output json` reports as
`path`: a missing or unknown key's pointer names the parent object, and the
message names the key. A file-reference failure carries both keys,
`{"instance_path": "/spec", "resolution_failure": "NoMatch"}`.

#### Lifecycle actions written as calls

A lifecycle action can be written as one call in a YAML string, as a list
item or as the whole value of a stack root (an event, or a `loop:` block's
`gate:`):

```yaml
initialize:
  - set_frontmatter(spec, 'open-rulings', [])
finalize: info('done')
```

DMLS gives each such string to the host's own lifecycle parser, the one
that reads the document before it runs, and reports what that parser
refuses. Nothing is run to find out. Every refusal is one **Error** with the
code the host would raise, so a `failure` handler can match the same
`err.code`:

| You wrote | Code | Ranged on |
|-----------|------|-----------|
| `- info('a' +)` | `expression/malformed` | the token the parser stopped at (`)`) |
| `- info('a') + 1`, or `finalize: stop` (a root string is always a call: write `stop()` or `[stop]`) | `lifecycle/invalid-value/call-shape` | the whole value |
| `- bogus('x')` under a host that rejects unknown verbs (Claudine) | `lifecycle/unknown` | the verb's name |
| `- set_frontmatter(spec, 'x')` | `expression/arguments/missing` | an empty range before `)`, where the operand goes |
| `- info('a', 'b')` | `expression/arguments/too-many` | the first operand too many (`'b'`) |
| `- shell(true)`, `- shell(keys(spec))` | `expression/arguments/invalid-type` | the operand |
| `- set(key, true)` with a computed destination | `lifecycle/invalid-value/set-destination` | the destination |
| `- shell('echo ' + err.message)` | `lifecycle/not-allowed/shell-call` | the read (`err.message`) |

Each finding carries the parser's typed detail in its event
(`data.user_event.detail`): `property` (the authored path, such as
`composed[0]` or `loop.gate`), `event`, and the facts of its kind, such as
`name`, `argument_count`, and `signatures` for an operand count, and
`mapping_options` when the verb's mapping form takes options the call cannot
pass (`edit('./a.md', true)`).

What else to know:

- **The outer name is a verb, not a function.** `info` in `info('done')` is
  never reported as an unknown expression function. Each operand is an
  ordinary expression of the event it is in, checked like a `{{ … }}` span:
  `- info(unknownfn(1))` reports `expression/unknown` on `unknownfn`, and
  `- info(err.message)` in an event without `err` reports
  `expression/not-allowed` on `err.message`.
- **The host's policy decides an unknown verb.** `md` ignores a verb it does
  not know or does not provide (`say`, `proxy`, …), so `- say('hi')` in an
  `md` document reports nothing, not even about its operands. Claudine
  rejects one.
- **A `shell(…)` command is fixed before any event fires.** Its bytes are
  approved before the document runs, so a read of a value that only exists
  later (`err`, `timing`) is refused in every branch, including a `when:`
  branch that never runs. A value only the host knows to be late (a
  sequence's `seq.index`) is left to the host.
- **One finding per scalar.** The schema validator reads the same string
  with the same parser and would report a generic `parameters/invalid-value`
  or `parameters/invalid-type` at the same `data.instance_path`; DMLS drops
  that one and keeps the classified finding.
- **Where a call cannot stand, the schema reports it.** A call as a whole
  `then:` or `else:` value, or as a key beside `when:`, keeps the schema's
  `parameters/invalid-value`. A bare verb item (`- stop`) and a mapping
  action (`- info: "…"`) are not calls.
- **Quoting does not change the verdict.** A single-quoted, double-quoted
  (with escapes), literal block (`|`), or folded block (`>`) value is decoded
  first. A single-line plain or quoted value is ranged exactly; a block,
  folded, or tagged value, and an alias (`- *call`), is ranged on the whole
  value as written, the alias token for an alias.

#### Whole YAML documents

A `.yaml` / `.yml` file (any letter case) is judged by the schema its `kind`
or root `$schema` selects, with the same codes, ranged the same way
([DMLS Schema Support](../../docs/topics/schemas/dmls-schema-support.md#yaml-documents)
has the full table). A configuration file (`.darkmatter.yaml` or
`.claudine/config.yaml` directly under the home or the repository root) is
judged by its scope's configuration contract instead, whatever its `kind` or
`$schema`
([Configuration files](../../docs/topics/schemas/dmls-schema-support.md#configuration-files)):

- a file that is not one admissible YAML document gets one
  `frontmatter/malformed` error and nothing else; for a repeated key it
  is ranged on the repetition, with the key's first spelling as related
  information;
- a callable catalog stays claimed by its kind even when it fails: its
  callable failures are `schema/malformed` errors, a root `$schema`
  in it is ordinary data, never a fallback, and a `Name@file` in it is refused
  without reading the file. While it fails, `kind`-field completion and hover
  are unavailable; type-grammar authoring inside `types` still works;
- a `kind` only a registered host's `kind: yaml-schema` file claims is
  judged by that definition, below the built-in and local definitions, under
  the registrations installed for the file's configuration; a registration
  change re-prepares the file without a restart;
- a `kind` that cannot select its definition (claimed twice, including by
  two registered hosts that define it differently, reserved by a failed
  definition, unavailable) is one `expression/malformed` or `expression/not-allowed` or `internal/bug` or `schema/conflict` or `schema/cycle` or `schema/empty` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-approved/non-interactive` or `schema/not-approved/rejected` or `schema/not-readable` or `schema/unknown` error on the `kind`
  value, with the definition files as related information;
- a problem with the document is coded and ranged as in frontmatter, and a
  missing required key and an undeclared key are errors in either mode;
- in a `kind: namespace-schema` file, a `category(...)` annotation that the
  file's `categories:` list does not name is a `schema/unknown` error
  (`detail.reason: undeclared_category`, with `category`, `property`, and
  `namespace_file`); a blank entry is `schema/malformed` and a repeated one
  `schema/conflict`, linked to the first. An annotation the file wrote is
  ranged on the annotation. One a library it imports wrote is ranged on the
  file's `categories:` list, with the annotation in the library as related
  information, and an unsaved edit of the library updates it. Either way the
  event in `data.user_event` is located at the annotation:

  ```yaml
  # schemas/run.yaml: the error is on `- Pass`, linked to library.yaml line 4
  kind: namespace-schema
  namespace: run
  categories:
      - Pass
  $schema:
      $extends: run@./library.yaml   # library.yaml: count: number(category(pass))
  ```

  Host registration refuses the same bundle with a warning on the library, at
  the annotation, with the namespace's list as related information;
- each problem is published once: in a claimed `kind: schema` or
  `kind: schema-trigger` file, a definition problem is the kind's, so the
  envelope's whole-document `document_malformed` / `prepare` error is not
  repeated beside it, and a trigger's grammar failure is its
  `parameters/invalid-value`, on the offending node.

No Markdown body diagnostic (directives, interpolation, shell) runs on a YAML
file.

#### Beyond the document under edit

Two Layer-2 behaviors reach beyond the Markdown document under edit:

- **Standalone schema documents own their problems.** When a schema YAML file
  is itself open, its `invalid_suggestion` warnings and `document_malformed`
  error are published on that document — they are never duplicated onto the
  Markdown documents whose `$schema` consumes it.
- **Skipped trigger schemas are published on the envelope.** When trigger
  discovery skips an envelope that cannot be loaded (invalid YAML, a
  malformed match, or a payload that does not resolve, merge, or compile),
  DMLS still installs every other valid trigger and publishes a
  `expression/malformed` or `expression/not-allowed` or `internal/bug` or `schema/conflict` or `schema/cycle` or `schema/empty` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-approved/non-interactive` or `schema/not-approved/rejected` or `schema/not-readable` or `schema/unknown` **warning** on that envelope file (even when it
  is not open or lies outside the workspace). The message names the trigger,
  the reason, and that it was ignored, the same text `md` prints:

  ```text
  ignoring invalid schema trigger /repo/schemas/memory.yaml: invalid schema-trigger: schema-trigger envelope supports only `kind`, `name`, `description`, `match`, `$schema`, and `types`; found unknown keys: title, notes
  ```

  A closed envelope's warning sits at the start of the file, or at the start
  of the line a YAML error reports. When the failure lies in a payload or
  import file, that file is attached as related information at its start,
  and the warning stays at the start of the trigger file. Through a chain
  of schema files the related file is the one that wrote the rejected
  schema. A cause that names no file (a payload or import that does not
  exist) has none. Registries are first
  prepared at startup, so a broken envelope in a workspace folder's schema
  roots is reported before any document opens. Each envelope's warning is
  published once, however many scopes skip it, and cleared when the file is
  repaired, deleted, or no longer skipped by any prepared scope; an unchanged
  refresh publishes nothing. The skipped trigger contributes nothing to the
  documents it would match: no validation, completion, or hover. A YAML file
  that does not
  [claim the envelope](../../docs/topics/schemas/definition.md#which-files-claim-the-envelope)
  is never diagnosed this way. See
  [Failures](../../docs/lsp/indexing.md#failures).
- **An open envelope keeps its strict authoring check.** While a trigger file
  is open, its buffer is checked directly, as the `kind: schema-trigger`
  YAML document it is. A buffer that is not valid YAML gets a
  `expression/malformed` or `expression/not-allowed` or `internal/bug` or `schema/conflict` or `schema/cycle` or `schema/empty` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-approved/non-interactive` or `schema/not-approved/rejected` or `schema/not-readable` or `schema/unknown` **error** instead of the warning, from the reported
  line and column to the end of that line. A buffer that loads but breaks the
  trigger's definition (an unsupported key, a wrong `match` type) gets the
  definition's errors on the offending keys and values, and one that breaks
  the trigger grammar (a bad `$path` glob, an empty `match`) a
  `parameters/invalid-value` error on the offending node. A buffer whose envelope
  loads, but whose saved file discovery skipped (for example, its payload is
  missing), shows the warning over the YAML error's span or the whole
  file. Closing the file publishes the closed-file warning again if the
  trigger is still skipped. The strict check never turns the skip into a
  failure of the documents the trigger would match.

### Layer 3 — Darkmatter DSL (`source: darkmatter.compose` / `darkmatter.security`)

| Code | Meaning |
|------|---------|
| `directive/unknown` | A `::` keyword the DSL does not recognize. |
| `directive/unclosed` | A `::block` / `::shell-block` / disclosure triple left unclosed. |
| `directive/unopened` | A `::end-block` closer with no matching opener. |
| `directive/invalid-option` | An option key a directive family does not recognize. |
| `directive/invalid-option` | **Error.** A `::file` / `::url` `interpolate=` value composition rejects: anything but a boolean word (`true`/`false`, `yes`/`no`, `on`/`off`, `1`/`0`, any case) or an unquoted `null`. A quoted `"null"` is text and is rejected; a missing value is reported at the key, any other at the value. The editor and `md compose` share one validator, so they reject the same spellings. A value holding a `{{ … }}` expression is not judged: composition evaluates it first, and only its result can be wrong. |
| `directive/malformed` | A `::disclosure` triple left structurally malformed. |
| `transclude/missing-file` | A `::file` / `::code` / `::toc-linking` target matched no file. |
| `transclude/missing` | **Warning.** A whole-value `::file`, `::code`, or `::url` expression is statically nullable and is not narrowed by an enclosing guard. |
| `transclude/cycle` | A `::file` / `::code` transclusion cycle (ancestry in `relatedInformation`). |
| `expression/malformed` | A malformed `{{ … }}` interpolation or `when=` expression. |
| `condition/undefined-untyped` or `interpolate/undefined-untyped` | **Warning** (advisory), matching `md compose`. An identifier, in any operand position and ranged at itself, whose root is an undeclared document property: no frontmatter key, schema-declared property, or function names it, and Darkmatter's binding model does not classify it as a reserved namespace (`fm`, `ctx`, `env`, `current`) or the `null` literal. `doc` and `current_env` are ordinary property names. A bare runtime-context name such as `repo` is a document property, never `ctx.repo`. The message says the property is valid, of unknown type, and `null` unless supplied at runtime. (A key the effective schema declares counts as known even when the document does not set it — it is a compose-time parameter.) Handled absence stays silent, as at compose time: a fallback primary (`x \|\| "d"`), a ternary condition, a direct argument to a parameter that declares `\| null`, whatever the function returns, unless the call is itself another call's argument (`is_null(x)`, `is_empty(x)`, `file_exists(x)`, `trim(x)`, `lower(x)`, `x && …`, a host function's `string \| null` parameter; never a plain `unknown` one, and an overloaded function only when every signature taking that many arguments declares it), and a read an enclosing branch proves present — the true branch of its ternary condition (`x ? x : "none"`) or a later `&&` operand (`x && lower(x.name)`). `min(x, 5)` and `is_empty(trim(x))` still warn. The false branch does not inherit the condition's proof (`x ? "some" : x` still warns), and a proof of `x.a` covers neither `x` nor `x.b`. The branch facts are Darkmatter's own, shared with compose. Unlike compose, both ternary branches are checked, each with its own side's facts. A document without frontmatter is never diagnosed, since any name could be a `--set` value. A subtraction whose whitespace-free text is a frontmatter key (`foo--bar`, `a- b`) is reported once, over the subtraction, with a quick-fix. Content inside a `{{{ … }}}` literal is inert and never diagnosed. Also emitted on Expression-typed frontmatter values (`source: darkmatter.frontmatter`). |
| `condition/undefined-untyped` or `interpolate/undefined-untyped` | **Warning** (advisory), matching `md compose`. As in frontmatter: a constant member read that the base's known closed object type does not declare, ranged on the member name, in every branch of every body `{{ … }}` span, directive `when=` condition, and `::map`/`::filter` gate and callback, with each site's guards applied. A typed base can come from the schema, a literal `load_data` contract (`map(load_data("hosts.yaml", "{ name: string }[]"), h => h.nmae)`), a callback item, a literal object, or a function's return type. `md compose` reports only the reads it evaluates, so a read in an unchosen branch or a callback over an empty list is reported here and not there. |
| `expression/unknown` | **Error**, matching `md compose`, which fails on the call. A call to a function outside Darkmatter's closed catalog, ranged on the function name and reported in every branch. Unlike the advisory, it is reported on a document without frontmatter too. |
| `expression/unknown` | **Error.** As in frontmatter: a dotted `current` read whose first member the document's host does not have, ranged on the member name, in every branch of every body `{{ … }}` span, directive `when=` condition, and `::map`/`::filter` gate and callback. `md compose` fails on the read when it evaluates it, under this same code, so a read in an unchosen branch is reported here and not there. |
| `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many` | **Error**, matching `md compose`, which rejects the document. As in frontmatter: a call argument that can never bind, a wrong argument count, or an ambiguous overload, in every branch of every body `{{ … }}` span and every directive `when=` condition, including the body of a `::block` whose condition is false. Types come from the document's `$schema` alone, narrowed by guards (`is_number(foo) ? min(foo, 5) : 0` is silent); a frontmatter value never narrows a type. Fenced code and `{{{ … }}}` literals are not checked. |
| `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many` | **Warning.** As in frontmatter; see [Severity](#severity). |
| `expression/arguments/invalid-value` | **Warning.** As in frontmatter: a malformed literal file reference makes the call always `false`. |
| `dm.expression.incomplete_analysis` | **Warning.** As in frontmatter: a host function call whose facts artifact cannot be trusted gets no category or narrowing. |
| `code-block/unknown` | A fenced-code language token no grammar recognizes (with a nearest-match suggestion). |
| `shell/not-approved/rejected` | A `::shell` / `::shell-block` / `$()` command the shell policy disallows. |
| `shell/malformed` | A frontmatter `$()` suffix `md compose` would reject, ranged at the suffix: an unrecognized suffix or text after a suffix (the message lists all five: `::ok`, `::exit-code`, `::result`, `::timeout:<seconds>`, `::no-cache`), an empty `::`, a repeated suffix, a second result suffix (the message names both), or an invalid timeout. Source `darkmatter.compose`. |

The `darkmatter.markdown` source is reserved for CommonMark/GFM structural
problems and grows without renaming the codes above.

## Severity

Most schema value problems (`parameters/invalid-type`, `parameters/invalid-value`, and
`schema/malformed`) and `yaml_parse`
are **errors**. Two codes vary with `schema.strict`:

| Code | Non-strict (default) | Strict |
|------|----------------------|--------|
| `parameters/unknown` | Warning | Error |
| `parameters/missing` | *not emitted* | Error |

In a whole YAML document both are **errors** in either mode: nothing is
injected into it later, and `md schema validate` fails on both.

In a Claudine prompt, a missing `required; eager` input is a `parameters/missing`
**warning** with or without strict mode, and a missing `required` property that is not
`eager` is never `parameters/missing`: it is judged for the completion check
and reported, if at all, as an `output/required-property` warning.

`parameters/missing` is suppressed by default because `required` is a compose-time
contract (the value is injected via CLI / seed / interactive prompt), so a
statically-absent required key is not an editor error. Turn on strict mode when
you want edit-time enforcement of required keys.

The expression family follows one ladder: a **warning** means the construct
*might* be wrong, an **error** means it *will never work*.

| Code | Severity |
|------|----------|
| `expression/malformed` on a schema-typed frontmatter value | Error |
| `expression/malformed` on a body `{{ … }}` span | Warning (the braces may be foreign template syntax) |
| `condition/undefined-untyped` or `interpolate/undefined-untyped` | Warning (advisory: the property is valid) |
| `condition/undefined-untyped` or `interpolate/undefined-untyped` | Warning (advisory: the lookup returns `null`, and runtime data may still hold the member) |
| `expression/unknown` | Error (the function catalog is closed) |
| `expression/unknown` | Error (the read fails when it is evaluated) |
| `expression/not-allowed` | Error (the read fails when the stack runs) |
| `expression/unknown` | Warning (the comparison never holds) |
| `expression/not-allowed` | Error |
| `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many` | Error (`md compose` rejects the document) |
| `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many` | Warning (the call may fail for some values) |
| `expression/arguments/invalid-value` | Warning (the call is valid but can only return `false`) |
| `dm.expression.incomplete_analysis` | Warning (nothing is known about the call; it may still be right) |
| `lifecycle/unknown` | Warning (the key is data here, which may be what the author meant) |
| `lifecycle/invalid-value/duration` | Error (the host refuses the document) |
| A lifecycle call's `expression/malformed`, `lifecycle/invalid-value/call-shape`, `lifecycle/unknown`, `expression/arguments/*`, `lifecycle/invalid-value/set-destination`, or `lifecycle/not-allowed/shell-call` | Error (the host refuses the document) |
| `integration/conflict`, `integration/malformed`, or `integration/missing-file`, `integration/always-true`, `integration/ambiguous` | Warning (analysis continues as `md`) |
| `schema/conflict` | Error (the host's schema cannot be prepared; `md` refuses the document too) |

### Call diagnostics

Every function parameter has a declared type: `min(a: number, b: number)`
takes two numbers. As you type, DMLS compares the type of each argument with
the type of its parameter and places the pair in one of five **argument-type
categories**. The category decides whether you see an error, a warning, or
nothing.

This document has one call per category:

```markdown
---
$schema:
  size: number(required)    # always a number
  maybe: number             # optional, so a number or null
  count: string             # optional, so text or null
  flag: boolean(required)   # always true or false
size: 2
maybe: 3
count: "4"
flag: true
untyped_var: 1              # not in $schema, so its type is unknown
---
{{ min(size, 5) }}
{{ min(maybe, 5) }}
{{ min(count, 5) }}
{{ min(untyped_var, 5) }}
{{ min(flag, 5) }}
```

| Category | Call above | Non-strict (default) | Strict |
|----------|------------|----------------------|--------|
| 1, always binds | `min(size, 5)` | *not emitted* | *not emitted* |
| 2, fits but may be `null` | `min(maybe, 5)` | *not emitted* | Warning (`expression/arguments/invalid-type`) |
| 3, might not bind | `min(count, 5)`: text converts to a number only when it is numeric | Warning (`expression/arguments/invalid-type`) | Warning (`expression/arguments/invalid-type`) |
| 4, type unknown | `min(untyped_var, 5)` | *not emitted* | Warning (`expression/arguments/invalid-type`) |
| 5, never binds | `min(flag, 5)`: no boolean is a number | Error (`expression/arguments/invalid-type`) | Error (`expression/arguments/invalid-type`) |

Each call diagnostic comes from Darkmatter's argument checker. Its editor
metadata and finished event both carry the declared parameter type and
design-time argument type when known. The example shows those fields:

```json
{
  "code": "expression/arguments/invalid-type",
  "severity": 2,
  "data": {
    "expected_type": "number",
    "actual_type": "string | null",
    "user_event": {
      "code": "expression/arguments/invalid-type",
      "severity": "warn",
      "detail": {
        "name": "min",
        "expected_type": "number",
        "actual_type": "string | null",
        "certain": false
      }
    }
  }
}
```

The editor metadata has null types for a finding about the whole call
rather than an argument. The classified `user_event.detail` omits unknown
optional types. The incomplete-analysis advisory keeps its own routine
record.

Category 5 is always an error and category 1 is always silent. Strict mode
(`expressions.strict`, see [Configuration](#configuration)) adds warnings for
categories 2 and 4. The default reflects one principle: an untyped value gets
the benefit of the doubt, and an optional value is not flagged for being
optional, since nearly every typed property is. As soon as a declared type
might not fit, DMLS warns.

**An error is proven; a warning is possible.** A proven argument error
means no value of the argument's type can ever bind, so the call fails on
every run. Wrong argument counts (`min(1)`) and calls that match more than one
signature are errors too. An argument warning means the call works for
some values and fails for others; the document still composes, and the value
is checked when the call runs. Silence means "not proven wrong", not "proven
right": a silent call can still fail at runtime, for example when a value
breaks a constraint.

**Types come from `$schema` alone.** DMLS reads each variable's declared type,
never its frontmatter value: `maybe: 3` above does not make `maybe` required,
because a `--set` value, a caller, or interpolation can replace it at compose
time. A variable the schema does not declare, a path below a top-level
property (`meta.count`), and the result of another call or operator
(`maybe || 0`) all have an unknown type (category 4). A guard narrows a type
inside the branch it protects, so `is_number(foo) ? min(foo, 5) : 0` is silent
when `foo` is declared as text or a number.

**Every branch is checked**, including one that never runs: the false side of
a ternary, both operands of `||` and `&&`, and the body of a `::block` whose
condition is false. `true ? 'ok' : min(flag, 5)` is still an error, because
`md compose` rejects it. Fenced code and `{{{ … }}}` literals are not
expressions, so they are never checked.

**Darkmatter decides, DMLS displays.** The categories come from Darkmatter's
library, from the same design-time [call check](../../docs/inline/call-check.md)
that `md compose` runs before it evaluates anything. DMLS has no type,
conversion, or category rule of its own; it only maps a category to a
severity. That is why the editor and composition agree: an
argument error appears on exactly the calls that make `md compose`
reject the document, and composition rejects nothing the editor shows as a
warning or leaves silent. How each type converts to another is described in
[Type Coercion](../../../simplified-schema/docs/topics/conversion.md#type-coercion).

The message names the function, the parameter, both types, and the category
with its reason:

```text
min: argument 1 (`a`) is boolean, expected number (category 5: no value of that type can bind)
min: argument 1 (`a`) is string | null, expected number (category 3: some values of that type convert and others do not)
min: no signature takes 1 argument; expected min(a: number, b: number): number
```

An argument problem ranges the argument (`flag`); a wrong argument count or an
ambiguous call ranges the whole call. To hide one kind in your editor,
suppress its code; the category number stays visible in the message.

#### Fixing a call diagnostic

| You see | Example | Fix |
|---------|---------|-----|
| Error, category 5 | `min(flag, 5)` with `flag: boolean(required)` | Pass a value of the parameter's type, or correct the schema if the declared type is wrong (`flag: number(required)`). |
| Error, a literal that cannot convert | `number("pear")` | Fix the literal, or give a fallback the function returns instead: `number("pear", 7)` is silent and returns `7`. |
| Error, wrong argument count | `min(1)` | Supply the arguments the signature in the message lists: `min(1, 5)`. |
| Warning, category 3 | `min(count, 5)` with `count: string` | Declare the type the function needs: `count: number`, or `count: numberlike` to keep numeric text as written. Or convert with a fallback, `min(number(count, 0), 5)`, whose outer `min` call receives the declared `number` result of `number(…)`. The inner call is checked separately; a function result is not unknown merely because the call has not run. |
| Warning, category 3, a union | `min(foo, 5)` with `foo` declared as `[string(required), number(required)]` | Narrow it with a guard: `is_number(foo) ? min(foo, 5) : 0`. |
| Strict warning, category 2 | `min(maybe, 5)` with `maybe: number` | Make the property required (`maybe: number(required)`), or guard the call: `maybe != null ? min(maybe, 5) : 5`. |
| Strict warning, category 4 | `min(untyped_var, 5)` | Declare the variable in `$schema`: `untyped_var: number(required)`. |

#### `load_data` data diagnostics

`load_data(file, as?, options?)` gets the same call check, plus a few
data-specific errors. Each one is proven from literal arguments alone, and
`md compose` rejects the document with the same code before it reads anything:

| Code | When | Ranged at |
|------|------|-----------|
| `data/invalid-option`, `data/not-allowed` | The literal `as` contract is not an object or list type, or names a `@this` import. | `as` |
| `data/ambiguous` | The file is CSV or TSV and `as` cannot describe its rows (it mixes object and list rows, or its elements are not rows), or the options say `header: false` (or a value that converts to it, such as `"false"`), which reads rows by position, and `as` asks for object rows. The format is known from a literal `format` option or a literal file extension. | `as` |
| `data/invalid-option` | A literal options value, converted to its field's type (`{delimiter: 10}` is `"10"`), is wrong for the format: a `delimiter` that is not one ASCII character, is a double quote, CR, or LF, or is not a tab on TSV; or a `delimiter` or `header` on a non-tabular format. | the options argument |

```markdown
{{ load_data("rows.csv", "{ name: string }[]", {header: false}) }}   row_shape_conflict at "{ name: string }[]"
{{ load_data("rows.tsv", "string[]", {delimiter: ","}) }}           invalid_options at {delimiter: ","}
{{ load_data("hosts.json", "string[]", {header: false}) }}          invalid_options at {header: false}
```

An unknown option key, a value of the wrong type (`{header: [1]}`), or a
format name the catalog does not declare (`{format: "CSV"}`) is an
`expression/arguments/invalid-type` error on the options argument. Anything computed defers
the check to composition: a variable or call as the options value, a computed
`format` (which might change the format the extension implies), or a
computed `file` with no literal `format`. So
`{{ load_data(name, "string[]", opts) }}` shows nothing. A computed `as`
defers only the `row_shape_conflict` check, so
`{{ load_data("rows.json", t, {header: true}) }}` still shows
`invalid_options` at `{header: true}`.

## Observed property values

This section covers the diagnostics DMLS draws from data it has loaded. A
top-level frontmatter property whose whole value is one `{{ … }}` calling
`load_data` without a contract is evaluated in the background by the slot
worker, under the same approvals as a schema slot and without asking
anything, and its value is judged against the schema by the same rules as
`md compose`. Which properties qualify, what they may read, and what
refreshes them is described in
[Observed properties](../../docs/topics/schemas/schema-slots.md#observed-properties).
Diagnostics come only from the observation currently installed:

| Outcome | Diagnostic at the `{{ … }}` | Source |
| --- | --- | --- |
| the value passes the schema | none | |
| the value fails the schema | the ordinary schema code (`parameters/invalid-type`, `parameters/invalid-value`, `parameters/missing`, …), one per problem | `darkmatter.schema` |
| an executed, unrecovered load of a local file that does not exist | `expression/arguments/invalid-value` or `expression/invalid-type` or `expression/malformed` or `expression/not-allowed` or `expression/unknown` **warning**, with the file-reference details compose reports; no schema verdict | `darkmatter.compose` |
| another evaluation failure (malformed data, a contract mismatch, a bad spread operand) | **error** with its own code, unless a passive diagnostic with that code is already inside the same range | `darkmatter.compose` |
| pending (an unapproved read, a URL without a fresh cached response, a function or binding the editor does not evaluate that evaluation reaches, an exhausted allowance; one in a branch, fallback, or callback that does not run changes nothing) | none | |
| the observation is stale and being refreshed | none until the refresh installs | |

Severity follows compose, because the value is real: a missing required
member inside an observed value is an **error** even without `schema.strict`,
since nothing later supplies it, and an unknown key is a warning unless
`schema.strict` is set. A `load_data` of a missing file is only a warning
here, although compose fails the document there, because the file may
simply not be created yet.

**Where the problem is in the data.** When the property's value is one
`load_data` call's result, unchanged (written directly, in parentheses, or
selected by a `? :` conditional), a failure also says where the failing
value sits in the data file. `data.user_event.detail.data_location` is the location compose
reports (see
[Data location](../../docs/cli/data-contracts.md#data-location)), and, for a
local file, `relatedInformation` points at the same spot as a zero-width
range at the start of the value. The range uses the text the observation
read, so an unsaved data buffer is located correctly. For the
[observed-properties example](../../docs/topics/schemas/schema-slots.md#observed-properties),
where Grace's `age` on line 4 of `people.yaml` is `"old"`:

```json
{
  "range": { "start": { "line": 3, "character": 9 }, "end": { "line": 3, "character": 39 } },
  "severity": 1,
  "code": "parameters/invalid-type",
  "source": "darkmatter.schema",
  "message": "…",
  "relatedInformation": [
    {
      "location": {
        "uri": "file:///work/people.yaml",
        "range": { "start": { "line": 3, "character": 7 }, "end": { "line": 3, "character": 7 } }
      },
      "message": "the loaded value at `/1/age`"
    }
  ],
  "data": {
    "instance_path": "/people/1/age",
    "data_location": { "file": "/work/people.yaml", "pointer": "/1/age", "line": 4, "column": 8 },
    "user_event": {
      "code": "parameters/invalid-type",
      "detail": {
        "property": "/people/1/age",
        "certain": true,
        "data_location": { "file": "/work/people.yaml", "pointer": "/1/age", "line": 4, "column": 8 }
      }
    }
  }
}
```

`instance_path` is the failing value's place in the frontmatter and
`pointer` its place in the data file. LSP positions count from zero, and
`data_location` lines and columns from one. A value built by a callback or
an object spread (`map(load_data('people.yaml'), p => { ...p, color: 'blue' })`)
has no single source position, so it gets the expression range alone. A URL
gets `data_location` with the URL as its `file`, but no `relatedInformation`.

**No verdict from guesses.** No diagnostic is drawn from a value the editor
has not seen. A pending property gets no schema error, and members read from
it are not reported missing because of fields the data happens to lack:
`condition/undefined-untyped` or `interpolate/undefined-untyped` and the other member checks keep using the
declared types, never the observed ones. A property whose evaluation ran a
CSV or TSV read with `header: false` and no contract is typed `unknown[][]`
and gets no verdict for its cells, while `md compose` still checks every cell
the schema covers. The editor judges the options the call was bound with, not
how they are written, and only a call that ran counts:

```yaml
$schema:
    cells: "tuple([number, number])[]"
    rows: "{ a: number, b: number }[]"
opts: { header: false }
cells: "{{ load_data('table.csv', null, opts) }}"   # no editor verdict; compose fails on a bad cell
rows: "{{ true ? load_data('headed.csv') : load_data('headed.csv', null, opts) }}"   # judged: the headed arm ran
```

## Ranging

For supported YAML nodes, a diagnostic starts at the same source byte as the
location reported by `md schema validate` and `md compose`. The coordinate
formats differ: CLI lines and UTF-8 byte columns start at 1, while LSP lines
and characters start at 0. DMLS converts source bytes into the encoding
negotiated with the editor, UTF-8 or UTF-16. For example, a `😀` before a
value takes four UTF-8 bytes but two UTF-16 units. Subtracting one from a CLI
column works for a UTF-8 client; a UTF-16 client needs the source line to
convert that column. See [Problem Locations](../../docs/topics/schemas/definition.md#problem-locations)
for the CLI's source-selection and fallback rules.

Ranges come from the concrete syntax tree, never from parsing the message text:

- Value problems (type, constraint, file-reference) range the **value** node.
- `parameters/unknown` ranges the **offending key**.
- `parameters/missing` has no node to point at, so it ranges the **parent mapping**
  (a visible, non-zero-width range). A required property with a resolved
  `default(...)` is never missing: the default answers it.
- A refused default (`n: number(required; min(5); default(3))` with `n`
  absent) is a `parameters/invalid-value` whose message names the default's schema
  location (`/properties/n/default`). No frontmatter text holds the value it
  judged, so it ranges the property's **declaration** in the inline `$schema`
  (`number(required; min(5); default(3))`), or the `$schema` value when the
  inline mapping does not hold it (a referenced schema file, a root union). A property the baseline or a trigger
  declares ranges as an ordinary value problem.
- A problem with a value a default supplied is ranged the same way. With
  `doc: file(required; eager; default(vault:note.md))` and no vault
  configured, the default cannot be resolved: the
  `parameters/invalid-value` or `parameters/malformed-path` or `parameters/missing-file` or `system/file/not-readable` ranges the declaration, its message ends
  by naming the default's schema location, and its `data` adds
  `"schema_default": {"path": "doc", "schema_location": "/properties/doc/default"}`,
  with a `schema_file` when a schema file declares the default (for a
  `doc: Doc@./types.yaml` import, `types.yaml`).
  A default whose eager target does not exist yet is left to `md`, as an
  authored one is.
- A YAML parse error ranges the parser's reported position; the last-good tree
  keeps completion and hover alive meanwhile.
- A schema grammar error ranges the **offending token** inside the
  definition, even when the value continues onto later lines. Here `bogus` is
  underlined on line 4, rather than across the whole value starting on line 3:

  ```yaml
  kind: schema
  types:
    t: string(min(1);
      bogus(2))
  ```

  The same holds wherever a definition is written:

  - a standalone schema file (`kind: schema` with `types`, or a pure
    `$schema` envelope, including a root-union mapping arm), as
    `schema/conflict` or `schema/cycle` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-readable` or `schema/unknown`;
  - a Markdown document's inline frontmatter `$schema`, including a nested
    mapping (a `"a.b": string(min(nope))` entry under `page:` underlines
    `nope`; the dotted key is one key) and a
    member of a block or flow sequence;
  - a value typed `schema` or `type-definition` by the document's schema.

  The location comes from the library's parser, which reports the path of
  the node it rejected; DMLS never searches for a scalar that reproduces the
  message. When a definition is rejected because of an earlier arm, the
  later arm is the one ranged: in
  `color: [string(suggest(red)), string(suggest(blue))]` the second
  `suggest` is the error, so `blue` is underlined.

  A failure with no token keeps the whole rejected value: an empty union
  (`tags: []`), an arm of the wrong type (`7` in `tags: [string, 7]`), or a
  `schema`-typed value whose failure names no property. When the token cannot
  be placed exactly, for example because a sibling definition is a quoted
  value continued across lines, which the schema grammar's locator does not
  read, the diagnostic falls back to the rejected value, then to the
  definition's frontmatter entry, then to the whole document. It is never
  given an empty or guessed range. A failure inside a schema file the
  document references stays on the document's reference, with the other
  file as related information; its offsets are never applied to the current
  buffer.
- `transclude/missing` ranges the complete `{{ ... }}` target
  expression. DMLS suppresses it when an enclosing `::block when` proves the
  same property present, using the same guard rules as compose: truthy `x`,
  `!!x`, `x != null`, `!(x == null)`, `file_exists(x)`, `is_string(x)` and
  the other type predicates, `!is_null(x)`, `!is_empty(x)`, equality with a
  non-null literal (`x == 'main.md'`, `x == ''`), parentheses, and
  conjunctions. Equality is strict and a missing value is `null`, which
  equals only `null`, so `x != ''` and `x == null` prove nothing.
  Predicates match through the function registry, so aliases and case
  (`fileExists`, `isString`, `!isNull`) count too. A guard is never evaluated:
  `file_exists(x)` proves `x` is a present string inside the block without
  checking any file. A guard that does not exclude null on its true side, such as `is_null(x)` or `x || y`, proves nothing.
  Unknown, mixed, and statically non-null targets do not receive the warning.
  For example, only the first target here is reported:

  ```md
  ::file {{ optional }}

  ::block when="isString(chapter)"
  ::file {{ chapter }}
  ::end-block
  ```
- `transclude/missing-file` applies only to concrete local targets of
  `::file`, `::code`, and `::toc-linking`, resolved through the document's
  context like every other reference. A `::toc-linking` fallback chain is
  broken only when no alternative exists and it does not end in `false`; the
  diagnostic spans the whole chain and carries the first alternative's
  failure class. A `#` in a directive target is part of the filename, as in
  composition, never an anchor. Interpolated targets, including a
  `{{VAR}}/file.md` environment path, are excluded because their resolved
  path is not known statically.

## `relatedInformation`

Some diagnostics attach secondary locations:

- `heading/conflict` links each duplicate heading to its twin(s).
- Schema problems whose origin is a referenced schema file point at that file.
- A `ConstraintConflict` on a reused named type relates every declaration
  that took part, each in its own file, with the value it contributed:
  `` `max(5)` is declared here ``. A scheme participant says
  `` `scheme(https)` is the effective constraint from this declaration ``,
  because an inherited scheme list may already have been narrowed by earlier
  merges, so the value need not be the text written there. A named type
  declared as bare `alphanumeric` has no option token, so its related
  location is the type's definition. The values use the same excerpt as the
  library's message (see
  [Merging use-site constraints](../../../simplified-schema/docs/topics/language/objects-and-named-types.md#merging-use-site-constraints)).
- A composition operand (`...name` or a `$extends` item) whose target is
  not a named object is a `schema/conflict` or `schema/cycle` or `schema/invalid-type` or `schema/malformed` or `schema/malformed-path` or `schema/missing-file` or `schema/not-allowed` or `schema/not-readable` or `schema/unknown` ranged on the
  whole operand, related to the target's final declaration with
  `` `name` is defined here ``, even when an alias in another file reaches it.
  When the failure is inside an imported file, the diagnostic ranges this
  document's reference into that file and relates the failing operand there.
  Two operands into the same file are told apart by position, so only the
  failing one is ranged.
- `schema/conflict` relates the top of each of the two conflicting
  trigger files.
- A `integration/conflict`, `integration/malformed`, or `integration/missing-file` warning for a repeated function name or facts
  alias links the earlier claim in its catalog or facts companion. A
  built-in conflict includes the embedded declaration's file label and
  coordinates in the message.
- `transclude/cycle` lists the transclusion ancestry that forms the cycle.
- A schema failure of an [observed property value](#observed-property-values)
  that comes straight from a local data file points at the failing value in
  that file.

## Configuration

DMLS reads its settings from a `.dmls.toml` file at the workspace root and
from the editor's settings, which the editor sends with
`workspace/didChangeConfiguration` (DMLS never requests them with
`workspace/configuration`). Editor settings override the file, and the file
overrides the built-in defaults. A change to either takes effect without a
restart. [DMLS Configuration](../../docs/lsp/configuration.md) lists every
key; these change diagnostics:

- **`schema.strict`** — when `true`, `parameters/unknown` and `parameters/missing` become
  errors (see [Severity](#severity)).
- **`expressions.strict`** — when `true`, call arguments that may be `null`
  (category 2) or whose type is unknown (category 4) also warn (see
  [Call diagnostics](#call-diagnostics)). Described below.

### `expressions.strict`

A boolean, `false` by default. It is the only setting for call diagnostics;
no function has a setting of its own. Errors (category 5) and category 3
warnings appear whatever its value.

Set it for the whole workspace in `.dmls.toml`:

```toml
# .dmls.toml
[expressions]
strict = true
```

Or set it from the editor, with the same key under `dmls` (how you enter
LSP settings depends on the editor; see [Editor setup](./editors/README.md)):

```json
{ "dmls": { "expressions": { "strict": true } } }
```

Which value applies:

| Editor settings | `.dmls.toml` | Effective |
|-----------------|--------------|-----------|
| `"strict": true` or `false` | anything | the editor's value |
| no `expressions.strict` key (or `"expressions": {}`) | `strict = true` or `false` | the file's value |
| cleared: the editor sends `null` (or `{ "dmls": null }`) as its whole settings | `strict = true` or `false` | the file's value |
| neither sets it | no `[expressions]` table | `false` |

An invalid value does not stop the server:

- **In the editor** (`"strict": null`, `"strict": "yes"`, `"strict": 1`,
  `"expressions": null`, or `"expressions": 5`): DMLS shows an error message
  and ignores the editor's settings until they are fixed. The file's value
  applies, not the last valid editor value:

  ```text
  dmls: editor settings: settings produced an invalid config (invalid type: string "yes", expected a boolean); the file and default settings remain
  ```

  The editor's other sections are ignored too, except `formatting`, which is
  validated on its own.
- **In `.dmls.toml`** (`strict = "yes"`, a duplicate key): the whole file is
  rejected with an error message and the defaults apply (strict off) until the
  file is fixed.

A change applies without a restart, and DMLS re-publishes the diagnostics of
every open document:

- **Editor settings** apply as soon as the editor sends them.
- **An edit to `.dmls.toml`** applies when the editor reports the file change
  (DMLS asks editors that support dynamic file watching to watch
  `**/.dmls.toml`), or else at the next settings change. Every settings change
  re-reads the file.

See [Changes apply without a restart](../../docs/lsp/configuration.md#changes-apply-without-a-restart)
for what else a reload recomputes.

## See also

- [Hover](./hover.md) — how DMLS *explains* symbols (including the static,
  never-executed account of shell and remote content).
- [Autocomplete](./autocomplete.md) — completion behavior and fields.
- [Features](./features.md) — the full capability overview and per-editor matrix.

### Inline collection callbacks

Diagnostics for `map(items, item => expression)` and `filter(items, item ->
predicate)` use the library's shared parser, lexical frames, and call checker.
A misplaced arrow, malformed pattern, or protected parameter name reports
`expression/malformed` or `expression/not-allowed`. A provably incompatible call in the body
reports `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many`, even on an empty or null source:
`map([], x => min(true, 5))` is an error. A string such as `'x => x'` is a
value, not a callback argument.

Known array, tuple, and object-entry types are projected into callback locals.
Locals shadow document declarations and their guard facts without an advisory;
bare `x` and `local.x` share the local subject while `fm.x` remains the
document subject. Bound names and members produce no undeclared-property
warning; genuinely free missing reads retain the ordinary absence rules.
Nested scopes restore outer bindings on exit.

These rules apply in body expressions and expression-bearing frontmatter,
including lifecycle scalars. Ranges refer to authored bytes, including escaped
YAML strings. DMLS checks without executing callbacks or calling providers;
iteration failures and budget exhaustion are compose-time results. See
[Callback semantics](../../docs/topics/darkmatter-expressions.md#inline-collection-callbacks)
and [Call checking](../../docs/inline/call-check.md#calls-inside-callbacks).

### Collection regions

`::map` and `::filter` regions are judged by Darkmatter's own analysis, so the
code and authored span match the first error `md compose` reports for the
document (one error per defect; header problems that the lenient scan
recovers are listed too, each once). Spans are projected through the offset map
of the quoted value, so an escaped quote (`\"`) or a multibyte character in a
callback does not shift a range, in UTF-16 or UTF-8 columns and under CRLF.

Calls are checked in every gate, callback, and body under the scope each is
evaluated in (the body's locals, the callback's own parameters, the enclosing
guards), including regions whose gate is false: `expression/arguments/ambiguous` or `expression/arguments/invalid-type` or `expression/arguments/missing` or `expression/arguments/too-many`
and `expression/unknown` apply there as in a body `{{ … }}`. A name
bound by an enclosing region is never a `condition/undefined-untyped` or `interpolate/undefined-untyped`.
No callback is evaluated; the analysis runs no handler, shell command, or
transclusion.


When an authoring hover fits inside a diagnostic's range, including an equal
range, it keeps its type or declaration help. At a narrower error token, DMLS
shows the classified entry first, followed by existing expression or type help,
using the client's negotiated Markdown or plain-text format. For example,
deleting a required data property still leaves the valid `owner: string`
declaration's type help available. Schema-owned type declarations are not
checked as Markdown links.

Repeated diagnostics and code actions for one open document version reuse the
same captured occurrence, including Markdown without frontmatter. Replacing or
closing the buffer drops that snapshot. A quick fix must still match the
published diagnostic's complete data.

Registration wrappers retain the original typed schema or filesystem code;
for example, an invalid imported definition is `schema/malformed`, while an
unreadable bundle member is `system/file/not-readable`. A registration conflict
between manifests remains `integration/conflict`.

Observed data-read failures have one event in `data.user_event`. Compatibility
evidence such as `data.reference`, `data.failure` and `data.data_location` stays
available without a second public code, severity or observation time.
