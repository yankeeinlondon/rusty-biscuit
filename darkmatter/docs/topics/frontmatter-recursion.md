# Frontmatter and Recursion

When a document transcludes a child (`::file child.md`), the parent's
frontmatter is passed down and merged into the child's. The child is the
**receiving document**: it decides which values win and where keys sit.
Parsing and key order in a single document are covered in
[Frontmatter](./frontmatter.md).

## Which Value Wins

- A key only the parent has is inherited.
- A key both hold keeps the **child's** value when it is a scalar or a list.
  Lists are values, never concatenated.
- A key whose value is a mapping on both sides is merged key by key, by the
  same rules, at every depth.
- A child value of `null` means "not set", so the parent's value is used.
- A key a schema marks `isolated` is never inherited (see
  [Keys a Child Never Inherits](#keys-a-child-never-inherits)).

## Key Order

The receiving document's keys come first, in the order its author wrote them.
Inherited keys are appended after them, in the parent's order. The same rule
applies inside every merged mapping. Which side's value wins never moves a
key.

```markdown
<!-- parent.md -->
---
zeta: p
owner:
  name: Parent
  team: core
tags: [p1, p2]
note: from parent
---
::file child.md

<!-- child.md -->
---
own: c
owner:
  email: c@x
  name: Child
tags: [c1]
note: null
---
{{ fm }}
```

The child's `{{ fm }}` renders:

```json
{"own":"c","owner":{"email":"c@x","name":"Child","team":"core"},"tags":["c1"],"note":"from parent","zeta":"p"}
```

`own`, `owner`, `tags`, and `note` keep the child's positions; `zeta` is
appended. Inside `owner`, the child's `email` and `name` come first and the
inherited `team` follows. `note` sits where the child wrote it but takes the
parent's value, because the child's was `null`.

```mermaid
flowchart LR
    child[child frontmatter<br/>receiving document] --> set[apply set= and set.NAME<br/>values from the directive]
    set --> inherit[merge parent's state<br/>child values win]
    inherit --> result[child keys first,<br/>new keys appended in sender order]
```

### Directive `set` Values

Values a directive sets (`set='{ … }'`, `set.NAME=…`) override the child's
own values and are applied before the parent's state is merged. A directive
value of `null` really sets `null`. The child's keys stay first, keys that
only the directive sets follow in the order written, and inherited keys come
last:

```markdown
<!-- parent.md -->
---
zeta: p
alpha: p
---
::file child.md set.new_b=1 set.own="set" set.new_a=2

<!-- child.md -->
---
own: c
alpha: c
---
{{ fm }}
```

renders `{"own":"set","alpha":"c","new_b":1,"new_a":2,"zeta":"p"}`.

### External State

State a host passes to composition (for example Claudine, or a library caller
using `ComposeOptions::with_external_state`) is merged the same way into the
root document: the document's keys come first, its values win by default, and keys
only the external state holds are appended in its order.

### A Caller's Live State (`with_inherited_frontmatter`)

A host that calls one document from another (not by transclusion) can hand
the called document its caller's state with
`ComposeOptions::with_inherited_frontmatter`. The called document is the
receiving document, so the merge is the one described above: its own values
win, a key it leaves absent or `null` takes the caller's value at any depth of
a mapping both hold, and the caller's extra keys are appended in the caller's
order. Claudine uses this option for its sequence calls, `proxy`, and `prep`;
[What a called document receives](claudine/docs/topics/flow-control/flow-control-reference.md#what-a-called-document-receives)
shows the full precedence with worked examples.

The option takes two things:

- **the values**, as an ordered map;
- **a source map** (`ValueSources`) that says, for a path into those values,
  who wrote the value and in which file context. An entry covers everything
  below its path until a deeper entry says otherwise, and the entry at the
  empty path covers every value no other entry names.

```rust
let mut sources = ValueSources::new();
// Every value is the router's, written in `router/` ...
sources.record(vec![], ValueSource::new(SourceTier::Document, router_supplier, router_context));
// ... except one leaf the router itself inherited from `far/`.
sources.record(
    vec![ValuePathSegment::Key("inputs".into()), ValuePathSegment::Key("deep".into())],
    ValueSource::new(SourceTier::Inherited, far_supplier, far_context),
);
let options = options.with_inherited_frontmatter(Arc::new(values), Arc::new(sources));
```

The source map decides two things for each value the document takes:

- **where a file reference resolves.** If the receiving document's schema
  types an inherited string as a file, it resolves from the source's context.
  A caller in `router/` passes `inputs.spec: ./spec.md`; a receiving document
  in `tasks/` that types `inputs.spec` as a file reads `router/spec.md`,
  while its own `inputs.notes: ./notes.md` still reads `tasks/notes.md`.
- **what the report says.** `ComposeReport::value_winners()` returns the
  source of every value the document did not write, by path: its tier
  (`Inherited`, `Input`, `Invocation`, `Runtime`, `DataDefault`,
  `SchemaDefault`), its supplier, and its file context. A value with no entry
  is the document's own. The winner is recorded where it is chosen, so two
  sources that supplied equal values stay distinct.

A host sometimes needs the merged values without composing the document, for
example to preview what a called document will read. `inherit_beneath` applies
the same merge to two plain values:

```rust
use darkmatter::markdown::compose::inherit_beneath;
use serde_json::json;

let child = json!({ "topic": null, "inputs": { "notes": "./notes.md" } });
let inherited = json!({ "topic": "auth", "inputs": { "spec": "./spec.md" } });

assert_eq!(
    inherit_beneath(&child, &inherited),
    json!({ "topic": "auth", "inputs": { "notes": "./notes.md", "spec": "./spec.md" } }),
);
```

Overrides, setters, and fallback values apply above and below this state
exactly as they do without it: an override or setter replaces an inherited
value, and a data override of `null` clears the key so that only a fallback
can fill it. An inherited value is data, so `{{ … }}` or `$( … )` text in it
is kept as written.

`ComposeReport::isolated_keys()` returns the keys the composed document never
passes on, which a host uses to filter the state that document sends to the
next one. A child the receiving document transcludes is not given the
caller's state directly. It inherits the receiving document's composed state,
less that document's isolated keys, and a child fetched over HTTP inherits
nothing. A string the receiving document itself inherited keeps its source in
that child: if the child's schema is the first to type `inputs.spec` as a
file, it still reads `router/spec.md`, beside the caller that wrote it.

### Fallback Values (`with_data_defaults`)

A library caller can also pass **fallback values**, with
`ComposeOptions::with_data_defaults`. A fallback is the weakest input: the
document takes it for a top-level key only when the document and every
other input (external state, `--set` overrides, data overrides, and
`key=value` setters) leave that key absent or `null`. It is applied before
the document's schema is checked, so a fallback can satisfy a `required`
key.

```text
document says        topic: null      (or no topic at all)
--set says           (nothing)
fallback says        topic: general
-> the document composes with topic: general

document says        topic: auth
fallback says        topic: general
-> the document composes with topic: auth
```

Each fallback is passed with the file-resolution context of whoever wrote
it (a `CallerInputRecord`). A fallback the schema types as a file, at the
top level or nested in a list or mapping, is resolved from that context,
not from the document: a fallback `spec: spec.md` written in
`callers/` names `callers/spec.md`, while a document that writes its own
`spec: spec.md` names the file beside the document. A fallback is data, so
`{{ … }}` or `$( … )` text in it is kept as written.

Fallbacks are not passed to a transcluded child. The child inherits the
value its parent took, as it inherits every other value.

## Inherited Values Are Data

The child receives the parent's **composed** values, and it treats them as data: it never evaluates a `{{ … }}`, converts a `{{{ … }}}`, or runs a `$( … )` it finds in them. The parent already evaluated what its author wrote, so evaluating it again in every child would let text produced by an expression, a file read, or a command become a new instruction.

```md
<!-- parent.md -->
---
area: claudine
note: "fixed {{{ area }}}"
---
::file child.md

<!-- child.md -->
Child: {{ note }}
```

The child composes to `Child: fixed {{ area }}`, exactly as the parent's own body would.

Values a transclusion directive sets (`::file child.md set.x="…"`) are authored when the parent wrote them literally in the directive, and data when any part of the directive's options came from interpolation (the parent evaluates `set.x="{{ v }}"` before the child sees it). The child's own frontmatter is authored and scanned as usual. See [Inserted Text Is Data](../inline/interpolation.md#inserted-text-is-data).

## Nested Content (`as_markdown`)

Content composed with the [`as_markdown(text)`](./darkmatter-expressions.md#functions)
expression function inherits from the document that calls it exactly as a
`::file` child of that document does: the caller's composed values arrive by
the rules above, the content's own frontmatter wins over them, and the
request's `--set` values and `path=value` setters still apply on top. A
transclusion inside the content passes the same values on.

```md
<!-- root.md, composed with: md compose root.md --state '{given: "state"}' given=setter -->
---
name: root
---
{{ as_markdown("name=[{{ name }}] given=[{{ given }}]") }}
{{ as_markdown("---\nname: own\n---\nname=[{{ name }}]") }}
```

The first call composes to `name=[root] given=[setter]` and the second to
`name=[own]`, the same values a `::file` child with that frontmatter would
see. Inherited values never appear in the frontmatter `as_markdown` returns;
only the keys the content itself wrote do.

A call inside the caller's frontmatter runs before the caller's own values
are composed, so it inherits only what the caller inherited: the request's
state, overrides, and setters, or for a transcluded caller, its parent's
values.

## Keys a Child Never Inherits

Some keys control how one document is processed, not what it says: its
`$schema`, its `prologue`, its lifecycle events, and so on. A child that
inherited them would be processed as if it were its parent, so a schema
marks them `isolated`, and a parent never passes an isolated key to a
child.

The rule applies to every way a parent reaches a child: a `::file` in the
body, a `prologue:` or `epilogue:`, content composed by `as_markdown`, and
the pre-flight and reference checks that read a child before it composes.
A [list document](./list-documents.md) read with `load_data` follows it too:
its templates read an isolated key of the calling document as unset, and
the key cannot satisfy the list's `$schema` requirements (see
[Isolated keys stay with the caller](./list-documents.md#isolated-keys-stay-with-the-caller)).

```markdown
<!-- parent.md -->
---
$schema:
  audience: string(isolated)
audience: maintainers
topic: auth
---
::file child.md

<!-- child.md -->
[{{ audience }}] [{{ topic }}]
```

The child renders `[] [auth]`: `topic` is inherited and `audience` is not.

A key is isolated when **any** schema that applies to the document marks
it: Darkmatter's built-in baseline, a schema trigger, or the document's
own `$schema`. A schema that declares the key again without the marker does
not undo it. The baseline's isolated keys apply even when a caller does not
validate against the baseline, and even when the document's own schema
cannot be loaded.

The baseline isolates these sixteen keys: `$schema`, `last_updated`,
`content_policy`, `hash`, `style`, `change`, `ctx`, `prologue`, `epilogue`,
`ignore_invalid`, `interpolate_code_blocks`, and the lifecycle events
`initialize`, `composed`, `failed`, `cancelled`, and `finalize`. So a
parent's `ignore_invalid: true` does not make a child tolerate its own
broken inclusions; the child writes the key itself if it should.

`title`, `description`, `tags`, `draft`, `metadata`, and `replace` stay
inheritable, so a partial can read its parent's title or apply its
parent's replacements.

An explicit value still reaches an isolated key: a directive's
`set.NAME=…` writes it on the child, as described in
[Directive `set` Values](#directive-set-values).

`ctx` is provided to each document by Darkmatter; document authors are
recommended not to write it themselves. A document that does write `ctx`
keeps it to itself.
