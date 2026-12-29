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
message-to-agent: |-
    For the Phase 2 agent:

    - Styled `md render` pages now have two-column side margins, so a fixture that expects text at
      column 0, or a full-width body, needs `style.margin=0` or a budget four columns narrower. The
      library's `DarkmatterPage` still starts at zero margins.
    - `ResolvedOutput::page_terminal()` (`cli/src/output/mod.rs`) gives the terminal a page renders
      with, already pinned to plain when the profile degrades.
    - The code-block default is `Same`. Use `CodeBlockMode::Inverse` in a test that needs a panel that
      differs from the page.
    - tmux panes from the test harness export `FORCE_COLOR`, which outranks `NO_COLOR`. Clear it in a
      no-color row.
    - Still describing `inverse` as the default, for Phase 5: `docs/rendering/{code-highlighting,style}.md`,
      `docs/topics/layouts-and-style.md`, `docs/cli/render.md`, `docs/darkmatter-rendering-pipeline.md`.
      `docs/cli/render.md` also needs the default margins. The `docs/cli/index.md` help sample is current.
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
