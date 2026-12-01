---
kind: feature
created: 2026-11-26
status: planned
area: darkmatter
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-11-30
review-iterations: 1
related:
- 2026-11-26-markdown-sequence-states
- 2026-11-18-ergonomic-sequences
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
implemented: true
implemented-by: claude/opus
ready: false
human-review: false
---

# List documents (`kind: list`) and loading them with `load_data`

## Problem

Claudine can turn a YAML sequence into rows by expanding shorthand, filling template
defaults, generating row identifiers, and checking each row against `$state`.
Darkmatter's `load_data(file)` returns the authored YAML mapping. Selecting
`load_data(file).sequence` returns the authored rows without those steps.

The [ConEmu research document](^biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md)
illustrates both the need and a separate error. It loads
[the terminal roster](^biscuit-terminal/docs/terminal-apps.yaml) into `apps`, an
array property. The loader returns the `kind: sequence` mapping, so array
validation fails. Returning rendered rows fixes the shape. The destination
schema also requires `urls` and `support`, which the roster cannot supply. The
same roster feeds [a Claudine research fleet](^biscuit-terminal/docs/research/terminals/_fleet.md),
so changing the roster's kind affects a second caller.

## Summary

- Darkmatter owns `kind: list` and the shared rules for turning authored
  lists into rows. Claudine uses those rules for inline and referenced formal
  lists and retains responsibility for sequence execution.
- A local YAML file with `kind: list` or a recognized host list kind returns
  rendered rows from `load_data`. Claudine registers `kind: sequence`, whose
  rows live under `sequence:`.
- Given the same list declaration, effective outer values, and read policy,
  the shared renderer produces the same rows. Claudine adds invocation state
  and dispatches actions after that boundary.
- List declarations can supply types to the editor when it can safely read
  them. The passive call checker consumes available declarations without
  opening a file or evaluating templates.

## A list document

```yaml
# terminal-roster.yaml
kind: list
$state:
    name: string(required) -> name of the app
    url: url -> primary URL for the app
    os: enum(linux, macos, windows)[](required)
template:
    slug: "{{ dasherize(name) }}"
    file: "{{ slug }}.md"
list:
    - name: Wezterm
      url: https://wezterm.org/
      os: [linux, macos, windows]
    - name: Ghostty
      os: [linux, macos]
```

The root is closed. It requires `kind: list` and a `list:` array. It accepts
`template:` as a mapping of defaults, `$state` as a row schema, `$schema` as
a caller requirement, and the descriptive keys `title`, `description`,
`tags`, and `metadata`. Those descriptive keys remain document metadata.
The root has no authored input values or execution controls. A typo, a
lifecycle event, or `loop:` is reported at the offending key. An empty array
is valid. A missing or null array, a null declaration, and a declaration of
the wrong kind are errors. An empty template or schema mapping is valid.

The built-in whole-YAML schema owns this root shape in `md schema validate`
and in the editor. The same definition drives key completion and passive
structural checks, including row shape and reserved names. Those checks can
report a malformed declaration on an empty list. They leave requirements and
finished row validation to a caller that can supply the actual inputs.

## Rendering a list

Prepare the list's declarations once, before processing the rows. Report
invalid declarations even on an empty list. Check the list's caller
requirements before evaluating any template. Then render in authored
order:

1. **Shorthand.** A string row such as `- claude` becomes
   `{ name: claude }`. The normalized row must have a nonblank string
   `name` after defaults are applied. A template may supply a missing name
   on an object. A row of any other type, including null, is invalid. Claudine's
   separate rules for data selected from arbitrary files or produced by an
   expression or shell source still apply to those sources.
2. **Template defaults.** Fill a key only when the row omits it. An explicit
   `null` is an authored value and remains visible to the template and
   `$state`. Evaluate a top-level string default with Darkmatter's normal
   interpolation rules. A whole expression returns its native value.
   Interpolation inside a longer string produces text. Copy literal defaults
   as written, including strings nested inside a list or mapping. Fill
   defaults in the template's authored order. Each default sees the row
   after shorthand expansion plus the defaults filled before it. A field
   the row authors is used instead of its default, and later defaults read
   the authored value. A default that names a later default reads it as
   unset. In the roster above, `file` reads the `slug` filled before it, so
   a row that authors its own `slug` gets a matching `file`.
