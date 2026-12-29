---
spec: darkmatter/fixes/2026-12-28-darkmatter-rendering/spec.md
plan: darkmatter/fixes/2026-12-28-darkmatter-rendering/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - darkmatter/cli/src/args/cli.rs
    - darkmatter/cli/src/args/render/tests.rs
    - darkmatter/cli/src/args/target.rs
    - darkmatter/cli/src/args/wrappers.rs
    - darkmatter/cli/src/commands/render.rs
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/output/mod.rs
    - darkmatter/cli/src/render.rs
    - darkmatter/cli/tests/common/level2.rs
    - darkmatter/cli/tests/l1/docs_style_examples.rs
    - darkmatter/cli/tests/l1/help.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/render_page_defaults.rs
    - darkmatter/cli/tests/level2/level2_code_block_styling.rs
    - darkmatter/cli/tests/level2/level2_layout_dimensions.rs
    - darkmatter/cli/tests/level2/level2_render_no_input.rs
    - darkmatter/cli/tests/level2/level2_schema_about.rs
    - darkmatter/lib/src/layout/context.rs
    - darkmatter/lib/src/layout/page/tests.rs
    - darkmatter/lib/src/markdown/code_block.rs
    - darkmatter/lib/src/markdown/highlighting/resolve.rs
    - darkmatter/lib/src/markdown/highlighting/themes.rs
    - darkmatter/lib/src/markdown/output/code_block.rs
    - darkmatter/lib/src/markdown/output/html.rs
    - darkmatter/lib/src/markdown/output/terminal.rs
    - darkmatter/lib/src/markdown/render_tree/code_renderer.rs
    - darkmatter/lib/src/markdown/render_tree/entrypoints.rs
    - darkmatter/lib/src/markdown/yaml_block.rs
    - darkmatter/lib/src/style/presentation.rs
    - darkmatter/lib/src/style/schema/page.rs
    - darkmatter/lib/tests/browser/browser_render.rs
    - darkmatter/lib/tests/l1/html_inversion.rs
    - darkmatter/lib/tests/l1/render_invariants.rs
    - darkmatter/lib/tests/l1/style_effective_lowering.rs
    - darkmatter/lib/tests/level2/level2_render_tree_terminal/support/mod.rs
docs_updated_during_phase_1:
    - darkmatter/README.md
    - darkmatter/docs/cli/index.md
    - darkmatter/lib/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/rendering.md
    - .claude/skills/darkmatter/terminal.md
packages:
    - darkmatter
    - darkmatter-cli
    - biscuit-terminal
    - biscuit-visualized
    - claudine
    - claudine-cli
    - git-wt-cli
    - observed-mqtt-cli
    - tree-hugger-cli
