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
