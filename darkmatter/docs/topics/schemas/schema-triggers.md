---
kind: canonical-documentation
---

# Schemas Applied by Triggers

A schema trigger applies a frontmatter schema to matching documents without
requiring each document to name it with `$schema`. Put the trigger in one of
the document's [schema roots](./definition.md#schema-roots). Its `match`
conditions select documents; its `$schema` supplies the types they must follow.
For condition syntax and path matching, start with
[Schema Triggers in Darkmatter](./schema-targeting.md).

## Invalid discovered triggers

A trigger that fails to load is skipped with a warning; it never stops the
work it was discovered for. Every other valid trigger still applies, and
composition, validation, and cleaning continue with the baseline, those
triggers, and the document's own `$schema`. Fix the file and the next run
picks it up.

For example, this unfinished `schemas/memory.yaml` uses keys the envelope does
not support:

```yaml
kind: schema-trigger
title: Memory Trigger
notes: TODO
match:
```

Composing a prompt that declares no `$schema` still succeeds. The composed
document goes to stdout, and stderr carries one warning that names the
trigger file, lists the keys it does not accept, and says which keys a
trigger file may hold:

```text
■ Warning: Malformed Schema (schema/malformed)
┃
┃ This schema-trigger file holds keys the trigger grammar does not declare:
┃
┃ - `title`
┃ - `notes`
┃
┃ Only these keys may be written there:
┃
┃ - `kind`
┃ - `name`
┃ - `description`
┃ - `match`
┃ - `$schema`
┃ - `types`
┃ - `registration-mode`
┃
┃ Remove each unknown key, or correct its spelling.
┃
┃ schemas/memory.yaml
```

The warning blames the trigger, never the document being composed, and it is
not a schema-load error. Its diagnostic code is the typed cause classification
and its severity is `warning`.

### What is skipped, and what still fails

