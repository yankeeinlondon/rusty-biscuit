---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-30T01:04:38-08:00
spec: 2026-12-28-darkmatter-rendering/spec.md
implemented: false
description: A **fix** review of `2026-12-28-darkmatter-rendering/spec.md`
fix: 2026-12-28-darkmatter-rendering/review-2.md
previous: 2026-12-28-darkmatter-rendering/review-1.md
---

# Darkmatter rendering review 2

The fix is **production ready**. All three previous findings are verified fixed,
including the additional instances identified during repair. There are no new
findings, blocked findings, or decisions requiring the author.

Reviewed the specification, excerpt-pipeline design, implementation log, previous
review and repair ledger, original implementation through `d80cf2551`, and the
current working-copy repairs. The previous review contains no human rulings.
Its accepted implementation choices remain accepted.

## Previous Finding Verification

The required instances below are the numbered child rows in review 1's repair
ledger, including its clean controls and instances found during repair. The
supporting tables distinguish executed tests from source-level verification;
the repair's completion flags were not used as verification evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Parser coordinates still appear in human-readable log entries | R1-F1.1–R1-F1.40: parser-message families, CLI consumers, machine-output controls, author-text preservation, and explicitly exempt/non-error consumers | **verified fixed** | Shared presentation transformation and CLI consumers inspected; Darkmatter and Claudine `shown_positions` and position-helper tests rerun; malformed-frontmatter CLI reproduction rerun. Detailed accounting below. | Nothing |
| R1-F2 — HTML reports draw dark-theme code on an unstyled white background | R1-F2.1–R1-F2.14: reports, fragments, normal pages, line numbers, portable/terminal controls, browser contrast, and stylesheet opt-out | **verified fixed** | HTML panel tests and CLI report tests rerun; all three new headless-browser computed-color tests passed; page/fragment stylesheet ownership inspected. Detailed accounting below. | Nothing |
| R1-F3 — New container wrapping and fence spacing lack real-terminal regression checks | R1-F3.1–R1-F3.21: original container cases, existing controls, expanded prefix/header/excerpt cases, and defects found during repair | **verified fixed** | Six Biscuit Terminal and two Darkmatter real-tmux tests passed; 62 shared wrapping tests and Darkmatter disclosure tests passed; target declarations, tier selection, and downstream notice consumers checked. Detailed accounting below. | Nothing |

### R1-F1 instance accounting

Darkmatter's `PreparedTemplate::render_with_sources` retains the original data
message and evaluates the human presentation plan using cleaned parser facts.
Only parser fields and explicitly located presentation fields are transformed;
the tests also prove that authored text resembling a coordinate survives.
Configuration errors have a separate human form, leaving their structured
records intact. Claudine's stopping summary uses the typed cause to preserve
authored values while removing its own locations.