decisions-for-review:
    - |-
        **`md --help` now prints clap's compact layout.** Clap chooses the long layout (each
        description on its own line) only when a visible argument has separate long help. `--style`
        was the only such root argument, and Rule 7 hides it, so `md --help` and `md -h` now match.
        Neither the plan nor the spec mentions this.

        Kept: the compact layout, which is shorter and needs no code. Alternative: force the long
        layout with a custom help action, at the cost of code that exists only for spacing.

        To reverse it: change the root help action in `cli/src/args/cli.rs` and regenerate the sample
        in `darkmatter/docs/cli/index.md`.
    - |-
        **The excerpt renderer has its own module, `markdown/output/code_excerpt.rs`.** The plan places it
        in `output/code_block.rs`. That file draws whole panels, and the excerpt adds line numbers,
        highlights, carets, and hard breaks that share little with them.

        To redo it: move the module's contents into `code_block.rs`; only `code_renderer.rs` calls it.
    - |-
        **Rows now use the full available width everywhere.** The old wrap moved a word down when the
        space after it fell just past the edge, so rows were at most one column short. Neither the plan
        nor the spec mentions this. It changed snapshots in six package areas.

        Alternative: keep the unused column, which wastes space and made the wrap differ from the
        measured width. To redo it: the whitespace test in `find_break_position`
        (`biscuit-terminal/lib/src/utils/block_constraint.rs`).
    - |-
        **A hyphen ends a row only right after a letter or digit.** `well-formed` can still split, but
        `--provider` and `-08:00` stay whole. The spec only says that no hyphen is added.

        Alternative: never break at a hyphen, which leaves shorter rows for long hyphenated names. To
        redo it: `in_word` in the same file.
    - |-
        **A marked header's time and its offset always share a row.** The spec has the time wrap with
        the header. Splitting `08:52:41` from `-08:00` read badly and put live times in snapshots.

        To redo it: replace `unbroken_span` with `RenderNode::span` in `status_block.rs`.
    - |-
        **Word wrap also applies to headings and standalone inline blocks** when a caller turns prose
        wrapping on. The plan names only containers and paragraphs. Leaving headings out would let one
        long heading overflow a wrapped page.
    - |-
        **A `StatusBlock` with a custom border, or a header holding Prose markup, gets no empty row
        under its header.** That older path is kept for compatibility and no log entry uses it.

        To redo it: join the header and body with an empty border row in `render_bespoke`.
    - |-
        **An excerpt at unlimited width is a 120-column panel,** not one that hugs its text, so
        neighboring entries line up. The limit is `EXCERPT_MAX_WIDTH`.
    - |-
        **HTML excerpts color their highlights with inline styles and show no gutter marker.** The
        highlight already marks the problem, and inline styles work without a stylesheet.
    - |-
        **A record without a proven excerpt shows only its file on a terminal.**
        This affects a few errors: configuration files, an empty inline prompt, a refused agent edit of
        frontmatter, a provider that is not installed, and a broken link whose text came from a frontmatter
        value. They used to show `file:line:column`. The spec replaces visible positions with excerpts, but
        these records have a position and no excerpt. Line and column are still in the JSON output.

        Alternative: capture the source text where these errors are raised, so they get an excerpt too. That
        is the better long-term result, and it adds to this change rather than undoing it.
    - |-
        **A caret inside a marked range highlights one character.**
        When an old-style excerpt has a caret after the start of its marked text, or marks only a line, the
        one character at the caret is highlighted. The alternative is to highlight the whole range, which
        hides the exact place. To redo it: the excerpt mapping in `findings/presentation/mod.rs`.
    - |-
        **Only `http`, `https`, and `mailto` links in older messages become links.**
        Other link text stays as written, because a message may quote a broken link as evidence. The plan
        says "explicit links" without naming schemes. To redo it: the message conversion in
        `findings/presentation/entry.rs`.
    - |-
        **Claudine prints one empty row before an entry and none after it.**
        A status line that follows an entry sits directly under it. Claudine's banner ends with its own empty
        row, so the first entry after the banner has two empty rows above it. The plan asks only for spacing
        at the start and between entries. To redo it: `delivered_text` in
        `claudine/cli/src/output/error_walker.rs`.
    - |-
        **Long headers break only at spaces, and later rows are indented two cells.**
        An error code therefore stays in one piece and can be copied. A time that no longer fits moves to its
        own indented row. To redo it: `header_nodes` in `findings/presentation/mod.rs`.
    - |-
        **Related, data, and inclusion locations are now links too.**
        The inclusion wording is still "(transcluded at root.md)", now without a line number.
    - |-
        **Grouped reports in Markdown and HTML keep their old rows and gain a code block.**
        The plan keeps the existing layout there. Only terminals show log entries. The alternative is to use
        log entries in all three, which would replace the generic report tree.
    - |-
        **A `StatusBlock` body in HTML now wraps like the rest of the block.**
        It was set to never wrap, so a long message ran off the page. This is a `biscuit-terminal` change that
        the plan did not list; it changed one snapshot. To redo it: the body layout in `status_block.rs`.
