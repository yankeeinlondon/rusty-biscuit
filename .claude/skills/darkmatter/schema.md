# Darkmatter Schemas

Use this reference for SimplifiedSchema parsing, validation, triggers, imports,
and DMLS schema behavior.

## Where the code lives

The SimplifiedSchema language was extracted into the `simplified-schema` crate
(`simplified-schema/lib/src/`, imported as `simplified_schema`); Darkmatter
depends on it and keeps only its policy. For the language itself (grammar,
named types, conversion, `SimplifiedSchema`/`Prepared` validation, layering,
features, boundary guards) load the **`simplified-schema`** skill
([SKILL.md](../simplified-schema/SKILL.md)); its user docs are
`simplified-schema/docs/topics/` and the language reference
`simplified-schema/docs/topics/language/`.
`darkmatter/docs/topics/schemas/definition.md` now covers only Darkmatter
integration (baseline, `md schema`, compose, library API).

Path shorthand in this file:

- **Darkmatter** (`darkmatter/lib/src/markdown/schemas/`): `schemas/…`,
  `catalog.rs`, `schemas/embedded.rs` (`SHIPPED`, `SHIPPED_SOURCES`),
  `schemas/triggers.rs` (the `scan`/`scan_with_embedded`/`scan_with_source`/
  `prepare_trigger_bundle` wrappers that add `SHIPPED_SOURCES`),
  `schemas/yaml_documents/mod.rs` (the YAML adapter: `YamlContract`,
  `YamlValidation`, `Route`, `kind_host`, `shipped_kind_registry`),
  `rewrite.rs`, `bound_operands.rs`, `schemas/positions.rs`
  (`ProblemPositions`), and `mod.rs` (`DarkmatterSchemas`, `EffectiveSchema`,
  `ValidationOptions`, `PendingPolicy`, `merged_trigger_schema`,
  `phase_json_schema`, `validate_timed`).