| Required instances | Verification evidence and result |
| --- | --- |
| R1-F1.1 | `shown_positions::frontmatter_yaml` passed. Direct `md compose` and `md render` against a temporary copy of corpus fixture 05 both rejected the input with `frontmatter/malformed` and no written parser coordinates. |
| R1-F1.2 | Claudine live and dry-run malformed-frontmatter CLI tests passed. |
| R1-F1.3–R1-F1.5 | Claudine YAML, JSON, JSON5, JSON Lines, and repeated-key sequence CLI tests passed, checking both the entry and stopping summary. |
| R1-F1.6–R1-F1.10 | Public event-presentation tests passed for YAML, JSON5, JSON Lines, CSV, JSON, and TOML. CSV/TSV share the same delimited-error messages and template; all four delimited message forms passed the shared helper tests. |
| R1-F1.11–R1-F1.13 | Public presentation tests passed for referenced-schema, trigger-envelope, baseline, and stored-hash parser facts. Both YAML and JSON parser wording is covered by the shared helper. |
| R1-F1.14 | Both ordinary schema-validation parse-error branches now call the shared helper in `commands/schema/validate/report.rs`; the helper tests passed. |
| R1-F1.15 | The CLI legacy-schema-block test passed, retaining numeric parser text inside the explicitly exempt `⤫` block. |
| R1-F1.16 | CLI JSON data-error and configuration-error tests passed, retaining raw parser messages and numeric locations. `diagnostic_locations::every_data_output_keeps_the_numeric_position` passed for JSON, YAML, and TOML. |
| R1-F1.17 | Public invalid-UTF-8 event presentation test passed: no human byte offset; original event retains it. |
| R1-F1.18 | Configuration YAML, referenced configuration, JSON, and typed-settings public presentation tests passed. Configuration consumers route through the same parser-fact transformation; the MCP export template route was inspected rather than separately launched. |
| R1-F1.19–R1-F1.23 | Public presentation tests passed for host-manifest syntax, inclusion setters, command setters, agent frontmatter, Markdown-tree errors, glob/ignore errors, and style-highlighting errors. |
| R1-F1.24–R1-F1.25 | `md compose`, reference validation, graph, init, and both shell-refusal configuration routes passed their CLI tests. `ConfigError::without_positions` removes the displayed suffix and syntax coordinates while keeping the original `Display` representation. |
| R1-F1.26 | Claudine sequence CLI tests passed for stopping summaries, including repeated keys and a quoted key containing apparent coordinates. |
| R1-F1.27 | Inspected doctor rendering and its regression test: only the human rows pass through `unnumbered`; JSON serializes the original rows. The helper removes parenthesized coordinates and trailing numeric path suffixes. |
| R1-F1.28 | Claudine live/dry-run default-model CLI tests and JSON preservation control passed. |
| R1-F1.29 | Declined-cleanup CLI test passed with coordinate-free prose. |
| R1-F1.30 | Inspected blast-radius finding rendering: visible source uses only the file; usage-position rendering remains separate. The changed snapshot reflects this distinction. |
| R1-F1.31 | Inspected `claudine/lib/src/render/event_renderer/mod.rs`: the provider warning beginning `Malformed JSON on line ` returns before terminal emission; provider data remains available. |
| R1-F1.32 | Located-warning CLI test passed; the classified presentation replaces the internally located message. |
| R1-F1.33 | Public authored-text tests, quoted-parser-key helper tests, Darkmatter quoted-key CLI test, and Claudine stopping-summary quoted-key test passed. |
| R1-F1.34 | Inspected the separation between error presentation and usage/delta report data. The helper's counted-segment control passed; data ordinals are retained. |
| R1-F1.35 | Inspected the revised `data/malformed` and `directive/malformed` templates and corresponding gallery changes: they no longer direct readers to omitted coordinates. |
| R1-F1.36 | Public body-property presentation test passed: the human property omits the body line while the event retains it. |
| R1-F1.37 | Init configuration CLI test passed; inspected the typed YAML-edit error handling in `output/report.rs`. |
| R1-F1.38 | Inspected the shared helper at both approval-not-saved warning sites and clean's report-message site. The shared helper and declined-cleanup test passed. |
| R1-F1.39 | Claudine `an_excluded_block_is_named_without_its_line` test passed for the inline-prompt stopping summary. |
| R1-F1.40 | The shell-approval question is interactive prompt text rather than error output. Its previously accepted exclusion remains applicable. |

### R1-F2 instance accounting

The HTML code renderer now supplies background and default foreground together.
Fragments carry those colors inline. Full pages supply one `.code-block`
stylesheet rule, allowing the author's stylesheet to override it. Excerpt marks
retain their separate background. The browser tests check computed colors,
rather than inferring readability from the presence of HTML tags.

| Required instances | Verification evidence and result |
| --- | --- |
| R1-F2.1–R1-F2.3 | `diagnostic_locations::html_code_outside_a_rendered_document_carries_its_panel` passed for reference reports, graph reports with and without validation, and schema validation. The reference-report headless-browser test also passed. |
| R1-F2.4–R1-F2.5 | `html_code_panels::every_fragment_and_report_carries_its_panel_colors` passed for generic findings, `DiagnosticEntry`, and `LogEntry`. The standalone entry-fragment browser test passed on a white page. |
| R1-F2.6–R1-F2.7 | Terminal excerpt tests and portable-output CLI tests passed. The repair adds colors to the HTML path; Markdown still emits raw fenced source. |
| R1-F2.8 | The fragment/report test passed for `CodeBlock`, numbered `CodeBlock`, and `YamlBlock`; the CLI HTML test covers code output and schema detection. |
| R1-F2.9 | `a_page_colors_its_panels_from_one_place` passed for undecorated bodies, decorated bodies/documents, and a feature-bearing body that requires a wrapper. |
| R1-F2.10 | Headless-browser line-number contrast test passed against the normal page panel. |
| R1-F2.11 | Inspected `CollectionFailure`'s existing shared excerpt hook and its added public-fragment regression test; it uses the same inline-panel renderer verified above. |
| R1-F2.12 | Full-page ownership control passed for document rendering and `Markdown::as_html`; inspected the CLI render/clean routes into that page rendering. |
| R1-F2.13 | All three headless-browser tests passed. They require an opaque panel, context/line-number contrast of at least 4.5:1, and marked-span contrast of at least 3.5:1 with a distinct mark background. |
| R1-F2.14 | Inspected `include_styles` handling and its revised documentation: disabling styles explicitly makes the caller responsible for panel colors. This is an accepted opt-out. |

### R1-F3 instance accounting

The new tests use detached tmux panes and capture completed output between
markers. They compare decoded text and style/link cell runs, so terminal hard
wrapping or styling leaked into indentation changes the captured result. No
window or browser gains focus, and no keyboard-encoder behavior is involved.

