---
name: simplified-schema
description: Expert knowledge for the simplified-schema Rust library, the home of the SimplifiedSchema language (compact YAML type strings such as `name: string(required)`, `age: number(min(0))`) extracted from Darkmatter. Use when working in the `simplified-schema/` package area; using `SimplifiedSchema`, `SchemaSource`, `SchemaRoot`, `SchemaShape`, `PropertyDef`, `Prepared`, `validate_strict`, `validate_soft`, `ValidationSuccess`, `ValidationFailure`, `AppliedDefault`, `DefaultPlan`, `prepare_defaults`, `ConflictingDefaults`, or `SchemaError`; required properties with a `default(...)`; writing, parsing, or lowering SimplifiedSchema type strings to JSON Schema; schema layering (`layer_under`, `layer_over`, `merge_baseline`); conversion and coercion (`coercion`, `coerce`); named-type imports (`Name@file`, `Name@this`, recursive and shared types); object composition (`...name` spreads, `$extends`, `ObjectComposition`, `InvalidCompositionTarget`); `PropertyPath`, `set_at`, `remove_at`, `RemovalPlan`, or `SetterValue`; `required` presence versus null admission, `not-empty` (and the removed `non-null`), closed roots, `schema(mapping)` / `property(...)` / `forms(...)` / `declared-required` / `container` declaration options, `denotes_container`, `located_failures`, or `claimed_values`; standalone schema documents; namespace schemas (`kind: namespace-schema`); callable catalogs (`kind: expression-schema`, `kind: mutation-schema`, `NotSchemaReason::CallableCatalog`, `SchemaError::CallableCatalog`); trigger and library `name` labels; bundle resolution (`resolve::bundle`); schema triggers (`kind: schema-trigger`, `simplified_schema::triggers`, `TriggerRegistry`, `scan`, `scan_with_source`, `EmbeddedSchemaBundle`, `prepare_trigger_bundle`), schema roots (`SchemaRoots`, `SCHEMAS_DIR`), or whole YAML documents selected by `kind` (`yaml_documents`, `KindRegistry`, `KindHost`, `LoadedYamlDocument`, kind checks); deciding whether schema code belongs in the library or in Darkmatter; fixing a failing schema ownership, dependency-direction, or context-construction guard; or adding the simplified-schema dependency.
last_updated: 2026-11-23T00:00:00Z
---

# simplified-schema

The SimplifiedSchema language as a standalone crate (`simplified-schema/lib`,
imported as `simplified_schema`). It parses, resolves, converts, validates, and
lowers schemas to Draft 2020-12 JSON Schema, and has no dependency on any
Markdown host. Darkmatter, its CLI, DMLS, Claudine, and Messenger (`research`
feature) depend on it directly.

## Library or Darkmatter?

| Lives in `simplified-schema/lib/src/` | Stays in `darkmatter/lib/src/markdown/schemas/` |
|---|---|
| AST and grammar (`simplified/`: `SchemaRoot`, `SchemaShape`, `PropertyDef`, `PropertyAtom`, `TypeExpr`, `DefinitionTable`) | `DarkmatterSchemas`, `EffectiveSchema`, `ValidationOptions`, `PendingPolicy` (`mod.rs`) |
| Named-type resolution, cycles, use-site merges, `merge_baseline` (`resolve.rs`, `resolve/`) | The shipped baseline and global catalog (`catalog.rs`, `embedded.rs::SHIPPED_SOURCES`) |
| JSON Schema lowering, subtyping, queries, serialization | Darkmatter's shipped artifact (`shipped.rs`), including the prepared kind definitions it records (`kind_definitions`) |
| Conversion engine (`coercion/`, `coerce.rs`), numeric model (`numeric.rs`) | Pending classification (`coerce.rs::nested_templates`) and eager-file rewrite (`rewrite.rs`) |
| Validators, formats, `x-darkmatter-*` keywords (`validate.rs`, `format.rs`, `file_match.rs`) | `ProblemPositions` (`positions.rs`), completion over an `EffectiveSchema` |
| `SchemaError`, `ValidationProblem`, `SchemaPhase`, `SchemaOrigin`, `ValidationTimings` | `md schema` CLI, compose integration, DMLS projection |
| Dotted paths and their pure edits (`property_path.rs`), the command-line value reader (`setter_value.rs`) | Which document and schema a path or value applies to; the nested text editor (`markdown/hash/path_edit.rs`); setter plans (`compose/setters.rs`) |
| Passive expression syntax (`expression/`), literal-token codec (`pending.rs`) | Expression evaluation and the function registry |
| The `SimplifiedSchema` facade object (`schema/`) | `schemas::resolve` wrappers that pass `SHIPPED_SOURCES` so `Name@darkmatter:<stem>` resolves |
| Schema roots (`roots.rs`), triggers (`triggers/`: grammar, envelope, lint, matcher, discovery, assembly, prepared bundles, findings, and the identifying-trigger proof `identify.rs::{admit_identifying_trigger, identifies}` host registration uses), `EmbeddedSchemaBundle` (`embedded.rs`), the trigger definition (`schemas/schema-trigger.yaml`) | Layering matched trigger payloads into an `EffectiveSchema`; the `triggers.rs` wrappers (`scan`, `scan_with_embedded`, `scan_with_source`, `prepare_trigger_bundle`) that add `SHIPPED_SOURCES` |
| Whole YAML documents (`yaml_documents/`): the loader, `KindRegistry`, selection, kind checks (including strict envelope admission and syntax-only checks for `expression-schema` and `mutation-schema`, plus `NotSchemaReason::CallableCatalog` privacy) | The adapter (`yaml_documents/mod.rs`): `kind_host()`, `shipped_kind_registry()`, `YamlContract`, `YamlValidation`, `Route`, and callable catalog semantic validation (`validate_callable_catalog`) |

