---
kind: plan
total-phases: 6
created: 2026-12-06
status: planned
phase: 7
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - simplified-schema
    - darkmatter
    - claudine
    - darkmatter-cli
    - darkmatter-lsp
    - claudine-cli
source_files_during_phase_2:
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/namespace_categories.rs
    - simplified-schema/lib/src/shipped/registry.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/grammar.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/triggers/finding.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/src/yaml_documents/mod.rs
    - simplified-schema/schemas/namespace-schema.yaml
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/namespace_categories.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/user-events/schema/conflict/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/schema/unknown/event.md
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
docs_updated_during_phase_2:
    - simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/semantic.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/locate.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/embedded_registration.rs
    - darkmatter/lib/tests/l1/host_namespaces.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/tests/l1/located_diagnostic_guard.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/yaml_document_session.rs
docs_updated_during_phase_3:
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/dmls/docs/diagnostics.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/namespace_categories.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - darkmatter/registration/ctx.yaml
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/markdown/compose/context/catalog.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/builtin_namespaces.rs
    - darkmatter/lib/tests/l1/git_context_integration.rs
    - darkmatter/lib/tests/l1/global_catalog.rs
    - darkmatter/lib/tests/l1/host_namespaces.rs
    - darkmatter/lib/tests/l1/shipped_artifacts.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/generated/shipped.json
    - simplified-schema/lib/src/simplified/narrowing.rs
    - darkmatter/lib/tests/l1/recent_commits_shared_type.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
docs_updated_during_phase_4:
    - claudine/docs/topics/state-management/context-variables.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/schema.md
source_files_during_phase_5:
    - claudine/cli/src/commands/context/mod.rs
    - claudine/cli/src/commands/context/tests.rs
    - claudine/cli/tests/l1/context_command.rs
    - claudine/lib/generated/shipped.json
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/tests/l1/schema_about.rs
    - darkmatter/lib/src/markdown/output/command/schema_about.rs
    - darkmatter/lib/src/markdown/compose/context/catalog.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/built_in_definitions.rs
    - darkmatter/dmls/tests/l1/current_members.rs
docs_updated_during_phase_5:
    - darkmatter/docs/topics/state-management/context-variables.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5: []
source_files_during_phase_6: []
docs_updated_during_phase_6:
    - claudine/docs/topics/state-management/context-variables.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - simplified-schema/README.md
    - simplified-schema/docs/topics/custom-vocabulary.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language/schema-documents.md
    - simplified-schema/docs/topics/language/types.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/cli-reference.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/library-surfaces.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/simplified-schema/SKILL.md
    - .claude/skills/simplified-schema/schema-documents.md
source-code:
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/namespace_categories.rs
    - simplified-schema/lib/src/shipped/registry.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/grammar.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/triggers/finding.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/src/yaml_documents/mod.rs
    - simplified-schema/schemas/namespace-schema.yaml
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/namespace_categories.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/user-events/schema/conflict/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/schema/unknown/event.md
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/semantic.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/locate.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/tests/l1/embedded_registration.rs
    - darkmatter/lib/tests/l1/host_namespaces.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/tests/l1/located_diagnostic_guard.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/yaml_document_session.rs
    - darkmatter/registration/ctx.yaml
    - darkmatter/registration/partials/context-variables.yaml
    - darkmatter/lib/src/markdown/compose/context/catalog.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/tests/l1/builtin_namespaces.rs
    - darkmatter/lib/tests/l1/git_context_integration.rs
    - darkmatter/lib/tests/l1/global_catalog.rs
    - darkmatter/lib/tests/l1/shipped_artifacts.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - simplified-schema/lib/src/simplified/narrowing.rs
    - darkmatter/lib/tests/l1/recent_commits_shared_type.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/ctx.json
    - darkmatter/lib/tests/fixtures/registration_baseline/current.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - claudine/cli/src/commands/context/mod.rs
    - claudine/cli/src/commands/context/tests.rs
    - claudine/cli/tests/l1/context_command.rs
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/tests/l1/schema_about.rs
    - darkmatter/lib/src/markdown/output/command/schema_about.rs
    - darkmatter/dmls/src/overlay/expressions.rs
    - darkmatter/dmls/tests/l1/lsp_session.rs
    - darkmatter/dmls/tests/l1/built_in_definitions.rs
    - darkmatter/dmls/tests/l1/current_members.rs
documentation:
    - simplified-schema/docs/topics/language/schema-documents.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/dmls/docs/diagnostics.md
    - claudine/docs/topics/state-management/context-variables.md
    - .claude/skills/darkmatter/schema.md
    - darkmatter/docs/topics/state-management/context-variables.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - simplified-schema/README.md
    - simplified-schema/docs/topics/custom-vocabulary.md
    - simplified-schema/docs/topics/diagnostics.md
    - simplified-schema/docs/topics/language/types.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/claudine/cli-reference.md
    - .claude/skills/darkmatter/dmls.md
    - .claude/skills/darkmatter/library-surfaces.md
    - .claude/skills/simplified-schema/SKILL.md
    - .claude/skills/simplified-schema/schema-documents.md
