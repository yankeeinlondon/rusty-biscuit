---
kind: canonical-documentation
---
# Local Type References

A schema can define reusable named types and use them by name. A type defined
in the same schema is referenced by its **bare name**:

```yaml
$schema:
    person: "{ name: string(required), email: email }"
    author: person                 # the `person` defined above
    reviewers: person[]            # an array of that type
    editor: person(required)       # the type, plus a use-site constraint
```

`person` and `person@this` mean exactly the same thing; write whichever you
prefer. `@` is only needed for a type from another file, such as
`person@./people.yaml`. A bare reference also survives renaming the file,
which a `@./this-file.yaml` self-reference does not.

Besides `this`, one other right-hand side is a reserved word rather than a
file: `darkmatter:<stem>` names a type in one of the schema partials
Darkmatter ships, such as `count@darkmatter:lifecycle`. It resolves the same
from any schema, on disk or embedded, and never reads the disk; see
[Reserved Darkmatter References](objects-and-named-types.md#reserved-darkmatter-references-namedarkmatterstem).

See [External Schemas](../../../../darkmatter/docs/topics/schemas/authoring-schemas.md#external-schemas) for an
authoring walkthrough and
[Cross-File Named-Type Imports](objects-and-named-types.md#cross-file-named-type-imports-namefile)
for the full reference grammar.

## Where Local Names Live

A bare name, like `@this`, looks only in the named types of the schema where
the reference is written:

| Where the reference is written | Its local names |
|---|---|
| a schema file with both `$schema` and `types` | the entries of `types`; the exported properties remain separate |
| a `kind: schema` file | the entries of its `types` mapping |
| a schema file with `$schema` and no `types` | the top-level entries of its `$schema` mapping |
| a document's inline `$schema` mapping | the top-level entries of that mapping |
| one inline arm of a root union (`$schema` is a YAML sequence) | that arm's own top-level entries; names are never combined across arms |

When there is no separate `types` table, each top-level entry is both a property of the schema and a named type you
can reuse, so in a document's inline `$schema` a type such as `person` above
is also a frontmatter property. Keep reusable types in a schema file when they
should not be document properties, or declare them beside the export in `types`.
Without a separate `types` table, some schemas export no names to other files: a root-union schema
file, a schema file whose whole payload is a reference to another file
(`$schema: ./other.yaml`), and raw JSON Schema. Importing a name from one of
them is a schema error.

## Resolving a Name

- **Built-in keywords win.** `string`, `email`, `file`, and the other
  [built-in types](types.md#types) keep their meaning. If you define a
  local type with a built-in's name, select it with `@this`: `string` is the
  built-in, `string@this` is your type. This includes `unknown` (and its
  alias `any`), `null`, `alphanumeric`, and `shell`, so a schema with its own
  `shell` type refers to it as `shell@this`.
- **Names are case-sensitive** and use the identifier characters ASCII letters,
  digits, `-`, and `_`. `Person` and `person` are different types.
- **Forward references work.** A reference can name a type declared later in
  the same table.
- **Unknown names are errors.** A bare name that is neither a built-in nor a
  local type is a `SchemaError::UnknownNamedType` naming the type, the schema
  that was searched, and the property holding the reference. It is never
  treated as `unknown`, and it is never looked up in other active schemas,
  frontmatter, or runtime globals. A misspelled built-in such as `strng`
  therefore fails at the reference, unless a local type happens to have that
  name.
- **A type may refer to itself.** A local name can close a cycle, directly
  (`item: "{ children: item[] }"`) or through other types, as long as the
  cycle passes through a child value: an object property, a dictionary value,
  a list item, or a tuple slot. A cycle that never does, such as `a: b` with
  `b: a`, or `a: [a, string]`, is a `SchemaError::NonDescendingCycle` naming
  each reference in it, whether the hops are bare or explicit. See
  [Recursive Named Types](#recursive-named-types) below.
- **Chains are bounded.** A chain of references that never repeats a type
  and is deeper than 32 is a `SchemaError::ImportCycle`.

### Resolution stays in the defining file

Importing a definition does not change what its local references mean. If
`address@./contacts.yaml` uses a bare `postcode`, that `postcode` comes from
`contacts.yaml`, not from the importing document:

```yaml
# contacts.yaml
kind: schema
types:
    postcode: string(min(5); max(8))
    address: "{ street: string, postcode: postcode }"
```

```yaml
# document frontmatter
$schema:
    postcode: number            # unrelated to contacts.yaml's postcode
    home: address@./contacts.yaml
```

```mermaid
flowchart LR
    DOC["document $schema<br/>home: address@./contacts.yaml"] -->|"@./contacts.yaml"| ADDR["contacts.yaml<br/>address"]
    ADDR -->|"bare postcode"| PC["contacts.yaml<br/>postcode: string(min(5); max(8))"]
    DOC -.->|never consulted| DPC["document<br/>postcode: number"]
```

`home.postcode` is a string of 5 to 8 characters. If `contacts.yaml` did not
define `postcode`, the `UnknownNamedType` error would name `contacts.yaml` as
the schema searched.

### Composition operands

The operand of `...name` or `$extends` (see
[Object Composition](objects-and-named-types.md#object-composition-name-and-extends))
is looked up by every rule above: bare names, `Name@this`, `Name@file`,
embedded imports, names a host supplies, forward references, and `@this`
for a local type that shares a built-in's name (`...string@this`; a bare
`...string` is a grammar error). Two rules matter more here than for an
ordinary reference:

- **Copied keys add no names.** The local names are still the ones the
  author wrote. In a schema without a `types` table, a property that
  `$extends` brings into the root is a property, not a new local type:

  ```yaml
  $schema:
      $extends: base
      base: "{ helper: { q: string } }"
      x: "{ ...helper }"      # UnknownNamedType: `helper` is not a local name
  ```

- **A copied property keeps its defining file.** With
  `$extends: address@./contacts.yaml`, the copied `postcode` property still
  means `contacts.yaml`'s `postcode`, exactly as it does for `home` above.
  Each inline arm of a root union resolves its operands among its own
  entries.

## Inheriting Constraints

A named type carries all of its constraints wherever you use it, including
`required` and `generated`. You never have to repeat a constraint just because
the type has a name:

```yaml
kind: schema
types:
    code: string(required; generated)
    err: "{ code: code }"          # err.code is required and generated
```

Writing `code@this`, or importing the same definition from another file,
gives the same result, and so does a chain where one named type references
another. An array of a required type is a required property: `people:
person[]` is required when `person` is.

You can add constraints at the use site, but leaving them out never removes
an inherited one. For example, a reusable label sets a minimum length and the
property using it adds a maximum:

```yaml
kind: schema
types:
    label: string(min(3))
    title: label(max(80))
```

`title` accepts strings of 3 to 80 characters. A `min`/`max` at the use site
is read against the resolved type: characters for a string, a numeric range
for a number, and an item count when the named type is already an array. If
`title` instead adds `min(5)`, the stricter minimum wins. Contradictory
constraints, such as an inherited `min(10)` with a use-site `max(5)`, are a
`SchemaError::ConstraintConflict` naming both declarations instead of silently
dropping either one. The full set of merge rules is in
[Merging use-site constraints](objects-and-named-types.md#merging-use-site-constraints).

Constraints on array elements and on the array itself keep their own
meanings. A named `string(min(3))` used as `label[]` requires each item to
have at least three characters, while `label[](min(1))` additionally requires
at least one item. The two minima never merge.

An `alphanumeric` type's options are part of its identity, not constraints
to merge. A use site may repeat them exactly, but a different option set,
such as `slug(allow-periods)` over `slug: alphanumeric(allow-dashes)`, is a
`SchemaError::ConstraintConflict` (see
[Alphanumeric Strings](types.md#alphanumeric-strings)).

A use cannot remove a `required` that the reused type carries: even
`draft_code: [code, null]` inherits it, so the key must be written, though
`null` is then accepted. To reuse a type both where it is required and where
it is optional, leave `required` off the type and write it at the use sites
that need it (see
[Null-Admitting Properties](types.md#null-admitting-properties)).

This is different from [Schema Layering](../../../../darkmatter/docs/topics/schemas/authoring-schemas.md#schema-layering).
Reusing a type combines its constraints with the property's additional
constraints. Layering separate schemas chooses the whole property definition
from the higher-precedence schema.

For how presence inheritance interacts with optional values and `generated`,
see [Presence travels with the type](../../../../darkmatter/docs/topics/schemas/authoring-schemas.md#presence-travels-with-the-type).

## Descriptions and Editor Assistance

A reference also inherits the named type's description. A description at the
use site replaces that prose without changing the inherited constraints:

```yaml
kind: schema
types:
    label: string(min(3)) -> A human-readable label
    title: label(max(80)) -> The title shown above the article
```

`title` still accepts 3 to 80 characters, but its description is the
article-specific one. A property written simply as `title: label` keeps the
original description.

In DMLS, completion offers local names bare and uses `@this` only when a name
collides with a built-in. Hover shows the selected definition, and
go-to-definition opens its defining key. If two declarations introduce
contradictory constraints, the diagnostic identifies the consuming reference
and links to both declarations. Editing an imported definition refreshes the
documents that use it. See [DMLS Schema Support](../../../../darkmatter/docs/topics/schemas/dmls-schema-support.md#named-type-references)
for the diagnostics and editor limits.

## Recursive Named Types

A local type can use its own name to describe a structure that nests to any
depth:

```yaml
kind: schema
types:
    item: "{ value: string(required), children: item[](required) }"
    tree: item(required)
```

`tree` holds an `item` whose `children` are items, and `children: []` ends a
branch. Mutual recursion (`group: "{ members: member[] }"` with
`member: "{ name: string, group: group }"`) and a cycle that crosses into
another file through `Name@file` work the same way.

A recursive type keeps the rules on this page. A bare name inside it resolves
in its defining file, and every use inherits its constraints. The difference
is in storage: the type is stored once and each property refers to it, so the
use site, not the shared definition, decides presence (`required`,
`generated`, `eager`), whether `null` is accepted, the description, and any
extra bounds:

```yaml
kind: schema
types:
    item: "{ value: string(required), children: item[](required) }"
    root: item(required)       # must be present and not null
    optional: item             # may be missing or null
    few: item[](min(1))        # one or more items, none of them null
```

Two types with the same name in different schemas stay separate: `item` in
this schema and `item@./other.yaml` are two definitions. The same holds for
inline schemas: a document's own `$schema` mapping and the inline `$schema`
payload of each matching schema trigger each keep their own `item`, so
validation, completion, and hover under a trigger's properties use that
trigger's `item` even when the document or another trigger declares one too.
The child-value
rule, the error a rejected cycle reports, and how recursion reaches
validation, phases, conversion, and editors are described in
[Recursive Named Types](objects-and-named-types.md#recursive-named-types).

## Shared Named Types

A local type does not have to be recursive to be stored once. When a
structured type (an object, a dictionary, a tuple, or a list or union that
holds one) is reached from a value in the schema, even from a single
property, the generated JSON Schema keeps one copy of its body and each use
refers to it:

```yaml
$schema:
    person: "{ name: string(required), email: email }"
    address: "{ city: string(required) }"
    author: person              # one use
    reviewers: person[]         # a second use of the one stored `person`
    office: address             # used once: `address` is stored too
    slug: string(min(3))
    handle: slug(max(20))       # primitive aliases are always copied
```

Nothing about the rules on this page changes. Each use still inherits the
type's constraints and description, adds its own, and decides its own
presence, exactly as a copy would. A use whose additions a reference cannot
express, such as `suggest(...)`, is copied on its own while the other uses
stay references.

Which types are stored follows the same identity rules as recursive types:

- **A type is its schema plus its name.** `person` here and
  `person@./people.yaml` are two types, each stored under its own key. Two
  spellings of one file, such as `person@./people.yaml` and
  `person@people.yaml`, are one type, stored once.
- **Only reached types are stored.** A declaration no property reaches, or one
  named only inside a `function(...)` signature, adds nothing.
- **Each schema layer has its own table.** A document's `$schema`, each
  matching trigger payload, and the baseline are resolved separately, and
  each stores the types it reaches in its own definitions.
- **Merging keeps each layer's types apart.** When layers that store
  definitions are combined, an equal body under the same key is kept once,
  and a different body with the same key is renamed together with the
  references its layer wrote. A shared definition merges exactly like a
  recursive one.

The full eligibility and fallback rules are in
[Shared Named Types](objects-and-named-types.md#shared-named-types).

## Serialization

When Darkmatter serializes a type expression, a local reference is written
bare. The one exception is a local type whose name is also a built-in:
it is written `string@this`, because bare `string` would mean the built-in. A
cross-file reference keeps its target (`person@./people.yaml`). A
composition operand is written as authored: `...events` stays bare and
`...events@this` keeps its `@this`. Parsing the
written form gives back the same reference, so serialization never changes a
schema's meaning. Editing one value in a document does not respell untouched
references, so an existing `person@this` stays as written.