message-to-agent: |-
    For the Phase 4 agent:

    - **What is ready:** both entry types draw the shared frame with highlighted excerpts and file-only
      locations. An entry string has no empty row before or after it. Whoever prints it adds one empty row
      at the start and one between entries. Claudine's `delivered_text` shows the pattern.
    - **`md` still prints separate entries with no empty row between them.** Two cases to test:
      `md render` with a style warning and then a failure, and `md compose` with a failure followed by a
      lifecycle refusal. `emit_document_entries` in `cli/src/output/mod.rs` is the place.
    - **Still showing positions in the CLI:** `notice_text`, `commands/schema/validate.rs`,
      `collection_failure.rs`, and `render_style.rs::origin_suffix`. `commands/graph.rs` still needs the
      HTML code renderer.
    - **`cli/tests/level2/level2_errors.rs` is out of date.** It expects `file:line:column`, `┃   ^`, and
      an uncolored mark. It runs only in WezTerm, so it passes here without testing anything.
    - **Some records have no excerpt** and show only a file name (see the first Phase 3 decision). Do not
      bring the line number back for them.
    - **Test helpers:** `shown_sites` in the `md` tests reads places from an entry and needs raw stderr.
      Claudine has `marks`, `marks_in`, `placed`, and `all_placed`. A color terminal highlights the
      problem; plain output uses carets.
    - **A needle can match twice.** An excerpt shows neighboring lines, so a quoted line may also appear in
      the entry above it. Search for message text when you need one entry.
    - **Regenerate** with `INSTA_UPDATE=always BLESS_ERROR_RENDERER_CORPUS=1
      BLESS_REFERENCE_BASELINES=1 just test`, and `just user-event-catalog --write` in `darkmatter/`.
      Do not run the two at once: the gallery test fails if its file changes after the build. Claudine's
      snapshots (`dry_run_check`, `error_renderer_corpus`) are regenerated from `claudine/`.
    - `just lint` in `claudine/` compiles without the `test-fixtures` feature, so an import used only by
      those tests looks unused. Put the same `#[cfg]` on it.

    For Phase 5:

    - These still describe `inverse` as the default: `docs/rendering/{code-highlighting,style}.md`,
      `docs/topics/layouts-and-style.md`, `docs/cli/render.md`, `docs/darkmatter-rendering-pipeline.md`.
      `docs/cli/render.md` also needs the default margins.
    - These still describe `file:line:column` labels in log entries: `darkmatter/docs/errors/README.md`
      (lines 59 and 190), `darkmatter/docs/errors/user-events.md` (1429), `darkmatter/docs/errors/composition-problems.md`
      (711 and 819), `darkmatter/docs/cli/output-and-width.md` (208), `claudine/docs/topics/configuration.md`
      (44), and `claudine/docs/topics/error-architecture.md` (366-370).
    - The comment at `renderable/src/wrap_policy.rs:10` still says long text "will be hyphenated".
source_files_during_phase_2:
    - biscuit-terminal/lib/src/components/prose/parity.rs
    - biscuit-terminal/lib/src/components/status_block.rs
    - biscuit-terminal/lib/src/components/table/table.rs
    - biscuit-terminal/lib/src/components/two_column.rs
    - biscuit-terminal/lib/src/render_tree/render.rs
    - biscuit-terminal/lib/src/utils/block_constraint.rs
    - biscuit-terminal/lib/src/utils/layout.rs
    - biscuit-terminal/lib/tests/l1/main.rs
    - biscuit-terminal/lib/tests/l1/prose_wrap_containers.rs
    - biscuit-terminal/lib/tests/l1/status_block_parity.rs
    - biscuit-visualized/src/src/tests/component_fallback_tests.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - claudine/lib/src/render/task_stream/tests.rs
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/layout/page/tests.rs
    - darkmatter/lib/src/markdown/output/code_excerpt.rs
    - darkmatter/lib/src/markdown/output/code_excerpt/tests.rs
    - darkmatter/lib/src/markdown/output/mod.rs
    - darkmatter/lib/src/markdown/render_tree/code_renderer.rs
    - darkmatter/lib/tests/l1/diagnostic_entry.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/mermaid_text_line_numbers.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - observed-mqtt/cli/src/output/text.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/symbols/reports.rs
    - worktree/cli/src/commands/list_table.rs
docs_updated_during_phase_2:
    - biscuit-terminal/docs/components/list.md
    - biscuit-terminal/docs/components/status.md
    - biscuit-terminal/docs/output.md
    - tree-hugger/docs/symbol-reports/terminal-output.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/biscuit-terminal/components.md
    - .claude/skills/biscuit-terminal/render-tree.md
    - .claude/skills/darkmatter/rendering.md