completed-phase: 6
implemented: true
---

# Derive context report categories from the namespace schema

## Summary and Definition of Done

Implement [the functional specification](./spec.md) on top of
`2026-12-05-built-in-schema-registration`. The built-in `ctx` namespace
declares the heading order and the shared context type declares each member's
category. Claudine and `md schema about` use the same prepared groups.
Simplified Schema validates namespace category declarations for direct file
validation, host registration, and embedded preparation.

- The eleven headings in the spec cover all 100 original keys. Both Claudine
  reports put every key in one table per nonempty category. The default report
  reads metadata only, and the values report captures once. The six subheadings
  and the Rust grouping table are gone.
- Verbose terminal, Markdown, and HTML schema references use the same category
  order and flat member lists. Structured outputs always include the flat
  `context_variables` entries in that order with their existing fields. The
  marked documentation block matches the runtime renderer.
- Whole-file validation and host registration carry typed category failures and
  authored source positions. An inherited undeclared annotation points to its
  writer and the importing namespace's list. DMLS exposes both sites and
  completes and checks the registered lifecycle detail fields.
- Artifacts and embedded fallback agree on category metadata and declaration
  locations. Descriptor order, types, defaults, flags, capture behavior, editor
  member services, the shared `current` shape, the two Claudine-only PID
  members, and frontmatter `ctx` isolation have passing regressions.
- The three shipped artifact checks, area L1 suites and lints, and Darkmatter
  event catalog check pass. Reference docs and caller skills are current and
  published. The implementation log links evidence to each acceptance criterion.

### Refreshed on 2026-12-08

Checked against the tree after `2026-12-05-event-templates-own-their-messages`
finished. `2026-12-05-built-in-schema-registration` is still unimplemented, so
`darkmatter/registration/` and the seams in rule 1 do not exist yet.

| Change in the tree | Effect on this plan |
| --- | --- |
| `StandaloneSchemaEnvelope` lists each envelope's keys in `allowed_keys`. No `top_level_keys` exists. | Rule 3 cites `allowed_keys`. |
| Simplified Schema gained `CatalogRule` and `CatalogFault`. `DocumentChecks::categories` and `named_types` attach one to every refusal, and a callable catalog publishes it as `schema/malformed` with `reason: callable_catalog` and `detail.catalog` (`category_blank`, `category_description`, `duplicate_category`, `undeclared_category`). | Rule 3 keeps those faults when the parser is reused. Rule 8 keeps the namespace error a separate variant. |
| `yaml_documents/semantic.rs` is in `simplified-schema/lib/src/`. Darkmatter's `markdown/schemas/yaml_documents/` holds only `mod.rs`. | Rules 6 and 8 name the crate. |
| Each of `darkmatter/{lib,cli,dmls}` and `claudine/{lib,cli}` now has `tests/l1/located_diagnostic_guard.rs`, a source guard that fails on an unlisted construction of an authored line. | Rule 8 requires each new located construction to retain its site or be listed there. |

## Phase 1 — Establish the implementation baseline

Schedule this plan after `2026-12-05-built-in-schema-registration` is
implemented in this worktree. That relocation is an upstream task dependency.
Each phase runs unattended. Waves run in numeric order and their tasks can run
concurrently in the shared worktree. Merge each wave's work before its
checkpoint. Brief every implementation subagent that the entire session tree
is non-interactive. Use the existing worktree, preserve other edits, and omit
staging, commits, interactive tools, and `cargo fmt`.

### Necessary Rules

1. **Use the relocated catalog.** The prerequisite introduces
   `darkmatter/registration/{ctx,current}.yaml`,
   `darkmatter/registration/partials/context-variables.yaml`,
   `builtin_namespaces.rs`, `GlobalCatalog::from_namespace_sources`,
   `prepare_embedded_namespace_document`, and built-in declaration/member
   provenance. Extend those seams. The planning checkout still uses
   `darkmatter/schemas/darkmatter.yaml` and
   `catalog.rs::CURRENT_BASE_PATH`; the prerequisite's plan, rules R2–R8,
   defines the implementation baseline and takes ownership of the move and
   editor navigation. The generic implementation prompt's dependency lookup
   only searches beside the spec and its `_completed` sibling. The scheduler
   must resolve this prerequisite in the Darkmatter fixes area by its
   directory name before dispatching Phase 1.

2. **Apply the assignments verbatim.** Add the eleven names from the spec to
   `registration/ctx.yaml` in the listed order, with no descriptions on these
   entries. Carry forward the relocated namespace description
   (`context captured once at the start of the document's lifecycle` in the
   aggregate). Add one `category(...)` to each existing direct declaration in
   the shared type, in the existing constraint group after its other markers.
   For `string[](…)` and the other array spellings use the array-level group
   when it already carries the property's flags. Keep all 100 member lines in
   place, including imported `recent-commits`, `depends_on`, and `used_by`.
   A read-only comparison found that the spec's members and ordering exactly
   match the current shared type. Both namespaces continue to use
   `context@./partials/context-variables.yaml`. `partials/fm.yaml` continues
   to use `context(isolated)@./context-variables.yaml`. Claudine's
   `registration/current.yaml` continues to add the two PID members.

