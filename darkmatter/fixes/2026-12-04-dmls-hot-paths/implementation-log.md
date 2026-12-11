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
decisions-for-review:
    - |-
        Detail-preparation counting. The plan says to count "actual detail preparation" at the shared detail reader. Two other places also compile a template's detail declaration today: the check of an example's cause (`schema::validate_embedded_cause_detail`) and the editor typing of `err.cause.detail` reads (`expressions::cause_detail_schema`). I count those too, so the counter equals real detail compilations. Alternative: count only the shared reader, which makes the counter a "reader calls" count and hides the two recompiling paths. Reversing it means deleting two `note_work!` lines; no test depends on those two sites yet.
    - |-
        Location defects left for Phase 2. Pinning current behavior exposed three imprecise error locations that already exist: YAML loader errors (duplicate nested key, invalid YAML, trailing content, second document) are reported at the start of the frontmatter by full template preparation even though the loader knows the exact place; a duplicate key inside `$schema.detail` is reported at a line relative to the nested mapping, not the file; and `example: {}` reports path `code` instead of `example.code`. Phase 1 only captures baselines, so I did not change them: the tests pin the classification, path, and key name, and do not pin the wrong line. Phase 2 reworks how detail errors are located (Rule 6) and is the natural place to fix the first. Alternative: fix all three now, at the cost of mixing behavior changes into the baseline phase. If the reviewer wants them fixed in this fix, the tests in `user_event_templates.rs` that expect offset 4 need new expected offsets.
    - |-
        Which one-kind reference readers were kept. The plan says to keep every function that extracts a single kind of reference. After the graph and both link stages moved to the shared scan, eight of them had no caller left except unit tests, and an unused function fails the lint. I removed the six for HTML tags (links, images, videos, audio, sources, iframes; the unit tests define their own one-line versions) and kept the two Markdown ones as test-only. The four that production code still calls (style, script, link, meta) are unchanged. Alternative: keep all eight and suppress the unused-code lint. Reversing it is a few lines each.
    - |-
        The type of a cause's detail fields now reads the shared cache too. The plan told me to leave `expressions.rs` and `completion.rs` unchanged, but `expressions.rs` held a third copy of the code that re-reads and recompiles a cause's detail declaration, on every call. It now borrows the same cached declaration as everything else, so a full catalog preparation compiles each detail declaration exactly once (a test pins this). `completion.rs` needed one line changed for the new field type. Alternative: leave the third copy, which keeps the files untouched but recompiles up to once per cause read. Reversing it restores one ten-line function.
    - |-
        YAML loader errors in a template are now placed where the loader says they are. Before, full preparation moved every one of them to the start of the frontmatter. Invalid or trailing YAML now points at the offending text, and a repeated key points at the start of the mapping that repeats it. The test that pinned the old positions was updated. The first Phase 1 location defect is therefore fixed. Phase 2 left the line number inside a duplicate-key message and the unqualified example-code path alone; the repair of review 1 subsequently qualified and located the example-code errors. Alternative for the loader change: keep the old positions, which means deleting one line in `schema::locate_all` and restoring four expected offsets.
    - |-
        The new HTML parser misjudges where some blocks end, and the fix repairs that. For `<style>`, `<script>`, `<pre>` and `<textarea>` blocks, pulldown-cmark waits for that element's own closing tag in lower case, while CommonMark (and the old parser) stops at any of the four in any case. Without a repair, `<STYLE>…</STYLE>` swallowed the rest of the document: a tag inside a later code sample became a live reference, and composing rewrote its path. Phase 3 repaired top-level blocks by parsing again at the next line, but left the same defect inside lists and quotes. The repair of review 1 replaces that suffix parse with a full-document parse over an equal-length patched copy, preserving containers and link definitions while taking node text from the original source. Alternatives remain accepting the wrong rewrites or fixing pulldown-cmark itself. Reversing the adapter repair removes `raw_block_end`, the patching helpers, and the retry loop, and restores the defect.
    - |-
        Small record differences the parser change leaves in place. I compared the old and new parsers on 3,913 repository documents and on random inputs. In the repository two documents differ, and neither changes a reference: `<runtime wording>` and some `<table>`/`<tr>`/`<td>` tags in table rows are no longer seen. On made-up inputs these remain: (1) a tag in a table cell beyond the header's column count, which GitHub drops from the page, is expected to be ignored now (the likely cause of the two above, not separately proven); an `<img>` there would stop being a reference. (2) A line indented four spaces directly after a table is read as another row, so `| a | b |\n|---|---|\n| \n    <img src="x">` now yields an image and before yielded none. (3) An unclosed `<style>` or `<script>` at the end of a list item or quote loses the line end after its last line from its recorded text. (4) A tag after a tab in a list or quote is now placed at its `<`; before, it was placed at the tab. (5) In a file using bare carriage returns as line ends, HTML references now report line 1, as Markdown links already did. Some of the same inputs made the old parser panic; for example "1. ```\n- `" did, and no longer does. The specification asks the author to rule on any change in public behavior; I kept these because each needs unusual input and matching them means re-implementing parts of the old parser. If any must match, only `collect_html_nodes` needs work, and existing editor indexes remain readable either way.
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