3. **Generated fields.** Add `id`, the one-based `index`, `count`,
   `is_first`, and `is_last`. Allocate IDs in row order using the existing
   sequence rule. Lowercase alphanumerics, join runs with a single hyphen,
   use `state` when there are no alphanumerics, and take the first unused
   suffix starting at `-2`. Names `[a, a-2, a]` get IDs `[a, a-2, a-3]`.
   Reject an authored generated key in a row or template, including an
   explicit null. Report a reserved template key even if the list is empty.
4. **Row validation.** Check the finished state against `$state` with the
   existing sequence schema rules on a working copy. Conversions and schema
   defaults may make the copy pass. The returned row keeps its original
   values and keys. For example, `rank: "3"` can pass a numeric declaration
   and still return the string `"3"`. A default in `$state` never adds a
   field to the returned row. Use `template:` to materialize it.

For the example above, the result is:

```json5
[
    { name: "Wezterm", url: "https://wezterm.org/", os: ["linux", "macos", "windows"],
      slug: "wezterm", file: "wezterm.md",
      id: "wezterm", index: 1, count: 2, is_first: true, is_last: false },
    { name: "Ghostty", os: ["linux", "macos"],
      slug: "ghostty", file: "ghostty.md",
      id: "ghostty", index: 2, count: 2, is_first: false, is_last: true },
]
```

> **Reader's note.** Explicit nulls, typed whole expressions, and checks on a
> working copy match the Claudine sequence behavior this feature is
> extracting; treating null as missing would change existing sequences.
> Ordered defaults are a deliberate change: Claudine evaluates each default
> against the original row today, so `file: "{{ slug }}.md"` silently
> renders `.md`. Rosters already author defaults that build on earlier ones
> (`terminal-apps.yaml`, `multiplexers.yaml`), and a slug-based file name is
> the intended pattern.
> A bare blank name can currently slip through Claudine when there is no
> template. The shared check rejects it in all authored lists and points to
> the row, so adding an empty template cannot change whether a name is valid.
> [Current template rules](^claudine/lib/src/composition/sequence/formal.rs),
> [name normalization](^claudine/lib/src/composition/sequence/normalize.rs),
> [current schema checking](^claudine/lib/src/composition/sequence/declarations.rs).

### What a template reads

The outer values come from the caller. A row's own top-level field shadows
the corresponding outer field, including through `fm`. If a row supplies
`config: {color: blue}`, an outer `config.theme` does not fill that
object. Reserved namespaces keep their normal meanings and availability.
Keep the caller's supplied value origins so, for example, a caller-provided
file value still refers to the file already bound by its caller.

| Consumer | Values before the row's fields are added |
| --- | --- |
| `load_data(f)` on `kind: list` | The calling expression's visible values, applying the normal `isolated` rule to inherited frontmatter |
| Claudine Markdown inline states or a whole `kind: list` file | The same prepared Markdown values, including setters and writes from `initialize`. The same inheritance rule applies to both forms. |
| Claudine running a YAML sequence | The sequence document's prepared values, with caller inputs admitted under the normal `isolated` rule, plus its setters and `initialize` writes |
| `load_data(f)` on a registered sequence | The same as on `kind: list`: the calling expression's visible values under the normal `isolated` rule. The sequence's own root values, document `$schema` defaults, and `initialize` writes belong to its execution route and are not read. |

Written references in templates and declarations use the list's source
context and the ordinary file-reference rules. For example, `./other.yaml`
names a sibling of the list file. Moving inline declarations to a file
changes the place from which explicit relative paths resolve. With the
same resolved inputs, moving the list preserves the rows, their order,
and their generated fields.

Rendering can use expression interpolation and the reads permitted by the
caller. It runs without shell commands, lifecycle events, task dispatch,
or effectful host functions, including through callbacks. Reject authored
shell expansion in a string template at its declaration. A shell-looking
string obtained from data or interpolation stays text. Preserve the
calling request's read authority when deriving the list's context, including
its network policy, editor restrictions, and schema-slot grants. Every
nested read and schema import passes the applicable gate before probing,
opening, fetching, or taking a cached answer. A list template evaluated
from a schema slot has the same slot function and binding restrictions,
with the row fields as local data. Opening a list cannot grant wider
access to data or caller state.