3. **Admit the written list first.** Declare optional
   `categories: string[](not-empty)` in
   `simplified-schema/schemas/namespace-schema.yaml`. Add the key to
   `StandaloneSchemaEnvelope::{admits_top_level_key, allowed_keys}` and
   `member_envelope.rs::MemberKind::keys`. Share a raw YAML list shape check
   from the existing `member_envelope.rs::categories` logic, with an indexed
   error site for a namespace's bad entry. Invoke it before soft envelope
   admission in `envelope.rs::admit_with`, at member admission,
   and from the namespace branch of `YamlContract::validate` before
   `validate_data`. Preserve the
   existing envelope error kinds for invalid shapes. An omitted list or an
   explicit YAML null produces `None`. Reuse the trim and split logic in
   `standalone.rs::DocumentChecks::categories` for namespace name and
   description parsing. Preserve its other callers' behavior, including the
   `CatalogRule` fault each of its refusals now carries, which a callable
   catalog publishes as `detail.catalog`. The direct
   envelope uses `validate_soft`, the bundle checks raw YAML, and
   `YamlContract::validate` normally checks kind semantics after coercion.
   These are three entry points to the same rule.

4. **Retain namespace metadata as authored.** Give
   `NamespaceSchemaDocument.categories` the type
   `Option<Vec<NamespaceCategory>>`, where `NamespaceCategory` holds
   `name: String`, `description: Option<String>`, `line: usize`, and
   `column: usize`. The parser fills the name and description using the
   existing `SchemaCategory` parse and records one-based coordinates.
   `NamespaceSchemaDocument.path`
   supplies the source. Expose the same data through
   `PreparedNamespaceDocument.document`; use the original list token as the
   related site for membership failures. Use `PositionMap` and its original
   text offsets for block, flow, and BOM/CRLF input. Keep the
   `SchemaCategory` type and callable catalog contracts intact. Existing
   `StandaloneSchemaDocument.categories` already preserves the reusable
   name and description metadata. Let that parser return the namespace list
   without running its generic `named_types` category check for this
   envelope. Full namespace preparation owns the typed membership verdict.

5. **Check two declaration sets.** In a private
   `simplified-schema/lib/src/resolve/namespace_categories.rs`, check
   annotations physically written under the namespace's local `types`,
   including unused declarations, then check the resolved `$schema` in
   declaration order. Start at the effective root, traverse literal members,
   patterns, inline objects, tuple/list children and all union alternatives,
   and follow reachable `TypeExpr::Ref` bodies via `DefinitionTable` with a
   visited set of definition keys. Check all surviving annotations on each
   atom, in both constraint lists. A first violation in traversal order is
   the failure, with exact case-sensitive matching. Omitted and null lists
   bypass membership checks. Imported library entries are checked only when
   reached by the effective schema. Check local declarations before
   expansion so an authored annotation in an unused local declaration still
   counts. In `resolve/composition.rs::assemble`, a winning property or
   pattern replaces the whole prior declaration at its first position. The
   validator walks that resolved result and ignores annotations the winner
   displaced. This rule preserves existing named-type postfix merge behavior.
   A `current` extension is checked against its own list before the host
   checks allowed roots and member collisions. Membership never consults
   the base namespace's list.

6. **Keep annotation origins through expansion.** Use
   `Constraint::Category(CategoryAnnotation)` with a name and an optional
   boxed transient `SchemaConstraintOrigin`. Keep its Serde representation
   identical to the current string and equality based on the name. Provide
   `From<String>`, `From<&str>`, and `as_str()`. Update the two grammar
   constructors, `simplified/{convert,serialize,standalone}.rs`, and the
   expression catalog's `category_of` extraction. Stamp namespace payload
   and local-type annotations with their source carrier before expansion,
   including the no-import path. Stamp imported atoms and import postfixes
   from their authored namespace/path at `ImportEngine::expand_atom` before
   they are merged. Enable imported-origin stamping only for full namespace
   preparation with a category list. Traverse final roots and definition
   bodies with those annotations attached. The existing atom provenance
   models keyword occurrences, but `ExpandedDef::into_def` and flattened union arms drop
   that sidecar. Keeping the address with this annotation preserves the
   original writer through aliasing, arrays, composition, and union sharing
   without changing property shapes or the typed artifact encoding. Reuse
   `SchemaSourceMap::constraint_span` and `resolution_source_map` with
   `resolve::buffers::recording` texts, the supplied namespace buffer, and the
   embedded document tables. Resolve positions on the original document
   text, including its BOM, and carry the one offset through Simplified
   Schema's `yaml_documents/semantic.rs`. Use the full authored carrier in the
   diagnostic path, such as `types.context.branch`, and retain original byte span,
   one-based coordinates, and line prefix for LSP position encoding. Position
   an origin from retained bytes only. `locate_origin_spans` currently
   rereads for constraint conflicts and is unsuitable for this path.

