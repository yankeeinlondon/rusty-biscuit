---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-12-05-ctx-namespace/spec.md
plan: claudine/features/2026-12-05-ctx-namespace/plan.md
implemented-by: claude/opus
started-phase: 1
decisions-for-review:
    - |-
        Where category origins come from when a namespace schema is read from
        disk. The plan asks that each category annotation keep the file and
        place it was written in through import expansion. Rather than rewrite
        the disk path to resolve already-parsed shapes, preparation still
        resolves from YAML and, only while a namespace document with a
        `categories` list is being prepared, stamps each annotation with its
        source as the import engine expands it (a scoped, thread-local switch;
        all other resolution is untouched). The alternative, carrying parsed
        shapes through the import engine, is a larger refactor of the resolver
        with no observable difference for authors. If the reviewer prefers it,
        `resolve/namespace_categories.rs` stamping and its two hooks in
        `resolve.rs` would be replaced; the error types and tests stay.
    - |-
        How an undeclared or malformed category reaches callers of namespace
        preparation. The spec names the error (`SchemaError::NamespaceCategory`)
        but not the wrapper. It is carried inside the existing
        `NamespaceDocumentError::Invalid` rather than a new
        `NamespaceDocumentError` variant, so existing callers that already
        report `Invalid` show it without changes. A new variant would make the
        case matchable without looking inside, at the cost of touching every
        caller's match. Switching later is a small, mechanical change.
    - |-
        Which extra location an undeclared-category error points at. For an
        annotation inherited from an imported library type, the error's main
        site is the annotation in the library and its `related` site is the
        namespace's own `categories:` list; for an annotation written in the
        namespace itself only the annotation's site is given (the list is in
        the same file a few lines away). Where the source map has no entry for
        a deeply nested position (a union inside a list), the annotation is
        located by searching the enclosing type's text for `category(Name)`.
        Alternatives: always add the list site, or give a less precise site
        for nested unions. Changing either is local to `undeclared()` and
        `annotation_span()` in `resolve/namespace_categories.rs`.
    - |-
        How a related location of a category failure is labeled. The host
        warning, `md schema validate`, and the editor all need a short label
        for the second place ("the namespace's `categories:` list", or "the
        first declaration, `categories[0]`" for a repeated entry). The label
        is produced once, by `CategorySite::related_note()` in Simplified
        Schema, next to the error it describes (as the callable-catalog
        error's related sites already carry a `message`). Alternatives: a
        typed role on the site (`List` / `FirstEntry`) that each surface words
        itself, or wording in Darkmatter only. Changing it touches that one
        method and the label assertions in the host, CLI, and DMLS tests.
    - |-
        What the host warning's compatibility reason says for a category
        failure. The plan asks for the typed error to be kept; the warning's
        published event is the `schema/*` event of that error. The older
        `integration/malformed` facts it replaces still exist on
        `RegistrationReason::NamespaceInvalid`, which now also holds the typed
        error (`category`) and reports `failure: envelope` with `cause` set to
        the category reason (`undeclared_category`, …). A new `failure` token
        (`categories`) was not added, because no event carries these facts
        any more and the `integration/malformed` template enumerates the
        tokens. If a reviewer wants the token, it is one line in
        `namespaces.rs` plus the template's enum.
    - |-
        Where a broken categories record in the shipped catalog is reported.
        The plan says artifact admission applies the built-in `ctx` rule
        before comparing `current` with `ctx`, so a bad annotation is reported
        at its member. The stored list is now checked first (its shape and
        that it names every annotation the definition carries), and only then
        the built-in rule. So a list edited to drop a used name is reported at
        `/globals/1/categories` with a message naming the member
        (`ctx.cwd has category(Invocation), which the list does not name`),
        while a member annotation that is missing or repeated is reported at
        `/globals/1/definition`. The alternative, the built-in rule first,
        would report a broken list (for example a duplicate) as a member
        problem instead of at the bad entry. Reversing the order is two lines
        in `shipped.rs::accept_catalog` plus four test pointers.
    - |-
        Category annotations no longer count as part of a type for expression
        checking. Not in the plan: the full suite showed the editor typing
        `ctx.today` as `date(category(Date and Time))` instead of `date`,
        because Simplified Schema's type-identity helper removed
        `example(...)` but not `category(...)`. Both
        `narrowing::type_identity` and `has_ordinary_constraints` now treat a
        category like an example, matching the spec's rule that categories do
        not take part in expression checking. The alternative, stripping
        categories only from `ctx` members in Darkmatter's projection, would
        leave the same problem for every host schema that uses `category`.
        Reverting means removing one line from each list and accepting the
        changed type text.
    - |-
        How a namespace's category list is stored in the shipped catalog.
        The plan gives the entry fields (name, nullable description, line,
        column, as a closed record) but not where the encoding lives. The
        existing `simplified_schema::NamespaceCategory` gained the serde form
        directly, so the catalog stores the same type the parser produces and
        `GlobalDeclaration::categories()` returns it unchanged. The
        alternative, a Darkmatter-only record type converted on read and
        write, keeps Simplified Schema free of storage concerns at the cost of
        a second type and two conversions. Switching is local to `catalog.rs`
        and the derive in `standalone.rs`.
    - |-
        The shape of the temporary subsection bridge. The plan keeps the old
        `subsection` field and its lookup until Phase 5. The 100-row Rust
        grouping table was replaced now by a 27-row name-to-subsection table
        (`SUBSECTION_BRIDGE`) holding only members that had a label, so the
        category column that the schema now owns cannot drift in the
        meantime. Phase 5 deletes the bridge either way.
    - |-
        How the "equal descriptor rows" for accepted, stale, and missing
        artifacts are checked. Descriptors are cached once per process from
        whichever catalog the process accepted, so a test cannot project them
        from a second, refused registry. The test compares the categories,
        positions, and `ctx` definition the accepted and fallback catalogs
        serve (descriptors are a pure projection of those) and checks that
        the process's report groups match the accepted catalog's `ctx`
        member by member. The alternative was a public "descriptors of this
        catalog" function used only by tests. Adding it later would let the
        test compare descriptor rows directly.
    - |-
        Editor hover for `current.` members hid the category but kept the
        other markers. Adding `category(...)` to every context member made the
        editor's hover and completion text for `current.branch` and similar
        members read `string(generated;category(Repository))`. The plan said
        only that the editor should keep working. I removed just the
        `category(...)` marker from that text, so it still shows `generated`
        and `required` as before. The alternative is to show the bare type
        through the same reduction the type checker uses, which would also
        drop `generated`, `required` and `default`; that is tidier but
        changes what existing hovers say. Choosing it means editing
        `member_summary` in the editor and updating the hover tests that
        pin the current text.
    - |-
        I rewrote one context description outside the plan. `ctx.hash` said
        `'<frontmatter>-<body>'` with plain quotes, and every Markdown
        rendering of the catalog (the schema reference and the docs block)
        read `<frontmatter>` as HTML and broke the line. I put the text in
        backticks and regenerated the shipped artifacts and the test goldens
        that copy the description. The alternative is to escape angle
        brackets in the renderer instead, which protects every future
        description but needs care around code spans. Reverting means
        restoring the quotes and rerunning `just shipped-schemas` and the
        two golden bless variables.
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

# Implementation Log for 2026-12-05-ctx-namespace (6 phases)

## Phase 1

Phase 1 records the implementation baseline. It changes no source, docs, or
skills; the only files written are this log and the plan's checkboxes and
frontmatter.

### Prerequisite is in the baseline

`2026-12-05-built-in-schema-registration` (in `darkmatter/fixes/`) has all six
phases checked and `completed-phase: 6` on its log. Its last commits are
`13ac538c3` (embedded namespace preparation), `24c0a5b83` (built-in globals
from embedded namespaces), and `68ecd435d`. Its second review cycle
(`review-iterations: 2`) left about 180 **uncommitted** edits in this
worktree (Darkmatter user-event templates, docs, skills, Claudine and
Darkmatter source). They are not this feature's work and were left untouched;
the only one in this plan's area is a comment-only change to the header of
`darkmatter/registration/partials/context-variables.yaml`. Because of them,
the uncommitted tree is **not** exactly this phase's changes.

The seams rule 1 names are present:

| Seam | Where |
| --- | --- |
| `ctx` namespace declaration | `darkmatter/registration/ctx.yaml` (`description: context captured once at the start of the document's lifecycle`, `$extends: context@./partials/context-variables.yaml`, no `categories`) |
| base `current` declaration | `darkmatter/registration/current.yaml` (same `$extends`) |
| shared type library | `darkmatter/registration/partials/context-variables.yaml` (`types.context`, 100 members, plus `recent-commits`) |
| `fm` isolation | `darkmatter/registration/partials/fm.yaml:38` `ctx: "context(isolated)@./context-variables.yaml"` |
| Claudine extension | `claudine/registration/current.yaml` (`extend: true`; `claudine_pid`, `agent_pid`) |
| built-in assembly | `darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs` |
| catalog from sources | `catalog.rs:401` `GlobalCatalog::from_namespace_sources` |
| embedded preparation | `simplified-schema/lib/src/resolve.rs:525` `prepare_embedded_namespace_document` |
| declaration/member provenance | `catalog.rs:208` `GlobalProvenance`, `GlobalDeclaration::provenance()` |
| old layout gone | `darkmatter/schemas/darkmatter.yaml` and `CURRENT_BASE_PATH` no longer exist |
| still to remove (Phase 5) | `CONTEXT_VARIABLE_GROUPING` and `ContextVariableDescriptor::subsection` in `darkmatter/lib/src/markdown/compose/context/catalog.rs` |
| not yet admitted (Phase 2) | `categories` is absent from `simplified-schema/schemas/namespace-schema.yaml` |

### Original member inventory

Parsed from `types.context` in the shared type. The ordered names equal the
spec's assignment table exactly (100 names, same order, compared by script);
the category column is the spec's planned assignment, not yet in the source.
No member declares a `default(...)`. Flag combinations: `generated, required`
on 69 members, `generated` alone on 30, and `integer` additionally on
`timestamp`, `timestamp_ms` (required) and `cpu_cores` (not required).
Imported `recent-commits` is the type of `recent_commits`; `depends_on` and
`used_by` are `object[]`. The two `current` extension members
`claudine_pid` (`number(integer; min(1); required)`) and `agent_pid`
(`number(integer; min(1)) | null`) are the controls that must stay out of
`ctx` and `claudine context`.

| # | Member | Type | Flags | Default | Planned category | Description |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `cwd` | `string` | `generated` | — | Invocation | Absolute launch directory captured when the composition request began, or null when ambient capture failed. |
| 2 | `self` | `string` | `generated` | — | Document | Absolute canonical native path of the root document, or null for URL and in-memory roots. |
| 3 | `last_updated` | `datetime` | `generated` | — | Document | Filesystem modification time of the root document, or null when unavailable or for URL and in-memory roots. |
| 4 | `hash` | `string` | `generated` | — | Document | The root document's '<frontmatter>-<body>' xxHash of its source as loaded, matching `md hash`, or null for URL and in-memory roots. |
| 5 | `id` | `string` | `generated`, `required` | — | Document | xxHash identifying this execution of the root document: its source, ctx.timestamp_ms, host name, repository name, and a per-execution random nonce. |
| 6 | `sid` | `string` | `generated`, `required` | — | Document | Full hexadecimal BLAKE3 digest of the same inputs as ctx.id. A cryptographic digest, not a secret. |
| 7 | `now` | `datetime` | `generated`, `required` | — | Date and Time | Local date and time in ISO-8601 format. |
| 8 | `now_utc` | `datetime` | `generated`, `required` | — | Date and Time | UTC date and time in ISO-8601 format. |
| 9 | `today` | `date` | `generated`, `required` | — | Date and Time | Local date in ISO-8601 format. |
| 10 | `today_utc` | `date` | `generated`, `required` | — | Date and Time | UTC date in ISO-8601 format. |
| 11 | `yesterday` | `date` | `generated`, `required` | — | Date and Time | Local date for yesterday in ISO-8601 format. |
| 12 | `yesterday_utc` | `date` | `generated`, `required` | — | Date and Time | UTC date for yesterday in ISO-8601 format. |
| 13 | `tomorrow` | `date` | `generated`, `required` | — | Date and Time | Local date for tomorrow in ISO-8601 format. |
| 14 | `tomorrow_utc` | `date` | `generated`, `required` | — | Date and Time | UTC date for tomorrow in ISO-8601 format. |
| 15 | `day` | `string` | `generated`, `required` | — | Date and Time | Full day of week name, local time. |
| 16 | `day_utc` | `string` | `generated`, `required` | — | Date and Time | Full day of week name, UTC. |
| 17 | `day_abbr` | `string` | `generated`, `required` | — | Date and Time | Abbreviated day of week name, local time. |
| 18 | `day_abbr_utc` | `string` | `generated`, `required` | — | Date and Time | Abbreviated day of week name, UTC. |
| 19 | `year` | `string` | `generated`, `required` | — | Date and Time | Current year, local time. |
| 20 | `year_utc` | `string` | `generated`, `required` | — | Date and Time | Current year, UTC. |
| 21 | `month` | `string` | `generated`, `required` | — | Date and Time | Current month as a zero-padded number, local time. |
| 22 | `month_name` | `string` | `generated`, `required` | — | Date and Time | Current month name, local time. |
| 23 | `month_name_abbr` | `string` | `generated`, `required` | — | Date and Time | Abbreviated current month name, local time. |
| 24 | `day_of_month` | `string` | `generated`, `required` | — | Date and Time | Current day of month. |
| 25 | `day_of_month_suffixed` | `string` | `generated`, `required` | — | Date and Time | Current day of month with ordinal suffix. |
| 26 | `time` | `string` | `generated`, `required` | — | Date and Time | Local time in 12-hour format with AM/PM. |
| 27 | `time_military` | `string` | `generated`, `required` | — | Date and Time | Local time in 24-hour format. |
| 28 | `time_utc` | `string` | `generated`, `required` | — | Date and Time | UTC time in 12-hour format with AM/PM. |
| 29 | `time_military_utc` | `string` | `generated`, `required` | — | Date and Time | UTC time in 24-hour format. |
| 30 | `timezone` | `string` | `generated` | — | Date and Time | Local timezone abbreviation, or null when unavailable. |
| 31 | `timezone_offset` | `string` | `generated`, `required` | — | Date and Time | Local UTC offset. |
| 32 | `timezone_iana` | `string` | `generated` | — | Date and Time | Local IANA timezone name, or null when unavailable. |
| 33 | `start_of_week_sun` | `date` | `generated`, `required` | — | Date and Time | Start of the current Sunday-based week, local time. |
| 34 | `end_of_week_sun` | `date` | `generated`, `required` | — | Date and Time | End of the current Sunday-based week, local time. |
| 35 | `start_of_week_mon` | `date` | `generated`, `required` | — | Date and Time | Start of the current Monday-based week, local time. |
| 36 | `end_of_week_mon` | `date` | `generated`, `required` | — | Date and Time | End of the current Monday-based week, local time. |
| 37 | `start_of_week_sun_utc` | `date` | `generated`, `required` | — | Date and Time | Start of the current Sunday-based week, UTC. |
| 38 | `end_of_week_sun_utc` | `date` | `generated`, `required` | — | Date and Time | End of the current Sunday-based week, UTC. |
| 39 | `start_of_week_mon_utc` | `date` | `generated`, `required` | — | Date and Time | Start of the current Monday-based week, UTC. |
| 40 | `end_of_week_mon_utc` | `date` | `generated`, `required` | — | Date and Time | End of the current Monday-based week, UTC. |
| 41 | `season` | `string` | `generated`, `required` | — | Date and Time | Current meteorological season. |
| 42 | `timestamp` | `number` | `integer`, `generated`, `required` | — | Date and Time | Current Unix timestamp in seconds. |
| 43 | `timestamp_ms` | `number` | `integer`, `generated`, `required` | — | Date and Time | Current Unix timestamp in milliseconds. |
| 44 | `utc` | `datetime` | `generated`, `required` | — | Date and Time | Alias for now_utc. |
| 45 | `dow` | `string` | `generated`, `required` | — | Date and Time | Alias for day. |
| 46 | `dow_abbr` | `string` | `generated`, `required` | — | Date and Time | Alias for day_abbr. |
| 47 | `repo` | `string` | `generated` | — | Repository | Repository name from the preferred remote URL, or null when unavailable. |
| 48 | `repo_root` | `string` | `generated` | — | Repository | Absolute repository root path, or null when unavailable. |
| 49 | `branch` | `string` | `generated` | — | Repository | Current local Git branch name, or null outside a repository or at detached HEAD. |
| 50 | `worktree` | `string` | `generated` | — | Repository | Current linked Git worktree name, or null in the main worktree or outside a repository. |
| 51 | `recent_commits` | `recent-commits` | `generated`, `required` | — | Repository | Recent commits of the captured repository, newest first. Each element is one commit rendered exactly as `sniff repo recent-commits --plain` renders it (a multi-line block). `ctx.recent_commits` holds the last 10, captured at the start of execution; `recent_commits(count)` returns the newest `count`, evaluated at call time. Empty outside a repository. |
| 52 | `is_monorepo` | `boolean` | `generated`, `required` | — | Repository | Whether the current repository is a monorepo. |
| 53 | `package_root` | `string` | `generated` | — | Repository | Absolute current package root path, or null when unavailable. |
| 54 | `package_area_root` | `string` | `generated` | — | Repository | Absolute current package area root path, or null when unavailable. |
| 55 | `packages` | `string[]` | `generated` | — | Repository | Package names, or null when unavailable. |
| 56 | `package_areas` | `string[]` | `generated` | — | Repository | Package area names, or null when unavailable. |
| 57 | `current_package` | `string` | `generated` | — | Repository | Current package name, or null when unavailable. |
| 58 | `current_package_area` | `string` | `generated` | — | Repository | Current package area, or null when unavailable. |
| 59 | `area` | `string` | `generated`, `required` | — | Repository | Scoped area name. |
| 60 | `area_description` | `string` | `generated`, `required` | — | Repository | Human-readable scoped area description. |
| 61 | `area_root` | `string` | `generated`, `required` | — | Repository | Absolute scoped area root path. |
| 62 | `current_packages` | `string[]` | `generated`, `required` | — | Repository | Packages under the current directory. |
| 63 | `depends_on` | `object[]` | `generated`, `required` | — | Repository | Workspace-internal package dependencies. Each item is an object with a `package` (string) field and a `dependencies` (string[]) field listing the packages it depends on. |
| 64 | `used_by` | `object[]` | `generated`, `required` | — | Repository | Workspace-internal package reverse dependencies. Each item is an object with a `package` (string) field and a `users` (string[]) field listing the packages that depend on it. |
| 65 | `dirty_files` | `string[]` | `generated`, `required` | — | File Changes | Dirty file paths. |
| 66 | `merge_conflicts` | `string[]` | `generated`, `required` | — | File Changes | Repository-relative paths currently in an unresolved Git index state. |
| 67 | `dirty_source_code_files` | `string[]` | `generated`, `required` | — | File Changes | Dirty source-code file paths. |
| 68 | `staged_files` | `string[]` | `generated`, `required` | — | File Changes | Staged file paths. |
| 69 | `untracked_files` | `string[]` | `generated`, `required` | — | File Changes | Untracked file paths. |
| 70 | `dirty_packages` | `string[]` | `generated`, `required` | — | File Changes | Dirty package names. |
| 71 | `dirty_package_areas` | `string[]` | `generated`, `required` | — | File Changes | Dirty package area names. |
| 72 | `staged_packages` | `string[]` | `generated`, `required` | — | File Changes | Staged package names. |
| 73 | `staged_package_areas` | `string[]` | `generated`, `required` | — | File Changes | Staged package area names. |
| 74 | `current_package_has_staged_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package has staged files. |
| 75 | `current_package_area_has_staged_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package area has staged files. |
| 76 | `current_package_has_dirty_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package has dirty files. |
| 77 | `current_package_area_has_dirty_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package area has dirty files. |
| 78 | `programming_languages_in_repo` | `string[]` | `generated` | — | Languages | Programming languages in the repository, or null when unavailable. |
| 79 | `programming_language` | `string` | `generated` | — | Languages | Context-sensitive primary programming language, or null when unavailable. |
| 80 | `package_manager` | `string` | `generated` | — | Languages | Context-sensitive package manager, or null when unavailable. |
| 81 | `docs_readme` | `string[]` | `generated`, `required` | — | Documents | README paths, scope-filtered. |
| 82 | `docs_blast_radius` | `string[]` | `generated`, `required` | — | Documents | Docs with blast_radius frontmatter, scope-filtered. |
| 83 | `docs_drift` | `string[]` | `generated`, `required` | — | Documents | Docs at risk of drift from source changes. |
| 84 | `docs_skill` | `string` | `generated` | — | Documents | Repo-relative path to the best matching skill file, or null when unavailable. |
| 85 | `os` | `string` | `generated` | — | Operating System | Operating system name, or null when unavailable. |
| 86 | `hostname` | `string` | `generated` | — | Operating System | Host name reported by the operating system, or null when unavailable. |
| 87 | `os_distro` | `string` | `generated`, `required` | — | Operating System | Linux distribution name, empty on macOS and Windows. |
| 88 | `os_package_manager` | `string` | `generated` | — | Operating System | Primary system package manager, or null when unavailable. |
| 89 | `os_version` | `string` | `generated`, `required` | — | Operating System | Operating system version. |
| 90 | `memory_total` | `string` | `generated` | — | Hardware | Total system memory in bytes, or null when unavailable. |
| 91 | `memory_used` | `string` | `generated` | — | Hardware | Percentage of memory currently used, or null when unavailable. |
| 92 | `memory_avail` | `string` | `generated` | — | Hardware | Available system memory in bytes, or null when unavailable. |
| 93 | `cpu_cores` | `number` | `integer`, `generated` | — | Hardware | Number of logical CPU cores, or null when unavailable. |
| 94 | `cpu_arch` | `string` | `generated` | — | Hardware | CPU architecture, or null when unavailable. |
| 95 | `gpu` | `string` | `generated` | — | Hardware | GPU device names, or null when unavailable. |
| 96 | `tailnet` | `boolean` | `generated`, `required` | — | Network | Whether any host interface has an address in the CGNAT range 100.64.0.0/10 (Tailscale). Other VPNs and CGNAT ISPs using that range also report true. |
| 97 | `gateway` | `string` | `generated` | — | Network | Primary IPv4 gateway address, or null without a default route or when the default route has no gateway address. |
| 98 | `gateway_v6` | `string` | `generated` | — | Network | Primary IPv6 gateway address, with a %scope suffix for link-local gateways, or null without a default route or when the default route has no gateway address. |
| 99 | `agent` | `string` | `generated`, `required` | — | Agent | The agentic CLI provider being used in the current session. |
| 100 | `model` | `string` | `generated`, `required` | — | Agent | Active model identifier. A composing host can set its resolved model on `ComposeContext`. Otherwise the value comes from the trimmed `MODEL` environment variable, with `default` as the fallback. |

### Baseline test results

All named tests exist and pass on Linux before any change. The new tests are
L1 and exercise CLI output or protocol messages without a visible terminal,
a browser window, or live services.

`just test-slice` refuses to run in `simplified-schema/` (its `just test` does
not go through `_test_local_all`, and quoting a filter through `just test -E`
breaks the recipe's shell). As the prerequisite's phases did, its slice ran as
`cargo nextest run -p simplified-schema --features work-counters,terminal`,
the feature set its `just test` builds.

| Area | Filter | Result |
| --- | --- | --- |
| simplified-schema | `test(/^yaml_schema_envelope::\|^object_composition::\|^shipped_artifacts::/)` | 206 passed |
| darkmatter | `test(/^shipped_artifacts::\|^global_catalog::\|^embedded_registration::/)` | 167 passed |
| darkmatter | `test(/^git_context_integration::\|^fm_namespace_contract::\|^markdown::compose::context::catalog::\|…branch_capture_does_no_history_or_network_work$/)` (includes `projected_descriptors_match_base_schema`, `every_descriptor_has_a_captured_runtime_key`, `capture_shape_matches_projected_type`, `grouping_map_is_total`) | 40 passed |
| darkmatter | `test(/catalog_access_performs_no_capture$/)` (effects, schema about, context catalog) | 3 passed |
| darkmatter | `test(/^host_namespaces::\|^user_event_schema_producers::/)` | 60 passed |
| darkmatter | `test(/^schema_validate_yaml::\|^schema_about::/) \| test(/context_variables_doc_matches_generated_catalog$/)` | 69 passed |
| darkmatter | `test(/^output_commands::/)` | 184 passed |
| darkmatter | `test(/^yaml_document_session::\|^registered_error_codes::\|^current_member_sites::/)` | 85 passed |
| darkmatter | `test(/^lsp_session::/)` | 112 passed |
| claudine | `test(/^context_command::\|^current_boundaries::\|^shipped_artifacts::/)` | 147 passed |
| all three | `just shipped-schemas --check` | fresh (exit 0) |

No test in these slices was marked slow.

`namespace_categories` (Simplified Schema) does not exist yet; Phase 2
creates it.

### Gates

The scope calculator ran on this phase's own files (the plan and this log),
not on `git status`, because the tree also holds the prerequisite's
uncommitted review edits:

```sh
python3 scripts/ci/affected_scope.py \
  claudine/features/2026-12-05-ctx-namespace/plan.md \
  claudine/features/2026-12-05-ctx-namespace/implementation-log.md
```

It returned `packages: ["darkmatter"]`, `change_class: package`
(`changed test input read by package(s) darkmatter`: a Darkmatter test reads
feature documents). The gates were therefore run, for Darkmatter:

- `just test` in `darkmatter/`: 20664 passed, 10 skipped; `L1 run recorded:
  20664 test(s), none at or above 5.0s`
- `just lint` in `darkmatter/`: passed (including the `zed-dmls` wasm check)

Test scope: no source changed, so brackets 1 and 3 are empty (no changed
symbols, no seam change). Bracket 2 is the Darkmatter suite above. No
cross-OS check applies: the phase adds no OS-specific code and changes no
path handling, file-system access, or process spawning; other OSes are left
to the final phase.

Requirement-to-test mapping: this phase changes no behavior, so it adds no
tests. The baseline table above names the existing tests later phases extend
or replace (`grouping_map_is_total` is replaced in Phase 4).

## Phase 2

Phase 2 admits a `categories:` list on `kind: namespace-schema` documents,
checks every `category(...)` a namespace carries against it, and registers
the typed failure with Darkmatter's user events.

### What changed

**Written list (rules 3–4).**

- `simplified-schema/schemas/namespace-schema.yaml` declares optional
  `categories: string[](not-empty)`. `StandaloneSchemaEnvelope` admits
  `categories` on every envelope, and `allowed_keys` and
  `MemberKind::keys` list it for namespaces.
- `member_envelope.rs` now exposes the one raw shape check,
  `written_category_list` (`CategoryListFault`: not a list, empty, or an
  entry that is not a written YAML string). Bundle admission uses it for
  every kind; a namespace's bad entry is refused at its index (`below`).
- `yaml_documents::namespace_category_list_problem` turns that verdict into
  the existing envelope problem kinds (type mismatch at `/categories` or
  `/categories/N`, constraint violation for `[]`). It runs before soft
  conversion in `envelope.rs::admit_with` and in Darkmatter's
  `YamlContract::validate` namespace branch, so `- 5` is refused on every
  path and `- "5"` is the name `5`.
- `NamespaceSchemaDocument.categories: Option<Vec<NamespaceCategory>>`
  (`name`, `description`, one-based `line`, byte `column`), parsed by the
  existing `DocumentChecks::categories`. For a namespace, its blank-name,
  blank-description, and duplicate faults become typed
  `SchemaError::NamespaceCategory` errors (duplicate relates to the first
  entry), and the generic `named_types` category check is skipped (the
  namespace's full preparation owns membership).

**Effective members (rules 5–7).**

- `Constraint::Category` now holds `CategoryAnnotation`: a name plus a
  transient boxed `SchemaConstraintOrigin`. Serde stays the bare string
  (`#[serde(transparent)]`, origin skipped) and equality compares names.
- Stamping: while a namespace with a list is prepared, a thread-local scope
  (`resolve/namespace_categories.rs::stamping`) makes `expand_imports`
  stamp the namespace's own `$schema` and `types` annotations (including the
  no-import path) and makes `ImportEngine::expand_atom` stamp every
  expanded atom with the file that wrote it, before a use-site postfix
  merges. The origin rides on the annotation itself, so it survives
  aliasing, `$extends`, arrays, unions, and stored definitions.
- `namespace_categories::verdict` checks the unexpanded local `types` first,
  then the effective shape and every reachable stored definition (visited
  once), and reports the first undeclared name in traversal order. Both
  `resolve_namespace_document` (hence `prepare_namespace_document`) and
  `prepare_embedded_namespace_document` call the one
  `finish_namespace_categories`.
- Sites for local-file imports are positioned from text resolution already
  read: the disk path wraps resolution in `buffers::recording` (so unsaved
  `SourceBuffers` are what is located), and the embedded preparation path
  reads the supplied documents and shipped sources. Disk-based preparation
  also looks up shipped-source text to locate its imported annotations. An
  inherited annotation relates to the namespace's `categories:` list. An atom
  nested inside a type string with no spans of its own (a union arm inside a
  list) is located by searching its nearest enclosing declaration for the
  same `category(Name)`.

  **Review correction — 2026-12-11:** the original wording implied that
  disk-based preparation positions every imported annotation. A namespace
  with `categories: [Pass]` and `$extends:
  context@darkmatter:context-variables` was refused for `Invocation`, but,
  before the repair, `md schema validate --output json` reported a null annotation line and
  column and `context.cwd` rather than the authored `types.context.cwd`.
  Temporary L1 probes through the public preparation and registration APIs
  and a DMLS protocol session confirmed the missing position across those
  disk-based paths; embedded-source preparation retains the position. The
  probes were removed after verification. The implementation defect is
  recorded in the review; this note corrects the earlier record's claim.

  **Review 2 correction — 2026-12-11:** the paragraph still described the
  pre-repair failure as current behavior. The repaired disk resolver serves
  shipped text, and the CLI now reports `types.context.cwd` in
  `darkmatter/registration/partials/context-variables.yaml` at line 19,
  column 33, related to the importing namespace's list. Verified on Linux
  with `namespace_categories::files::a_shipped_import_refusal_is_located_in_the_shipped_text`,
  `namespace_categories::files::disk_and_embedded_preparation_locate_a_shipped_annotation_alike`,
  and `schema_validate_yaml::an_undeclared_category_inherited_from_a_shipped_type_is_located_in_the_shipped_partial`
  through the canonical area test recipes. Installed and embedded host
  namespace and extension cases, and DMLS protocol cases, passed too.

**Typed error and registration (rule 8, Phase 2 part).**

- `SchemaError::NamespaceCategory(Box<NamespaceCategoryError>)` with
  `NamespaceCategoryReason::{BlankName, BlankDescription, DuplicateName,
  Undeclared}`, a primary `CategorySite` and related sites (each with file,
  authored path, and an optional `SitePosition`: byte span, line, byte
  column, line prefix). Kept apart from `CallableCatalog`.
- Darkmatter `schema_classification` / `schema_detail`:
  `schema/malformed` (`blank_category_name`, `blank_category_description`),
  `schema/conflict` (`duplicate_category`, `name`), `schema/unknown`
  (`undeclared_category`, `category`, `property`, `namespace_file`). The
  three templates register the reasons and fields, and the
  `darkmatter.schema_error` producer contract claims `category` and
  `namespace_file`. Event placement and host/whole-file attachment stay in
  Phase 3.
- `PREPARATION_REVISION` 7 → 8 in `simplified-schema/lib/src/shipped/registry.rs`;
  `just shipped-schemas` regenerated the Simplified Schema, Darkmatter, and
  Claudine artifacts; `just user-event-catalog --write` verified 158
  templates and 172 classifications (no file changed).
- `simplified-schema/docs/topics/language/schema-documents.md` lists the new
  key and gains a short "Namespace categories" section, so the reference does
  not describe the old closed key set. The fuller reference work (diagnostics
  page, host-registration guide, worked fix) remains Phase 6's.

### Requirement-to-test mapping

All new tests are L1 (F1, in-process at the public API) in
`simplified-schema/lib/tests/l1/namespace_categories.rs` (registered in
`tests/l1/main.rs`), plus two Darkmatter L1 tests.

| Requirement | Tests |
| --- | --- |
| Written list kept in order with name, description, line, column; flow list | `namespace_categories::` list-order / flow-list tests |
| Absent, `null`, `~`, bare key → unrestricted (no check) | omitted/null/bare-key tests; `a_namespace_without_a_list_is_not_checked` |
| Invalid shapes (scalar, mapping, `[]`, mixed, every element wrong, null entry, mapping entry) → located admission error, no preparation | invalid-shape tests (pointer `/categories` or `/categories/N`, admission code, nothing prepared) |
| Bundle member refusal names the entry index | member-envelope `below` index test |
| Blank name / blank description | blank-name and blank-description tests |
| Duplicate after trimming, with related site of first entry | `a_trimmed_duplicate_is_refused_with_a_link_to_the_first_entry` |
| Loader document shapes (duplicate key, trailing content, second document, not a mapping) | YAML loader tests |
| `Constraint::Category` serde unchanged | serde round-trip test |
| Exact (case-sensitive) matching of inherited annotations; unreached library type ignored; local override admits | inherited/case/unreached/override tests |
| Direct annotation before and after `[]`; unused local type; nested inline, pattern, list, union, union-in-list; recursive definition | location tests asserting authored path and source text |
| BOM / CRLF / non-ASCII supplied bytes on the embedded entry | supplied-bytes test (column = byte prefix + 1) |
| Disk entry: site in the library that wrote it + related namespace list | `files::an_inherited_annotation_is_located_in_the_file_that_wrote_it` |
| Unsaved `SourceBuffers` are judged and located | `files::an_unsaved_library_buffer_is_judged_and_located` |
| Locating a refusal opens no further source | `files::an_inherited_refusal_opens_no_further_source` (work-counters) |
| Darkmatter kind validation judges the list as written | `yaml_kind_registry::a_namespace_category_list_is_judged_as_written` |
| Darkmatter event classification and fields | `user_event_schema_producers::a_namespace_category_failure_sends_its_reason_and_fields` |

### Gates and test scope

- Bracket 1: `hug blast-radius` was not used; the changed symbols were
  covered by targeted slices instead (`namespace_categories::`,
  `yaml_schema_envelope::`, `object_composition::`, `kind_envelopes::`,
  `member_envelope::`, `embedded_namespaces::`, `callable_catalog_envelopes::`,
  `envelope_admission::`, `shipped_artifacts::`, `envelope_null_carriers::`,
  `input_robustness::`: 334 passed) and the two Darkmatter tests.
- Bracket 2: simplified-schema `just test --no-fail-fast`: 2849 + 2368
  (minimal features) passed, none slow (rerun after the final edits).
- Bracket 3 (the seam changed: new `SchemaError` variant, `Constraint::Category`
  payload type, regenerated shipped artifacts, Darkmatter events): Darkmatter
  `just test --no-fail-fast` 20666 passed, none slow; Claudine
  `just test --no-fail-fast` 17851 passed, none slow.
- Claudine's first full run reported 60 failures and 3 timeouts in CLI tests
  (`tts_prewarm`, `dry_run_*`, `registrations_command`, …; panics such as
  `NotFound` on spawned files). It overlapped my `just lint` runs, which
  rebuilt the binaries those tests spawn. All 63 passed when rerun alone, with
  no code change, and a clean full rerun passed. Recorded as load/rebuild
  interference, not a defect.
- `just lint` passes in simplified-schema, darkmatter, and claudine. Clippy
  first flagged `result_large_err` on a test helper; it now returns
  `Box<NamespaceCategoryError>`.
- Scope calculator over the phase's files: packages claudine, darkmatter,
  simplified-schema, test-toolkit, claudine-cli, darkmatter-cli,
  darkmatter-lsp; change_class `package`, so the gates were required (all run;
  darkmatter-cli/-lsp ran within Darkmatter's `just test`, claudine-cli
  within Claudine's).
- Slow tests: none in any area.
- Cross-OS: this phase adds no `#[cfg]` code and changes no path handling,
  file-system access, or process spawning (it reads texts already recorded
  during resolution), so the cross-OS check is left to the final phase.

## Phase 3

### Preserve Namespace Refusals (done)

- Simplified Schema: `ValidationEvidence::NamespaceCategory(Box<NamespaceCategoryError>)`
  (`validation.rs`). `yaml_documents/semantic.rs::namespace_checks` no longer
  drops the typed cause: a category failure becomes a `KindCheck` problem whose
  evidence keeps both sites, placed at the file's own site (entry or
  annotation) or, for an annotation an imported file wrote, at this file's
  related `categories:` list site. The span is relative to the body, and
  `into_problem` adds the loaded offset (BOM), as for other findings.
- Darkmatter: `validation_detail` projects that evidence as the same
  `schema/*` event the schema error itself selects (new producer contract
  `darkmatter.validation_detail.namespace_category`).
- Host registration: `RegistrationReason::NamespaceInvalid` gained
  `category: Option<Box<NamespaceCategoryError>>`; `locate.rs` places
  `SchemaError::NamespaceCategory` at its own site (`category_site` converts
  the byte column to the character column and drops a BOM from the prefix).
  The `prepare_catalog` refusal adapter in `config/registration.rs` adds the
  related sites (`category_related_label`) and calls the existing
  `Refusal::with_error`, which now carries the refusal's related sites into
  the event record. A namespace refused for an undeclared category keeps its
  read identity, so it still takes part in the duplicate name/extension
  checks. `darkmatter.registration_schema` now lists `schema/conflict` and
  `schema/unknown` (its `into_diagnostic` adds `reference`/`name` to them).
- `located_diagnostic_guard.rs`: `Refusal::with_error` count 1 → 2 (the
  related site construction).
- Tests: `host_namespaces.rs` (positive list, duplicate linked to the first
  entry, inherited refusal from the verified library member with the list as
  related site and the typed event, duplicate-name participation, `current`
  extension against its own list, `ctx` still reserved),
  `embedded_registration.rs` (control + inherited refusal under `<acme>/…`),
  `yaml_kind_registry.rs` (whole-file local and inherited kind checks with
  evidence and their event). The Phase 2 test in
  `user_event_schema_producers.rs` already covers the typed error's event for
  all four reasons; the new whole-file and registration event tests sit beside
  the surfaces they exercise.

### Wave 1 (two parallel subagents, CLI and DMLS; merged and reviewed)

- **Render Validation Findings** (`darkmatter/cli`): `md schema validate`
  adds `at:` and `related:` lines under a category problem's bullet, and the
  structured row gains `code` and `detail` (read from the library's own event
  projection, `document_schema::validation_problem`, so the row and the event
  cannot drift), `location`, and `related` (`{message, file, line, column,
  span}`). The row's `line`/`column` stay in the validated document, and other
  problems keep their envelope unchanged (the 49 existing
  `schema_validate_yaml` tests pass unedited). Output schema
  `cli/schemas/output/schema-validate.yaml` declares `location: source` and
  `related: related-location[]`. It is compiled in with `include_str!` and is
  not a shipped artifact. Tests (one `md` spawn each, the inherited case two):
  `control_a_namespace_whose_annotations_use_its_categories_validates`,
  `a_namespace_category_entry_that_is_not_a_string_exits_1_at_the_entry`,
  `an_inherited_undeclared_category_exits_1_with_its_event_and_both_sites`
  (exit 1; row at `/categories` 4:5; `schema/unknown` detail; location
  `library.yaml` 4:23; related list 4:5; plain output shows both; inputs
  unchanged; the JSON report passes the output contract's `validate_strict`).
  Parity with the host path uses the same literal values as
  `host_namespaces::an_inherited_undeclared_category_is_refused_in_the_library_that_wrote_it`,
  because CLI tests have no cheap in-process host load.
- **Project Editor Findings** (`darkmatter/dmls`): `yaml_document.rs`
  partitions category kind checks out to `category_diagnostic`. It ranges the
  token this file wrote, or (inherited) the importing `categories:` list, with
  `relatedInformation` to the annotation in the library (position from
  `line_prefix` in the client's encoding). `data.user_event` is the `schema/*`
  event located at the annotation in both views. `reported_problems` keeps an
  `Undeclared` kind check even when a standalone envelope error is reported,
  because the envelope never judges annotations. The internal code stays
  `dm.schema.kind_check`, and `diagnostics::user_events::publish` already
  publishes every diagnostic under `data.user_event.code`, so the client sees
  `schema/unknown`. `registration_diagnostic` needed no change. Field
  completion of `category`/`property`/`namespace_file` works from the event
  template alone. Tests:
  `yaml_document_session::an_undeclared_category_is_ranged_in_the_namespace_and_linked_to_the_annotation_that_wrote_it`
  (inherited range + related link + event; unsaved library buffer edit clears
  it; local annotation ranged directly; duplicate entry `schema/conflict`
  linked to the first),
  `registered_host_views::an_inherited_undeclared_category_is_refused_at_the_annotation_and_linked_to_the_list`,
  `registered_error_codes::an_undeclared_category_guard_completes_and_checks_its_detail_fields`,
  and a new `undeclared_category` row in
  `registered_error_codes::record_types::listed_values_complete_and_a_value_outside_the_list_is_flagged`.
  The DMLS `located_diagnostic_guard.rs` lists `category_source` (NoSite: the
  site may be in an imported file whose text DMLS does not hold).
- After the merge, the column rule and related-site label that the library,
  CLI, and DMLS had each written were moved onto Simplified Schema's
  types (`SitePosition::character_column`, `CategorySite::related_note`), so
  all three surfaces count and label the same way.
- Docs: `darkmatter/docs/cli/schema.md` (new "Namespace categories"
  section), `darkmatter/docs/topics/schemas/definition.md` (kind-check table,
  event code exception, JSON output fields; two links the subagent wrote as
  `../../cli/…` rewritten as root paths), `darkmatter/dmls/docs/diagnostics.md`,
  and `darkmatter/docs/topics/host-registration.md` (the `categories` key in
  the closed `namespace-schema` envelope row, which was missing since Phase 2,
  and how a category refusal is reported and fixed).

### Check Diagnostic Parity

The same inherited fixture gives the same facts on every surface: reason
`undeclared_category`, property = the annotation's authored path in the
library, annotation source `library.yaml` 4:23, list source `run.yaml` 4:5
(host warning + event, embedded `<acme>/…` paths, `md schema validate` row,
DMLS range/related/event). Slices run from `darkmatter/`:
`test(/^schema_validate_yaml::|^host_namespaces::|^embedded_registration::|^user_event_schema_producers::/)`
140 passed;
`test(/^yaml_document_session::|^registered_error_codes::|^registered_host_views::|^located_diagnostic_guard::/)`
117 passed; `test(=yaml_kind_registry::a_namespace_category_failure_is_a_located_kind_check_with_both_sites)`
passed. `just user-event-catalog --check`: "Verified 158 embedded user-event
templates and 172 active classifications." `just shipped-schemas` from the
root: "every shipped artifact is current" (no generated file changed).

### Gates and test brackets

- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`):
  `packages` = claudine, darkmatter, darkmatter-cli, darkmatter-lsp,
  simplified-schema, test-toolkit, claudine-cli; `change_class` = package.
  Gates were run.
- Bracket 1: not narrowed with `hug blast-radius`; the targeted slices
  listed above (the modules whose tests exercise each changed seam) served
  as the inner loop instead.
- Bracket 2: `simplified-schema` `just test --no-fail-fast`: 2849 + 2368
  passed. `darkmatter` `just test --no-fail-fast`: 20680 passed, 10 skipped,
  no test at or above 5 s. `just lint` passes in both areas. The edit to
  `darkmatter/docs/topics/schemas/definition.md` landed during the full run,
  so its reader `trigger_spelling_guard::` was rerun: 2 passed.
- Bracket 3 (Claudine, which matches on `ValidationEvidence` and calls
  `prepare_catalog`): `cargo check -p claudine -p claudine-cli --all-targets`
  clean; `just test-slice 'test(/^host_catalog::/)'` 12 passed;
  `test(/^composition::schema::tests::/)` 164 passed;
  `test(/^composition::error::user_events::/)` 46 passed.

### Cross-OS check

Needed: this phase added path comparisons (whole-file "is the site in this
document" checks in `semantic.rs` and DMLS). `just cross-check <pkg> --os
<os>` ran per OS concurrently.

| OS | simplified-schema | darkmatter | darkmatter-cli | darkmatter-lsp | claudine |
| --- | --- | --- | --- | --- | --- |
| Windows (build-win) | 2848 passed | 14514 passed | 3360 passed | 2688 passed | 8133 passed |
| WSL (build-wsl) | 2849 passed | 14581 passed (rerun) | 3382 passed | 2694 passed | 8232 passed |
| macOS (bolt) | 2849 passed | 14582 passed | 3384 passed | 2695 passed (rerun) | 8232 passed |

- macOS, first run: 2 DMLS tests failed
  (`yaml_document_session::an_undeclared_category_is_ranged_in_the_namespace_and_linked_to_the_annotation_that_wrote_it`,
  `registered_host_views::an_inherited_undeclared_category_is_refused_at_the_annotation_and_linked_to_the_list`).
  The expected related URI was built from the `/var/…` temp path, while the
  resolver names an imported file, and registration names the installed
  bundle, by canonical path (`/private/var/…`), as for every other cross-file
  site. Fixed in the tests with `canonicalize_simplified`; macOS rerun
  2695/2695. This is a known trap (`os` skill, `macos.md`), so no skill update.
- WSL `darkmatter` first run never reached its tests
  (`mv: cannot overwrite 'target.hold/target'`), after the first set of
  cross-check loops was stopped (their output filter cut the pipe).
  Rerun: 14581 passed.
- Slow tests (≥ 5 s), all in modules this phase did not touch; no attempt
  made in this phase. None on Linux or macOS. In the per-package cross-check
  runs: Windows `darkmatter-lsp` 25 (Claudine editor parity, schema
  discovery, task guards, `edit_action_editor`, `entry_point_parity`,
  `lifecycle_host_profile::resume_pacing`, 5.0–6.3 s); Windows `darkmatter` 4
  (`error_contract_handlers::every_fact_kept_for_handlers_has_a_type` 5.3 s,
  `host_trigger_merge::a_stored_union_coalesces_with_the_same_written_alternatives`
  5.8 s, `host_trigger_merge::list_item_types_narrow_inside_each_covering_list`
  6.1 s, `schema_enhancements_matrix::raw_schema::raw_json_schema_keyword_matrix`
  7.1 s); WSL `darkmatter-lsp` 9 (`affected_refresh`, Claudine editor parity,
  schema discovery, task guards, resume pacing, `registered_error_codes::container_events::reads::catalog_document`,
  5.1–6.1 s).

## Phase 4

No earlier attempt at this phase had left a `## Phase 4` section.

### What changed

- **Shared declarations (rule 2).** `darkmatter/registration/ctx.yaml` now
  lists the eleven categories in spec order (no descriptions; the existing
  namespace description is kept). Each of the 100 members of the shared
  `context` type in `partials/context-variables.yaml` gained one
  `category(...)`, appended to its existing constraint group, including the
  array spellings (`string[](generated; required; category(File Changes))`)
  and the imported `recent-commits` use site. The edit was scripted from the
  spec's assignment table and asserted the member order and count (100)
  against it before writing. `current.yaml`, `partials/fm.yaml`, and
  Claudine's `current.yaml` are unchanged.
- **Catalog storage (rule 10).** `GlobalDeclaration` carries
  `categories: Option<Vec<NamespaceCategory>>` (`categories()`,
  `with_categories`), filled from prepared namespace metadata in built-in
  assembly and in host `prepare_one` / `prepare_extension`; aggregate
  catalogs keep `None`. `GlobalDeclarationRecord` always writes the nullable
  `categories` key (read with `shipped::present`). `NamespaceCategory`
  (Simplified Schema) gained a closed serde form (`deny_unknown_fields`,
  `description` always written). One `From<GlobalDeclarationRecord>`
  conversion replaced the two hand-written struct literals.
- **Record admission.** `catalog::admit_categories` checks a stored list:
  nonempty, trimmed nonblank unique names, trimmed nonblank descriptions,
  1-based coordinates, and every annotation the definition reaches named.
  The walk is Simplified Schema's own membership walk, exposed as
  `resolve::visit_category_annotations`. It runs for every global in
  `from_globals_record` (so `from_record` and `from_host_record`) and for
  the host `current_extension`.
- **Built-in verdict.** `builtin_namespaces::category_verdict` requires the
  built-in `ctx` (`CATEGORIZED_GLOBAL`) to list categories and to give each
  direct member exactly one listed category, counted with
  `PropertyAtom::property_constraints` on the member's own atom; a member
  that is a bare union, or whose category is only nested, counts as
  uncategorized. Source assembly reports it as
  `CatalogErrorReason::Category(BuiltinCategoryFault)` at the namespace
  value (missing list) or at the member's key through its provenance (in
  the library for an inherited member). `shipped.rs::accept_catalog` runs
  list admission, then this verdict, for every global before `from_record`
  compares `current` with `ctx`.
- **Descriptor and group view (rule 12).** `ContextVariableDescriptor.category`
  now comes from the member's `category(...)`, borrowed from the admitted
  `ctx` list. `ContextVariableGroup { category, members }`,
  `ContextVariableGroup::from_descriptors`, and the cached
  `context_variable_groups()` are re-exported from `context/mod.rs`. The Rust
  grouping table and `grouping_for` are gone; the temporary bridge for the
  Phase 5 readers is `SUBSECTION_BRIDGE` (only the 27 members that had a
  subsection label) behind the unchanged `subsection` field.
- **Expression typing.** The full suite showed that the editor's type for
  `ctx.today` had become `date(category(Date and Time))`: Simplified
  Schema's `narrowing::type_identity` stripped `example(...)` but not
  `category(...)`. Categories are now documentation markers in both
  `type_identity` and `has_ordinary_constraints`, so they never take part
  in type identity, display, or narrowing (spec: categories do not
  participate in expression checking). The existing
  `variable_type_projection::globals::reserved_roots_take_their_catalog_shapes`
  is the regression (it failed before the fix and passes after).
- **Artifacts (rule 11).** Darkmatter `PREPARATION_REVISION` 9 → 10, Claudine
  11 → 12; root `just shipped-schemas` regenerated
  `darkmatter/lib/generated/shipped.json` and
  `claudine/lib/generated/shipped.json` (Claudine's lifecycle artifact did not
  change). `just shipped-schemas --check` exits 0 in `simplified-schema/`,
  `darkmatter/`, and `claudine/`. The `ctx` record holds the eleven entries
  at lines 5–15, column 7, of `darkmatter/registration/ctx.yaml`.
- **Goldens.** The registration-baseline and recursive-schema goldens were
  re-blessed for the intended annotation. Each JSON golden is equal to the
  previous one once `x-darkmatter-category` is erased (100 occurrences
  each); every digest golden grew by the same 3,828 bytes.
- **Docs and skill.** The contributor section of
  `claudine/docs/topics/state-management/context-variables.md` no longer
  describes the Rust grouping table (where categories come from, how to add a
  variable with its `category(...)`, the renamed test). The `darkmatter`
  repo skill (`schema.md`) records the record field, admission, and verdict.
  The rest of the documentation work belongs to Phase 6.

### Requirement-to-test map

| Requirement | Test (boundary, tier) |
| --- | --- |
| Built-in `ctx` list kept in order with positions; only `ctx` lists | `builtin_namespaces::the_ctx_categories_are_kept_as_authored` (library API, F1, L1) |
| Missing list (omitted, `categories:`, `categories: null`) refused at `namespace` | `builtin_namespaces::a_ctx_without_categories_is_refused_at_its_namespace` |
| Omitted annotation; repeated annotation through a named scalar plus a use site (same spelling, count 2); category only on a nested member; bare union, each at the member key | `builtin_namespaces::a_ctx_member_without_exactly_one_category_is_refused_at_its_key` |
| Undeclared annotation is the shared namespace refusal | `builtin_namespaces::an_undeclared_ctx_category_is_the_shared_refusal` |
| `ctx` and base `current` side by side | `builtin_namespaces::ctx_and_current_resolve_the_same_categorized_members` |
| Record round trip and always-written key | `builtin_namespaces::provenance_round_trips_through_a_record` (extended) |
| Host list stored and kept through the host record; extension list too | `host_namespaces::a_namespace_with_categories_loads_like_one_without`, `host_namespaces::a_current_extension_checks_its_members_against_its_own_list` (extended) |
| Prepared category record matrix (absent key, wrong type, mixed list, only-invalid list, empty, missing/unknown/wrong entry fields, blank/untrimmed name, blank description, duplicate, zero line/column, unknown via list edit, missing or repeated member annotation, `current` list missing an annotation) | 20 `shipped_artifacts::` cells in the `refused!` table |
| `null` valid for an uncategorized namespace, refused for `ctx` | `shipped_artifacts::a_null_categories_list_is_valid_except_for_ctx` |
| Refused section falls back to sources with an equal catalog | `shipped_artifacts::an_inadmissible_categories_record_falls_back` |
| Accepted, missing, stale, and invalid artifacts serve equal categories, positions, and `ctx` definition; report groups project the accepted `ctx` | `shipped_artifacts::accepted_and_fallback_catalogs_serve_the_same_categories` |
| Reading the groups prepares nothing at runtime (work counters) | `shipped_artifacts::cold_accepted_lookups_prepare_nothing_and_skip_the_baseline_check` (extended) |
| Descriptor category is the member's one listed annotation; groups flatten to every descriptor once in list then declaration order | `context::catalog::tests::categories_follow_the_prepared_annotations` (replaces `grouping_map_is_total`) |
| Groups equal the spec assignment | `context::catalog::tests::groups_match_the_initial_assignment` |
| Interleaved fixture `Second, Empty, First` with `First.a, Second.b, First.c` | `context::catalog::tests::groups_follow_list_order_and_omit_empty_categories` |
| Real categories for Git members; `dirty_files, merge_conflicts, dirty_source_code_files` share one group | `git_context_integration::shipped_schema_exposes_exact_git_context_descriptors_in_declaration_order` |
| Baseline changes only by `x-darkmatter-category` versus the source without annotations | `global_catalog::categories_change_the_baseline_only_by_their_annotation` |
| Categories do not change expression types | `variable_type_projection::globals::reserved_roots_take_their_catalog_shapes` (existing) |

Retained and run: `projected_descriptors_match_base_schema`,
`every_descriptor_has_a_captured_runtime_key`,
`capture_shape_matches_projected_type`, `catalog_access_performs_no_capture`,
`branch_capture_does_no_history_or_network_work`, `fm_namespace_contract::*`,
`isolated_inheritance::*`, `isolated_keys::*`, `global_catalog::*`,
`shipped_artifacts::*` (darkmatter and claudine), `context_command::*`,
`current_boundaries::*`.

### Verification

- **Bracket 1 (changed symbols).** Narrowed by hand rather than with
  `hug blast-radius`: the catalog, built-in namespace, shipped-artifact,
  global-catalog, host-namespace, Git-context, capture, `fm` contract, and
  isolation slices in `darkmatter/`, and `shipped_artifacts`,
  `context_command`, `current_boundaries` in `claudine/` (147 tests), all
  green before the full runs.
- **Bracket 2 (changed areas, full, `--no-fail-fast`).** First darkmatter run:
  20,701 passed, 10 failed, in two causes: (a) goldens and
  `recent_commits_shared_type` pinning the un-annotated `ctx` shape, which
  were re-blessed or updated after checking the only change was the 100
  `x-darkmatter-category` annotations; (b)
  `variable_type_projection::globals::reserved_roots_take_their_catalog_shapes`,
  the type-identity defect fixed in Simplified Schema (see above). After the
  fixes: darkmatter 20,711/20,711, simplified-schema 2,368/2,368, claudine
  17,851/17,851. CI scope also selects `test-toolkit` (a suite input it owns
  changed): `tools/` `just test` 591/591 and `just lint` clean.
- **Lint.** `just lint` exits 0 in `simplified-schema/`, `darkmatter/`,
  `claudine/`, and `tools/`. The first darkmatter lint failed on
  `result_large_err` (the category fault made `CatalogError` 136 bytes);
  `CatalogErrorReason::Category` now holds a `Box<BuiltinCategoryFault>`,
  and the `builtin_namespaces` slice (22) was rerun green.
- **Tier coverage.** `just check-tier-coverage` reports 0 stranded tests for
  all three areas. Every new test is an L1 test in an existing declared
  binary or unit module.
- **Artifacts.** `just shipped-schemas --check` exits 0 in each of the three
  areas.
- **Bracket 3 (dependents).** Claudine, the only dependent that uses the
  changed seam, ran in full above. No other package references
  `GlobalCatalog`, `GlobalDeclarationRecord`, `CatalogErrorReason`,
  `NamespaceCategory`, the context descriptors, `type_identity`,
  `has_ordinary_constraints`, or `visit_category_annotations` (a text search
  of `biscuit-*`, `messenger`, `playa`, `research`, `sniff`, `schematic`; the
  `schematic` hit is a test name only), so it was not run further.
- **Slow tests.** None of the full runs reported a test at or above 5 s.
- **Cross-OS.** This phase adds no `#[cfg]` code and changes no path,
  file-system, or process-spawning code, so the cross-OS check is left to
  the final phase.
- **CI scope.** `affected_scope.py` over the working tree selects
  `claudine`, `claudine-cli`, `darkmatter`, `darkmatter-cli`,
  `darkmatter-lsp`, `simplified-schema`, and `test-toolkit`
  (`change_class: package`), so the gates were required and were run.

## Phase 5

- Started 2026-12-11 on top of the uncommitted Phase 4 tree (HEAD
  `d04af2c81`). Wave 2's three tasks own disjoint files and ran as parallel
  subagents; the bridge removal and report-agreement checks ran afterwards.

### Wave 2

- **Render Claudine Tables.** `claudine context` and `--values` render from
  `context_variable_groups()`: one `Prose` heading and one `Table` per
  nonempty category, Property/Type widths shared across all rows. The
  renderers became `default_report_text(groups, term)` and
  `values_report_text(groups, term, capture)`, which return the report
  string; the run path writes it once with `log::output` (same bytes as the
  former per-line `log::data`). The contiguous `(category, subsection)`
  grouping helper is gone.
- **Render Schema References.** `context_catalog_markdown` writes a `###`
  heading and a flat list per group, and `about_markdown` now calls it for
  the `context_variables` section, so the terminal, Markdown and HTML outputs
  share one renderer. `AboutData::catalog` flattens the groups with unchanged
  entry keys. Visibility already matched rule 13 (formatted outputs only under
  `-v`; data formats at both levels). The generated block in
  `darkmatter/docs/topics/state-management/context-variables.md` was
  replaced with the new output.
- **Verify Editor Members.** The DMLS Git/conflict sample now names
  `branch`, `recent_commits` and `merge_conflicts`. The tests found a
  regression from Phase 4: hover/completion text for `current.<member>` (and
  host namespace members) showed `category(...)`, because `member_summary`
  serializes the whole atom. Fixed in `dmls/src/overlay/expressions.rs` by
  dropping `Constraint::Category` before serializing (see
  decisions-for-review).
- **Pre-existing defect fixed.** The `ctx.hash` description's
  `'<frontmatter>-<body>'` was parsed as HTML by every Markdown rendering of
  the catalog. It is now in backticks; `just shipped-schemas` regenerated
  both artifacts and `DARKMATTER_BLESS_REGISTRATION_BASELINE=1
  DARKMATTER_BLESS_RECURSIVE_GOLDEN=1` re-blessed the goldens that copy it.
  The frozen golden inputs under `recursive_schema_golden/inputs/` keep the
  old text by design.
- **Known gap, not fixed:** DMLS emits no diagnostic for an unknown `ctx`
  member (`ctx.claudine_pid`), unlike unknown `current` members. The PID
  negative case rests on completion and hover; adding a `ctx` unknown-member
  diagnostic is new behavior outside this plan.

### After Wave 2

- **Remove Subsection Bridge.** Deleted `ContextVariableDescriptor::subsection`,
  the private `SUBSECTION_BRIDGE` table and its lookup. A search finds no
  reader of `subsection`, `grouping_for` or `CONTEXT_VARIABLE_GROUPING` left.
- **Check Report Agreement.** Slices, all green:
  - `claudine-cli`: `context_command::`, `current_boundaries::`,
    `commands::context::` — 68 passed.
  - `darkmatter-cli`: `commands::schema::about::` + `schema_about::` — 50
    passed; `output_commands::.*about` — 6 passed.
  - `darkmatter-lsp`: `lsp_session::git_catalog_descriptors_reach_lsp_completion_and_hover`,
    `built_in_definitions::`, `current_member_sites::`, `current_members::`,
    `current_member_diagnostics::` — 29 passed.
  - `darkmatter`: `git_context_integration::`, the catalog unit tests,
    `shipped_artifacts::` — 102 passed; `registration_baseline::` and
    `recursive_schema_golden::` — 26 passed.
  The grouped report order equals the structured order:
  `schema_about::{json,json5,yaml,toml}[_verbose]_schema_about_context_in_group_order`
  compare structured rows with the flattened groups, and the
  `verbose_{terminal,markdown,html}_context_catalog_is_grouped_by_category`
  tests compare each heading's members with the same groups. The editor
  still enumerates declaration order (`lsp_session` completion after `ctx.`
  and `current.` equals `context_descriptors()`).

### Requirement-to-test mapping

| Requirement | Test |
| --- | --- |
| Claudine: eleven headings, one row per descriptor, one File Changes table with `dirty_files`, `merge_conflicts`, `dirty_source_code_files` in order | `commands::context::tests::default_report_renders_the_real_categories_in_list_order`; spawned `context_command::context_default_exits_zero_and_produces_stdout` (headings in order) |
| Interleaved fixture through both renderers; table boundaries; empty heading omitted; single capture | `commands::context::tests::context_reports_render_one_table_per_category_in_list_order` |
| Single capture, widths, formatting, expression/side-effect reports kept | `values_report_captures_context_exactly_once`, `shared_property_type_widths_across_sections`, existing `context_command::*` |
| `md schema about`: heading + flat list per group (terminal, Markdown, HTML) | `schema_about::verbose_{terminal,markdown,html}_context_catalog_is_grouped_by_category`, `commands::schema::about::tests::context_catalog_has_one_heading_and_flat_list_per_category` |
| Nonverbose formatted absence | `schema_about::quiet_{terminal,plain,markdown,markdown_plus,html}_schema_about_omits_context`, `about_markdown_renders_the_grouped_catalog_only_when_verbose` |
| Structured keys and order at both verbosity levels | `schema_about::{json,json5,yaml,toml}_schema_about_context_in_group_order` and `_verbose_` variants |
| Docs block equals renderer | `commands::schema::about::tests::context_variables_doc_matches_generated_catalog` |
| Editor completion order, hover, typed checks via `ctx` and `current`; no `category(` in hover | `lsp_session::git_catalog_descriptors_reach_lsp_completion_and_hover` |
| `ctx.branch` / `current.branch` navigate to the member token; no-checkout behavior kept | `built_in_definitions::built_in_globals_define_in_the_files_of_a_matching_checkout`, `built_in_definitions::an_unrelated_file_at_the_same_path_is_no_definition` |
| PID members only under `current` | `current_members::an_identified_document_sees_the_hosts_current_members`; CLI guard `current_boundaries::*` unchanged |
| Grouping constructor (production) | `markdown::compose::context::catalog::tests::groups_follow_list_order_and_omit_empty_categories` |

### Gates

- `darkmatter/` `just test --no-fail-fast`: 20729 passed, 10 skipped, none at
  or above 5 s. `just lint`: clean.
- `claudine/` `just test --no-fail-fast`: 17853 passed, 16 skipped, none at
  or above 5 s (a first attempt was cut off by my own 10-minute shell
  timeout, not by a failure, and was rerun in full). `just lint`: clean.
- `just check-tier-coverage darkmatter|claudine`: 0 stranded.
  `just shipped-schemas --check` in `darkmatter/` and `claudine/`: current.
- CI scope (`affected_scope.py` over the working tree): `claudine`,
  `claudine-cli`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`,
  `simplified-schema`, `test-toolkit` (`change_class: package`), so the gates
  were required and were run.
- **Bracket 1** was skipped for bracket 2: the change spans renderers, the
  catalog type and shipped YAML, whose tests reach it by spawning binaries and
  reading generated files. **Bracket 2** is the two area suites above.
  **Bracket 3:** the seam changed (a public field removed, a shipped
  description changed), and its only readers are in the darkmatter and
  claudine areas, which ran in full. No other dependent of `darkmatter`
  (sniff, research, messenger, playa, biscuit-* CLIs) reads the context
  catalog or the `ctx.hash` description, so none was run.
- **Cross-OS:** this phase adds no `#[cfg]` code and changes no path
  handling, file-system access or process spawning, so the check is left to
  the final phase.

## Phase 6

### Wave 3: documentation

Phase 6 changed no source code. Earlier phases had already written part of
the reference (the `md schema validate` category output, the host
registration rule, the DMLS diagnostic, and the Claudine implementation
reference). This phase filled the remaining gaps, using three parallel
documentation subagents with disjoint files:

- **Document Claudine Context**
  - `claudine/docs/topics/state-management/context-variables.md`: the reports
    now print one table per category in list order, with members in
    declaration order and empty categories omitted; a table lists all eleven
    categories. A note says categories do not change what is captured: a
    document that reads only `ctx.branch` collects no commit history.
  - Caller skill `use-claudine/{cli,composition}.md`: the same facts.
  - Repo skills `claudine/{cli-reference,cli-commands}.md`: removed "and
    subsection" and named the list order and `context_variable_groups()`.
- **Document Darkmatter Contracts**
  - Prose outside the generated block of
    `darkmatter/docs/topics/state-management/context-variables.md`: where
    heading order and member declarations live, and how display categories
    differ from capture groups.
  - `docs/cli/schema.md` `md schema about`:
    - formatted outputs show the section only with `-v`;
    - data outputs always include `context_variables`, flat and ordered by
      category, then by declaration;
    - an example entry and a `jq` lookup by `name`.
  - `host-registration.md`: the repair in each of the two places, plus the
    lifecycle guard.
  - `schemas/definition.md`: the quoted `ctx.yaml` was missing its
    `categories:` list (drift, now fixed); added the shared-member
    explanation and a wrong-case import example.
  - `errors/user-events.md`: a table of the four category reasons, with a
    `failure` handler example.
  - Repo skills `darkmatter/{schema,library-surfaces,dmls}.md`: the codes,
    the editor ranges, and the descriptor API.
  - Caller skills `use-darkmatter/{authoring,cli}.md` and
    `use-dmls/features.md`: the category declaration, the about ordering,
    and the editor diagnostic. As the Phase 5 handoff asked, nothing
    documents a diagnostic for an unknown `ctx` member.
- **Document Schema Categories**
  - `schema-documents.md`: an exact-match example
    (`Repository`/`repository`), the recursive-visit and `extend: true` notes,
    and the two-location paragraph.
  - `types.md`: a `category(Repository)` example, and the difference between
    the non-asserting annotation and the list's validation role.
  - `custom-vocabulary.md`: a cross-reference.
  - `diagnostics.md`: a new section on `SchemaError::NamespaceCategory`, and
    a row in the error model.
  - `README.md`: one overview sentence.
  - Repo skills `simplified-schema/{SKILL,schema-documents}.md`.

### After Wave 3

- **Publish Caller Skills.** `just publish-skills` exited 0 in `claudine/`
  and in `darkmatter/`. The published copies of
  `~/.claude/skills/use-claudine/{cli,composition}.md`,
  `use-darkmatter/{authoring,cli}.md`, and `use-dmls/features.md` show the
  category text and lifecycle guards verbatim. The YAML example in
  `authoring.md` survived as a fenced block. No `{{ }}` was interpolated,
  because the new caller text has no braces outside fences.
- **Verify Required Checks** (Linux):
  - `just shipped-schemas --check` in `simplified-schema/`, `darkmatter/`,
    `claudine/`: exit 0 each.
  - `just user-event-catalog --check` (darkmatter): exit 0 ("Verified 158
    embedded user-event templates and 172 active classifications").
  - `just lint` in all three areas: exit 0.
  - `just test --no-fail-fast`:
    - claudine: 17853 passed, 16 skipped, 0 slow (11m24s);
    - darkmatter: 20729 passed, 10 skipped, 0 slow (2m11s);
    - simplified-schema: 2368 passed, 0 skipped.
  - `just check-tier-coverage` for all three areas: exit 0.
  - `git diff --check`: clean.
  - Searching code, docs, and skills (outside feature/fix specs) for
    `CONTEXT_VARIABLE_GROUPING`, `descriptor.subsection`, and `.subsection`
    finds nothing.
  - Input-path audit:
    - Grepped `resolve/namespace_categories.rs` and `builtin_namespaces.rs`
      for `.ok()`, `unwrap_or_default`, and `filter_map`.
    - The hits only make a source position fall back to an unlocated site
      (`namespace_categories.rs:331`, `builtin_namespaces.rs:244,333`), or
      select `Constraint::Category` from a parsed constraint list
      (`builtin_namespaces.rs:122`).
    - None reads a load-bearing field, and the list's own shape is validated
      before coercion (Phase 2).
- **Test scope brackets:**
  - Bracket 1 does not apply, since no symbol changed in this phase.
  - Bracket 2 is the three full area suites above. The darkmatter suite
    includes `context_variables_doc_matches_generated_catalog`, the one test
    that reads an edited doc page (the generated block was left untouched).
  - Bracket 3 was skipped, because the seam is unchanged: this phase changed
    no code, signature, diagnostic, or artifact, and `shipped-schemas --check`
    confirms the artifacts are unchanged.
- **Comment review.** Phase 6 touched no symbol. The `md schema about -v`
  intro still says the types are "projected from the base frontmatter schema".
  That is still true, because the frontmatter `ctx` property and the `ctx`
  namespace share one type, so it was left as is.

Note from the Simplified Schema subagent: `simplified-schema/docs/topics/diagnostics.md`
(around line 91) says a malformed `categories` entry "has no `span`". That
sentence is about `SchemaDocument` failures in other schema kinds and is
still true there. It was left unchanged.

### Cross-OS check (whole plan)

The cross-OS criteria apply to the plan as a whole:

- earlier phases added path comparisons (whole-file "is the site in this
  file") and diagnostics whose text holds file paths;
- the blast radius is more than three packages.

`just cross-check <pkg> --os <os>` ran simplified-schema, darkmatter,
darkmatter-cli, darkmatter-lsp, claudine, and claudine-cli in turn, as one
process per OS, with the three processes running at the same time. Every
package passed every test on every OS. No fix rounds were needed.

| OS | simplified-schema | darkmatter | darkmatter-cli | darkmatter-lsp | claudine | claudine-cli |
| --- | --- | --- | --- | --- | --- | --- |
| Windows (build-win) | 2848 passed | 14545 passed | 3378 passed | 2688 passed | 8133 passed | 7898 passed |
| WSL2 (build-wsl) | 2849 passed | 14612 passed | 3400 passed | 2694 passed | 8232 passed | 9300 passed |
| macOS (bolt) | 2849 passed | 14613 passed | 3402 passed | 2695 passed | 8232 passed | 9299 passed |

**Slow tests.**

- **Linux:** none in any of the three areas.
- **Overlapped Windows/WSL runs.** Both legs recorded many tests at 5 s or
  more:
  - Windows: darkmatter 4, darkmatter-cli 3, darkmatter-lsp 22,
    claudine-cli 883.
  - WSL: darkmatter 6, darkmatter-cli 1, claudine 4, claudine-cli 1176.
- **Why the lists are inflated.** The phase instructions asked for the OSes
  to run at the same time. But the `os` skill (`build-hosts.md`) records
  that build-win and build-wsl are usually one machine, so the two legs
  overlapped and competed for it. The skill documents the same inflation
  (531/228 slow claudine-cli tests on 2026-12-10).
- **Measured alone**, one leg at a time with a positional filter:
  - The three worst Windows claudine-cli entries went from 10.9 s, 10.9 s,
    and 10.8 s to 4.5–4.9 s: `dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register`,
    `…rejected_group_from_selected_rows_does_not_register`, and
    `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::*`.
  - The three worst WSL entries went from 17.8 s, 16.4 s, and 15.4 s to
    3.5–4.97 s: `dry_run_body_mode::rejected_selected_catalog_group_does_not_register`,
    `dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::*`,
    and `…a_task_file_group_s_events_reach_the_following_sibling::*`.
- **Nothing changed in code.** No speed change was made: no slow test is in
  code this plan touched, and the samples run under 5 s alone. The
  per-test lists are in each host's
  `~/.rusty-biscuit/test-timings/…/slow-tests.jsonl`.
- **macOS:** one test, `claudine-cli::l1 registrations_command::configured_startup_never_reads_the_published_bundle::case_1_errors`,
  took 5.23 s in the package run and 3.49 s alone.
  - Diagnosis, the one attempt made: the case spawns `claudine errors`,
    which takes about 1.4 s on Linux, and also with `--json`, against
    0.01 s for `completions bash`. So the cost is in rendering the
    `claudine errors` catalog, in code this plan does not touch.
  - No change was made. The test is under 5 s alone and slow only under
    package load.

### Scope calculator

`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
reports `packages: [darkmatter, darkmatter-cli]` and `change_class: package`.
Compiled code reads the edited Darkmatter docs (the generated-block parity
test), so the gates were required, and all of them ran (see above).

### Requirement-to-test mapping (Phase 6)

Phase 6 changed only docs and skills.

- The page that compiled code reads,
  `darkmatter/docs/topics/state-management/context-variables.md`, is covered
  by `context_variables_doc_matches_generated_catalog` (darkmatter-cli
  suite, passing). Its generated block is untouched.
- The published caller skills were checked by inspecting the published
  output.

No test was added or skipped. There were no pre-existing failures.