## Phase 2

Implemented on 2026-12-10 in one session, without subagents.

### Shared declarations (task 2.1)

- `catalog.rs` keeps one `EmbeddedEntry` per embedded template: its detail
  declaration, its prepared template, and its inheritance check. Detail-only
  lookups and full preparation read the same `Arc<DetailDeclaration>`, which
  also holds the lazy facts cell. `PreparedCatalog::parse` and `embedded_catalog` share
  one private `admit` pipeline; supplied sources get private entries.
- `embedded_detail` returns `Result<Option<&'static DetailDeclaration>,
  TemplateError>`. A refusal is cached unlocated and located on return.
  `DetailDeclaration` gained `prefix()` and `field_names()`; `parse` takes
  `(prefix, source)` and now locates its errors.
- The cause check and `err.cause.detail` typing borrow the cached entry, so
  no code recompiles a cause's declaration.
- **Departure from the spec (Rule 4):** schemas are not shared between
  templates. The census (158 templates, 155 distinct declarations) is the
  "fewer than one third" branch, so no interner exists.
- Reentrancy: preparing a detail entry calls nothing in the catalog, and an
  inheritance check reads only ancestors, so no cell waits on itself.

### Shared HTML traversal (task 2.2)

- `html::extract_html_groups` applies a fixed classifier list in one scan and
  returns the groups and the inactive ranges. The graph and both link stages
  use it. `visit_html_elements` returns early for text without `<`.
- The Markdown readers accept known inactive ranges; an empty slice means
  "none", never "not yet known".

### Borrowed schema walk (task 2.3)

- `with_def_at_path` replaces `def_at_path`; `inline_shape` borrows a single
  object and merges several. `providers/frontmatter.rs` is unchanged.

### Requirement to test

| Behavior | Test |
| --- | --- |
| Selected prefix, ordered names, declaration, and detail schema equal a source-built catalog, all active codes | `user_event_catalog::the_detail_only_reading_equals_each_prepared_templates_detail` (extended) |
| Longest whole-segment selection; absence is `Ok(None)` | `user_event_catalog::a_code_reads_the_declaration_of_its_longest_whole_segment_prefix` |
| Facts schema and shape equal the source's; detail-only and full share an address | `user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` |
| Detail lookup 0 full/facts, repeat 0 work | `hot_path_work_counters::an_embedded_detail_lookup_prepares_once_and_then_reuses_its_entry` |
| Full catalog: each detail and facts schema once | `hot_path_work_counters::preparing_the_full_catalog_compiles_each_detail_and_facts_schema_once` |
| Concurrent first readers | `hot_path_work_counters::concurrent_first_lookups_prepare_one_complete_entry` |
| Supplied source never fills the embedded entry | `hot_path_work_counters::a_supplied_source_never_fills_the_embedded_entry` |
| Detail and YAML loader refusals, with offsets, in all three readers | `user_event_templates::{declaration_refuses_imports_slots_defaults_and_missing_closure, yaml_duplicate_trailing_and_unclosed_documents_are_rejected, empty_closed_detail_and_quoted_yaml_are_valid}` (extended) |
| One HTML parse with links and images; zero without `<`; one with `<` but no tag | `hot_path_work_counters::{extracting_references_scans_html_once_and_text_without_html_never, text_with_no_tag_is_scanned_once_when_it_holds_an_angle_bracket}` |
| One scan per link stage | `link_resolve::tests::each_link_stage_scans_its_text_for_html_once` |
| Group order equals the one-kind readers | `reference::html::tests::groups_follow_the_requested_order_and_equal_the_one_kind_readers` |
| Root and single-object lookups borrow; missing paths | `overlay::schema::tests::def_lookup_reads_the_root_and_a_single_object_in_place` |
| Overlapping union, schema table, dotted key, recursion after a merge | `overlay::schema::tests::authoring_classifies_through_merged_unions_and_recursive_types` |