7. **Use a shared preparation verdict.** Finish category checks through a
   single function called by `resolve.rs::prepare_namespace_document` and
   the prerequisite's `prepare_embedded_namespace_document`. Use the
   parsed schema and local-types table on those paths so the source-addressed
   annotations survive to the verdict. Retain the existing file-resolution and
   embedded lowering behavior and modes. Keep `resolve_namespace_payload`
   as the payload-only seam, with normal namespace consumers using full
   preparation. Reuse the existing unused-type resolution checks for
   reference legality. Namespace category membership is an annotation check,
   with no change to type validity, null admission, defaults, coercion, or
   `x-darkmatter-category` lowering.

8. **Keep failures typed and located.** Add
   `SchemaError::NamespaceCategory(Box<NamespaceCategoryError>)` with typed
   reasons `BlankName`, `BlankDescription`, `DuplicateName { name }`, and
   `Undeclared { category, property, namespace_file }`. Retain the
   primary and related source sites on the error. Keep it separate from
   `SchemaError::CallableCatalog` and its `CatalogFault`, which reports a
   callable catalog's own category rules as `schema/malformed` with
   `reason: callable_catalog`. Use
   `schema/malformed` with `blank_category_name` or
   `blank_category_description` for blanks, and `schema/conflict` with
   `duplicate_category` for the second occurrence, with the duplicate
   name in `detail.name` and a link to the first occurrence.
   Use `schema/unknown` with `undeclared_category` and string
   `category`, `property`, and `namespace_file` for an undeclared
   annotation. The annotation is the primary event location. Attach the
   importing list for an inherited annotation. Register these reasons in
   the three corresponding `darkmatter/user-events/schema/*/event.md`
   templates and use one detail/site projection in
   `user_events/document_schema.rs`. Add the category case to
   `ValidationEvidence`; carry the same error through
   Simplified Schema's `yaml_documents/semantic.rs::namespace_checks`. Its
   whole-file
   `ValidationProblem` range anchors in the importing document for an
   inherited error, while the evidence retains both source sites. Today that
   function emits a generic `KindCheck` and drops the typed cause. Preserve
   the type and related sites also through `namespaces.rs::prepare_one`,
   `NamespaceRefusal`, and the `namespaces::prepare_catalog` refusal
   adapter in `config/registration.rs`, using its existing event placement
   and severity machinery. Host refusal still blocks publication, including
   the installed and embedded registration routes. Every new construction
   that gives a diagnostic an authored line (`DiagnosticSource::at`, or a
   `DiagnosticSource`, `EventLocation`, or `WarningLocation` written with a
   `line`) retains its captured site or is listed with its reason in the
   owning package's `tests/l1/located_diagnostic_guard.rs`. A construction
   added to an item that table already lists changes that item's count.

9. **Project the same error on each surface.** In
   `darkmatter/cli/src/commands/schema/validate.rs`, render the typed
   primary and related sites in the existing outcome, and add
   `code`, `detail`, `location`, and `related` to the structured
   problem row for these category failures. In
   `darkmatter/cli/schemas/output/schema-validate.yaml`, extend the
   descriptions of the existing `code` and `detail` fields and declare
   `location` and `related` using the existing location types. Keep the
   existing row's `line` and `column` relative to the validated document.
   For the whole-file diagnostic in
   `darkmatter/dmls/src/diagnostics/yaml_document.rs`, range a local
   annotation or entry directly, or range the importing list and link back
   to the annotation in another file. Preserve event location on the
   annotation in both views. Preserve the typed problem through
   `reported_problems` deduplication. Host diagnostics retain the primary
   imported location, related namespace, and existing host warning severity
   in `diagnostics/frontmatter.rs::registration_diagnostic`. Use the
   registered code for the whole-file diagnostic and its
   `data.user_event`; preserve the registration warning's existing
   compatibility code and carry the registered code in its
   `data.user_event`. The event
   template is the authority for DMLS field completion and validation.
   Existing whole-file generic problem projection and host refusal reporting
   can carry these records without a new command or a second diagnostic per
   occurrence.

10. **Store categories in the established catalog.** Add
    `GlobalDeclaration::categories() -> Option<&[NamespaceCategory]>` and
    its ordered backing data beside the definition. Fill it from prepared
    namespace metadata in built-in assembly and host
    `namespaces.rs::{prepare_one, prepare_extension}`. For aggregate/custom
    declarations use `None`. Add the always-written nullable `categories`
    key to `GlobalDeclarationRecord` with the existing
    `simplified_schema::shipped::present` reader. Encode each entry with
    `name`, nullable `description`, `line`, and `column` as required
    keys in a closed record. Scope the entry coordinates
    to the declaration's file, held by built-in provenance and by the host's
    namespace member inventory. Keep absolute installed paths out of
    shipped metadata. Carry the prerequisite's provenance through the same
    record. A shared admission verdict in `builtin_namespaces.rs` checks
    that the built-in `ctx` has a nonempty list, and that each direct member
    has exactly one category from that list. Count `PropertyAtom::property_constraints`
    on the member's outer atom, which includes both sides of an array suffix.
    A category only on a nested member or union alternative does not assign a
    category to the outer member. A bare property union therefore lacks an
    outer annotation. Classify the built-in failures as typed catalog
    failures at the namespace declaration or the direct member key.
    `shipped.rs::accept_catalog` applies the same verdict during artifact
    admission before comparing the `current` shape, so a bad `ctx`
    annotation reports its member. Validate stored lists for nonempty,
    unique trimmed names, optional nonblank trimmed descriptions, positive
    source coordinates, and effective annotation membership. Share
    record-list admission between `GlobalCatalog::from_record` and
    `from_host_record`, including the separately recorded host extension.
    Report a located record pointer on refusal.
    `Registry::global_catalog` already falls back on catalog-section
    refusal. Leave metadata outside `catalog.rs::same_shape` and preserve
    the prerequisite's direct member provenance for DMLS definition links.

