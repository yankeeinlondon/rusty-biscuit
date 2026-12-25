---
kind: plan
total-phases: 6
created: 2026-12-04
status: planned
phase: 7
agent: codex/gpt-6.1-sol
yolo: true
source_files_during_phase_1:
    - darkmatter/lib/src/work_counters.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/src/user_events/template/expressions.rs
    - darkmatter/lib/src/markdown/reference/html.rs
    - darkmatter/lib/src/markdown/compose/link_resolve.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/hot_path_work_counters.rs
    - darkmatter/lib/tests/l1/reference_html_discovery.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/fixtures/reference_hot_paths/tags_tables_footnotes.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/tags_tables_footnotes.expected.txt
    - darkmatter/lib/tests/fixtures/reference_hot_paths/quoted_listed_crlf.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/quoted_listed_crlf.expected.txt
    - darkmatter/lib/tests/fixtures/reference_hot_paths/style_imports_fonts.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/style_imports_fonts.expected.txt
    - darkmatter/lib/tests/fixtures/reference_hot_paths/raw_text_spans.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/raw_text_spans.expected.txt
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - claudine/cli/src/commands/errors.rs
    - claudine/cli/tests/l1/errors_command.rs
    - claudine/lib/tests/l1/host_catalog.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
source_files_during_phase_2:
    - darkmatter/lib/src/lifecycle/host_profile.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/src/markdown/compose/link_resolve.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/reference/html.rs
    - darkmatter/lib/src/markdown/reference/local.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/template/completion.rs
    - darkmatter/lib/src/user_events/template/expressions.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/tests/l1/hot_path_work_counters.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/schema.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - darkmatter/lib/src/lifecycle/host_profile.rs
    - darkmatter/lib/src/markdown/reference/html.rs
    - darkmatter/lib/tests/l1/reference_html_discovery.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - claudine/cli/src/commands/errors.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/user_event_occurrences.rs
docs_updated_during_phase_4:
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/lsp/indexing.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_5:
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/cold-index.rs
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/run.sh
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/stage-times.py
docs_updated_during_phase_5:
    - darkmatter/docs/lsp/indexing.md
docs_created_during_phase_5:
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/README.md
skills_files_updated_during_phase_5: []
source_files_during_phase_6: []
docs_updated_during_phase_6:
    - darkmatter/fixes/2026-12-04-dmls-perf-part2/plan.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6: []
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
source-code:
    - darkmatter/lib/src/work_counters.rs
    - darkmatter/lib/src/user_events/template/mod.rs
    - darkmatter/lib/src/user_events/template/schema.rs
    - darkmatter/lib/src/user_events/template/expressions.rs
    - darkmatter/lib/src/markdown/reference/html.rs
    - darkmatter/lib/src/markdown/compose/link_resolve.rs
    - darkmatter/lib/src/markdown/compose/link_normalization.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/hot_path_work_counters.rs
    - darkmatter/lib/tests/l1/reference_html_discovery.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_templates.rs
    - darkmatter/lib/tests/l1/user_event_authoring.rs
    - darkmatter/lib/tests/fixtures/reference_hot_paths/tags_tables_footnotes.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/tags_tables_footnotes.expected.txt
    - darkmatter/lib/tests/fixtures/reference_hot_paths/quoted_listed_crlf.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/quoted_listed_crlf.expected.txt
    - darkmatter/lib/tests/fixtures/reference_hot_paths/style_imports_fonts.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/style_imports_fonts.expected.txt
    - darkmatter/lib/tests/fixtures/reference_hot_paths/raw_text_spans.md
    - darkmatter/lib/tests/fixtures/reference_hot_paths/raw_text_spans.expected.txt
    - darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs
    - claudine/cli/src/commands/errors.rs
    - claudine/cli/tests/l1/errors_command.rs
    - claudine/lib/tests/l1/host_catalog.rs
    - darkmatter/lib/src/lifecycle/host_profile.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/reference/local.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/template/completion.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/schema.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/user_event_occurrences.rs
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/cold-index.rs
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/run.sh
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/stage-times.py
documentation:
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/lsp/indexing.md
    - darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/README.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/darkmatter/dmls.md
    - darkmatter/fixes/2026-12-04-dmls-perf-part2/plan.md
completed-phase: 6
implemented: true
---

# DMLS hot-path implementation plan

## Summary and Definition of Done

Reduce document-open, indexing, and editing work by preparing embedded event
detail declarations independently of messages, sharing immutable built-in host
inventories, scanning HTML once per extraction operation, and borrowing schema
definitions during frontmatter classification. Preserve reference records,
source locations, rendered events, host inventories, and editor behavior.

Successful completion means:

- Clean Markdown and valid Claudine failure handlers open, edit, and complete
  typed `err.detail` fields with zero full-template preparations, measured
  from before their first open in fresh nextest test processes.
- Each embedded template's detail declaration is prepared once per process
  and reused by detail-only lookups and by full preparation of that template;
  its facts schema and shape are prepared lazily on first full use. Schemas
  are shared *between* templates only when the Phase 1 census finds enough
  identical declarations (Rule 4), and then only when their entire parsed,
  order-preserving declarations match. Caller-supplied template sources
  remain independent of the process-wide embedded storage.
- Built-in inventories are borrowed, stable maps, and DMLS reuses one
  `Arc<KnownCodes>` per built-in host without sequence-state overrides.
  Sequence states retain their current override precedence and document scope.
- Reference extraction performs exactly one HTML-node parse for text
  containing HTML and zero for text without `<`. Graph extraction and each
  composition link stage reuse that traversal's inactive ranges. Markdown
  link/image parser options and all output ordering remain unchanged.
- The HTML-node source is pulldown-cmark, with correct original-source byte
  offsets, line numbers, UTF-8 boundaries, container prefixes, and CRLF
  handling. Complete record baselines, CLI reports, masking, and destination
  rewrites agree with the captured behavior.
- Frontmatter classification borrows the root and single inline-object
  definitions, merges multiple object alternatives in their existing order,
  and opens recursive definitions one path step at a time.
- The catalog verifier, relevant L1 suites, builds, and lint pass; current
  documentation and repo/caller skills describe the resulting APIs. A short
  release-build Linux measurement report includes every requested metric and
  its comparison with the specification's local targets.
- The plan of `2026-12-04-dmls-perf-part2`, which is implemented next, is
  refreshed against the finished tree (Phase 6).

Implement every phase without an intermediate human gate. Checkpoints are
automated correctness checks; a failed check is repaired before dependent work
continues. Finish as implementation complete, ready for review. Keep the spec
in its active directory and leave its historical decisions intact.

### Refreshed on 2026-12-06 for event-templates

This plan was written before `2026-12-05-event-templates-own-their-messages`
and now runs after it. It was refreshed while that fix was in its Phase 4,
against a tree holding its Phases 1–3. Every symbol this plan cites was
checked in that tree and still exists. What the refresh changed:

| Change in the tree | Effect on this plan |
| --- | --- |
| `$schema.detail` is specific to each event; 130 of 156 declarations were distinct | Sharing between templates is decided by a census (Rule 4, task 1.3); per-template caching is unconditional |
| `PreparedTemplate` gained `detail-usage`, title slots, a compiled directive program, and an instance salt | These stay template-local (Rule 5) |
| `detail-usage` is an admitted top-level template field, checked by `schema::detail_usage` and `usage::account` | It stays in full preparation and outside the detail reader (Rule 6, robustness matrix) |
| Detail field names changed for most codes, and that fix's last phase regenerates the inventory, gallery, and lifecycle artifacts | The regenerated files are this plan's baseline (Rule 7) |
| The `agent` family was not yet migrated, so `native_line` may be renamed or removed | The cold editor test takes its field from the final declaration (Rule 16) |
| DMLS diagnoses an open `user-events/**/event.md` with `PreparedTemplate::parse` over the buffer | Cold scenarios open no template document (Rule 16) |

Three facts were not final at refresh time. Task 1.3 checks each before any
code changes: that fix is complete, the declaration census, and the field
used by the cold editor test.

### Refreshed on 2026-12-08 after event-templates closed

`2026-12-05-event-templates-own-their-messages` is finished and its review is
production ready. Its repairs landed part of this plan's Rules 3, 4, 6, 7,
and 8 after the refresh above (commit `8b74cae6d`). Those rules now say what
to change in the code that exists; none of them adds a second accessor,
type, or file beside it. What the refresh changed:

| Change in the tree | Effect on this plan |
| --- | --- |
| `catalog.rs::embedded_detail` exists and returns `Option<&'static DetailDeclaration>`; an invalid declaration is reported as `None` | Rule 3 changes its return type to `Result<Option<&'static DetailDeclaration>, TemplateError>` and updates its callers. `DetailDeclaration` gains `prefix()` and `field_names()`; no `EmbeddedDetail` type is added |
| `template/mod.rs::DetailDeclaration` is the detail-only reader (`parse`, `of_frontmatter`, `declaration()`, `schema()`), and `declaration_unlocated` already reads through it | Rules 4 and 6 extend it where it is. No `template/declaration.rs` is created |
| `embedded_detail` caches one `OnceLock<Option<DetailDeclaration>>` per embedded template | Rule 4 changes the slot to hold the `Result` and adds the lazy facts cell; full preparation of an embedded template still compiles its own copy today, which Rule 5 removes |
| `host_profile::builtin_error_codes` already builds its names through `embedded_detail`, and still returns an owned map built on every call | Rule 7 keeps the borrowed-map change only |
| `dmls::overlay::error_codes::template_detail` already reads `embedded_detail`; `KnownCodes::builtin` still builds a table on every call | Rule 8 keeps the base-table cells only |
| `schema::validate_embedded_cause_detail` still selects, re-reads, and recompiles the cause template on every call | Rule 6 is unchanged in intent and is the reason the accessor returns `Result` |
| No caller of `embedded_catalog(` remains in `darkmatter/lib/src` or `darkmatter/dmls/src`; the remaining ones are `claudine/cli/src/commands/errors.rs::inventory` and two examples under `darkmatter/lib/examples/` | Task 1.3 confirms this instead of looking for two hot-path callers |

Part of the saving the spec measured is therefore already in the tree. The
Phase 1 baselines are captured from this tree, and the final report compares
against them; where a spec figure assumed the full-catalog lookup on the open
path, say beside that row that the lookup was already gone at baseline.

The three facts the earlier refresh left open were read on 2026-12-08. Task
1.3 still checks each, because the tree it starts from may have moved:

- That fix is complete: `LEGACY_DETAIL_USAGE` is gone from `catalog.rs`.
- Census: 156 templates, 153 distinct declarations, 6 templates in three
  repeating pairs. That is the "fewer than one third" branch of Rule 4.
- `agent/exited` no longer declares `native_line`. Its first declared scalar
  field is `reason`.

## Phase 1: Establish contracts and capture baselines

### Necessary Rules

1. **Start from the tree that holds the finished event-templates work.** This
   plan runs after `2026-12-05-event-templates-own-their-messages`. Task 1.3
   confirms that fix's `implementation.md` records its final phase closed and
   that `darkmatter/lib/src/user_events/catalog.rs` no longer defines the
   temporary `LEGACY_DETAIL_USAGE` list. If either check fails, stop and
   report it; do not build on a half-migrated catalog. Preserve every
   existing change in the worktree and work in this branch. The prototype was
   built from `a27d291b2`, before that fix. Its runtime switches, leaked
   statics, and `spike_*` APIs are evidence only, and so are its counts: 153
   templates, 14 distinct detail declarations, and one 64-field block shared
   by most templates. Never assert a template count; read it from
   `embedded_sources()`. Evidence: `spikes/README.md`, `sniff repo state`,
   and the refresh table above. No commits, branch creation, or worktree
   creation belong to this plan.