Robustness matrix: the Phase 1 rows still hold. Two cells changed:
`DetailDeclaration::parse` reports the same offset as the prepared readers,
and YAML loader errors keep the loader's offset. Smell audit: the edited
reader has no defaulting fallback on a load-bearing field; the one `.ok()` is
editor typing of a cause's detail, as before.

### Verification (Linux, this host)

- Bracket 1: `hug blast-radius` in `lib` and `dmls`, plus the changed tests
  and the reference baselines, in two slices: 160 and 178 tests, all pass.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/`: 20,281 tests, all
  pass, none at or above 5 s. `just lint` passes. `just user-event-catalog
  --check`: 158 templates and 172 active classifications verified.
- Bracket 3: run, because `embedded_detail` and `DetailDeclaration::parse`
  changed signature. No package outside `darkmatter/` uses either; Claudine
  reads `builtin_error_codes`, so its inventory tests ran: 20, all pass.
  `claudine-cli` lints.
- `affected_scope.py`: packages `darkmatter, darkmatter-lsp, test-toolkit`,
  change_class `package`, so both gates were required and ran.
- The reference fixtures and CLI report goldens are unchanged. This is the
  reviewable one-scan state on the old parser.
- Cross-OS: not needed here. Nothing OS-specific and no path, file-system, or
  process code changed; left to the final phase.

## Phase 3

### 3.1 Borrowed host inventories

- `builtin_error_codes` returns a borrowed map: one lazy map each for `md` and
  `claudine`, one shared empty map for other names. The artifact writer, DMLS,
  and `claudine errors` borrow from it.
- `KnownCodes` keeps one `Arc` per built-in host. Absent states and states with
  an empty `errors` map use it; anything else builds that document's own table.
- No generated artifact was regenerated.

### 3.2 Offset HTML adapter

`collect_html_nodes` now reads pulldown-cmark offset events. A throwaway test
compared it with the old collector on the 3,913 tracked Markdown files that
hold a `<` (up to 200 KB) and on about 140,000 random documents, including
CRLF ones. What that found and the adapter now handles:

| Input | Raw pulldown-cmark | Adapter (as before) |
| --- | --- | --- |
| Tag attribute continued on an indented paragraph line | keeps the indentation | drops it |
| CRLF inside a block | text has `\n` | text has `\r\n` |
| Unclosed `<style>` at the end of the document | body trimmed by the prototype | body keeps its line ends |
| Tag in an image's alt text | reported as HTML | ignored |
| Top-level `<STYLE>…</STYLE>`, or `<pre>` closed by `</script>` | block runs on | ends at that line |

`LineMap` offsets now stop at the end of their own line and on a character
boundary. The remaining differences are under `decisions-for-review`. The
comparison test was removed.

**Review correction, 2026-12-10:** the early-block-end row above originally
stated the adapter's result without limiting it to top-level blocks. The
Phase 3 adapter did not preserve the result inside a list or quote: after an
uppercase `STYLE`, `SCRIPT`, `PRE`, or `TEXTAREA` closing tag, a subsequent
fenced HTML sample in the same container is collected as active HTML.
Temporary L1 probes through `extract_document_references` and
`Markdown::compose_with` verified the extra references and rewritten sample
destinations; lowercase contained blocks and uppercase top-level blocks were
clean controls. The probes were removed after recording their results in
`./review-1.md`. The container bounds the mistake but does not prevent it.

**Review 2 verification, 2026-12-10:** the review-1 repair now preserves
these results inside quotes and lists as well. The earlier statements about
unrepaired containers and unqualified example-code errors no longer describe
the implementation. Reran all 218 `reference_html_discovery` tests, including
both composition stages and LF/CRLF source spans, and the template/catalog
tests that assert exact paths and offsets for invalid example and cause
codes through both public prepared readers. Those checks passed. The
decision notes above now distinguish the original implementation from the
verified repair; the Phase 1 baselines remain historical observations.

Rule 12 says to strip every trailing line end from a block. An unclosed block
at the end of the document is the exception, because stripping would have
changed its recorded body text.

### Requirement to test

| Behavior | Test |
| --- | --- |
| Inventory identity per host | `user_event_catalog::builtin_error_codes_are_one_map_per_host` |
| Inventory contents, artifact, CLI JSON | existing Phase 1 tests, unchanged expectations |
| Shared DMLS tables, empty states, unknown host | `documents_without_state_errors_share_one_table_per_builtin_host` |
| State override, cleared types, isolation | `a_documents_state_errors_override_a_code_in_that_documents_table_only` |
| Block end in quotes and lists, LF and CRLF | `a_contained_blocks_inert_range_starts_at_the_blocks_end_in_the_source` |
| Masking | `masking_a_contained_raw_body_changes_no_offset_prefix_space_or_tag` |
| Offset mapping | `line_map_offsets_stay_in_their_source_line_and_on_character_boundaries` |
| CRLF bodies, unclosed bodies, attributes | `a_crlf_body_keeps_its_line_ends_whatever_contains_it`, `a_raw_block_left_open_at_the_end_of_the_document_keeps_its_line_ends`, `a_tag_attribute_drops_a_paragraph_continuations_indentation` |
| Early block end, alt text | six rows in `reference_html_discovery` and `composing_leaves_a_code_sample_after_an_uppercase_closing_tag_alone` |
| Full records, CLI reports, one/zero scans | existing baselines and work counters, unchanged |

Undoing the block-end, alt-text, unclosed-body, and early-end handling together
made eight of these tests fail, at least one for each.

The Input Robustness Matrix does not apply: no file format or configuration
reader changed. Nothing crosses a new process or file boundary, so the tests
are L1.

### Test runs (Linux)

- Bracket 1: focused slices over the changed modules, all passing. Chosen by
  hand; `hug blast-radius` run from `darkmatter/` found no enclosing package.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/`: 20,297 passed, 10
  skipped by the recipe, none slow. `just lint` and
  `just user-event-catalog --check` pass; `just check-tier-coverage darkmatter`
  reports no stranded test. Lint required one assertion in a new test to be
  rewritten during that run; its module was rerun afterward and passes.