11. **Regenerate by dependency order.** Increment each landed
    `PREPARATION_REVISION` once for this change in
    `simplified-schema/lib/src/shipped/registry.rs` in Phase 2, and
    `darkmatter/lib/src/markdown/schemas/shipped.rs` and
    `claudine/lib/src/composition/schema/shipped.rs` in Phase 4. Run the root
    generator at both checkpoints so downstream readers see the current
    envelope during diagnostics work and the revised records during report
    work. Confirm source
    inventories include `namespace-schema.yaml` and the relocated `ctx`
    declaration and shared partial through the existing embedded inputs.
    Source preparation uses the existing fresh lower artifact and uncached
    preparation mode during generation, and the existing catalog-level
    fallback cache at runtime. Keep the global wire version. The artifact
    preparation revisions, source fingerprints, and dependency headers
    already make the changed records stale. The root generator refreshes
    them in order together with Claudine's lifecycle artifact.

12. **Keep one ordered group view.** In
    `markdown/compose/context/catalog.rs`, retain
    `context_variable_descriptors() -> &'static [ContextVariableDescriptor]`
    in resolved declaration order and keep its existing `category: &'static str`
    field borrowed from the admitted list. Remove `subsection`,
    `grouping_for`, and `CONTEXT_VARIABLE_GROUPING`. Add
    `context_variable_groups() -> &'static [ContextVariableGroup<'static>]`
    and re-export the function and type from `context/mod.rs`. The group's
    fields are `category: &'a NamespaceCategory` and
    `members: Vec<&'a ContextVariableDescriptor>`. Its
    `from_descriptors(categories, descriptors) -> Vec<Self>` constructor
    walks list order and collects matching descriptors in input order,
    omitting empty groups. Cache the shipped projection alongside the
    descriptor cache. Use the same constructor for the interleaved report
    fixture, so it exercises production grouping.
    The catalog currently has one descriptor cache and declaration-order
    consumers in `context/current.rs`, `expression/catalog/roots.rs`,
    `expression/scope/projection.rs`, and
    `dmls/src/overlay/expressions.rs`; all keep that view. Migrate direct
    `subsection` readers in Claudine's context command, `md`'s context
    renderer, `git_context_integration.rs`, and DMLS's `lsp_session.rs`.
    Keep the old subsection field and lookup as a compatibility bridge
    during Phase 4. Delete both after the Phase 5 renderer and test
    migration. This keeps Phase 4's CLI and DMLS builds valid.
    In the DMLS test that samples Git and conflict properties, use
    `branch`, `recent_commits`, and `merge_conflicts` explicitly.
    The capture work table lives in `context/capture/groups.rs` and is
    independent of presentation. The spec's prepared-catalog section
    explicitly rules out a performance spike.

13. **Keep existing output entry points.** Replace
    `claudine context`'s contiguous grouping helper with the public group
    view in both renderers. Use one existing `Prose` category heading and
    `Table` per group. Keep `render_values_report_with`'s injected capture,
    shared widths, value presentation, footers, and the expression and
    side-effect reports. For `md`, use a single
    `context_catalog_markdown` with level-three category headings and one
    flat list per group. Call it from both `SchemaAboutReport::context_variables`
    and the `context_variables` section branch in `about_markdown`. HTML
    already renders the Markdown-derived tree. The marked docs block uses
    that same helper. In `markdown/output/command/schema_about.rs::AboutData::catalog`
    flatten `context_variable_groups()` while retaining all existing entry
    keys, values and detail types. Formatted terminal, plain, Markdown,
    Markdown Plus, and HTML include context only under `-v`. JSON, JSON5,
    YAML, and TOML include it at both verbosity levels. The renderer and
    data paths already separate at `run_about`.

### Input Robustness Matrix

Every invalid shape yields a located refusal, runs no document or provider,
and publishes no catalog from the refused input. A refused shipped section
uses the existing embedded fallback. Exercise decisions once per shared
validator at its public result.

- **Written namespace list** — Use a real `kind: namespace-schema` fixture
  with an ordered list containing a trimmed name, a description, and a
  quoted numeric name `"5"`. Apply single edits for omitted, explicit null,
  YAML `categories:`, scalar, mapping, empty sequence, one bad element
  beside a good element, a list of only bad elements (including numeric
  `5` and a null entry), blank name, blank description, and a trimmed
  duplicate. Omission and both null spellings admit unrestricted names.
  The valid written strings in the control preserve
  order and trimmed data. Assert the list/entry position and the duplicate's
  first-entry link. Cover bare `5` and quoted `"5"` explicitly.