Rule of thumb: if it answers "what does this schema text mean, and does this
value satisfy it?", or "which schema-kind documents exist for this context,
and which one does this document select?", it belongs in the library. If it answers "which schemas
apply to this Markdown document, and what do we do about it?", it is
Darkmatter policy. Darkmatter-side details: the `darkmatter` skill's
[schema.md](../darkmatter/schema.md).

## Core Principles

- **Content is never a path.** `SimplifiedSchema::try_from(&str)` reads
  document text (standalone schema YAML, Markdown with a frontmatter `$schema`,
  or raw JSON Schema), opens no file, and captures no context.
- **One capture.** Only a *raw* `SchemaSource` (a bare path or reference string)
  reads the process: `schema/capture.rs::request_context` takes cwd, home,
  env, and repository topology (`sniff`) once at factory entry. A host that
  already has a request context passes `SchemaSource::from(path).bound(ctx)`
  and nothing is captured.
- **Validation is passive.** Parsing, resolution of supplied text, conversion,
  lookup, and export perform no I/O beyond reading referenced schema files
  through the bound context. No expression is ever evaluated.
- **Strict never converts; soft converts a copy.** The input `Value` is never
  mutated; `ValidationSuccess::value` is `Cow::Borrowed` when accepted as
  written.
  A failed soft validation reports on a diagnostic copy
  (`coerce.rs::partial_copy`): converted siblings, failing values as written,
  and unexpected keys/tuple elements masked from the retry then put back.
- **A missing key and `null` are one value; `required` is presence only.**
  Defaults (required or not) fill missing or `null` values in a step of
  their own (`defaults::{DefaultPlan, prepare_defaults}`) before any
  validator judges the candidate; there is no "already valid" shortcut.
  Strict success stays `Cow::Borrowed` and lists `defaults`; soft applies
  them. Conflicting defaults fail at lowering/`Prepared::new`, never by arm
  at run time; the one exception is a key no schema names whose matching
  patterns/catch-alls disagree, a per-key `ConflictingDefaults` raised only
  when that key's default is needed (see [defaults.md](defaults.md)). Exported JSON Schema keeps `required`; `default` is only an
  annotation there. Never write a second defaulting walk in a host. Read
  [defaults.md](defaults.md) before touching presence, defaults, or
  `not-empty`.