- Bracket 3: `builtin_error_codes` changed its return type, and `claudine-cli`
  is the only dependent that calls it. The `errors` command and host catalog
  tests (20) pass, and so does Claudine's `just lint`.
- Cross-OS: not run. Nothing OS-specific changed, nor paths, file access, or
  process spawning; left to the final phase.
- One build used `cargo test --no-run` for the comparison test; every reported
  result comes from the `just` recipes.

## Phase 4

### Work

- **4.1** `dmls/tests/l1/registered_error_codes.rs::cold_sessions` holds two
  fresh-process tests. Each takes its work count before any fixture exists,
  then opens, edits, closes and reopens, and completes a document, checking
  the published version each time and that no diagnostic is published. After
  shutdown, full-template and facts preparations must both be zero.
    - `a_clean_markdown_document_prepares_no_event_template`: a link to another
      document's heading, whose completion offers the heading.
    - `a_typed_failure_handler_prepares_no_event_template`: the installed
      Claudine fixture, guarded on `agent/exited` and reading
      `err.detail.reason`. It also requires that detail declarations were read
      on the first open and that nothing later read one again.
- The rendered-warning case is
  `user_event_occurrences::authored_typo_keeps_legacy_range_and_prepares_passive_shipped_message`,
  which already pinned range and payload. It now also requires exactly one full
  preparation, so it is the positive control that the counter moves in a
  DMLS process.
- **Publication order.** `take_buffered_diagnostics` returns the newest
  publication first, so a loop that keeps its last value keeps the oldest. The
  helper in `user_event_occurrences.rs` did that and was fixed. The same loop
  remains in `document_user_events`, `schema_key_diagnostics`,
  `review_cycle_schema`, `expression_call_diagnostics`, and
  `host_function_diagnostics`; `required_defaults`, `object_spread_editor`, and
  `lifecycle_host_profile` drain the same way and were not inspected further.
  All are outside this phase's files.
- **Retained tests.** The negative member and code, partial guard, nested
  detail, independent cause, routine cancellation, and rendered-event tests
  are unchanged. State-override tests are the Phase 3 unit tests in
  `dmls/src/overlay/error_codes.rs`.