source_files_during_phase_3:
    - biscuit-terminal/lib/src/components/status_block.rs
    - claudine/cli/src/commands/wrap/exec/spawn/semantic.rs
    - claudine/cli/src/commands/wrap/harness_orch/loop_control/error_routing.rs
    - claudine/cli/src/commands/wrap/sequence/iterate.rs
    - claudine/cli/src/commands/wrap/sequence/mod.rs
    - claudine/cli/src/output/error_report.rs
    - claudine/cli/src/output/error_walker.rs
    - claudine/cli/src/output/error_walker/tests.rs
    - claudine/cli/tests/common/mod.rs
    - claudine/cli/tests/l1/agent_text_is_data.rs
    - claudine/cli/tests/l1/authored_site_context.rs
    - claudine/cli/tests/l1/compose_cli.rs
    - claudine/cli/tests/l1/config_yaml_wiring.rs
    - claudine/cli/tests/l1/contextual_errors.rs
    - claudine/cli/tests/l1/darkmatter_config_gate.rs
    - claudine/cli/tests/l1/doctor.rs
    - claudine/cli/tests/l1/dry_run_authored_trails.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_check.rs
    - claudine/cli/tests/l1/dry_run_dropped_optionals.rs
    - claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs
    - claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
    - claudine/cli/tests/l1/dry_run_launch_refusals.rs
    - claudine/cli/tests/l1/dry_run_portable_paths.rs
    - claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
    - claudine/cli/tests/l1/effective_diagnostic_render.rs
    - claudine/cli/tests/l1/error_renderer_corpus.rs
    - claudine/cli/tests/l1/inline_completion_lifecycle.rs
    - claudine/cli/tests/l1/inline_compose_sequence_mismatch.rs
    - claudine/cli/tests/l1/inline_prompt_shell_preflight.rs
    - claudine/cli/tests/l1/launch_refusal_blocks.rs
    - claudine/cli/tests/l1/level1_inline_compose_mismatch_pty.rs
    - claudine/cli/tests/l1/lifecycle_call_form_invocation.rs
    - claudine/cli/tests/l1/live_recovered_warnings.rs
    - claudine/cli/tests/l1/loop_refusal_sites.rs
    - claudine/cli/tests/l1/missing_key_sites.rs
    - claudine/cli/tests/l1/required_property_dry_run.rs
    - claudine/cli/tests/l1/required_property_runtime.rs
    - claudine/cli/tests/l1/required_property_sequence.rs
    - claudine/cli/tests/l1/section_value_origin.rs
    - claudine/cli/tests/l1/sequence_containers.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_live_empty_prompt.rs
    - claudine/cli/tests/l1/sequence_preflight_baselines.rs
    - claudine/cli/tests/l1/sequence_schema.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/sequence_task_providers.rs
    - claudine/cli/tests/level2/level2_initialize_generated_transclusion.rs
    - claudine/cli/tests/level2/level2_inline_compose_mismatch_capture.rs
    - claudine/cli/tests/level2/level2_invalid_file_reference_capture.rs
    - claudine/cli/tests/level2/level2_lifecycle_control.rs
    - claudine/cli/tests/level2/level2_malformed_frontmatter_capture.rs
    - claudine/cli/tests/level2/level2_removed_validation_key_capture.rs
    - claudine/cli/tests/level2/level2_schema_parse_capture.rs
    - claudine/cli/tests/level2/level2_typed_error_render_capture.rs
    - claudine/lib/src/composition/lifecycle/mod.rs
    - claudine/lib/src/composition/preflight/tests.rs
    - claudine/lib/src/harness/report.rs
    - claudine/lib/src/render/console.rs
    - darkmatter/cli/src/output/report.rs
    - darkmatter/cli/tests/common/mod.rs
    - darkmatter/cli/tests/l1/approval_prompt.rs
    - darkmatter/cli/tests/l1/clean_fidelity.rs
    - darkmatter/cli/tests/l1/collection_blocks.rs
    - darkmatter/cli/tests/l1/compose_body_excerpt_context.rs
    - darkmatter/cli/tests/l1/compose_call_warnings.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/compose_data_output.rs
    - darkmatter/cli/tests/l1/compose_diagnostic_identity.rs
    - darkmatter/cli/tests/l1/compose_edit_action.rs
    - darkmatter/cli/tests/l1/compose_expression_failures.rs
    - darkmatter/cli/tests/l1/compose_file_interpolate.rs
    - darkmatter/cli/tests/l1/compose_file_predicates.rs
    - darkmatter/cli/tests/l1/compose_host_scope.rs
    - darkmatter/cli/tests/l1/compose_lifecycle.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_approval.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_grammar_refusals.rs
    - darkmatter/cli/tests/l1/compose_lifecycle_refusals.rs
    - darkmatter/cli/tests/l1/compose_loader_wiring.rs
    - darkmatter/cli/tests/l1/compose_member_warnings.rs
    - darkmatter/cli/tests/l1/compose_portable_paths.rs
    - darkmatter/cli/tests/l1/compose_report_diagnostics.rs
    - darkmatter/cli/tests/l1/compose_schema_enhancements.rs
    - darkmatter/cli/tests/l1/compose_unknown_identifiers.rs
    - darkmatter/cli/tests/l1/compose_value_provenance.rs
    - darkmatter/cli/tests/l1/diagnostic_positions.rs
    - darkmatter/cli/tests/l1/error_renderer_corpus.rs
    - darkmatter/cli/tests/l1/host_registration.rs
    - darkmatter/cli/tests/l1/invalid_trigger_warnings.rs
    - darkmatter/cli/tests/l1/link_titles.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/load_data.rs
    - darkmatter/cli/tests/l1/output_envelope.rs
    - darkmatter/cli/tests/l1/policy_verbs.rs
    - darkmatter/cli/tests/l1/reference_report.rs
    - darkmatter/cli/tests/l1/render_style_acceptance.rs
    - darkmatter/cli/tests/l1/render_style_carried_warnings.rs
    - darkmatter/cli/tests/l1/schema_key_hints.rs
    - darkmatter/cli/tests/l1/schema_recursive.rs
    - darkmatter/cli/tests/l1/schema_triggers.rs
    - darkmatter/cli/tests/l1/standalone_baseline.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/cli/tests/level2/level2_reference_report.rs
    - darkmatter/lib/src/findings/mod.rs
    - darkmatter/lib/src/findings/presentation/entry.rs
    - darkmatter/lib/src/findings/presentation/generic.rs
    - darkmatter/lib/src/findings/presentation/mod.rs
    - darkmatter/lib/src/findings/presentation/reference.rs
    - darkmatter/lib/src/findings/report.rs
    - darkmatter/lib/src/markdown/reference/report.rs
    - darkmatter/lib/src/style/layer.rs
    - darkmatter/lib/src/user_events/presentation.rs
    - darkmatter/lib/src/user_events/source.rs
    - darkmatter/lib/tests/l1/diagnostic_entry.rs
    - darkmatter/lib/tests/l1/diagnostic_excerpts.rs
    - darkmatter/lib/tests/l1/findings.rs
    - darkmatter/lib/tests/l1/findings_portable_paths.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - darkmatter/lib/tests/l1/reference_report.rs
    - darkmatter/lib/tests/l1/user_event_occurrences.rs
    - darkmatter/lib/tests/l1/user_event_presentation.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/errors.md
    - .claude/skills/darkmatter/user-events.md
