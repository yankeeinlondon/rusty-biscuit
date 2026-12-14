---
prompt: |-
    You are responsible for _documenting_ the DMLS support for SimplifiedSchema schemas.

    - use the darkmatter skill
    - read the document: @darkmatter/docs/topics/schemas/authoring-schemas.md for view on how SimplifiedSchema works
    
    Your documentation should match the style and level of detail of `{{dirname(ctx.self)}}/authoring-schemas.md`. Make sure that your document covers at least the following topics:
    
    - discuss what LSP features are implemented and which are not
    - discuss the extensibility that DMLS provides though configuration
    - discuss the extensibility that DMLS provides programatically

    If it can be made aesthetically tasteful it would also be nice to see a table that on one dimension shows the features an LSP can provide and on the other dimension shows the parts of the Darkmatter DSL which are supported. Regardless of how you present it, it's important to provide the reader with a view on how much "coverage" we currently provide to schemas in DMLS.

    If you want to visualize some aspects of your research you should feel free to use Mermaid code blocks.
kind: canonical-documentation
area: schema
tags:
    - schema
    - dmls
    - lsp
    - language-server
    - schema-validation
    - autocomplete
    - hover
    - diagnostics
hash: 7c075441cf9b6eef-e377c118e10a1054
last_updated: 2026-10-23
---
# DMLS Schema Support

## Overview

The **Darkmatter Language Server** (DMLS) is the piece of the Darkmatter package area that makes [Simplified Schemas](./authoring-schemas.md) come alive inside your editor. It speaks standard **LSP 3.17 over stdio** and targets four primary editors: VS Code, Zed, Neovim, and Helix. Its protocol behavior is covered by automated tests; most real-editor checks remain on the [manual smoke checklist](../../../dmls/docs/editors/smoke-checklist.md), with automated real-client coverage for Neovim's semantic-token integration.

Two principles govern everything in this document:

1. **The library owns schema semantics.** DMLS uses the same `darkmatter` library parsers, schema selection, validation, descriptor catalogs, and union-arm selection that `md compose` and `md schema validate` use. DMLS owns the LSP-specific assembly and presentation of completion items, hovers, diagnostics, and edits.
2. **Editor analysis is passive.** Schema requests run on source text, captured workspace context, and passive local-file resolution. DMLS may read local schema files and check whether referenced paths exist, but it never executes a shell command, fetches a remote URL, or mutates a file. A schema may *declare* `file(eager)` or `expression` values, but DMLS never executes their contents.

DMLS layers schema intelligence onto three authoring experiences:

