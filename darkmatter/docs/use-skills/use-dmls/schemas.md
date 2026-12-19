# Schemas in DMLS

Schemas make frontmatter completion, hover, and diagnostics specific to
your documents. DMLS reads the same schema files as `md`, using the same
library, so the editor and `md schema validate` always agree. Schemas are
written in **SimplifiedSchema**, the compact type language:
`title: string(required)`, `tags: string[]`, `status: enum(draft, in review)`.
`suggest(...)` and `enum(...)` each offer a bare multiword value like
`in review` as a single completion.
Run `md schema about` for the full vocabulary.

All the examples below were checked with `md schema validate` in a scratch
repository.

## Which schema a document gets

```text
built-in baseline           always: types title, style, content_policy, lifecycle stacks, …
  + [schema.extensions.*]   from .dmls.toml, when a glob matches the file
  + matching trigger files  schema-trigger files in the document's schema roots
  + the document's $schema  wins over everything above
  = the effective schema    drives diagnostics, completion, and hover
```

A later layer replaces an earlier layer's definition of a top-level key as a
whole. So a key that the document's `$schema` redeclares is completed and
validated from the document's definition alone. A registered host's standalone
data kinds use their own schema for the complete mapping. For example, DMLS
checks the keys of a Claudine `kind: task` against the task schema. Its
authored `$schema` can describe a nested sequence's inputs.

## Schema roots: where schema files live

DMLS and `md` look for schema files in exactly five folders, first match
wins:

| # | Root | Example |
|---|---|---|
| 1 | the folder `$SCHEMAS_DIR` names (absolute path, the folder itself) | `/opt/team/schemas/` |
| 2 | the document's package | `{repo}/area/pkg/schemas/` |
| 3 | the document's package area | `{repo}/claudine/schemas/` |
| 4 | the file tree root (the repository root) | `{repo}/schemas/` |
| 5 | your home folder | `~/schemas/` |

- The roots belong to **the document**, not to the folder you opened. In the
  editor they're searched for any document inside an open workspace folder.
- `schemas/` folders anywhere else, such as `docs/schemas/`, are never
  searched.
- A missing folder is skipped. A folder that exists but can't be read is an
  error. DMLS never falls back to a later root in that case.
- A file name in an earlier root **shadows** the same name in later roots,
  even when the earlier file is broken.
- `[workspace]` settings don't affect the roots.
- Being in a root applies only `kind: schema-trigger` files (to the Markdown
  documents they match) and `kind: yaml-schema` files (to the YAML files
  whose `kind` they claim). Any other schema file there is only
  **available**: it applies to a document whose `$schema` names it, such as
  `$schema: food.yaml`, and to no other.
- A root reaches only the documents it serves: a package's `schemas/` that
  package, a package area's that area, `{repo}/schemas/` the whole
  repository, and `$SCHEMAS_DIR` and `~/schemas/` every document in any
  repository.

`md schema triggers doc.md` prints the roots for a document, which triggers
matched (condition by condition), which files were shadowed, and which were
skipped as invalid. Use it whenever the editor applies a schema you didn't
expect, or doesn't apply one you did.

## The `$schema` property

```yaml
---
# 1. inline
$schema:
  title: string(required) -> shown in hover
  tags: string[]
---
```

```yaml
---
$schema: note.yaml          # 2. a bare name: looked up in the schema roots
# $schema: ./note.yaml      #    ./ or ../ : beside this document only
# $schema: ~/schemas/x.yaml #    ~ or an absolute path also work
---
```

A property written as a YAML mapping (a block object, or a named type in
`types:`) has nowhere to put `-> description`, so it takes a `$description`
key instead. It is not a property, and its value must be nonempty text:

```yaml
$schema:
  job:
    $description: Where the person works
    employer: string
```

A YAML list under `$schema` is a union: each item is a complete object
schema or a file. Hover on the value shows where it resolves. When the file
is missing, the link opens the path where it would be created.

A `$schema` file must be one of these:

- a YAML file with a top-level `$schema`;
- a `.json` JSON Schema object whose `$schema` is exactly
  `https://json-schema.org/draft/2020-12/schema`.

Anything else is an error, including a types-only library and a trigger
file.

### Required, `null`, and defaults in the editor

A missing key and `null` are the same value. `required` only asks that the
key be written; a written `null` is then judged by the type. A `default(...)`
fills a missing or `null` value, required or not.

```yaml
---
$schema:
  retries: number(default(3))   # never "missing", never null in expressions
  mode: number(required)        # `mode: null` → error: null is not a number
  note: string                  # optional, no default: may be null
---
```

- A defaulted key is never reported missing, even with `schema.strict`, and
  hover shows `Default: 3` on the key and its uses.
- Only a property with no default and no `required` is "possibly null" to
  expression checks.
- A default that breaks its own definition is reported on the `$schema`
  declaration. DMLS never writes the default into your file.
- `non-null` is no longer part of the grammar and is a schema error; use
  `not-empty` to refuse blank text, an empty list, or an empty mapping.

A Claudine prompt (a document the registered `claudine` host runs with
`claudine compose` or `claudine inline-compose`) is judged by when Claudine
needs each value, in the editor and in `md schema validate` alike:

```yaml
---
agent: claude
$schema:
  spec: string(required; eager)   # caller input at launch: missing → parameters/missing warning
  ticket: string(required)        # due at completion: output/required-property warning
start:                            # ...unless something writes it first,
  - set: { ticket: T-1 }          # as this does, so `ticket` gets no warning
---
```

A required property that is not `eager` is never reported missing; it gets
an `output/required-property` warning only when nothing the document shows
(a `start` `set`, a frontmatter mutation, or, inline, a `prompt` that names
it) supplies it before the run completes. A written template value counts as
present unless the whole value is one interpolation. Neither warning
depends on `schema.strict`. `md schema validate --composed` checks a
finished prompt instead, requiring every `required` property.

When a frontmatter property should stay local to its declaring
document, mark it `isolated` at the property. For example:

```yaml
$schema:
  audience: string(isolated)
  style-options:
    $constraints: {isolated: true}
    theme: string
```

