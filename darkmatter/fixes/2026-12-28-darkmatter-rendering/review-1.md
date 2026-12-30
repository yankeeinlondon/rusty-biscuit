---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      result: fixed
      priority: high
      description: Parser coordinates still appear in human-readable log entries
    - id: R1-F2
      result: fixed
      priority: high
      description: HTML reports draw dark-theme code on an unstyled white background
    - id: R1-F3
      result: fixed
      priority: high
      description: New container wrapping and fence spacing lack real-terminal regression checks
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-29T17:46:53-08:00
spec: 2026-12-28-darkmatter-rendering/spec.md
implemented: true
description: A **fix** review of `2026-12-28-darkmatter-rendering/spec.md`
fix: 2026-12-28-darkmatter-rendering/review-1.md
next: 2026-12-28-darkmatter-rendering/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-29T17:57:16-08:00"
---

# Darkmatter rendering review 1

The fix is **not production ready**. Three findings remain: parser coordinates leak into
human-readable errors, HTML error reports omit the background their syntax colors require,
and the new container wrapping and fence spacing lack the required real-terminal checks.
All three have repairs within the spec. No author ruling or later human review is needed.

Reviewed the specification, its excerpt-pipeline spike, the implementation plan and log,
and the changes beginning with `986841ac0` through `d80cf2551`. Two agents independently
read the implementation decisions and the spec's pre-authorizations before the comparison.
This is the first review; there are no previous findings to close or carry forward.

## Findings

### R1-F1 — Parser coordinates still appear in human-readable log entries

**Authority: spec, section 8:** “Never print line or column numbers in human-readable
error output across `md` and `claudine`.” Its acceptance criterion expressly includes
`md compose`, `md render`, and Claudine. The exception for unchanged legacy `⤫` blocks
does not cover the new rectangle-marked log entries.

**Defect class:** human presentation forwards parser-generated location text without
removing its numeric coordinates, even though the file/excerpt presentation removes them.

Copy the existing fixture
`darkmatter/lib/tests/fixtures/error_renderer_corpus/05-frontmatter-yaml-syntax/doc.md`
to a temporary directory as `bad.md`, then run the built CLI with
`DARKMATTER_NO_BASELINE_SCHEMA=1 NO_COLOR=1`:

```sh
md compose bad.md
md render bad.md
claudine compose bad.md
claudine compose bad.md --dry-run
```

All four print the YAML parser's `at line 3 column 1` and `at line 2 column 8`
inside the `frontmatter/malformed` entry. Those coordinates count within the extracted
YAML, whereas the displayed source includes the Markdown fences. They reintroduce the
ambiguity the spec removes. `md schema validate bad.md` strips them from its ordinary
parse-error row, so the behavior also differs by command.

The shared route is Darkmatter's [LogEntry](darkmatter/lib/src/user_events/presentation.rs),
which projects prepared template prose. The raw parser fields are inserted by
`frontmatter/malformed`, `data/malformed`, `schema/malformed`, and the stored-hash branch
of `parameters/invalid-value`. The local
[without_positions](darkmatter/cli/src/commands/schema/validate/report.rs) helper covers
only two validation-row cases and only one family of parser wording.

The sweep used the same incomplete-array input in each relevant source format and followed
the result into the actual command reports. For data files, `load.md` contains
`items: "{{ load_data('./bad.EXT') }}"` in its frontmatter. CSV/TSV controls use
two header fields followed by a three-field record. The table includes clean and exempt sites.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | `md compose` and `md render`, Markdown frontmatter | Existing malformed YAML fixture | Both print numeric parser coordinates | File and excerpt, parser explanation without coordinates |
| R1-F1.2 | Claudine live and dry-run composition | Same fixture | Both print the same coordinates | Same coordinate-free explanation |
| R1-F1.3 | Claudine sequence loader, YAML | `items: [1, 2` | `source_yaml_syntax` prose prints both YAML positions | No written line/column numbers |
| R1-F1.4 | Claudine sequence loader, JSON and JSON5 | Unclosed `items` array | `json5_syntax` prose prints `line 1 column 16` / `line 1 column 14` | No written line/column numbers |
| R1-F1.5 | Claudine sequence loader, JSON Lines | Same malformed JSON record | `json_line_syntax` prose prints `at line 1 column 16` | No written line/column numbers |
| R1-F1.6 | `load_data`, YAML | Unclosed array | `data/malformed` prints both YAML positions | No written line/column numbers |
| R1-F1.7 | `load_data`, JSON5 | Unclosed array | Prints `line 1 column 14 (char 13)` | No written line/column numbers |
| R1-F1.8 | `load_data`, JSON Lines | Malformed first record | Prints `line 1: expected …` | No written line number |
| R1-F1.9 | `load_data`, CSV and TSV | Record wider than header | Both print `line 2 (byte 4)` | Explain record-width mismatch without a written line number |
| R1-F1.10 | `load_data`, JSON and TOML | Unclosed array | Clean for these inputs: no written line/column numbers | Keep this behavior |
| R1-F1.11 | `md compose`, referenced YAML and JSON schema documents | `$schema: ./schema.EXT` with malformed array | `schema/malformed` prints YAML positions or `at line 1 column 33` | Coordinate-free parser explanation |
| R1-F1.12 | `schema/malformed` trigger-envelope and baseline branches | Public occurrence presentation with the same parser-location wording | Both retain `expected value at line 2 column 3` | No written line/column numbers |
| R1-F1.13 | `parameters/invalid-value`, detailed stored-hash parse branch | Public occurrence presentation with the same parser-location wording | Retains `expected value at line 2 column 3` | No written line/column numbers |
| R1-F1.14 | `md schema validate`, Markdown parse-error and YAML-load rows | Same malformed YAML inputs | Clean: positions removed by `without_positions` | Keep this behavior |
| R1-F1.15 | `md schema validate`, referenced-schema legacy error block | Same malformed referenced schemas | Coordinates remain in a legacy `⤫` block | Exempt under the spec's legacy-compatibility guarantee |
| R1-F1.16 | Structured composition output | Malformed YAML data, `--output json` | Location still includes numeric line and column | Preserve structured positions during repair |

