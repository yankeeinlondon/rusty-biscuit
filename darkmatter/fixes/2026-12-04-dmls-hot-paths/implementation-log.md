---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-04-dmls-hot-paths/spec.md
plan: darkmatter/fixes/2026-12-04-dmls-hot-paths/plan.md
implemented-by: claude/opus
started-phase: 1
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
packages:
    - darkmatter
    - darkmatter-cli
    - claudine
    - claudine-cli
decisions-for-review:
    - |-
        Detail-preparation counting. The plan says to count "actual detail preparation" at the shared detail reader. Two other places also compile a template's detail declaration today: the check of an example's cause (`schema::validate_embedded_cause_detail`) and the editor typing of `err.cause.detail` reads (`expressions::cause_detail_schema`). I count those too, so the counter equals real detail compilations. Alternative: count only the shared reader, which makes the counter a "reader calls" count and hides the two recompiling paths. Reversing it means deleting two `note_work!` lines; no test depends on those two sites yet.
    - |-
        Location defects left for Phase 2. Pinning current behavior exposed three imprecise error locations that already exist: YAML loader errors (duplicate nested key, invalid YAML, trailing content, second document) are reported at the start of the frontmatter by full template preparation even though the loader knows the exact place; a duplicate key inside `$schema.detail` is reported at a line relative to the nested mapping, not the file; and `example: {}` reports path `code` instead of `example.code`. Phase 1 only captures baselines, so I did not change them: the tests pin the classification, path, and key name, and do not pin the wrong line. Phase 2 reworks how detail errors are located (Rule 6) and is the natural place to fix the first. Alternative: fix all three now, at the cost of mixing behavior changes into the baseline phase. If the reviewer wants them fixed in this fix, the tests in `user_event_templates.rs` that expect offset 4 need new expected offsets.
message-to-agent: |-
    Phase 1 is done; the starting-state results (census: 158 templates, 155 distinct declarations, three repeating pairs, so NO interner; cold Claudine field is `err.detail.reason`) are at the top of this log, which is the record the plan calls `./implementation.md`.
    Things Phase 2 must know:
    1. A third detail-compile path exists that the plan does not name: `darkmatter/lib/src/user_events/template/expressions.rs::cause_detail_schema` re-reads and recompiles the cause template's `$schema.detail` on every call during full preparation (it serves `err.cause.detail` typing). Task 2.1 says to leave `expressions.rs` unchanged, but Rule 6's intent (one reader, cached embedded detail) covers it; consider routing it through `embedded_detail` too, and record the choice.
    2. Work counters were added and are counted at: `declaration_unlocated` (full), `DetailDeclaration::of_frontmatter` + `schema::validate_embedded_cause_detail` + `expressions::cause_detail_schema` (detail), `schema::facts_schema` (facts), and before `parse_mdast` in `reference/html.rs::visit_html_elements` (HTML). Keep the detail count equal to real compilations when you reroute the cause paths.
    3. Tests that will need updating when Rule 3 lands (`embedded_detail` returns `Result<Option<..>>`, `DetailDeclaration::parse(prefix, source)`): `lib/tests/l1/hot_path_work_counters.rs` (all four tests; the embedded-detail one already asserts 0/1/0 then 0/0/0 and pointer identity) and `lib/tests/l1/user_event_templates.rs` (`declaration_refuses_imports_slots_defaults_and_missing_closure`, `empty_closed_detail_and_quoted_yaml_are_valid`, `yaml_duplicate_trailing_and_unclosed_documents_are_rejected` call `DetailDeclaration::parse(text)` and `embedded_detail(code).expect(..)`). Those tests currently assert `DetailDeclaration::parse` field errors with classification and path only (its offset is 0 today); once Rule 6 locates detail errors, add the offset.
    4. Existing location defects recorded under "Input robustness matrix" in this log (full-preparation YAML loader errors land at offset 4; nested duplicate-key line is relative; `example: {}` path is `code`). The first is in `schema::locate`, which Rule 6 touches; see decisions-for-review.
    5. Reference baselines live in `lib/tests/fixtures/reference_hot_paths/` and must not be re-blessed; `extracting_references_from_html_parses_the_document_for_html_nodes` only asserts >= 1 HTML parse today. Task 2.2 should tighten it to exactly 1 (and 0 for Markdown-only text).