- **YAML matrix.** Read against the plan's list; complete since Phase 1 and 2,
  so nothing was added. `$schema`, `detail`, `$constraints`, and `closed`:
  `declaration_refuses_imports_slots_defaults_and_missing_closure` covers absent,
  null, wrong type, and empty for all three readers with classification,
  path, and offset. Loader shapes:
  `yaml_duplicate_trailing_and_unclosed_documents_are_rejected`. Valid
  exceptions, and a detail-only read of a template that has `detail-usage`:
  `empty_closed_detail_and_quoted_yaml_are_valid`. CLI wiring (control, null
  detail, duplicate key):
  `event_template_authoring_uses_the_shipped_passive_contract`.
- **Smell audit** of `user_events/template/{mod,schema,completion,expressions,usage}.rs`
  and `catalog.rs`: no `#[serde(default)]`, and no `filter_map(.. as_str())`
  over a declaration. The `.ok()` and `unwrap_or_default()` uses are editor
  lookups (an unknown path, an embedded cause with no valid declaration, the
  completion list) or the RFC 3339 check; none supplies a default for a
  declaration field.
- **4.2** Guide: "Read a code's detail fields" in `docs/errors/user-events.md`.
  Indexing: "How a document's references are found" in `docs/lsp/indexing.md`.
  Skills: accessor and cache ownership (`user-events.md`), the grouped HTML
  scan (`SKILL.md`), built-in table reuse and the callback lookup (`dmls.md`).

### Requirement to test

| Requirement | Test |
| --- | --- |
| clean Markdown: no full or facts preparation | `cold_sessions::a_clean_markdown_document_prepares_no_event_template` |
| guarded handler: same, typed completion, no diagnostic | `cold_sessions::a_typed_failure_handler_prepares_no_event_template` |
| repeated opens and edits reuse the declarations | same test, second assertion; table identity in the Phase 3 unit tests |
| a published event still prepares lazily, range and payload kept | `user_event_occurrences::authored_typo_…` |

Boundary: the LSP protocol, in process (L1). Mutation check: an
`embedded_catalog()` call added to `frontmatter_authoring` made all three
fail (158 preparations where 0, 0, and 1 were expected); it was then removed.

### Gates

- **Bracket 1**: `just test-slice` over `registered_error_codes::` (37 passed)
  and `user_event_occurrences::`. `hug blast-radius` reports no changed
  shipped declaration, so the bracket is the changed test files.
- **Bracket 2**: `just test --no-fail-fast` from `darkmatter/`: 20,299 passed,
  10 skipped, none slow. `just lint`, `just check-tier-coverage darkmatter`,
  and `just user-event-catalog --check` pass.
    - An earlier run had 13 failures in three `darkmatter-cli` test modules and
      one slow test (5.4 s). `just publish-skills` was started during it, which
      rebuilds `target/debug/md` without the features tests build it with.
      All of them passed when rerun with nothing else building (the slow
      test took 1.5 s), and again in the clean run.
- **Bracket 3**: skipped. No exported declaration changed and no existing test
  needed a new expected value.
- **Cross-OS**: not needed; only tests and docs changed, with no OS-specific
  code, path handling, or process spawning. Left to the final phase.
- `just publish-skills` published `use-darkmatter` and `use-dmls`; the composed
  passage kept its Rust example, tables, and literal `{{ err.detail.name }}`.

## Phase 5

No shipped code changed. This phase ran the gates, took the release sample,
and reviewed the finished work.

### Gates (5.1)

All on Linux, one at a time, with no subagents.

| Command | Result |
| --- | --- |
| `just build` (`darkmatter/`) | passed |
| `just test --no-fail-fast` (`darkmatter/`) | 20,299 passed, 10 skipped, none slow |
| `just lint` (`darkmatter/`) | passed |
| `just check-tier-coverage darkmatter` (repository root) | no stranded test |
| `just user-event-catalog --check` (`darkmatter/`) | 158 templates and 172 active classifications verified |
| `just test-library host_catalog::` (`claudine/`) | 12 passed |
| `just test-cli errors_command::` (`claudine/`) | 6 passed |
| `just test-cli commands::errors::tests::` (`claudine/`) | 2 passed |
| `just _build` and `just _lint` for `claudine` and `claudine-cli` | passed |

- **Unchanged artifacts.** Compared with `9796654c1`, the commit before this
  fix's Phase 1: no event template, generated inventory, lifecycle
  registration artifact, gallery file, CLI report golden, or index-store
  source changed, and so neither did the index format or version.