A marker on any arm of a property union applies to the whole property.
Darkmatter collects the markers from the baseline, matched triggers and
the document schema. The value's type and required status still follow
the schema. See [schema constraints](darkmatter/docs/topics/schemas/schema-constraints.md#keeping-a-property-local).

## The schema file kinds

| File | Top-level keys | Used how |
|---|---|---|
| informal schema (no `kind`) | `$schema` (required), `types`, `description`, `categories` | a `$schema` target |
| `kind: schema` | `$schema` and/or `types`, `description`, `categories` | a `$schema` target if it has `$schema`; otherwise a **type library** for imports |
| `kind: schema-trigger` | **only** `kind`, `match`, `$schema`, and optionally `name`, `description`, `types` (local to the trigger) | applies automatically to matching Markdown documents; never named in `$schema` |
| `kind: yaml-schema` | `kind`, `$schema` (required), `types`, `description`, `categories` | applies automatically to **YAML files** whose `kind` it claims |
| `kind: namespace-schema` | `kind`, `namespace` (required), `$schema` (required), `extend`, `description`, `types` | declares one expression global in a host registration (Darkmatter's own globals, `ctx`, `err`, …, are built in and cannot be redeclared), or with `extend: true` adds members to `current` (see below); never a `$schema` target or import source |
| `kind: expression-schema` | `kind`, `categories` (required), `types` (required), `description` | declares expression functions (with private local helpers); checked by `md schema validate` and DMLS (`schema/invalid-type`); never a `$schema` target or import source; disallows `when` |
| `kind: mutation-schema` | `kind`, `categories` (required), `types` (required), `description` | declares Darkmatter's built-in signature-backed lifecycle actions; checked like `expression-schema` (refusing `narrows(...)` and `when`); refused in host registrations |
| `.json` | a Draft 2020-12 JSON Schema | a `$schema` target. It validates, but adds no completion or hover |

Callable catalog conflicts point to both declarations. DMLS links a built-in
declaration when matching source is available and otherwise shows the
embedded catalog's file label, line, and column. DMLS marks a callable key
that cannot be used in an expression, such as `project label` or `true`.
For a bad type reference, inspect the marked reference or its enclosing type
expression, such as the specific overload's signature. An aliased arm is
marked at its YAML alias token.

Any other top-level key is a malformed-envelope error.

### Adding members to `current` (`extend: true`)

A host registration can add members to Darkmatter's reserved `current` root
with one namespace file:

```yaml
kind: namespace-schema
namespace: current
extend: true
$schema:
    claudine_pid: "number(integer; min(1); required) -> The Claudine process running the workflow."
```

- `extend` takes a written YAML boolean only; leaving it out or writing
  `false` is an ordinary declaration. `null`, a quoted `"true"`, a number,
  or an empty string is an error at `extend`, and no other kind accepts the
  key.
- Registration accepts `extend: true` only on `namespace: current`, and
  `current` only with `extend: true`. One extension per host; each member is
  named explicitly (no `...spread`, `$extends`, or `<pattern>` key) and must
  not repeat a built-in member such as `branch`.
- DMLS completes and hovers the new members only in that host's documents;
  go-to-definition opens the member's key in the installed namespace file,
  from a read in the body or in a frontmatter expression (an
  expression-typed value, a lifecycle `when`, or a `{{{ … }}}` span in a
  string value). A host global's member (`seq.index`) opens its key the
  same way. In any other document, `current.claudine_pid` is an unknown
  member.

The full rules are in `darkmatter/docs/topics/host-registration.md`
("Extending `current`") and
`simplified-schema/docs/topics/language/schema-documents.md`.

### A type library and an importing schema

```yaml
# schemas/people.yaml — a type library, never a $schema target
kind: schema
types:
    person:
        name: string(required)
        email: email
```

```yaml
# schemas/note.yaml — an informal schema, a $schema target
description: A note in docs/notes
$schema:
    title: string(required) -> the note's title
    status: enum(draft, published)
    author: person@people.yaml     # Name@file imports a named type
```

The `file` in `Name@file` uses the same roots: a bare name is searched for
in them, and `./` means beside the importing file.

### Reusing an object's properties (`...name`, `$extends`)

Copy the properties of a named object type into another object, then
override what differs. Write `...name` inside an inline object, or
`$extends` in a YAML schema mapping:

```yaml
kind: schema
$schema:
    $extends: events                                # the root gets id and price
    source: string
    snapshot: "{ ...events, price: number(min(0)) }"
    order:
        $extends: [events, person@people.yaml]     # a nonempty list, applied in order
        total: number
types:
    events: "{ id: string(required), price: number }"
```

- **Later wins, as a whole property.** Entries apply left to right, and
  `$extends` applies before the mapping's own keys wherever it is written.
  `{ ...events, id: number }` makes `id` an optional number: its
  `required`, default, and description are gone too.
- **Operands are plain names:** `events`, `events@this`, or
  `name@file.yaml`, looked up like any named type. Write `string@this` for a
  local type named after a built-in. No `(…)`, `[]`, `->`, or template on the
  operand; a postfix after the object (`"{ ...events }(required)"`) applies
  to the property.
- **Only one declared object composes.** A primitive, `object`, a union, a
  list, or a function is an error at the operand, and so is a name or file
  that does not resolve, even when every copied property is overridden.
  `a: "{ ...b }"` with `b: "{ ...a }"` is a cycle error, but recursion
  through a child value works: `base: "{ children: branch[] }"` with
  `branch: "{ ...base, label: string }"`.
- **The target's own object constraints are not copied;** the receiving
  object's `$constraints` judge the merged properties. Copied properties
  resolve names, examples, and defaults in the file that declared them, and
  never become new type names.
- **`$extends` is reserved in schema mappings.** A schema that used it as a
  property name, such as `$extends: string`, now gets an error explaining the
  reservation; declare a literal `$extends` property in a JSON Schema file
  instead. Documents may still hold a `$extends` data key.

In the editor:

- **Completion** works right after `...`, in a `$extends` value, and in each
  flow (`[a, b]`) or block (`- a`) list item, while the operand is still
  incomplete. It offers local type names (as `Name@this` when the name is
  also a built-in, such as `string@this`) and imported `Name@./file.yaml`
  names. It leaves out
  targets it knows cannot compose (non-objects, alias cycles), keeps names it
  cannot check, and never offers keywords or constraints there.
- **Hover and go-to-definition** work on operands in both forms.
- **A failing operand** is underlined as a whole, as
  `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown`, with the target's declaration as
  related information.
- **Editing an imported target,** even in an unsaved buffer, refreshes the
  receiving schema's diagnostics and its property completions.

### Retired keys and near-miss advice

Declare a retired key `removed(<replacement>)` instead of deleting it, and
opt an open object into typo advice with `$advise-unknown-keys` (the exact
keys never to advise on, `[]` for none):

```yaml
$schema:
    name: string
    fail_fast: "removed(set fail_fast on a group object)"
    step:
        prompt: string
        "<string>": unknown
        $advise-unknown-keys: [agent]
```

- **A removed key** is an error wherever it is written, `null` included:
  `parameters/removed`, underlined at the key, its message ending with
  the replacement. It is never completed or suggested. Write it only as a
  block-form property's whole value (not on a pattern key, a `$` key, a
  `types` entry, or inside an inline `{ … }`).
- **Near-miss advice** is a warning, `parameters/unknown`, at a key
  close to one available field. For example, `promt` can suggest `prompt`
  in the example object when the author has yet to write `prompt`. The
  value stays valid. Each object opts in with its own
  `$advise-unknown-keys`.
- **An unknown key** on a closed object can get ``did you mean `name`?``
  when the authored object can take that spelling. A removal hint can
  also list up to eight available keys. A Claudine shell task with
  `wth:` gets a removal hint because its options exclude `with:`.

## Schema triggers

A trigger applies a schema to documents that match its conditions, so
documents don't need a `$schema` of their own. Put it in a schema root:

```yaml
# schemas/notes.trigger.yaml
kind: schema-trigger
match:
    $path:
        - "&docs/notes/**"   # every note under the repo's docs/notes …
        - "!**/_*.md"        # … except files starting with _
$schema: note.yaml           # a payload file (bare name: schema roots), or an inline mapping
```

With this trigger, `docs/notes/a.md` is validated against `note.yaml`, and
`docs/notes/_draft.md` gets only the baseline.

### `match` conditions

```yaml
kind: schema-trigger
match:
    - kind: literal(report; required)     # top-level list = AND
    - group:                              # group = OR
          - prompt: string(required)
          - steps: unknown[](required)
$schema:
    title: string(required)
    summary: string
```

- **Combinators:**
  - a top-level list, `all`, and sibling keys in one mapping mean **AND**;
  - `group` means **OR**;
  - `none` means none of its entries may match;
  - `min-match: { count, of }` means at least `count` of `of` must match.

  OR is always an explicit `group`. A nested list with no combinator is an
  error, and so is the retired `any`.
- **Property conditions** are SimplifiedSchema types:
  - `kind: literal(report; required)` requires the value;
  - without `required`, the key may be absent, but if present it must match
    the type;
  - `required` proves presence on any type: `unknown(required)` needs the
    key written, with any value, `null` included. Write `unknown[](required)`
    to also require a list.
- **Only static constraints are allowed** in a match: `required`, `enum`,
  `pattern`, lengths, ranges, and counts. `eager`, `default`, `example`,
  `generated`, and imports are rejected.
- **A trigger can't match everything.** Every way to satisfy the match must
  require a property or match a path, and an empty condition is rejected.
- **`$path`** takes glob references:
  - positive patterns admit a path, and `!` patterns exclude one;
  - a pattern with no folder (`SKILL.md`) matches that file name at any
    depth;
  - bare, `./`, and `../` patterns are read from the folder that holds the
    trigger's `schemas/`. For a trigger in `~/schemas` or `SCHEMAS_DIR`, they
    are read from the document's repository root;
  - `&`, `^`, `~`, and absolute paths work. `~/notes/**` applies across all
    your notes;
  - `@`, `%`, `vault:`, and `{{{VAR}}}` are errors.
- Conditions on file existence, executables, OS, time, and arbitrary
  expressions are **planned, not supported**. A trigger that uses one is
  skipped as invalid.

### Additive triggers: typing a key under any host

A host can type a key that belongs to no host (Claudine's `blast-radius`
list, for example) with `registration-mode: additive`. Such a trigger never
decides which host owns a document; when it matches, its `$schema` layers
into whatever schema the document already has, under `md`, Claudine, or
another host. It may not make a property `required`, give it a `default`,
close the root, or declare a key `md` itself owns. When its only `{{{ … }}}`
slots fill `suggest(...)` lists and the editor cannot evaluate them yet, the
entry is an ordinary string: you get no suggestions, but no error either,
and the type still refuses a wrong value (`blast-radius: 3`).

### When a trigger is broken

A trigger file that fails to load is **skipped**, and the other triggers
still apply. Documents that would have used it get a
the typed cause classification **warning** naming the trigger. If the editor
attaches DMLS to YAML, opening the trigger file itself shows **errors** at
the exact node, as `md schema validate schemas/x.yaml` does.

### When changes take effect

- **Saved changes** to a trigger, a payload, or an import apply as soon as
  DMLS sees them: through a watched-file event, or on the next save in
  clients without a watcher.
- **Unsaved** edits in a trigger file reach Markdown documents only after you
  save. Those in a file a document's own `$schema` names apply at once.
- **Hover** on a document always shows its current effective schema.
- **If a schema fails to load mid-edit**, completion keeps serving the last
  good schema.

## YAML documents (`kind: yaml-schema`)

A family of YAML files can share one contract, with no `$schema` in each
file:

```yaml
# schemas/roster.yaml
kind: yaml-schema
description: The platforms a team publishes to
$schema:
    kind: literal(roster; required)   # the kind this definition claims
    roster_version: literal(1; required)
```

Any YAML file with `kind: roster` is now validated against it. A YAML file
whose `kind` no definition claims is judged by its root `$schema`, if it has
one. Otherwise it isn't validated.

- YAML files never get the baseline, extensions, or triggers.
- Missing and unknown keys are always errors, because a YAML file has no
  compose step.
- Every root's definitions count; there's no shadowing here. Two definitions
  claiming the same kind is an error.
- A registered host's `kind: yaml-schema` files claim kinds too, below the
  shipped and schema-root definitions: a host's `roster` applies only where
  no local definition claims `roster`.
- In the editor, this needs DMLS attached to YAML buffers; see
  [install.md](install.md#yaml-files).

### List documents (`kind: list`)

`kind: list` is a shipped kind: a YAML file of rows that `load_data`
renders (see the `use-darkmatter` skill). DMLS completes its closed root
(`kind`, `list`, `template`, `$state`, `$schema`, `title`, `description`,
`tags`, `metadata`) and reports each structural problem as an error under its active classification with a range at the affected token or
mapping:

| Code | In the editor |
|---|---|
| `list/invalid-type`, `list/missing`, `list/unknown` | an unknown root key, or `list` missing, `null`, or not an array |
| `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown` | `template`, `$state`, or `$schema` of the wrong shape, `null`, or a blank reference; an inline `$state`/`$schema` field that does not parse (at that field); a bad union arm (at that arm) |
| `list/invalid-type` | a row that is neither a string nor a mapping |
| `list/empty`, `list/invalid-type`, `list/missing` | a blank or non-string `name`, or a missing one no `template` default supplies |
| `list/not-allowed` | a row or `template` writing `id`, `index`, `count`, `is_first`, `is_last`, or a host-reserved key |
| `list/not-allowed` | a template string that is `$(…)` shell expansion |

The structural check reads no template inputs and runs no templates.
Composition also checks caller values against the list's `$schema` and
rendered rows against `$state`. Both the editor and composition can report
`list/invalid-type`, with details identifying the problem each found.
A registered host list kind (Claudine's `kind: sequence`, rows
under `sequence:`) gets the same checks beside its own definition's; where
the definition marks a key `removed(…)`, its removal hint wins.

## Always-on schemas for parts of the tree (`.dmls.toml`)

```toml
[schema.extensions.team]
path = "schemas/team-prompt.yaml"   # a document schema (relative to the first workspace folder)
globs = ["prompts/**"]              # relative to the workspace folder
```

Extensions apply in name order, and they are **editor-only**: `md` doesn't
read them. Use a trigger with `$path` when `md` should apply the schema too.

## Claudine

Claudine's schemas reach DMLS as a **host registration**, not as files in a
schema root. Claudine's setup (`claudine setup`) publishes them to
`~/.claudine/registrations/darkmatter/` and adds the manifest to
`~/.darkmatter.yaml`:

```yaml
# ~/.darkmatter.yaml
register:
    - ~/.claudine/registrations/darkmatter/manifest.yaml
```

With that entry, DMLS types Claudine documents in any folder, with no
configuration and no `$schema`: frontmatter checks, completion, and hover,
the `seq`, `loop`, and `group` globals, Claudine's `current.claudine_pid`
and `current.agent_pid`, and Claudine's lifecycle events and verbs
(`start:`, `success:`, `say`, …).

- **A document is Claudine's when one of Claudine's triggers matches it**
  (it has a lifecycle event of Claudine's, `prompt`, `agent`, `model`,
  `sequence`, …). A document with only keys every host shares
  (`initialize:` alone) stays a plain Darkmatter document. A document two
  registered hosts both match is analyzed as plain Darkmatter with a
  `integration/ambiguous` warning.
- **A YAML file with `kind: sequence`** is judged by Claudine's registered
  definition, unless a shipped or schema-root definition claims that kind.
  When the registered definition owns it, expression-typed task guards and
  lifecycle sites get the host's completion, hover, navigation, and diagnostics.
  Plain YAML strings stay data; a local kind override gets no registered globals.
  Once Claudine's registration is format 4, the file is also a list kind:
  it gets the [list checks](#list-documents-kind-list), and `load_data`
  of it is typed and rendered like a `kind: list` file.
- **Upgrading to format 4.** Install the new `md` and `dmls` first, then
  run `claudine registrations publish`. A `dmls` that reads format 3 only
  refuses a format 4 manifest with "unsupported host registration format
  version" and treats Claudine documents as plain Darkmatter until it is
  updated; a new `dmls` keeps reading a format 3 bundle, without list
  kinds.
- **Don't copy Claudine's files into a schema root.** A copied trigger is an
  ordinary trigger layered on top of Claudine's, not a replacement, and a
  copied lifecycle artifact supplies nothing.
- **`integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown` saying "unsupported host registration format version"**
  (format 1 or format 2) means an older Claudine install. Update Claudine and
  run `claudine setup` or `claudine doctor --fix`: it republishes the format 3
  bundle in place (manifest last) and rewrites any legacy `~/.claudine/darkmatter-host.yaml`
  entry in `~/.darkmatter.yaml`.
- **After an upgrade or a new setup**, DMLS waits until the published files
  have been quiet for about 300 ms, keeps showing the previous results
  meanwhile, then reloads. No restart is needed, and a warning the new files
  fix clears by itself.
- **`prompt` and `sections` aren't completed.** Inline composition's rule
  ("one of `prompt` or `sections`") is validated but offers no completion or
  hover.
- **`integration/conflict`** (an error on the document) means two of
  Claudine's matching triggers disagree about one property. It's a defect
  in the published files, not in your document; update Claudine.

## Schema templates

A `$schema` or trigger payload containing `{{{ … }}}` slots is resolved in the
background. Until the first result arrives, diagnostics show
`dm.schema.slot_pending`. A slot that needs to read a file you haven't
approved shows `schema/not-approved/non-interactive`, with quick fixes that
grant the read.