- **consuming documents** — a Markdown file whose frontmatter is validated, completed, and explained against its effective schema
- **YAML documents** — a whole `.yaml` / `.yml` file judged by the schema it selects, by its location as a configuration file, its `kind`, or a root `$schema` (see [YAML Documents](#yaml-documents))
- **authoring schemas** — editing the `$schema` property inline, an external `kind: schema` file, or a trigger envelope, where the schema grammar itself becomes the language being edited

All three are covered below, and the [coverage matrix](#coverage-matrix) gives the honest per-feature scorecard for each.

## How DMLS Assembles the Effective Schema

Before any schema intelligence can fire, DMLS must decide *which* schema applies. A registered host can designate a standalone data kind for Markdown frontmatter. The host registers a YAML definition for the kind and a trigger whose sole match condition requires that literal `kind:`. The trigger payload also declares the literal. DMLS uses the kind definition for the full mapping, including any `$schema` field. For example, in a registered Claudine `kind: task` document, `$schema` can check a nested sequence's inputs at runtime. The editor uses the task kind's closed schema for the file's keys.

Other Markdown documents use the compose precedence described in [Authoring Schemas](./authoring-schemas.md#schema-layering).

```mermaid
flowchart TD
    BASE["Darkmatter base baseline"] --> MERGE["combined baseline"]
    EXT["extension baselines<br/>from .dmls.toml [schema.extensions.*]<br/>(globs match the document)"] --> MERGE
    TRIG["trigger envelopes<br/>discovered in the five schema roots<br/>(SCHEMAS_DIR, package, area, tree root, ~/schemas)"] --> REGISTRY["trigger registry"]
    HOST["registered host's matched triggers<br/>(one checked host layer, below the roots' triggers)"] --> ENGINE
    MERGE --> ENGINE["DarkmatterSchemas::effective_for"]
    REGISTRY --> ENGINE
    DOC["document frontmatter<br/>(including its own $schema)"] --> ENGINE
    ENGINE --> EFFECTIVE["effective schema"]
    EFFECTIVE --> DIAG["diagnostics"]
    EFFECTIVE --> ACTION["code actions"]
    EFFECTIVE --> FOLD["folding & symbols"]
    BASE --> SHAPE["property shape<br/>base → extensions → matching triggers → $schema"]
    EXT --> SHAPE
    EFFECTIVE --> SHAPE
    SHAPE --> COMP["completion"]
    SHAPE --> HOV["hover"]
```

A few details worth knowing:

- the base baseline always applies, so a document with no `$schema` of its own still gets schema-driven completion and hover for keys like `title` or `style`
- the base baseline is the [built-in baseline](./definition.md#the-built-in-baseline) compiled into the server, including the Content Policy schema it imports to type `content_policy`. Those compiled-in documents are never read from disk and never become watched dependencies, so the server needs no schema files to type a document. An extension, trigger, or document schema that declares `content_policy` replaces the built-in typing, as for any other baseline property
- extension baselines whose activation globs match the document contribute their shapes even when the document declares no `$schema`, so their keys are completed and hovered "for free"
- **matching trigger payloads feed completion and hover as well as diagnostics.** The property shape the editor completes and hovers from layers the base baseline, the matched extension baselines, each matching trigger payload in registry order, and then the document's own `$schema`. A later layer replaces an earlier layer's whole definition of a top-level property, exactly as validation merges them, so a document typed only by a trigger gets key, value, and nested completion and hover from it, and a property the document's `$schema` redeclares is completed and hovered from the author's declaration. For example, with a trigger that declares `mode: "enum(append, replace)"`, an empty `mode:` value offers `append` and `replace`; add `$schema: { mode: "enum(fast, slow)" }` to the document and it offers `fast` and `slow` instead. A trigger payload written as raw JSON Schema has no SimplifiedSchema shape: it still validates, but contributes no completion or hover
- trigger-declared properties count as declared for the undeclared-property advisory on `{{ … }}` expressions, as they do in `md compose`. Completion of property names *inside* an expression still offers only the document's keys and the parameters its own `$schema` declares; baseline, extension, and trigger properties are host controls, not parameters
- the effective schema (and every file it depends on — the referenced `$schema` file, its imports, its examples, and each matched extension baseline) is content-hash cached per document; editing any dependency invalidates the bundle immediately
- the cache is also keyed on the document's file-resolution context: its repository, its folder, its tree root and how that was chosen, the home folder, the environment (so `SCHEMAS_DIR`), and the extra `@` roots. A `$schema: ^shape.yaml` that resolves to a package's `shape.yaml` is never served to the same text once the package root changes; the schema is assembled again for the new context
- a failed assembly is cached together with the files its error names, so fixing an imported schema file clears the error without reopening the document
- a document's trigger registry (its schema-root files classified, its triggers loaded, their payloads resolved) is prepared once and then served from memory to every request, with no file read. A large payload, such as Claudine's, is expanded once instead of on every keystroke, completion, or hover. The registry is prepared again only when DMLS learns that one of its inputs changed:
  - a watched-file event or a save for a schema-root file, a trigger's payload, or a file the payload imports or uses as an example. The file is re-read and compared by content hash, so a save that changed nothing prepares nothing; a file created in or removed from a schema root or one of those files' folders always counts, as does a schema file or folder reported below a folder that a recursive `%` reference searched
  - a save-triggered rescan (clients without a file watcher), a configuration change, or a package-manifest change
- registries are prepared ahead of the requests that need them. At server start, a background thread prepares the registry of every workspace scope (each workspace folder, and each package and package area the repository's package catalog places inside it) before it lists the workspace files, so a broken trigger in an unopened package is reported at startup and a document in any of those scopes is answered from memory from its first request. The scopes are prepared again after each refresh (a watched or saved schema file, a server rescan, a configuration change, or a package-manifest change), so a newly declared package is prepared without a document opening there. Each document's own registry is prepared on a background worker the first time a request or diagnostics refresh needs it, reusing the prepared scopes' root contents; its schema-dependent requests wait for it, and its diagnostics are published once it is installed, while the server keeps handling edits, cancellation, and shutdown. A document outside every prepared scope gets its roots read then, and the folder's roots are never substituted for its own
- a YAML file in a schema root that does not parse and does not claim `kind: schema-trigger` is unclassified: it is neither a trigger nor a named schema, and it never breaks trigger discovery for the other files. A file that claims `kind: schema-trigger` but fails to load (not valid YAML, a bad envelope or `match`, or a payload that does not load) is skipped: the document's other valid triggers still apply, the skipped trigger contributes nothing to validation, completion, or hover, and a typed failure warning is published on that file (see [Invalid discovered triggers](./schema-triggers.md#invalid-discovered-triggers)). A schema root that cannot be read leaves the document without a registry, with a typed failure error
- a registry failure is logged when its state changes (a new failure, a different one, or a recovery), not on every request; the log lines are listed in [DMLS Indexing](../../lsp/indexing.md)
- saving a schema file applies the change even while that file is open in the editor; unsaved edits in an open trigger file reach the Markdown documents that use it only after the save. Unsaved edits in the file a document's own `$schema` names apply at once, and closing it unsaved goes back to the saved file. YAML documents are the exception: an unsaved `kind: yaml-schema` definition, a file it imports, and a root `$schema` file and its imports are what they are judged by (see [YAML Documents](#yaml-documents))
- when a schema fails to load, DMLS keeps the **last good** bundle serving completion and hover rather than flapping to nothing mid-keystroke. A skipped trigger is not such a failure: its schema is dropped, as above, and the valid triggers keep serving

DMLS searches the same five [schema roots](./definition.md#schema-roots) as `md`, for the document being edited (when it is inside an open workspace folder), so the editor and the terminal apply the same triggers and resolve the same bare-name `$schema`. `SCHEMAS_DIR` and the home folder come from the environment the editor started the server with: a GUI editor that was not launched from your shell may lack `SCHEMAS_DIR`, and a changed value takes effect after a server restart. Additional always-on baselines arrive through [configuration](#extensibility-through-configuration).

### Claudine documents

Claudine's schemas reach DMLS as a [host registration](../host-registration.md),
not as files in a schema root. Claudine's setup publishes its registration
bundle to `~/.claudine/registrations/darkmatter/` and adds
`~/.claudine/registrations/darkmatter/manifest.yaml` to the `register` list
of `~/.darkmatter.yaml`. DMLS then types a Claudine document in any folder,
with no `$schema` in the document and no configuration. The bundle holds
the file kinds a registration may carry:

| Kind | Claudine's files | What they do in the editor |
|---|---|---|
| `schema-trigger` | `composition.yaml`, `inline-composition.yaml`, `sequence-document.yaml` | select a composition or sequence document by its frontmatter |
| `schema-trigger` | `task-document.yaml`, `group-document.yaml`, `group-catalog-document.yaml` | select Markdown frontmatter that declares `kind: task`, `kind: group`, or `kind: group-catalog` |
| `yaml-schema` | `formal-sequence-file.yaml`, `task-file.yaml`, `group-file.yaml`, `group-catalog-file.yaml` | define the sequence, task, group, and group catalog contracts |
| `namespace-schema` | `seq.yaml`, `loop.yaml`, `group.yaml` | declare the `seq`, `loop`, and `group` globals for completion, hover, and expression checks |
| `schema` (types only) | `action.yaml`, `document.yaml`, `shared.yaml`, … | the types the files above import |

The bundle's `globals.lifecycle.json` supplies Claudine's events and verbs
(see [Host Lifecycle Artifacts](../lifecycle/host-artifact.md)). With the
registration installed, a misspelled verb, a malformed long form, or a
`shell` action in `initialize` is a diagnostic; `start:` items complete to
the action verbs, `mode:` to `append`/`replace`, and hovering `max_turns`
describes it.

A document is Claudine's only when one of these triggers matches it. A
document with only keys `md` shares with every host (`initialize:` alone,
say) stays an `md` document, and a document two registered hosts both match
is analyzed as `md` with a `integration/ambiguous` warning.

- **Nothing to copy.** A copy of a Claudine trigger in a schema root is an
  ordinary trigger layered on top of the registered one, never a
  replacement, and a `globals.yaml` or lifecycle artifact copied into a
  schema root supplies nothing. Remove such copies left from older
  instructions.
- **An old install is reported.** A `register` entry naming an older
  Claudine's `~/.claudine/darkmatter-host.yaml` (a format 1 manifest) gets
  a `integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown` warning asking you to run `claudine setup`,
  which publishes the current bundle and rewrites the entry.
- **The view follows upgrades.** When the installed files change, DMLS
  waits until they have been quiet for 300 ms, keeps serving the last
  loaded view meanwhile, then reloads (see
  [Changes are followed without a restart](../host-registration.md#changes-are-followed-without-a-restart)).
- **`inline-composition.yaml` completes and hovers like any trigger.** Its
  payload is a root union (`prompt` or `sections`). The editor sees every
  key either arm declares: a key both arms share (`agent`, `mode`, the
  lifecycle events) has its one declaration, so it hovers and completes as
  it does in an agent-only document, and both `prompt` and `sections` are
  offered as keys. Once a branch key holds a value, the arms that refuse it
  drop out of the view, so in a `prompt: hi` document `prompt` hovers with
  the prompt's own description, never the other arm's `null`:

  ```yaml
  ---
  prompt: hi
  agent: claude    # hover: "the agent (provider) to run"
  sec              # completes `sections`
  ---
  ```

  Validation is unchanged: the document must still match exactly one arm.

DMLS has no Claudine dependency and runs nothing of Claudine's: it reads
the published files through Darkmatter's library. The `claudine` binary
loads the same files from its compiled-in copy, so once the registration is
installed the editor and `claudine compose` judge a document's frontmatter
with the same definitions. [Claudine's Schemas](../../../../claudine/docs/topics/schemas.md)
describes what the files check.

### Templates (schemas with slots)

A `$schema` or matched trigger payload holding `{{ … }}` slots is resolved
off the request path, by a background worker of its own, and requests serve
its last resolution from memory: nothing a slot names is read or evaluated
while you type. Until the first resolution arrives, completion offers the
template's literal parts and diagnostics report `dm.schema.slot_pending`; an
unapproved read is a `schema/not-approved/non-interactive` warning whose quick
fixes approve it for the session or always (saving the file to your
`permissions.file-read`).

A property whose whole type is a slot (a
[template type](./schema-slots.md#template-types), such as
`status: "{{ … }}(required)"`) is shown as declared with its type pending:
hover names the property and says "type pending", completion offers its key
but no nested keys, values, defaults, or requiredness, and static union arms
beside it keep their own completions. Once the worker resolves the template,
the property behaves exactly as the returned type written in place would. If
a later resolution fails, the last resolved answers are marked stale and no
current "valid" diagnostic is published. See
[Schema Slots: In the editor](./schema-slots.md#in-the-editor).

## YAML Documents

A whole YAML file (any `.yaml` or `.yml` extension, in any letter case) is
not Markdown: a leading `---` is its YAML document marker, never a
frontmatter fence, and no Markdown body feature (directives, `{{ … }}`
interpolation, shell spans) applies to it. DMLS judges it exactly as
[`md schema validate`](./definition.md#yaml-documents-on-the-command-line)
does, through the same library entry point, and then projects the result:

- **As a configuration file.** Four exact paths are judged by their
  configuration contract before anything else is read (see
  [Configuration files](#configuration-files)). Their `kind` and `$schema`
  select nothing.
- **By `kind`.** A top-level `kind` claimed by a `kind: yaml-schema`
  definition (one of the shipped ones, one in the document's
  [schema roots](./definition.md#schema-roots), or, below both, one a
  [registered host](../host-registration.md#whole-yaml-documents) ships)
  selects that definition, and only that definition. The document's own `$schema`, if any, is then
  ordinary data.
- **By a root `$schema`.** With no claimed `kind`, a root `$schema` is the
  contract, resolved as frontmatter resolves it. `$schema` itself is never an
  unknown key, and its value gets the same reference hover, links, and
  go-to-definition as in Markdown.
- **Neither.** The document is not validated, and nothing is offered: no
  Markdown baseline key such as `title` applies to a YAML file.

No baseline and no trigger is layered in on either route. For example, with
the `roster` definition from
[Defining a YAML Document Kind](./authoring-schemas.md#defining-a-yaml-document-kind)
in `schemas/roster.yaml`, this open file gets one `parameters/invalid-value`
error on the `2`:

```yaml
kind: roster
roster_version: 2
platforms:
    - name: slack
```

### Configuration files

A configuration file has no `kind`, so DMLS recognizes it by where it is.
These four paths, compared exactly against the home directory and the
repository root DMLS captured for the document, are configuration files:

| Path | Contract |
|---|---|
| `~/.darkmatter.yaml` | `user-config` in `darkmatter/registration/darkmatter-config.yaml` |
| `<repo-root>/.darkmatter.yaml` | `repository-config` in `darkmatter/registration/darkmatter-config.yaml` |
| `~/.claudine/config.yaml` | `user-config` in `claudine/registration/claudine-config.yaml` |
| `<repo-root>/.claudine/config.yaml` | `repository-config` in `claudine/registration/claudine-config.yaml` |

Both schemas are compiled into DMLS, so a Claudine configuration is checked
even where Claudine is not installed or registered. The contract is the
same one `md` or Claudine loads the file with: completion offers its keys,
hover shows each setting's description and default (the two
`.darkmatter.yaml` scopes differ in their `file-read` default), and a value
the contract rejects is reported where it is written. For example, in
`<repo-root>/.claudine/config.yaml`:

```yaml
logging: false   # parameters/unknown: only the user file has `logging`
```

- An authored `kind` or `$schema` in a configuration file is data, not a
  selector. The contract does not declare either, so each is an unknown key.
- An empty buffer, such as a file just created in the editor, is judged as an
  empty mapping: no diagnostic, and completion offers every top-level key.
  (`md` and Claudine refuse an empty file when they load it; write `{}`.)
  This holds even before the file's folder exists, for example a
  `~/.claudine/config.yaml` buffer opened before `~/.claudine/` is created;
  DMLS never creates the folder.
- A `register` entry that cannot be used is reported on the file that has
  the problem, beside the file's own diagnostics (see
  [Host Registration](../host-registration.md#where-the-warnings-appear)).
- A file with the same name anywhere else, such as `docs/.darkmatter.yaml`,
  is an ordinary YAML document, selected by its `kind` or root `$schema`.

Beyond checking the file you are editing, DMLS reads the configuration the
way `md` does, to know your permissions and registered hosts. It observes
every file that load depended on: both `.darkmatter.yaml` files (present or
not), the file a `permissions` reference points at (such as
`~/.claudine/config.yaml`), every host manifest a `register` entry names and
the files that manifest names, and the repository's `HEAD`. Editing,
creating, or deleting any of them, or replacing one atomically by a rename,
refreshes the documents they serve without a restart. DMLS is a passive
reader throughout: it never migrates a legacy policy file, prompts, publishes
a host manifest, or runs anything. See
[In the editor (DMLS)](../host-registration.md#in-the-editor-dmls).

### What is reported

| Situation | Diagnostic |
|---|---|
| The file is not one admissible YAML document (malformed, a duplicate or non-string key, a second document) | one `frontmatter/malformed` error at the parser's position, and nothing else. A file whose `kind` claims `schema`, `yaml-schema`, or (in a `schemas/` folder) `schema-trigger` reports it under its own envelope code instead |
| The `kind` is claimed by two definitions, by a definition that failed, or cannot be ruled out because a definition in the roots failed | one the typed cause classification error on the `kind` value, with the definition files as related information |
| The root `$schema` does not resolve, or names a definition that fails | the typed cause classification (or the declaration's own code) on the `$schema` value; a failure inside the referenced file is related information in that file |
| The document does not meet its schema | the frontmatter codes, ranged the same way: a missing key on its parent mapping, an undeclared key on the key, a type or constraint failure on the value. A missing required key and an undeclared key are **errors** in either strict mode or not, since no compose step can supply or strip them |
| A Darkmatter kind's own checks (`schema`, `schema-trigger`, `yaml-schema`) | `parameters/invalid-value` errors, located where the library located them (for a trigger, on the bad `$path` glob) |
| A list document (`kind: list`, or a registered host's list kind) whose structure is wrong: an unknown root key, a missing or non-array rows property, a row that is neither a name nor a mapping, a bad or missing `name`, a reserved key, or a malformed `template`, `$state`, or `$schema` | one error per finding under the corresponding event classification, such as `list/invalid-type` or `schema/malformed`, on the key of an unknown or reserved key, on the mapping that lacks a missing value, otherwise on the value. The definition's own problem at the same place is not repeated. Nothing a declaration names is read and no template runs; see [Checking a list without rendering it](../list-documents.md#checking-a-list-without-rendering-it) |
| A callable catalog (`kind: expression-schema` or `kind: mutation-schema`) whose callables fail the catalog reader (a folded-name collision, a reused built-in name, a missing or disagreeing category, `narrows(...)` in a mutation; a duplicate overload is a type-definition error at the later overload) | one `schema/invalid-type` error per failure at the failing declaration, with the conflicting declaration as related information; the file stays claimed by its kind and never falls back to a root `$schema`. The editor and `md schema validate` run the same reader, so both report the same errors |

Each problem is published once, and the selected definition is the only
judge of the file's shape. In a `kind: schema` or `kind: yaml-schema` file,
DMLS also reads the declarations themselves, as the selected definition
accepted them (so a checkout's edited copy of `schema.yaml` that allows an
extra key allows it in the editor too), and keeps that reading's findings:
named-type references, `suggest(...)` lints, and declaration errors at their
token. A definition problem is the kind's, so the reading's error for the
same text is not repeated beside it. In a `kind: schema-trigger` file in a
`schemas/` folder, the trigger's own envelope error is published only while
no definition has judged the file (for example while it does not load);
once one has, its report, with the trigger's `parameters/invalid-value`
findings, is the whole verdict.

A file in a `schemas/` folder is a trigger file only when its `kind` is the
string `schema-trigger` (or its retired spelling, reported as a rename). A
missing, null, or non-string `kind`, or any other string, claims nothing, so the open file gets exactly the diagnostics it would get in any
other folder. While `kind:` is still being typed, this file is clean, and
with `$schema: ./missing.yaml` added its one diagnostic is the reference
error on that value:

```yaml
kind:
owner: ops
```

Markdown trigger discovery reads the saved file more strictly: there, a
null or non-string `kind` in a schema root is a trigger that fails to load,
skipped with a warning (see
[which files claim the envelope](./definition.md#which-files-claim-the-envelope)).

Only a claimed `kind` makes a YAML file a schema document. A file whose
root `$schema` selects its contract is data of that contract, as Markdown
frontmatter is, however its other keys are named. Here `description`,
`categories`, and `types` are ordinary properties, so this file is clean:

```yaml
$schema:
    description: string
    categories: string[]
description: null       # an optional string admits null
categories: [ops, ops]  # a list of strings; duplicates are data
```

and this one gets one `parameters/missing` error for `owner`,
exactly as `md schema validate` judges it:

```yaml
$schema:
    owner: string(required)
```

A declaration problem inside the `$schema` value (an invalid type
expression, a root-union arm of the wrong shape, an unknown named type) is
the route's failure to prepare, published once on its token as in Markdown
frontmatter. A bare name resolves in the inline `$schema` alone: a sibling
`types` key is data, never a library of named types, so a `$schema`
property naming one of its entries is a `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown`
error on that name, as `md schema validate` reports it (exit `1`). Write the
file as `kind: schema` to give it a `types` table.

Values are judged softly, as `md` judges them: `port: "8080"` satisfies
`number`, nothing is written back, and a `{{ … }}` or `$( … )` string is
ordinary text (so it fails a `number` property and satisfies a `string`
one). Ranges are converted from the file's bytes into the negotiated
position encoding, so text after an emoji, CRLF line endings, and a
byte-order mark all land on the right column.

### Completion and hover

Completion and hover read the selected schema alone. Key completion offers
the definition's keys (with `literal(...)` values scaffolded), value
completion its enums and file paths, and hover shows each key's
description. In a claimed `kind: schema` or `kind: yaml-schema` file the
`$schema` and `types` values keep the schema-authoring completion and hover
described under [Authoring schemas](#completion); in a file whose root
`$schema` is its contract, that `$schema` value gets the same authoring
assistance, `suggest(...)` lints, and `Name@file` navigation an inline
Markdown `$schema` gets. Everywhere else in the file, completion offers the
selected schema's keys (the kind's, or the properties the root `$schema`
declares). While a buffer does not load,
completion and hover keep serving the last tree that did. The add-missing-key
quick fix is offered for a missing root key.

### When results refresh

```mermaid
flowchart LR
    subgraph worker["registry worker thread"]
        ROOTS["five schema roots and imports<br/>(open buffers in place of their files)"] --> KR["kind registry"]
        SHIP["shipped definitions"] --> KR
        KR --> CON["contract: selected schema,<br/>resolved and compiled"]
        DECL["kind and root $schema"] --> CON
        REF["root $schema file and its imports<br/>(open buffers in place of their files)"] --> CON
    end
    CON -->|installed per document| OV["YAML overlay<br/>(dispatch thread: checks data only)"]
    TEXT["document data"] --> OV
    OV --> DIAG["diagnostics"]
    OV --> COMP["completion & hover"]
```

The kinds a document can select are its **kind registry**, prepared beside
its trigger registry on the same background worker, from the same roots, and
never on the request thread. A request waits for it the first time, then
reads it from memory. It is prepared again, and the open documents it serves
are refreshed, when:

- a definition in a root is created, deleted, renamed, or edited on disk (a
  watched-file event or a save), or a file a definition imports changes;
- an open definition buffer, or an open buffer of a file a definition
  imports, is edited, even unsaved: the registry reads the buffer instead of
  the file, and reads the file again once the buffer closes;
- a YAML file is opened directly inside a schema root (also one whose
  folder does not exist yet, such as a `schemas/` never created), or where a
  definition's import was looked for, before it exists on disk: the registry
  reads it as if it were saved, and forgets it when it closes unsaved;
- a server rescan, a configuration change, or a package-manifest change
  marks every registry stale.
- the installed [host registrations](../host-registration.md#whole-yaml-documents)
  of the document's configuration change: after their files have been quiet
  for 300 ms and the reload completes, a contract a registered `yaml-schema`
  supplied is prepared again. A reload that finds the same registrations
  leaves every contract alone.

The schema the document selects, its **contract**, is resolved and
compiled on the same worker, once per declaration: editing only the
document's data checks the new data against the prepared contract without
reading or compiling anything, while changing its `kind` or `$schema`
prepares a new one (see
[YAML document contracts](../../lsp/indexing.md#yaml-document-contracts)).
A root `$schema` file (YAML, or a Draft 2020-12 `.json` JSON Schema), and
every file it imports, is a dependency of the contract, compared by content
hash, so editing it on disk, or editing its open buffer without saving,
refreshes the documents that name it; an open buffer at a
location the `$schema` lookup probed is selected before the file exists, and
closing an unsaved buffer goes back to the file. An open schema document
(`kind: schema`, `kind: yaml-schema`), and a root-`$schema` contract, read
their own `Name@file` imports the same way: an unsaved edit of an imported type
library changes the document's diagnostics and the hover of each import at
once. Any change to the document's own text replaces its whole result: removing
or changing `kind` or `$schema` never leaves an earlier schema's diagnostics,
completion, or hover behind, and a registry failure is never answered with an
earlier registry. Each workspace folder (and each package within it) selects
from its own roots; a registry or contract is never shared across contexts. A document
outside every workspace folder selects from the shipped definitions only.

The **shipped definitions** are the one part every registry shares. They are
compiled into the server and never change while it runs, so their prepared
form is read from Darkmatter's checked-in artifact (see [The Shipped
Artifact](definition.md#the-shipped-artifact)) the first time any registry
needs them, and every registry, contract, and workspace folder reuses that one
copy. Nothing above changes for them: the artifact holds only the compiled-in
seed, never a workspace's definitions, buffers, or roots, so a checkout copy of
a shipped definition still replaces it, and an unsaved edit still refreshes
exactly the registries that read it. The same holds for the baseline, the
global catalog, the function catalogs, and the `Name@darkmatter:` named
types.

## Implemented LSP Features

Only capabilities that are actually implemented are ever advertised — the capability advertisement grows feature by feature and never claims a surface the server cannot answer. This section walks through each implemented feature as it interacts with schemas.

### Diagnostics

Diagnostics are **push-based** (`textDocument/publishDiagnostics`): DMLS computes them on every change and publishes them, including an empty batch when a document becomes clean. Schema diagnostics arrive with precise, source-spanned ranges — value problems range the value, `parameters/unknown` ranges the offending key, and `parameters/missing` ranges the parent mapping so it is always visible.

| Code                                                           | Meaning                                                                                               |
|----------------------------------------------------------------|-------------------------------------------------------------------------------------------------------|
| `frontmatter/malformed`                                    | the frontmatter YAML could not be parsed                                                              |
| `schema/malformed`                               | the `$schema` value is not a valid schema shape (also covers a rejected standalone outer declaration) |
| `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown`                            | a property definition in a schema-authoring surface is invalid, including an unknown named type, contradictory constraints on a reused type, a named-type cycle, an unsupported postfix on a union-typed reference, and a composition operand (`...name` or a `$extends` item) whose target cannot be found or is not a named object, ranged on the whole operand with the target's declaration as related information (see [Named-type references](#named-type-references)) |
| the typed cause classification                                            | the schema could not be resolved, merged, or compiled; in a standalone schema file, an explicit `Name@file` target that cannot be found or read |
| `parameters/invalid-type`                                      | a value did not match its declared type                                                               |
| `parameters/invalid-value`                                         | a non-type constraint failed (range, length, pattern, enum, …)                                        |
| `parameters/missing`                                   | a required key is absent — **strict mode only**; in a Claudine prompt, only a `required; eager` input, as a **warning** with or without strict mode (see [Claudine prompts](#claudine-prompts)) |
| `output/required-property`                             | **warning**, Claudine prompts only: a required property that is not `eager` is, or may be, missing or invalid when the provider's completion check runs |
| `parameters/unknown`                                        | a key the schema does not declare is present                                                          |
| `parameters/removed`                                        | a key declared `removed(<replacement>)` is present; the message carries the replacement                |
| `parameters/unknown`                                      | **warning**: an undeclared key on an opted-in object is near one declared key, with advice for the authored placement |
| `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing-file`, `system/file/not-readable`                             | a `file(...)`-typed value failed to parse or resolve (a well-formed reference to a file that does not exist is not reported in the editor; `md` still rejects a missing `file(eager)` target) |
| `schema/malformed`                                 | a `suggest(...)` candidate is invalid metadata for its target schema                                  |
| `schema/missing`                        | reserved: a referenced bare property map lacking an envelope; the loader now rejects such a file instead |
| `schema/malformed`                                 | a recognized standalone schema envelope is malformed                                                  |
| `style/unknown` / `style/deprecated`             | `style:` surface problems                                                                             |
| `expression/malformed` / `expression/unknown`   | expression-typed frontmatter values that do not parse or call an unknown function (errors)            |
| `interpolate/undefined-untyped` or `condition/undefined-untyped`                            | an expression reads an undeclared document property (advisory warning; the property is valid)         |
| `interpolate/undefined-untyped` or `condition/undefined-untyped`                              | an expression reads a member its value's known object type does not declare (advisory warning)        |
| `expression/not-allowed`                     | a lifecycle `shell:` command or `set` value's `$( … )` reads a value that does not exist when commands are approved, such as `err` (error; see [Guard `detail` before you read it](../lifecycle/error-handling.md#guard-detail-before-you-read-it)) |
| `expression/unknown`                         | a dotted `current` read names a member the document's host does not have (error)                      |

The severity policy follows one guiding principle: *diagnose edit-time problems, not compose-time ones*. A document is a template; values arrive at compose time via CLI `--set`, seeds, `$(...)` expansion, or an interactive prompt. So:

- a `required` key that is absent is **not** flagged by default — it is expected to be injected at launch (`schema.strict` re-enables it)
- a key whose `default(...)` fills it, because it is missing or written as `null`, is never missing, even in strict mode, and expressions read it as present; a default that breaks its own definition is reported at its inline `$schema` declaration (or at the `$schema` value that references its file), and the document is not changed
- a value holding a deferred `{{ … }}` or `$(...)` construct is not type-checked; its type is unknowable until the value is real
- `unknown_key` is a warning by default and an error in strict mode

#### Claudine prompts

When the registered `claudine` host identifies a Markdown document as a
prompt it runs (`claudine compose` or `claudine inline-compose`; not a
sequence, task, group, or group catalog document), DMLS judges a missing property by when
Claudine needs it:

- A `required; eager` property is an input the caller supplies at launch.
  An editor cannot know whether a caller will, so its absence is one
  `parameters/missing` **warning** on the frontmatter mapping, with or
  without `schema.strict`.
- Any other `required` property is due only when the run finishes, because a
  `start` action, a frontmatter mutation, or (inline) the agent can still
  write it. Its absence is never a `parameters/missing` diagnostic. Instead,
  when nothing the document shows supplies it, DMLS publishes one
  `output/required-property` warning on the property's key under `$schema`
  (in a root union, the key in the alternative the document can still
  match). A property declared in a referenced schema file is reported on the
  `$schema` reference (in a list of references, the entry naming that file),
  with the declaration in that file as related information; one declared by
  the baseline or a trigger is reported on the frontmatter mapping, with
  that file as related information.

```yaml
---
$schema:
  spec: string(required; eager)   # warning: parameters/missing on the mapping
  ticket: string(required)        # warning: output/required-property on `ticket`
agent: claude
---
```

A `start: [{ set: { ticket: T-1 } }]` stack, or a written `ticket` value,
clears the `ticket` warning. A written template counts as a value when text
surrounds its `{{ … }}` (`"T-{{ n }}"`) or it is a `$( … )` expression; a
value that is one whole `{{ … }}` can still render to nothing, so it may keep
the warning. An inline prompt whose authored `prompt` text
names the property as a whole word (`Set the ticket.`) leaves it to the agent
and gets no warning. Type and constraint problems of a written value are
reported as for any document. The event's `detail` (`property`, `problem`,
`certainty`) is what a `blocked` or `failure` handler guarded by
`err.code == 'output/required-property'` reads, and DMLS completes and checks
those fields there. `md schema validate` reports the same warnings for the
same document; see
[Validating a Claudine prompt](./schema-validation.md#validating-a-claudine-prompt).

Standalone schema documents **own their problems**: when a `kind: schema` file is open in the editor, its `invalid_suggestion` warnings and `document_malformed` errors are published on that file, never duplicated onto the Markdown documents consuming it.

#### Definitions with two locations

Some definition errors involve two declarations: a second `narrows` clause
on one `function`, a constraint written twice (`returns(...)` twice, two
`suggest(...)` constraints), or overloads that disagree on their `narrows`
fact. The diagnostic is ranged on the declaration that is rejected and lists
the other one as `relatedInformation`:

| Error | Ranged on | Related location |
|---|---|---|
| two `narrows` clauses | the second `narrows` keyword | the whole first clause |
| a repeated constraint | the second keyword | the first keyword |
| overloads with different facts | the later overload's clause | the earlier overload's clause |
| one overload declares a fact, another does not | the declaring clause | the whole overload that declares none |

```yaml
kind: schema
types:
    pred: 'function(parameters(x: unknown | null); returns(boolean); narrows(x: string; true-iff); narrows(x; false-implies))'
```

Here the diagnostic covers the second `narrows`, and its related location is
`narrows(x: string; true-iff)`.

Both ranges are exact through a quoted scalar, a `|-` block scalar, and one
option of a YAML list union (where the related location is in the other
option). When the definition is in another file, reached through
`$schema: ./types.yaml` or an import such as `pred@./types.yaml`, the
diagnostic stays on this document's reference and both locations are
related information in that file: the rejected token first, labelled
"schema definition is authored in this file", then the declaration it
conflicts with.

#### Named-type references

Named-type failures are defects of the schema, not of a document value, so
DMLS publishes them as `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown` wherever the
reference is written: in a Markdown document's inline `$schema` or in a
standalone schema file. Five library errors are projected this way:

| Library error | Example | Primary range | Related locations |
|---|---|---|---|
| `UnknownNamedType` | `title: nope` | the reference name | the reference and the schema searched, when they are in another file |
| `ConstraintConflict` | `title: label(max(2))` over `label: string(min(5))`; `c: slug(allow-periods)` over `slug: alphanumeric(allow-dashes)` | the consuming reference name | each conflicting declaration, in its own file (for options, the definition's option group and the use site) |
| `NonDescendingCycle` | `a: b`, `b: a`; `a: [a, string]` | the first reference of the cycle this document wrote, else this document's reference into the file that did | every other reference of the cycle, in this buffer or its own file |
| `ImportCycle` | a non-recursive reference chain deeper than 32 | the whole `$schema` declaration | none |
| `UnionReference` | `p: choice(max(10))` over `choice: [string, number]` | the consuming reference name | the reference, when it is in another file, and the union's definition (`` `choice` is defined here``), in this buffer or its own file |

- The primary range is the consuming reference's name, for bare, `@this`, and
  cross-file spellings alike, including a reference written in a YAML block
  scalar (`|`, `>-`). A presentation the schema grammar cannot project, such
  as a tagged value continued across lines, falls back to the property entry.
- A conflict lists every declaration that took part as
  `relatedInformation`, with its value: the inherited
  `` `min(5)` is declared here `` in `types.yaml` beside the use site's
  `` `max(2)` is declared here ``. In a multi-hop chain each related location
  is the declaration that introduced the value. A scheme participant reads
  `` `scheme(https)` is the effective constraint from this declaration ``,
  because earlier merges may have narrowed the inherited list, and a type
  declared as bare `alphanumeric` relates its definition (see
  [Merging use-site constraints](../../../../simplified-schema/docs/topics/language/objects-and-named-types.md#merging-use-site-constraints)).
- A reference chain deeper than 32 carries no single source location, so it
  is ranged on the whole declaration; its message shows the chain.
- A type cycle that never descends into a child value (`a: b` with `b: a`)
  is ranged on the first of its references this document wrote; each other
  reference of the cycle, in this file or another, is related information.
  The message names every reference. A recursive type that does descend
  (`item: "{ children: item[] }"`) is valid; see
  [Recursive types](#recursive-types).
- A union reference accepts only `[]` with list constraints, `required`,
  `generated`, `eager`, and a description (see
  [Named Union References](../../../../simplified-schema/docs/topics/language/unions.md#named-union-references)). Anything
  else, `[]` over a union with a list arm, and an arm default under `[]` are
  reported as the library's `UnionReference` error; DMLS adds no rules of its
  own. Accepted forms such as `policy[](min(1))@./content-policy.yaml` and
  `choice(required)` produce no schema diagnostic.
- When the error is inside a schema file the document references, the
  diagnostic points at the reference inside that file.
- A standalone schema file resolves its own references, so a missing name
  (`title: nope`) is reported on the file itself. An explicit target there
  that cannot be found or read (`Name@./missing.yaml`) is a
  the typed cause classification diagnostic on the target text.
  This includes definitions in a separate `types` table that the exported
  `$schema` does not use; an unused `types.unused: missing` still reports
  the unknown name at `missing`.
- `suggest(...)` candidates written on a reference are checked against the
  resolved type, as `schema/malformed`. An invalid candidate the
  type inherits is reported in the file that declared it.

In a schema file, an invalid definition is ranged at the token the grammar rejected, such as an unknown constraint name, rather than the whole value. The same holds for the core types: an unknown, repeated, misplaced, or mixed `alphanumeric` option is ranged on the option, and a non-null default on `null` (`null(default(1))`) on its argument. A native YAML null definition (`review: null`, `review: ~`, or `review:` with no value) is the `null` type and produces no diagnostic, while a quoted `""` is still *expected a type name*. A value that breaks a type is an ordinary value diagnostic: under a schema whose `initialize` actions exclude `{ shell: shell(required) }`, a `shell` action there is ranged on that list item, exactly as `md schema validate` reports it. This also holds for the line-wrapped spellings the schema grammar accepts: a plain value continued onto more-indented lines, a quoted value or flow collection continued across lines, and a list whose `-` sits at its parent key's column (see [Source-Aware Presentation Boundary](../../../../simplified-schema/docs/topics/language/types.md#source-aware-presentation-boundary)). Hover and completion work on continuation lines and indentless list items too, and select the same schema node as the conventional spelling.

These editing rules also apply when `$schema` and `types` share a document,
with or without `kind: schema`:

```yaml
$schema:
  title: label
types:
  label: string(required)
```

Unsaved changes to `label` update hover and diagnostics from the current
buffer. If an edit makes either table malformed, DMLS retains the last valid
model while reporting the current error. Completion remains available inside
both tables, including an unfinished union such as `title: [`.

Completion on a continuation line also works while the definition is still being typed and the file does not parse yet, including when the value starts with an anchor or tag:

```yaml
kind: schema
types:
  entry: &e string(min(1);
    ma
```

With the cursor after `ma`, DMLS offers the same constraints it offers once the file loads, and the edit replaces only `ma`; `&e` (or a tag such as `!!str`) stays as written. DMLS decides which line holds the value from its indentation, the dash column for a sequence item, and then reads that value as YAML does. A plain scalar, a single- or double-quoted scalar (also before its closing quote is typed), and a literal (`|`) or folded (`>`) block scalar with any chomping or indentation indicator all continue; an alias ends the value, a comment line ends a plain scalar, and a dedented sibling key is never part of it. A line the value reaches is part of it however it looks: inside a quoted or block scalar, a line such as `next: number,`, `- item`, or `# note` is the scalar's text, not a new key, list item, or comment. The cursor must be inside the value, at its end, or after trailing spaces or tabs on its last line, and before a quoted value's closing quote.

The same reading applies to composition operands. Here the cursor after `...b` on the folded line offers only `base`, even though `next: number,` before it looks like a YAML key, and the cursor after `th` offers `this`:

```yaml
---
$schema:
  base: '{ id: string }'
  event: >-
    { at: string,
      next: number, ...b }
  audit:
    $extends: 'base@
      th'
---
```

Frontmatter that does not parse at all (an open quote, or a block scalar whose only line so far is indentation) is read over the last frontmatter that did, so completion continues while such a value is being typed in an open editor. Recognizing the value runs nothing and loads no import. Ranges are converted to the editor's negotiated position encoding (UTF-8 or UTF-16).

### Completion

Completion is a merged provider chain (substrate → wiki → frontmatter → DSL), so a schema-driven candidate and a Markdown candidate can coexist in one response. Within frontmatter, the effective schema drives:

- **schema keys** — not-yet-present property keys at any nesting depth an inline object declares, with required keys marked
- **enum values** — the declared choices for an `enum(...)` property, and for each item of an array of one (`enum(fit, fill)[]`, or `os[]` where `os` is a named `enum(...)` type): on a `- ` line, and inside a flow list such as `[macOS, ]`. A `suggest(...)` on the array takes precedence. An unclosed `[` leaves the frontmatter unparseable, so nothing is offered until the bracket closes (editors close it as you type)
- **boolish scaffolds** — the accepted spellings for `boolish` properties
- **file paths** — workspace-relative path completion inside `file(...)` values
- **`style.*` keys** — the style descriptor catalog when the cursor is inside the opaque `style` object
- **`suggest(...)` candidates** — advisory value suggestions (including block-sequence items) that aid discovery but never validate
- **literal-discriminated union arms** — when a union's arms are discriminated by a `literal(...)` value, selecting the authored discriminant narrows key completion to that arm's shape
- **a new list item** — on an empty `- ` line of a list of objects, the object's keys; of a union list, every alternative's keys and values
- **items of a union list** — inside one item of a `U[]` list, completion combines every applicable alternative's keys and values, unless a `literal(...)` tag in the item selects exactly one; each item is judged on its own (see [Items of an array of a union](../../../dmls/docs/autocomplete.md#items-of-an-array-of-a-union))
- **named types** — while authoring a schema, local names are offered bare (`person`), including types declared later in the same table. A local name that is also a built-in keyword is offered as `string@this`, and a type from another file with its target (`person@./people.yaml`). Root-union schema files, whole-file reference files, and raw JSON Schema export no names, so they contribute none
- **`ctx.*` variables** — the generated context keys, fully qualified

While *authoring a schema* — inside an inline `$schema` value, a `type-definition`-typed value, or a standalone schema file — the same request flips to grammar completion, driven by the shared descriptor catalogs:

- type keywords from the [`SimplifiedSchema` Types](../../../../simplified-schema/docs/topics/language/schema-types.md) catalog (each offered with its `[]` array form), plus each alias labeled with its canonical type (`any`, an alias of `unknown`)
- `alphanumeric` options inside `alphanumeric(` before the first `;`, leaving out the options already written there; after the `;`, only constraints
- definition scaffolds: `{}`, `[]`, and `Name@./types.yaml`
- constraint keywords from the [`SimplifiedSchema` Constraints](./schema-constraints.md) catalog, **filtered by the subject type's accepted-constraint list** — `min(` is not offered under a `boolean`, and the postfix `[](...)` list offers only the array-level constraint surface
- keys of a schema object's `$constraints:` mapping, leaving out the keys already written there: a declaration's root (or a root-union arm) is offered `min-keys`, `max-keys`, `uncounted-keys`, `closed`, `not-empty`, and `error-record`, and a property's object is also offered `required` and `generated`. A flag is inserted with its only value (`closed: true`); a counted key leaves its value to you (`min-keys: `). A table of named declarations (a standalone `types:` table, or a frontmatter value typed `schema(mapping)`) has no object of its own, so a `$constraints:` written directly in it is offered nothing and is diagnosed as a grammar error

  ```yaml
  $schema:
    title: string
    $constraints:
      min-keys: 1
      # completion here offers max-keys, uncounted-keys, closed, not-empty
  ```
- `$schema` file references (`./schema.yaml` scaffolds plus workspace paths)

A deliberate gap: a constraint's *arguments* (a regex body, a glob, an enum member) are author-supplied values — the catalog has nothing truthful to offer there, so completion is silent rather than guessing.

Grammar completion reads each part of a definition the way the parser does. Text after `->` is a human description, so completion is silent while the cursor is inside it. Inside an inline object that description ends at the property's `,`, and completion resumes for the next property: in `{ a: string -> (it's fine), b: str`, the cursor after `str` is offered `string`. A `Name@reference` filename is one token up to its `,`, `}`, or `->`, so `Name@./a(b.yaml` is a file reference rather than a constraint list, and `[Name@./a(b.yaml, s` offers type keywords for the second alternative.

All items are **eager and self-contained**: every item carries an explicit `textEdit` replacing the exact token under the cursor, with plain insert text (no snippets) and no `completionItem/resolve` round-trip. This is deliberately Zed-safe. Trigger characters are `/` (paths), `#` (anchors), `(` (directive options and function arguments), and `.` (`ctx.` members inside an open `{{ }}`).

### Hover

Hovering a named-type reference (`person`, `person@this`, or `person@./people.yaml`) shows the definition it selects, with local references inside it spelled bare. When the referenced file is not valid YAML or its envelope is malformed, the hover shows that file's error instead, so a broken import never reads as a file that defines nothing.

Hovering a schema-declared frontmatter property renders its full declaration — type (including `Name@reference` for imports and `[]` array suffixes, and for a type stored once, recursive or [shared](../../../../simplified-schema/docs/topics/language/objects-and-named-types.md#shared-named-types), its name followed by its definition; see [Recursive types](#recursive-types)), a `literal(...)` pinned value, `Required`, eager timing, enum values, default, and the `->` prose description. The formatting rule is bounded by what LSP hover Markdown can express (color is a theme decision, never ours): **inline-code box = the subject, bold = its type, italic = its enum/default values, plain prose = the description**.

Hover also understands schema *authoring*:

- hovering a property definition inside a `$schema` value or a standalone schema file renders a `type-definition` block — what the definition declares, whether it is required, its eager timing, and each built-in type's catalog description (`any` shows as `unknown` with its alias); an `alphanumeric` definition adds its canonical options and the characters it allows overall and first
- hovering an `expression`-typed value gets the shared expression hover (parsed form plus the `ctx.*`/function catalog)
- hovering a declared-but-unset key inside a body `{{ … }}` interpolation falls back to the schema property's description — a set frontmatter value always wins

A property typed by a postfixed union reference (`U[]`, `U(required)`) has no single type, so its hover lists every alternative with its own description. Hovering one item of a `U[]` list names an alternative only when exactly one alternative accepts the item; a missing, invalid, or multiply-matching item shows every alternative instead. Acceptance is decided by the Darkmatter library, never by a closest-match guess (see [Union-typed properties and list items](../../../dmls/docs/hover.md#union-typed-properties-and-list-items)).

### Recursive types

A named type may refer to itself, directly or through other named types in
the same file or another file, as long as every cycle passes through a child
value (an object property, a dictionary value, a list item, or a tuple slot).
DMLS edits such a document at any depth:

```yaml
---
$schema:
  item: "{ children: item[](required), value: string(required) -> The node text }"
  tree: item(required)
tree:
  value: a
  children:
    - value: b              # level 1
      children:
        - value: c          # level 2
          children:
            -               # level 3: offers `children` and `value`
---
```

- **Completion and hover descend lazily.** The schema keeps one copy of
  `item`; each use is a reference to it. A request follows the cursor's path
  and opens one definition per step on the way (`tree` → `item`, `children`
  → `item`, …), plus the shape it offers or describes at the cursor. A type
  the path never reaches is never opened, however many other recursive types
  the schema declares, so the work grows with the cursor's depth, not with
  the size of the type.
- **Incomplete items still complete.** An empty `- ` item, an item that is
  still `null`, and an object with no keys yet (`tree:` followed by an
  indented blank line) offer the definition's keys, with required keys
  marked, at every level.
- **Hover shows the whole type once.** Hovering a property typed by a
  recursive type names the type and then its definition, in which every
  recursive use is written by name instead of being expanded again:

  ```text
  tree
  Type: item(required)
  `item` is defined as: `{children: item[](required),value: string(required) -> The node text}`
  ```

  A leaf below the recursion (`value` at level 3) hovers exactly as it does
  at the top: its type, presence, and description. A
  [shared](../../../../simplified-schema/docs/topics/language/objects-and-named-types.md#shared-named-types) acyclic type that two or more
  places in the schema write hovers in the same named form. A structured
  type written at one place is stored once too, but hovers as an inline type
  would (`Type: object`), exactly as before such types were stored. A stored
  union, recursive or shared, instead lists its alternatives exactly as the
  inlined union does (see
  [Union-typed properties and list items](../../../dmls/docs/hover.md#union-typed-properties-and-list-items)).
- **Navigation crosses files.** Go-to-definition on a reference in a cycle
  that spans two files (`next: link[]@./links.yaml` in `nodes.yaml`, and
  `target: node@./nodes.yaml` back in `links.yaml`) lands on the defining
  key in the other file, in either direction.
- **Deep errors keep their position.** A value that breaks the type six or
  more levels down is reported at that value's line and column, with its JSON
  path (for example `/tree/children/0/…/value`), as `md schema validate`
  reports it.
- **Cycles that never descend are schema errors.** `a: b` with `b: a`, or a
  self-union such as `a: [a, string]`, is published as
  `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown` on one reference of the cycle, with
  every other reference, in this document or another file, as related
  information (see [Named-type references](#named-type-references)). The
  failed schema depends on every file of the cycle, so fixing any of them
  clears the error at the next edit of the document.

```mermaid
flowchart LR
    cursor["cursor at tree.children[0].children[0]"] --> tree["tree: item"]
    tree -->|open item| l1["children: item[]"]
    l1 -->|open item| l2["children: item[]"]
    l2 -->|open item| keys["offer value, children"]
    meta["types the path never reaches"] -.->|never opened| keys
```

A recursive type declared by a configured extension baseline, a matched
trigger payload, or the document's own `$schema` is descended the same way,
and so is a shared type: diagnostics, completion, hover, and go-to-definition
work at each of its uses, opening only the definitions on the cursor's path.

### Navigation

- **go-to-definition** on a `$schema` file reference or a `file(...)` value jumps to the target file; both also render as clickable **document links**. A `$schema` string (the value, or each string item of a root union) targets the file validation selects; when none exists it targets the path the file would be created at (the first schema root for a bare name, else beside the document); requesting the link creates no file or folder
- **go-to-definition** on a named-type reference (bare, `@this`, or cross-file) lands on the defining key in the file that defines it, including a reference that closes a cycle back into another file
- an interpolation variable in the body jumps to the frontmatter key that defines it, and a key the effective schema declares counts as a known identifier even when the document has not set it
- **references** answers "who transcludes this file" across the workspace graph

Document highlights currently cover headings and wiki links; schema keys are not yet highlightable (see [below](#not-implemented-yet)).

### Structure

- **folding** covers the frontmatter block and its nested mappings, alongside headings, code fences, and directive blocks
- **document symbols** can surface top-level frontmatter keys in the outline — gated on the `[symbols] frontmatter = true` configuration, off by default so the outline stays prose-first

### Quick Fixes and Formatting

One schema-specific code action ships today: **add a missing required key**, offered directly on a `parameters/missing` diagnostic (and therefore only in strict mode). Other code actions — create the missing file, migrate a deprecated `style:` key, close an unclosed `::block`, wrap a malformed interpolation in a literal — are schema-adjacent rather than schema-driven. Whole-document **formatting** is byte-equivalent to the `md clean` cleanup sequence; it is a document-level operation, not a schema one.

### Content policies

Because the built-in baseline types `content_policy`, every document gets
help with its [content policy](../../../../content-policy/docs/topics/policy-lifecycle.md#get-help-in-the-editor)
without a `$schema`:

- **completion** inside a compact entry (`- Ever…`), after `rule:` and
  `action:` in a `{rule, action}` entry, and for that entry's keys;
- **hover** on a compact or long-form rule shows the description of the rule
  form it matches, such as *Interval from a property* for
  `ValidFor(3mo, @last_updated)`;
- **diagnostics** on the item, field, or value at fault: an unknown action is
  ranged on the action's value, a missing `rule` on the entry's mapping, and a
  single string where a list belongs on the whole value.

```yaml
---
content_policy:
  - ValidFor(3mo)
  - rule: ValidUntil(2027-01-01)
    action: delete        # flagged: not refresh, archive, or remove
---
```

Checks are passive like every other schema check: DMLS never reads the file a
`FileChanged` rule watches, so a rule naming a missing file is not flagged.

### Imported files stay live

Every file a schema imports a named type from is a dependency of the
assembled schema. Editing that file refreshes completion, hover,
go-to-definition, and diagnostics in the documents that use it, without
reopening them, and clears an error that the edit fixed. A local reference
reads no other file and adds no dependency.

### Known limitations

- In a schema whose `$schema` is a root union, completion offers the local
  names of every inline arm, although each arm resolves bare names and `@this`
  only against its own top-level entries. A name offered from another arm is
  then reported as unknown.
- `alphanumeric` options are not completed inside a reference to a named
  `alphanumeric` type (`slug(`): a use site may only repeat its definition's
  options, so offering them would mostly lead to a conflict.
- When a named type and its use site both declare `suggest(...)`, the "at
  most one `suggest`" error is ranged on the whole `$schema`, because the
  inherited candidate's span belongs to another file.
- A frontmatter value holding a `{{ … }}` template is not diagnosed, because
  its value is known only after interpolation. `md compose` checks it then;
  DMLS reports nothing for it, including an invalid `content_policy` entry such
  as `FileChanged({{HOME}}/x, @fp)`.

## Not Implemented (yet)

The honest list. None of these are advertised to the editor, so no client will ever ask for them and receive a lie:

| Surface                                                    | Status                                                                                                                                                                                                        |
|------------------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| **Inlay hints** (`textDocument/inlayHint`)                 | not implemented — the `[hints]` config section is *parsed* today so configs stay valid, but no provider answers it yet                                                                                        |
| **Code lenses** (`textDocument/codeLens`)                  | not implemented — no compose-preview or reference-count lenses                                                                                                                                                |
| **Signature help** (`textDocument/signatureHelp`)          | not implemented — function signatures surface through completion `detail` and hover instead                                                                                                                   |
| **Semantic tokens for frontmatter and schemas**            | the frozen V1 legend covers body constructs only (interpolations, directives, wiki links); expression tokens are reserved in the legend for a future phase, and no frontmatter/schema token family exists yet |
| **Rename of schema keys**                                  | rename today covers headings and files only; renaming a frontmatter key (and its `{{ … }}` usages) is not offered                                                                                             |
| **References / highlights on schema keys**                 | references answer transclusion questions; there is no "every usage of this frontmatter key" query yet                                                                                                         |
| **Pull diagnostics** (`textDocument/diagnostic`)           | push-only; editors that prefer pull get the same diagnostics via `publishDiagnostics`                                                                                                                         |
| **Commands** (`workspace/executeCommand`)                  | no server commands (compose preview, cache invalidation, …) yet                                                                                                                                               |
| **Selection ranges / linked editing / on-type formatting** | client capability gates are tracked in the server's client profile, but no handlers are routed                                                                                                                |
| **Constraint-argument completion**                         | deliberately absent (see [Completion](#completion))                                                                                                                                                           |
| **Remote URI `$schema` references**                        | the grammar reserves them, but remote resolution is not implemented anywhere in Darkmatter yet                                                                                                                |
| **`SCHEMAS_DIR` changes while running**                    | read once from the environment the server started with; restart the server to pick up a change                                                                                                                |

## Coverage Matrix

The scorecard: one dimension is the LSP capability, the other is the Darkmatter schema/DSL surface it is applied to. Legend: ✅ shipped · 🟨 partial (see notes) · ❌ not yet · — does not apply.

| Schema surface                                | Diagnostics | Completion | Hover | Def. / Links | Fold. / Symbols | Sem. Tokens | Rename | Code Actions |
|-----------------------------------------------|:-----------:|:----------:|:-----:|:------------:|:---------------:|:-----------:|:------:|:------------:|
| Frontmatter keys (schema-declared)            | ✅          | ✅ ¹       | ✅    | —            | 🟨 ²            | ❌          | ❌     | ✅ ³         |
| Frontmatter values (type / constraint)        | ✅          | ✅         | ✅    | —            | —               | ❌          | ❌     | —            |
| `enum(...)` and `suggest(...)` values         | ✅ ⁴        | ✅ ⁵       | ✅    | —            | —               | ❌          | ❌     | —            |
| Unions, including items of a `U[]` list       | ✅          | ✅ ⁶       | ✅ ¹⁷ | —            | —               | ❌          | ❌     | —            |
| Named types (`Name`, `Name@file`)             | ✅ ⁷        | ✅ ⁸       | ✅    | ✅ ⁹         | —               | ❌          | ❌     | —            |
| Pattern dictionary keys (`<string>`, …)       | ✅          | ❌ ¹⁰      | 🟨 ¹¹ | —            | —               | ❌          | ❌     | —            |
| `file(...)` references                        | ✅          | ✅         | —     | ✅           | —               | ❌          | ❌     | —            |
| `$schema` inline authoring                    | ✅          | ✅ ¹²      | ✅    | —            | —               | ❌          | ❌     | —            |
| `$schema` file reference                      | ✅          | 🟨 ¹³      | —     | ✅           | —               | ❌          | ❌     | —            |
| Standalone schema documents (`kind: schema`)  | ✅ ¹⁴       | ✅         | ✅    | —            | —               | ❌          | ❌     | —            |
| `expression`-typed values                     | ✅          | ✅         | ✅    | —            | —               | ❌ ¹⁵       | ❌     | —            |
| `style.*` keys                                | ✅          | ✅         | ✅    | —            | —               | ❌          | ❌     | ✅           |
| Trigger envelopes (`kind: schema-trigger`)    | ✅ ¹⁶       | ✅ ¹⁸      | ✅ ¹⁸ | —            | —               | ❌          | ❌     | —            |
| Whole YAML documents (`kind` / root `$schema`) | ✅ ¹⁸      | ✅ ¹⁸      | ✅ ¹⁸ | ✅ ¹⁹        | —               | —           | ❌     | ✅ ³         |
| `ctx.*` generated keys                        | —           | ✅         | ✅    | —            | —               | ❌ ¹⁵       | ❌     | —            |

1. Required keys marked; nested keys offered per the enclosing inline-object shape.
2. Nested-mapping folding ships; frontmatter document symbols are config-gated (`[symbols] frontmatter = true`).
3. Add-missing-key, on the `missing_required` diagnostic (strict mode only in frontmatter; always in a YAML document).
4. Constraint violations for enums; `invalid_suggestion` linting for advisory candidates.
5. Enum choices rigid; `suggest(...)` candidates advisory — they never validate.
6. Alternatives combine; an authored `literal(...)` discriminant that selects one union arm narrows key completion to it, per item in a `U[]` list.
7. Unknown names, constraint conflicts, cycles that never descend into a child value, unsupported union postfixes, and composition operands that cannot be composed are `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown` at the reference (the whole operand for composition), with related locations for conflicting declarations, the cycle's other references, and the union's definition. A recursive type that descends is supported at any depth (see [Recursive types](#recursive-types)).
8. Local names offered bare (never a pattern key or `$constraints`; a type named `$extends` only from a `types` table); `name@this` only for a built-in collision; imported names with their target. After `...` and in a `$extends` scalar or sequence item of a schema object (not one written directly in a `types` table or a `schema(mapping)` value, where `$extends` names a type and its value is offered type definitions), including an item of a `$extends: [a,` list continued onto a later line, and a `$extends` scalar, a block-sequence item, or a spread continued across lines in any scalar presentation (plain, quoted with or without its closing quote, literal, or folded), only named object types are offered: known non-objects, alias cycles, and the receiving type are omitted, and a target DMLS cannot read passively is kept. Editing an imported file, including in an unsaved buffer, refreshes the importer's diagnostics and completions.
9. Go-to-definition on every reference spelling; whole-file `$schema` references also render as links.
10. Pattern keys validate but are not offered as completions — an inline object's keys are the author's own.
11. Authored pattern-key definitions hover in schema documents; consumers hover the value definition only where the shape resolves it.
12. Type keywords, array forms, scaffolds, and subject-filtered constraint keywords; constraint *arguments* are deliberately not completed.
13. Path completions and scaffolds for the reference itself.
14. The schema file owns its problems (`invalid_suggestion`, `document_malformed`); they never duplicate onto consumers.
15. Reserved in the semantic-token legend for a future expression phase; not emitted in V1.
16. The matched payload merges into the effective schema and drives diagnostics, completion, and hover on consuming documents (see [How DMLS Assembles the Effective Schema](#how-dmls-assembles-the-effective-schema)). A malformed envelope is diagnosed on the envelope file.
17. A union property lists its alternatives; a list item names its alternative only when exactly one accepts it.
18. From the schema the file selects; see [YAML Documents](#yaml-documents).
19. The root `$schema` reference only, on the fallback route.

The short version: **the read/analyze half of the LSP surface (diagnostics, completion, hover, navigation, structure) is broadly shipped for schemas, while the styling-and-refactor half (semantic tokens, rename, references-on-keys, lenses, hints) is still ahead of us.**

## Editor Support

All four primary editors get the complete schema feature set described above; the differences between them are in how a few capabilities are *delivered*, driven by what each client advertises. Position-encoding negotiation (UTF-8/UTF-16), per-client gates for folding, semantic tokens, and file operations, and hover Markdown fidelity are all handled by a capability profile computed once at `initialize`. The per-editor matrix and setup guides live in the DMLS docs: [`dmls/docs/features.md`](../../../dmls/docs/features.md).

## Extensibility Through Configuration

DMLS reads its settings from a **`.dmls.toml`** file in the workspace folder, layered under the editor's settings and over built-in defaults. Every key, the precedence and merge rules, and hot reload are described in [DMLS Configuration](../../lsp/configuration.md). The schema-relevant section is `[schema]`:

```toml
[schema]
# Strict mode: unknown frontmatter keys become errors and missing
# required keys are diagnosed at edit time.
strict = false

# Baseline schema extensions. Pure data: a document schema file plus
# activation globs. Trigger schemas (Claudine's included) need no entry:
# DMLS discovers them in the schema roots.
[schema.extensions.team]
path = "schemas/team-prompt.yaml"
globs = ["prompts/**"]
```

The `[schema.extensions.*]` table is the workhorse. Each entry is a **pure-data baseline extension**: point `path` at a SimplifiedSchema YAML file (relative paths resolve against the first workspace folder) and list `globs` that select the documents it applies to, matched against the document's path relative to its workspace folder. The path is loaded as a `$schema` reference is, so it names a document schema, never a trigger envelope. The extension's shape merges over the base baseline with compose precedence, and its keys participate in completion and hover exactly like built-in ones — even for documents that declare no `$schema` of their own. Editing an extension's file (or any type it imports) content-hash-invalidates every bundle that matched it, so the change is visible on the next keystroke.

Extensions and trigger schemas are the two data-only ways a tool built on Darkmatter teaches DMLS its document vocabulary without the server ever learning a tool-specific code path. An extension is selected by path globs and a trigger by the frontmatter it matches; both feed diagnostics, completion, and hover. These settings configure only the editor: `md` and other hosts never read `.dmls.toml`.

## Extensibility Programmatically

DMLS deliberately ships **no plugin API** in v1: no dynamic provider registration, no custom completion sources, no server-side hooks. That is a design decision, not an omission — the editor surface stays a *projection* of the library, and the extension seam lives one layer down where it benefits every consumer at once.

The programmatic seam is the **`darkmatter` library itself** (`darkmatter::markdown::schemas`). These public types provide the schema semantics that DMLS projects into LSP, so a host application can share parsing, selection, validation, and catalog behavior with the editor:

- **`DarkmatterSchemas`** is the schema engine builder. Stack your own baselines the same way DMLS does:
    - `with_baseline(...)` / `with_baseline_from_file(...)` / `with_baseline_json_schema(...)` — add SimplifiedSchema or raw JSON Schema baselines
    - `with_trigger_discovery(...)` / `with_trigger_registry(...)` — activate trigger matching
    - `with_embedded_trigger_bundle(...)` — add a host's compiled-in triggers as the last-resort location after the schema roots
    - `effective_for(&markdown)` — resolve the layered effective schema for a document, exactly the call DMLS's overlay makes
    - `validate(...)`, `validate_for_phase(...)`, `detect(...)` — validation and schema detection/inference

- **`EffectiveSchema`** carries the assembled result: `validate_with_positions(...)` for source-spanned problems, `dependencies()` for the files the schema depends on (what DMLS content-hash watches), and `advisories()` for non-fatal findings.
- **`resolve::expand_named_types`** expands the named-type references of a schema held in memory, using that schema (not the file on disk) as `this`, so an unsaved buffer resolves. **`resolve::named_type_reference_path`** returns the file an explicit `Name@target` selects, using the resolver's own lookup. DMLS uses both for standalone schema files.
- **`parse_standalone_schema_document`** is the passive classifier for standalone schema files a document loads (a `$schema` target, a `Name@file` import). An open YAML buffer claiming `kind: schema` or `kind: yaml-schema` is read with **`parse_selected_standalone_schema_document`** instead, from the copy its selected definition accepted, so that definition alone decides the file's shape.
- **The shared catalogs** — `schema_type_descriptors()`, `schema_constraint_descriptors()`, `block_constraint_descriptors()` (the `$constraints:` keys), `suggestions_for_path()`, `select_literal_discriminant_arm()`, and the tolerant cursor parsers `locate_schema_declaration_cursor(...)` / `locate_type_definition_cursor(...)` with their decoded-scalar forms `locate_schema_declaration_cursor_in_scalar(...)` / `locate_type_definition_cursor_in_scalar(...)` / `locate_composition_operand_cursor_in_scalar(...)` (over `decode_scalar_node_prefix(...)` or `decode_plain_scalar_node(...)`), and the located-failure parsers described in [Source-Aware Parsing and Located Failures](../../../../simplified-schema/docs/topics/diagnostics.md#source-aware-parsing-and-located-failures) — are public. DMLS uses these authorities when constructing completion and hover responses, which keeps their schema vocabulary aligned with library validation. A documentation generator, linter, or custom editor can build on the same primitives, while still owning its presentation and request-specific behavior.

The pattern in practice: a host application (Claudine is the worked example) authors its vocabulary as schema *data* — trigger schemas plus the libraries they import — embeds the files in its binary as an `EmbeddedSchemaBundle` for its own runtime (`DarkmatterSchemas::with_embedded_trigger_bundle`, consulted only for trigger names no schema root holds), and ships the same files on disk where the editor discovers them in the schema roots. One schema artifact, zero server code, the same validation rules everywhere; see [Embedded trigger bundles](./definition.md#embedded-trigger-bundles).

## See Also

- [Authoring Schemas](./authoring-schemas.md) — the SimplifiedSchema grammar, layering rules, and trigger design
- [SimplifiedSchema Types](../../../../simplified-schema/docs/topics/language/schema-types.md) and [Constraints](./schema-constraints.md) — the catalogs behind completion and hover
- [Schema Validation](./schema-validation.md) and [Schema Discovery](./schema-discovery.md) — the CLI/library side of the same authority
- [Schema Triggers](./schema-targeting.md) — the trigger matching model and its implementation status
- [`dmls/docs/features.md`](../../../dmls/docs/features.md), [`autocomplete.md`](../../../dmls/docs/autocomplete.md), [`hover.md`](../../../dmls/docs/hover.md), [`diagnostics.md`](../../../dmls/docs/diagnostics.md) — the DMLS crate's own capability documentation and per-editor setup guides