### A list's caller requirements

For `kind: list`, the optional `$schema` checks the effective inherited
values before the first row template runs. It uses the ordinary object
schema grammar, including supported file references and imports, and checks
a working copy without writing defaults or conversions back into the
caller's values. For example:

```yaml
kind: list
$schema:
    research_prompt: file(required) -> the prompt each row researches
list: [claude, codex]
```

A missing or invalid requirement is `dm.list.requirement`, even if the rows
array is empty. The diagnostic identifies the property and the calling
document. Mark a property `isolated` through the shared inheritance rule
where it must stay on its own side of the call. The list adds no separate
input-passing syntax. Prepare `$state` and list requirements with the
existing schema resolver and the request's read grants. Slot templates use
existing schema-slot admission and deferral rules, so passive validation
does not evaluate them.

## Host list kinds and sequence execution

The built-in `list` kind is available without a host. A host list declaration
names its YAML kind, the property containing the array, and the host's row
key classifications. A host can classify keys as execution fields excluded
from the `$state` view and as reserved keys authors cannot supply. Keep
execution fields in the rendered data. For Claudine, use its existing
action, task-option, and reserved-key catalog as the source of both metadata
and execution checks. Structural fields such as `name` stay in the state
view. This classification governs rows, while schema-driven isolation
governs state inherited between documents.