| Required instances | Verification evidence and result |
| --- | --- |
| R1-F3.1–R1-F3.2 | Biscuit Terminal `level2_wrapped_spans_stay_inside_their_list_indent` and Darkmatter `level2_page_margins_and_the_rows_beside_panels_stay_unpainted` passed: multi-word pills/links wrap inside page/list widths, including trailing paragraphs after fences. |
| R1-F3.3 | `level2_wrapped_rows_hang_under_every_kind_of_prefix` passed, including aligned bodies. |
| R1-F3.4–R1-F3.5 | `level2_quote_rails_and_disclosure_bars_stay_beside_wrapped_rows` passed for quote rails and disclosure summary/body wrapping. |
| R1-F3.6 | `level2_cells_and_columns_stay_aligned_beside_wrapped_rows` passed for tables, TwoColumn, links, and bounded oversized tokens. |
| R1-F3.7 | `level2_code_in_a_list_has_one_blank_row_on_each_inner_side` and the Darkmatter panel test passed: internal/external spacing and container boundaries match their expected rows. |
| R1-F3.8–R1-F3.10 | Inspected the existing terminal code-panel/default-mode/default-margin/diagnostic tests and strengthened adjacent-panel gap assertion. New Darkmatter captures additionally passed for top-level adjacent panels, margins, and diagnostic excerpts. |
| R1-F3.11 | Prefix test passed for headings, ordered, nested, and task lists. |
| R1-F3.12 | `level2_an_overlong_word_in_prose_is_broken_only_by_the_terminal` passed; inspected the older column test's removal of synthetic-hyphen tolerance and tmux twin. |
| R1-F3.13 | Quote test passed with a fence and table inside the quote. |
| R1-F3.14–R1-F3.16 | Darkmatter `level2_entry_headers_and_excerpts_wrap_beside_their_chrome` passed: wrapped bold title, italic code, plain timestamp, spacer rail, one-row entry separation, and aligned highlighted excerpt continuations. |
| R1-F3.17 | Prefix test passed for standalone inline blocks and non-hanging lists. Inspected the node-kind code-spacing rule shared by diagram code and the tested fence case. |
| R1-F3.18 | Disclosure body/directive paragraph regression test passed, checking plain and HTML output; nested-disclosure target tests also passed. |
| R1-F3.19 | Loose task-item regression test passed across terminal, Markdown, and HTML. Inspected the fold's enclosing-item lookup and both renderable browser writers' matching checkbox placement. |
| R1-F3.20 | Shared table-notice wrapping test and real-terminal cells/columns test passed. Both component and render-tree table paths use `TableWidthError::notice`. |
| R1-F3.21 | Claudine's wrapped-notice recognition test passed. Inspected both production consumers and the changed downstream assertions: they no longer depend on a phrase remaining on one row. |

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No recurring finding. The previous defects and their repair-discovered siblings
are closed; no unchanged, regressed, or newly discovered sibling remains open.

## Spec coverage and verification levels

| User-facing requirement | Strongest relevant verification | Assessment |
| --- | --- | --- |
| Default `same` code mode, explicit alternatives, matching browser panel | Existing terminal/browser mode tests inspected; CLI default/override tests rerun at Level 1; new computed-color browser tests rerun | Appropriate terminal/browser coverage present |
| Styled CLI margins, override precedence, zero-margin plain/HTML/library defaults | Level 1 page-default tests and new Level 2 painted-cell capture rerun | Met |
| Fence padding, external spacing, adjacent/container boundary hygiene | Shared Level 1 tests and new Level 2 list/page captures rerun | Met |
| Word wrapping and indentation in all listed containers; no style/link bleed | Shared Level 1 wrapping tests and six new Level 2 container captures rerun | Met |
| TTY automatic width versus unlimited piped output | Level 1 CLI page-default tests rerun; Level 2 panes exercise actual terminal widths | Met |
| Root help visibility/footer, retained render flags/shorthand | Level 1 help and generated-doc parity tests rerun; existing no-input terminal test inspected | Met |
| README composition and literal examples | Direct shipped CLI composition with `--deny all`, followed by stdin rendering, rerun | Met: both exit 0 with empty stderr; three literal examples retained |
| Header typography, timestamps, spacer rail, report separation | Level 1 output tests and new Level 2 header/cell capture rerun | Met |
| File-only human locations and links, heading anchors preserved | Level 1 human/portable/structured CLI tests rerun; template/CLI consumer sweep above | Met |
| JSON/YAML/TOML, lifecycle, and editor positions retained | Structured CLI tests rerun; raw-facts preservation and existing lifecycle/editor position tests inspected | Met |
| Excerpt syntax, exact span marks, word wrapping, tabs/Unicode/controls, plain carets, HTML/Markdown projections | Level 1 excerpt tests, Level 2 diagnostic capture, and headless-browser computed-color tests rerun | Met |
| Shared ownership and compatible public entry APIs | StatusBlock scoping, shared code hook, library/CLI consumers inspected; dependent Claudine tests compiled and passed | Met; no new syntect or Darkmatter dependency in Biscuit Terminal |