---

# Implementation Log for 2026-12-28-darkmatter-rendering (5 phases)

## Phase 1

Both Wave 1 tasks are complete.

### What changed

- **Code panels (Rule 2):** `CodeBlockMode` defaults to `Same` everywhere: the library options, the
  page, `CodeBlock`, `YamlBlock`, `md`, and `md schema about`.
- **Page margins (Rule 3):** `terminal_page` starts a styled page with two columns left and right and
  one row above and below, beneath every `style:` layer. Plain, piped, no-color, HTML, and library
  pages keep zero margins.
- **Root help (Rule 7):** the description is `Darkmatter CLI`, the shorthand note is the footer,
  `--style` is hidden but still accepted, and `RENDER_HEADING` is gone.
- **README (Rule 8):** the three literal `{{ }}` examples are fenced. `md compose README.md --deny all`
  and `md compose README.md | md` both exit 0 with an empty stderr. The schema-validation example
  remains for Phase 5, as planned.

### Requirements and their tests

| Requirement | Tests |
| --- | --- |
| Same-mode default and every explicit mode | `themes.rs`, `resolve.rs`, `code_renderer.rs`, `presentation.rs` unit tests; `html_inversion`, `render_invariants::i7_*`, `style_effective_lowering`, `render_page_defaults` (L1); `level2_code_block_styling`, `level2_schema_about` (L2); `browser_render` |
| Margin precedence, partial and zero overrides | `render_page_defaults` (L1) |
| Bare and explicit render parity | `render_page_defaults` (L1) |
| Zero defaults for plain, piped, HTML, library | `render_page_defaults` (L1); `level2_default_page_margins_follow_the_real_terminal` (L2, tmux) |
| `--width auto`, TTY and piped, with and without `OUTPUT_COLUMNS` | `render_page_defaults` (L1) |
| Root help forms, footer, hidden flags | `help`, `args::render::tests` (L1); `level2_render_no_input` (L2) |
| Bare invocation applies a `--style` file | `render_dispatch::a_setter_and_a_style_file_move_the_page_and_the_later_layer_wins` (existing, L1) |

The new expectations were run before the implementation and failed for the intended reason.

### Snapshots

20 snapshots were accepted. With color values and escape codes removed, each is identical to its
committed version, so only code-panel colors changed. Insta also refreshed stale `source:` headers.

### Gates (Linux)

| Gate | Result |
| --- | --- |
| `just test` in `darkmatter/` | 21,959 passed, 10 skipped |
| `just lint` in `darkmatter/` | passed |
| `just check-tier-coverage darkmatter` | nothing stranded |
| `just test-l2` in `darkmatter/` | CLI 87 passed and DMLS 3 passed; the library's 18 did not exercise a terminal (no live WezTerm on this host) |
| `just test-browser` in `darkmatter/` | compiled, but its 44 tests did not exercise a browser (no Chrome on this host) |
| Dependents: Claudine renderers, error corpus, excerpts | 203 passed |
| Dependents: Sniff topic pages | 2 passed |