- **YAML loader** — Use the same positive fixture and existing loader tests.
  Add namespace coverage for a duplicate `categories` key, valid YAML
  followed by invalid content, and a second YAML document. Retain a valid
  flow-list case, and exercise an inherited diagnostic with BOM/CRLF and a
  non-ASCII prefix on a source line. Test the shared YAML load verdict once.
  Installed and embedded bundle boundary tests exercise the namespace
  wiring with a positive control and one raw wrong entry.
- **Prepared category record** — Mutate the real artifact one field per
  case via the test helpers in `darkmatter/lib/tests/l1/shipped_artifacts.rs`.
  Cover a missing `categories` key, wrong field type, a mixed list and one
  containing only invalid entries, empty list, missing or wrong entry
  fields, blank name/description, trimmed duplicate, zero/wrong
  coordinates, and a category made unknown by editing the list. Explicit
  null is valid for an uncategorized namespace; null for the built-in
  `ctx` is a refusal. Use an accepted control and check refusal plus
  fallback at `Registry::global_catalog`. The existing shipped JSON loader
  tests cover duplicate object keys and trailing content; extend the
  existing shared loader test with a category record when proving the new
  required key.
- **Public wiring** — Test the full source shape matrix through Simplified
  Schema's public parser/preparation or whole-file result in process.
  Test installed and embedded refusal through their public registration
  outcomes. Spawn `md schema validate` only for a valid namespace, a raw
  bad numeric entry, and the invalid inherited fixture. Check exit status,
  file and coordinates, structured reason and related sites on the
  inherited case, and unchanged inputs. Exercise DMLS with the same
  inherited schema/namespace contents.

- [x] **Record Baseline**
  - Confirm the relocated sources, embedded namespace preparation, and
    built-in provenance from the prerequisite are in the implementation
    baseline. Capture the original 100 property rows from the current
    shared type in the implementation log as ordered names and existing
    type/flag/default/description metadata. Use the spec's exact member
    list to check the inventory, and retain the two `current` extension
    names as controls.
  - Inspect the existing artifact and counter tests named below and record
    their baseline results using `just test-slice`. The new tests are L1
    and exercise CLI output or protocol messages without a visible terminal,
    a browser window, or live services.

## Phase 2 — Admit and validate namespace categories

- [x] **Admit Written Lists**
  - Implement rules 3–4 with the raw shape check shared by envelope, bundle,
    and whole-file validation. Keep namespace metadata order and precise
    entry positions. Add the source list and YAML loader cases in
    `simplified-schema/lib/tests/l1/namespace_categories.rs` and register it
    in the L1 `main.rs`. Use the public parse/preparation result to check
    the raw shape and authored metadata.
  - Define the typed category error and its display in Simplified Schema
    here. The parser supplies the blank and duplicate entry cases, and
    effective-member validation supplies the undeclared case.
  - Keep `namespace-schema` a catalog input outside `$schema` targeting
    and named-type imports. Check the existing schema and callable
    characterization cases for compatibility.

- [x] **Validate Effective Members**
  - Implement the category origin and shared verdict from rules 5–7. Cover a
    direct annotation, an unused local type, an imported alias and
    inherited member, an overriding local property, pattern members, list
    elements, union arms, and a reachable recursive type. Use one imported
    library with an unused disallowed annotation and a separate invalid
    annotation reached via `$extends`. Assert the writer's authored path
    and source span plus the importing list site. Prove a casing mismatch
    fails and a local override admits the same library.
  - Use Simplified Schema's buffer/open work counters to assert an inherited
    diagnostic causes no additional source open. Exercise the embedded
    entry using supplied bytes and retain the same behavior with unsaved
    `SourceBuffers` on the file entry. Cover the before/after array
    constraint addresses, a union nested in a list, and duplicate entry
    related information.

- [x] **Register Category Errors**
  - Add the Darkmatter `schema_classification` and `schema_detail` cases
    and event templates from rule 8 in the same phase as the new
    `SchemaError` variant. Update exhaustive matches for the new variant
    before running the cross-crate artifact generator. Keep file and host
    attachment work in Phase 3.
  - Increment Simplified Schema's preparation revision and run
    `just shipped-schemas` from the repository root. Run
    `just user-event-catalog --write` from `darkmatter/`.
  - From `simplified-schema/`, run
    `just test-slice 'test(/^namespace_categories::|^yaml_schema_envelope::|^object_composition::/)'`.

## Phase 3 — Preserve typed diagnostics across entry points

- [x] **Preserve Namespace Refusals**
  - Carry category failures through kind validation and host preparation as
    prescribed in rules 8–9. Use the existing `Refusal::with_error` path and
    `registration_diagnostic` projection, with the typed category payload
    and related locations retained. A refused namespace with a readable
    identity still participates in the existing duplicate name/extension
    checks.
  - Add in-process typed event tests in
    `darkmatter/lib/tests/l1/{user_event_schema_producers,host_namespaces,embedded_registration}.rs`.
    Test positive bundle loading, local duplicate links, inherited refusal
    from a verified member, and a `current` extension whose own category is
    outside the built-in list. The host keeps its independent reserved-root
    checks for declaring and extending `ctx`.