This is static rendering work; Level 3 OS keyboard injection is not needed.
The configuration input-robustness matrix does not apply: the change presents
parser errors but does not change file/configuration admission rules. Malformed
fixtures exercise presentation and are not new loader requirements.

### Checks executed on Linux

- Darkmatter position, HTML-panel, and diagnostic-location slice: **89 passed**.
- Darkmatter page-default, help, documentation-example, disclosure, and excerpt slice: **67 passed**.
- Claudine position, document-check, and context-render slice: **48 passed**.
- Biscuit Terminal container/wrapping slice: **62 passed**.
- `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 level2_container_rows` in Darkmatter: **2 real-tmux tests passed**; other packages selected zero tests.
- `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 level2_prose_wrap_containers` in Biscuit Terminal: **6 real-tmux tests passed**; library selected zero tests.
- `BISCUIT_BROWSER_REQUIRED=1 just test-browser code_panels` in Darkmatter, using a temporary official Chrome for Testing headless shell: **3 browser tests passed**.
- `just check-tier-coverage darkmatter` and `just check-tier-coverage biscuit-terminal`: **no stranded tests**. New modules are declared in their consolidated targets and their required features are enabled by live recipes.
- Direct malformed-frontmatter and README CLI reproductions described above.

All **266 Level 1 tests rerun here were below five seconds**. No source code or
tests were changed by this review. Full-suite, lint, publication, and cross-OS
results recorded by the repair were read as prior evidence, not claimed as new
runs. Cross-OS proof remains with the normal CI process.

### Reported slow tests

These are carried from the earlier records, not new findings or new measurements.
The final repair reports 76 slow Darkmatter tests (72 in DMLS, slowest 12.7 s)
and about 3,010 slow Claudine tests (2,866 in its CLI L1 binary). Earlier full
runs reported 12 Tree Hugger tests, slowest 6.6 s, and two Worktree tests,
slowest 5.4 s. The records do not enumerate every name or every before/after
figure; those missing measurements are not invented here.

| Reported Linux test | Package-run time | Alone before / after | Recorded attempts |
| --- | --- | --- | --- |
| DMLS `claudine_task_guards::task_guards_root_folded` | 10 s | 7.25 / 7.06 s | Optimize Darkmatter: 7.27 s; also optimize YAML/serde/map dependencies: 7.06 s; reverted |
| DMLS `claudine_schema_discovery::an_authored_redeclaration_wins_over_the_trigger_per_property` | 9.2 s | 7.23 / 7.03 s | Same attempts: 7.29 / 7.03 s; reverted |
| DMLS `registered_error_codes::container_events::reads::task_file` | 11 s | 8.63 / 8.33 s | Same attempts: 8.59 / 8.33 s; reverted |
| Darkmatter `user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` | 5.9 s | 4.7 s / not recorded | Same schema preparation cause investigated |
| Darkmatter `user_event_catalog::every_template_refuses_an_unread_detail_declaration` | 5.5 s | 4.1 s / not recorded | Same cause |
| CLI `claudine_schema_bundle::sequence_documents_validate_through_the_cli` | 5.0 s | 3.1 s / not recorded | Same cause |
| CLI `claudine_schema_bundle::md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` | 7.1 s | 5.1 s / not recorded | Same cause; earlier experiments not measured on this individual test |
| Claudine `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Latest repair: 25.5 s | Latest repair: 16.9 s / not recorded | Repair's optimization experiment on nine representative tests: 20.7 → 19.6 s, reverted; skipping default-free union work ruled out by source inspection |
| Claudine `dry_run_authored_trails::human_dry_run_and_live_report_locate_the_selected_occurrence` | 8.5 s | 6.3 s / not recorded | Shared startup investigation; no individual after figure |
| Claudine `sequence_live_empty_prompt::live_task_reports_the_body_cause::case_1_prompt` | 7.0 s | 4.7 s / not recorded | Same investigation |

The repair identifies repeated schema-default compilation as a production cost
as well as a testing cost. That existing cost has recorded investigation and
does not reopen this rendering review. The reported multi-second terminal
tests belong to Level 2, not slow Level 1 tests.

## Implementation record correction

Corrected the implementation log's present-tense claim that classified entries
retain parser coordinates. A dated 2026-12-30 note records the actual repaired
behavior and the direct CLI/test verification. The Phase 5 history remains
clear. This is a record correction, not a finding or human review item.

The previous review now links to this review through `next`; its `implemented`
and `implemented-by` claims are unchanged. The specification was not edited.