Use the verified registration available to the request, including the bundle
Claudine embeds and the installed bundle used by `md` and the editor.
Identify a registered list by its declared YAML kind, regardless of which
host's Markdown trigger matches the calling document. Reject competing
claims for one kind with a diagnostic naming the competing definitions.
The built-in kind has priority, and the selected whole-YAML kind definition
uses the existing built-in, schema-root, and registered precedence. A
higher-tier definition that shadows a host kind cannot implicitly turn
the document into a rendered host list. A kind with no available list
registration remains ordinary data. See
[how a host publishes list metadata](#how-a-host-publishes-list-metadata)
for the bundle format.

Claudine retains grammar checks, recovery for its passive sequence check,
and task execution. Check any disallowed authored action keys in a
Markdown state row or template before evaluating row defaults. When a YAML
sequence runs, its root `$schema` continues
to prepare the runnable document, and its lifecycle and loop retain their
existing meaning. The shared renderer receives the values the runner
prepared. Claudine adds run-scoped values such as `seq.run_id`,
`seq.previous`, `seq.next`, and `seq.outputs` on the execution side of
the shared renderer. Preserve the existing sequence validation view for
legacy `$state` declarations that refer to `sequence_id`: the runner can
supply it for execution-side validation. A data read has no run ID. A
registered list read whose row contract requires execution-only state
reports that requirement with a typed error.

A nested `sequence:` field stays a row value until the runner reaches it.
Claudine's Markdown state-only feature governs where row actions are
allowed, and keeps its compatibility route for whole executable
`kind: sequence` files. An unkinded formal file, or a selection such as
`./tools.yaml -> list`, keeps its existing Claudine interpretation.
`load_data` always uses the document's explicit kind to opt into rendering.
See `2026-11-26-markdown-sequence-states`.

## Loading a list with `load_data`

Keep the existing order for options, `as` preparation, reference resolution,
authorization, and parsing. Once a local source has parsed as YAML under the
effective format, an explicitly recognized list kind selects the renderer.
Only built-in and registered list-kind candidates require kind lookup.
Check the host's list and row declarations on a registered list read.
Preparation of the runnable document remains a separate host operation.
Return the rendered array, applying the existing `as` conversion and
validation if requested. An explicit `as` mismatch keeps
`dm.data.contract_mismatch`. For both `as` and destination schema errors,
retain the authored origin of a rendered value. An authored field points
to its row field, a template default to its declaration, and a generated
value to its row. An invalid recognized list fails the call. Other formats
and remote data keep
the existing literal-data interpretation, including mappings with `kind`
or `$schema`. An allowed URL grants access to its bytes, so a YAML response
from that URL cannot activate list templates.

Reuse the existing per-request raw and parsed source caches, leaving
ordinary data binding in place. Render recognized lists for each reached
call, with that call's current values and read authority. Reusing parsed
data keeps repeated reads inexpensive without storing a result tied to a
different caller's state. Record the list, references and imports consulted
for its declarations, and the reads its templates actually reach in the
existing read set, on success and on failure. A missing dependency records
the candidates the request was allowed to probe. Track active list sources
by resolved identity along the current evaluation path. A cycle such as
`a.yaml → b.yaml → a.yaml` fails with the inclusion trail and the originating
template field. Apply a nesting limit before recursing and charge nested
renders and rows to the existing evaluation budget. A deep chain of
distinct lists must stop before exhausting the call stack.

### Diagnostics

Keep a typed `dm.list.*` failure through `load_data`, composition,
Claudine, and editor diagnostics. Register codes and structured fields in
the shared error catalog, including its DMLS completion and validation for
`err.code` and the associated details. A `load_data` diagnostic retains
the call location and the list's `data_location`, using the authored row or
template pointer. For a missing field, point to the row or declaration
that could supply it. For a generated value, point to its row. Carry a
referenced declaration's source when the failure is there. Report only
provable line and column information.

| Code | What it identifies |
| --- | --- |
| `dm.list.invalid_root` | An unknown root key, or the missing, null, or wrong-shaped rows property |
| `dm.list.invalid_declaration` | A malformed template or schema declaration, or an unresolved schema reference with its typed cause |
| `dm.list.invalid_row` | A row of the wrong type |
| `dm.list.invalid_name` | A missing, blank, or non-string name |
| `dm.list.reserved_field` | A reserved key authored in a row or template |
| `dm.list.requirement` | A caller input that does not satisfy the list requirements |
| `dm.list.state` | A finished row that does not satisfy `$state`, including an execution-only requirement on a data read |
| `dm.list.template_shell` | Authored shell expansion in a string template |
| `dm.list.template_expression` | A template expression failure, with the original typed expression or read error |
| `dm.list.cycle` | A recursive list load, with the resolved source trail |
| `dm.list.depth` | A chain of nested list reads that exceeds the nesting limit, with the limit and source trail |

Every record carries the list source and authored property pointer when
available. Row-related records also carry the one-based authored row number
and, once generated, its ID. Keep the specific validation, name, or shape
reason and relevant key as structured detail. The `load_data` call produces
an atomic result. Its existing `try` behavior covers ordinary data
parse and `as` failures, and can recover from invalid list rows and row
state in the same way. Invalid declarations, missing caller requirements,
template failures, policy refusals, cycles, and limits propagate. An unapproved or
unavailable read during passive work keeps the existing deferral and never
becomes a partial list or a successful fallback.

For example, a lifecycle `failure` event can use
`when: "err.code == 'dm.list.requirement'"` to guide the author to supply the
missing input. Document the typed detail the handler reads.

### Typing the result

An explicit `as` continues to supply the call's declared type and controls
conversion. For an omitted or null `as`, an approved editor background
observation of a literal local list reference can publish declarations
from the same parsed source. Reuse the existing observation worker and
work budget. Publish facts only for the current document, file revision,
and registration. Invalidate them when the file or buffer, an observed
resolution candidate, or the registration changes. Loading, missing,
denied, and stale observations remain untyped and add no list-specific
warning. The call still follows its ordinary error rules when it executes.

Any passive call check can use those declaration facts when its caller
already holds them. The standalone check still reads authored text and
available types only. In an ordinary CLI run, use an explicit `as` or the
destination schema when an early type must be known. Dynamic paths, remote
sources, and a whole external `$state` are provisional where no declaration
fact is available. Inline declarations can still describe other fields when
an imported member stays unknown. A live read always renders and validates
the source it actually obtained.

Use these facts conservatively, since `$state` validates a copy:

- `name` and `id` are strings, `index` and `count` are numbers, and
  `is_first` and `is_last` are booleans.
- A declared field can be absent when a validation default supplies it only
  to the copy. Preserve any raw types the schema accepts through conversion.
  Use `unknown` where the pre-conversion type cannot be determined.
- A template key is a completion candidate. Its default's type is not
  proof of the return type when an authored row can override it. A whole
  interpolation may return any value the expression permits.
- An open row can have extra members. Offer known field names such as
  `slug`, and reserve `dm.expression.undeclared_member` for names that
  every possible closed row shape excludes. Include host execution keys
  in the returned shape where applicable, without treating closure of the
  state view as closure of those keys.

In the example below, the editor can offer `slug` in a callback over `apps`
even when `$state` leaves room for extra fields. An explicit closed `as`
can make a misspelling provable in both the CLI check and the editor
before evaluation.

```yaml
apps: "{{ load_data('./terminal-roster.yaml') }}"
```

## Decisions

### The property that holds a list's rows

Ruled 2026-11-30. A built-in list uses `list:`, and a host specifies its
own rows property:

```yaml
kind: list
list: [claude]
```

Claudine's [Markdown sequence trigger](^claudine/registration/sequence-document.yaml)
matches a non-null `sequence` value. Exclude `kind: list` explicitly where
Claudine identifies or dispatches runnable documents so an invalid list
that contains `sequence:` still gets a list diagnostic. Apply the same
decision in the editor. For the obsolete `kind: sequence` with `list:`
form, advise renaming the key to `sequence:`, or changing the kind to
`list` when the author wants a data list and its root meets that contract.

### Reading the authored file

Ruled 2026-11-30. `load_data` returns rendered rows for a recognized list
and has no `raw` option. Rust callers that need the original mapping can
read the YAML directly.

### What `load_data` reads when it renders a registered sequence

Decided before this review: a template's outer values are whatever the
consumer is evaluating in, and for `load_data` that is the calling
expression's visible values. A registered `kind: sequence` file read through
`load_data` follows the same rule as a `kind: list` file. Its root values,
document `$schema`, and `initialize` keep their meaning on the execution
route only. A roster whose template needs a value supplies it from the
caller or in a row template.

### How a host publishes list metadata

Settled 2026-11-30 as a technical choice: version the host bundle
with a compatible rollout. The current format 3 checks every member's
fields, so an older reader refuses a registration with an unknown field and
would lose the host's sequence schemas, triggers, and editor support. A new
reader accepts format 3 bundles and the new format; a new bundle declares
list metadata beside the YAML kind it describes. Upgrade Darkmatter and
DMLS readers before Claudine republishes its bundle, keep a usable format 3
bundle until republishing is requested, test the embedded and installed
paths, and document what an older bundle and an older reader each do.

## Scope and verification

- Add `list` to [the repository kind schema](^schemas/kind.yaml) and
  [kind catalog](^docs/kind-documents.md). Ship the built-in whole-YAML
  definition and wire the same root and row checks into `md schema validate`
  and DMLS.
- Put the shared renderer in Darkmatter. Exercise it through `load_data`,
  a Claudine Markdown inline list and whole `kind: list` file, and an
  installed or embedded Claudine `kind: sequence`. With matching inputs,
  compare complete rendered rows before any run state is added. Cover
  string shorthand, explicit null, typed defaults, ordered defaults (a
  default reading an earlier default, an authored override, and a later
  default read as unset),
  ID collisions, an empty list with a malformed declaration, and source
  origins after moving a list to a file. Keep existing runnable sequence
  grammar, lifecycle, and dry-run recovery covered through their normal
  entry points.
- Test a held read with different outer values, a denied dependency,
  and a nested cycle. Check the read set, diagnostic locations, and that
  no action or shell runs during a data read. Include a schema-slot caller
  so nested reads prove they cannot bypass its grants.
- Test editor completion for a known field, a misspelled field in a closed
  contract, an open row, and a missing, denied, or edited list file.
  Verify the passive call checker performs no file I/O and can use
  already-supplied facts. Use a headless language-server fixture.
- Keep the ConEmu document's `load_data` call. Change its destination
  `apps` declaration to describe the roster it consumes (`name`, optional
  `url`, and `os`), leaving research-result requirements on the
  properties that hold research results. Verify composition with the
  remaining required inputs supplied and Claudine's list registration
  available. Keep the fleet that consumes the same roster working.
- Document list authoring, loading, read permissions, error handling,
  registration and upgrade behavior, and editor typing in Darkmatter's
  topic and CLI pages. Update the affected README overviews, the Claudine
  sequence documentation, and the Darkmatter and Claudine repo and caller
  skills. Publish the caller skills from their canonical sources.