### Wave 1

- [x] **Render Validation Findings**
  - Own the `md` YAML validation renderer and its output schema. Add the
    CLI controls in `darkmatter/cli/tests/l1/schema_validate_yaml.rs` and
    preserve the existing schema validate envelope on unrelated cases.
    Check that a working bundle's namespace file produces the same
    `undeclared_category` detail and two sites via direct validation and
    the host diagnostic path.

- [x] **Project Editor Findings**
  - Own the DMLS whole-YAML and registration projections. In
    `darkmatter/dmls/tests/l1/yaml_document_session.rs` assert the importing
    document's diagnostic range, imported annotation link, and registered
    detail. Edit the imported source in an unsaved buffer and confirm the
    verdict updates. Use the host registration session coverage for the
    corresponding installed refusal and its related information.
  - In `registered_error_codes.rs` assert completion of
    `category`, `property`, and `namespace_file` under
    `err.code == 'schema/unknown'`. Verify the valid handler guard and a
    misspelled detail property. Include the inherited-category reason in
    the lifecycle event assertions.

### After Wave 1

- [x] **Check Diagnostic Parity**
  - Run Darkmatter slices for `schema_validate_yaml`,
    `yaml_document_session`, `registered_error_codes`,
    `host_namespaces`, and `user_event_schema_producers`. Compare reason,
    property path, annotation source, and list source across the surfaces.
    Run `just user-event-catalog --check`.

## Phase 4 — Prepare and ship the context catalog

- [x] **Migrate Shared Declarations**
  - Apply the source edits in rule 2. In built-in namespace assembly and
    catalog record admission, apply rule 10 to the provided definition before
    publishing it. Record the source coordinates in the namespace metadata.
    Route a malformed loaded section through the existing catalog refusal
    and fallback without requiring a checkout.
  - Exercise built-in source preparation with an omitted list, an omitted
    annotation, and a repeated annotation surviving expansion (an imported
    named scalar with an inherited category plus a categorized use site).
    Use two annotations with the same spelling to prove cardinality is
    counted. Also use a direct member with only a categorized nested
    property. Assert the namespace or member site and typed reason. Keep
    the host category record round trip and the existing catalog namespace
    shape checks.

- [x] **Project Cached Groups**
  - Introduce the descriptor and group projections in rule 12, keeping
    the temporary subsection bridge for the Phase 5 readers. Update
    `git_context_integration.rs` to assert the real categories.
    Retain `projected_descriptors_match_base_schema`,
    `every_descriptor_has_a_captured_runtime_key`,
    `capture_shape_matches_projected_type` and
    `catalog_access_performs_no_capture`. Replace `grouping_map_is_total`
    with a test comparing the prepared annotations, descriptor fields, and
    flattened groups. Compare source and loaded-artifact projections.
  - Exercise the group function with categories `Second, Empty, First`
    and interleaved members `First.a, Second.b, First.c`. Expect two
    groups and rows `b` then `a, c`. Run
    `branch_capture_does_no_history_or_network_work` and existing
    `fm_namespace_contract` and isolation regressions. Add an equality
    check erasing only `x-darkmatter-category` from the baseline
    validation projection and compare with Phase 1 metadata. Check
    `ctx` and base `current` resolved shapes side by side.

- [x] **Refresh Shipped Artifacts**
  - Increment the two downstream revisions per rule 11 and run root
    `just shipped-schemas`. Add the artifact
    matrix and check that accepted, stale, and missing artifact cases expose
    equal descriptor rows, category descriptions/order/locations, and
    declaration positions through the prepared catalog. The fallback test
    uses compiled sources and the in-memory registry. Assert the existing
    preparation and capture counters at the catalog and report boundaries.
  - Run the area `just shipped-schemas --check` commands and the
    `global_catalog`, `shipped_artifacts`, and context catalog slices.

## Phase 5 — Move report and editor consumers

### Wave 2

- [x] **Render Claudine Tables**
  - Own `claudine/cli/src/commands/context/mod.rs` and
    `claudine/cli/tests/l1/context_command.rs`. Use the public view in both
    reports and retain the existing column code and formatting. Assert the
    eleven headings, one row per descriptor, and one table with
    `dirty_files`, `merge_conflicts`, and `dirty_source_code_files` in
    order. Pass the interleaved fixture through both renderer paths to
    show actual table boundaries and that the empty heading is omitted,
    using `ContextVariableGroup::from_descriptors` and an in-process
    renderer test with supplied groups and an injected values capture.
    Keep the single-capture regression, exact value formatting checks, and
    the expression/side-effect report tests.