- **Work counts** (asserted by tests): opening, editing, and completing a clean
  Markdown document or a valid failure handler prepares 0 templates and 0
  facts schemas; a published warning prepares 1 template; the whole catalog
  prepares each of the 158 details and facts schemas once; a text with a `<`
  is scanned once and one without is never scanned.
- **Test brackets.** 1: none, no declaration changed in this phase. 2: the
  Darkmatter area in full, above. 3: the Claudine tests above, named by the
  plan; nothing else, since this phase changed no seam.
- **Environments.** Linux has evidence. macOS, native Windows, and WSL2 have
  none from this phase, which has no OS-specific, path, or process code; the
  check is left to the final phase.

### Release sample (5.2)

Full report: [`measurements/README.md`](./measurements/README.md). Every local
target is met.

| Measure | Target | Measured |
| --- | --- | --- |
| First diagnostics, tiny workspace | 120 ms | 65.8 ms |
| Resident memory after the first document, tiny workspace | 90 MB | 71 MB |
| Keystroke, tiny workspace | 3.5 ms | 1.6 ms |
| Cold index, this repository | 8 CPU-seconds | 4.60 CPU-seconds |
| Keystroke, large document | 30 ms | 18.7 ms |
| Completion, lifecycle document | 6 ms | 3.3 ms |
| Semantic tokens, lifecycle document | 6 ms | 2.6 ms |

- The tiny document is the plan's fixed substitute; the original was never
  committed.
- The full-catalog lookup on the open path was already gone when this fix
  started, so part of the first-diagnostics and memory gain over the
  specification's "before" figures is not this fix's.
- The host's load average was 7 to 11 with nothing of this session running.
- `dmls/examples/cold_index_sample.rs` existed only while it was built.
- `run.sh` and the stage extraction were run a second time from scratch, to a
  temporary directory, after the recorded sample.

### Review of the finished work (5.3)

- **Reentrancy.** Filling a template's detail cell reads only that template's
  frontmatter and never calls the catalog. Full preparation reads other
  templates only through their detail cells, and the inheritance check runs
  in its own cell and only towards shorter prefixes. No cell can wait on
  itself.
- **Supplied text.** `PreparedTemplate::parse`, `parse_declaration`,
  `DetailDeclaration::parse`, and `PreparedCatalog::parse` build their own
  declaration (`own_detail`); only `parse_embedded` is handed a shared one.
- **Independent `err` subjects and state overrides.** Still covered by
  `classification_guards_intersect_reachable_detail_and_keep_cause_independent`
  and `a_documents_state_errors_override_a_code_in_that_documents_table_only`.
- **Baselines.** The four `reference_hot_paths` fixtures compare whole
  records, with their spans, against the files captured before the parser
  changed.
- **Drift.** Comments and docs agree with the code. One link that Phase 4
  added to `docs/lsp/indexing.md` climbed two levels and was rewritten.

### Ownership changes and departures from the specification

| What | Now |
| --- | --- |
| `embedded_detail` | lends a `&'static DetailDeclaration`, and reports an invalid one as an error |
| `builtin_error_codes` | lends a map built once per built-in host |
| `KnownCodes` | one shared table per built-in host; a document whose sequence states declare `errors` gets its own |
| `DetailDeclaration` | shared with full preparation through an `Arc`, holding the facts schema |
| `with_def_at_path` | lends the definition to a callback |

- **No sharing between templates** (Rule 4): 6 of 158 templates repeat another's
  declaration, under the one-third threshold. The spec's 610 ms → 96 ms
  full-catalog figure depended on it and is not a target.
- **One HTML repair beside the parser**, small record differences, and the
  other choices are in this log's `decisions-for-review`.
- The typed field in the cold editor test is `reason`; the spec's
  `native_line` no longer exists.

## Phase 6

### What changed in the plan of `2026-12-04-dmls-perf-part2`

Every file, symbol, and test that plan cites was checked in the finished
tree. Only `plan.md` there changed; its rule numbers, phases, Definition of
Done, `status`, and `phase` are as they were.