A file is skipped with a warning when it
[claims the envelope](./definition.md#which-files-claim-the-envelope) and then
fails to load for any reason:

- its YAML does not parse, or its `kind` is null, not a string, or a
  retired spelling of `schema-trigger`;
- the envelope has unsupported keys, a missing or invalid `match`, an invalid
  or vacuous condition, or a retired spelling such as `any:`;
- its payload is missing, does not parse, imports something that does not
  resolve, forms a cycle, is not merge-compatible, or does not compile, even
  when the trigger would not match the current document and even when a
  later layer would replace the broken property.

A trigger is installed only once its envelope and its whole payload have
loaded, so a skipped trigger never contributes part of a schema. A trigger
that loads but whose schema rejects a document still fails that document's
validation, as before. YAML that does not claim the envelope (payloads,
type libraries, unrelated files, even unparseable ones) is not a trigger and
produces no warning.

Some failures are not about one trigger, and they still fail discovery with
an error instead of producing an apparently empty registry:

- a schema root that cannot be listed or read, and a file in it that cannot
  be read before it is classified;
- two file names in one root that differ only by case;
- an embedded bundle whose structure is invalid.

Recovery covers automatic discovery only. A document `$schema` that cannot
load is still an error, and so is a `$schema` that names a trigger file,
including one discovery skipped.

### A warning for documents, an error for the trigger file

The same trigger defect is reported with two severities, depending on what is
being checked:

| What is checked | How a bad trigger is reported |
| --- | --- |
| A Markdown document whose schema roots hold the trigger | the trigger is skipped with a typed failure **warning**, as above |
| The trigger file itself, validated as a [YAML document](./definition.md#yaml-documents) | **errors** in that file: its problems against the shipped `schema-trigger` definition, then any `kind_check` problem (`parameters/invalid-value`) |

A broken trigger is not the fault of the Markdown document that happened to
discover it, so that document only gets a warning. When you check the
trigger file, the defect is the file's own. For example, this trigger
satisfies the `schema-trigger` definition, but `$path` cannot use `@`:

```yaml
kind: schema-trigger
match:
    all:
        - $path: "@/docs/**"
        - title: string(required)
```

Validated as a YAML document, it reports one `kind_check` error at line 4,
column 18, the quoted glob. A Markdown document that discovers it gets the
skipped-trigger warning instead, positioned at the same line. The trigger
file's kind checks cover the trigger grammar: `$path` globs, an empty `match`
list, a vacuous match, `min-match` count bounds, and match-safe conditions
(see [Kind Checks](./definition.md#kind-checks)); which keys the file may
have is its definition's question alone. Discovery for a Markdown document
loads a trigger with the trigger parser, which accepts only `kind`, `name`,
`description`, `match`, `$schema`, `types`, and `registration-mode`, and
refuses an explicit `null` for `name`, `description`, `types`, and
`registration-mode`. `registration-mode: additive` matters only to a host
registration (see
[Additive triggers](darkmatter/docs/topics/host-registration.md#additive-triggers-type-a-key-under-any-host));
a schema root layers an additive trigger like any other, though its payload
must still keep the additive rules (an open inline root, no `required`,
`default`, or composition-written property). Validate a trigger file
with `md schema validate`, which exits `1` and reports the
problem as `"kind": "kind_check"` in JSON. DMLS publishes the same check on
the open trigger file as a `parameters/invalid-value` error on the quoted glob
(see [DMLS Schema Support](./dmls-schema-support.md#yaml-documents)).

### Where a failure is positioned

A skipped trigger's warning carries a one-based line and column in the
trigger file when Darkmatter can find the node the failure is about:

- for YAML that does not parse, the parser's error position;
- for an envelope or `match` grammar failure whose message names a field,
  such as `` `match.all[0].$path` ``, the node at that field: the offending
  `$path` glob, the `count` of a `min-match`, or an empty `match` list;
- for a trigger that omits `match`, the trigger's mapping, at its first key
  after any leading comments (a `match` written as `null` is reported at
  that value);
- for a property condition that does not parse or uses a constraint a match
  may not (an imported type, a default), the condition's own value, however
  deep in `all`, `group`, `none`, or `min-match` lists it sits, never the
  payload property of the same name;
- for a mapping that mixes combinators with property conditions, that
  mapping;
- for a vacuous match, the `match` value.

For example, in this trigger the typo is reported at line 6, column 23,
the value of the `kind` condition inside the `group`:

```yaml
kind: schema-trigger
match:
    all:
        - group:
              - prompt: string(required)
              - kind: literal(inline-compose; requird)
$schema:
    kind: string
```

Any other envelope failure (an unknown top-level key) has no position.

A failure inside a payload or import file has no position in the trigger
file (see [Where the warning appears](#where-the-warning-appears)).

### Shadowing is unchanged

A skipped file keeps its file name. It still shadows a file of the same name
in every later schema root and in a program's embedded bundles, so a broken
local override never lets a farther copy stand in for it. Shadowed files are
never read and produce no warnings. Delete the broken file and the next run
applies the normal shadowing rules again.

```mermaid
flowchart TD
    F["YAML file in a schema root"] --> S{"same file name in<br/>an earlier root?"}
    S -- yes --> X["shadowed: never read, no warning"]
    S -- no --> C{"claims<br/>kind: schema-trigger?"}
    C -- no --> O["not a trigger: no warning"]
    C -- yes --> L{"envelope and payload<br/>load and compile?"}
    L -- yes --> I["installed in the registry"]
    L -- no --> W["skipped with a warning;<br/>its name still shadows later roots"]
```

An invalid trigger in an [embedded bundle](./definition.md#embedded-trigger-bundles)
is skipped the same way. Its warning names it as
`embedded:{bundle}/{file name}`, never as a file path, and the name stays
claimed from later bundles. A host that ships its bundle
[prepared](./definition.md#prepared-bundles) cannot ship an invalid trigger
this way: generating its artifact fails on one.

### Where the warning appears

Ordinary output writes the warning to stderr and keeps stdout for the
command's normal output. A machine-readable report carries the warning
instead and does not repeat it on stderr.

| Command | Ordinary output | Report mode |
| --- | --- | --- |
| `md compose` | stderr, after the document (after the report for `--shell`); on a failure, before the error | [`--output json`](../../cli/data-contracts.md#codes): a typed failure diagnostic whose `location` is the trigger file at the [failure's position](#where-a-failure-is-positioned), omitted when unproved |
| `md schema validate` | stderr, before the file's result (also with `--quiet`) | `--output json`: a row in the `warnings` of the first file that discovers the trigger |
| `md schema triggers` | stderr; the trace on stdout names each skipped trigger and its code in a "Skipped invalid triggers" section, between the shadowed envelopes and the triggers, without repeating the warning | — |
| `md clean` | stderr; on a schema failure, before the error | [`--output json`](../../cli/clean.md#version-1-json-envelope): the top-level `warnings` array, also in the envelope a schema failure prints |
| DMLS | a warning diagnostic on the trigger file, at the start of the line of the [failure's position](#where-a-failure-is-positioned) when it has one; see [Failures](../../lsp/indexing.md#failures) | — |

A warning row is a classified event. For a malformed trigger, its
classification, severity and location fields look like this (other entry fields
are omitted):

```json
{
  "code": "schema/malformed",
  "type": "schema",
  "subtype": "malformed",
  "severity": "warn",
  "location": { "file": "/repo/schemas/memory.yaml" }
}
```

The record's message explains the typed failure, and `detail.reason` names
it with a token a handler can match, such as `trigger_envelope_yaml` (the
file is not valid YAML; the parser's words are in `detail.parser_message`),
`trigger_match` (a malformed field, named in `detail.field`, with the
broken rule in `detail.rule`, such as `unknown_keys` or `path_pattern`), or
`trigger_vacuous_match`. An embedded trigger without a proven file location
omits `location`.

When the failure is inside a
payload or import file, the message also names that file (`… (in
/repo/schemas/memory-payload.yaml)`). The named file is the one that holds
the failure:

- a payload reached through another schema file (`$schema: ./alias.yaml`,
  whose own `$schema` is `./raw.json`) names the file that wrote the rejected
  schema, `raw.json`;
- an unknown type name names the file that wrote the reference, or, when the
  trigger wrote it, the import whose types were searched;
- a payload or import that does not exist names no file, only the reference
  that did not resolve.

A line and column inside a payload or import appear only in the message,
never as a position in the trigger file.

The warning is kept when the command later fails for another reason, such as
a valid trigger rejecting the document or the document's `$schema` not
loading. `md schema validate` keeps its exit status; the warning only rides
along.

`md compose` delivers the warning even when it stops before composing the
document: a `--shell` inspection, a lifecycle whose `initialize` skips the
document (the run still succeeds and writes nothing) or fails (an `error`
action), a lifecycle `shell` that fails before composition (a missing
placeholder value or a refused approval), a lifecycle call the passive check
rejects, references that do not resolve, and a composed document that cannot
be rendered in the requested `--output` format. Reference checking reads each
transcluded document in its own context, so a refusal for unresolved
references also reports a trigger that only a transcluded document's schema
roots hold (for example `alpha/schemas/` for an included
`alpha/docs/child.md`), even though the root document never composes.

Shell preparation walks every transcluded document before any command runs,
whatever its `when=` condition, so it finds such a child-only trigger too.
`md compose`, with or without a lifecycle, delivers what that walk found:

- when composition then skips the child (`::file ../alpha/docs/child.md
  when=false`), on success;
- when preparation refuses a shell command, because no `shell-commands` rule
  approves it (or an exclusion matches it) on a non-interactive run
  (`Approval required`) or the built-in blacklist rejects it;
- when a later document in the walk fails, such as a sibling whose `$schema`
  does not load: the triggers found before the failure, in the order they
  were found.

For example, with the trigger above:

```console
$ md compose --shell prompt.md
No shell commands discovered.

No ICMP probes discovered.

■ Warning: Malformed Schema (schema/malformed)
┃
┃ This schema-trigger file holds keys the trigger grammar does not declare: …
┃
┃ schemas/memory.yaml
```

Each trigger is reported **once per invocation**, however many documents,
transclusions, or schema passes discover it. Triggers are told apart by their
full identity (the normalized file path, or bundle and file name), never by
file name alone, so two triggers that share one broken payload each get a
warning. Each trigger reports its first failure only; fixing it can reveal
the next one. A new invocation reports the warning again.

### Making the warning blocking

By default the warning never fails a command. In CI you can make it fail
`md compose`:

```sh
md compose doc.md --deny expression/malformed --deny expression/not-allowed --deny internal/bug --deny schema/conflict --deny schema/cycle --deny schema/empty --deny schema/invalid-type --deny schema/malformed --deny schema/malformed-path --deny schema/missing-file --deny schema/not-allowed --deny schema/not-approved/non-interactive --deny schema/not-approved/rejected --deny schema/not-readable --deny schema/unknown
md compose doc.md --deny all
```

Either stops composition once the document's schemas are prepared, before
any of its expressions, shell commands, or children run, and writes no
document. The warning keeps its `warning` severity and its trigger source;
see [Diagnostic Policy](../../cli/policy.md#diagnostics---deny).

A trigger that only shell preparation finds stops the command at that walk,
before any shell command is approved, prompted for, or run. With the
child-only trigger above, the allowed `::shell` below never runs:

```console
$ cat docs/prompt.md
::shell git init --quiet scratch

::file ../alpha/docs/child.md when=false
$ md compose --deny expression/malformed --deny expression/not-allowed --deny internal/bug --deny schema/conflict --deny schema/cycle --deny schema/empty --deny schema/invalid-type --deny schema/malformed --deny schema/malformed-path --deny schema/missing-file --deny schema/not-allowed --deny schema/not-approved/non-interactive --deny schema/not-approved/rejected --deny schema/not-readable --deny schema/unknown docs/prompt.md
■ Warning: Malformed Schema (schema/malformed)
┃ This schema-trigger file holds keys the trigger grammar does not declare: …
┃
┃ alpha/schemas/memory.yaml
$ echo $?
1
```

A lifecycle run stops there too, after `initialize` (which runs before
preparation and keeps its effects). `--shell` inspection runs nothing, so a
denial leaves it unchanged: it still lists the commands, warns, and succeeds.

`--disable schema-triggers` turns discovery off, so no trigger applies and
none is reported.

### After a repair

Each lookup records what a skipped trigger read and where its payload
search looked, including locations that did not exist. Repairing or
deleting the trigger, repairing its payload or an import, or creating a
missing payload file (even together with its folder) makes the next lookup
load the trigger again instead of reusing a cached result, including when
every trigger was invalid the first time.
DMLS refreshes on the same changes through its file events; see
[When the registry changes](../../lsp/indexing.md#when-the-registry-changes).

## A payload that holds slots

A payload may take values from data with `{{ … }}`
[slots](./schema-slots.md). Such a payload is **pending**, never invalid:
discovery and matching read nothing a slot names, and `md schema triggers`
lists it as pending. When a document it matches is composed or validated,
the payload's slots resolve in that command's slot session, and the resolved
schema must then pass the same payload rules (a mergeable object schema that
compiles). A slot failure is reported at the slot, in the trigger's files.
A document the trigger does not match never evaluates its slots.

```yaml
# schemas/sandbox.trigger.yaml
kind: schema-trigger
match:
  topic: literal(sandbox; required)
$schema:
  os: enum({{ load_data("../data/os.yaml", "string[]") }}; required)
```

A payload property may also take its whole type from data, a
[template type](./schema-slots.md#template-types):

```yaml
$schema:
  owner: "{{ load_data('../data/owner-type.yaml', 'type-definition') }}"
```

The property name `owner` is written in the payload, so layering never needs
the slot's value: matching stays passive, the trigger is pending rather than
invalid, and the slot runs only after matching and whole-property
replacement have decided that the payload's `owner` survives. A document
whose own `$schema` declares `owner: string` replaces it, and the slot never
runs. Whatever the slot returns stays the type of `owner`: an object type's
nested keys never become sibling top-level properties. A template type may
not be the payload's whole `$schema` or an arm of a root union.

A slot in a `match` condition is refused: the trigger is invalid
(the typed cause classification, its message naming the slot), because only the
payload may hold slots.

## Applying a recursive type

A trigger payload can declare the same reusable and recursive types as a
document schema. For example, save this as `schemas/outline.yaml`:

```yaml
kind: schema-trigger
match:
    kind: literal(outline; required)
$schema:
    node: "{ title: string(required), children: node[](required) }"
    outline: node(required)
```

The trigger selects this document and validates every nested child:

```yaml
---
kind: outline
outline:
    title: Overview
    children:
        - title: Details
          children: []
---
```

Each node needs both `title` and `children`. An empty child list ends a
branch. A missing or invalid property deeper in the tree is reported at that
document value's path and source location. Completion and hover follow the
same type as the cursor moves into children.

The recursive type must eventually check a child value: an object property,
dictionary value, array item, or tuple slot. A cycle made only of aliases or
union alternatives is rejected. See
[Recursive Named Types](../../../../simplified-schema/docs/topics/language/objects-and-named-types.md#recursive-named-types) for the full
rule, including cycles across files and definition-versus-use-site behavior.

## Keeping document layers separate

The effective schema combines the baseline, matching triggers in their
established order, and the document's own schema. Later declarations win for
the same property. A document a [registered host](../host-registration.md#layering)
identifies also gets that host's matching triggers, between the baseline and
the schema roots' triggers. See [Merge Semantics](./definition.md#merge-semantics-baseline--document)
for the complete precedence rules.

The order also decides when a compiled validator is reused. Two documents
matched by the same triggers in the same order, with the same baseline and
`$schema`, share one validator (one per document folder when the schema
checks files); the same triggers in another order get their own,
because a later layer can win a property the other order would not (see
[Validator Cache](./definition.md#validator-cache)).

A type belongs to the source that declares it. A `node` in this trigger and a
`node` in the document's own `$schema` remain different types. Recursive
definitions, and every [shared](../../../../simplified-schema/docs/topics/language/objects-and-named-types.md#shared-named-types) structured type
a payload reaches (even from one place), are stored once in JSON Schema's
`$defs`, with references from their uses. Each payload is resolved on its
own and keeps its own definitions: a type that this trigger and the
document's `$schema` each use is stored in both, and the merge keeps one body
when the two are equal.

When layers bring definitions with the same generated key, an equal body is
kept once, so a trigger and a document that store the same imported type end
up with one copy. A different body under that key is renamed in the joining
layer (`node` becomes `node-2`) together with the references that layer
wrote. Shared and recursive definitions merge by the same rules. Literal
data containing `$ref` or `$defs`, such as a `default`, is not rewritten.

A raw JSON Schema trigger payload must remain a simple object schema. It may
have a root `$defs` with checked local references from its properties, but it
cannot use a root `$ref` or root union. The
[baseline restrictions](./definition.md#json-schema-baseline-restrictions)
also apply to trigger payloads. A discovered payload that breaks these rules
[skips its trigger with a warning](#invalid-discovered-triggers), even when
the trigger does not match the current document.

### Isolated properties across layers

Any layer that marks a property `isolated` keeps it local during
composition. Darkmatter collects the union of keys from the baseline,
every matched trigger, and the document's own `$schema`. This includes
trigger keys whose definitions are later pruned during schema merging.

For example, if a trigger declares `audience: string(isolated)` and
the document declares `audience: string(required)`, the effective
property is required and stays isolated. Both facts hold even though the
later declaration supplies the property's validation rules. The shipped
baseline's isolated keys remain in effect when a library request
disables baseline validation or falls back from an unavailable schema.
See [frontmatter transclusion](darkmatter/docs/transclusion/fm-transclusion.md#which-values-an-included-document-inherits).

## Validation and runtime phases

Trigger matching and validation are passive: expressions and shell commands
are not executed, and document values are not changed. Composition can perform
its separately authorized normalization steps. Recursive children that are
absent are not created merely to traverse their type.

Launch and Completion honor each property's own `required`, `generated`, and
`eager` markers below recursive references. A shared definition can serve both
an eager and a deferred property without changing the other use. See
[Validation Phases](../../inline/schema-validation.md#validation-phases).

For slow validation, inspect [CLI stage timings](../../inline/schema-validation.md#stage-timings--vv)
or [DMLS timing logs](../../lsp/indexing.md#schema-validation-timing-lines).

## Validate user-event templates

The shipped `user-event-template` trigger recognizes
`darkmatter/user-events/**/event.md` and treats its inline `$schema.detail`
as a closed declaration. An ordinary `md schema validate` checks the
declaration, example facts, expression names and restricted operations
without evaluating the template or running actions. DMLS uses the same
passive preparation for validation and completion.

```sh
md schema validate darkmatter/user-events/interpolate/undefined-untyped/event.md
cd darkmatter
just user-event-catalog --check
```

The explicit catalog verifier also evaluates the embedded examples with the
restricted template evaluator. After adding or removing a template, run
`just user-event-catalog --write` to refresh the literal embedded inventory
and maintained multi-target gallery golden.
See [user events](darkmatter/docs/errors/user-events.md) for the complete
frontmatter example, inherited detail rules and fallback behavior.