- [x] **Render Schema References**
  - Own `darkmatter/cli/src/commands/schema/about.rs`,
    `darkmatter/lib/src/markdown/output/command/schema_about.rs`, and the
    schema-about/output tests. Implement rule 13. In the existing L1
    output tests assert one category heading and a flat list per group in
    terminal, Markdown, and HTML output. Assert the category and member
    order against an explicit list of section headings plus representative
    boundary members. Cover the nonverbose formatted absence and compare
    structured keys and row order at both verbosity levels. Test all data
    targets through the existing command output harness.
  - Replace the text between the existing generated context markers in
    `darkmatter/docs/topics/state-management/context-variables.md` with
    the exact `context_catalog_markdown` output. Use the catalog drift
    test's generated block and rerun
    `context_variables_doc_matches_generated_catalog`.

- [x] **Verify Editor Members**
  - Own the DMLS member tests, including `lsp_session.rs` and
    `current_member_sites.rs`. Exercise completion order, hover and typed
    expression checking from `ctx` and `current`. Use the prerequisite's
    provenance navigation to prove `ctx.branch` lands on the member token
    in `darkmatter/registration/partials/context-variables.yaml` in a
    checkout. Keep the existing behavior without a matching source checkout.
    Assert that hosts can access the two PID members only under `current`,
    with `claudine/cli/tests/l1/current_boundaries.rs` remaining the CLI
    guard.

### After Wave 2

- [x] **Remove Subsection Bridge**
  - Remove the public field, the transitional lookup, and the Rust
    grouping table from the context catalog. Verify that the report
    renderers now depend on group metadata alone.

- [x] **Check Report Agreement**
  - Run the `context_command`, `current_boundaries`, `schema_about`,
    `output_commands`, and DMLS member slices after Wave 2. Check that the
    grouped report order matches the structured output and that the editor
    still enumerates the declaration-order catalog.

## Phase 6 — Publish references and verify the implementation

### Wave 3

- [x] **Document Claudine Context**
  - Own `claudine/docs/topics/state-management/context-variables.md`,
    `claudine/docs/use-skills/use-claudine/{cli,composition}.md`, and
    `.claude/skills/claudine/{cli-reference,cli-commands}.md`. Replace
    grouping-table instructions and describe adding `category(File Changes)`
    in the shared type and adding a heading in `registration/ctx.yaml`.
    Document one table per category, authored member order, and
    demand-driven capture.

- [x] **Document Darkmatter Contracts**
  - Own the prose outside the generated block in
    `darkmatter/docs/topics/state-management/context-variables.md`, and
    update `darkmatter/docs/cli/schema.md`,
    `darkmatter/docs/topics/{host-registration,schemas/definition}.md`,
    and `darkmatter/docs/errors/user-events.md`. Describe mode visibility
    and structured ordering for scripts. Show an importing namespace, an
    annotation with wrong casing, and how to repair the pair from both
    locations. Include the lifecycle guard using
    `err.code == 'schema/unknown' && err.detail.reason == 'undeclared_category'`.
  - Update `.claude/skills/darkmatter/{schema,library-surfaces,dmls}.md`
    and caller skill sources
    `darkmatter/docs/use-skills/use-darkmatter/{authoring,cli}.md` and
    `darkmatter/docs/use-skills/use-dmls/features.md` with the category
    declaration, navigation or diagnostics appropriate to each audience.

- [x] **Document Schema Categories**
  - Own `simplified-schema/docs/topics/language/{schema-documents,types}.md`,
    `simplified-schema/docs/topics/{custom-vocabulary,diagnostics}.md`,
    `simplified-schema/README.md`, and
    `.claude/skills/simplified-schema/{SKILL,schema-documents}.md`. Explain
    namespace list admission, exact matching, the effective-schema walk,
    and the import diagnostic with two locations. Show a compact
    `category(Repository)` example and distinguish the namespace list's
    validation role from the non-asserting JSON Schema property annotation.

### After Wave 3

- [x] **Publish Caller Skills**
  - Run `just publish-skills` in `darkmatter/` and `claudine/`.
    Inspect the published category and lifecycle examples for unintentional
    interpolation. Use fenced examples or the repository's literal
    interpolation syntax in caller sources to preserve the intended text.

- [x] **Verify Required Checks**
  - From each of `simplified-schema/`, `darkmatter/`, and `claudine/`,
    run `just shipped-schemas --check`, `just test`, and `just lint`.
    From `darkmatter/` also run `just user-event-catalog --check`.
    Use the normal repository CI scope and environment rules for
    cross-platform evidence. All new checks are hermetic L1 checks, and no
    new workflow, CI gate, or test tier is required.
  - Review edits to each touched symbol's docs and comments. Search affected
    source and guidance for `CONTEXT_VARIABLE_GROUPING` and
    `descriptor.subsection`. Audit the input paths for silent defaults,
    collapsed nulls, and filtered malformed entries. Run `git diff --check`
    and inspect the generated catalog and reference diff.

- [x] **Record Completion**
  - Record acceptance evidence and any departures in
    `implementation-log.md`, including the exact commands and their
    results. Mark each finished task. After all checks pass, set
    `implemented: true` and `implemented-by` on the spec, and set
    `completed-phase: 6`, `implemented: true`, `source-code`, and
    `documentation` on the plan and implementation log as required by the
    implementation workflow. Leave the feature in its active directory
    for review.