- **Not proven here:** the changed browser assertions (`browser_code_block_background_computes_in_browser`,
  `browser_page_code_block_mode_same_vs_inverse_computes`) and the library's WezTerm code-panel tests.
  Run them on a host with Chrome and WezTerm.
- **Other dependents:** so-you-say, playa, and `icon` use the default options but no test of theirs
  reads the rendered colors, so none was run.
- **Other operating systems:** no OS-specific, path, filesystem, or process code changed, so macOS and
  Windows are left to the final phase.

### Slow L1 tests (Linux)

The last full run had 83 tests at 5 s or longer: 79 in `darkmatter-lsp`, 2 in `darkmatter-cli`, and 2 in
`darkmatter`. None is in code this phase changed. `darkmatter/target/slow-tests/current.md` lists each
one with its package-run time.

The DMLS tests share one cause: CPU time spent on Claudine's registered schema bundle in each test
process. A system-call trace showed no scan of this repository. Two attempts were made as one group,
measured alone on three tests. Neither helped, so neither was kept:

| Test (`darkmatter-lsp::l1`) | In the package run | Alone, before | Attempt 1 | Attempt 2 |
| --- | --- | --- | --- | --- |
| `claudine_task_guards::task_guards_root_folded` | 10 s | 7.25 s | 7.27 s | 7.06 s |
| `claudine_schema_discovery::an_authored_redeclaration_wins_over_the_trigger_per_property` | 9.2 s | 7.23 s | 7.29 s | 7.03 s |
| `registered_error_codes::container_events::reads::task_file` | 11 s | 8.63 s | 8.59 s | 8.33 s |

- **Attempt 1:** compile `darkmatter` at `opt-level = 1` in the test profile.
- **Attempt 2:** also compile `serde_yaml_ng`, `serde_core`, `indexmap`, and `hashbrown` at `opt-level = 3`.

The other four, measured alone:

| Test | In the package run | Alone |
| --- | --- | --- |
| `darkmatter::l1 user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` | 5.9 s | 4.7 s (not slow) |
| `darkmatter::l1 user_event_catalog::every_template_refuses_an_unread_detail_declaration` | 5.5 s | 4.1 s (not slow) |
| `darkmatter-cli::l1 claudine_schema_bundle::sequence_documents_validate_through_the_cli` | 5.0 s | 3.1 s (not slow) |
| `darkmatter-cli::l1 claudine_schema_bundle::md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` | 7.1 s | 5.1 s (slow; same bundle, but the attempts above were not measured on it) |

## Phase 2

All three Wave 2 tasks are complete. Log entries do not show the new excerpts yet: Phase 3 connects
them.

### What changed

- **Container wrapping (Rules 4–6, writer part of 15):** quotes, disclosures, lists, and code rows wrap
  once at the width they really have, and keep their indent and styles. No hyphen is added. A word
  wider than its row overflows whole, except in table cells and columns, where it is cut at the edge.
- **Status frame (Rule 9, time in Rule 10):** a marked `StatusBlock` has one empty bar row under its
  header on a terminal only. The time follows the header text after one space. Two new builders,
  `with_code_renderer` and `with_inline_code_colors`, are ready for Phase 3.
- **Excerpt renderer (Rule 14, dispatch in Rule 15):** the new `code_excerpt.rs` draws highlighted lines
  with numbers, a marker, highlights, and a caret, for plain, terminal, and HTML output.
  `TerminalCodeRenderer` uses it when a code node carries the `excerpt` hint.

### Defects found while testing dependents

| Defect | Fix |
| --- | --- |
| A Mermaid text drawing disappeared when its note held a long word | `render_diagram_fragment` now looks only at the drawing's width |
| `` `--provider` `` split between its dashes | A hyphen ends a row only after a letter or digit |
| A time could be separated from its offset, which put live times in snapshots | The two stay on one row |
| `wt list` notes ran one column past the terminal, hidden until now by the unused column | `notes_list` wraps one column narrower |
| A Claudine tmux test could match its own echoed command (not caused by this phase) | The marker no longer appears in the command |

### Requirements and their tests

