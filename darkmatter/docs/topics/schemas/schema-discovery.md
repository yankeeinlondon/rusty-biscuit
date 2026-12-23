---
kind: topic
area: schema
---

# Schema Discovery

A YAML document whose top-level `kind` is claimed by a `kind: yaml-schema`
definition is validated against that definition (see
[YAML Documents](./definition.md#yaml-documents)). This page explains where
Darkmatter looks for those definitions, how it decides which one claims a
kind, and what happens when a definition is broken.

Two related topics live elsewhere: how trigger schemas are found for Markdown
documents is in [Repository Trigger Schemas](./definition.md#repository-trigger-schemas),
and inferring a schema from existing documents is
[`md schema detect`](./definition.md#cli-md-schema-detect).

## Where Definitions Come From

Every document can select the **shipped** kinds. Their definitions are
compiled into Darkmatter, so they apply in any folder, with or without a
repository. Simplified Schema owns all but `list`, which is Darkmatter's own.
Their prepared form is read from Darkmatter's [shipped artifact](./definition.md#the-shipped-artifact) instead of being
prepared on every run:

| Kind | Definition | Validates |
|---|---|---|
| `schema` | [`simplified-schema/schemas/schema.yaml`](../../../../simplified-schema/schemas/schema.yaml) | standalone schema documents, such as [`error.yaml`](darkmatter/registration/partials/error.yaml) |
| `yaml-schema` | [`simplified-schema/schemas/yaml-schema.yaml`](../../../../simplified-schema/schemas/yaml-schema.yaml) | kind definitions, itself included |
| `schema-trigger` | [`simplified-schema/schemas/schema-trigger.yaml`](../../../../simplified-schema/schemas/schema-trigger.yaml) | [trigger files](./schema-triggers.md) |
| `namespace-schema` | `simplified-schema/schemas/namespace-schema.yaml` | namespace declarations, such as [`ctx.yaml`](darkmatter/registration/ctx.yaml): Darkmatter's own globals and a host's |
| `expression-schema` | `simplified-schema/schemas/expression-schema.yaml` | expression-function catalogs |
| `mutation-schema` | `simplified-schema/schemas/mutation-schema.yaml` | side-effect catalogs |
| `list` | `darkmatter/registration/list.yaml` | the root of a list document: `kind`, `list`, `template`, `$state`, `$schema`, and the descriptive keys `title`, `description`, `tags`, `metadata`; any other root key is reported. Rows, `template` values, and the declarations are typed openly, so this definition does not judge a row's shape |

For a document inside a repository, Darkmatter also reads the definitions in
the document's five [schema roots](./definition.md#schema-roots):
`SCHEMAS_DIR`, the package's `schemas/`, the package area's `schemas/`, the
repository's `schemas/`, and `~/schemas`. Outside a repository only the
shipped kinds exist, so a `kind: roster` document there is not validated by
kind. (In the library this is `RegistryScope::for_context`: `WithRoots`
inside a repository, `ShippedOnly` outside one.)

A file in a root is a definition when its top-level mapping says
`kind: yaml-schema`. The roots are listed exactly as for trigger discovery:
only regular `.yaml` and `.yml` files directly inside a root are read, never
subfolders or symlinks, and two file names in one root that differ only by
case make that root a failure (see [When a Definition Fails](#when-a-definition-fails)).
Everything else in a root, such as payloads, type
libraries, and unrelated data, is ignored, even when it is not valid YAML. A
file that does not parse still counts as a definition when a line declares
`kind: yaml-schema` at column 0, the same lexical rule a trigger file uses
(see [Which files claim the envelope](./definition.md#which-files-claim-the-envelope)),
so a broken definition is never mistaken for an unrelated file.

```mermaid
flowchart TD
    S[shipped definitions] --> R[(claims by kind)]
    F[file directly in a schema root] --> C{"top-level<br/>kind: yaml-schema?"}
    C -- no --> X[ignored]
    C -- yes --> P{"valid, prepares, and<br/>claims a finite set of kinds?"}
    P -- yes --> H[healthy claim] --> R
    P -- no --> V{"its $schema still shows an inline<br/>literal or enum kind?"}
    V -- yes --> Res[reserved claim] --> R
    V -- no --> I[registry incomplete]
```

## Claims Decide, Not File Names

Trigger files shadow by file name: `schemas/notes.yaml` in a package hides a
`notes.yaml` in every later root. Kind definitions never do. Every definition
in every root is read, and the kinds it claims, not its file name or its
root, decide what it applies to:

| | Triggers | Kind definitions |
|---|---|---|
| A file of the same name in a later root | shadowed, never read | still a definition |
| Two files that apply to the same documents | both layer, in root order | a `Duplicate` error naming both |
| What selects it | its `match` conditions | the document's `kind` |

So a `schemas/roster.yaml` in a package and a `schemas/team.yaml` in the
repository root that both declare `kind: literal(roster; required)` make every
`kind: roster` document fail with:

```text
cannot select a schema for `kind: roster`: it is claimed by more than one definition: `/repo/area/pkg/schemas/roster.yaml`, `/repo/schemas/team.yaml`
```

The files are sorted by path, so the message is the same whichever root each
came from. Keep exactly one definition per kind; delete or rename the claim of
the other.

A repository file that claims a shipped kind is a duplicate too: a
`schemas/my-trigger.yaml` declaring `kind: literal(schema-trigger; required)`
makes every trigger file in that repository fail selection, and the message
names the compiled-in definition by its repository-relative path,
`simplified-schema/schemas/schema-trigger.yaml`. A copy of a shipped file under
another path, such as `~/schemas/schema.yaml`, is a duplicate in the same way.

Kinds compare exactly, including case: a definition claiming `roster` does
not claim `Roster`.

## Editing a Shipped Definition in Its Own Repository

A shipped definition is also an ordinary file in the repository it is built
from. When a definition in a schema root sits at a shipped definition's
repository-relative path (for example `simplified-schema/schemas/schema-trigger.yaml`,
relative to the document's repository root) and claims that same kind, it
**replaces** the compiled-in copy instead of duplicating it. An edit to that
file therefore applies at once, with no rebuild, to every document whose
schema roots include its folder. In the repository these definitions are
built from, `simplified-schema/schemas/` is the `simplified-schema` package
area's root, so documents in that area see the edited trigger definition; a
document in another area, Darkmatter's included, still uses the compiled-in
copy.

A file at a shipped path that claims a different kind is an ordinary
definition, and the shipped one stays in place.

The disk copy is prepared from its text like any other definition in a
schema root. The compiled-in copy changes only when you rebuild, so after
editing a shipped definition run `just shipped-schemas` from the repository
root to regenerate the shipped artifact. Until you do, the
`shipped_artifact_is_fresh` test fails, and a rebuilt binary refuses the
artifact and prepares what it holds from text: the same result, with a
slower start.

## When a Definition Fails

Reading the definitions never fails as a whole. A broken definition or an
unreadable root is recorded, and it affects only the documents whose
selection it could change:

```mermaid
flowchart TD
    D["document with a string kind"] --> U{"a schema root<br/>could not be read?"}
    U -- yes --> RU["RootUnreadable error"]
    U -- no --> C{"what claims the kind?"}
    C -- "one healthy definition" --> OK[validated by it]
    C -- "two or more definitions" --> DU["Duplicate error"]
    C -- "a failed definition" --> RE["Reserved error"]
    C -- nothing --> I{"did a definition fail<br/>without showing its kinds?"}
    I -- yes --> UN["Unavailable error"]
    I -- no --> F["root $schema, or not validated"]
```

- **Reserved.** A definition that fails but whose `$schema` still declares an
  inline `literal(...)` or `enum(...)` `kind` (in any inline root-union arm)
  keeps those kinds. A document of such a kind gets a selection error naming
  the definition and its defect, rather than silently passing. For example, a
  `roster` definition whose `platforms` imports `missing@./absent.yaml`
  reserves `roster`.
- **Incomplete.** A definition that fails before showing any kind (malformed
  YAML that still declares `kind: yaml-schema`, or a `kind: string(required)`
  that names no kind) could claim anything. Until it is fixed, a document
  whose kind no healthy definition claims fails with "schema selection is
  unavailable", naming that file. Kinds a healthy definition claims, shipped
  kinds included, are unaffected. A file in a root that cannot be read has the
  same effect.
- **Unreadable root.** When a schema root cannot be listed, or holds two file
  names that differ only by case, its definitions are
  unknown, so every document with a string `kind`, shipped kinds included,
  fails with an error naming the root. Make the root readable or remove it.

A document with no string `kind` is never affected by any of these. Its root
`$schema`, if it has one, still applies.

The selection error says _that_ a definition failed. The defect itself is
reported when you validate the definition file as a YAML document: its
problems against the shipped `yaml-schema` definition, or a
[kind check](./definition.md#kind-checks) that its `$schema` does not prepare
or claims no finite set of kinds. Run it with
`md schema validate schemas/roster.yaml`
([YAML documents on the command line](./definition.md#yaml-documents-on-the-command-line)),
or from the library with
[`validate_yaml_document`](./definition.md#validating-from-the-library).

## Reusing the Definitions

A library host that validates many documents in one context can read the
definitions once with Simplified Schema's `KindRegistry::from_filesystem` (or
`KindRegistry::build` with its own `SchemaRootSource`, for unsaved editor
buffers), passing Darkmatter's `kind_host()` so the shipped definitions and
the `darkmatter:` namespace are the ones Darkmatter uses, and pass the result
to `DarkmatterSchemas::with_kind_registry`. Building reads local files
only: it evaluates nothing, runs no commands, and fetches nothing.
`dependencies()` lists every file the registry read, and
`searched_locations()` every folder whose new files could change it; rebuild
the registry when either changes.