| Place | Change | Why |
| --- | --- | --- |
| Refresh record | dated entry; the "pending" bullet is closed | task 6.2 |
| R3 | names what this fix changed, and that templates share no schemas | it listed the files from a prediction |
| new R7a | the library's and DMLS's counter sets are separate; `host_presentations` is a free function | the names do not collide, and the counter test still lists all 17 fields |
| new R18a | the cold-open tests keep their zero counts and first prove that the presentation job ran | once the job is deferred, shutdown could clear it and the zeros would prove nothing |
| new R28a | error-code tables stay out of the install stamp; cached views may hold the shared one, and a projection must not select the host again | selecting again rebuilds the table of a host whose states declare `errors` |
| R39 | `flush_server` also waits for presentation jobs | its exit test reads the registry count alone |
| Phase 2 "Test messages" | `StartupEvent` loses `Copy` | a new event carries a `String` |
| Phase 3 and 7 tests | name `cold_sessions` and the tests other work added | fixture migration |
| Phase 6 "Sniff inputs" | the test excepts `yarn.lock` | the test contradicted R31 |
| Phase 8 | final validation runs after `publish-skills`; the documentation tasks name this fix's text | publishing breaks CLI tests that run beside it |

`with_def_at_path` needed no change there: its one caller keeps owned facts.

**Needs the author's decision before that plan starts:** nothing. No finding
conflicts with a ruling.

### Cross-OS check

Needed because the plan changed five packages (more than three) and text that
tests compare. All five ran in full, on the first round, with no fixes:

| Package | macOS | Windows | WSL2 |
| --- | --- | --- | --- |
| `darkmatter` | 14,419 passed | 14,351 passed | 14,418 passed |
| `darkmatter-cli` | 3,373 passed | 3,350 passed | 3,371 passed |
| `darkmatter-lsp` | 2,488 passed | 2,483 passed | 2,487 passed |
| `claudine` | 8,221 passed | 8,122 passed | 8,221 passed |
| `claudine-cli` | 9,296 passed | 7,895 passed | 9,297 passed |

The first macOS `claudine-cli` run lost its SSH connection; the row is its
rerun. The Windows and WSL2 rigs are one machine.

### Slow tests

Run together, Windows and WSL2 recorded 2,193 slow tests. **Attempt 1** ran
them one OS at a time (packages with many slow tests in full, the others by
test name): 19 remained, all in `claudine-cli`. **Attempt 2** ran those 19
alone, to separate slow tests from crowded ones. No test was edited: this
phase changes no code or test, and this plan touched none of the code behind
the tests that stayed slow.

Times are in seconds; "package" is the whole package with one
OS running; "alone" is the 19 by themselves.

| Test | OS | Package | Alone |
| --- | --- | --- | --- |
| `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does` | Windows | 5.3 | 5.3 |
| `doctor::a_broken_repository_reference_without_a_claudine_file_is_a_located_error_in_both_formats` | Windows | 5.3 | 5.7 |
| `doctor::a_repaired_home_exits_zero_and_a_second_run_changes_nothing` | Windows | 5.1 | 5.7 |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | 6.2 | 7.2 |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | Windows | 5.1 | 6.6 |
| `dry_run_body_mode::removed_external_group_grammar_does_not_register` | Windows | 5.0 | 6.3 |
| `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | Windows | 5.1 | 6.3 |
| `dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | 5.7 | 6.3 |
| `dry_run_root_probe::kind_task_file::nonzero_completes` | Windows | 5.1 | 5.8 |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::finalize::matching` | Windows | 5.0 | 5.4 |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | WSL2 | 5.2 | 5.4 |
| `dry_run_body_mode::referenced_registering_group_respects_capacity` | WSL2 | 5.2 | 5.6 |

Under 5 s alone, so only slow beside other tests: on Windows,
`dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::{initialize::matching, start::matching}`,
`registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed`,
`commands::errors::tests::inventory_equals_the_uncached_source_catalog`, and
`shell_options::tests::{a_bypass_request_leaves_the_prompt_and_its_answers_unchanged, a_matching_exclusion_refuses_an_otherwise_allowed_command_in_either_state}`;
on WSL2,
`agent_text_is_data::inline_agent_values_are_stored_as_data_and_read_back_exactly`.

### Tests and gates

This phase changes no behavior, so it has no requirement-to-test mapping and
no test brackets.

`affected_scope.py` selected `darkmatter` for these files (`change_class:
package`), so both gates ran on Linux from `darkmatter/`:

- `just test`: 20,299 passed, none failed, none slow.
- `just lint`: passed.