| Requirement | Tests |
| --- | --- |
| Containers wrap once and keep indent and styles | `prose_wrap_containers` (L1, `biscuit-terminal`) |
| Whole long words, no added hyphen, flags and signs kept whole | `block_constraint.rs` unit tests |
| Empty bar row, inline time, code renderer, inline code colors | `status_block_parity` (L1, `biscuit-terminal`) |
| Excerpt layout, highlights, hard breaks, and contrast | `code_excerpt/tests.rs` unit tests |
| Existing entries in the new frame | `diagnostic_entry`, `user_event_gallery`, the error renderer corpora (L1) |

### Snapshots

Snapshots and fixtures were regenerated in `darkmatter`, `claudine`, and `observed-mqtt`. The reviewed
differences are the empty bar row, the inline time, and rows that use their full width. Insta also
refreshed stale headers.

### Gates (Linux)

| Area | `just test` | `just lint` | `just test-l2` |
| --- | --- | --- | --- |
| `biscuit-terminal` | 4,071 passed | passed | 260 passed |
| `darkmatter` | 21,978 passed | passed | 108 passed |
| `claudine` | see below | passed | 296 passed; the marker test above passed after its fix |
| `worktree` | 1,480 passed | passed | 42 passed |
| `biscuit-visualized` | 1,168 passed | passed | not run |
| `observed-mqtt` | 642 passed | passed | 21 passed |
| `tree-hugger` | 7,496 of 7,497 passed; the last passed after its update | passed | 37 passed |

- **Claudine:** the full run passed 18,323 of 18,331. Six failures were outdated expectations, and pass
  after their updates. The other two (`sequence_containers::sibling_failure_*` and a timeout in
  `file_value_contract::file_value_an_inline_lists_call_*`) happened while other suites were running,
  and pass on their own. The full suite was not run again after these fixes.
- **Other dependents, `just test` passed:** `sniff`, `messenger`, `playa`, `model-citizen`,
  `biscuit-icon`, `biscuit-speaks`, `content-policy`, `simplified-schema`, `homelab`, `biscuit-tui`,
  `research`, and `unchained-ai`.
- `just check-tier-coverage` found nothing stranded in `biscuit-terminal`, `darkmatter`, `claudine`,
  `worktree`, or `tree-hugger`.
- **Not proven here:** WezTerm and browser rendering. This host has no live WezTerm and no Chrome, so
  their L2 tests return at once and still count as passed above. Only the tmux tests prove anything.
- **Other operating systems:** no OS-specific, path, filesystem, or process code changed, so macOS and
  Windows are left to the final phase.

### Slow L1 tests (Linux)

The last `darkmatter` run had 82 tests at 5 s or longer: 79 in `darkmatter-lsp`, 2 in `darkmatter-cli`,
and 1 in `darkmatter`. None is in code this phase changed. They are the DMLS and Claudine-bundle group
from the Phase 1 section, where two attempts are already recorded, so no new attempt was made.
`biscuit-terminal` has none.

Claudine's full run marked 3,373 tests slow, but it shared the host with other suites, so those times
are not reliable. No attempt was made on them.

## Phase 3

Both Wave 3 tasks are complete. Log entries in `md` and Claudine now show a highlighted excerpt and a
file name instead of `file:line:column`.

### What changed

- **Entries (Rules 10, 11, 13, 16):** `LogEntry` and `DiagnosticEntry` share one frame. The severity and
  title are bold, the code is italic, and the time is plain. Older messages draw their code spans as
  pills and their web addresses as links; quoted evidence and hints stay as written.
  `DiagnosticEntry` gained `markdown()` and an HTML form.
- **Locations (Rules 11, 12):** every location names only its file. Terminal links are bare `file://`
  addresses. Markdown and HTML links keep the path and `#heading`. JSON still has line and column.
- **Reports (Rules 10–12, 15):** reference and grouped reports have one empty row around each entry, and
  their HTML highlights its code.
- **Claudine:** one function, `delivered_text`, puts one empty row before each delivered entry on every
  route. Classification, duplicate suppression, and stream choice did not change.
- **`biscuit-terminal`:** the HTML body of a `StatusBlock` now wraps.

### Defects found

| Defect | Fix |
| --- | --- |
| The time in a long header wrapped to the left edge | It moves to its own indented row |
| A long message ran off the page in HTML because the block's body never wrapped | `StatusBlock` passes its wrap setting to its body |
| `sequence_containers::sibling_failure_terminates_*` failed in every full run, Phase 2 included. It gave the whole program 5 s, and startup alone could use that | The limit is 30 s, and the fake provider now waits longer than that, so only a real cancellation passes |

### Requirements and their tests