2. **Do not schedule a spike.** S1 already establishes detail-only preparation
   (its schema-sharing result is superseded by Rule 4's census), S2 settles
   pulldown-cmark, and S4 measures analysis
   rebuilding at 1–2 ms. Drop the analysis-cache follow-up measurement and
   whole-analysis caching. The final Linux sample is validation of the finished
   implementation, not another parser or architecture selection experiment.
   Keep allocator tuning, private effective-schema ownership, refresh
   scheduling, and queued-edit coalescing outside scope. Evidence: the spec's
   “Outside this fix” section and `spikes/S1-catalog-off-the-open-path.md`,
   `spikes/S2-one-pass-html-extraction.md`, and
   `spikes/S4-borrow-in-def-at-path.md`.

3. **Keep one borrowed public detail accessor, and make it report an invalid
   declaration.** `darkmatter/lib/src/user_events/catalog.rs` already has
   `embedded_detail(classification: Classification) ->
   Option<&'static DetailDeclaration>`. Change its return type to
   `Result<Option<&'static DetailDeclaration>, TemplateError>`; do not add a
   second accessor or an `EmbeddedDetail` type. `Ok(None)` means no embedded
   template selects the code; a selected template whose detail declaration is
   invalid returns the existing located `TemplateError`. Keep
   `DetailDeclaration::declaration() -> &Value` and
   `schema() -> &SimplifiedSchema`, and add two methods.
   `field_names() -> &[String]` gives the ordered names of the declaration,
   without those that start with `$`, computed once when the declaration is
   read. `prefix() -> &str` gives the prefix of the template the declaration
   was read from, so that a test can prove which template a code selected
   (Rule 17); three pairs of templates declare identical detail, and only the
   prefix tells the members of a pair apart. To carry it,
   `DetailDeclaration::parse` takes `(prefix, source)`, as
   `PreparedTemplate::parse_declaration` does, and `of_frontmatter` takes the
   prefix from its caller; the only caller of `parse` is `embedded_detail`.
   The returned reference lends all four values for the process lifetime. Keep
   `embedded_index` for longest whole-segment prefix selection, including
   inherited `agent/plan-capped/5-hour` and the distinct weekly template.
   Update the three existing callers in the same change:
   `host_profile::builtin_error_codes` (Rule 7),
   `dmls::overlay::error_codes::template_detail` (Rule 8; an invalid
   declaration stays "no typed detail" there, as today), and
   `lib/tests/l1/user_event_catalog.rs::the_detail_only_reading_equals_each_prepared_templates_detail`.
   Correct the accessor's doc comment, which says an invalid declaration
   yields `None`. Evidence: `catalog.rs::{embedded_detail, embedded_index, PreparedCatalog::select}`,
   `template/mod.rs::DetailDeclaration`, and
   `inspection.rs::EventTypeCatalog::insert`, whose schema references already
   require `'static`.

4. **Cache each embedded declaration once; share between templates only if
   the census justifies it.** The common declaration reader is the existing
   `DetailDeclaration` in `darkmatter/lib/src/user_events/template/mod.rs`;
   extend it there and create no `template/declaration.rs`. `embedded_detail`
   already holds one `OnceLock<Option<DetailDeclaration>>` slot per embedded
   template, bounded by `embedded_sources().len()`. Change each slot to hold
   `Result<DetailDeclaration, TemplateError>`, and move the slots out of the
   accessor's function-local static so that embedded full preparation
   (Rule 5) reads the same entry. An entry owns the complete parsed
   detail `Value`, ordered non-`$` field names, the prepared detail schema,
   and a lazy facts-preparation cell. The facts cell is private to the crate:
   keep it in the entry beside the `DetailDeclaration`, or inside it, whichever
   leaves `DetailDeclaration::parse` over caller-supplied text free of
   embedded storage. A detail-only lookup and full
   preparation of that template read the same entry, so its detail schema is
   compiled once per process.

   Event-templates made `$schema.detail` specific to each event, so S1's
   premise no longer holds. At refresh time 130 of 156 declarations were
   distinct, and 20 of the 26 repeats were templates still awaiting
   migration. Task 1.3 counts, over `embedded_sources()`, the templates whose
   complete detail declaration equals another template's. Compare the compact
   `serde_json::to_string` of each declaration, without key sorting or
   hashing, so all nested order, values, types, and constraints are compared.

   - **Fewer than one third of the templates repeat a declaration (the
     expected result).** Build no interner and no `SharedTemplateSchemas`.
     Record in `./implementation.md`, as a departure from the spec, that
     sharing between templates was not built, with the census figures. The
     spec's 610 ms to 96 ms figure for full-catalog preparation depended on
     that sharing and is not a target.
   - **One third or more repeat.** Also intern entries as
     `Arc<SharedTemplateSchemas>` in an embedded-only, mutex-protected map
     keyed by that compact string. Detail compilation may run under the
     interner lock because the detail reader does not call the catalog;
     release the lock before preparing facts or messages.

   Evidence: `darkmatter/lib/Cargo.toml` enables `serde_json/preserve_order`;
   `template/schema.rs::{check_detail, compile}` prepare concrete detail
   declarations without example or cause processing; the census of
   `darkmatter/user-events/**/event.md` taken on 2026-12-06.

5. **Keep full preparation lazy and source-specific.** An entry's
   `OnceLock<Result<Arc<PreparedFacts>, TemplateError>>` holds the facts schema
   and facts shape. `PreparedTemplate` holds handles to its entry's schemas
   while its existing public accessors (`detail_schema`, `detail_declaration`,
   `facts_schema`, `facts_shape`, `expression_root`) continue returning the
   same values. Each template retains its own prefix, severity, example,
   `detail-usage` map, title slots, compiled directive program, instance salt,
   and source locations. A private embedded construction path supplies
   the entry to `embedded_template_at`; `embedded_catalog` uses the
   same cached embedded templates and the catalog's existing cross-template
   checks. Preserve `PreparedCatalog::templates()` as a slice of
   `PreparedTemplate`, cloning shared handles when assembling that slice.
   `PreparedCatalog::parse`, `PreparedTemplate::parse`, and
   `PreparedTemplate::parse_declaration` continue parsing supplied text into
   private entries and never read or write the embedded storage. DMLS calls
   the last two with an editor buffer when a `user-events/**/event.md` is
   open, for diagnostics and completion; that path stays as it is. Evidence:
   `catalog.rs::{embedded_catalog, embedded_template_at, PreparedCatalog::parse}`,
   `dmls/src/diagnostics/frontmatter.rs::user_event_template_diagnostics`,
   `dmls/src/providers/frontmatter/event_template.rs::completion`, and
   `template/mod.rs::PreparedTemplate`, which keeps the declaration value and
   its three prepared schema fields apart from template-local content.

6. **Use one detail reader and preserve all validation.** The
   `$schema`/`detail` envelope checks, `check_detail`, and `compile` already
   run through `DetailDeclaration::of_frontmatter` for both full and
   detail-only preparation; keep that single reader and add no second one.
   What remains is the embedded cache and the cause check. Cache schema errors before source location is attached, then
   locate them against the template being read. Route
   `schema::validate_embedded_cause_detail` through `embedded_detail`, preserving
   its `example.cause.detail` path and optional-null checks. It must never call
   `embedded_catalog` or `embedded_template_at`. Continue checking template
   headers, inheritance, deepest example selection, every expression, immediate
   causes, and rendered examples in the full pipeline and verifier.
   `detail-usage` is a top-level template field, outside `$schema`. Its shape
   check (`schema::detail_usage`) and its accounting (`usage::account`, which
   reads `ACTIVE_CLASSIFICATIONS`, the embedded prefixes, and
   `producer_contracts::supported_paths`) stay in full preparation and never
   run for a detail-only lookup. Neither calls the catalog. Evidence:
   `template/schema.rs::{locate, validate_embedded_cause_detail}`, the latter
   of which re-reads and recompiles the cause template's declaration on every
   call today; `template/mod.rs::parse_unlocated`; and
   `PreparedCatalog::{parse, verify}`. This dependency direction prevents
   reentrant initialization of the full catalog.

7. **Borrow each built-in inventory independently.** Change
   `host_profile::builtin_error_codes(host: &str)` to return
   `&'static BTreeMap<String, Vec<String>>`, with separate lazy maps for `md`
   and `claudine` and one shared empty map for every other name. It already
   builds names through `embedded_detail`; read them from `field_names()` and
   keep its panic on an active classification without a valid template, for
   both `Ok(None)` and `Err`. Retain the exact current first-segment exclusion
   list for `md` and Claudine's `composition.cancelled` detail order
   `group, leg, cause`. Update
   `host_profile::lifecycle_artifact_with_errors`,
   `dmls::overlay::error_codes::KnownCodes::builtin_with_states`, and
   `claudine/cli/src/commands/errors.rs::inventory` to iterate the borrowed
   map. Existing tests using `.keys()` or `.len()` need no ownership changes.
   Keep `errors::inventory` using the full catalog for template-derived
   severity; that explicit reporting command is an allowed full-catalog
   consumer. The field names each code publishes changed with event-templates,
   whose final phase regenerated the inventory and lifecycle artifacts. Those
   regenerated files are this plan's baseline: borrowing must leave them
   byte-identical. Evidence: the complete `builtin_error_codes` caller search,
   repeated on 2026-12-08, and the three production call sites above.

8. **Cache only the built-in DMLS base tables.** Give `KnownCodes` separate
   `OnceLock<Arc<KnownCodes>>` cells for `md` and `claudine`. `builtin` and
   `builtin_with_states` reuse those cells when `states` is absent or its
   `errors` map is empty: `from_metadata` reads only that map. Nonempty states
   create a document-specific table through the existing builder, with state
   fields replacing a matching built-in code and clearing that code's template
   schema as today. `template_detail` already reads `embedded_detail` and
   not the full catalog; adapt it to the `Result` of Rule 3. Preserve `KnownCodes::open`, external published metadata,
   legacy list-field precedence, classification guards, and independent error
   and cause proofs. Leave `EventTypeCatalog`'s ownership API unchanged.
   `from_metadata` asks `template_detail` for every published code of a
   built-in host, so building a base table prepares the detail declaration of
   every template that host selects, once per process. That cost is accepted;
   do not add a second laziness layer inside `KnownCodes`.
   Evidence: `error_codes.rs::{from_metadata, template_detail, open}` and
   `event_views.rs::LifecycleHost::{md, of_with_states}`.

9. **Use a grouped HTML collector with fixed call-site orders.** Add the
   private-to-crate `HtmlClassifier` function-pointer alias,
   `GRAPH_CLASSIFIERS`, `COMPOSE_CLASSIFIERS`, and
   `extract_html_groups(content, source, classifiers) ->
   (Vec<Vec<ReferenceRecord>>, Vec<Range<usize>>)` in `reference/html.rs`.
   Apply the requested classifiers during one `visit_html_elements` traversal
   and return groups in request order. Graph order is anchors, images, video,
   audio, sources, iframes, scripts, link tags, meta tags, styles. Composition
   order is anchors, images, video, audio, sources, iframes, link tags, scripts.
   Retain one-kind wrappers by delegating to this collector. Evidence:
   `graph.rs::extract_all_references`, `link_resolve.rs::link_resolve_with_edits`,
   and `link_normalization.rs::normalize_links` have those distinct orders.

10. **Reuse inactive ranges without changing Markdown parsing.** Add
    `extract_markdown_links_with_inert` and
    `extract_markdown_images_with_inert` in `reference/local.rs`, taking
    `&[Range<usize>]`. Their common `extract_inline_refs` receives
    `Option<&[Range<usize>]>`: the new entry points pass `Some`, including an
    explicitly empty slice; the existing one-kind wrappers pass `None` and
    derive ranges only after finding records, preserving their lazy scan.
    `graph::extract_all_references` and each composition link stage run the
    grouped HTML collector first and pass its ranges to both readers. Append
    Markdown links and images before HTML groups. Keep Markdown reader options
    at tables plus strikethrough, and suppress only records whose starting byte
    lies in a half-open inactive range. Keep graph's stable `(line, span.start)`
    sort, each style block's CSS imports followed by font references, and style
    block records after those derived records. Scan the two composition stages
    separately because their input text changes. Evidence:
    `local.rs::extract_inline_refs` and the three consumers in Rule 9.

11. **Replace only the HTML-node parser.** Phase 2 keeps
    `output::parse_mdast`; Phase 3 changes the node source to pulldown-cmark
    with tables, strikethrough, task lists, and footnotes enabled. Accumulate
    the `Html` event text inside each `Start(HtmlBlock)`/`End(HtmlBlock)` pair
    into one node; standalone `Html` and `InlineHtml` events remain separate
    nodes. Store node text as `Cow<str>`. Keep `scan_elements`, raw-text closer
    discovery, and active-element classification authoritative. Put the no-`<`
    fast path before parser construction in `visit_html_elements`, so it also
    protects `inert_ranges`, masking, and one-kind callers. Evidence:
    `html.rs::{collect_html_nodes, visit_html_elements, scan_elements}` and
    the spec's explicit author ruling.

12. **Map block boundaries from original source.** Match the existing node's
    first nonblank start after its parser-admitted indentation (at most three
    bytes), and strip trailing CR/LF from its original-source end. Derive that
    end from the final contributing event's offset range, with trailing line
    ends removed from the corresponding source slice, never from accumulated
    event-text length. Retain event-derived starts and use `LineMap` for node
    text positions on continuation lines; extend that mapping at CRLF and
    end-of-node boundaries so normalized text newlines cannot advance a byte
    into a container prefix or UTF-8 scalar. Keep CSS's `LineMap` consumer
    compatible. Evidence: `html.rs::{HtmlNode, LineMap, closer_in_later_node}`,
    `reference/css.rs`, and S2's confirmed quoted/listed-block end defect.

13. **Preserve existing behavior and index compatibility.** S2 reports zero
    complete-record differences across 7,290 documents; its known source-end
    bug is an adapter defect, not a requested product change. The inspected
    evidence identifies no public-behavior mismatch requiring a ruling.
    Preserve current reference records and index format/version; repair
    adapter discrepancies against the Phase 1 fixtures rather than updating
    their expected outputs. Keep CLI reference-report goldens unchanged.
    Evidence: S2's record comparison and
    `darkmatter/cli/tests/l1/reference_report_baselines.rs`.
    The test snapshot helper must explicitly include every `ReferenceRecord`
    field and the complete `origin`, including `span`; its production
    `Serialize` implementation intentionally omits source spans and cannot
    serve as a complete-record baseline.

14. **Borrow through a scoped callback.** Replace only the overlay's private
    lookup with
    `with_def_at_path<R>(shape: &SchemaShape, path: &[&str],
    definitions: &dyn DefinitionLookup, read: impl FnOnce(&PropertyDef) -> R)
    -> Option<R>`. Its `inline_shape` helper returns
    `Option<Cow<'a, SchemaShape>>`: no inline object yields `None`, one is
    borrowed, and multiple objects merge into a default shape using the
    existing `merge_shape`/`merge_defs` order and deduplication. Recurse through
    the remaining path while an owned merge is alive. Update
    `frontmatter_authoring` to compute both `meta_schema_kinds` and
    `is_schema_table` inside the callback. Preserve empty/missing paths,
    non-object ancestors, authored literal dotted keys, and one-level
    `resolved_alternatives` expansion per path step. Leave
    `providers/frontmatter.rs::def_at_path` unchanged: it deliberately descends
    the first matching inline alternative. Evidence: the overlay lookup's
    single production caller, its merge helpers, the provider's separate
    lookup, and S4.

15. **Count actual work, not requests.** Add
    `Work::{UserEventFullPreparation, UserEventDetailPreparation,
    UserEventFactsPreparation, HtmlReferenceParse}` to the existing test-only
    counter facility and its `ALL` list. Increment at the shared full
    declaration-construction entry, actual detail preparation, actual facts
    preparation, and HTML parser construction respectively. Cache hits must
    increment none of the preparation counters. The full-preparation counter
    also moves when DMLS parses an open template buffer, which is correct and
    is why the cold scenarios of Rule 16 open no template document. Keep
    production builds free
    of these counters through `note_work!`. Evidence:
    `darkmatter/lib/src/work_counters.rs`, `template/mod.rs::declaration_unlocated`,
    and DMLS's existing `darkmatter/work-counters` dev-dependency. No production
    configuration switch or counter transport is required.

16. **Use L1 and fresh in-process protocol sessions.** Add clean-open/edit
    scenarios to `dmls/tests/l1/registered_error_codes.rs`, using the existing
    `Session`, `Fixture`, and `LspFixture` helpers. Each cold scenario is a
    separate nextest test, starts its work snapshot before fixture/server
    setup, performs no full-catalog warmup, waits for versioned diagnostics,
    flushes the server, and asserts its work delta after shutdown. The fixture
    copies the committed lifecycle artifact rather than generating a full
    catalog. Neither cold scenario opens a `user-events/**/event.md`. The
    Claudine scenario guards on `err.code == 'agent/exited'` and reads one
    typed detail field of that code. The spec's example field is
    `native_line`, but the `agent` family had not been migrated when this plan
    was refreshed. Task 1.3 fixes the field: `native_line` if the final
    `agent/exited` template still declares it, otherwise that template's first
    declared scalar field. Use separate unit tests for `Arc::ptr_eq` base-table identity and
    state-view isolation. No added L2/L3/browser test or focused window is
    necessary. Evidence: `registered_error_codes.rs::Session`,
    `claudine_schema_discovery.rs::Fixture::install`,
    `tests/common/mod.rs::LspFixture`, and nextest's process-per-test contract.

17. **Keep compatibility checks independent of the cache under test.** Build
    the expected full catalog with
    `PreparedCatalog::parse(embedded_sources().iter().copied())`. Compare every
    active classification's selected prefix, complete declaration, ordered
    field names, and lowered detail schema to `embedded_detail`, extending the
    existing `the_detail_only_reading_equals_each_prepared_templates_detail`
    test. Compare the prefix with `PreparedTemplate::prefix()` of the template
    that source-built catalog selects. Also compare facts schemas and facts
    shapes for every embedded template. Preserve full verifier/gallery tests
    and published-event range/payload tests. Use pointer equality and work
    deltas to prove reuse, not just equal schema values: one template's
    detail-only and full paths always return the same schema address, and two
    templates share an address only if Rule 4 built the interner. Evidence:
    `lib/tests/l1/{user_event_catalog, user_event_gallery}.rs` and
    `dmls/tests/l1/user_event_occurrences.rs` already provide these boundaries.

18. **Make the final sample small and reproducible.** Run release measurements
    only on the current Linux host, using the review's `latency-driver.py`
    directly, with two fresh sessions per document, `--no-index`, 30 edits,
    and distinct temporary cache/output directories. Use the lifecycle and
    large documents named in the spec. The historical tiny fixture is absent
    from the committed measurement files, so create the fixed 14-line fixture
    below and `b.md` containing `# Guide\n\nA local reference target.\n` in a
    temporary two-file Git repository. Report that fixture substitution and
    actual document sizes. Run one repository cold-index sample through
    `dmls::bench::bench_cold`, the public function used by `--bench-index`;
    collect CPU using the review's `cpu-time.py`. A temporary Cargo example
    calls that function and writes its JSON report to the requested output
    path. Archive the helper source under `measurements/` and remove its
    temporary example target after sampling. This excludes the benchmark
    command's separate warm process from cold CPU totals without changing
    shipped code or adding a permanent Cargo target. Do not run heap profiling,
    allocator instrumentation, watch storms, extra-open-document scaling, or
    cross-OS performance experiments. Evidence: `spikes/measure/run.sh` uses
    an uncommitted `$SCRATCH/tiny`; the review driver and CPU wrapper expose
    all requested measures.

    ```markdown
    ---
    title: Tiny
    tags:
      - dmls
    ---

    # Tiny

    Clean prose for document-open measurements.

    [Guide](./b.md)

    A final paragraph.

    ```

19. **Treat timings as local evidence and work bounds as regression gates.**
    Compare the finished sample to 120 ms first diagnostics, 90 MB first-open
    tiny RSS, 3.5 ms tiny edit, 8 CPU-seconds repository cold index, 30 ms large
    edit, and 6 ms each lifecycle completion/semantic tokens. Report each
    target as met or missed, along with raw samples and server stage times;
    timing misses remain explicit results, without adding a timed CI gate or
    expanding this fix's architecture. Deterministic work bounds, correctness,
    and required repository checks remain mandatory. The historical file
    count and shared-host wall times are context, not assertions. The spec set
    the first-diagnostics and memory targets with schemas shared between
    templates; where Rule 4 builds no interner, say so beside those two rows.
    Evidence:
    the spec calls these a “local check” and explicitly excludes timed CI
    benchmarks.

20. **Update current docs without rewriting history.** Update
    `darkmatter/docs/errors/user-events.md`, `darkmatter/docs/lsp/indexing.md`,
    and `.claude/skills/darkmatter/{SKILL.md, user-events.md, dmls.md}`.
    The caller's `docs/use-skills/use-darkmatter/library.md` already transcludes
    the user-event guide with `interpolate=false`; retain that mechanism and
    publish the refreshed caller skills with `just publish-skills`, without
    copying internals into them. Leave the README overviews unchanged: the
    inspected Darkmatter overview already links the user-event guide, and
    Claudine's overview already promises the preserved classified reports.
    The new API and performance architecture belong in the topic pages.
    Event-templates rewrote the user-event guide and edited both repo skill
    references; re-read each in its final state and add to it, without
    restoring text that fix removed.
    No dependency, schema source, generated registration artifact, or inventory
    format change is part of this fix. Evidence: the spec's documentation
    list, the caller library skill's existing user-event transclusion, and
    repository documentation conventions.

### Input Robustness Matrix

The Markdown and HTML grammars and schema walker do not need configuration
matrices. The factored YAML declaration reader does: keep the existing YAML
loader and field validators, and extend their existing tests once at the public
`PreparedTemplate::{parse, parse_declaration}` boundary. Every invalid shape
returns the existing classified, located `TemplateError`, yields no prepared
template/catalog, evaluates nothing, and publishes nothing. Assert the
classification, field path, and source offset rather than message text alone.

- **Shared declaration validator:** cover absent, explicit null, wrong scalar
  or collection type, and empty mapping/string for `$schema` and its `detail`;
  absent/null/wrong-type/empty `$constraints`; and absent/null/non-boolean/false
  `closed`. The valid exception is an empty *closed* detail object
  (`$constraints: { closed: true }` with no data properties), which produces
  an empty ordered field list. Unknown/extra declaration-envelope keys remain
  errors. Retain concrete nested types, constraints, and inherited-field
  checks. Extend `declaration_refuses_imports_slots_defaults_and_missing_closure`
  and `empty_closed_detail_and_quoted_yaml_are_valid` in
  `lib/tests/l1/user_event_templates.rs` rather than creating parallel readers.
- **Existing header validators:** preserve the current title, severity, and
  example shape tests, adding a positive control and located-error assertions.
  Defaults inserted by `normalize_example` remain unchanged; no new absent or
  null fallback is introduced. Retain the existing list-element validation
  tests for example facts; do not multiply them across templates.
  `detail-usage` is an admitted header field that the factored reader does not
  touch. Its matrix already exists
  (`detail_usage_entries_are_checked_against_reads_declarations_and_producers`
  and `detail_usage_metadata_matrix_fails_whole_and_keeps_absent_distinct`);
  keep both passing unchanged and add one control proving a detail-only lookup
  succeeds for a template whose `detail-usage` is present.
- **One YAML loader:** extend
  `yaml_duplicate_trailing_and_unclosed_documents_are_rejected` to assert
  locations for duplicate top-level and nested keys, invalid/trailing YAML,
  and a second YAML document inside frontmatter. Include `detail:` as explicit
  null, a quoted valid declaration, and a valid empty closed object as controls.
  Markdown following the closing fence is the template body, not trailing
  YAML. These cases use the existing
  `template/schema.rs::frontmatter` →
  `markdown::parse_yaml_map_rejecting_duplicates` →
  `simplified_schema::numeric::load_admitted_yaml` loader chain.
- **CLI wiring:** extend the existing template-authoring public-path coverage
  in `lib/tests/l1/user_event_authoring.rs` and
  `cli/tests/l1/schema_validate_shipped_artifacts.rs::event_template_authoring_uses_the_shipped_passive_contract`
  with one control and two refusals
  (null detail and duplicate key). Assert rendered location and no evaluated
  template content. Keep the exhaustive matrix in-process.
- **Smell audit:** search the edited reader for `#[serde(default)]`, `Option<T>`
  presence conflation, `filter_map(...as_str())`, `unwrap_or_default()`, and
  parse `.ok()` fallbacks. Existing optional cause/severity control and boolean
  RFC 3339 rejection checks do not supply default detail declarations. Preserve
  that distinction and record the matrix's complete row/column coverage in
  the implementation log.

### Wave 1

Task 1.3 runs first, because a failed starting-state check stops the plan.
Tasks 1.1 and 1.2 may then run concurrently. Assign disjoint files; the
coordinator owns shared test-root registration and runs validation once after
the wave.

- [x] **1.1 Reference baselines**
  - Extend `darkmatter/lib/tests/l1/reference_html_discovery.rs` with a compact
    fixed corpus and complete serialized reference-record expectations captured
    from the current parser before changes. Keep fixture input and expected
    records under `lib/tests/fixtures/reference_hot_paths/`, loaded explicitly
    through `include_str!` so repository test-input discovery sees them.
  - Cover multiple tags in one node, multiline attributes, tables, footnotes,
    quoted and listed multiline HTML with CRLF and non-ASCII text, style imports
    and fonts, and raw-text elements spanning nodes and paragraphs. Include a
    fake closing tag in inline code, the real closer, and an active reference
    after it; also retain a Markdown reference beginning before an inactive
    range. Pin order, IDs, attributes, source spans, and source slices.
  - Add composition assertions in the existing link-stage test modules for an
    active relative HTML destination that is rewritten, a raw-text-contained
    tag left byte-identical, and offset-preserving masking. Capture the existing
    CLI reference-report goldens without blessing or rewriting them.

- [x] **1.2 Work instrumentation**
  - Add the four counter kinds from Rule 15 and instrument the existing full
    declaration, detail compile, facts preparation, and HTML-node parser sites.
    Establish that a direct template parse and an HTML reference extraction
    actually move their counters; these positive controls prevent a disconnected
    counter from making later zero-work checks pass.
  - Pin the current host artifact/CLI JSON contract through the existing
    `lib/tests/l1/user_event_catalog.rs`, Claudine
    `lib/tests/l1/host_catalog.rs`, and `cli/tests/l1/errors_command.rs` checks.
    Add an expected full-inventory comparison built from the uncached source
    catalog, including every severity and ordered detail array.
  - Use `darkmatter/cli/tests/l1/schema_validate_shipped_artifacts.rs::event_template_authoring_uses_the_shipped_passive_contract`
    for CLI template admission coverage; retain its `CliProcessFixture`,
    shipped trigger, repository initialization, and existing test module.

- [x] **1.3 Starting-state checks**
  - Confirm `2026-12-05-event-templates-own-their-messages` is complete, as
    Rule 1 describes, and that `just user-event-catalog --check` passes from
    `darkmatter/` before any edit. Stop and report if not.
  - Take the declaration census of Rule 4 with a throwaway test or script over
    `embedded_sources()`. Record the template count, the number of distinct
    declarations, the sizes of the repeating groups, and which branch of
    Rule 4 applies. Do not keep the census as a test: the counts are expected
    to move as templates are added.
  - Read the final `darkmatter/user-events/agent/exited/event.md` and record
    the detail field the cold editor test reads (Rule 16).
  - Search `darkmatter/lib/src`, `darkmatter/dmls/src`, and `claudine/` for
    `embedded_catalog(`, `builtin_error_codes(`, and `embedded_detail(`.
    Rules 7 and 8 name three production callers of the second, and Rule 3
    names the callers of the third. On 2026-12-08 the first had no caller on
    an open or edit path: only `errors.rs::inventory`, an allowed
    full-catalog consumer, and two examples. Record any caller that differs
    from these lists and treat it under the same rules.
  - Write all four results at the top of `./implementation.md`.

Checkpoint: run focused `just test-slice` selections for the new baselines,
counter controls, and existing catalog/template tests. All expectations must
pass on the original behavior before Phase 2 begins. Keep these fixtures fixed
through the parser switch.

## Phase 2: Implement independent work reductions

### Wave 2

All three tasks depend on Phase 1 and may run concurrently. The catalog task
owns `user_events/`; the traversal task owns `reference/` and composition link
stages; the borrowing task owns `dmls/src/overlay/schema.rs`. Do not edit the
central counter registry concurrently; its kinds were established in Phase 1.

- [x] **2.1 Shared declarations**
  - Implement Rules 3–6 in `catalog.rs`, `template/mod.rs`, and
    `template/schema.rs`, on the branch of Rule 4 that task 1.3 recorded. The
    detail reader is already separate from header/example/message
    preparation; change `embedded_detail` to the `Result` of Rule 3, update
    its callers, and make embedded full preparation reuse its entry's
    declaration and lazy facts bundle. Leave
    `template/{usage, directives, expressions, completion}.rs` and
    `producer_contracts.rs` unchanged.
  - Keep a common catalog admission/verification pipeline with separate
    uncached-source and embedded-template construction entry points. Preserve
    partial-catalog refusal, parent checks, and cause validation; keep the
    embedded-only storage inaccessible from caller-source parse entry points.
  - Extend catalog tests to compare all active selections and all embedded
    detail/facts schemas and shapes against direct-source preparation. Prove
    one template's detail-only and full paths return the same schema address.
    Preserve ordered field names with `$` metadata excluded. Only where
    Rule 4 built the interner: prove matching declarations share schema
    addresses, differing nested types or constraints do not alias, and
    mapping-order differences do not alias, using an internal local interner
    fixture without exposing a new public caching API.
  - Prove a detail lookup performs zero full/facts preparations, a repeated
    lookup performs no new detail work, and first full use of one
    declaration prepares its facts once. Add concurrent-reader coverage for
    stable identity and complete initialization. Execute the scoped YAML
    robustness checks, plus the existing inheritance, cause, and message tests.

- [x] **2.2 Shared HTML traversal**
  - Implement Rules 9–10 while retaining the mdast HTML-node parser. Route
    graph extraction and both link stages through the grouped collector;
    retain all existing one-kind APIs and stable sort/input order.
  - Move inactive-range filtering into the Markdown reader path accepting a
    borrowed slice. Ensure that passing an empty supplied slice never triggers
    another HTML traversal. Keep standalone wrappers' behavior intact.
  - Assert exactly one `HtmlReferenceParse` through public
    `extract_document_references` for text containing HTML plus Markdown links
    and images, and zero for Markdown-only text. Assert one traversal per
    direct composition link-stage invocation, and separate scans for the two
    stages' different text. Keep these counters valid for the later parser
    replacement.
  - Correct the existing `graph.rs::extract_all_references` comment claiming
    the old implementation already used one pass. Describe the achieved scope
    precisely: one HTML traversal, with the Markdown-native readers unchanged.

- [x] **2.3 Borrowed schema walk**
  - Implement Rule 14, remove the overlay's obsolete owned-leaf lookup/helper,
    and classify the leaf inside the callback in `frontmatter_authoring`.
  - Add focused unit tests asserting pointer identity for a root leaf and a
    nested single-object leaf. Cover empty/missing paths and non-object
    ancestors without allocating a fallback shape.
  - Exercise `frontmatter_authoring` with overlapping inline union properties
    whose `schema` and `type-definition` contributions must both survive,
    mapping/table constraints, and a recursive reference reached after an
    owned merge. Retain tests for literal keys containing dots. Assert the
    actual `SchemaAuthoringState`/`FrontmatterSchemaValue` classification.
  - Run existing recursive-schema editor and frontmatter provider cases to
    prove the separate completion lookup's behavior stayed intact. Review the
    changed lookup's docs/comments alongside its implementation.

Checkpoint: run the catalog verifier and focused reference/link-stage,
template/catalog/gallery, overlay schema, and recursive-editor tests. This
checkpoint is the distinct reviewable one-traversal implementation on the old
HTML parser; record its passing evidence before Phase 3 changes the node source.

## Phase 3: Integrate shared readers and replace HTML nodes

### Wave 3

Both tasks depend on Phase 2 and may run concurrently in their separate source
areas. Their finished code is the input to the protocol tests and documentation
in Phase 4.

- [x] **3.1 Borrowed host inventories**
  - Implement Rules 7–8 in `lib/src/lifecycle/host_profile.rs` and
    `dmls/src/overlay/error_codes.rs`; update
    `claudine/cli/src/commands/errors.rs` to borrow map entries. Preserve its
    current template-derived severity and terminal rendering components.
  - Verify artifact bytes against the existing generated lifecycle artifacts
    and complete JSON inventory expectations, with `composition.cancelled`
    retained. Do not regenerate artifacts to accommodate an output difference.
  - Add identity tests for the library maps and both DMLS base tables, distinct
    host identities, empty-state reuse, and nonempty state views. Assert a
    state's matching-code override, unrelated built-in typed fields, and
    isolation from another document. Retain unknown-host/open fallback and
    external-host published-field precedence tests.
  - Search production DMLS and the built-in inventory builder for full-catalog
    calls; remove both identified hot-path calls. The explicit Claudine
    inventory report and catalog authoring tools remain allowed full readers.

- [x] **3.2 Offset HTML adapter**
  - Implement Rules 11–13 in `reference/html.rs`. Replace mdast node collection
    with pulldown-cmark offset events and remove its now-unused node imports
    and traversal. Retain the grouped collector and counter boundary from
    Phase 2.
  - Build block starts/ends and continuation-line mapping from the original
    input. Correct CRLF end boundaries and container-prefix gaps in the shared
    mapping without changing CSS import/font provenance. Keep raw-text closer
    searches restricted to HTML nodes, with the current no-real-closer behavior.
  - Run the fixed full-record corpus and source-slice assertions from Phase 1.
    Add a direct block-end regression where a quoted/listed opener's HTML block
    ends before a later-node closer; assert the inactive interval begins at
    the original block end and active content after the closer remains visible.
  - Exercise `Markdown::{links, image_references, inline_html_links,
    inline_html_image_references}` and `html::blank_raw_text_bodies` consumers
    as well as graph extraction. Keep masked text's byte length and whitespace
    unchanged, rewrite only active destinations, and retain CLI report bytes.

Checkpoint: pass focused inventory/known-code/registered-state tests, all
reference baseline and masking cases, composition link tests, and CLI reference
report baselines. Confirm the same one/zero HTML work assertions pass with the
new node parser. Repair adapter mismatches while retaining baseline outputs.

## Phase 4: Complete protocol coverage and current documentation

### Wave 4

These tasks depend on Phase 3 and can run concurrently: one owns tests, the
other owns docs and skill sources. The coordinator serializes test execution
and caller-skill publication after their edits are integrated.

- [x] **4.1 Cold editor contracts**
  - Add separate fresh-process L1 tests in
    `dmls/tests/l1/registered_error_codes.rs` for a clean Markdown document and
    a valid installed-Claudine document using
    `when: "err.code == 'agent/exited'"` and the detail field task 1.3
    recorded (written `err.detail.<field>` below).
    Take counter snapshots before constructing fixtures or initializing the
    server, not after host selection has warmed a cache.
  - Open, edit, close/reopen, and request completion in each scenario. Require
    zero full-template and facts preparations throughout; the Claudine
    completion must include `err.detail.<field>`, and its valid read must
    produce no diagnostic. Assert versioned publication completion before
    reading counters; consume the latest buffered publication correctly.
  - Retain the existing negative member/code, partial guard, nested detail,
    independent-cause, registered sequence-state, and rendered-event tests.
    Keep a separate rendered-warning case proving real event publication
    still lazily prepares a message and preserves its range and payload.
  - Complete the public-result YAML matrix and CLI wiring checks from Phase 1;
    perform the parse-default smell audit on the final reader implementation.

- [x] **4.2 Document shared lifetimes**
  - Update the user-event guide with a small Rust example borrowing
    `embedded_detail`, its typed error/absence result, ordered names, and
    the distinction between detail-only and explicit full preparation. Keep
    the guarded `err.detail` authoring example, full verifier instructions,
    custom-source isolation, and lazy real-event behavior.
  - Update the DMLS indexing guide to explain the one HTML scan per current
    document text, unchanged Markdown readers, and source-offset preservation
    for editor navigation/rewrites. Include a compact Mermaid flow from HTML
    nodes to grouped records and inactive ranges, without claiming all index
    parsing occurs once.
  - Update the three repo skill references in Rule 20 with accessor names,
    bounded cache ownership, callback lifetime rules, built-in table reuse,
    and the separate provider lookup contract. Retain the existing caller
    skill transclusion and verify the new public API passage reaches it on
    publication. Keep docs standalone and free of feature/fix references.

Checkpoint: run focused protocol/work-bound tests and `just publish-skills`
from `darkmatter/`. Inspect the composed user-event passage for intact Rust
examples and literal expression syntax. No installed skill is edited directly.

## Phase 5: Validate the implementation and record evidence

The following tasks run sequentially. Run one test/build workload at a time;
performance sampling begins after those workloads have stopped.

- [x] **5.1 Required validation**
  - From `darkmatter/`, run `just build`, `just test`, `just lint`, and
    `just user-event-catalog --check`. Use canonical nextest recipes; do not
    invoke `cargo test` or a formatting rewrite. During iteration use anchored
    `just test-slice` filters split into selections of at most 200 tests.
  - From `claudine/`, run `just test-library host_catalog::` and
    `just test-cli errors_command::`, plus
    `just test-cli commands::errors::tests::` for the CLI unit inventory
    comparison. Compile the affected
    library and CLI from the root with
    `just _build claudine 'Claudine Library'` and
    `just _build claudine-cli 'Claudine CLI'`, and lint them with the
    package-scoped shared recipes
    `just _lint claudine` and `just _lint claudine-cli`.
  - Retain normal repository cross-platform verification for macOS, Linux,
    native Windows, and WSL2; do not add a CI matrix, timed gate, platform
    exclusion, or new tier. Record which environments have local evidence and
    which remain for the repository's existing verification. Load the `os`
    skill before diagnosing platform-only failures or claiming an environment
    cannot be tested. All new tests remain portable L1.
  - Confirm the user-event inventory, lifecycle registration artifacts,
    gallery, CLI report goldens, and index format/version are unchanged from
    the files event-templates left.
    Record actual commands, results, work counts, and remaining failures in
    `./implementation.md`. A failing deterministic contract is unfinished
    implementation work, not a deferred ruling.

- [x] **5.2 Release measurements**
  - Build `cargo build --release --locked -p darkmatter-lsp --bin dmls` and use
    that exact binary for every sample. Resolve Cargo's configured target
    directory from `cargo metadata --no-deps --format-version 1`; do not assume
    an unconfigured `target/release` location. Record host facts through Sniff,
    binary/tree identity, actual document sizes, and cache isolation.
  - Run the six latency-driver sessions fixed in Rule 18, invoking
    `darkmatter/reviews/2026-12-04-dmls-perf/measure/latency-driver.py` with
    `--dmls`, `--root`, `--doc`, `--out`, `--cache`, `--no-index`, and
    `--edits 30`. For the cold-only sample, temporarily add
    `darkmatter/dmls/examples/cold_index_sample.rs`, accepting repository,
    fresh store, and output paths as its three arguments. It calls
    `dmls::bench::bench_cold` once and writes `{ files, cold }` as JSON directly
    to the output file, using existing dependencies. Build it with
    `cargo build --release --locked -p darkmatter-lsp --example cold_index_sample`
    and run it once under
    `darkmatter/reviews/2026-12-04-dmls-perf/measure/cpu-time.py -n 1 --`.
    This wrapper suppresses child stdout, so the helper writes its own report
    file. Archive the helper source under `measurements/cold-index.rs`, then
    remove the temporary example source; retain no new manifest entry.
  - Save raw JSON, the fixed tiny fixture, commands, stage-time extracts, and
    a table comparing all targets under this fix's `measurements/` directory.
    Use medians across the two first-open/RSS samples and each driver's edit
    and request medians. Report the CPU wrapper's user-plus-system time for
    the cold-only process alongside the cold-fill counts and times from its
    JSON report. Do not run a second cold pass through `--bench-index`.

- [x] **5.3 Completion record**
  - Re-read changed comments and docs against the final behavior, review
    cache initialization paths for reentrancy and supplied-source insertion,
    and confirm both independent `err` subjects and state overrides remain
    covered. Confirm each baseline still checks complete records and source
    spans rather than only target URLs.
  - Finish `./implementation.md` with phase/check results, the local target
    table including misses, the tiny-fixture substitution, API ownership
    changes, and any concrete spec departures, including the Rule 4 outcome.
    Check off completed tasks in
    this plan. Leave historical specs unchanged and do not move lifecycle
    directories or run `just complete`.
  - Keep timing observations explicit and do not add an approval step before
    Phase 6.

## Phase 6: Refresh the plan for `2026-12-04-dmls-perf-part2`

`2026-12-04-dmls-perf-part2` is implemented next, in this branch. Its plan was
written before this fix and before event-templates, and refreshed once on
2026-12-06 for event-templates only. This phase brings it up to date with the
tree this fix leaves. It edits one file,
`darkmatter/fixes/2026-12-04-dmls-perf-part2/plan.md`, and changes no code,
test, or spec.

The tasks run sequentially.

- [x] **6.1 Compare the plan with the finished tree**
  - Read that plan in full and its spec's requirements. For every file,
    symbol, test name, and count it cites as evidence, check the finished
    tree and note each one that moved, was renamed, or no longer holds. Use
    symbol names; that plan already says line numbers move.
  - Pay particular attention to what this fix changed:
    - `darkmatter/dmls/src/overlay/error_codes.rs`: built-in `KnownCodes`
      tables are now process-wide `Arc`s. Check that plan's install stamp and
      analysis reuse (its R28) and its host presentation views (its R38)
      against a table that is never rebuilt, and say which of them, if any,
      may hold the shared table.
    - `darkmatter/dmls/src/overlay/schema.rs`: the scoped
      `with_def_at_path` callback replaced the owned lookup. Check any step of
      that plan that reads or caches a leaf definition.
    - Work counters: this fix added `Work` kinds in
      `darkmatter/lib/src/work_counters.rs`, and that plan adds fields to
      `dmls::work_counters::WorkCounts` (its R7). Confirm the names do not
      collide and that its `each_helper_counts_its_own_work` change still
      lists every field.
    - `darkmatter/dmls/tests/l1/registered_error_codes.rs` and
      `tests/common/mod.rs`: the cold-open tests of task 4.1 wait for
      versioned diagnostics. That plan replaces request-as-proof waits with a
      barrier (its R18) and defers a host's presentation to a later job (its
      R35–R39). Add these tests to its fixture migration, and add a
      requirement that they keep asserting zero full-template preparations
      once the presentation job runs.
    - `.claude/skills/darkmatter/dmls.md` and `darkmatter/docs/lsp/`: both
      fixes edit them. Point that plan's documentation tasks at the text this
      fix left.
  - Check its "Part 1 overlap" rule (R3) and its refresh note against what
    this fix actually built, including the Rule 4 outcome.

- [x] **6.2 Update the plan**
  - Edit only rules, tasks, and evidence that the comparison shows are wrong
    or incomplete. Keep its rule numbers stable; add a lettered rule (for
    example `R28a`) where a new one is needed. Do not reorder its phases,
    change its Definition of Done, or reopen an author ruling. A conflict
    with a ruling is reported, not resolved.
  - Add a dated entry to its refresh note listing each change and the reason,
    as this plan's own refresh table does.
  - Leave its frontmatter `status` and `phase` as they are. Do not commit.

- [x] **6.3 Completion record**
  - Record in `./implementation.md` what was changed in that plan, and
    anything found that needs the author's decision before it starts.
  - Check off this phase and report implementation complete, ready for
    review, only after the required correctness checks of Phase 5 pass.