- **Library** (`simplified-schema/lib/src/`): `simplified/…` (`convert.rs`,
  `subtype.rs`, `source.rs`, `cursor.rs`, `serialize.rs`, `yaml_scalar.rs`,
  `signature.rs`, `narrowing.rs`, `standalone.rs`, `grammar.rs`), `resolve.rs`
  and `resolve/…`, `scope.rs`, `validate.rs`, `prepared.rs`, `coerce.rs`,
  `coercion/`, `phase.rs`, `file_match.rs`, `json_shape.rs`, `completion.rs`
  (the passive helpers; Darkmatter's `schemas/completion.rs` re-exports them
  and adds `for_list_item`/`for_property_value`/`for_path` over an
  `EffectiveSchema`; `for_root_property(root, definitions, name)` is
  `for_property` over any `DefinitionLookup`, which Claudine uses to complete
  a pending template's slot-free properties without resolving it), `positions.rs` (`PositionMap`, `build_position_map`),
  `timings.rs`, `errors.rs`
  (`SchemaError`), `pending.rs` (re-exported as
  `darkmatter::markdown::literal_token`); and the schema-kind infrastructure:
  `triggers/…` (`grammar.rs`, `envelope.rs`, `lint.rs`, `matcher.rs`,
  `discovery.rs`, `assemble.rs`, `prepared.rs`, `finding.rs`), `roots.rs`,
  `embedded.rs` (`EmbeddedSchemaBundle`, `ShippedSources`), and
  `yaml_documents/…` (`load.rs`, `marks.rs`, `registry.rs`, `select.rs`,
  `semantic.rs`). Edits to triggers, roots, the kind registry, selection, or
  kind checks belong to the `simplified-schema` skill; their tests still
  live in `darkmatter/lib/tests/l1/`.
- The parsed `$schema` AST enum is `simplified_schema::SchemaRoot`; the
  standalone facade object is `simplified_schema::SimplifiedSchema`.
  `darkmatter::markdown::schemas::resolve` wraps the library resolver to pass
  Darkmatter's shipped sources (`embedded::SHIPPED_SOURCES`).
- Mirrors of the lowering (Darkmatter's `call_binding/translate.rs`, the
  library's trigger `matcher.rs`) must reuse the library's `simplified::declaration_options_payload`
  and `format::{judge_schema, judge_type_definition}` for the `schema` /
  `type-definition` declaration options (`not-empty` there lowers to
  `pattern: "\S"`, `minProperties: 1`, and `minItems: 1`; only
  `minProperties` under `mapping`). `non-null` is removed: the grammar and
  `$constraints` refuse it with `grammar::NON_NULL_REMOVED`, and DMLS never
  offers it. `about.rs` catalogs constraints
  per type (`SCHEMA_CONSTRAINT_DESCRIPTORS`, parity-tested against the grammar)
  and `$constraints` keys per placement (`BLOCK_CONSTRAINT_DESCRIPTORS`, which
  feeds DMLS key completion); a new constraint or `$constraints` key updates both.

## Contents

- [Document kinds](#document-kinds)
- [Composition and validation](#composition-and-validation)
- [Runtime baseline](#runtime-baseline)
- [Imports and dictionaries](#imports-and-dictionaries)
- [Named union references](#named-union-references)
- [Conversion engine](#conversion-engine)
- [Tuples, functions, `|`, and categories](#tuples-functions--and-categories)
- [Special types](#special-types)
- [Core types](#core-types-unknown-null-alphanumeric-shell)
- [Suggestions and DMLS](#suggestions-and-dmls)
- [Testing](#testing)

## Document kinds

Darkmatter recognizes two standalone SimplifiedSchema shapes:

```yaml
$schema:
  title: string(required)
```

```yaml
kind: schema
types:
  Person:
    name: string(required)
```

`parse_standalone_schema_document` is the passive authority. A pure schema has
`$schema` and an optional sibling `types` mapping. A kinded schema declares
`kind: schema` and a `types` mapping, with an optional `$schema` export. A
`kind: yaml-schema` defines a YAML document kind (required `$schema`, same
metadata and `types`) and is reached only through `kind`: as a `$schema`
target or `Name@file` source it is `NotASchemaDocument { SelectedByKind }`
(DMLS reads imported files through `resolve::parse_referenced_schema_document`
and does not count a `yaml-schema` as a named root schema). Every envelope is
admitted against the library's compiled `simplified-schema/schemas/schema.yaml`
/ `yaml-schema.yaml` (see the `simplified-schema` skill), so structural
messages read "the `kind: schema` envelope does not satisfy its definition
`simplified-schema/schemas/schema.yaml`: `/types`: …"; assert on that
pointer, not on the old hand-written wording. The library's
`simplified-schema/schemas/schema-trigger.yaml` is a `yaml-schema` too (corpus class
`YamlSchemaDefinition`), a kind definition that admits no envelope. `admits_top_level_key` decides only whether an
untagged mapping is the informal envelope; the recognizer and DMLS's lexical
`standalone_envelope_claim` read it. When both tables are present, `$schema` defines document properties and `types`
supplies local names and named imports; local definitions and cross-file imports
can be mixed. Without a separate export, the mapping payload serves both roles.
`StandaloneSchemaDocument.local_types` and its separate source map preserve
that namespace; `resolution_source_map()` distinguishes `$schema` and `types`
paths. Editors pass their current table to `expand_named_types_with_locals`
instead of rereading the file for local references.
The malformed-buffer lexical claim also admits `$schema` beside `types`;
completion recognizes both tables independently of the tagged/untagged
envelope. Cover valid → malformed → repaired buffers and unsaved local-type
edits through the LSP handlers, not just successful standalone parsing.
Standalone editor checks use `check_standalone_named_types` to check the
export and every helper, including unused definitions, with each table's
own source paths. Runtime expansion keeps helpers out of document properties.
A `$schema` target must export `$schema`: referenced YAML
without one is `NotASchemaDocument` (`NoSchemaProperty`, or `TypesOnly` for a
`types`-only library, which still serves `Name@file` imports), and there is no
raw-YAML JSON Schema fallback (raw JSON Schema lives in a `.json` file declaring
Draft 2020-12). The `schema/missing` code remains public
but the loader no longer emits it. Classification is passive: it uses the
already-parsed YAML value and performs no additional I/O. User docs:
`darkmatter/docs/topics/schemas/definition.md#what-a-schema-reference-may-point-at`.

### Whole YAML documents

Library: `simplified_schema::yaml_documents` (`load.rs`, `select.rs`,
`registry.rs`, `semantic.rs`). Darkmatter: the adapter in
`schemas/yaml_documents/mod.rs`.

`DarkmatterSchemas::validate_yaml_document(text, path)` is the one entry point
for a `.yaml`/`.yml` file (`YamlOutcome::{NoSchema, Validated}`; the instance's
context must be the document's). Selection (`select.rs`): non-mapping root →
`NoSchema`; an authored string `kind` claimed in the `KindRegistry` → that
definition only (root `$schema` is ordinary data); else root `$schema` (via
`resolve_schema_with_roots`, stripped from the copy); else `NoSchema`. No
baseline, no trigger layer, `EffectiveSchema::validate_data` (soft, no template
deferral). `load.rs` is the only loader (BOM offset, one document, non-string
keys). `KindRegistry` (`registry.rs`) = the host's shipped definitions
(`KindHost { sources, shipped }`; Darkmatter passes `kind_host()`, whose
definitions are its artifact's `kind_definitions` or, when refused,
`prepare_shipped_definitions(SHIPPED_SOURCES)`; one per
`simplified_schema::envelope::ENVELOPE_DEFINITIONS` entry; guard
`shipped_schema_corpus.rs::every_shipped_yaml_schema_definition_is_in_the_shipped_table`)
+ `kind:
yaml-schema` files in the five roots for `RegistryScope::WithRoots` (an
`Absent` root whose folder does not exist adds the source's
`absent_root_files`, an editor's unsaved definitions there); never
`Result`: `Claim::{Healthy, Duplicate, Reserved}`, `incomplete()`,
`root_failures()` become `SchemaError::KindSelection` only for documents they
can affect. Source-path identity: a root file at a shipped definition's
repo-relative path claiming its kind replaces the built-in (so this checkout's
own definition files never duplicate); the path is compared through
`SourceBuffers::key`, so an editor-only copy matches too. A private `Builder` keeps the context
required (the context-construction guard rejects `Option<&FileResolutionContext>`).
Kind checks (`semantic.rs`, `ValidationProblemCode::KindCheck`,
`parameters/invalid-value`) run for `schema`/`schema-trigger`/`yaml-schema` only
after the definition passes, over the copy it accepted
(`EffectiveSchema::data_copy`). They never re-judge shape: `schema` and
`yaml-schema` parse with `simplified_schema::parse_selected_standalone_schema_document`
(no compiled-envelope admission; metadata from the accepted copy) and
`yaml-schema` prepares with `resolve::prepare_standalone_yaml_schema`;
`schema-trigger` runs `triggers::envelope::check_trigger_semantics` (the
`match` grammar and lint only, no `KNOWN_KEYS`). A checkout copy with its
root closure removed therefore admits an added key
(`kind_semantic_checks.rs::an_opened_*`). Strict loads keep their own
authority: trigger discovery uses `parse_trigger_envelope*`, and imports,
factories, and the registry's `prepare_candidate` admit against the compiled
definitions. `TriggerMatch` carries `span` and a typed `rule`
(`simplified_schema::TriggerMatchRule`, with the operands that decide the
correction; a new `TriggerMatch` site names its rule, and `schema_detail`
sends it as `detail.rule` plus per-rule facts); `span` is filled by
`triggers::envelope::locate_trigger_error` from the message's leading field, and
discovery findings get a `position()` from it. Tests:
`lib/tests/l1/{yaml_kind_registry,yaml_document_loading,yaml_document_selection,kind_semantic_checks}.rs`
(the `Fixture` in `yaml_kind_registry.rs` writes a bare `.git/` instead of
spawning `git`). It is `LoadedYamlDocument::load(text, path)` (the only
load error) plus `validate_loaded_yaml_document(&loaded)` (selection and
schema errors only): call the two steps when the caller must tell a document
load error from a referenced schema's, which is also a `SchemaDocument`.
`validate_loaded_yaml_document` is itself `prepare_yaml_contract(&loaded)`
(selection, resolution, compiled validators: `YamlContract`, `None` for no
schema) then the passive `YamlContract::validate(&loaded)` (passive unless
`checks_read_files()`: the `schema`/`yaml-schema` kind checks resolve the
document's imports). A contract judges any text with the same
`LoadedYamlDocument::declaration_key()` (`kind` + root `$schema`) in the same
context and registry. `md schema validate` calls load + validate (see
[cli.md](cli.md)); DMLS prepares the contract on its registry worker with
`with_kind_registry` and validates data against it on the request thread (see
[dmls.md](dmls.md#whole-yaml-documents)), reading
`YamlValidation::effective()` / `document_json()` for completion and hover. Never add a second YAML route.
A host that must read a YAML file's values before validating (Messenger's
research loader binds `$schema` first) reads `LoadedYamlDocument::json()`
from the same load, never a second parser.

Ownership and lifecycle:

- **Who owns what.** `simplified-schema/schemas/{schema,yaml-schema,schema-trigger}.yaml`,
  the registry, selection, and `semantic.rs` are the library's (see the
  `simplified-schema` skill); only `schema.yaml` and `yaml-schema.yaml`
  admit envelopes. All three ship in `envelope::ENVELOPE_DEFINITIONS`;
  Darkmatter records their prepared form in its own artifact
  (`kind_definitions`) and hands them over through `kind_host()`.
- **Registry lifecycle.** Without `with_kind_registry` every
  `validate_loaded_yaml_document` builds a registry for the instance's
  context (`RegistryScope::for_context`), which scans the schema roots. A
  caller that validates many documents of one folder builds one registry
  and reuses it (the corpus test, DMLS's worker); a registry built for one
  context must not judge another's documents. DMLS rebuilds on a definition
  edit, create, or delete (see [dmls.md](dmls.md#whole-yaml-documents)).
- **Failure policy.** The registry is never a `Result`: a definition that
  cannot be prepared is `incomplete()` (or `root_failures()` for an
  unreadable root), and a kind claimed twice is `Claim::Duplicate`. Each
  becomes `SchemaError::KindSelection` only for a document whose `kind` it
  could affect; every other document still validates. Kind checks run only
  after the definition passes, so a document reports definition problems
  first, then kind checks, never both.
- **Informal schema files.** A root-`$schema` file without `kind` is judged
  as data against its own `$schema` by `md schema validate` and DMLS;
  `$schema: {title: string(required)}` fails "title is required". That is the
  selection rule, not a data defect. As an opened document it is never an
  envelope: its `description`/`categories`/`types` are data, and a sibling
  `types` is no type library (a `$schema` naming an entry is an unknown named
  type, record `error: "schema"`, exit `1`). The informal envelope applies only where a file is loaded
  as a schema (a `$schema` target, a `Name@file` import, a root-file
  classification). DMLS reads an opened `kind: schema`/`yaml-schema` with
  `parse_selected_standalone_schema_document` over
  `EffectiveSchema::data_copy`, like the kind checks.

Schema-trigger documents use `kind: schema-trigger` (the envelope kind the
parser accepts, `triggers/envelope.rs::ENVELOPE_KIND`). Preserve the kinded root
declaration so Darkmatter and Claudine can select the right schema formally.
`kind: trigger-schema` and `any:` were renamed with no alias
(`SchemaError::TriggerRenamed { field, found, replacement }`); the old trigger
flags are now `--disable schema-triggers`, and spelling one is a usage error
raised by `md`'s argv pre-check (`main.rs::reject_removed_flags`, so
completions never offer it). A null or
non-string `kind` is a `TriggerMatch` error, not ordinary data; no `$schema` is
a matcher-only trigger (`resolve_trigger_layers` skips it).

Match grammar (`triggers/grammar.rs`): `TriggerEnvelope::conditions` is a
`MatchConditions` list that ANDs (`MatchConditions::matches`; never `.any()`
over it); a mapping `match:` is one condition. OR is `MatchExpr::Group` from an
explicit `group:`; a list entry that is itself a list is rejected. The vacuity
lint runs once over `MatchConditions::to_expr()`. Every `TriggerMatch` message
starts with its field (`` `match[1].group[0]`: ``). The input matrix is
`lib/tests/l1/trigger_input_matrix.rs`; selection parity for migrated files is
`lib/tests/l1/trigger_selection_parity.rs` and Claudine's
`claudine_trigger_selection_parity.rs`.

## Composition and validation

SimplifiedSchema compiles to Draft 2020-12 JSON Schema. Composition validates
after initial frontmatter interpolation and before shell expansion, then
revalidates values deferred because they contained pending shell syntax.
Only authored syntax is pending. Data is judged immediately, including a data
override, an expression result, and a decoded literal token. The shared
lexical test is `literal_token::holds_pending_syntax`, which never treats a
whole valid token as pending. Validation checks the token-decoded instance. The
`expression` format validator parses a token's decoded text. Being
string-only, it cannot see origin, so decoded data holding `{{` in an
expression-typed field is still accepted lexically. See
[compose.md](compose.md#inserted-text-is-data).

Validation-only APIs are passive and read-only. Composition may coerce declared
scalar types and normalize a successful eager `file(eager)` value to its
repo-relative path. At the same schema seam composition writes each default
`applied_defaults` reports (a missing or `null` value, required or not) and
nothing else: a declared but unwritten property never gains a `null` key, so a
transcluded child's `required` sees only what was written. The undeclared-name
warning asks `EffectiveSchema::declares_top_level_property`, never the data.
Never reintroduce synthetic bindings. A compose run with no effective schema
and all validation-only APIs remain non-mutating. Repeated schema passes are
idempotent, and present values are preserved exactly. Expression typing
(`scope/shape.rs::Shape::from_definition`) drops `null` for a required
property or one with a non-null literal default.

Agent prompts: `DarkmatterSchemas::validate_prompt_summarized(&Markdown,
PromptView)` (`markdown/schemas/prompt_validation.rs`) is the one entry for a
document `registered_prompt_mode` recognizes. `PromptView::Run` is
`validate_passive_prompt`'s launch verdict with the root missing-required
problems of `caller_inputs` moved out of `report` into
`PromptValidation::caller_inputs`, plus `findings`
(`LocatedRequiredProperty`: the byte range of the finding's
`DeclarationSite` in the document's own `$schema` (the key, the root-union
arm's key, or the reference naming the file), `None` for the baseline or a
trigger, and `referenced`, the referenced file's text and declaration range).
A finding's `alternative` and `declaration` come from `Analysis::finding`
over `PhaseLayers::document` and `document_arm_files` (the file each
`$schema` list entry selected). `PromptView::Composed` is
`EffectiveSchema::validate_stored` at `SchemaPhase::Completion`. Both prepare
the effective schema once. The passive analysis treats a key whose authored
value has `pending_reason` (template or `$( … )`) as present at launch, except
a whole-value `{{ … }}` span (`is_whole_value_span`), which can still be
missing. `md schema validate` and DMLS are the callers (see [cli.md](cli.md),
[dmls.md](dmls.md)); the analysis itself is in [lifecycle.md](lifecycle.md).

Defaults: `EffectiveSchema::validate_instance` judges the candidate
`simplified_schema::defaults::prepare_defaults` completes from the schema's
`DefaultPlan` (`default_plan()`, memoized per layered identity; soft paths:
defaults, conversion, defaults again, as `Prepared::validate_soft`;
`converted_candidate`/`complete`), with this schema's validators, nested
templates, and `SHARED_VALIDATOR_CACHE`; never add a second defaulting walk.
An `accepts_as_is` value still goes through `complete` (which keeps the fast
path only when `alternatives_supply_defaults` is false): a union arm that
accepts it as written and another that accepts it completed is
`AmbiguousDefaults`, never an early pass.
`ValidationReport::defaults` lists them; the caller's value is never touched
(`data_copy` converts the default-completed candidate, then withdraws each applied default, so `md set` never writes one). An engine error
becomes one `ConstraintViolation` problem at the property, `schema_path` = the
default's pointer, no line/column (`default_problem`). Composition
(`run_with_registry`) inserts `EffectiveSchema::applied_defaults` (every missing or `null` property with a default, required or not) before
conversion in every pass (skipping composition-pending, `exclude_keys`, and
present paths), then loops verdict → insert while a re-matched trigger reports
more; it returns the inserted paths and the pipeline marks them data in
`FrontmatterProvenance`. Most defaults are already in place by then:
`compose/document_files.rs::DocumentFiles` prepares every default through the
same `applied_defaults` as soon as its container holds final text (before
pass 1, when the key holding it resolves, after shell output) so every reader
sees it, and returns what it wrote (`record_defaults`) for the same data
marking and `filled_defaults`; it binds an eager `file` default too, and leaves
one whose eager leaf selects no file to `run_with_registry` (see
[compose.md](compose.md), "Document values"). Preparation runs on every value, valid or not; never
reintroduce an "accepted as written" shortcut before it.
Provenance of an inserted default: `complete` fills each `AppliedDefault::origin`
through `DefaultSites::origin`: from `default_files` (a `Name@file` import's
declaring file, looked up with `simplified_schema::resolve::default_file_at`
so a list item or pattern key finds it), else `origins` (top-level key). A
top-level key one layer (or root-union arm) declares literally and another's
root pattern also matches takes the layer the default's `pointer` names
(`top_level_declaration`: `properties` or `patternProperties` past at most
one root `anyOf` arm, so the arm the value selects decides); when the pointer
says neither, the literal declaration's file and layer only when the literal
declares a default at that path (`literal_declares_default` over the merged
schema), else the pattern's entries and the highest layer whose root pattern
matches; `validate_instance` calls `defaults::attribute_problems` after
`locate_all`, and composition, whose verdicts see defaults already inserted,
keeps every default it inserted across both passes (`filled_defaults` in the
pipeline, each `FilledDefault` carrying its `AppliedDefault`) and attributes the
final problems with them. `report_diagnostics` projects
`ValidationProblem::default` as `Diagnostic::schema_default`
(`SchemaDefaultOrigin`, in every output schema); DMLS ranges such a problem at
the declaration (`refused_default_range`) and adds `data.schema_default`.

Runtime consumers use `SchemaPhase::Launch` and `SchemaPhase::Completion` on
an already-resolved `EffectiveSchema`. `required` and `eager` are independent
axes, derived recursively:

| Declaration | Launch | Completion |
|---|---|---|
| neither | absence allowed; a present value is type-checked | absence allowed; a present value is type-checked |
| `eager` | absence allowed; a present value is validated eagerly | absence allowed; a present value is type-checked |
| `required` | absence may be deferred; a present value is type-checked | must be present and valid |
| `required; eager` | must be present and valid | must be present and valid |

A phase relaxes only parent `required` membership (`phase::lower` over the
original AST); value fragments keep the declared type, so a written `null` on
`number(required)` fails at launch too, while an omitted one is deferred.
An eager-only (optional) `null` is allowed at both phases. A null-admitting
type accepts a written `null` but keeps its presence: `unknown(required)` may
be omitted at launch and must be written by completion
(`lib/tests/l1/schemas_effective_presence.rs`). Completion observes the final working instance without coercion, while
the existing unphased `validate*` authoring behavior remains unchanged. Raw JSON
Schema retains its authored `required` behavior at both phases, and trigger
match conditions reject `eager` because matching has no runtime phase. The
projection covers every SimplifiedSchema layer (baseline, trigger payloads,
registered root unions, document), so a lower layer's non-eager requirement
is deferred at launch too; `generated` stays exempt at launch even with
`eager` (`lib/tests/l1/prompt_launch_layers.rs`).

Every phase candidate (`phase_projection`) is passive; the agent prompt launch
verdict (`EffectiveSchema::validate_prompt_launch{,_completed}`,
`DarkmatterSchemas::validate_prompt_launch_with_authored`) projects with
`FileChecks::Canonical`, keeping eager file probes. Its identity is the
projected layers' merge digest, which the passive step derives again whenever
it changes the schema, so the two never share a validator for different JSON.
`prompt_launch_instance` removes launch placeholders (document-authored
top-level `null`s, after defaults, for a winning SimplifiedSchema declaration
that every literal-discriminant-applicable arm requires and rejects `null`
for), judged per arm on the unphased validators. Compose applies it only under
`ComposeOptions::prompt_launch_validation` with `schema_phase == Launch`
(`schema_validation.rs::{prompt_launch, document_keys}`: no `value_supplier`,
written in the raw frontmatter, held by no `inherited_frontmatter` /
`external_state`), for the verdict and the coercion candidate; children reset
the flag in `directive_child_request` and `nested.rs::prepare_child`
(`lib/tests/l1/prompt_launch_placeholders.rs`).

Caller records retain an immutable raw value and file-resolution origin per
property. Before frontmatter interpolation pass 1, an exactly selected eager or
non-recursive lazy file arm materializes that value from its caller origin.
Eager local files must exist; lazy local files bind their first ordered
candidate without a probe, lazy HTTP(S) values remain remote, and recursive
lazy values fail because they have no single unprobed identity. This prelude
does not validate or mutate document-authored values. The frontmatter leaf
holds the launch-checkout spelling (`sub/mod.md`, else absolute) that body
text, comparisons, string functions, and shell placeholders read; the selected
file is a bound `FileValue` that file operands read (see compose.md § "File
values: spelling and identity"). The raw record remains unchanged for fresh
preparation against another active schema.

`ValidationProblem` retains the public message plus typed code, JSON-pointer
instance path, optional schema path, offending property, source position, and
file-reference diagnostics. `ValidationOptions` controls pending values and
excluded keys without executing anything.

Problem positions (`schemas/positions.rs`, at most one `PositionMap` per
validation report, shared by every problem and root-union arm):

- Problems are built unlocated and located once the report is settled
  (`ProblemPositions::locate_all` at the end of `validate_instance`; the
  target is derived from the problem's code and offending property).
  `validate_prepared` passes `ProblemPositions::deferred(source)`, so
  `positions_for` runs only for a report that holds a problem: valid,
  baseline-only, no-schema, and failed-preparation validations build none
  (`Work::PositionMapBuild`). Public `&PositionMap` entry points wrap the
  caller's map as `ProblemPositions::Built`. DMLS and Claudine pass the empty
  map and range from their own ASTs, so they never build one.

- `line` counts the complete file (opening `---` is line 1); `column` is a
  1-based UTF-8 byte column; LF and CRLF agree.
- Targets: a value failure → the value's start (a block list item excludes
  `- `); an unknown key (`path` = parent mapping) → the key token; a missing
  property → the lacking mapping's start (its first key; root = first key
  after comments). Block and quoted scalars are one node: anything at or
  below them reports the scalar's start.
- Unauthored paths (assignments) use the nearest authored non-root ancestor;
  a new top-level path has no position. A replaced path keeps its authored
  node.
- The alignment witness: `PositionMap::project` accepts the locator's tree
  only when its mappings match the parsed `MappingOrders`. An alias is an
  authored leaf at its `*name` token: anything at or below it is located
  there, and the indexed mappings it expands to are accounted for by the
  leaf. A literal `<<` is an ordinary key (merge keys are never applied).
  Otherwise (an unproven layout: an anchored key `&k a: 1`, unquoted `{{ }}`)
  it falls back to top-level key line, column 1. The tolerant locator reads
  a flow collection across lines and past its comments.
  Positions never change validity.
- `positions_for(&Markdown)` needs loaded text (parsed from text or a file);
  a constructed `Markdown` is located in its serialized YAML view.
  `PositionMap::new()` (and `EffectiveSchema::validate`) is source-free: no
  positions. `simplified_schema::positions::build_position_map(yaml)` is slice-relative (line 1
  = first YAML line). `PositionMap` is opaque, not an `IndexMap`.
  `PositionMap::deferred(Arc<str>)` holds the exact text and builds that same
  map on the first coordinate query (`locate_all(&mut [])` does not force;
  clones and threads share one build; `Work::SourcePositionMapConstruction`
  counts builds). Envelope admission, whole-YAML loading (`LoadedYaml`, over
  the text after a BOM, `offset` added back), and trigger error spans
  (only when a node must be located; one `TriggerSourcePositions` holder per
  reported file serves both the error span and the finding's line) never
  build a map for a valid source.
- `md schema validate` and `md compose` show the authored line with a caret
  and write no position; the data records keep `line` and `column`; DMLS
  ranges start at the same nodes.
- Every projection keeps the instance path beside the position; a position
  alone does not name the list item or field. `md schema validate` and the
  compose block print the pointer without its leading `/`
  (`content_policy/1/rule`; compose appends a missing property's name to its
  parent's path); DMLS puts it in `data.instance_path`; `md clean` suffixes
  report-only schema messages with `` (at `/pointer`) ``; Claudine keeps it in
  `SchemaValidation`, dropped-optional reasons, and sequence-state violations,
  and treats a field missing inside a value as that value's problem, never as
  a top-level property to collect. Never reduce a problem to its first
  pointer segment for display.

**Stage timings.** `DarkmatterSchemas::validate_timed` returns `validate`'s
result unchanged plus a `ValidationTimings` (library `timings.rs`):
non-overlapping `ValidationStage`s `discover`/`match`/`resolve`/`compile`/
`validate`, `total()`, `unassigned()`, `compile_cache()` (`Hit`, `Miss`,
`NotRequested`), and `matched_triggers()` (file names). A thread-local stack
recorder attributes time to the innermost open stage, so a validator built
while resolving counts once, as `compile`; the markers live in
`build_validator_with` (compile, miss), `ValidatorCache::lookup` (requested),
`scan_with_source` (discover), trigger evaluation (match), payload resolution
and `effective_for`/phase projection (resolve), and
`validate_with_positions`/`validate_raw_with_positions` (validate). Discovery
runs in `with_trigger_discovery`, outside `validate`: wrap it in
`ValidationTimings::record` and `absorb` the result; a host attributes its own
work (a registry freshness check) with `ValidationStage::time`. Recordings
nest (the innermost wins) and never carry values or schema bodies. A new
validator build path must go through `build_validator_with` or open
`timings::compiling()` itself. `md schema validate -vv` renders it; a
host's request is every schema call it makes for the document, so record each
one (`cli/src/commands/schema/validate.rs::validate_one` records discovery, the pre-assignment
`effective_for`, and validation plus its presence lookup) or the first build
lands outside the report and a cold request reads as a `hit`.

### Schema templates (`{{ … }}` slots)

A schema whose `enum`/`suggest` elements or `literal`/`default`/`min`/`max`/
`pattern` argument is a `{{ … }}` slot parses passively in the
`simplified-schema` crate (`Constraint::Dynamic`/`TemplateConstraint`, the
**template constraint**) and every
lowering of it returns `SchemaError::UnresolvedSlots`, so Darkmatter's
existing resolution, validation, and trigger paths fail closed with that
typed error rather than seeing a partial list. A trigger match condition
never admits a slot (`triggers::grammar::is_match_safe_constraint` excludes
them). `triggers/finding.rs::related_path` names the file of the template's
first slot written in a file (`Slot::origin`), and a refused slot value (`SchemaError::SlotResult`) or refused read (`SchemaError::SlotReadRefused`) its slot's file.
A **template type** (a slot as a property's whole type, `TypeExpr::Slot`)
also parses passively, and resolves in the library. Every read a returned
definition causes (import, transitive import, example, candidate probe) is
asked of `slots/host.rs::DarkmatterTemplateReads` first: `admit` asks the
session's gate for the slot's defining file (or the request base,
`DarkmatterSlotHost::with_request_base`) as a `ReadTarget { function: "schema
import" }` (deny → `SLOT_DENIED_CODE`, none → `SLOT_APPROVAL_REQUIRED_CODE`,
the handler asked for this computed target; pre-flight never sees it), and
`observe` records `Observation`s in the `DataRuntime` (read set, cache
`InputCheck`s, DMLS watches). A listed member of an embedded registration's
virtual bundle (`<name>/…`) is never asked about or observed: it is served
from the verified bytes, and `grants/gate.rs::is_schema_file` never probes a
relative (virtual) defining path. The refusal arrives as
`SlotResolutionError::Refused`, so `session::needs_grant` and
`cache::caches_failure` judge `Refused` codes as well as `Failed` ones. The
template-type `SlotResultKind`s map to their own codes in
`codes::slot_result_code`; an unresolved slot's pending record names its
property and role (`slots/pending_report.rs`). `md schema validate <schema
file>`'s library half is `schemas/schema_files.rs`
(`resolve_schema_file`, `schema_file_templates`, `approve_template_reads`):
the export and every slot-bearing named type resolve through the session.
A `load_data` contract naming a template holding a template type is not
supported (`resolve_contract_slots` substitutes template constraints only).
Darkmatter's
expression-typing readers (`compose/expression/scope/*`, `call_binding`,
`call_check`, `data/contract.rs`, `context/catalog.rs`) treat it as untyped
(diagnostic suppression, never the schema type `unknown`); completion,
detection, trigger matching, and DMLS hover claim nothing for it ("type
pending").
The library's resolution hook is `simplified_schema::slots::SlotHost`
(`PendingSchema::resolve`, `SimplifiedSchema::resolve_slots`). Darkmatter's
host is `schemas::slots::DarkmatterSlotHost` (`schemas/slots/`):
`admission.rs::slot_class_report` is the passive walk (every branch and
callback; allowed roots `ctx` minus `cwd`/`self`/`last_updated`/`hash`/`id`/
`sid`, `env`, literals, callback locals, `current`/`local` only inside a
callback; a `SlotClass::Rejected` call refused), `evaluator.rs::SlotEvaluator`
evaluates in `request.for_source(defining_file)` over the command's
`DataRuntime` with a fresh default `IterationBudget` and a `ReadGate`
(default `DenyAllReads`), returning observations (thread-local
`data::runtime::capture_observations`) and context digests (`ctx` groups,
`env.NAME`, whole `env`). A failure is a `SlotFailure` wrapping the
`ExpressionError` (`host::failure_code`); `compose::report_diagnostics::slot_resolution_diagnostics`
positions it at the slot in its defining file and keeps `detail.data_location`
where the code's template declares it. A refused slot sends a `slot_*`
token as `reason` (`document_schema.rs::admission_reason`, through
`admission_detail_reason`), whatever the slot's registered code,
`expression/*` included; no slot refusal sends a sentence. Codes: `schemas/slots/codes.rs::SLOT_DIAGNOSTIC_CODES`.
Positions come only from text the resolution kept, never a re-read: every
inline `$schema` resolution passes its authored text
(`simplified_schema::resolve::AuthoredSchemaValue`) through
`resolve::resolve_authored_*`: the document's (`mod.rs::authored_document_schema`,
in `effective_for` and `pending_templates_for` alike, so pre-flight pins and
runtime share keys), a trigger file's (`LoadedTrigger::text`, part of the
payload memo key), and a YAML document's. Failures are built with
`SlotResolutionFailure::of_pending`, and every record reads
`failure.slot_text(slot)` (`report_diagnostics::template_slot_text`, which
DMLS uses too). A new route that resolves a parsed `$schema` value passes its
text the same way, or its slots have no position. Tests:
`lib/tests/l1/dynamic_schema_slot_positions.rs`.
The gate is chosen per slot by its defining file
(`evaluator.rs::SlotGates`; `with_gate` is one gate for all).
Approval is `schemas/slots/grants/`, judged from the reading document (the
slot's defining schema file; the document for an inline `$schema`) before
the file is opened or the `load_data`/data memo consulted.
`gate.rs::SlotGrants`/`RunGates` order: invalid `permissions` refuse every
read with the config error's own code (`config/invalid-value`/`config/malformed-path`, `config/missing-file`, `shell/allowlist/malformed`, `shell/allowlist/missing-file`)
→ a listing needs no approval → deny-for-run (`schema/not-approved/rejected`) /
allow-for-run (overrides a `!` exclusion) → captured `permissions.file-read`
pre-approval (user ∪ (repo `HEAD` ∧ working copy), `!` from any layer removes
it; see `docs/topics/configuration.md`) or, for a URL, network consent
(`permissions.network: allow` / `--allow host=`) → handler → `ApprovalRequired
{ needed }`. Listings (`find_files`, `find_*_index`) enumerate without asking
and keep only files `SlotGrants::admits_listed` admits (pre-approved or
allowed this run); nothing is ever asked about a folder. Choices are exactly
allow-for-run, "always allow" a file (offered only with valid permissions;
`config::permissions::persist::save_user_approval` writes an exact glob-escaped
`~/` entry to the user scope's `file-read` and the file is allowed for the
rest of the run either way; a failed save is a `system/file/not-writable`
warning via `SlotSession::take_not_saved_warnings`), and deny-for-run; no
folder, site, URL-any-query, or persistent deny exists, and the captured
config is never reloaded mid-run. `matching.rs::GrantBook` holds this run's
approvals; slots fetch through their own `remote_runtime`.
`targets.rs::collect_targets` (passive; literal/pure-folded args, URL or
absolute/`./`/`../` path only), and `request.rs` (`SlotGrantRequest`,
`SlotGrantDecision`; a decision not among `choices` is unanswered).
`grants_needed` holds `{kind: file|url, target, scope: once|persisted}`.
`ShellApprovalHandler::approve_slot_reads` (provided, default unanswered) is
asked by `compose_preflight_approvals*` before shell prompts
(`ComposePreflightApprovals::slot_grants`, `stats.slot_reads_asked`); the CLI
prompt is `cli/src/approval.rs::approve_slot_reads_with_io`. A discovery pass
(`defer_shell_pending_schema_problems`) leaves an `UnresolvedSlots` schema to
the terminal pass (`schema_validation::defers_template`).
Resolution: `slots/session.rs::SlotSession` (`for_request` uses the
request's captured `ConfigSnapshot`, `for_context` loads the context's config
passively on first need, `with_config_snapshot` sets one; no `with_home`;
one per command; built by
`run_root_pipeline_collecting` from the request unless
`ComposeOptions::with_slot_session` attached one; `prepare_schemas` hands it to
`DarkmatterSchemas::with_slot_session`, pins-only when the pass defers).
`DarkmatterSchemas::resolve_template` turns a layer's `UnresolvedSlots
{ pending }` (document `$schema`, `validate_yaml_document`'s root `$schema`, a
matched trigger payload: `ResolvedPayload::pending`, finished by
`assemble::finish_file_payload`) into a concrete `ResolvedSchema`; a failure is
`SchemaError::SlotResolution` (projected by
`report_diagnostics::template_diagnostics`). The session holds one
`SlotGrants` (Q17), pins per `cache::ResolutionKey` (re-verified when
`DataRuntime::memo_generation` moved), and a thread-local resolution stack
(`slot_cycle`; nested `load_data` contracts resolve through
`session::resolve_contract_slots`, keyed apart in the contract memo; their
slots evaluate under `buffers::unguarded`, judged by their own gates only;
their failure is always a `SchemaError::SlotResolution` inside
`DataError::ContractSchema`, which `host::contract_template_failure` finds:
`host::failure_code` gives the outer slot the inner code and
`report_diagnostics::with_expression_cause` the inner records, at the outer
slot).
`slots/cache.rs` is the process cache (grant coverage: `session.rs::RecordingGates`
notes every allowed read with its defining file into
`SlotDependencies::reads` via `dependencies::note_read`; nested contracts use
the same recording gates, so their reads reach the outer entry, the contract
memo, and its replay under the contract's own file, and `serves` judges each
`entry.dependencies.reads` for its own defining file, before the stat-first rechecks reread an input, command-scoped entries for volatile/URL/listing
reads, no failures that depend on approvals, denies, or invalid permissions;
`serves` requires the requesting session's permissions and run approvals to
admit every recorded read without asking; cleared by
`reset_process_caches_for_bench`). What an entry depends on beyond observed
files is evaluation-driven, never derived from `pending.slots()`:
`slots/dependencies.rs` collects it thread-locally while slots run
(`host.rs` notes each evaluated slot's `ctx`/`env` inputs;
`functions::call_function` notes every `Captured` call with an answer digest
and every `Volatile` call), so later root-union rounds and nested contract
slots count. A session's structured observations are
`slots/observations.rs::SessionObservations`: `SlotEvaluator::evaluate`
asks it to cover the groups the slot's own calls read (`capture::function_group`
over the parsed slot, so referenced, imported, trigger, contract, and
later-round slots all demand theirs) and it captures a missing `Repo`/
`Network`/`Agent` part once per session: `for_request` from the request's
repository observation (`ComposeOptions::slot_repository`) and context
authority (frozen = stays missing), `for_request_in_checkout` when that
observation does not describe the request's own checkout
(`ComposeOptions::slot_repository_describes` against
`request.resolution_context()`, e.g. options captured in a parent of a
nested checkout: `Repo` is captured like `for_context` from the request's
context, authority permitting, and the session's resolution key uses that
root), `for_context` with the context's env at
its repository root (`RepositoryObservation::default()` when it has none),
`SlotSession::new` never. `serves` re-calls each captured call against the
requesting session's `SessionObservations`, covered for the calls' groups (a
pin does so when the memo generation moved); a contract memo hit replays its slots' observations and dependencies
(`DataRuntime::prepare_contract`). Work counters: `Work::SlotResolution`
(one per slot evaluated), `Work::SlotInputRehash` (a cached input reread). `pending_templates_for` returns `PendingTemplate`s
(document + matched trigger payloads). Q14 (only the effective schema's slots
resolve) has one selection, `mod.rs::discarded_by_higher_layers`, shared by
`pending_templates_for` and `resolve_trigger_layers`: each matched payload is
taken as `PendingSchema::without_properties(<names the document or a later
trigger declares in every arm>)` before any slot is collected, prompted for,
cached, or evaluated; a payload left with no slot resolves through
`resolve_without_slots` (no session, never pending, not listed as a template)
and the omitted names join its slot-cache identity. A doc template met in a
root union declares what every arm declares, before and after it resolves
(`declared_by_template` reads `PendingSchema::declared_properties`). Kind definitions, the
baseline/catalog, DMLS extensions, and trigger `match` refuse slots
(`codes::slot_prohibition_code`).
CLI surfaces (one session per invocation): `md compose` builds it after
pre-flight with `commands/compose.rs::with_command_slot_session`
(`SlotSession::for_request` + `with_run_grants(slot_grants)` + the handler only
on an interactive formatted run); with no shell operation enabled it asks via
`Markdown::compose_slot_approvals`. `md graph`/`md validate refs` attach
`with_reference_check_slot_session` (`SessionMode::ReferenceCheck`: an
approval/deny failure becomes `UnresolvedSlots`, which `defers_template` defers
for a ReferenceCheck session too). `md schema validate` and `md clean` build
`SlotSession::for_context` and batch-ask with
`DarkmatterSchemas::approve_slot_reads` (clean: `CleanSchemaConfig::with_slot_session`,
asked once in `CleanSchemaContext::effective_schema`); a template failure is the
`FileOutcome::Slots` record (`error: slots`, `diagnostics`, `grants_needed`). A
schema file argument resolves too (`validate.rs::resolve_schema_file`: after its
envelope passes, `schema_file_templates` → `approve_template_reads` →
`DarkmatterSchemas::resolve_schema_file`); there is no passive template mode and no
`slots` count. Assignments read the resolved effective schema, so a template
type converts `<prop>=<value>` like its static equivalent. `Diagnostic::grants_needed`
(`GrantNeeded`, filled from `GateRefusal::ApprovalRequired` in
`report_diagnostics::with_expression_cause`) is in all 18 `cli/schemas/output/` files.
User-facing: `darkmatter/docs/topics/schemas/schema-slots.md`;
language rules: `simplified-schema/docs/topics/language/slots.md`.

## Isolated property metadata

Keep the key set on each schema layer before property replacement or
trigger pruning. `EffectiveSchema::isolated_keys()` reports the union
of the configured layers. `PreparedSchemas::isolated_keys_for` also
unions the shipped baseline keys, including for baseline-free or
best-effort preparation. `ComposeReport.isolated_keys` carries the
prepared set from inline prepasses to inclusion preflight and reference
graph walks. Transclusion and `as_markdown()` filter state at the same
boundary before building the child request.

## Runtime baseline

The runtime baseline is the resolved `fm` of the built-in catalog
(`schemas::catalog::GlobalCatalog::darkmatter()`), declared in
`darkmatter/registration/fm.yaml` and
authored in `darkmatter/registration/partials/fm.yaml`. That partial declares
`content_policy: "policy[](min(1))@../../../content-policy/schemas/content-policy.yaml"`
(optional, no default) and imports `style@./style.yaml` and
`context@./context-variables.yaml`. `schemas/embedded.rs::SHIPPED` holds the
compiled-in bundle (the six namespace files, their schema partials, `content_policy::EDITOR_SCHEMA`;
never the callable catalogs `functions.yaml`/`mutations.yaml`)
keyed by repo-relative virtual paths. Embedded imports resolve
lexically with `/` (no `~ & ^ $ % @`, URLs, globs, or climbing above the
root), never touch the disk or network, add no dependency edge (DMLS never
watches them), and identify as `SchemaSourceId::Embedded`. One
`BASELINE: OnceLock` lowers it once per process, with its shared definitions
(`GlobalCatalog::baseline()` returns the shape and its `DefinitionTable`;
lower with `to_json_schema_with_definitions`). Resolving the catalog from disk
gives the same JSON. Installed binaries therefore need no schema files.
`with_baseline_from_file` (and `BASELINE_SCHEMA`) pointing at a global catalog
uses its `fm` with its table. Readers of the typed baseline carry the table
(`ComposeOptions::baseline_definitions`, `darkmatter_shared_baseline()`); the
public `darkmatter_base_schema()` and the editor's layered property shape
(`frontmatter_shape::layered_property_shape`) read the definition-free
projection, resolved once with `Sharing::Off` rather than rebuilt from the
references. `merge_baseline` moves only the lower layer's definitions that a
copied property reaches (`scope::retain_reached_definitions`), so a Claudine
trigger overriding `loop` leaves no dead baseline `$defs`.

`md schema validate` selection (`cli/src/commands/schema/validate.rs::load_api`),
first match wins:

1. `--disable baseline-schema` → none (usage conflict with `--schema`, exit 2);
2. `--schema <path>` → custom, even with the env opt-out;
3. `DARKMATTER_NO_BASELINE_SCHEMA` exactly `1|true|TRUE|yes|YES`
   (`commands::compose::disables_baseline_schema`, read from the captured
   request snapshot) → none, ignoring `BASELINE_SCHEMA`;
4. `BASELINE_SCHEMA` → custom;
5. built-in (`with_darkmatter_baseline_json_schema`).

Custom paths resolve in the launch context (`crate::io::resolve_file_path`);
a failed load is exit 1 with no fallback. Opting out keeps document `$schema`
and triggers; `--disable schema-triggers` is independent. JSON `schema` stays null
for a document without `$schema`. Compatibility: `last_updated: not-a-date`
with no `$schema` now fails validate as it fails compose. Compose keeps
`--baseline-schema`/`--disable baseline-schema`/the env from its request snapshot
(`commands::compose::compose_baseline`), and does not read `BASELINE_SCHEMA`; DMLS layers built-in → extensions →
triggers → document. Each document with a distinct schema/context compiles the
merged baseline (validator cache keys on the full resolution context), so
tests that judge only document schemas pass `--disable baseline-schema` to stay in
the L1 budget.

The baseline types Darkmatter's five lifecycle events (`initialize`,
`composed`, `failed`, `cancelled`, `finalize`) with the md profile
(`partials/md-lifecycle.yaml`): md verbs are typed and offered, and an open
pattern-key arm that excludes every md verb lets another host's verb (`say`,
`retry`) pass untyped and unoffered. md's profile is still a deliberately
tolerant three-level unroll (`md-stack`, `md-item-1..3`, `md-loose-body`)
whose side-effect and function arguments are untyped (one pattern key);
`bound_operands.rs::untyped_bodies` still finds every action dictionary in
an untyped `md-loose-body` (descending each recorded conditional's
`then`/`else` as the parser does, inheriting that conditional's typed verbs
as "provided") so the parser's placement and flag rules
(`parse.rs::placement_rule`) apply at every depth; neither profile encodes
the parser's five-level depth limit;
host profiles built from `partials/lifecycle.yaml` (Claudine's) are
recursive and typed. The neutral shape of every verb, Claudine's
included, lives in `partials/lifecycle.yaml`. Its expression-function and
side-effect verb types (`<verb>-short`/`<verb>-long`) and their category and
bundle keys are generated from the typed catalogs by
`lifecycle::schema_projection` between `# BEGIN GENERATED`/`# END GENERATED`
markers: regenerate with `just regen-lifecycle-schema`, never by hand;
`lib/tests/l1/lifecycle_schema_generation.rs` fails on drift. Side-effect
parameter types come from `partials/mutations.yaml` (`effects::effect_function_catalog`,
`effect_registration`; a coverage test fails when an `EFFECT_DESCRIPTORS`
signature has no typed entry). Generated operands carry the `deferred`
constraint (`x-darkmatter-deferred`, `Shape::Deferrable`): a `{{ }}` template
there is accepted unjudged while literal siblings are judged, and
`ValidationReport::deferred` lists what was accepted; an unmarked template is
judged as text. A template is recognized only by
`expression::is_deferred_template` (scanner + parser), never by a substring;
`expression::is_malformed_template` names a span that fails to parse, which
every caller setting template problems aside for later rendering judges as
written: `EffectiveSchema::validate_with_options` (DMLS, `PendingPolicy::Defer`)
keeps that problem, as `md schema validate` and Claudine's launch
pre-validation do. The resolver stores cycle members, and every structured
acyclic type a value reaches (even one used once), in `$defs`; it inlines
everything else at each reference. A host should still write its stack
families recursively (Claudine's are), never unrolled: Claudine's typed
three-level unroll resolved to 11 MB before sharing.
The passive operand check is `lifecycle::validate_operands` (runtime
registration, `select_overload_with`), and schema validation runs it: every
generated arm but `null` and `template-operand` carries `operands(<verb>-short|-long)`
(`Constraint::Operands`, `x-darkmatter-operands`, kept on the typed node), and
`EffectiveSchema::validate_instance` (the body every `validate*` path reaches)
walks the authored instance beside the JSON Schema (`schemas/bound_operands.rs`),
reads each marked value as the parser does (`lifecycle::action_call`), and binds
it (`validate_action_operands_with`: effect registration, else the expression
registration with test functions first), deferring a `{{ }}` operand only when
its `stored` counterpart is not a literal token: a token's decoded text is
data and is type-checked (`abs` refuses a token holding `{{ fm.count }}`).
A caller that decodes before validating loses that origin, so hand Darkmatter
the stored instance: `validate_with_options`, or `EffectiveSchema::validate_stored`
(optional `SchemaPhase`), which Claudine's launch verdict uses. An accepted call's operands join
`NestedTemplates` as settled paths (excused like templates, not in
`ValidationReport::deferred`); a rejected one is a positioned problem. Every
operand string (nested ones too) holding a span that fails to parse is a
`malformed template` problem at that string (`BoundOperands::report_malformed`,
message from `lifecycle::action_value_to_expr`), never settled, replacing any
problem at or below it, whatever the type accepts; it scans the `stored`
instance (literal tokens still encoded) so a decoded token stays data. The
hand-written verb types in `partials/lifecycle.yaml` (communication, `shell`,
the directives but `stop`/`skip`, `set`) carry the same marker; for them
`lifecycle::template_operands` names exactly the strings the parser reads as
templates (every `with:` and `set` value nested, not a `$( … )` `set` value,
`no_error`, or `break.code`) and the walk only scans those, never binds.
`edit` (lifecycle-only, typed by hand: `create_new: boolean(default(false))`,
`gui: boolean`, `no_error: boolean(default(false))`) additionally gets the
parser's own rules (`BoundOperands::report_refused_targets` →
`lifecycle::{edit_target_problem, edit_flag_problem}`, shared with the
parser, both over `action_shape.rs::{edit_file_value, literal_flag}` and
`simplified_schema::coercion`): `edit: 5` names file `"5"`, boolean-like flag
text converts, `null` is no value, a native number or `{{ }}` template flag is
refused, and `edit: null` is refused (no target; the optional wrapper would
otherwise admit it). `lib/tests/l1/lifecycle_edit_schema_parity.rs` is its
parity matrix. The same walk records every action dictionary (an object
whose type declares `no_error` beside `when`, or beside `while`/`until` for a
`loop:` block; a value with a conditional arm is a list item wherever it
sits, else an element of a list is) and judges it with the parser's own
placement and branch-shape rules, `lifecycle::placement_rule` in `parse.rs`,
whose helpers the parser calls too (`BoundOperands::report_placements`, run
last and only where no other problem sits inside the dictionary): a flag
beside `then` (`false` included; `literal(false)` exists for the filled
default), two placements, a flag on `set` (`null` included), a `when` guarding
nothing, `when`/`then`/`else` in a dictionary of verbs, a non-literal sibling
flag, and a non-literal inner flag of a long form the host reads (a typed verb,
or any side effect or expression function, so md's `unknown`-typed ones too; a
verb md does not provide is never read). Flags count only where authored
(`bound_operands::FlagOrigin`): `validate(&Value)`, `validate(&Markdown)` and
friends judge the input as given; `EffectiveSchema::validate_completed(completed,
authored, phase)` takes the authored values explicitly (`Value::Null`: nothing
authored). Composition completes the document in place, so its verdict
(`schema_validation::run_with_registry`, `validate_typed_shell_values`) calls
`DarkmatterSchemas::validate_with_authored` with `authored_view`: per top-level
key, the loaded text's value (`Frontmatter::authored_values`) while the value
keeps its written shape, else the current value with every default either pass
inserted undone (`FilledDefault`, a filled `null` restored), and nothing for a
key only inherited from the nesting document. Problems on `exclude_keys` (md's
and Claudine's lifecycle events) are dropped there; their hosts judge them
(md's parser, Claudine's `post_shell_validate` with
`authored_lifecycle_values`, the parser's own source). Never validate a
completed lifecycle through the plain APIs. Rows:
`lifecycle_schema_parity.rs::agreement_rows!`. So
`number: [pear, 7]` passes and `length: [true]` fails; never widen a generated
type to fix a schema/binder disagreement. Bind from the authored value, not
the converted working copy. `lib/tests/l1/lifecycle_generated_operands.rs`
holds the parity table, whose `short`/`arm-<i>` probes strip the marker to
judge the projected structure alone. `lib/tests/l1/lifecycle_schema_parity.rs`
derives events, action types, the open arm's exclusions, and the bare-verb
`suggest` list from the md registry and parser. The inlined stacks cost about
70–90 ms per debug validation; the regex memo in `simplified/convert.rs` and the import
engine's `expanded_cache` keep it there.

User docs: `darkmatter/docs/topics/schemas/definition.md` (The Built-in
Baseline, Selecting the Baseline; both stay Darkmatter's); Content Policy's typing limits are in the
`content-policy` skill.

## Imports and dictionaries

- `Name@darkmatter:<stem>` is reserved: it names type `Name` in the shipped
  partial `darkmatter/registration/partials/<stem>.yaml` from `SHIPPED`, whatever
  the importer is (disk file, embedded document, host bundle), never reading
  the disk (`DefNamespace::Shipped`; relative imports inside it stay in
  `SHIPPED`). `named_type_reference_path` returns `None` for it, as for
  `this`. Claudine's `action.yaml` uses it to reference Darkmatter's neutral
  action types.
- `Name@file` and `Name@this` import named types eagerly with dependency and
  cycle tracking. Dependencies (`imports`, `examples`, `referenced_files`)
  are canonical, existing, content-hashed files; `ResolvedSchema::searched`
  is a separate lexical list of every candidate probed through the selected
  one (may be absent; recursive `%` adds nothing). Propagate both into
  `ResolvedPayload` and never hash `searched` as a file (see
  [dmls.md](dmls.md) for the editor side). A bare non-keyword `Name` parses to the same
  `TypeExpr::Imported { reference: "this" }` as `Name@this` (no stored
  spelling; `SimplifiedType::is_keyword` decides built-in vs reference, so
  `string` is built-in and `string@this` is local). Local names are the
  explicit `types` table when present beside an export, otherwise the mapping
  payload's top-level entries. Without a separate table, each inline root-union
  arm uses only its own entries. Root-union and whole-file-reference files
  without `types`, and raw JSON Schema files, export no names. A bare name
  inside an imported definition resolves in its defining file. Serialization
  writes local references bare unless the name is a keyword.
- Every constraint survives a reference, including `required` and `generated`
  (nothing is stripped; no use-site opt-out). Presence declared inside an
  object type does not make the holding property required. An optional variant
  is declared directly; aliasing the required type re-inherits presence, and
  `[T, null]` hoists `T`'s `required` too (it admits a written `null` but still
  needs the key).
- `alphanumeric` options are identity, not mergeable constraints:
  `check_use_site_options` (`resolve.rs`, before merging) drops an equal
  canonical set and raises `ConstraintConflict` with
  `SchemaConstraintConflictKind::Options` for a different one (origins: the
  definition's option group and the use site).
- `apply_import_postfix` (`resolve.rs`) merges use-site constraints: stricter
  bound wins per kind (string length, number, item count, keys), lower > upper
  is `SchemaError::ConstraintConflict` (`Bounds`/`Scheme`/`Default`, each
  entry a `SchemaConstraintParticipant`: the `origin`
  (`SchemaConstraintOrigin` with source, path, keyword, occurrence, span) and
  the `constraint` value that took part — the strict surviving bound, the
  inherited scheme list snapshotted before the failing intersection, each
  default, or each canonical option set, `Options([])` for bare
  `alphanumeric`), flags dedupe, every `pattern` and `match` group is kept, schemes
  intersect, defaults compare after number normalization, one `suggest` per
  property (checked after union flattening), examples keep their defining
  file. Bounds are read against the resolved target (`label(max(80))` is a
  length on a string; on an already-array target a value-level `min`/`max` is
  an item count). `$constraints` key bounds and postfix key bounds are one
  scope; the parser moves block `required`/`generated` onto the property atom;
  other block keys are `Convert` errors, and the root accepts only
  `min-keys`/`max-keys`. One-atom contradictions are `Convert` errors. Several
  patterns lower to `allOf`; one keeps the single `pattern` keyword.
- A missing name is `SchemaError::UnknownNamedType { name, namespace, site }`.
  Both it and `NonDescendingCycle` are wrapped by `ReferencedSchema` when
  raised inside a referenced schema; `ImportCycle` now means only an acyclic
  reference chain deeper than 32.
- **Recursive named types.** `resolve/graph.rs` discovers the reachable
  definitions once, classifies each reference edge as descending (object
  property, dictionary value, list item, tuple slot; never inside a
  `function(...)` signature), and rejects every cycle left after dropping
  descending edges as `NonDescendingCycle { cycles }` (each `CycleReference`
  carries a span for a file source). Members of a cyclic group are
  `DefKey { namespace: DefNamespace, name }` (every independently
  authored source has its own namespace: the document's inline `$schema`
  is `InlineRoot`, a disk trigger's inline payload is
  `TriggerPayload(trigger path)` via `resolve::InlineOwner`, because
  `EffectiveSchema::definition` searches several tables by key); every use becomes
  `TypeExpr::Ref(DefKey)` carrying the use site's markers (the definition's
  `required`/`generated`/`eager`/`default`/`suggest`/`example`/`category` and
  description merged with the postfix), and the presence-free body goes into
  the `DefinitionTable` (`ResolvedSchema.definitions`,
  `EffectiveSchema::definitions()`, `NamedTypeExpansion.definitions`).
  Discovery also selects **shared** acyclic targets (`Discovery { cyclic,
  shared }`, `resolve/graph.rs::Graph::shared`): every structured type
  (object, dictionary, tuple, list of structured items, union with a
  structured arm; aliases followed) that a value reaches, with no use count.
  Callable-only reach and unused declarations select nothing, and each
  resolution (baseline, trigger payload, document) keeps its own table.
  Only DMLS hover's presentation view
  (`resolve::presentation::with_legacy_sharing`, see `dmls.md`) still
  counts authored sites, so a single-use type hovers as before; never use it
  for validation or artifacts. A shared body expands at its first
  use under that use's import stack, so the 32-level limit is unchanged. Each
  use keeps a `Ref` only if `recursive.rs::use_is_representable` and the
  union-arm and alias checks prove that inlining would give the same result.
  Otherwise that one use inlines; errors are never retried as inlining. A
  size constraint at a use (or inherited through an alias) over a body that
  carries one of the same family (`UseSummary::sized`: key counts and
  `uncounted-keys`, item counts and `unique`, `not-empty`) always inlines, so
  the two merge into one assertion instead of being judged apart
  (`simplified-schema/lib/tests/l1/shared_merged_constraints.rs`). Only
  definitions that a surviving reference reaches are published. Catalog
  declarations share too (`GlobalDeclaration::definitions`; `ctx`,
  `current`, `err`, `timing`, and `fm` all store their top-level type, so
  compare two declarations with `resolve::same_resolved_value`, never
  `PartialEq`, whose `DefKey`s name the file read: `File` from disk,
  `Embedded` from the artifact); only the
  definition-free projection `darkmatter_base_schema()` (`Sharing::Off`,
  `catalog::darkmatter_inline_baseline`) inlines every acyclic use.
  A `file(match(...))` in a body does not affect selection: the root-union
  lowering keeps a shared acyclic body suggestion-only (next bullet), and
  `file_match::file_alternatives` reads a reference to an acyclic definition
  as its inlined body (`DefinitionTable::is_cyclic`). Structural identity in
  `simplified/subtype.rs` opens references through the table, so a shared
  use and its inlined copy compare equal. A schema with a cycle or a shared type expands twice
  (`resolve/recursive.rs`: pass 1 learns each definition's `UseSummary`);
  otherwise it takes the single pass. `lib/tests/l1/recursive_schema_golden.rs`
  pins the output. Lower
  with `to_json_schema_with_definitions` (`$ref` with use-site siblings, one
  root `$defs` body per reachable definition, in allocation order); plain
  `to_json_schema` errors on a `Ref`. Every typed and JSON walker follows a
  `Ref` (see the reference-aware entry points under "Named union
  references" and "Conversion engine"); none treats it as opaque. User docs:
  `simplified-schema/docs/topics/language/objects-and-named-types.md`
  "Recursive Named Types" (child-value rule,
  definition vs use site, errors, reach) and "Shared Named Types"
  (eligibility, reachability, per-use fallback, output) are the one description;
  other pages link there. A stored union hovers in DMLS as its alternatives
  (see `dmls.md`).
- **Root-union `match()` through references** (`simplified/convert.rs`).
  A root-union arm enforces `match` in exactly two places, so an acyclic
  glob, inlined or shared, stays suggestion-only as it was before recursion:
  (1) a property that is directly `file`/`file[]`
  (`attach_direct_file_match`, via `file_match_groups`); (2) inside an arm
  copy of a match-reaching recursive definition. Lowering carries
  `Lowering { defs, matching }`; in `Matching::Enforce` a reference lowers
  as its inlined value would at that place (`MatchCopies`, keyed by
  definition, property, and mode): a reference to a cyclic definition, or
  any reference inside an enforcing copy, points at the enforcing copy
  `<key>@match:<property>`; a reference to a shared acyclic definition
  outside a copy points at its shared body, or at a redirecting copy
  `<key>@arm:<property>` (own files suggest, references redirected) when
  the body reaches a match-reaching cyclic definition. Cyclicity is read
  off the table (`DefinitionTable::is_cyclic`). `file_fragment` emits
  `x-darkmatter-match` only while lowering an enforcing copy (`in_copy`).
  Any other arm-level file (union alternative, acyclic name bound to a
  union, inline object, dictionary value, tuple slot, list of a union)
  stays suggestion-only. The four `resolve.rs` arm sites call
  `attach_root_union_match(arm, shape, defs, root_defs)` (direct attach, then
  graft the ref redirects and join the copies); `union_to_root_schema` lowers
  in that mode and attaches the direct keyword. A copy names its property in
  `x-darkmatter-match-property` because its `$defs` location cannot (the
  keyword factory reads it for the caller origin). The eager-file rewrite
  compiles a property-level union arm alone, so it judges the arm with
  `CallerOrigins::scoped_to(<owning top-level property>)`
  (`rewrite.rs::ArmValidators::enter_property`) and retains validators by
  arm address *and* that origin; never compile such an arm with the
  property-keyed map or with no origins
  (`schemas_rewrite_arm_validators::caller_origin_*`). Compatibility tests:
  `schema_cache_validity::acyclic_match_*` (six shapes, five routes, phases).
- **`$defs` across merges** (library `scope.rs`). `$defs` live only at a
  schema's root. A sub-schema compiled alone (a root-union arm, a
  discriminated arm, a property union arm, an example target) goes through
  `with_root_definitions` / `wrap_arm_as_root_schema(arm, root)`; never
  compile a fragment of a schema that may carry `$defs` without its root.
  `merge_baseline` moves the baseline's `$defs` into the document root with
  `fold_definitions` (the document's keys never move; a colliding different
  body is renamed `key-2` with only the joining side's references rewritten,
  schema keywords only, never `const`/`default`/`examples`/`x-*` data).
  `validate_simple_object_schema(schema, label)` admits a root `$defs` and runs
  `check_joined_references` (a `#/$defs/…` ref must resolve in its own table:
  `UnresolvedReference`; with `$defs`, `$id`/anchors/external/other local refs
  are `UnsupportedMergeReference`, and the schema is meta-validated). A
  SimplifiedSchema file arm of a root union joins through
  `DefinitionTable::absorb`, so the union's typed table and JSON keys agree
  (phase lowering depends on that); a raw arm is folded after every arm.
  Phase projection projects definition bodies with `phase::project_definitions`
  (same keys) and `merge_with_effective` replaces the document's own bodies
  while keeping layer-only ones. Look a `Ref` up through
  `EffectiveSchema::definition(&DefKey)`, which also searches trigger tables;
  a table's `json_key`s are those of its own lowering.
- `resolve::expand_named_types` expands an in-memory schema with it as
  `this` (DMLS unsaved buffers) and returns `NamedTypeExpansion { schema,
  imports, definitions }`; `resolve::named_type_reference_path` returns the
  file an explicit `Name@target` selects. Neither adds a second resolver.
- Root unions can compose schema arms without erasing each arm's origin.
- `file(match(...))` only suggests files in a single schema. In a root union,
  each simplified arm's declared glob emits `x-darkmatter-match`, including
  beside a raw JSON Schema arm. An existing file outside that glob rules the
  arm out. Attachment happens per arm in `convert.rs` and both `resolve.rs`
  union sites. `FileMatchGlobs` (a `GlobReference` with the file-name view)
  is the one judgment, shared with Claudine's candidate walk (which walks
  `roots(ctx)` and keeps a file only when `lists_file(path, ctx)` holds:
  `matches` plus `list_files`' out-of-tree file-symlink skip); a caller
  property is judged from its origin (`DarkmatterSchemas::with_caller_input_records`,
  which every host that validates caller overrides itself must call, as
  Claudine's pre-validation and launch schema do).
- Each authored `match(...)` is one group. `FileMatchGroups` holds every
  group of a property and accepts a path only when each group does (positives
  and `!` exclusions stay inside their own group; groups are never flattened).
  `PreparedFileMatch` walks the first group's `roots()` and keeps a file when
  every group `lists_file`s it. `file_match_admits` takes one alternative's
  groups; `root_union_match_groups(arm, property, definitions)` returns the
  file alternatives a top-level string value (or array item) is judged by,
  agreeing with the lowering: a direct `file` property, or the files reached
  through `TypeExpr::Ref` alternatives (through property unions) in the arm's
  table (value admitted when some alternative's groups all admit it; `None`
  when an alternative accepts a string without an enforced glob, including an
  arm-level file alternative such as `file(match(..)) | number`). It projects
  `file_match::file_alternatives(definition, definitions)`, the one walker of
  a property's `file` alternatives (each with its atom, so
  `is_eager()`/`match_groups()`, and its list shape; a definition entered once
  per list depth; `None` when a string could be a non-file or the property
  offers an acyclic file alternative beside others, which pre-recursion code
  never read as a file). Claudine's caller
  arm admission (`supplied.rs::admits_arm_files`) reads the groups; its eager
  and late-verdict completion targets and its per-arm existence relaxation
  read `file_alternatives` directly. Compose's caller-file classifier and
  materializer (`schema_validation.rs::select_file_mode` and
  `resolve_caller_file_value`) follow local `$ref` in the lowered JSON the
  same way (`SchemaScope::resolve_text`, a reference cycle that consumes no
  value ends unclassified). `x-darkmatter-match` is a flat array for one group and an
  array of arrays for several; its rejection still comes from the keyword
  itself (never wrapped in `allOf`), which `validate.rs` relies on. An empty
  intersection is accepted (no file search) and completes nothing.
- `CompletionKind::File { alternatives: Vec<Vec<Vec<String>>> }` is an OR of
  AND-ed groups: one alternative of every group for a property, one per
  `file` arm for a root union; empty means a bare `file`.
  `file_match::file_match_groups` is public for consumers such as Claudine.
- `completion::path_candidates` answers what Tab may offer next in a `PropertyPath`
  or its value, per `PathCommand`. `PathSchema::Effective` reads
  `EffectiveSchema::declared_property_shape`, the layers that schema was actually
  assembled with: its custom, compiled, or absent baseline, then triggers and the
  document, a raw JSON Schema layer through `RawDeclarations` (not `for_path`, which
  sees only the document's layer, nor `property_shape`, the editor's projection over
  the compiled baseline). `PathSchema::CompiledBaseline` is the fallback and
  `PathSchema::Nothing` the request that selected no schema; none are combined.
  `cli/src/args/path_completion.rs::select_schema` picks one from the command's own
  policy. `insert` is the whole word, with no
  shell quoting; a value keeps its label unless `SetterValue` would read it as
  something else. `path_value_takes_files` tells the caller to add files, since
  this code does no I/O.
- `completion::declared_shape` is what a setter is read through. Past a pattern key or
  an element of an element it walks the lowered `Shape`, because `def_at_path` stops
  there. Unquoted text under an `unknown` result is checked by `keeps_text_at`: a raw
  JSON Schema projects `$ref` and `allOf` to `unknown`, which reads as undeclared unless
  the schema accepts that exact text there (a `pattern`, `format`, or `enum` behind the
  `$ref` makes the fit depend on content, so never probe with a fixed string). `md set`
  then writes the value validation judges, `cli/src/commands/frontmatter.rs::value_as_judged`,
  read from `EffectiveSchema::data_copy`. `coerce.rs::partial_copy` never sets the root
  aside, so a required key `properties` does not declare, which fails the root's
  complete-schema assertion, does not stop the other values converting. A host must not
  validate a converted copy and persist the original.
- Pattern dictionary keys lower to `additionalProperties` or
  `patternProperties`; literal keys take precedence.
- `min-keys` and `max-keys` constrain dictionaries; `uncounted-keys(a, b)`
  leaves named keys out of that count (lowered to one `allOf` `if`/`then`
  per combination present, plus `x-darkmatter-uncounted-keys`, which
  `json_shape` reads into `ObjectShape::uncounted` so the core models the
  count instead of asserting it). The lifecycle categories use it for
  `when`/`no_error` beside one verb. An `anyOf` arm that is itself a failed
  union at the same path (a `$ref` to a recursive union) is flattened by
  `validate::union_branch_errors`, so drill-down still reaches the verb.
- Examples are documentation artifacts validated at schema-load time and
  emitted through `x-darkmatter-example`.

## Named union references

User docs: `simplified-schema/docs/topics/language/unions.md` (Named Union
References; Choosing an Arm: Reporting versus Changing Data).

- A reference to a union-typed named type (bare, `@this`, `@file`, all
  identical) accepts: `U` (inlined, unchanged), `U(required|generated|eager)`,
  `U -> text`, `U[]`, and `U[](min; max; unique; required; generated; eager;
  default; example)`. `apply_import_postfix` hands a union base to
  `apply_union_postfix` (`resolve.rs`).
- Everything else is `SchemaError::UnionReference { name, rejection, site,
  definition }` with `SchemaUnionRejection::{Constraint { keyword,
  array_level }, ArrayArm { arm }, ScalarDefault { arm, value }}`. Rejected:
  value constraints without `[]` (`U(max(10))`), non-list constraints after
  `[]`, `[]` when a flattened arm's outer value is an array (looks through
  imports and nested postfixed unions; arrays inside object arms are fine),
  and a scalar arm `default` under `[]`. A list before `[]` parses into the atom's
  `constraints` (the list after `[]` into `array_constraints`, as on a
  primitive); on a union only the markers are accepted there and join the
  container (`U(eager)[]` == `U[](eager)`), a value constraint is a
  `Constraint { array_level: false }` rejection, and on a single named type
  any list before `[]` is a `SchemaError::Convert`. Match on the
  fields, never the message. DMLS projects it as
  `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown` with the definition as related info.
- Scope: arm constraints stay on items; post-`[]` constraints go on the
  container (merged via `merge_constraints`, so contradictions are
  `ConstraintConflict`). Arm `required`/`generated`/`eager` hoist to the
  property, on `U` and `U[]` alike (`phase.rs` counts arms under `[]` as
  `is_required` does). `eager` there is property timing and never makes a
  lazy `file` arm eager; only an arm declared `file(eager)` probes files.
- Defaults: `default([...])` is a string in the grammar, so every authored arm
  default under `[]` fails as `ScalarDefault`. The Rust API can supply an
  actual JSON-array arm default, which hoists to the list; inherited and
  use-site defaults must agree under shared numeric normalization. This adds
  no list-valued default spelling to the grammar. A default fills a missing
  or `null` value whether or not the property is required.
- Representation: a bare `U` stays `PropertyDef::Union`. A postfixed reference
  is `PropertyDef::Single(atom)` with `atom.ty == TypeExpr::Union(arms)`
  and `atom.is_array` for `U[]`; the parser produces the same atom for the
  grouped spelling `(A | B)[]`, so there is no second encoding. Helpers:
  `PropertyAtom::union_arms()`, `PropertyDef::alternatives()` (`None` for a
  list of a union); the crate-private `is_required`/`is_generated`/
  `has_default` read through arms.
- Lowering (`convert.rs`): `type: array` + `items.anyOf` of the flattened
  arms; items get no automatic null arm (an explicit `null`/`unknown` arm can
  admit null); the optional `anyOf: [null, …]` wrapper (and a
  use-site description) goes on the property only. A nested postfixed arm
  flattens into the one `anyOf`, its markers hoisted to the property.
- Consumers must not read `properties` off an `anyOf` wrapper. Use
  `simplified_schema::flattened_alternatives(def)` (`Alternative { atom, arm,
  is_array }`) for typed-tree walks and `completion::alternative_accepts(atom,
  value)` to judge a present value (so `null` matches only a null-accepting
  arm). Editors use `completion::{for_list_item, for_property_value,
  alternatives_for_def}`, and below a recursive type `for_path`/`def_at_path`
  (one definition opened per path step) and the `*_in` variants with a
  `DefinitionLookup`; never add a DMLS-local union interpretation. A typed
  walker meeting `TypeExpr::Ref` resolves it through
  `query::resolved_alternatives(def, lookup)`, `is_subtype_with_definitions`,
  or `DeclaredTypes::with_definitions`; a `Ref` judged without a table is a
  defect (it fails closed).
- Safety rule per consumer: validation accepts any arm; literal-tag narrowing
  (and root-union closest arm) only shapes reports; conversion follows the
  engine's union rule (exact match, one reachable option, number over
  boolean, JSON over YAML, else an ambiguity error; order-independent);
  eager-file rewriting needs exactly one validating arm containing an eager
  `file`; cleanup never repairs inside a union.

## Conversion engine

- One rule core, `simplified_schema::coercion` (`Shape`, `bind`, `bind_with`,
  `check_exact`, `accepts_exactly`, `content_error`), serves frontmatter and
  function calls. Translators only map syntax: `simplified_schema::shape_from_json_schema`
  (compiled/raw JSON Schema; unmodeled keywords become `Assert`s) and
  `compose::expression::call_binding::shape_from_property_def` (grammar).
  `tests/l1/coercion_translator_conformance.rs` requires identical outcomes;
  a new construct needs both translators and a row there.
- Recursion is `Shape::Ref(ShapeRef)`: the first use of a recursive target
  owns it strongly, back-references are weak (dropping the root frees the
  cycle). Both translators build it (`json_shape.rs` for a raw or generated
  `$ref` cycle that descends, `translate.rs`'s `*_with_definitions` entry
  points for `TypeExpr::Ref`), so conversion continues at any depth; the
  value bound (`BindOptions.max_depth`, `MAX_DEPTH` 64) and
  `MAX_REFERENCE_HOPS` (64 hops at one value) end in `ResourceLimit`, never
  acceptance. A raw cycle that never descends stays validation-only; grammar
  `TooDeep` (32) remains only for over-deep acyclic chains and loops that
  never descend.
- The library's `coerce.rs` decides only what is committed: an instance the complete
  schema accepts is kept; else the whole converted document if the complete
  schema accepts it; else each top-level property that converts cleanly
  (root unions keep the whole-document rule). Never reintroduce per-surface
  conversion rules there (`coercion_engine_parity::old_frontmatter_rule_code_is_gone`).
- One failure flattening: `ConversionError::located_failures()` /
  `coercion::locate_failures` (JSON Pointer path, `ExpectedType`,
  `ActualKind` incl. `Missing`, the original `ValueFailure`; null arms
  dropped, one reachable arm descended, ambiguous or same-kind unions one
  record). Frontmatter annotation, `partial_copy`, and `load_data` all read
  it; Darkmatter only words and orders the records.
- A failed soft validation reports on `coerce.rs::partial_copy`'s diagnostic
  copy: converted siblings, failing values as written, and unexpected keys
  and tuple elements masked from the retry and then reinserted, so closed
  objects and fixed tuples still reject them. That copy is never returned as
  success, and the production binder is not relaxed.
- `PreparationSummary.dependencies` (`#[non_exhaustive]`) lists the schema
  files a successful preparation read, imports included (embedded schemas
  add none). `validate_schema(...)` does not use it for the read set: it
  records the resolver's observed reads, which survive a failed preparation.
- Performance: `EffectiveSchema` holds the `SchemaDigest` its validators were
  compiled under (`digest`) and keeps a `ConversionPlan` found by the same
  identity (`ConversionPlan::for_identity`), and checks `accepts_as_is` with
  its own compiled validators first. Never hash or compile a large schema per
  call (`SchemaDigest::canonical`/`schema_content_hash` serialize the whole
  schema; `Work::CanonicalSchemaSerialization` counts it);
  `Shape::describe` is capped at `DESCRIPTION_LIMIT`.
- Validator identities (`simplified_schema::validate`): an assembled effective
  schema is keyed by a `LayeredIdentity` over ordered `(LayerRole, digest)`
  layers (`site_schema_with_override`, `merged_trigger_schema`, whose memo
  stores the identity), and a phase result that changed the schema derives
  one: `phase_json_schema` projects each SimplifiedSchema layer
  (`project_layer`: `phase::lower` overlaid on the layer's JSON with
  `phase::merge_with_effective`, keyed `LayeredIdentity::derived_from(layer)
  .phase_projection(phase, projected)`, memoized in `LAYER_PROJECTIONS`;
  raw layers pass through; the overlay never holds a layer to the
  simple-object root contract, since the document's root may carry pattern
  keys or a schema-valued `additionalProperties`, tests
  `prompt_launch_layers.rs::prompt_launch_*pattern_key*`), re-merges them through `assemble_layers`
  (`merged_trigger_schema`, union pairing included), then makes the result
  passive (`passive_derivation`, `DERIVATIONS`);
  `CompiledValidators::build_with_digest` compiles under it. The shipped
  baseline and prepared trigger payloads carry generated canonical digests
  (`BaselineRecord::digest`, `PayloadRecord::digest`,
  `ResolvedPayload::digest`); any other layer is hashed once per allocation
  (`ValidatorCache::canonical_digest_shared`). A transform with no tracked
  provenance (root-union arms, `for_yaml_document`, `rewrite.rs`) takes the
  canonical route. A layer's digest must describe its JSON exactly: a new
  post-merge transformation either extends the identity or drops to `None`
  (canonical). A registered host's trigger layer
  (`DarkmatterSchemas::with_registered_hosts`) uses `registered_digest`: the
  payload digest with the manifest path, hash, and host revision folded in,
  so one payload `Arc` can stand under two identities; the `MERGES` memo
  therefore also compares layer digests. Changing what a merge or projection produces bumps
  `resolve::MERGE_ALGORITHM_REVISION` or `phase::PROJECTION_REVISION`;
  changing the canonical encoding bumps `CANONICAL_IDENTITY_REVISION` and
  Darkmatter's and Claudine's preparation revisions (both store digests). Tests:
  `darkmatter/lib/tests/l1/layered_validator_identities.rs`,
  `simplified-schema/lib/tests/l1/schema_identities.rs`.
- `number(integer)` lowers with `x-darkmatter-integer: true` (magnitude below
  2^64, a custom keyword in `validate.rs`); raw `integer` has no ceiling.
  `numberlike`/`boolish` lower to the `darkmatter-numberlike`/`-boolish`
  formats and are kept as written.
- User docs: the one rule list is `simplified-schema/docs/topics/conversion.md`
  "Type Coercion" (interfaces, actions, conversions, unions, containers, function
  binding, type errors, changes for existing documents); other pages link
  there. Change it there, not in a second copy.

## Tuples, functions, `|`, and categories

User docs: `simplified-schema/docs/topics/language/types.md` (Tuples),
`language/unions.md` (The `|` Operator and Grouping; Function Signatures), and
`language/schema-documents.md` (Categories).

- `grammar::parse_type_definition` reads a `|` union into the same
  `PropertyDef::Union` the YAML list produces; `parse_type_expr` is the
  one-atom form and rejects a union. `[]` binds tighter than `|`.
- `TypeExpr::Tuple(TupleType)` lowers to `prefixItems`/`minItems`/`items`;
  positions get no optional-null wrapper. `TypeExpr::Function` is
  description-only: `to_json_schema` fails on it with the property path, which
  is the one choke point keeping functions out of document schemas (the
  resolver inlines references first). Never emit JSON for a function.
- `Constraint::Category` lowers to `x-darkmatter-category`; the envelope's
  (informal or tagged) `categories:` list (`StandaloneSchemaDocument::categories`)
  limits names. Duplicate overloads are judged by
  `signature::duplicate_overload` over canonical binding contracts.
- Numbers in schema metadata go through `simplified_schema::numeric` admission; an
  inexact whole number, infinity, or underflow is a grammar error.

## Special types

- `literal(value)` lowers to JSON Schema `const`. Bare YAML bool/number values
  are typed; quoted values are strings; bare null is rejected. Only `required`
  and an equal default are allowed.
- `expression` is a parse-only string format. Native bool/number values coerce
  to strings, but no expression is evaluated.
- `yaml` and `json` accept string or native structured values and validate the
  encoded content format.
- Core types (`unknown`, `null`, `alphanumeric`, `shell`): see
  [Core types](#core-types-unknown-null-alphanumeric-shell).
- `type-definition` validates one property definition.
- `schema` validates one complete `$schema` declaration.
- `eager` is universal timing metadata and never controls presence. Ordinary
  schema preparation retains the existing `file` existence check, while phase
  validation stays passive; `file(eager)[]` owns item validity and
  `file[](eager)` owns the array property's validation timing. Declare
  `required` independently when the property must exist.

The meta-types delegate to the same passive parser used by authoring and DMLS.
They do not perform imports, I/O, matching side effects, or rewrites.

## Core types (`unknown`, `null`, `alphanumeric`, `shell`)

User docs: `simplified-schema/docs/topics/language/types.md` (`unknown` and
`null`; Null-Admitting Properties; Alphanumeric Strings; Shell Commands) and
`language/subtyping.md` (Subtype Relation). All four are built-in keywords, so a same-named local type
needs `@this`.

- `SimplifiedType::Unknown` is canonical; `any` parses to it
  (`SimplifiedType::aliases()`), and serialization, `md schema about`
  (`alias: any`), and DMLS say `unknown`. It lowers to `{}`, never coerces,
  and keeps nested nulls. An undeclared expression variable is unknown-typed;
  call checking assigns an unknown argument category 4 (a warning only under
  DMLS `expressions.strict`), rather than rejecting it as proven incompatible.
  Runtime binding still validates its actual value.
- `null` lowers to `{"type":"null"}`. YAML null scalars (`null`/`Null`/`NULL`/
  `~`, empty value, empty item) and the string `"null"` spell it at property,
  union-arm, nested, and named positions; a quoted `""` is still "expected a
  type name". Root `$schema: null`, a null root-union arm, and `literal(null)`
  stay errors. A non-null `default` is a `Grammar` error ranged on the
  argument (the converter backstops a use-site default on a `null` named
  type).
- **Effective presence** is one calculation: `PropertyDef::is_required` /
  `PropertyAtom::is_required` = a `required` marker (written, inherited,
  hoisted, or after `[]`). It asks only whether the key is written (or a
  default supplies it); `admits_null()` (a non-array `null`/`unknown` or a
  non-array union with such an arm, on resolved input) is independent and
  decides only whether a written `null` satisfies the type, so
  `null(required)` and `[number(required), null]` are required. Lowering,
  trigger matching and the vacuous-arm lint, phase projection, completion,
  DMLS, and Claudine all read it; never re-derive presence from the raw
  marker (`marks_required` is crate-private), and never let null admission
  cancel it. `unknown[](required)` /
  `null[](required)` still require the list; a nullable child leaves its
  parent's presence alone. Raw JSON Schema keeps its authored `required`.
- Root unions are inclusive (`anyOf`, one or more arms); XOR is written with
  `key: null` in each arm.
- `alphanumeric` (`simplified/alphanumeric.rs`): `AlphanumericOption` (nine,
  table order), `AlphanumericOptions` (`canonical()`, `keywords()`,
  `allowed_characters()`, `first_characters()`, `forbids_double_period()`,
  `accepts()`, `pattern()`), `AsciiCharSet` (with `Display` for hover).
  Options ride in `Constraint::Options` before `;`; read the canonical set via
  `PropertyAtom::alphanumeric_options()`, never from display strings. Lowering:
  `string` + canonical linear-time `pattern` (user patterns and `not-empty`
  as further `allOf` entries) + `x-darkmatter-type` /
  `x-darkmatter-options`. The JSON translator maps
  `x-darkmatter-type: alphanumeric` to `TextShape { scalar_text: false }`, so
  numbers and booleans stay mismatches (other union arms keep their
  conversion). `default`/`suggest` values must
  validate, without coercion, or the load fails; other types' suggestions
  stay lint-only. `md schema validate` assignments force a string for a
  top-level `alphanumeric` (`assignment.rs::atom_prefers_string`), so
  `slug=123` is the text `123`.
- `shell` lowers to `format: darkmatter-shell` (registered and asserted by
  every validator builder, including the expression catalog's): non-blank
  text, no syntax check, passive. Constraints, scalar coercion, defaults, and
  pending deferral mirror `expression`. Exported-schema consumers must
  enforce the format. Excluding `shell` from an action union is authoring
  validation only; Claudine's runtime `initialize` shell ban stays.
- `is_subtype(a, b)` (`simplified/subtype.rs`) is the one structural
  relation, passive over resolved atoms: identical identity (type, canonical
  options, enum member set, literal value, structural inline objects/unions)
  is a subtype; `alphanumeric` compares character sets and the `..` ban;
  always-text types are subtypes of `string`; a `literal` is a subtype of its
  own family and a string literal of an `enum` listing it (`literal(4)` is
  not one of `enum('4')`); `enum` subsets; a non-array union arm by arm on
  either side, order-free. Everything else, including unresolved references,
  `unknown`, `null`, and arrays against other arrays, is not. Constraints and
  presence are ignored, so an optional atom is never a presence check.
  `is_definition_subtype` lifts it to whole `PropertyDef`s.

## Suggestions and DMLS

`suggest(...)` attaches advisory completion candidates without changing
validation. `lint_suggestions()` reports malformed or misplaced suggestions;
`suggestions_for_path()` supplies structured completion items. A property has
at most one `suggest(...)` (across union atoms too); its candidates are linted
against the property's effective union at their insertion site (scalar or
element), so any accepting alternative keeps a candidate. `content_policy`
completion offers all seven rules stored on the `Evergreen` arm. Never isolate
the storing atom when linting (`suggestions_for_def` and `alternatives_for_def`
lint the whole definition).
DMLS validates with `PendingPolicy::Defer`, so it reports nothing for a
`{{ … }}` value, unless the span is malformed (`{{ 1 + }}`): that problem
stands, as it does for `md schema validate` and Claudine's launch verdict.

Literal discriminants use one presentation-neutral union-arm selector shared
by library validation and DMLS. Expression-typed values enable expression
completion, hover, and classified expression diagnostics.

Source spans come from one locator in `simplified/source.rs` with two
grammars. Strict (schema documents) and tolerant (frontmatter) share
indentless sequences, plain scalars continued onto more-indented lines,
literal/folded block scalars, quoted scalars and flow collections that cross
line breaks, empty values, and YAML comments. Both recognize YAML node
properties and aliases on values and sequence items.
Strict fails unless every non-comment line belongs to the value, and
checks each decoded scalar against `serde_yaml_ng` before projecting. A
source-aware slice must start at a line boundary (indentation included) or be
dedented, because indentation decides where a continuation ends; DMLS widens
mid-line value spans with `overlay::frontmatter::line_aligned_span`. Never add
a third locator. The authored boundary is documented in
`simplified-schema/docs/topics/language/types.md` (Source-Aware Presentation
Boundary).

Definition failures are located, never guessed (user-facing reference:
`simplified-schema/docs/topics/diagnostics.md` § Source-Aware Parsing and
Located Failures, and `darkmatter/dmls/docs/diagnostics.md` § Ranging). The shared parser
(`simplified/mod.rs`, crate-private `DefinitionFailure`) records the
`SchemaSourcePath` of the node it rejected: property keys literally, sequence
members and root-union arms by index, `$constraints` entries by key, and
cross-arm checks at the arm that introduced the violation
(`second_suggestion_span` and `signature::duplicate_overload` retain both arm indices).
`parse_property_definition_with_source` and
`parse_schema_declaration_with_source` return `LocatedDefinitionFailure`
(`path`, boxed `error`, `authored_span`, `value_span`, document bytes with
`source_offset` applied once); `locate_standalone_definition_failure(source)`
does the same for a standalone document, prefixing `types`/`$schema`, sharing
`standalone::recognize_standalone` with the classifier, and returning `None`
for outer envelope and declaration-shape failures (any failure path without a
property segment). Projection follows the path through the strict located
tree in lockstep with the parsed YAML and projects a grammar span only through
a scalar whose decoded text equals the rejected string. An alias stops the
walk and supplies its own token as the range. A mismatch or unsupported
presentation leaves the range `None` and keeps the error. A projection-only failure after a successful parse is the
projection error at the root path. Source-free parsers discard the path.

A failure with two locations carries them structurally, never as offsets in
message text: `SchemaError::Grammar.related: Vec<GrammarRelated>` (span in
the same text, or `arm: Some(i)` for another option of a YAML-sequence
union), projected by the same path into `LocatedDefinitionFailure.related`.
Narrowing overload problems carry `NarrowsProblem.related` (the other
overload; its span is `None` for an overload without a clause, which the
grammar fills from `Parser::arm_spans` and the YAML-list parser from the
option's scalar). Registration's text path keeps them on
`RegistrationError::Grammar`; the programmatic path has no text and gives
`InvalidFact.overloads` instead; `HostCatalogError::span()/related()` are
located in the catalog source. A standalone file's payload failure is a
`SchemaError::SchemaDocument` whose message repeats the cause and which keeps
the typed cause (`source`) and its byte `span` in that file; when the text
does not parse, its `parser_message` quotes the parser alone, which
`user_events/document_schema.rs` sends as `schema/malformed`
(`schema_document`) `detail.parser_message`. A `SchemaError::Convert` with
`cause: Some(ConvertCause::FunctionType)` sends `cause: function_type`; read
these typed fields, never the message. Callable-catalog
conflicts use `SchemaError::CallableCatalog` with both authored spans, including
when comparison resolves local helper types. DMLS locates other standalone
payload failures with secondary locations while assembling
`overlay::file_failures`, keyed by the path in the error. Diagnostics read
`DocumentOverlay::file_failures` without file I/O or parsing.

`decode_plain_scalar_node` (`yaml_scalar.rs`) is `decode_scalar_node`
restricted to plain scalars (same-line tags/anchors skipped; quoted, block,
flow, alias, comment, empty, and later-line-property values are `None`, and
so is a value whose start is a line break: content on later lines is another
node); use it, not a prefix blacklist, to recognize a continuable plain
holder. `decode_scalar_node_prefix` (`yaml_scalar.rs`) is the editor's
reader of a holder in any presentation (plain, quoted even before the closing
quote, literal, folded) up to the cursor; DMLS's `continued_scalar_cursor`
(type definitions) and `composition_value` (`$extends` scalars and block
items) both use it, the latter before the standalone-model fallback so a
continued `$extends` never reaches ordinary type keywords. It also picks the
holder: DMLS's `scalar_holders` takes the outermost earlier candidate line
whose scalar reaches the cursor, so a `key:`, `- `, or `#` line inside a
quoted or block scalar is content, never a mapping entry, item, or comment
(`line_cursor`, `composition_value`, `continued_value_anchor`, and ordinary
`schema_completion` all ask it before reading the line's own key).
`locate_type_definition_cursor_in_scalar` /
`locate_schema_declaration_cursor_in_scalar` /
`locate_composition_operand_cursor_in_scalar` (`cursor.rs`) read a completion
cursor through either decoded map, so anchors and tags stay outside the edited
token; a cursor is accepted inside the scalar, at its end, or after trailing
spaces/tabs on its last line, and nowhere else.

DMLS consumes located failures, never guesses (`dmls/src/diagnostics/frontmatter.rs`):
standalone definitions use `locate_standalone_definition_failure`; inline
`$schema` prepare errors and `schema`/`type-definition` meta-typed values use
the source-aware parsers on the value re-parsed in place (first line padded
with spaces, `source_offset` = line start). Range order: `authored_span`,
`value_span`, the deepest frontmatter entry along the path's leading property
keys, then the old fallback. Meta-type union acceptance stays with the
source-free parsers; the source-aware call only locates the reported error
(matched by message), and a `schema` failure with no property segment keeps
the whole value. A referenced file's failure is never projected into the
buffer. Conflict related information is `` `<excerpt>` is declared here ``
(`` … is the effective constraint from this declaration `` for every scheme
participant); an empty `Options` participant with no constraint span relates
its origin's `Definition` span.

Conflict messages render each participant with
`Constraint::diagnostic_excerpt()` (`serialize.rs`): `to_schema_text(None)`
with controls escaped (`\n`, `\t`, `\u{1b}`), then cut to 160 Unicode
scalars including `…`. `Display` and `StatusBlock` both use it inside a code
span; DMLS related information must use it too. Options render as canonical
`alphanumeric(...)`/bare `alphanumeric`; string defaults that read as a
number, `true`, `false`, or `null` are quoted; compound defaults render as
compact JSON (diagnostic only, not grammar).

## Testing

For grammar or schema changes, cover:

- Native and quoted YAML representations.
- Missing, explicit null, valid, malformed, and boundary values.
- Passive parsing across every shipped schema and trigger artifact.
- An end-to-end `md schema` or normal compose invocation using the real shipped
  artifact.
- Imported dependency/cycle errors and source spans.
- Read/write/read repetition when composition persists normalized values.

A change to the language itself is tested in the library first (`just test` and
`just doctest` in `simplified-schema/`; see the `simplified-schema` skill),
then through Darkmatter's consumers. A Darkmatter item named like a
library-owned one fails `lib/tests/l1/schema_language_ownership_guard.rs`.

## Schema roots and `$path` triggers

- `SchemaRoots::for_document(&ctx)` (`simplified_schema::roots`, library
  `roots.rs`) is the one root list:
  `SCHEMAS_DIR`, package, package area, `base_dir()`, `~/schemas` (reorder
  only the `candidates` array; `SchemaRootKind` variants follow it). When
  `SCHEMAS_DIR` aliases a repository `schemas/` folder, the `SchemasDir` root
  searches it (tree-root pattern base) and the later kind is
  `Duplicate { of: SchemasDir }`. Each root has a
  `SchemaRootState` (`Searched`, `Absent`, `Duplicate { of }`,
  `NotApplicable`, `Invalid`). `md schema triggers` prints exactly these
  states; DMLS and `md` share them through Darkmatter's
  `schemas::triggers::scan(&ctx)` (the library's `scan(&ctx, sources)` with
  `SHIPPED_SOURCES`; DMLS calls `scan_with_source`, the same scan over its cached root contents;
  `enumerate_root_files` is the one root listing). DMLS prepares workspace
  registries at startup and serves them from memory until an input changes;
  see [dmls.md](dmls.md) and `darkmatter/docs/lsp/indexing.md`.
- `for_document` is fallible: only `NotFound`/`NotADirectory` (and the
  package/area/tree symlink policy) make a root `Absent`. Any other metadata
  failure (e.g. `PermissionDenied` on an ancestor) is `SchemaError::Io`
  naming the folder, so `scan` never installs a registry missing that root
  and bare-name lookup never falls through to a less local root. DMLS turns
  that `Io` scan error into `SchemaOutcome::Failed` instead of keeping its
  last-good registry (last-good is only for whole-scan failures such as a
  case-fold collision; a skipped trigger installs the valid subset).
- `parse_trigger_envelope_from_str` is the one envelope classifier (discovery,
  embedded bundles, DMLS authoring, payload-cycle checks); never add a
  caller-side pre-check. Unparseable YAML is `Ok(None)` unless a provable
  column-0 `kind: schema-trigger` (or renamed `trigger-schema`) line claims it (`claims_envelope` skips lines
  inside multi-line quoted or block scalars and open flow collections), then
  `SchemaError::TriggerEnvelopeYaml { message, line, column }` (column in
  characters, BOM excluded) with a YAML hint; `TriggerMatch` stays for
  grammar and shape errors. Discovery records either as the cause of an
  `InvalidTriggerFinding` (below), never an `Err`. A malformed flow mapping is therefore unclaimed. BOM and
  CRLF are normalized before parsing (libyaml rejects BOM + CRLF as two
  documents). Tests: `lib/tests/l1/trigger_envelope_claim.rs`.
- Discovery **recovers per trigger** (`triggers/finding.rs`,
  `discovery.rs::scan_with_source`): an invalid envelope, or a payload that
  fails to resolve, import, merge, or compile, is left out of
  `TriggerRegistry::triggers` and recorded as an `InvalidTriggerFinding` on
  `TriggerRegistry::findings` / `DarkmatterSchemas::discovery_findings()`
  (discovery order; the first cause; `identity()` = normalized path or
  `(bundle, name)`; code `SCHEMA_INVALID_TRIGGER_CODE` =
  the typed cause classification, warning). A skipped file keeps its name
  claimed, so shadowing is unchanged. Only infrastructure failures stay
  `Err`: an unenumerable root, an enumerated file that cannot be read, a
  case-fold collision, a bundle structure error. The library never prints a
  finding: `ValidationReport::trigger_findings`, `CleanSchemaContext::
  discovery_findings`/`SchemaCleanAnalysis::trigger_findings`, and compose
  (`ComposeWarning::from_invalid_trigger`, added in `prepare_document` before
  any effect, then `stop_if_blocked`, so `--deny` stops it) carry them.
  `enforce_compiles` (`assemble.rs`) compiles every payload's structural
  validator through `SHARED_VALIDATOR_CACHE` (`TriggerPayloadCompile`). A
  failed payload keeps its observations through `resolve::observed::collect`
  (files read, locations probed), which `dependencies()` /
  `searched_locations()` report so a repair or creation refreshes.
  Provenance: `finding.rs::related_path` classifies every `SchemaError`
  variant (no wildcard) into `cause_path`, compared with the trigger on
  canonical forms but kept in the cause's own spelling; a file payload's
  gate errors (`TriggerPayloadNotMergeable`/`TriggerPayloadCompile`
  `payload_path`) take `ResolvedSchema::origin.file()`, the last file of an
  alias chain. `from_invalid_trigger` fills `ComposeWarning::diagnostic`
  with the trigger file at `position()` (source-free otherwise and for
  embedded), which a data output prints. The
  passive parsers (`parse_trigger_envelope_from_str`, `resolve_trigger_payload`)
  stay strict. `file_claims_trigger_envelope` counts a malformed claimed
  envelope as a trigger file, so an authored `$schema` naming a skipped
  trigger still fails with `TriggerSchemaReferenced`. Tests:
  `tests/l1/trigger_discovery_recovery.rs`,
  `compose/tests/invalid_triggers.rs`. User docs:
  `darkmatter/docs/topics/schemas/schema-triggers.md` (Invalid discovered
  triggers; per-command delivery, `--deny`, repair refresh).
- The `md` commands other than compose deliver findings through
  `cli/src/commands/trigger_findings.rs`: `emit_warnings` (stderr `Status`
  warning rows, as compose prints them), `FindingRow` (`{source, code, path,
  message}`, `path` null for embedded), and `DeliveredFindings` (one warning
  per `identity()` per invocation; `schema validate` attaches a shared
  trigger to the first file). `schema validate --output json` puts rows
  first in a record's `warnings` on any outcome; `schema triggers` (no
  report mode) writes the warning rows to stderr and lists only each
  source and code in its stdout "Skipped invalid triggers" section; `md clean` reads
  `CleanResult::trigger_findings` (stderr, or a data output's top-level
  `warnings`), and a schema failure carries them on
  `FrontmatterRepairError::Schema { trigger_findings, .. }`, which
  `clean.rs::CleanFailure` hands back so the caller prints them on stderr
  or, in a data output, in `clean_schema_failure_report`'s v1 value. Ordinary
  `md compose` prints a failed run's trigger warnings before its error
  (`report_failure_trigger_warnings`), except the ones a `--deny` block
  already shows. Tests: `cli/tests/l1/invalid_trigger_warnings.rs`.
- Claudine carries findings in an invocation-scoped
  `composition::TriggerFindings` record (`InvocationContext::trigger_findings`;
  one entry per `identity()`, first cause, discovery order, a delivery
  cursor). `load_effective_schema` records discovery's findings before the
  authored `$schema` resolves, so every preliminary check (`pre_validate_*`,
  `drop_invalid_optionals`, status reports, the launch schema, retry legs)
  takes the record and never turns a finding into a `CompositionError`;
  preparation records compose-report warnings through
  `ComposeWarning::invalid_trigger_source()`. The CLI shows each once:
  `emit_compose_warnings` drains the record (loops and retries rediscover
  silently), and `TriggerWarningDrain` drains the rest when the invocation
  returns, ahead of the error `main` renders. A `prep` target is its own
  invocation. Tests: Claudine `lib/tests/l1/invalid_trigger_findings.rs`,
  `cli/tests/l1/invalid_trigger_warnings.rs`.
- `ctx` must be the checked document's context (compose's
  `source_file_resolution_context`, the CLI's `request.document_context`,
  DMLS's per-document derivation). The registry keeps that context and
  `evaluate_registry(registry, fm, Some(path))` judges `$path` in it.
- Discovery still runs only inside a repository (`md`) or a workspace folder
  (DMLS); the roots do not decide that gate.
- `PathGlobs::new` compiles one single-pattern `GlobReference` per `$path`
  pattern (negation kept beside it). Bare and `./` patterns are judged from
  the trigger's `LoadedTrigger::pattern_cwd` (the folder holding its
  `schemas/`, or the document's `base_dir()` for `SCHEMAS_DIR`/home
  triggers); `&`, `^`, `~`, absolute from the document's own context. `@`,
  `vault:`, `%`, and `{{` anywhere are `TriggerMatch` definition errors naming
  the pattern.
- Embedded trigger bundles (`simplified_schema::embedded::EmbeddedSchemaBundle`):
  a host registers `(file name, &'static str)` pairs with
  `DarkmatterSchemas::with_embedded_trigger_bundle` (or
  `triggers::scan_with_embedded`); they are appended after the five roots,
  and a bundle file is skipped when any root enumerated a file of that name
  (the registry's private `claimed_names`). Bundle documents are keyed
  `{bundle}/{name}`; `NamespaceSource::Embedded { documents, bundle }`
  confines imports with `embedded::resolve_bundle_path`. Identity is
  `TriggerSource::{File, Embedded { bundle, name }}`; an invalid bundle
  trigger is a finding whose source is `Embedded` (never a file path, link,
  or watch) and still claims its name from later bundles. `SchemaOrigin { kind, source: Option<SchemaSourceId> }`:
  read `file()` (real files only; DMLS links only `ReferencedFile` through
  it) or `trigger_source()`. Embedded triggers add no dependency edges.
  Tests: `tests/l1/schema_embedded_trigger_bundles.rs` (incl. the envelope
  input matrix for block YAML and JSON syntax).
- Shipped artifacts: the baseline, global catalog, `Name@darkmatter:` tables,
  kind definitions, and function/effect catalogs load from
  `lib/generated/shipped.json` (`schemas/shipped.rs`, owner `darkmatter`,
  built over Simplified Schema's; one lazily decoded section per payload
  member; a refused artifact or section falls back per item to text; wire
  version 2 omits default `PropertyAtom` fields, see the shared
  `simplified-schema/docs/topics/shipped-artifacts.md`). A
  host bundle attaches its prepared form with
  `EmbeddedSchemaBundle::with_prepared` (`triggers/prepared.rs`): consulted
  only after filename selection, only when bundle name and every file's
  bytes match; served entries reparse the envelope and skip payload
  resolution and the merge/compile checks. After editing
  `darkmatter/registration/`, Content Policy's editor schema, or preparation
  code, run the root `just shipped-schemas` (regenerates Simplified
  Schema's, Darkmatter's, and Claudine's artifacts; replaces none unless all
  generate); a code-only change to what Darkmatter prepares bumps
  `shipped::PREPARATION_REVISION`. Tests: `tests/l1/shipped_artifacts.rs`
  (`shipped_artifact_is_fresh`), `tests/l1/prepared_trigger_bundles.rs`.
  User docs: `docs/topics/schemas/definition.md` ("The Shipped Artifact",
  "Prepared bundles").
- Large host payloads (Claudine's resolves to about 1.4 MB, its recursive
  families stored once in `$defs`) are kept affordable by
  process-wide memos, each holding its inputs alive and keyed by `Arc`
  identity (plus value equality for small authored schemas): embedded
  trigger loads (`discovery.rs::load_embedded_trigger`, successes only; a
  bundle served from an accepted prepared form skips resolution entirely),
  trigger merges and document schemas with or without the baseline
  (`mod.rs::merged_trigger_schema`, so an unchanged schema keeps one `Arc`
  and its layered identity), phase schemas (`phase_json_schema`), and
  wrapped root-union arms (`wrapped_root_arms`). Import namespaces are
  parsed once per file revision (`resolve.rs::load_named_types`, keyed by
  path and a hash of the bytes read on every use) and once per shipped
  partial. Payload and layer JSON are `Arc<Value>`; a lone trigger layer is
  shared, never cloned. `ValidatorCache` compiles a schema that names no
  `darkmatter-file*` format and no `x-darkmatter-match` once for every
  context (structural slot), and conversion reuses that validator
  (`ConversionPlan::validator`); a root union compiles only its arms
  (`CompiledValidators::RootUnion`, so `EffectiveSchema::validator()` is
  `None` for it). A raw root with `unevaluatedProperties`/`unevaluatedItems`
  keeps its `anyOf` (plus a trailing `true`) in every wrapped arm
  (`validate::wrap_arm_as_root_schema`), so those keywords see every
  accepting arm's evaluations; never drop the alternatives there. Coercion skips validating union arms when no arm changes
  the value. Lowering builds nested fragments by moving them
  (`convert.rs::any_of_value`), never `json!` with an interpolated `Value`,
  which re-serializes the subtree. Every trigger payload is still resolved
  and lowered at discovery, matched or not, because its load errors are
  reported there (`tests/l1/trigger_payload_load_errors.rs`). Do not
  reintroduce a per-call clone, serialization, or uncached compile of an
  effective schema.
- A test fixture for roots builds its context with `build_resolution_context`
  from a `RequestSnapshot` carrying a fixture home and env, never
  `FileResolutionContext::new` (ambient `HOME` would add a real `~/schemas`).
  `md` child processes scrub `SCHEMAS_DIR`; declare it with
  `application_input("SCHEMAS_DIR", ..)`. A DMLS fixture whose triggers live
  in the workspace `schemas/` must be a repository: outside one, a
  document's tree root is its own folder.

## Authored global catalog

`darkmatter/registration/{fm,ctx,current,env,err,timing}.yaml` declare the
built-in globals, one `kind: namespace-schema` file each, importing from the
types-only `partials/`. `schemas/builtin_namespaces.rs` assembles them
(`GlobalCatalog::from_namespace_sources`, identity `darkmatter:globals`), each
declaration keeping its authored position (`GlobalDeclaration::provenance`,
which DMLS links to). `env` alone may be `$schema: {}`. Darkmatter declares
these names; host registration refuses them, apart from `current` with
`extend: true`. `schemas/catalog.rs` also reads a caller's aggregate catalog
file (`kind: schema`, a `$schema` mapping of the six names). Both are strict
(`CatalogError { catalog, field, position, reason }`; `DARKMATTER_GLOBALS`): every global
required, null/empty/wrong kinds rejected, the base `current` must equal
`ctx` (a host's additions live only in its extension, below, so `current`
is `ctx` plus those members and `ctx` is never extended),
duplicate keys and trailing YAML are errors. The `ctx.*` descriptors project
its `ctx`; `err` and `timing` members equal the runtime
`LifecycleErrorInfo`/`LifecycleTiming` values. Only explicit registration
(`GlobalCatalog`) makes a catalog the baseline or a host's globals; a
document `$schema` naming one is an ordinary tagged schema whose globals
become optional document properties (no catalog-specific refusal).
Hosts declare their own globals in a catalog of the same format
(Claudine: one `kind: namespace-schema` file per global in
`claudine/registration/`, prepared with `namespaces::prepare_catalog` over the
embedded inventory and checked against the host's requirements). A namespace
file with `extend: true` is not a global: `prepare_catalog` routes it to
`prepare_extension` (exact `current` only; plain `current` refused with an
`extend: true` hint; root composition, pattern keys, built-in collisions, and
a second extension refused as `NamespaceRefusal`s by `duplicate_extensions`)
and stores it as `GlobalCatalog::current_extension()`, never in `globals`, so
the `catalog_hash` digest map is unchanged in form. `current_members()`/
`current_member()` iterate built-in then extension (`CurrentMemberOrigin`);
`check_current_extension` is the shared invariant. The shipped record's
`current_extension` field is always written (`null` without one):
`GlobalCatalog::from_record` (built-in catalogs) refuses a non-null one,
`from_host_record` (Claudine's `shipped.rs::accept_globals`) accepts it.
Every declaration record also always writes `categories`
(`GlobalDeclaration::categories()`: the namespace file's `categories:` list,
line and column in that file; `null` without one). Both readers admit a stored
list with `catalog::admit_categories` (nonempty, trimmed unique names,
nonblank descriptions, positive coordinates, and every annotation the
definition reaches named, walked by
`simplified_schema::resolve::visit_category_annotations`). The built-in `ctx`
must list categories and give each direct member exactly one on its own atom
(`builtin_namespaces::category_verdict`, applied at source assembly at the
member's key and in `shipped.rs::accept_catalog` before `current` is
compared); `context::context_variable_groups()` is the report view of it.
`current.yaml` imports the same `context` type (same members) but carries no
`categories:` list; categories are display-only and never change capture
groups. A namespace's failures are events (`schema/unknown`
`undeclared_category` with `category`/`property`/`namespace_file`,
`schema/conflict` `duplicate_category`, `schema/malformed`
`blank_category_name`/`blank_category_description`), located at the
annotation in the file that wrote it with the `categories:` list as related.
DMLS hovers and completes host globals from the
selected registered host's namespace catalog (`RegisteredHostProfile::globals`),
treating each as `ExecutionDependent` (DMLS cannot know loop/group
membership); schema roots are never searched for a host catalog. Inside an
md event's stack DMLS uses that event's registry `BindingView`
(`dmls/src/overlay/event_views.rs`), so `err` where the event has none is
`interpolate/not-allowed`.

- **`function(...)` narrowing clause.** `narrows(param: T; true-implies |
  true-iff | false-implies)` (or presence-only `narrows(param; kind)`, which
  lowers to `FactType::NonNull`) is an optional, at-most-one clause after
  `returns(...)`; it is description-only and a document schema reaching it
  fails to load. Validation lives with the signature grammar
  (`simplified/signature.rs`): boolean returns, a declared non-rest parameter,
  a self-contained single-type target (no union or named reference), `true-iff`
  only for `null` and bare families, and all overloads agreeing. Docs:
  `simplified-schema/docs/topics/language/unions.md#narrowing-facts`.