For the three less common template branches in R1-F1.12–13, a temporary Rust program
linked against the built Darkmatter library constructed `EventFacts` with the respective
reason and parser-message field, then called `EventOccurrence::new` and `LogEntry::plain`.
All three reproduced the coordinate leak through the public presentation API. No probe
source or build configuration was added to the repository.

**Repair:** remove parser-generated coordinates at the shared human presentation boundary,
covering the parser-message variants above. Preserve captured facts, machine locations,
lifecycle locations, editor ranges, and literal author text. Do not apply a blanket text
replacement to source excerpts. Add focused public-output regression cases for these
families and update the affected human-output snapshots and examples. No new parser or
general escaping layer is needed. The implementation's choice to retain these numbers
does not require a human decision: the spec already chooses the outcome.

### R1-F2 — HTML reports draw dark-theme code on an unstyled white background

**Authority: defect:** the changed HTML rendering gives a wrong visible result for an
ordinary broken Markdown link. The excerpt's unmarked context uses a dark theme's pale
foreground, but the generated standalone report supplies neither a panel background nor
a page background. A browser therefore displays that text against its default white page.
This also prevents the real syntax-highlighted excerpt required by spec section 9 from
serving as a readable localization cue.

**Defect class:** highlighted content is emitted without the matching surface color;
the renderer preserves foreground colors but drops the background they were selected for.

Create this document in a temporary directory:

```markdown
# Notes

See [guide](./missing.md) before running this tool.

The document ends here.
```

Run `md validate refs doc.md --output html` and
`md graph doc.md --validate --output html`. Both produce ordinary `<body>` elements,
no `.code-block` background rule, and excerpt context such as:

```html
<span style="color: #e3eaf2;"> before running this tool.</span>
```

The marked link has its own rose background and stays visible; the surrounding source is
nearly white on white. The graph command also makes its ordinary graph-code text
`#e3eaf2` without a matching background, so fixing only `<mark>` styling misses a sibling.

Darkmatter's [render_html_excerpt](darkmatter/lib/src/markdown/output/code_excerpt.rs)
constructs a bare excerpt wrapper and styles backgrounds only inside the offending span.
The report-level [highlighted_page](darkmatter/lib/src/findings/presentation/mod.rs)
installs the highlighting hook but omits the code-panel stylesheet that normal
`DarkmatterPage` HTML carries. The same issue reaches standalone entry fragments.

| Instance | Site | Shape tested / shared contract checked | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Reference report HTML, `md validate refs` | Broken-link document above | Pale context, no panel background | Syntax colors on their selected panel surface |
| R1-F2.2 | Graph validation HTML | Same document | Both graph text and excerpt context lack their background | Readable graph code and excerpt |
| R1-F2.3 | Schema validation HTML | `title: hello` against a number schema | Same bare wrapper; this particular line is fully marked and its mark background is readable | Wrapper must also support partially marked/context rows |
| R1-F2.4 | Generic finding-report HTML | `FindingPresentation::render_html` delegates to the identical `highlighted_page` with no intervening stylesheet | Same missing surface by the shared rendering contract | Matching panel surface |
| R1-F2.5 | `DiagnosticEntry` and `LogEntry` HTML fragments | Both install `entry_code_renderer`; excerpt fragments return the same unstyled wrapper, and `StatusBlock` adds no code-panel background | Same missing surface by the shared rendering contract | A fragment must carry the surface its syntax colors require |
| R1-F2.6 | Styled terminal excerpts | Public code-hook tests at 54, 80, 140, and unlimited width | Clean: panel background is explicitly painted | Keep terminal behavior |
| R1-F2.7 | Markdown excerpts | Public portable-view tests | Clean: raw fenced code without syntax-color spans | Keep Markdown behavior |

**Repair:** give highlighted HTML code the background of its resolved theme, including
standalone excerpt fragments and ordinary highlighted graph blocks in reports. An inline
surface style or the existing panel-style mechanism is enough; no new theme system is
needed. Add a headless-browser check of computed foreground/background colors on an
unmarked context row, plus a control for the highlighted span. Existing tests check tags
and markup, and the existing browser theme tests cover normal document pages; neither
checks this report/fragment surface.

### R1-F3 — New container wrapping and fence spacing lack real-terminal regression checks

**Authority: spec, sections 3 and 4:** list-contained fences must have exactly one blank
line before following content, and all prose containers must wrap at words while keeping
indentation and closing style/link state before margins and container borders. Under this
review's test-rigor rules, rendered widths, styling, and terminal wrapping require Level 2
evidence. Level 1 generated-output assertions alone do not meet that requirement.

**Defect class:** regression verification ends before the terminal renders the new
container behavior, so it cannot distinguish software wrapping from terminal hard wrapping
or prove the appearance of margins and borders after escape decoding.

The new [prose_wrap_containers](biscuit-terminal/lib/tests/l1/prose_wrap_containers.rs)
tests call the public render-tree API with manufactured terminal capabilities. They are
useful Level 1 checks and passed in this review. They do not open a terminal. The full
available Darkmatter and Biscuit Terminal Level 2 sources were checked for sibling coverage;
the existing list tests exercise simple first paragraphs, short alignment labels, and
width caps, rather than the new trailing-paragraph and multi-word styled-span cases.