---

# Implementation Log for 2026-12-04-dmls-hot-paths (6 phases)

The plan refers to this record as `./implementation.md`; this file is that
record.

## Starting state (task 1.3, 2026-12-10)

1. **Event-templates is complete.**
   `2026-12-05-event-templates-own-their-messages` records `completed-phase: 6`
   and `implemented: true` in its implementation log, with five reviews.
   `LEGACY_DETAIL_USAGE` no longer appears in
   `darkmatter/lib/src/user_events/catalog.rs`. `just user-event-catalog
   --check` from `darkmatter/` passed before any edit: "Verified 158 embedded
   user-event templates and 172 active classifications."
2. **Declaration census (Rule 4).** Over `embedded_sources()` (158 entries in
   `lib/src/user_events/embedded_templates.rs`), each template's
   `$schema.detail` read as compact, order-preserving JSON (`md get … --compact`):
   - templates: 158
   - distinct declarations: 155
   - repeating groups: three pairs (6 templates):
     `agent/plan-capped` = `agent/plan-capped/weekly`;
     `condition/undefined-untyped` = `interpolate/undefined-untyped`;
     `expression/arguments/missing` = `expression/arguments/too-many`
   - 6 of 158 (3.8%) repeat: the **"fewer than one third"** branch applies.
     No interner and no `SharedTemplateSchemas` will be built. Sharing between
     templates is a departure from the spec, and the spec's 610 ms → 96 ms
     full-catalog figure, which depended on that sharing, is not a target.
   - The census was a throwaway script (`/tmp/census/census.py`), not kept as
     a test, as the plan directs.
3. **Cold editor field (Rule 16).** The final
   `darkmatter/user-events/agent/exited/event.md` no longer declares
   `native_line`. Its first declared scalar field is `reason`
   (`enum(agent_failure, provider_exited, sequence_task_prompt_failed,
   loop_iteration_failed; required)`). The cold Claudine test reads
   `err.detail.reason`.