- **Defaults keep their provenance.** Each `AppliedDefault` carries `pointer`
  (the `default` keyword's JSON Pointer in the lowered schema) and an `origin`
  a host fills. A problem the completed value still has at or below an
  inserted path (an eager file default with no target) is the default's:
  `defaults::attribute_problems` sets `ValidationProblem::default`, names it in
  the message, and clears line/column; a host judging its own completed
  candidate calls it too. Expansion inlines `Name@file` types without their
  file, so resolution records each imported default's declaring file in
  `ResolvedSchema::default_files` (`ImportEngine::default_files`, walked over
  the authored schema after expansion; a list's items keyed under
  `DEFAULT_FILES_ITEM`, a tuple position under its index, a pattern key under
  `<pattern::RE>` / `<string::RE>`);
  look a value path up with `resolve::default_file_at`, never `get`.
  Where union arms declare one path from different files, that table cannot
  choose: `ResolvedSchema::contested_defaults` (`resolve/default_origins.rs`)
  keeps each declaration with its arm's lowered schema, and
  `contested_default_at` picks the arm the completed value matches. Carry both
  tables wherever `default_files` travels. Claudine's registration artifact
  cannot record contested paths and refuses to generate one.
  Darkmatter's `EffectiveSchema` prefers it over the layer origin, and judges
  an eager default leaf as the file it selects from that file (union arms,
  `match()`, verdict; `EffectiveSchema::select_default_files`), keeping that
  file only where a selected eager `file` arm reaches the leaf
  (`rewrite::retain_selected_defaults`).
- **Raw shape translation reuses acyclic targets.** `json_shape.rs`
  translates each `$ref` target once per translation and reuses it
  (`Translator::translated`) when its body referred back to nothing outside
  itself (`lowest_frame`) and none of the targets it expanded is on the
  current path; a reuse charges the budget the first translation spent, so
  `REFERENCE_BUDGET` (131,072) truncates exactly where an uncached walk
  would. Every structured type being a `$ref` made the old 4,096 budget drop
  conversion for later properties of Claudine's sequence and task documents
  (`json_shape::tests::a_later_property_converts_after_an_earlier_one_expands_thousands_of_references`).
- **One failure flattening.** `ConversionError::located_failures()` /
  `coercion::locate_failures` (null arms dropped, an arm unreachable only on
  `NoConversion` at the union's path) serves annotation, `partial_copy`, and
  hosts; never re-implement it in Darkmatter.
- **One `{{ }}` closing rule.** `expression::scan` ends an expression at the
  quote- and brace-balanced `}}` only when that span parses and the legacy
  first-`}}` span does not (no parsing span ever changes). Editor cursor
  state comes from `scan::expression_region_at` (same lexical rules, no parse
  gate). Any other `{{`/`}}` end detector (`rfind("{{")`, a private depth
  scan) is a second rule: route it through these. Tests:
  `tests/l1/{expression_scanner,expression_regions,scanner_corpus}.rs`.
- **Object entries are fields or spreads, never merged.** `Expr::ObjectLiteral`
  holds `ObjectEntry::{Field { key, value }, Spread { operand }}` in written
  order (`SpannedObjectEntry` keeps the key, value, and operand spans; a
  spread's span is its operand's). The parser's duplicate check covers written
  keys only, across spreads. Every walker of object literals (lint,
  dependency, permission, and read scans, passive typing, editor support,
  `literal_to_json`) must visit spread operands too, including ones whose keys
  a later entry overwrites; `entry.value()` yields both. Only a walker that
  needs keys matches on `Field`. Syntax rules and host semantics:
  [Object literals and spread](../../../simplified-schema/docs/topics/expression-syntax.md#object-literals-and-spread).
  Tests: `parser::tests::object_spread`, `tests/l1/expression_syntax.rs`.
- **Object composition is authored, then assembled.** The parser records
  `SchemaShape::composition` (`Option<Box<ObjectComposition>>`: `Inline`
  spreads with their positions, or `Extends` scalar/sequence) and never
  merges. `resolve/composition.rs::ImportEngine::assemble` picks winners
  (last declaration per literal key and per `emitted_pattern_key`, first
  position kept), each keeping its declaring namespace and path, and every
  resolver walk reads those winners; the resolved shape has `composition:
  None`, and lowering refuses a shape that still has one. Export writes the
  authored form (`schema/export.rs`), and `$extends` is reserved only in
  `MappingMode::Object` (a `types` table is `Table`, and so is a
  `schema(mapping)` value, which is how envelope admission judges `types`:
  `format.rs::SchemaOptions::judge`, `triggers/matcher.rs::scalar_conforms`).
  Table mode refuses `$constraints` and pattern keys of its own
  (`simplified/mod.rs::parse_schema_shape`), and `parse_schema_table` /
  `parse_schema_table_with_source` are its public parsers (DMLS uses them for
  `schema(mapping)` values, `FrontmatterSchemaValue::table`).
  A composition hop never descends, so a spread/alias-only loop is `NonDescendingCycle`. Rules and
  errors: [Object Composition](../../../simplified-schema/docs/topics/language/objects-and-named-types.md#object-composition-name-and-extends).
  Tests: `tests/l1/{object_composition,object_composition_export}.rs`.
- **Templates are passive, resolution replays, and a template type is the
  pending type.** `{{ … }}` template constraints and template types parse
  without evaluating anything, every lowering entry fails with
  `SchemaError::UnresolvedSlots`, and only a host (`slots::SlotHost`) resolves
  them, with every read a returned definition causes judged by
  `SlotHost::template_reads`. Read [templates.md](templates.md) before
  touching `slots/`, `TypeExpr::Slot`, or any `Constraint` reader.
- **Layering is atomic.** Each `layer_under` / `layer_over` commits completely
  or not at all, with whole-property replacement.
- **One implementation.** Darkmatter calls the library; it never redefines a
  library-owned item (see [build-and-guards.md](build-and-guards.md)).
- **The library sits below its hosts.** It never depends on Darkmatter, DMLS,
  Claudine, Content Policy, or any CLI, in any manifest table or source.
- **Host inputs are explicit.** Every entry point that resolves a trigger
  payload or prepares a kind definition takes the host's `ShippedSources`
  (`triggers::scan(context, sources)`, `scan_with_source(…, sources)`,
  `prepare_trigger_bundle(bundle, mode, sources)`, `TriggerRegistry::new`,
  `assemble::resolve_trigger_payload`); a kind registry takes a `KindHost { sources,
  shipped }` (`KindRegistry::build(context, source, scope, host)`,
  `from_filesystem(context, scope, host)`, `shipped_from(definitions)`).
  Never read a host's namespace from a global.

## Quick Reference

```rust
use serde_json::json;
use simplified_schema::SimplifiedSchema;

let schema = SimplifiedSchema::try_from("$schema:\n  name: string(required)\n  count: number\n")?;

let input = json!({ "name": "Ada", "count": "4" });
assert!(schema.validate_strict(&input).is_err());          // "4" is not a number as written
let accepted = schema.validate_soft(&input).unwrap();       // converted copy
assert!(accepted.is_modified());                          // converted or defaulted copy
assert_eq!(accepted.value["count"], json!(4));

let name = schema.query("name").unwrap().unwrap();          // TypeDefinition view
assert!(name.is_required());
let json_schema = schema.to_json_schema()?;                 // Arc<serde_json::Value>
# Ok::<(), simplified_schema::SimplifiedSchemaError>(())
```

| Need | API |
|---|---|
| Build from text | `SimplifiedSchema::try_from(&str)` |
| Build from a file (`file` feature) | `try_from_yaml`, `try_from_markdown`, `try_from_json_schema`, `resolve` (by extension), each taking `impl Into<SchemaSource>` |
| Use a captured context / editor buffer | `SchemaSource::from(path).bound(ctx).with_text(buffer)` |
| Resolve over every unsaved buffer (targets, imports, examples, unsaved-only files) | `resolve::buffers::with(&SourceBuffers, \|\| …)` (thread-scoped; reads and selection only) |
| Resolve against a checked bundle's bytes only (listed `./`/`../` members and host built-ins; everything else refused unread) | `resolve::bundle::with(&BundleSources::on_disk(root, bytes)?, \|\| …)` → `(T, BundleReads { attempted, missing, served })`; `BundleSources::embedded(name, bytes)` for a virtual root ([details](../../../simplified-schema/docs/topics/selecting-schema-files.md#resolving-inside-a-bundle)) |
| Hold every `types` declaration of a member (used or not: imports, `$extends`, spreads, arms, `example(file)` selection) to the bundle | `resolve::check_declared_types(text, path, &ctx, shipped)` inside `resolve::bundle::with` |
| Several resolutions in one host operation reading each file once, each reference selecting one file | `resolve::buffers::with_reads_retained(\|\| …)` (keeps texts and `buffers::Selections`; a repeat selection probes nothing, `select.rs::select_admitted`); read a file you will resolve with `resolve::buffers::read_to_string` (test builds count opens in `observed::Observed::opened`) |
| Run a resolution again later from the same files and texts | `resolve::buffers::recording_with_selections(\|\| …)` → `(T, ReadSources, Selections)` (a selection an enclosing retaining scope or snapshot serves is recorded too, `buffers::record_served_selection`, as a served text is); insert the texts and `SourceBuffers::insert_selections` into the snapshot the repeat runs under (`PendingSchema`, `presentation::in_authored_order`, `schema/layer.rs::rebuildable`, slot `RecordedReads`) |
| One observation of local files across operations and threads (a dry run's passes) | `resolve::buffers::SharedReads` (`read`, `holds`), in force per thread with `enter_shared_reads`/`with_shared_reads`, consulted by `buffers::read` after guards; `open_source` is the one counted open (`work_counters::source_opens`, `observe_opens` for a host's test seam); `SharedReads::memo::<T>()` holds a host's work derived from those bytes, valid while `shared_reads_alone()` is `Some` (no guard, bundle, or editor buffer) |
| One named type as its own schema | `schema.select("Person")` |
| An editor's pre-change presentation of stored types (only types used at two or more authored sites stored; ordinary preparation stores every value-reachable structured type) | `resolve::presentation::with_legacy_sharing(\|\| …)` (thread-scoped, nests; `legacy_sharing()` reads it; the trigger-payload memo keys on it; never for validation or artifacts) |
| Resolve a template, drop replaced properties, slot positions and texts | see [templates.md](templates.md#slot-and-template-apis) |
| Which file a `$schema`/`Name@file`/`example(file)` reference names, its probes, and a missing name's creation path | `resolve::select_schema_file(reference, base_dir, roots, &ctx)` → `SchemaFileSelection` (`into_result()` gives the resolver's error) |
| Validate | `validate_strict` / `validate_soft` → `Result<ValidationSuccess, ValidationFailure>` |
| Layer | `layer_under(&[&s])`, `layer_over(&[&s])`, `as_base`, `override_with` |
| Inspect | `query(path)`, `property`, `properties`, `named_type` → `TypeDefinition`; `FunctionView` |
| Export | `to_json_schema()`, `to_simplified_yaml()`; `provenance()` lists files read |
| Lower-level compile once | `Prepared::new(Arc<Value>, base_dir, ctx)` then `validate_strict`/`validate_soft` |
| Parse only | `parse_yaml_schema`, `parse_schema_declaration`, `parse_schema_table`, `parse_property_definition`, `parse_standalone_schema_document` |
| A host namespace file (`kind: namespace-schema`): admit, then resolve its `$schema` with its private `types` | `parse_namespace_schema_document(text, path)` → `NamespaceSchemaDocument` (`extend: bool` for a host's extension of an existing root; `categories` in authored order); the category check is `resolve::prepare_namespace_document`'s; `resolve::resolve_namespace_payload(text, path, &ctx, shipped)` ([details](../../../simplified-schema/docs/topics/language/schema-documents.md#kind-namespace-schema), [code map](schema-documents.md#namespaces-labels-and-bundles)) |
| Lower only | `to_json_schema`, `to_json_schema_with_definitions` (needed once a `TypeExpr::Ref` exists) |
| Strings a schema claims for a property | `claimed_values(&resolved, "kind")` → `Vec<String>` / `ClaimProblem` |
| Locate a resolver failure in a whole YAML file (carrier `$schema`/`types` restored, union arms followed as sequence indices, the spelled name picks the section, never a `-> description` that mentions it) | `yaml_documents::{reference_site, declaration_segments}` (a file-reference failure's declaration is `SchemaError::reference_site()`, recorded at first read: `ImportEngine::resolve_namespace`, `ExampleRehome`, and `resolve/example_sites.rs::ExampleSites` for examples judged after lowering; `None` when two declarations wrote the spelling; a selected file refused for its role gets the naming declaration through `SchemaError::refused_at` in `resolve_reference_in_context` and `resolve_namespace`, never for a content refusal, and keeps it through `triggers::assemble::refused_trigger_file`); a declaration's text with its descriptions blanked, offsets kept: `simplified::grammar::without_descriptions`; a grammar failure under any document's carrier: `locate_carrier_definition_failure(text, "$schema")`; a validation problem a `schema` carrier reported at itself: `LoadedYamlDocument::locate_declaration_problems` |

**Property markers.** `generated` and `isolated` are property-level
metadata, never value constraints: the lowering drops them from
`value_constraints` (`convert.rs::atom_fragment_without_null_wrap`), writes
their annotation on the property's top-level schema, lifts it above the
optional `null` wrapper (`atom_to_schema`) and onto the property union
(`union_property_to_schema`), and, for `isolated`, strips the arm copies in
`union_arm_fragments` so one marked arm and every marked arm lower the same.
An imported reference can mark only that use, and a block property's
`$constraints: {isolated: true}` is equivalent to `(isolated)`.
Only `generated` suppresses static `required`; `isolated`
(`DARKMATTER_ISOLATED_KEYWORD`, `x-darkmatter-isolated`) is refused in a root
`$constraints` and by trigger `match:` (`is_match_safe_constraint`), and is
ignored by type identity (`narrowing.rs`). The crate only records `isolated`; the
hosts act on it, reading the keys from each layer before merging (sticky:
any layer that marks a key isolates it) through Darkmatter's
`markdown::schemas::{isolated_keys_in_json, isolated_keys_in_root}`, so an
isolated key never passes from parent to child: transclusion, `as_markdown`,
a list's templates and `$schema` requirements under `load_data`
(`lists::ListCaller::with_isolated`), and Claudine's sequence calls
(`darkmatter/docs/topics/frontmatter-recursion.md`,
`darkmatter/docs/topics/list-documents.md`). A new marker is wired in the same
places: grammar keyword and semantic-type list, block `$constraints`
partition (`simplified/mod.rs::parse_mapping_atom`), `resolve.rs`
(`is_union_marker`, `is_flag`), `resolve/recursive.rs` (`is_use_site_marker`,
`is_arm_property_marker`), `validate.rs::NON_ASSERTING_KEYWORDS`,
`serialize.rs`, and `schema/export.rs`, plus Darkmatter's
`call_binding/translate.rs` and the `about.rs` catalogs.

**Key declarations.** A block-form property `removed(<replacement>)` lives
in the boxed `SchemaShape::key_declarations` (`KeyDeclarations`, read
through `shape.removed()` and `shape.advise_unknown_keys()`; boxed so the
enums holding a shape stay under clippy's variant-size limit), never in
`properties` (parsed by
`simplified/mod.rs::removed_declaration`, carried through composition by
`resolve/composition.rs::Assembled::removed`, lowered to a `false` property
plus the owner's `x-darkmatter-removed` annotation). `$advise-unknown-keys`
is `KeyDeclarations::advise_unknown_keys`, lowered to
`x-darkmatter-advise-unknown-keys`, never inherited. `$description` on a
block mapping is not stored on the shape: `parse_schema_shape` returns it
beside the shape, and `parse_mapping_atom` puts it on the holding atom's
`description` (a root object drops it; a `types` table keeps `$description`
as a type name), so it lowers, merges, and exports like `-> description`. `$key-advice-scope` is
`KeyDeclarations::advice_scope`. It follows object composition and layers
and restricts the ranked spelling against the authored selector and keys
already present. `list-defaults` can supply missing selectors and
companions from the authored owner of an inline list. Both open and closed advice use
`validation::KeyAdviceScope`; the validated value still selects the
applicable schema arms. Prepared validation
rewrites a `false`-property violation into `RemovedKey` (path = owner,
`offending_property` = key, `hint` = replacement) and hints `UnknownKey` in
`validate::annotate_key_problems`; `validate::key_advice` produces
`NearMissKey` advice with the declared candidate in
`ValidationEvidence::NearMissKey`, returned beside an accepted value
(`ValidationSuccess::key_advice`) and never among a failure's problems. Every
suggestion ranks with `validation::suggest` (`md clean` uses it too). These
annotations are skipped as key metadata by the projections in
`simplified/source.rs`, and export writes them back; the inline expression
writer refuses them as lossy.

`ValidationEvidence::UnionScalarRejections` retains each `anyOf` arm's
expected type, numeric minimum, or string pattern when these rules explain
all the errors at that value. Keep the arm boundaries and operand values so
consumers can distinguish equivalent verdicts from stronger rules.

`ValidationEvidence::NullValue` marks a type mismatch whose value is `null`
(`validate.rs::validation_evidence`), so a consumer never reads the
validator's `null is not of type` sentence; an undeclared key is
`ValidationProblemCode::UnknownKey`, never the `Additional properties` words.

`ValidationEvidence::Keyword(KeywordFault)` is the typed reason one of the
crate's own keywords (`x-darkmatter-integer`, `-url-scheme`, `-match`,
`-type-definition`, `-schema`) refused a value; `message` stays the native
sentence. `jsonschema` carries only a custom keyword's message, so a keyword
raises through `format::raise(message, fault)` (a thread-local memo keyed by
that message) and `validate.rs::validation_evidence` reads it back with
`format::raised`; never build a keyword error with a bare
`ValidationError::custom`. `SchemaError::InvalidDefault::fault` carries it
for a default with exactly one refusal. Tests: `tests/l1/keyword_faults.rs`.

`$constraints: {error-record: classified | public}` (block form only,
`Constraint::ErrorRecord`) lowers to `x-darkmatter-error-record`. The host
supplies the judge as a `validate::RecordCheck` through
`ValidatorCache::with_record_check`; each failure expands to the check's own
problems under the record's path (`validate.rs::record_problems`). Structural
validators (conversion, completion) never assert it, so a schema without
records shares one cached validator with and without a check. Tests:
`tests/l1/error_records.rs`.

`ValidationFailure` is `#[non_exhaustive]`: `InvalidData { problems }`,
`UnavailableCheck { problems }` (a check this build or an in-memory schema
cannot run, such as a file check without a file context), and
`Unprepared { error }` (the schema itself cannot be prepared).
`SimplifiedSchema` prepares through `SHARED_VALIDATOR_CACHE`
(`DEFAULT_CACHE_SIZE` 64); a schema compiled into a program for the process's
life calls `with_private_validator_cache()` so it never occupies or evicts
host document entries (Darkmatter's user-event templates,
`user_events/template/schema.rs::compile`). Clones keep the flag.

A definition rejected inside a schema document (standalone payload, `types`
table, Markdown frontmatter `$schema`, or an imported named-type file) is
`SchemaError::SchemaDocument { path, message, source, span, parser_message }`:
`source` is the grammar's typed error unchanged, `span` a byte range in the
exact supplied text, and `parser_message` the JSON/YAML parser's own words
when the text does not parse (`None` for every other rejection; hosts quote
it as `schema/malformed`'s `detail.parser_message`).
`SchemaError::Grammar` and `TriggerMatchRule::TypeExpression` carry a
`GrammarFault` (`simplified/fault.rs`: a `GrammarRule` token, a
`GrammarConstruct`, and operands), and `SchemaError::CallableCatalog` a
`CatalogFault`; every new grammar or catalog refusal names a rule there,
because hosts word the message from the fault (`SchemaError::grammar_fault()`)
and never quote `message`. A YAML load refusal that is not the parser's is
recovered as `yaml_documents::yaml_load_fault(text)` (`YamlLoadFault`), and a
host that appends a supplier to `ValidationProblem::message` does it with
`ValidationProblem::attribute` (or `attribute_to`, which also records the
typed `ProblemSupplier` on `ValidationProblem::supplier`) so
`validator_words()` stays the validator's.
`SchemaError::InvalidJsonSchema { path, pointer, message }` keeps the
validator's own words apart from the schema pointer
(`json_schema_validator_words()`; build it with
`SchemaError::invalid_json_schema`).
`SchemaError::Convert { property, message, cause }` carries
`cause: Option<ConvertCause>`; `ConvertCause::FunctionType` marks a
description-only `function` type in a value position (`simplified/convert.rs`),
which Darkmatter sends as `cause: function_type`.
`SchemaError::NamespaceCategory(Box<NamespaceCategoryError>)` is kept apart
from `CallableCatalog`: a typed `NamespaceCategoryReason` (`BlankName`,
`BlankDescription`, `DuplicateName { name }`, `Undeclared { category,
property, namespace_file }`), the `site` to fix, and `related`
`CategorySite`s, each with an optional `SitePosition`; hosts word from the
reason, never the message
([details](schema-documents.md#namespaces-labels-and-bundles)). Referenced `$schema` file classification (`classify_yaml_schema_text`,
`classify_json_schema_text`), envelope admission (`envelope.rs`), and the
ownership line with Darkmatter's `KindRegistry` are in
[schema-documents.md](schema-documents.md).

## Shipped artifacts and identities

`schemas/*.yaml` are served from the checked-in `lib/generated/shipped.json`.
After editing shipped YAML or its preparation code, run the root
`just shipped-schemas`; a code-only change bumps `PREPARATION_REVISION` of
every owner whose payload it changes. The wire is version 2 (compact
`PropertyAtom`; Claudine pools shared definitions, read through
`Section::get_with_dependencies`). Validator and phase-projection
identities (`SchemaIdentity`, `MERGE_ALGORITHM_REVISION`,
`PROJECTION_REVISION`) are pinned in `tests/l1/schema_identities.rs`. Details:
[shipped-and-identities.md](shipped-and-identities.md).

## Paths, features, and guards

`PropertyPath`/`SetterValue` rules, the `file`/`terminal`/`work-counters`
features, and the boundary guard table (context construction, dependency
direction, path lookup, language ownership, glob implementation) are in
[build-and-guards.md](build-and-guards.md); read it before fixing a failing guard.

## Testing

Run from `simplified-schema/`: `just test` (L1 with `work-counters,terminal`,
then `--no-default-features`), `just lint` (all three builds), and
`just doctest` (doctests are not part of `just test`). Every test lives in
the single `l1` binary (`tests/l1/main.rs`, `autotests = false`): add a new
file as a module there. After a change visible to Darkmatter, also run
`cargo nextest run -p darkmatter --test l1 -E 'test(schema_language_ownership_guard) | test(effective_schema_layering)'`
or `just test` in `darkmatter/`. Load the `rust-testing` skill for tiers and
CI test-input rules.

## Documentation

Topic pages (`simplified-schema/docs/topics/`): [README](../../../simplified-schema/README.md) · [`SimplifiedSchema` object](../../../simplified-schema/docs/topics/simplified-schema-struct.md) · [Strict and soft validation](../../../simplified-schema/docs/topics/validation.md) (defaults, the required/`null` table, export limits) · [Conversion](../../../simplified-schema/docs/topics/conversion.md) · [Diagnostics](../../../simplified-schema/docs/topics/diagnostics.md) · [Property paths](../../../simplified-schema/docs/topics/property-paths.md) · [Setter values](../../../simplified-schema/docs/topics/setter-values.md) · [Language core](../../../simplified-schema/docs/topics/language-core.md) · [Features](../../../simplified-schema/docs/topics/features.md) · [Foundations](../../../simplified-schema/docs/topics/foundations.md) · [Expression syntax](../../../simplified-schema/docs/topics/expression-syntax.md) · [Selecting a schema file](../../../simplified-schema/docs/topics/selecting-schema-files.md) · [Custom vocabulary](../../../simplified-schema/docs/topics/custom-vocabulary.md) · [Host capabilities](../../../simplified-schema/docs/topics/host-capabilities.md).

Language reference (`docs/topics/language/`): [Index](../../../simplified-schema/docs/topics/language/index.md) (start here) · [Types and constraints](../../../simplified-schema/docs/topics/language/types.md) (null admission, `not-empty`, phases) · [Objects and named types](../../../simplified-schema/docs/topics/language/objects-and-named-types.md) (object composition) · [Unions and function signatures](../../../simplified-schema/docs/topics/language/unions.md) (defaults in unions) · [Schema documents](../../../simplified-schema/docs/topics/language/schema-documents.md) · [Slots](../../../simplified-schema/docs/topics/language/slots.md) · [Subtyping](../../../simplified-schema/docs/topics/language/subtyping.md).

Code maps in this skill: [defaults.md](defaults.md) (presence, `null`, default application) · [declaration-narrowing.md](declaration-narrowing.md) (`not-empty`, `closed`, meta-type options, `claimed_values`) · [schema-documents.md](schema-documents.md) · [templates.md](templates.md) · [build-and-guards.md](build-and-guards.md) · [shipped-and-identities.md](shipped-and-identities.md). Darkmatter integration: [definition.md](../../../darkmatter/docs/topics/schemas/definition.md).

## Related Skills

- **darkmatter** — the host: baseline, trigger layering, the YAML adapter,
  `md schema`, DMLS. Its [schema.md](../darkmatter/schema.md) holds implementation notes for
  both sides.
- **biscuit-file** — `FileReference`, `FileResolutionContext`,
  `GlobReference`, the `file-reference-syntax` / `file-reference` split, and
  the frontmatter envelope helper this crate uses.
- **rust-testing** — test tiers, `just` recipes, CI test-input rules.

A host already holding the original YAML parse can use `LoadedYamlDocument::admit_parsed` for whole-document numeric and key admission, with a shared `PositionMap::deferred_projection` over its parsed mapping order.

## Position queries by path

`positions.rs::PositionMap` answers two kinds of question from one projected
tree. Details and examples:
[diagnostics](simplified-schema/docs/topics/diagnostics.md).

- **By problem:** `locate_all` / `locate_projected` fill `line` and `column`;
  `byte_range(&problem)` gives the token a problem is reported at. Lenient
  below an alias: a path under `*name` reports the `*name` token
  (`locate_range_in(…, exact = false)`).
- **By path:** `exact_range(&segments, key)` gives the whole authored value
  at `segments` (`key: None`, every line of a block value) or the token of
  `key` inside the mapping at `segments` (`Some(key)`).
  `exact_offset` is `exact_range(..).map(|span| span.start)`; keep it that
  way, so the two cannot disagree. List items are addressed by index as a
  string (`["sequence", "1"]`).
- **Exact means no invention** (`locate_range_in(…, exact = true)`): a
  missing key or value, an alias-expanded descendant, and a map with no
  authored tree (`PositionSource` other than `Located`: empty, or top-level
  only) return `None`. An alias itself is located at its `*name` token.
  Never add a fallback to a nearby node here: Darkmatter's user-event
  anchors (`darkmatter/lib/src/user_events/source.rs`) mark a property from
  its key range through its value range and quote the value range as
  authored text, and an invented range would mark or quote text the author
  did not write.
- Offsets index the text the map was built from (the YAML alone for
  `build_position_map`/`deferred`; the enclosing text for
  `deferred_projection`). Tests: `lib/tests/l1/exact_ranges.rs`.