| Requirement | Tests |
| --- | --- |
| Header styles, wrapped headers, plain time, four severities | `user_event_presentation`, `diagnostic_entry` (L1, `darkmatter`) |
| Code pills, links, and quoted data kept as written | `prose_links_and_code_are_drawn_while_quoted_data_stays_literal`, `a_message_draws_its_code_as_a_pill_and_links_only_web_addresses` |
| Excerpts from captured and older sources | `diagnostic_excerpts`, `user_event_occurrences` |
| Code block in Markdown and HTML, carets in plain text | `the_portable_views_hold_a_code_block_and_the_plain_entry_keeps_its_caret` |
| File-only labels; `#heading` only in portable links | `a_heading_anchor_survives_only_in_the_portable_link`, `a_location_names_its_file_and_the_portable_link_keeps_its_heading` |
| Reference rows and inclusion trails with and without links | `an_inclusion_trail_names_files_with_and_without_links` |
| Report spacing and highlighted HTML | `a_report_leaves_one_blank_row_around_each_entry`, `report_html_highlights_its_code` |
| Claudine spacing within and across deliveries | `entries_are_one_blank_line_apart_within_and_across_deliveries`, `live_recovered_warnings` |
| Claudine excerpts and authored places on each route | `authored_site_context`, `dry_run_*`, `launch_refusal_blocks`, `sequence_*`, `error_renderer_corpus` |
| Entries on a real terminal, wide and narrow | `level2_reference_report` (tmux) |

About 80 older test files checked `file:line:column` text. They now check the quoted line and its mark,
so they still prove the exact place.

### Snapshots

Regenerated: 49 snapshots in `claudine`, 11 in `darkmatter`, 1 in `biscuit-terminal`, 15 `md` fixtures,
and the event gallery. The differences are the empty rows, the excerpts, and the file-only locations.
A second `darkmatter` run changed none of them.

### Test scope

- **Bracket 1:** `claudine blast-radius select-tests --base head` chose 200 tests in four filters (42,
  42, 78, and 38). All passed with the expected counts. The list is capped at 200 of 7,040, and
  bracket 2 covers the rest of the three areas.
- **Bracket 2:** the three changed areas in full; see below.
- **Bracket 3:** nothing to add. No package outside those three uses the changed types.

### Gates (Linux)

| Area | `just test` | `just lint` | `just test-l2` |
| --- | --- | --- | --- |
| `darkmatter` | 21,982 passed | passed | 108 passed |
| `claudine` | 18,331 of 18,332 passed; the last passed after its fix | passed | 300 passed |
| `biscuit-terminal` | 4,071 passed | passed | 260 passed |

- **Claudine:** the one failure was `sequence_containers::sibling_failure_terminates_*`, the test in the
  table above. After its fix, all 23 tests in that module pass. The full suite was not run again,
  because only that test changed.
- **tmux tests:** 3 in `md` and 12 in Claudine still expected the old layout. They now check the file
  name, the marked line, and where the highlight starts.
- `just check-tier-coverage` found nothing stranded in `darkmatter` or `claudine`.
- **Not proven here:** WezTerm and browser rendering. This host has neither, so those tests return at
  once and still count as passed. Only the tmux tests prove anything.
- **Other operating systems:** no OS-specific, path, filesystem, or process code changed, so macOS and
  Windows are left to the final phase.

### Slow L1 tests (Linux)

- **`darkmatter`:** 76 tests took 5 s or longer. They are the DMLS and Claudine-bundle group from the
  Phase 1 section, in code this phase did not change. Two attempts are already recorded there, so no
  new attempt was made.
- **`biscuit-terminal`:** none.
- **`claudine`:** 3,021 tests took 5 s or longer in the full run (Phase 2 counted 3,373). They start the
  debug `claudine` program one or more times, and each start takes seconds while 16 tests run
  together. The delay is not in code this phase changed. No attempt was made to shorten individual
  tests, because the shared cost is program startup. Every name is in
  `~/.rusty-biscuit/test-timings/` on the test host. Samples, in the full run and alone:

| Test | Full run | Alone |
| --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | 26.6 s | 17.6 s |
| `dry_run_authored_trails::human_dry_run_and_live_report_locate_the_selected_occurrence` | 8.5 s | 6.3 s |
| `sequence_live_empty_prompt::live_task_reports_the_body_cause::case_1_prompt` | 7.0 s | 4.7 s |

  The largest groups are `sequence_shell_templates` (278), `dry_run_task_turn_writes` (187),
  `sequence_referenced_state` (175), `sequence_grammar_matrix` (125), and
  `dry_run_schema_key_occurrences` (118).