4. **Caller search** over `darkmatter/lib/src`, `darkmatter/dmls/src`, and
   `claudine/`:
   - `embedded_catalog(`: no caller in `darkmatter/lib/src` or
     `darkmatter/dmls/src` besides its definition. Production caller:
     `claudine/cli/src/commands/errors.rs::inventory` (allowed full-catalog
     consumer). Others are tests (`claudine/cli/tests/l1/dry_run_check.rs`,
     `claudine/lib/tests/l1/host_catalog.rs`) and the two
     `darkmatter/lib/examples/` programs. Matches the plan.
   - `builtin_error_codes(`: `host_profile::lifecycle_artifact_with_errors`
     (line 137), `dmls::overlay::error_codes::KnownCodes` (line 116),
     `claudine/cli/src/commands/errors.rs::inventory`, plus tests
     (`claudine/cli/tests/l1/errors_command.rs` using `.keys()`/`.len()`, and
     `errors.rs`'s unit test using `.len()`). Matches Rules 7 and 8.
   - `embedded_detail(`: `host_profile::builtin_error_codes`,
     `dmls::overlay::error_codes::template_detail`, and
     `lib/tests/l1/user_event_catalog.rs::the_detail_only_reading_equals_each_prepared_templates_detail`.
     Matches Rule 3.

## Phase 1

### Work counters (task 1.2, first bullet)

- Added `Work::{UserEventFullPreparation, UserEventDetailPreparation,
  UserEventFactsPreparation, HtmlReferenceParse}` to
  `darkmatter/lib/src/work_counters.rs` and its `ALL` list.
- Sites, all through `note_work!` (compiled out without `work-counters`):
  - full: entry of `PreparedTemplate::declaration_unlocated` (shared by
    `parse`, `parse_with_cause_severity`, and `parse_declaration`);
  - detail: `DetailDeclaration::of_frontmatter`, plus the two places that
    still compile a cause template's detail outside that reader:
    `schema::validate_embedded_cause_detail` and
    `expressions::cause_detail_schema`. Counting them keeps the counter equal
    to actual detail compilations; Phase 2 removes the first path (Rule 6);
  - facts: entry of `schema::facts_schema`;
  - HTML: immediately before `output::parse_mdast` in
    `reference/html.rs::visit_html_elements` (Phase 3 moves it to the
    pulldown-cmark parser construction).
- Positive controls in the new `lib/tests/l1/hot_path_work_counters.rs`
  (registered under `#[cfg(feature = "work-counters")]`):
  `a_full_template_parse_prepares_its_declaration_detail_and_facts_once`
  (1/1/1), `a_detail_only_parse_prepares_no_declaration_or_facts` (0/1/0),
  `an_embedded_detail_lookup_prepares_once_and_then_reuses_its_entry`
  (0/1/0 then 0/0/0, same address), and
  `extracting_references_from_html_parses_the_document_for_html_nodes`
  (≥ 1 today; one per extraction kind before Phase 2).
  `just test-slice 'test(/^hot_path_work_counters::/)'`: 4 passed.
- `just test-slice 'test(/^user_event_catalog::/) | test(/^user_event_templates::/)'`
  after instrumentation: 84 passed.

### Reference baselines (task 1.1)

- `lib/tests/l1/reference_html_discovery.rs` gained a complete-record
  snapshot (`reference_snapshot`): every `ReferenceRecord` field and every
  `ReferenceOrigin` field are destructured exhaustively (a new field fails to
  compile), with `origin.span` and the exact source slice it covers, then the
  four `Markdown` accessors (`links`, `image_references`,
  `inline_html_links`, `inline_html_image_references`). The production
  `Serialize` omits spans and is not used.
- Four tests, fixtures under `lib/tests/fixtures/reference_hot_paths/`, each
  loaded by `include_str!` inside its `#[test]`:
  - `baseline_multiple_tags_multiline_attributes_tables_and_footnotes`
    (`tags_tables_footnotes.{md,expected.txt}`);
  - `baseline_quoted_and_listed_html_with_crlf_and_non_ascii_text`: the
    fixture is stored LF (the repository normalizes text) and the test turns
    every line end into CRLF before extracting; blockquote and list
    containers, non-ASCII attribute values and targets, a quoted `<textarea>`
    whose closer is in a later paragraph, and a listed `<style>` whose closer
    is in a later node;
  - `baseline_style_imports_and_font_references`;
  - `baseline_raw_text_elements_spanning_nodes_and_paragraphs`: `<script>`,
    `<style>`, `<textarea>`, `<title>` bodies across paragraphs, a fake
    `</textarea>` in inline code followed by the real closer and an active
    reference after it, and Markdown links/images that start before an
    inactive range (kept) beside ones inside it (suppressed).
  The expected files were captured once from the current parser and reviewed
  by eye (each slice is exactly its tag, import, or link text); the capture
  code was removed and the tests only compare.
- Composition link stages (unit tests in `lib/src/markdown/compose/`):
  `link_resolve::tests::active_relative_html_destinations_are_rewritten_and_raw_text_tags_are_not`
  (rewrites only the active `<img>` and the quoted multiline `<a>`, edits name
  the authored ranges), `link_resolve::tests::masking_raw_text_bodies_preserves_offsets_and_whitespace`
  (`blank_raw_text_bodies` keeps length, CR/LF, tags, and text outside the
  body), and `link_normalization::tests::a_raw_text_contained_tag_keeps_its_absolute_destination`.
- CLI reference-report goldens (`darkmatter/cli/tests/l1/reference_report_baselines.rs`)
  pass unchanged; nothing was blessed.
- Current behavior pinned that a reader might not expect (pinned as is, not a
  defect for this fix): an `<a>` record's `display` attribute is empty for
  HTML anchors in graph extraction while the `inline_html_links` accessor
  reports the inner text; `inline_html_image_references` omits images inside
  quoted/listed HTML blocks that graph extraction reports.

### Host inventory contract (task 1.2, second bullet)

- `lib/tests/l1/user_event_catalog.rs`:
  `builtin_error_codes_equal_the_uncached_source_catalog_for_each_host`
  (`md`, `claudine`, and unknown hosts against an expectation rebuilt from
  `PreparedCatalog::parse(embedded_sources())`, including the seven
  Claudine-only families `md` omits and `composition.cancelled` =
  `group, leg, cause`) and
  `the_md_lifecycle_artifact_publishes_the_source_built_inventory`.
- `claudine/cli/src/commands/errors.rs::tests::inventory_equals_the_uncached_source_catalog`
  and `claudine/cli/tests/l1/errors_command.rs::errors_json_equals_the_uncached_source_catalog`:
  every entry, severity, and ordered detail array of the `errors` inventory
  (in-process and `claudine errors --json`) against the source-built catalog.
- `claudine/lib/tests/l1/host_catalog.rs::lifecycle_artifact::the_artifact_publishes_every_registered_code_with_its_detail`
  now builds its expectation from the uncached source catalog instead of
  `embedded_catalog()`, so a later cache change cannot make it compare the
  cache with itself.
- The committed generated artifacts were already compared byte-for-byte by
  the existing artifact tests; those pass unchanged.

### Input robustness matrix (baseline)

Pinned in Phase 1, before the Phase 2 reader refactor, so the refactor is
checked against observed behavior. Default outcome: every invalid shape is
`schema/malformed`, yields no template, and evaluates nothing.

| Field (reader) | absent | null | wrong scalar | wrong collection | empty | other |
| --- | --- | --- | --- | --- | --- | --- |
| `$schema` | error `$schema` @ offset 4 | error `$schema` @ key | number, string: error @ key | list: error @ key | `{}`, `""`: error @ key | extra key, misspelled `details`: error @ key |
| `$schema.detail` | (see `$schema` `{}`) | error `$schema.detail` @ `detail:` (also YAML `detail:` with no value) | number, string: error | list: error | `{}`, `""`: error | — |
| `$constraints` | error `$schema.detail` | error | number: error | list: error | `{}`, `""`: error | — |
| `closed` | error `$schema.detail` | error | `"true"`, `1`: error | — | — | `false`: error |
| empty closed detail | — | — | — | — | `{ $constraints: {closed: true} }`: **valid**, no data fields | — |

- The prepared readers (`PreparedTemplate::{parse, parse_declaration}`)
  agree on classification, path, and offset; `DetailDeclaration::parse`
  agrees on classification and path and reports offset 0 for these field
  errors today (it is not located; Rule 6 locates detail errors in Phase 2).
- YAML loader (`yaml_duplicate_trailing_and_unclosed_documents_are_rejected`):
  duplicate top-level, duplicate nested (`$schema.detail`), duplicate
  example key, a second document (`...` and `--- #`), invalid YAML, trailing
  content, and an unclosed fence are all refused with path `""`; the message
  names the key or loader line. Controls: a quoted declaration value, and
  Markdown containing `---`/`...` after the closing fence (body, not YAML).
- Header validators: the existing title/severity/example tests already assert
  refusal; the probe confirmed each refuses absent, null, number, `""`,
  whitespace, `{}`, `[]` with the field's path, and the detail-only reader
  accepts all of them (it reads only `$schema`). The detail-only control
  with `detail-usage` present: `DetailDeclaration::parse` of the shipped
  `interpolate/undefined-untyped` source, and `embedded_detail("agent/exited")`.
- CLI wiring (`event_template_authoring_uses_the_shipped_passive_contract`):
  a control plus `detail: null` (problem `/$schema/detail` at line 8,
  column 5) and a duplicate detail key (`frontmatter_parse` naming key
  `name`); a body sentinel proves nothing was evaluated. The library
  authoring route (`authoring_route_prepares_detail_usage_and_locates_its_refusals`)
  gained the same two refusals.
- Smell audit of the reader (`DetailDeclaration`, `schema::{frontmatter,
  required_map, check_detail, compile}`): no `#[serde(default)]`,
  `filter_map(..as_str())`, or `unwrap_or_default()` on a load-bearing field;
  the only `.ok()` fallbacks are in `expressions::cause_detail_schema`, which
  serves editor typing of `err.cause.detail` (an invalid cause declaration
  yields no type rather than an error; the catalog verifier judges it).

Existing location defects found (not changed in Phase 1, passed to Phase 2):

1. For YAML loader errors (duplicate nested key, invalid YAML, trailing
   content, second document) the prepared readers report offset 4 (start of
   frontmatter), while `DetailDeclaration::parse` reports the loader's own,
   more precise offset (for example the trailing `garbage`). `schema::locate`
   replaces the loader's offset for path `""`.
2. A duplicate key inside `$schema.detail` is reported as "line 8 column 9"
   by the loader for a key on file line 11: the line is relative to the
   nested mapping. The CLI shows it only in a `frontmatter_parse` message.
   The new tests assert the key name and do not pin the wrong line.
3. `example: {}` is refused with path `code` rather than `example.code`.

### Process note

The three baseline tasks were given to parallel subagents. Each stopped while
waiting for its own background test run and did not resume. The
coordinator finished the work in place. For task 1.1 that meant installing
the captured snapshots as the expected files and removing the temporary
capture code. For the matrix, it meant replacing two probe tests (deliberate
panics that print observed behavior) with real assertions built from the
probe output. Then it verified everything below.

### Verification (Linux, this host)

- Bracket 1 (changed symbols): the counter sites are reached only through the
  tests above. Slices, all passing:
  `just test-slice 'test(/^user_event_templates::/) | test(/^user_event_authoring::/) | test(/^user_event_catalog::/) | test(/^hot_path_work_counters::/) | test(/^schema_validate_shipped_artifacts::/)'`
  (104 passed);
  `just test-slice 'test(/^reference_html_discovery::/) | test(/^reference_report_baselines::/) | test(/^markdown::compose::link_resolve::/)'`
  (180 passed); `just test-slice 'test(/^markdown::compose::link_normalization::/)'`
  (25 passed); from `claudine/`,
  `just test-slice 'test(/^host_catalog::/) | test(/^errors_command::/) | test(/^commands::errors::tests::/)'`
  (20 passed).
- Bracket 2 (changed packages in full):
  - `darkmatter/`: `just test --no-fail-fast`: 20271 passed, 10 skipped. No
    test at or above 5 s.
  - `claudine/`: `just test --no-fail-fast`: 17839 passed, 16 skipped. No
    test at or above 5 s.
- Bracket 3 was skipped. The only exported addition is four variants on
  the test-only `darkmatter::work_counters::Work` enum, which no package
  outside `darkmatter/` matches on (Claudine has its own `Work`). No exported
  signature changed, and no existing public-surface test needed a new
  expected value. Both dependent areas that read the inventory ran in full
  anyway, above.
- `just lint`: `darkmatter/` and `claudine/` both pass. `just
  check-tier-coverage darkmatter`: no stranded tests.
- CI scope (`affected_scope.py` over the working tree): packages
  `claudine, claudine-cli, darkmatter, darkmatter-cli, test-toolkit`,
  change_class `package`. Gates were required and ran.
- Cross-OS: not needed for this phase. The phase adds no OS-specific
  code and changes no path handling, file-system access, or process
  spawning in production code (the only production edits are
  `note_work!` lines). Cross-OS checks are left to the final phase.
- `just user-event-catalog --check` passed before any edit (task 1.3).