The sweep follows the same public render-tree fixtures across containers: a multi-word
inline code span and a multi-word hyperlink forced across a row, plus adjacent fences and
following prose. These are already represented in the new Level 1 cases; no synthetic
input matrix is necessary.

| Instance | Site / requirement | Strongest relevant verification observed | Required result |
| --- | --- | --- | --- |
| R1-F3.1 | Top-level multi-word code/link wrapping beside page margins | Level 1 self-contained-row assertions; Level 2 margin test uses plain `Alpha`/`Omega` | Level 2 capture showing wrapped text and unpainted margins |
| R1-F3.2 | Trailing list paragraphs, including after a fence | Level 1 `a_trailing_list_paragraph_wraps_inside_the_indent` | Level 2 continuation rows preserve indent and word boundaries |
| R1-F3.3 | Aligned list body wrapping | Level 1 aligned multi-word case; Level 2 alignment cases use short labels | Level 2 aligned body wraps within its field |
| R1-F3.4 | Block-quote rails beside wrapped code/link spans | Level 1 quote cases | Level 2 text, rail positions, and span state |
| R1-F3.5 | Disclosure summary wrapping and body wrapped once | Level 1 disclosure case | Level 2 summary/body geometry and style boundaries |
| R1-F3.6 | Fixed-width table and TwoColumn cells | Level 1 bounded-token and style-closure cases; Level 2 table test checks visible cell text | Level 2 bounded rows and aligned columns after wrapping |
| R1-F3.7 | List-contained adjacent fences and following prose | Level 1 spacing cases and saved ANSI samples | Level 2 exactly one external blank row, symmetric internal padding, no boundary accumulation |
| R1-F3.8 | Top-level panel continuity / adjacent code blocks | Existing `level2_page_no_double_blank_rows_between_code_blocks` and code-panel captures | Existing Level 2 coverage is a clean control; retain it |
| R1-F3.9 | Default terminal margins and default/explicit code mode | Dedicated Level 2 tests; margin test rerun successfully here | Existing Level 2 coverage is a clean control; retain it |
| R1-F3.10 | Diagnostic entry style, narrow reference reports, and source highlights | Existing Level 2 error/reference-report tests | These cover diagnostics, not the ordinary-container cases above |

**Repair:** add a small number of focused real-terminal fixtures to the existing live
Level 2 target, combining related containers where that keeps captures simple. Reuse the
existing completion-marker and output-region helpers so commands finish before capture;
the old concern about transient scrolling is avoidable. Assert decoded row text, indentation,
blank-row counts, and relevant cell styling; use the existing WezTerm link capture where
OSC 8 state matters. Keep the Level 1 cases. No Level 3 keyboard tests are needed because
this fix handles static output, not keyboard input. All terminal/browser verification must
remain windowless or headless and must not take focus.

## Verification and limits

| Spec requirement | Verification inspected / run | Assessment |
| --- | --- | --- |
| Code mode defaults to `same`; explicit modes still work | Library defaults, CLI page-default cases, existing Level 2 mode captures, browser theme tests | Implementation and relevant tiers present |
| Styled CLI margins only; explicit overrides win | Page-default Level 1 tests and real-terminal default-margin test | Passed in this review |
| Fenced-panel padding and spacing | Level 1 container/invariant cases; existing top-level Level 2 panels | List-contained Level 2 gap: R1-F3 |
| Prose wrapping, exact inner widths, styles closed before chrome | 61 targeted Level 1 shared-wrapping tests; existing simple Level 2 width tests | New container cases need Level 2: R1-F3 |
| TTY versus piped automatic width | CLI page-default tests | Passed |
| Root help visibility and shorthand | Targeted help tests, render-option tests inspected, existing bare-TTY help test | Passed / coverage present |
| README raw examples and composition | Built CLI composition and subsequent stdin rendering | Both exit 0, empty stderr; all three literal examples survive |
| Header typography, spacer rows, report spacing | Entry tests, shared status-block changes, Level 2 reference/error tests inspected | Coverage present; no additional defect established |
| File-only human locations; numeric machine/editor locations retained | CLI location tests and direct malformed-source runs; existing lifecycle/editor position tests inspected | Human prose gap: R1-F1 |
| Highlighted excerpts and target projections | Targeted code-hook tests, CLI portable-output runs, existing terminal excerpt captures | HTML surface defect: R1-F2 |

Executed on Linux:

- `just test-slice 'test(/^diagnostic_locations::/) | test(/^render_page_defaults::/) | test(/^help::/) | test(/^markdown::output::code_excerpt::tests::/)'` in Darkmatter: **45 passed**, none at or above 5 seconds.
- `just test-slice 'test(/^prose_wrap_containers::/) | test(/^utils::block_constraint::tests::/)'` in Biscuit Terminal: **61 passed**, none at or above 5 seconds.
- `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 level2_default_page_margins_follow_the_real_terminal`: **1 real tmux test passed**, 9.659 seconds; other packages selected zero tests.
- `just check-tier-coverage darkmatter`: **no stranded tests**. New Level 1 modules are declared by their consolidated targets; the Level 2 recipe is live.
- Direct built-CLI reproductions listed in the findings; README composition with `--deny all` and rendering its output through stdin both succeeded with no stderr.

The full suites, lint, cross-OS runs, and browser run recorded by the implementer were
inspected as prior evidence; they were not repeated here. This review does not claim a new
headless-browser run. Cross-OS evidence is left to the normal CI process and does not
affect readiness. The configuration input-robustness matrix does not apply: this fix changes
renderers and presentation, not a configuration loader or file-format validator. Malformed
data above is used to test error presentation, not to prescribe new parsing rules.

### Reported slow tests

These are carried from the implementation log, not new findings. The recorded slow tests
already remain explicitly reported, and the schema-bundle group has two recorded attempts.
This review's 106 Level 1 tests were all below five seconds. The 9.659-second tmux result is
Level 2, not a slow Level 1 test.

| Reported Linux test/group | Package-run time | Alone before / after | Recorded attempts / disposition |
| --- | --- | --- | --- |
| DMLS `claudine_task_guards::task_guards_root_folded` | 10 s | 7.25 / 7.06 s | Optimize Darkmatter to level 1: 7.27 s; additionally optimize YAML/serde/map dependencies to level 3: 7.06 s; experiments reverted |
| DMLS `claudine_schema_discovery::an_authored_redeclaration_wins_over_the_trigger_per_property` | 9.2 s | 7.23 / 7.03 s | Same two attempts: 7.29 / 7.03 s; reverted |
| DMLS `registered_error_codes::container_events::reads::task_file` | 11 s | 8.63 / 8.33 s | Same two attempts: 8.59 / 8.33 s; reverted |
| Darkmatter `user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` | 5.9 s | 4.7 s; later figure not recorded | Same schema-bundle cause; no separate retained optimization |
| Darkmatter `user_event_catalog::every_template_refuses_an_unread_detail_declaration` | 5.5 s | 4.1 s; later figure not recorded | Same cause |
| CLI `claudine_schema_bundle::sequence_documents_validate_through_the_cli` | 5.0 s | 3.1 s; later figure not recorded | Same cause |
| CLI `claudine_schema_bundle::md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` | 7.1 s | 5.1 s; later figure not recorded | Same cause; log explicitly says experiments were not measured on this test |
| Claudine `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | 26.6 s | 17.6 s; after not recorded | Startup cost investigated; no shortening attempt recorded for individual tests |
| Claudine `dry_run_authored_trails::human_dry_run_and_live_report_locate_the_selected_occurrence` | 8.5 s | 6.3 s; after not recorded | Same startup investigation |
| Claudine `sequence_live_empty_prompt::live_task_reports_the_body_cause::case_1_prompt` | 7.0 s | 4.7 s; after not recorded | Same startup investigation |
| Final full-run totals | Claudine 3,656, slowest 24.4 s; Darkmatter 81, slowest 12.7 s; Tree Hugger 12, slowest 6.6 s; Worktree 2, slowest 5.4 s | Log does not enumerate all names or per-test before/after figures | Counts retained as reported; no invented measurements or repeated attempt requirement |

## Implementation decisions (informational)

None of these needs an author interruption. Keep the routine choices below. The choice
to retain parser coordinates is repaired under R1-F1 rather than submitted for a ruling;
the spec already determines its outcome. HTML surface completion is R1-F2, and terminal
verification completion is R1-F3.

| Implementation decision | Review disposition |
| --- | --- |
| Keep Clap's compact root help after hiding `--style` | Keep; cheap presentation choice, with generated-help parity coverage |
| Put excerpt rendering in `markdown/output/code_excerpt.rs` rather than `code_block.rs` | Keep; private organization |
| Use all available wrap columns, updating downstream snapshots | Keep; matches measured available widths |
| Break at an existing hyphen only after a letter/digit | Keep; preserves flags and signed offsets without synthetic hyphens |
| Keep timestamp and UTC offset together | Keep; private header layout |
| Wrap headings and standalone inline blocks when prose wrapping is enabled | Keep; consistent with the enclosing width |
| Preserve the older custom-border / Prose-header StatusBlock path | Keep; no current log-entry caller uses that path, and legacy isolation is required |
| Draw unlimited-width excerpts as 120-column panels | Keep; within the specified cap |
| Use inline HTML highlight styles and omit the terminal gutter there | Keep; finish the missing matching surface under R1-F2 |
| Show file alone when a record lacks captured excerpt text | Keep; do not invent an excerpt or numeric human position |
| Highlight one character for a proven point caret inside an older marked range | Keep; point evidence is narrower than range evidence |
| Convert only HTTP, HTTPS, and mailto links in older message strings | Keep; relative message links have no reliable base |
| Claudine delivery adds a leading blank row and no trailing row | Keep shared entry delivery; the log notes a banner can already end with a blank row; no new within-report spacing defect was established here |
| Wrap headers only at spaces and indent continuations two cells | Keep; codes remain copyable |
| Link related, data, and inclusion files | Keep; file-only links follow the golden rule |
| Preserve portable grouped-report rows and add excerpt blocks | Keep; avoids an unnecessary portable-layout replacement |
| Let HTML StatusBlock bodies inherit wrapping | Keep; removes inherited no-wrap behavior |
| Re-read imported schema files while collecting validation excerpts | Keep within this change; rendering still performs no read, and no new authorization is introduced |
| Retain numeric coordinates in shared-template parser messages | Do not keep for classified human entries; repair under R1-F1. Preserve legacy `⤫` behavior and structured coordinates |
| Give reference/combined reports the same leading blank row | Keep; consistent delivery spacing |
| Build portable schema-validation output as nested lists | Keep; private formatted-output choice, with links and blocks |
| Admit `via: file` in the six affected parameter templates | Keep; fixes a real existing style-file diagnostic defect |
| Update more Darkmatter and Claudine documentation than the plan listed | Keep; affected documentation updates were pre-authorized |
| Narrow WSL2 Claudine CLI verification to the 38 changed files | No author review needed; cross-OS proof is outside this readiness decision |
| Adjust Worktree notes wrapping after the full-width wrap change | Keep; fixes a directly exposed downstream layout issue |
| Fix a tmux assertion that could match its command echo | Keep; protects the claimed rendered-output evidence |
| Give the cancellation test a 30-second safety limit and a longer-lived fake provider | Keep; the asserted result remains actual cancellation rather than fixture timeout |
| Fix the multibyte excerpt-end panic | Keep; directly reached through the new public excerpt path |
| Place missing prompt-input excerpts at the declaration | Keep; avoids falsely marking the mapping's first line |
| Fix Windows file URLs and host-dependent test expectations | Keep; correct cross-platform output and tests |
| Set `style.mx=0` in old column-measurement tests and test default margins separately | Keep; separates their existing measurement from the newly specified default |
| Update the renderable wrap-policy comment without behavior changes | Keep; documentation follows the shared wrapping behavior |
| Use focused repaired-test reruns before later full final suites | Informational; final full-suite evidence is recorded |
| Avoid unrelated dependent runs where changed rendered output is not inspected | Informational; no new coverage promise is needed |
| Try two optimization profiles and retain neither | Keep the recorded outcome; do not repeat unsuccessful experiments in this review |
| Use a temporary headless Chrome binary and a windowless WezTerm mux | Keep; appropriate verification without installation or focus changes |

The implementation deferred broader source capture for file-only errors, retaining imported
schema source inside the schema library instead of re-reading it, a full WSL2 Claudine CLI
run, and additional startup-performance work. The first two are internal follow-ups with
safe current behavior; the WSL2 scope is verification rather than functionality; the startup
cost predates this fix and is already reported. None requires a new author decision or a new
spec dependency. Early browser/WezTerm verification deferrals were subsequently completed
in the implementation log. Cross-package edits, intentional snapshot changes, and affected
documentation/caller-skill updates were expressly pre-authorized.

## Implementation record correction

Corrected the Phase 5 claim that there were no departures from the spec's rendering rules.
A dated note in `implementation-log.md` records the direct malformed-YAML command runs
and distinguishes classified log entries from the legacy-block exception. This factual
record correction is not an additional finding or human-review item. The spec was not edited.

## Repair

> **started at:** 2026-12-29T17:57:16-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Parser coordinates in human-readable log entries. **Class:** human error output forwards parser text, or wording of our own, that holds source line, column, or byte coordinates. Sweep: a scan of the `{{ }}` spans in all 177 `darkmatter/user-events/**/event.md` templates, plus `format!` and `Display` greps over Darkmatter, Claudine, Simplified Schema, and Biscuit File | fixed | One shared `darkmatter::findings::without_positions`, applied to parser facts only. A log entry's prose is evaluated from cleaned `parser_message` and `parser_error` facts, while the record's `message` keeps the parser's words, so data output and `err.*` are unchanged. **Alternative rejected:** stripping in `LogEntry`, where a parser's words can no longer be told from the author's |
| R1-F1.1 | `md compose`, `md render` with malformed frontmatter: no coordinates | fixed | lib L1 `shown_positions::frontmatter_yaml`; `error_renderer_corpus` case 05; both commands rerun on the review's fixture |
| R1-F1.2 | Claudine live and dry-run composition, same fixture: no coordinates | fixed | `claudine` L1 `shown_positions` live and dry-run cases; corpus 05 snapshot; both commands rerun |
| R1-F1.3 | Claudine sequence loader, YAML: no coordinates | fixed | lib L1 `shown_positions::source_yaml`; `claudine` L1 `shown_positions` YAML sequence case; rerun |
| R1-F1.4 | Claudine sequence loader, JSON and JSON5: no coordinates | fixed | lib L1 `shown_positions::source_json5`; `claudine` L1 `shown_positions` JSON and JSON5 cases; rerun |
| R1-F1.5 | Claudine sequence loader, JSON Lines: no coordinates | fixed | lib L1 `shown_positions::source_json_line`; `claudine` L1 `shown_positions` JSON Lines cases; rerun |
| R1-F1.6 | `load_data` YAML: no coordinates | fixed | lib L1 `shown_positions::data_yaml`; rerun |
| R1-F1.7 | `load_data` JSON5: no coordinates, `(char N)` included | fixed | lib L1 `shown_positions::data_json5`; rerun |
| R1-F1.8 | `load_data` JSON Lines: no `line N:` | fixed | lib L1 `shown_positions::data_json_lines`; rerun |
| R1-F1.9 | `load_data` CSV and TSV: explains the width mismatch without `line N (byte M)`; the three sibling delimited errors too | fixed | lib L1 `shown_positions::data_csv`; `findings::positions` unit tests for all four delimited errors; CSV and TSV rerun |
| R1-F1.10 | `load_data` JSON and TOML: stay clean | clean | lib L1 `shown_positions::data_json`, `::data_toml`; rerun |
| R1-F1.11 | `schema/malformed`, referenced YAML and JSON schemas: no coordinates | fixed | lib L1 `shown_positions::schema_document`; YAML and JSON schemas rerun |
| R1-F1.12 | `schema/malformed`, trigger-envelope and baseline branches: no coordinates | fixed | lib L1 `shown_positions::schema_trigger`, `::schema_baseline` |
| R1-F1.13 | `parameters/invalid-value`, stored-hash branch: no coordinates | fixed | lib L1 `shown_positions::stored_hash` |
| R1-F1.14 | `md schema validate` parse-error and YAML-load rows: stay clean | clean | The rows now call the shared helper; `schema_validate` tests; rerun |
| R1-F1.15 | `md schema validate` legacy `⤫` block: unchanged (exempt) | clean | `md` L1 `shown_positions::the_legacy_schema_block_keeps_the_parsers_position` |
| R1-F1.16 | Structured output keeps `line` and `column`, and its message text | clean | JSON-output cases in both CLI modules assert `line`, `column`, and the parser's raw message; rerun |
| R1-F1.17 | `data/malformed`, invalid UTF-8: our own `byte offset N` clause | fixed | lib L1 `shown_positions::invalid_utf8_data_shows_no_offset` |
| R1-F1.18 | `config/malformed` (`.darkmatter.yaml`, `.claudine/config.yaml`, `claudine mcp export` TOML and JSON) | fixed | lib L1 `shown_positions::configuration_yaml`, `::configuration_target`, `::configuration_json`, `::typed_settings`. `claudine mcp export` uses the same template and was not run itself |
| R1-F1.19 | `integration/malformed`, malformed host registration manifest | fixed | lib L1 `shown_positions::host_manifest` |
| R1-F1.20 | `transclude/invalid-option`, malformed `set=` | fixed | lib L1 `shown_positions::inclusion_setter` |
| R1-F1.21 | `command/malformed`, malformed JSON5 setter in Claudine | fixed | lib L1 `shown_positions::command_json5` |
| R1-F1.22 | `output/invalid-value`, malformed agent-written YAML | fixed | lib L1 `shown_positions::agent_frontmatter` |
| R1-F1.23 | `directive/malformed`, `directive/invalid-option`, `config/invalid-value`, `style/invalid-value`: any other `parser_message` template | fixed | lib L1 `shown_positions::markdown_tree`, `::glob_compiler`, `::ignore_rules`, `::style_highlighter` |
| R1-F1.24 | `ConfigProblem` text printed by `md` (`.darkmatter.yaml:2:1: … at line 2 column 1`) | fixed | `md` L1 `shown_positions` cases for `compose`, `validate refs`, `graph`, and `init`. `ConfigError::without_positions()` is separate because `Display` also feeds data output. The one-line form now names the file and the reason but no place in it |
| R1-F1.25 | The same text inside `shell commands cannot run: …` | fixed | `md` L1 `shown_positions` shell-refusal cases |
| R1-F1.26 | Claudine document check, `The run stopped at: …`, and its repeated-key `line N:` form | fixed | `claudine` L1 `shown_positions` stopping-line cases, repeated key included |
| R1-F1.27 | `claudine doctor` configuration and registration findings: `(line N, column M)` and `:N:M` suffixes | fixed | `claudine doctor` L1 and unit tests; `--json` keeps the numbers |
| R1-F1.28 | Claudine default-model row, `not valid TOML (line 3, column 1)` | fixed | `claudine` L1 `shown_positions` default-model cases, live and dry run |
| R1-F1.29 | `md clean` fallback, `cleanup left the document unchanged because of … at line 3, column 1` | fixed | `md` L1 `shown_positions` declined-cleanup case |
| R1-F1.30 | `claudine blast-radius` listing errors with a line and column | fixed | Finding rows print no line (`blast_radius_command` snapshot). The listing error's text goes only to JSON |
| R1-F1.31 | Claudine provider stream, `Malformed JSON on line N` | clean | The terminal renderer suppresses this warning (`claudine/lib/src/render/event_renderer/mod.rs`); it reaches logs and dispatch data only |
| R1-F1.32 | Unclassified warning and shell-approval messages (`at doc:12:3`): `call_precheck`, `unknown_identifiers`, transclusion engine, lifecycle validation | clean | These warnings are classified, so a person reads the log entry, never this text; `md` L1 `shown_positions` located-warning case |
| R1-F1.33 | Author, provider, and shell text (`authored_message`, `stderr`, `validator_message`, quoted keys) stays literal | clean | lib L1 `shown_positions::authored_text_that_reads_like_a_position_is_kept`; `md` L1 `shown_positions` quoted-key case; quoting cases in `findings::positions` |
| R1-F1.34 | Positions that are report data rather than errors (`claudine blast-radius` usage rows, `md delta`) and data ordinals (`row N`, `argument N`) | clean | Section 8 governs error output; these rows report where a symbol is used or where two documents differ. Unit tests keep ordinals |
| R1-F1.35 | Template wording that points at a position no longer given (`data/malformed`, `directive/malformed`) | fixed | Both templates reworded; gallery regenerated |
| R1-F1.36 | Found late: a property named by its body line (`body:12.when`) in lifecycle entries | fixed | lib L1 `shown_positions::a_property_in_the_body_is_named_without_its_line` |
| R1-F1.37 | Found late: `md init` configuration and YAML-edit refusals | fixed | `md` L1 `shown_positions` `init` case |
| R1-F1.38 | Found late: "approval not saved" warnings (`md clean`, `md schema validate`) and the parser text in `md clean`'s report | fixed | Same helper at the print site; `clean` slices |
| R1-F1.39 | Found late: `(line N of the inline prompt)` in Claudine's stopping line | fixed | `document_check` unit test |
| R1-F1.40 | Found late: the shell-approval prompt names `doc.md:line 12` | clean | An interactive question, not error output, so section 8 does not reach it |
| R1-F2 | HTML reports draw dark-theme code on a white page. **Class:** HTML emits syntax foregrounds chosen for a theme without that theme's surface (background and default foreground). Sweep: every caller of `highlighted_page`, `entry_code_renderer`, `resolve_browser_surface`, and the HTML code renderers | fixed | Code HTML with no accompanying stylesheet carries its theme's background and foreground on the `.code-block` element; a page keeps one `.code-block` rule, which now also sets the foreground. No block gets both, so an author's stylesheet still wins on a page |
| R1-F2.1 | `md validate refs` HTML: context on its panel | fixed | `diagnostic_locations::html_code_outside_a_rendered_document_carries_its_panel`; `browser_reference_report_excerpt_is_readable` |
| R1-F2.2 | `md graph` HTML, with and without `--validate`: graph text and excerpt on their panels | fixed | Same L1 test, with and without `--validate`; both commands run on the review's document |
| R1-F2.3 | `md schema validate` HTML: context rows on their panel | fixed | Same L1 test, with an unmarked context part |
| R1-F2.4 | `FindingPresentation::render_html` | fixed | lib L1 `html_code_panels` |
| R1-F2.5 | `DiagnosticEntry` and `LogEntry` fragments, through `StatusBlock` | fixed | lib L1 `html_code_panels` for both types; `browser_entry_fragment_is_readable_on_a_white_page` |
| R1-F2.6 | Styled terminal excerpts: unchanged | clean | Terminal excerpt tests and snapshots unchanged; L2 tier passes |
| R1-F2.7 | Markdown excerpts: unchanged | clean | Portable-view tests unchanged |
| R1-F2.8 | `CodeBlock` and `YamlBlock` fragments, so `md code-block` and `md schema detect` | fixed | lib L1 `html_code_panels`; the CLI test of R1-F2.1 |
| R1-F2.9 | Undecorated `DarkmatterPage::render_to_browser`, a body-only fragment | fixed | `html_code_panels::a_page_colors_its_panels_from_one_place`. A page that turns out to need a wrapper for a browser feature is rendered a second time without inline colors; the alternative styled its panels twice |
| R1-F2.10 | Line numbers on normal pages: no foreground, so black on the dark panel | fixed | `browser_line_numbers_are_readable_on_a_page_panel` (contrast was 1.5:1). 18 page snapshots gain only `color` |
| R1-F2.11 | `CollectionFailure` HTML, same hook | fixed | Unit test in `cli/src/collection_failure.rs` |
| R1-F2.12 | `md render`, `md clean`, `render_to_browser_document`: code panel already correct | clean | `a_page_colors_its_panels_from_one_place`: one rule, no inline style |
| R1-F2.13 | Headless-browser check of computed colors: unmarked context row, plus the marked span as control | fixed | Three `browser_*` tests assert an opaque panel, readable context text, and a separate mark background; all three fail with the repair disabled |
| R1-F2.14 | Found late: `HtmlOptions::include_styles = false` emits no panel | clean | A documented opt-out; the option's docs now say the caller supplies the panel colors |
| R1-F3 | Container wrapping and fence spacing lack real-terminal checks. **Class:** a terminal layout rule this fix changed is asserted only on generated bytes, never on rows a terminal decoded. Sweep: every behavior in the `986841ac0^..d80cf2551` renderer diff against every `level2_*` test | fixed | Two new L2 modules, `level2_prose_wrap_containers` (`biscuit-terminal-cli`, **BT**) and `level2_container_rows` (`darkmatter-cli`, **DM**), assert decoded rows, blank-row counts, cell styling, and links in tmux. Disabling the trailing-paragraph wrap, fence spacing, style closing, header wrap, or excerpt gutter each turned them red |
| R1-F3.1 | Top-level code and link spans wrap beside unpainted margins; `--deny` stays whole | fixed | BT `wrapped_spans_stay_inside_their_list_indent`; DM `page_margins_and_the_rows_beside_panels_stay_unpainted` |
| R1-F3.2 | Trailing list paragraphs, also after a fence | fixed | BT `wrapped_spans_stay_inside_their_list_indent` |
| R1-F3.3 | Aligned list body wraps within its field | fixed | BT `wrapped_rows_hang_under_every_kind_of_prefix` |
| R1-F3.4 | Block-quote rails beside wrapped spans, nested quotes included | fixed | BT `quote_rails_and_disclosure_bars_stay_beside_wrapped_rows` |
| R1-F3.5 | Disclosure summary wraps and body wraps once | fixed | Same test as R1-F3.4 |
| R1-F3.6 | Table cells and `TwoColumn`: wrapped link, overlong token cut without `-`, columns aligned | fixed | BT `cells_and_columns_stay_aligned_beside_wrapped_rows` |
| R1-F3.7 | Fences in a list: one blank row outside, symmetric padding inside, none at the boundary; comment beside a fence | fixed | BT `code_in_a_list_has_one_blank_row_on_each_inner_side`; DM page test for the shaded padding |
| R1-F3.8 | Top-level panel continuity and adjacent blocks: existing coverage | clean | Existing test passes in WezTerm; it also accepted touching panels, so it now requires a gap |
| R1-F3.9 | Default margins and code mode: existing coverage | clean | Existing tests pass in tmux and WezTerm |
| R1-F3.10 | Diagnostic entries and narrow reports: existing coverage | clean | Existing tests pass in tmux and WezTerm |
| R1-F3.11 | Headings, nested, ordered, and task lists wrap inside their prefixes | fixed | BT `wrapped_rows_hang_under_every_kind_of_prefix` |
| R1-F3.12 | Overlong token in flowing prose stays whole without `-`; `level2_columns_word_wrap_in_pane` still tolerates a `-` | fixed | BT `an_overlong_word_in_prose_is_broken_only_by_the_terminal`; the older test no longer tolerates a `-` and gained a tmux twin |
| R1-F3.13 | Fence and table inside a quote keep their rows and rail | fixed | BT `quote_rails_and_disclosure_bars_stay_beside_wrapped_rows` |
| R1-F3.14 | Entry header: wrapped bold title, italic code, plain timestamp, blank `┃` row | fixed | DM `entry_headers_and_excerpts_wrap_beside_their_chrome` |
| R1-F3.15 | Report spacing: one blank row after the heading and between entries | fixed | Same test as R1-F3.14 |
| R1-F3.16 | Excerpt continuation rows align under the gutter | fixed | Same test as R1-F3.14 |
| R1-F3.17 | Standalone inline blocks, non-hanging lists, a diagram beside prose: library-only shapes on code paths the rows above exercise | fixed | Inline blocks and non-hanging lists are in BT `wrapped_rows_hang_…`. A diagram's spacing depends only on its node being code, the rule R1-F3.7 covers |
| R1-F3.18 | Defect met by the sweep: a disclosure body mixing a list with a tight paragraph splits the paragraph at each inline span | fixed | `fold.rs` restores the paragraph on each side of a directive line; `disclosure_render_targets` L1 |
| R1-F3.19 | Defect met by the sweep: a loose task item loses its checkbox | fixed | `fold.rs` finds the item through its paragraph, and `renderable`'s HTML puts the box inside that paragraph; unit tests. 19 `Todo` snapshots change to match. Section 9's "`renderable` requires zero changes" is about the excerpt pipeline, which still needs none |
| R1-F3.20 | Defect met by the sweep: the `Table could not be rendered in N columns` message is hard-wrapped by the terminal | fixed | The notice wraps between words; `prose_wrap_containers` L1 and BT cells test |
| R1-F3.21 | Found late: consumers that recognize the table-width notice by an exact phrase, which wrapping can split | fixed | Claudine's `is_table_width_notice` ignores line breaks, with a test; ten negative assertions in five areas now match the notice's opening words, which stay on one row |

> **inventory complete:** 71 rows

### Outcome

> **state:** complete
> **elapsed:** 7 h 7 min

| Findings | Fixed | Already fixed | Blocked | Unresolved | Disputed |
| --- | --- | --- | --- | --- | --- |
| 3 | 3 | 0 | 0 | 0 | 0 |

**Open IDs:** none. All 71 inventory rows are closed.

#### Linux, final sources

| Check | Areas | Result |
| --- | --- | --- |
| `just test --no-fail-fast` | biscuit-terminal, darkmatter, claudine, content-policy, worktree | 4,072, 22,079, 18,348, 177, and 1,481 tests passed; none failed |
| `just lint` | the same five and renderable | clean |
| `just check-tier-coverage` | renderable, biscuit-terminal, darkmatter, claudine | no stranded tests |
| `just test-l2`, tmux and WezTerm required | biscuit-terminal, darkmatter | 267 and 112 tests passed |
| `just test-l2` | worktree; claudine narrowed to `context` | 42 and 19 tests passed; six skip notices for Kitty, which is not installed |
| `just test-browser`, Chrome required | darkmatter | 47 tests passed |

The commands in R1-F1 and R1-F2 were run again by hand with the built binaries. No
coordinates remain in the human output; JSON output keeps its line, column, and raw message.
Claudine's terminal suite was run only for the module whose test changed.

#### Other systems

All packages below ran their whole Level 1 suite through `just cross-check`, except where noted.

| Package | Windows | WSL2 | macOS |
| --- | --- | --- | --- |
| renderable | 734 | 734 | 734 |
| biscuit-terminal | 3,650 | 3,690 | 3,696 |
| biscuit-terminal-cli | 440 | 444 | 444 |
| darkmatter | 15,671 | 15,761 | 15,762 |
| darkmatter-cli | 3,500 | 3,525 | 3,527 |
| darkmatter-lsp | 2,764 | 2,770 | 2,771 |
| claudine | 8,301 | 8,400 | 8,400 (direct) |
| claudine-cli | 8,181 | 2,327 selected | 2,326 selected (direct) |
| content-policy-cli | 45 | 45 | 45 |
| worktree | 843 | 871 | 869 (direct) |
| git-wt-cli | 565 | 610 | 610 |

- Every count is passing tests, and the last run of each package had no failures.
- **`claudine-cli` did not run in full on WSL2 or macOS.** "Selected" is every test in the
  modules this repair touched. Earlier full runs were cut off, by a time limit on WSL2 (4,695
  of 9,627 done) and a dropped connection on macOS (4,682 of 9,626 done), with no failure up
  to those points.
- "Direct" means `cargo nextest run` in the synchronized macOS clone, because `cross-check`
  hangs when its connection drops. No portable-archive evidence comes from those runs.
- The `git-wt-cli` and `worktree` runs on all three systems include the first repair below. Only WSL2 `darkmatter-lsp` ran again after the second, which only lengthens a test's
  wait.

Two failures there were outside the findings. Both came from fixed time limits on a loaded
machine, and both were fixed in one round:

- **Windows, 13 `git-wt-cli::remove` tests.** `wt remove` gives its check for programs using
  the worktree two seconds; when that runs out it warns, and exits 3. Users keep the two
  seconds. Tests now raise the limit through `WT_TEST_USAGE_BUDGET_MS`, which only debug
  builds read.
- **WSL2, `registered_error_codes::container_events::reads::catalog_file` and
  `catalog_document`.** The language-server test client waited 10 s for one message. It now
  waits 20 s, still inside the runner's 30 s limit.

#### Slow tests

None of the tests this repair added takes 5 s at Level 1. Still at 5 s or more on Linux: 76 in
Darkmatter (72 of them `darkmatter-lsp`, slowest 12.7 s) and about 3,010 in Claudine, of which
`claudine-cli::l1` holds 2,866. `just slow-tests` lists them by name.

They share one cause: compiling the default values of Claudine's schemas. 244 of 296 samples
of one process (82%) were in `simplified_schema::defaults::DefaultPlan::compile`, which repeats
the work for each effective schema. An example is
`file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file`: 25.5 s in the
package run, 16.9 s alone.

| Attempt | Result |
| --- | --- |
| Compile Darkmatter and Claudine at `opt-level = 1`, nine-test slice | 20.7 s before, 19.6 s after; not kept |
| Skip the union pass for schemas that declare no defaults | Ruled out by reading: the shipped schemas declare defaults |

The cost is not limited to tests: a release build takes about 13.9 s for a three-task
`claudine sequence --dry-run`. Reducing it means redesigning how that compiler shares work.

Six `darkmatter-cli` terminal tests take 5.1 to 9.8 s, the longest being
`level2_default_page_margins_follow_the_real_terminal`.
