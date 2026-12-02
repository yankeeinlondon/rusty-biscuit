---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-11-26-markdown-sequence-states/spec.md"
plan: "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1: []
docs_updated_during_phase_1:
    - claudine/features/2026-11-26-markdown-sequence-states/plan.md
docs_created_during_phase_1:
    - claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md
    - claudine/features/2026-11-26-markdown-sequence-states/baseline/capture.sh
    - claudine/features/2026-11-26-markdown-sequence-states/baseline/before/
skills_files_updated_during_phase_1: []
packages:
    - "claudine"
    - "claudine-cli"
    - "darkmatter"
    - "darkmatter-cli"
    - "darkmatter-lsp"
decisions-for-review:
    - |-
      The fleet baseline is stored in the feature folder, under
      `baseline/before/`, with the script that made it
      (`baseline/capture.sh`). The plan allowed either the log or
      "temporary evidence referenced by the log". A temporary folder outside
      the repository would not survive until Phase 5, which reruns the same
      commands and compares. The alternative is to inline everything in this
      log, which would add about 300 KB of JSON and prompt previews to it. If
      the reviewer wants the evidence gone, delete `baseline/` after Phase 5;
      nothing else reads it.
    - |-
      The plan asked for the "ordered task tree, provider selection,
      prompt-source paths, outputs and findings, as exposed by the report".
      The `--dry-run --json` envelope carries only `file`, `outcome`,
      `diagnostics`, and `summary`; a passing fleet has an empty
      `diagnostics` list and shows no tasks. So each fleet also gets a second
      run without `--json`. Its stderr report (`*.report.txt`) holds the
      counts, and its stdout (`*.preview.txt`) holds every task's composed
      prompt in task order. Together these are the ordered task record.
      Providers appear in the JSON only when they are a finding. Phase 5 can
      compare all four files. Adding a task tree to the JSON envelope instead
      would have changed behavior in a baseline-only phase.
    - |-
      Compare the old and new command-line binaries on the same day because
      several research prompts print today's date. This keeps the plan's rule
      to normalize only machine-specific roots and generated IDs. The original
      reports stay available, and a local copy of the old binary supports the
      paired comparison. Allowing expected date substitutions would make the
      comparison possible from the saved reports alone, but would add an
      exception to that rule. If review chooses substitutions, only the
      comparison needs to change.
    - |-
      A YAML document with an executable reference can use the state
      descriptor when exactly one installed host supplies it. The plan
      required using the installed registration because YAML does not
      select a Markdown trigger. With competing descriptors, the editor
      leaves dispatch unchecked. Selecting one based on the target kind
      can be more specific but needs an ownership rule for unkinded YAML
      roots. If review chooses that rule, only YAML descriptor selection
      and its tests need to change.
message-to-agent: |-
    Phase 3 added passive planning and editor parity with the verified
    format 4 descriptor. The focused Claudine and Darkmatter checks and
    Claudine lint passed. The full Claudine suite stopped at the same
    seven prewarm failures as Phase 2. All reproduced in isolation
    because their Markdown fixtures contain executable rows. Migrate
    those fixtures under Phase 4 along with the plan's other executable
    fixtures. Keep the new Markdown state and editor regressions.
source_files_during_phase_2:
    - "claudine/cli/src/commands/compose/mod.rs"
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/sequence.rs"
    - "claudine/cli/src/commands/wrap/sequence/phase1c.rs"
    - "claudine/cli/src/commands/wrap/sequence/task_run.rs"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/control/rows.yaml"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/list_not_runnable/finding/rows.yaml"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/control/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_row_action/finding/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/control/review.md"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/args.txt"
    - "claudine/cli/tests/fixtures/check/codes/markdown_sequence_without_action/finding/review.md"
    - "claudine/cli/tests/fixtures/check/codes/sequence_undefined/control/prompt.md"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/cli/tests/l1/error_guards.rs"
    - "claudine/cli/tests/l1/sequence_list_parity.rs"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_human.snap"
    - "claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap"
    - "claudine/lib/generated/globals.lifecycle.json"
    - "claudine/lib/generated/shipped.json"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/render/mod.rs"
    - "claudine/lib/src/composition/error/render/sequence.rs"
    - "claudine/lib/src/composition/registration/published.rs"
    - "claudine/lib/src/composition/runtime_state.rs"
    - "claudine/lib/src/composition/sequence/caller_values.rs"
    - "claudine/lib/src/composition/sequence/document.rs"
    - "claudine/lib/src/composition/sequence/expr.rs"
    - "claudine/lib/src/composition/sequence/formal.rs"
    - "claudine/lib/src/composition/sequence/grammar.rs"
    - "claudine/lib/src/composition/sequence/mod.rs"
    - "claudine/lib/src/composition/sequence/normalize.rs"
    - "claudine/lib/src/composition/sequence/preflight/check.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs.rs"
    - "claudine/lib/src/composition/sequence/preflight/mod.rs"
    - "claudine/lib/src/composition/sequence/preflight/shape.rs"
    - "claudine/lib/src/composition/sequence/removed.rs"
    - "claudine/lib/src/composition/sequence/source.rs"
    - "claudine/lib/src/composition/sequence/states.rs"
    - "claudine/lib/src/composition/sequence/task/mod.rs"
    - "claudine/lib/src/composition/sequence/task/sequence.rs"
    - "claudine/lib/src/diagnostics/mod.rs"
    - "claudine/lib/src/diagnostics/registry.rs"
    - "claudine/lib/src/diagnostics/registry/codes.rs"
    - "claudine/lib/tests/l1/claudine_schemas.rs"
    - "claudine/lib/tests/l1/claudine_schemas_embedded.rs"
    - "claudine/lib/tests/l1/list_sequence_routes.rs"
    - "claudine/lib/tests/l1/registration_formats.rs"
    - "claudine/lib/tests/l1/registration_inventory.rs"
    - "claudine/lib/tests/l1/sequence_list_parity.rs"
    - "claudine/lib/tests/l1/sequence_schema.rs"
    - "claudine/registration/markdown-sequence-state.yaml"
    - "claudine/registration/sequence-document.yaml"
    - "claudine/registration/sequence.yaml"
    - "darkmatter/cli/src/output/mod.rs"
    - "darkmatter/dmls/tests/l1/expression_call_diagnostics.rs"
    - "darkmatter/lib/generated/shipped.json"
    - "darkmatter/lib/src/config/registration.rs"
    - "darkmatter/lib/src/config/registration/bundle.rs"
    - "darkmatter/lib/src/config/registration/manifest.rs"
    - "darkmatter/lib/src/markdown/compose/collection_blocks/analysis.rs"
    - "darkmatter/lib/src/markdown/compose/context/report.rs"
    - "darkmatter/lib/src/markdown/compose/expression/diagnostics.rs"
    - "darkmatter/lib/src/markdown/compose/report_diagnostics.rs"
    - "darkmatter/lib/src/markdown/lists/mod.rs"
    - "darkmatter/lib/src/markdown/lists/render.rs"
    - "darkmatter/lib/tests/l1/diagnostic_projection.rs"
    - "darkmatter/lib/tests/l1/report_diagnostics.rs"
    - "darkmatter/lib/tests/l1/shared_diagnostics.rs"
    - "darkmatter/schemas/darkmatter-host.yaml"
docs_updated_during_phase_2:
    - "claudine/README.md"
    - "claudine/docs/cli/sequence.md"
    - "claudine/docs/topics/flow-control/lifecycle.md"
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/docs/topics/schemas.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "darkmatter/docs/topics/host-registration.md"
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - ".claude/skills/claudine/SKILL.md"
source_files_during_phase_3:
    - "claudine/cli/src/commands/document_check/mod.rs"
    - "claudine/cli/src/commands/document_check/tasks.rs"
    - "claudine/cli/tests/l1/dry_run_check.rs"
    - "claudine/lib/src/composition/error/mod.rs"
    - "claudine/lib/src/composition/error/site.rs"
    - "claudine/lib/src/composition/mod.rs"
    - "claudine/lib/src/composition/sequence/data.rs"
    - "claudine/lib/src/composition/sequence/formal.rs"
    - "claudine/lib/src/composition/sequence/grammar.rs"
    - "claudine/lib/src/composition/sequence/preflight/check.rs"
    - "claudine/lib/src/composition/sequence/preflight/inputs.rs"
    - "claudine/lib/src/composition/sequence/preflight/mod.rs"
    - "claudine/lib/src/composition/sequence/source.rs"
    - "claudine/lib/src/composition/sequence/states.rs"
    - "claudine/lib/src/composition/sequence/tests.rs"
    - "claudine/lib/tests/l1/list_sequence_routes.rs"
    - "darkmatter/dmls/src/diagnostics/frontmatter.rs"
    - "darkmatter/dmls/src/diagnostics/observed.rs"
    - "darkmatter/dmls/src/diagnostics/yaml_document.rs"
    - "darkmatter/dmls/src/overlay/error_codes.rs"
    - "darkmatter/dmls/src/overlay/event_views.rs"
    - "darkmatter/dmls/src/overlay/hosts.rs"
    - "darkmatter/dmls/src/overlay/mod.rs"
    - "darkmatter/dmls/src/overlay/sequence_states.rs"
    - "darkmatter/dmls/src/overlay/yaml_contract.rs"
    - "darkmatter/dmls/src/overlay/yaml_document.rs"
    - "darkmatter/dmls/src/providers/dsl.rs"
    - "darkmatter/dmls/src/providers/frontmatter.rs"
    - "darkmatter/dmls/src/router.rs"
    - "darkmatter/dmls/src/slot_jobs.rs"
    - "darkmatter/dmls/tests/l1/claudine_schema_discovery.rs"
    - "darkmatter/lib/src/markdown/lists/mod.rs"
    - "darkmatter/lib/src/markdown/lists/reference.rs"
    - "darkmatter/lib/src/markdown/schemas/slots/observe.rs"
    - "darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs"
    - "darkmatter/lib/tests/l1/list_yaml_validation.rs"
docs_updated_during_phase_3:
    - "claudine/docs/topics/flow-control/sequences.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/implementation-log.md"
    - "claudine/features/2026-11-26-markdown-sequence-states/plan.md"
    - "darkmatter/docs/topics/host-registration.md"
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - ".claude/skills/claudine/SKILL.md"
    - ".claude/skills/darkmatter/SKILL.md"
---

# Implementation Log for 2026-11-26-markdown-sequence-states (5 phases)

## Phase 1

Phase 1 sets the baseline. It captures the shipped fleets' dry-run plans
before any change, and maps the fixture corpus that Phase 4 migrates. It
changes no source code, test, schema, doc page, or skill.

### Starting state

- `HEAD f3ca95ceb`. The worktree already held uncommitted edits that are not
  this feature's:
    - `darkmatter/lib/src/markdown/lists/authority.rs`
    - the `2026-11-26-list-documents` docs, log, and reviews
  They come from the list-documents review cycle. The baseline binary was
  built with them, and `baseline/before/revision.txt` records the exact
  dirty set.

### Capture Fleet Plans

- Build:
  `cargo build --locked -p claudine-cli --features test-fixtures --bins`
  (1 min 8 s, exit 0).
- Capture: `baseline/capture.sh <claudine> <claudine-fake-goose> <out>`,
  run from the repository root. The fleets read repository-root `@…`
  references, so the launch directory has to be the checkout. The run is
  otherwise hermetic:
    - `env -i`, with a temporary `HOME`/`USERPROFILE`
    - `PATH` = a stub folder plus `/usr/bin:/bin`. The stub folder holds
      copies of `claudine-fake-goose` named for every provider, so
      selection finds an executable. Nothing launches in a dry run.
    - `NO_COLOR=1`, `CLAUDINE_RENDEZVOUS_REPORT=false`, `PLAYA_DRY_RUN=1`, and
      a private `PLAYA_SPOOL_DIR`
- Each fleet runs twice:
    - `claudine sequence <fleet> --dry-run --json [research_prompt=<value>]`
      writes `*.raw.json`, with stderr in `*.stderr`
    - `claudine sequence <fleet> --dry-run [research_prompt=<value>]` writes
      `*.preview.txt` (stdout) and `*.report.txt` (stderr)
- The `research_prompt` setter is read from each fleet's
  `initialize[0].set.research_prompt` with `md get`. All 22 research fleets
  set it. Exact command lines are in `baseline/before/commands.txt`, and exit
  codes in `status.txt` (`--json`) and `status-human.txt` (human). The two
  agree.
- Normalization: the checkout root becomes `<repo>`, the temporary home
  `<home>`, and the temporary work folder `<work>`. No run IDs appear in
  either output. A second full capture into a scratch folder was
  byte-identical to the first, so a later comparison needs no further
  normalization.
- Coverage: 27 fleets, which is the full `research_sequence_artifacts.rs`
  fleet list (22 `_fleet.md`) plus `biscuit-tui/docs/style-guide/_style-guide.md`,
  `biscuit-terminal/docs/research/{multiplexing,terminals}/_fleet.md`,
  `darkmatter/docs/research/parsing/overview.md`, and
  `biscuit-tui/docs/components/_build.md`. The parsing folder's `_fleet.md`
  is empty and was not run, as the plan says.

#### Baseline results (pre-change)

| Fleet | Exit | Errors / warnings / not run | Previewed | Codes |
| --- | --- | --- | --- | --- |
| research: hooks, local_runners, acp, agent-logging, agent-models, agent-permissions, mcp, memory, model-config, non-interactive-sessions, plugins, resume, signals, skills, slash-commands, subagents, system-prompt, usage (18) | 0 | 0 / 0 / 0 | all (10 each; local_runners 5) | — |
| research: agent-cli | 2 | 20 / 0 / 69 | 10 of 10 | `composition.failed`, `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| research: agent-errors | 2 | 10 / 0 / 40 | 0 of 10 | `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| research: reasoning-level | 2 | 20 / 0 / 60 | 10 of 10 | `composition.failed`, `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| research: steering | 2 | 10 / 0 / 30 | 0 of 10 | `dm.expression.evaluation_failure`, `dm.check.not_checked` |
| biscuit-terminal multiplexing | 2 | 12 / 0 / 23 | 0 of 12 | `composition.failed`, `composition.no_executable`, `dm.check.not_checked` |
| biscuit-terminal terminals | 2 | 32 / 0 / 32 | 32 of 32 | `composition.no_executable`, `composition.provider_unresolved`, `dm.check.not_checked` |
| biscuit-tui components `_build.md` | 2 | 6 / 0 / 6 | 6 of 6 | `composition.no_executable`, `composition.provider_unresolved`, `dm.check.not_checked` |
| biscuit-tui style guide | 2 | 19 / 36 / 18 | 0 of 18 | `composition.no_executable`, `composition.provider_unresolved`, `composition.selection_key_as_data`, `dm.directive.parse_failure`, `dm.check.not_checked` |
| darkmatter parsing `overview.md` | 2 | 4 / 0 / 4 | 4 of 4 | `composition.no_executable`, `composition.provider_unresolved`, `dm.check.not_checked` |

What the baseline shows:

- **The five state-roster fleets fail today with `composition.no_executable`.**
  These are terminals, multiplexing, components, style-guide, and parsing.
  Their rows are state rows with no action, so the current runner refuses
  them. The Markdown-state route in this feature is what makes them
  runnable. Their "after" plans are therefore expected to differ: each row
  should become a run of the document's own prompt.
- **Four research fleets fail today with `dm.expression.evaluation_failure`**
  (agent-cli, agent-errors, reasoning-level, steering). These are
  pre-existing failures in the row prompt `_research.md`, not in sequence
  planning:
    - a lifecycle shell reads `seq.slug` in the
      `claudine.approval.lifecycle-shell` scope, which raises
      `claudine.preflight-unavailable`
    - in agent-cli and reasoning-level there is also `composition.failed`:
      "cannot select a provider from `agent` because it reads `env.AGENT`"

  Phase 5 should see the same codes and counts there. They are outside this
  feature's scope.
- **The other 18 research fleets pass.** Phase 5 must reproduce their
  preview text exactly.

### Map Fixture Coverage

This maps the Phase 4 corpus to the tests that read it, with the outcome
each test asserts. "AB" marks an action-bearing Markdown sequence: one whose
frontmatter `sequence:` rows carry `prompt`/`shell`/`side_effect`/`group`/`task`/`sequence`.
Each AB fixture moves to YAML in Phase 4 and must keep the outcome listed.
Inline counts come from a string-literal heuristic and are approximate.

#### Runnable container example

- `claudine/docs/examples/sequence-containers.md` (AB, `kind: sequence`):
    - `sequence_containers.rs::shipped_container_example_runs_through_the_normal_sequence_command`
      expects exit 0 and stdout `["outer",["inner"],{"lint":"clean"}]`.
    - `sequence_containers.rs::shipped_container_example_corpus_has_parseable_lifecycles`
      walks only `docs/examples/**/*.md` and requires `count > 0`. It needs a
      YAML-aware walk after the move.
    - `claudine_schema_shipped_corpus.rs::example_sequence_containers` expects
      it selected by composition plus sequence-document, schema Valid, and
      the parser to accept it.

#### Review loop

- `claudine/cli/tests/fixtures/frozen_prompts/prompts/review-loop.md` (AB):
    - its only reader is `claudine_schema_shipped_corpus.rs::frozen_cli_review_loop`
    - that test expects `CLAUDINE_AND_SEQUENCE` selected, schema Invalid with
      only `"" "spec" is a required property` (an authored `$schema`
      parameter), and the parser to accept it
    - no CLI test executes it
- `claudine/lib/tests/fixtures/sequence-schema/example-loops-review-loop.md` (AB):
    - `sequence_schema.rs::every_sequence_example_of_the_container_and_loop_specs_is_valid`
      expects it Valid; the harness writes `review-spec.md`
    - `sequence_schema.rs::sequence_schema_fixtures_are_all_named` compares
      file stems

#### Lifecycle traces

These are in `claudine/cli/tests/fixtures/lifecycle_traces/`. Every case
runs as `sequence --claude --yolo`.

- The CLI harness is `claudine/cli/tests/l1/lifecycle_traces.rs`: one
  `scenarios!` row per case. It compares `trace.log` plus the exit code line
  by line with `<id>.trace`, and checks that the `# scenario:`/`# doc:`
  headers match the files.
- The Darkmatter replay is `darkmatter/lib/tests/l1/lifecycle_boundary/replay.rs`.
  It reads only the `.trace` files. The documents are transcribed by hand in
  `mod worlds`, where the `.md` names are labels only.

| Case | Rows | Expected (unchanged after the move) |
| --- | --- | --- |
| `sequence-nested-group` (+ `.step.md`) | prompt `first` → group `checks` (legs `leg-a`/`leg-b`, nested sequences with one shell each) → shell `last` | full init/start/success/finalize trace, leg order a then b, `err none`, exit 0 |
| `cancelled-root-sequence` | shell `interrupt` → shell `later` | `seq:cancelled`/`seq:finalize` `err provider.interrupted`, `later` never runs, exit 130 |
| `cancelled-not-opted-in` | group `checks` (fail_fast; `opted` nested sequence with no handler, `bad` exits 1) → `later` | `opted` completes, `checks:failure`/`seq:failure` `composition.failed`, exit 1 |
| `cancelled-with-handler` | as above, `opted` declares `cancelled` | `opted:cancelled` and finalize `composition.cancelled`, then `composition.failed`, exit 1 |
| `cancelled-without-handler` | `opted` has `cancelled: []` and a nested `inner` | `inner:finalize`/`opted:finalize` `composition.cancelled`, no cancelled events, exit 1 |
| `retry-in-initialize-group-leg` | group leg `initialize` has `retry: 1` → `later` | `leg:initialize` → `leg:failure` `composition.failed` → finalize → `checks:failure` → `seq:failure`, exit 1 |
| `retry-in-initialize-root-sequence` | root `initialize` has `retry: 1`; shell `only` | only `seq:initialize`, exit 1 |

Phase 4 must update these guards too:
- `every_trace_fixture_has_exactly_one_test` accepts only `<id>.md` or
  `<id>.<role>.md|.template`
- each trace's `# doc:` header names the entry file
- `every_recorded_trace_has_a_replay` requires one replay per `.trace` stem

#### Sequence schema corpus and key parity

- `claudine/lib/tests/fixtures/sequence-schema/` holds 28 files; 24 are AB.
  The 4 that are not are the trigger-shape controls `sequence-{absent,null,number,mapping}`,
  which stay Markdown.
- Readers:
    - `sequence_schema.rs` checks trigger selection and Valid/Invalid with
      exact `(pointer, message)` problems
    - `container_schema_recursion.rs` reads the 4 `containers-depth4-*` files
    - `darkmatter/cli/tests/l1/claudine_schema_bundle.rs` reads
      `example-containers-kinds`, `level3-valid`, `group-execution`,
      `root-fail-fast`, `sequence-mapping`, and the depth-4 controls
    - `darkmatter/dmls/tests/l1/claudine_schema_discovery.rs` expects no
      diagnostics on `example-containers-kinds`/`step-data`, and the removed
      keys reported at `/sequence/0/group` and the root
    - AB fixtures: `both-triggers-malformed-with`, `containers-depth4-*` (4),
      `example-containers-*` (5), `example-loops-*` (3), `group-execution`,
      `group-misspelled-max-parallel`, `level{1,2,3}-{valid,invalid}`,
      `level4-invalid`, `root-fail-fast`, `step-data`
- `claudine_schema_shipped_corpus.rs::every_shipped_document_has_one_test`
  inventories `.md` only; it must gain the two moved YAML documents. The
  only AB documents in that corpus are `sequence-containers.md` and
  `review-loop.md`. Every research `_fleet.md` uses a reference, not rows.
- `claudine/lib/tests/fixtures/claudine-schemas/`: only
  `prompt-with-malformed-sequence.md` is AB.
- `claudine/lib/tests/fixtures/schema_keys/sequence.md` (AB) has
  `expected.json` with 8 findings (4 `dm.schema.removed_key`, 2
  `unknown_key`, 2 `near_miss_key`), located by line and column in the
  Markdown file. It has three consumers that compare them exactly:
    - `schema_key_parity.rs::the_embedded_bundle_reports_the_parity_findings_for_lf_and_crlf`
    - `dry_run_schema_key_occurrences.rs::the_cli_reports_the_{direct,nested,referenced}_parity_fixture_findings`
    - dmls `claudine_schema_key_parity.rs::utf{8,16}_{lf,crlf}_publishes_the_runtime_findings`

  A YAML move changes every position, so `expected.json` must be
  regenerated, and the three must still agree with each other.

#### Inline fixtures (CLI L1, `claudine/cli/tests/l1/`)

| Module | Tests with AB docs (approx.) | Assertion class to preserve |
| --- | --- | --- |
| `sequence_containers.rs` | 19 | exit, stdout values, finalize counts, proxy output, no audio |
| `sequence_dry_run_parity.rs` | 1 | live and dry-run report the same code |
| `dry_run_root_independent.rs` | 10 | exit plus JSON codes (`sequence_shape`, `sequence_undefined`, `lifecycle_invalid`, `dm.reference.*`, `dm.shell.failure`) |
| `sequence_cli.rs` | 8 | exit and step/state text |
| `sequence_errors_cli.rs` | 16 | pre-launch refusal: exit plus message |
| `sequence_frozen_graph.rs` | 1 | child order frozen across mid-run edits |
| `sequence_grammar_matrix.rs` | 1 | per-format loop/when/duplicate-key matrix |
| `sequence_groups.rs` | 20 | group outputs, removed-grammar messages |
| `sequence_jit.rs` | 4 | JIT order, dry-run text |
| `sequence_perf.rs` | 1 | `--perf` report |
| `sequence_shell_templates.rs` | 24 | shell approval by position, recorded runs |
| `sequence_sources_cli.rs` | 3 | steps produced; `no_executable`/`missing_properties`/`dm.list.state` |
| `sequence_task_providers.rs` | 23 | per-task provider, `provider_not_installed` |
| `guarded_shell_values.rs` | 2 | recorded runs and argv |
| `task_guards.rs` | 10 | what ran or was published; `unknown_current_member` |
| `preflight_execution_parity.rs` | 1 | approved bytes equal executed bytes |
| `loop_retry_passes.rs` | 3 | per-pass outputs after retry |
| `with_file_provenance.rs` | 2 | relative `with:` paths seen by the stub |
| `dry_run_schema_key_occurrences.rs` | 24 | `dm.schema.*` rows with file:line:col |
| `dry_run_check.rs` (code fixtures) | 29 | JSON codes plus insta snapshots |

That is about 250 AB inline documents in about 200 tests. In the code
fixtures (`cli/tests/fixtures/check/codes/`), only
`sequence_undefined/control/prompt.md` is AB
(`sequence: [{name: summarize, prompt: ./ask.md}]`). It expects no
`composition.sequence_undefined` and exit 0. All other code fixtures are
already `seq.yaml`.

#### Library suites (`claudine/lib/src/composition/sequence/`)

Most Markdown sources here are built with `write_source(…, &[("sequence", json!([...]))], body)`.

| File | AB Markdown docs (approx.) | Assertions |
| --- | --- | --- |
| `tests.rs` | 0 (state-only or references; `markdown_and_sequence_yaml_fields_matrix` renders both forms) | plan equality, `CompositionError` variants |
| `preflight/tests.rs` | 38 | graph shell commands and approvals, `err_for` variants |
| `preflight/tests/check_tree.rs` | 28 (27 tests) | check-tree rows and codes |
| `preflight/tests/scoped_graph.rs` | 16 (11 tests) | scoped graph contents |
| `task/tests.rs` | 7 | task outcomes and outputs |
| `task/container_regressions.rs` | 3 | container outcomes |
| `task/tests/referenced_owner_schema.rs` | 1 | owner schema verdicts |

### Gates

- No source code changed. The phase adds only the log, the capture script,
  and the evidence under `baseline/`. The scope check is recorded below.

### Baseline and fixture audit

- The saved evidence contains the 22 research fleets named by
  `research_sequence_artifacts.rs` and all five additional fleets in the
  plan. Each has a parseable JSON report, human report, prompt preview,
  captured stderr, and matching exit status in both modes. Eighteen fleets
  exited 0 and nine exited 2.
- Rebuilt the CLI and stubs on Linux at `276e10992` with
  `cargo build --color=never --locked -p claudine-cli --features test-fixtures --bins`
  (3 min 15 s, exit 0). Ran `baseline/capture.sh` into a fresh temporary
  directory. Of the 111 files compared, excluding the revision record,
  91 matched byte for byte. The other 20 were prompt previews whose only
  difference was `ctx.today` rendering December 2 in place of December 1.
  The original reports remain the dated record. Phase 5 can use the local
  binary and stub in `target/sequence-states-phase-1/` to replay both versions
  on the same day.
- For the Phase 5 comparison, the spec's compatibility decision applies to
  all five non-research cases in the table. The style guide, multiplexers,
  terminals, and parsing fleets reference whole `kind: sequence` files. The
  components fleet references an unkinded file with a `sequence` key. Their
  current findings are part of the baseline. Use separate state-list fixtures
  to prove the new route.
- The shipped container corpus walker checks that the example contributes a
  root lifecycle and shell commands to preflight. Preserve both assertions
  when moving the executable example to YAML.
- The compatibility exercise uses the normal `sequence --dry-run` CLI with
  shipped documents, the real filesystem and native provider stubs. This is
  an L1 check with F2 coverage of the CLI and document boundary. Phase 1 adds
  no automated test or parser change. The fixture map above identifies the
  existing tests that will prove the migration in Phase 4.

### Linux verification

- Scope was calculated from the worktree with
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`.
  It returned `packages: ["darkmatter"]`, `source_packages: []`, and
  `change_class: "package"`. The plan and log are inputs to two existing
  Darkmatter feature-corpus tests. This requires the Claudine test and lint
  gates plus the two selected Darkmatter tests. Phase 1 changes no package
  code or public symbols.
- `just check-tier-coverage claudine` passed with zero stranded tests.
- `just test` from `claudine/` passed all 16,179 selected tests in 13 min 16 s
  including compilation. Nextest reported 584.455 s for the tests and the
  recipe recorded zero at or above 5 s. The longest test took 4.187 s.
  The shipped fleet graph cases confirmed per-row prompt resolution, and the
  shipped container example checks confirmed the output and preflight graph
  that Phase 4 will preserve.
- The Claudine L1 listing contains 16 existing ignored tests. The CLI
  measurements are `x2_spike_alternative_walks`,
  `compose_emits_first_stderr_byte_within_budget`,
  `perf_compose_empty_partial_meets_target`, `perf_compose_long_prefix_meets_target`,
  `perf_enter_compose_partial_meets_target`, `perf_inline_compose_empty_partial_meets_target`,
  `bench_raw_darkmatter_compose_passes`, `bench_request_topology_probe_and_reuse`,
  `bench_resolve_and_prepare_step_by_step`, and
  `bench_system_prompt_resolution_cold_and_warm`. The library measurements are
  `pipeline_spike_a4_group_step`, `pipeline_spike_c1_group_leg_state`,
  `pipeline_spike_c3_container_snapshots`, `pipeline_spike_c6_prewarm_batch`,
  and `pipeline_spike_c7_literal_hint_prediction`. `child_reports_its_lookup`
  is invoked as a subprocess fixture by the lookup tests.
- `just lint` from `claudine/` passed. Its transport guard selected 15 tests,
  all passed below 5 s. The lifecycle documentation check and Clippy passed.
- Ran `just _test darkmatter --features effects-instrumentation,work-counters --test l1`
  from `darkmatter/` with `BISCUIT_TEST_NARROW` set to the resolved plan's
  exact filter. Both selected tests passed. The other 7,249 cases were
  excluded by the scope of this run.
  - `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively::claudine_features`
    parsed the Claudine feature corpus's inline schemas in 0.072 s.
  - `shipped_schema_corpus::shipped_markdown_named_type_references_resolve::claudine_features`
    resolved the corpus's named-type references in 0.062 s.
- `md get` read back every Phase 1 metadata field and the log's handoff
  and review decisions. Both Phase 1 plan items are checked off.

## Phase 2

### Verification design

- Typed refusal contract (L1, F2 across the CLI): extend the code fixture
  matrix with plain and JSON pairs for a row with an authored action, a
  sequence without a prompt source, and a dispatched list. Check the
  registered detail shapes and authored sites in the Rust projections.
- Markdown schema (L1, F2 across the shipped schema): compare Markdown
  rows with YAML task rows through the embedded schema and the normal
  sequence command. Exercise string shorthand, named mappings, empty
  lists, missing and null values, native wrong types, and quoted strings.
- Source planning (L1, F2 across filesystem loaders): use public planning
  controls for strict authored names versus foreign names and scalar
  coercion, whole lists, whole executable wrappers, explicit selections,
  and computed rows. Exercise null and malformed rows, forbidden keys on
  rows and templates, and source positions. Use the existing loader
  coverage for duplicate keys and trailing invalid data.
- Sequence execution (L1, F2 across the CLI and provider process): run
  direct and YAML-called Markdown sequences with the existing fake
  provider in each action mode. Compare outputs, inherited and isolated
  inputs, initialization order, and the absence of unintended launches.
  Use the same fixtures to prove whole-list consumption and refusal.

The three diagnostic fixture pairs passed in plain and JSON, and the
registration tests verified that the published format 4 descriptor matches
the catalog and that format 3 still loads without it. The schema generator
updated the Darkmatter and Claudine shipped definitions and Claudine's
lifecycle artifact. Splitting the state schema exposed a dependency on the
Markdown trigger for executable key advice and retired task fields. Both
runtime catalogs now use the whole-YAML sequence kind as their source.

The shipped Markdown state-schema test passed with open mappings, string
shorthand, explicit empty rows, a quoted numeric name, and rejected native
numbers in both the source and row positions. The YAML key-advice catalog
still uses the executable task and group definitions.

The called inline acceptance test found that passing a prepared `prompt`
into row composition could erase its `seq` reads before the row existed.
The runner now carries the authored Markdown and layers the caller inputs
over it for each row. Both inline tests supply provider write-back
fixtures and check the second write after two independent launches.

### Targeted verification

The final Claudine slice passed all 60 selected L1 tests. The longest
selected test took 1.573 seconds.

- Typed codes, nullable details and authored sites were checked by the
  `dry_run_check::codes` finding and control cases for
  `markdown_row_action`, `markdown_sequence_without_action` and
  `list_not_runnable`. The JSON finding also checks the numeric row and
  name. The corresponding terminal snapshots check the fix and location.
  `error_guards::production_sources_pass_every_scan_backed_guard` passed
  after the new variants were added to its diagnostic detail corpus.
- Shipped schema and metadata were checked by
  `sequence_schema::shipped_markdown_state_schema_accepts_open_rows_and_keeps_native_types`,
  `registration_formats::registration_formats_setup_in_a_fresh_home_writes_format_3_and_keeps_it`,
  and `registration_formats::registration_formats_explicit_publication_installs_format_4_with_the_sequence_list_kind`.
- Public plan and graph controls were
  `markdown_state_sources_keep_foreign_naming_and_reject_projected_actions`,
  `markdown_state_keys_are_checked_before_template_values`,
  `yaml_dispatch_refuses_a_whole_list_and_markdown_can_read_it`,
  `markdown_compatibility_preserves_yaml_task_templates_without_an_owner_action`,
  `markdown_sequence_calls_share_one_preflight_action`,
  `yaml_dispatch_checks_the_resolved_list_kind_before_each_action_shape`,
  and `direct_list_dispatch_reports_its_kind_before_row_structure`
  in `list_sequence_routes`. The existing `sequence_list_parity` module
  also verified renderer compatibility, slot approval, and recovery with
  original source rows.
- Fake-provider execution was checked by
  `direct_markdown_sequence_runs_a_null_prompt_as_compose`,
  `direct_markdown_sequence_runs_its_inline_prompt`,
  `yaml_prompt_call_runs_a_markdown_sequence_with_filtered_caller_inputs`,
  and `yaml_sequence_call_runs_an_inline_markdown_sequence_after_its_initialize`
  in the CLI's `sequence_list_parity` module. They check composed prompt
  text, two successive inline writes, one child initialization and one
  nested output array. The prompt-call test also checks that a parent's
  runtime write to an isolated key does not reach the child.
- Lifecycle timing was checked by
  `markdown_row_action_precedes_initialize_and_provider_launch` and
  `markdown_expression_row_refusal_reaches_blocked_after_initialize` in the
  same module. The latter reads `err.detail.row` and `err.detail.property`
  through the handler and checks the absence of a start event or launch.
- `just check-tier-coverage claudine` passed with zero stranded tests.
  The standalone graph-routing test now uses a detached fixture to
  remove its dependency on repository configuration.
- The separate `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles`
  slice passed all 23 tests, including the inventory guard. The initial
  focused slice passed 60 tests, for 83 targeted passes in total.
- Root `just shipped-schemas` regenerated both shipped bundles and the
  Claudine lifecycle artifact. Claudine-area `just lint` passed.

### Full suite

The scope calculator returned `change_class: package` with packages
`claudine`, `claudine-cli`, `darkmatter`, `darkmatter-cli`,
`darkmatter-lsp`, `test-toolkit`, and `simplified-schema`. The required
`just test` selected 16,197 L1 tests and stopped after 798. It recorded
791 passes, seven failures, 16 tier exclusions, and no tests at or above
five seconds. Fail-fast left 15,399 selected tests unrun.

Each failure also reproduced alone with `composition.markdown_row_action`
at the fixture's first executable key. These tests load executable rows
from `seq.md` and require the executable fixture migration scheduled in
Phase 4. The affected tests in
`composition::lifecycle::prewarm::sequence::tests` were:

- `container_events_are_collected_with_their_lexical_frontmatter`
- `nested_container_submissions_share_the_sequence_frontmatter`
- `task_stacks_resolve_with_the_tasks_captured_inputs`
- `a_disabled_handle_walks_nothing`
- `every_early_phrase_of_three_prompts_is_queued_before_any_step_runs`
- `task_stacks_use_task_playback_and_prompt_lifecycles_use_the_user_configuration`
- `task_inputs_unresolved_values_and_captures_are_left_late`

The full test gate exited 100. Phase 2 implementation is recorded in the
plan, and its full verification remains incomplete. The dependent-package
sweep requires a green primary suite and was skipped. Linux verification
reused the existing platform-neutral reference and file identity helpers.
The broader input matrix and editor parity are Phase 3 work.

## Phase 3

The worktree already contained the Phase 2 implementation. Phase 3 tracks its
edits relative to that starting state. The behavior-to-test map starts with
public API regressions for passive row identity, retained authored findings
during deferral, and expression inputs replaced by `initialize`. The editor
tests exercise the LSP protocol with the shipped schema and lifecycle members
installed in a format 4 registration. The input matrix uses public planning
and whole-YAML validation in process. These are L1 tests. The CLI and language
server checks cross the invocation and registration boundary with the real
consumers.

### Verification map

- Passive row identity, authored order, and matching live detail and source
  use `passive_inline_action_errors_share_one_authored_row` and
  `markdown_state_actions_each_report_once_and_keep_the_valid_sibling_preview`.
  The latter uses the CLI's JSON report and verifies the exit status and
  inert initializer. The existing dry-run snapshots cover the three
  registered codes on their separate CLI routes.
- `passive_keeps_authored_findings_when_a_list_template_defers` and
  `passive_formal_list_preserves_template_and_row_refusals` cover
  independent findings on a whole list, including null and malformed
  action values. `passive_root_expression_waits_for_initialize_set`,
  `passive_initializer_file_reference_defers_without_writing`, and
  `passive_shell_source_is_inert` exercise the unavailable inputs.
  `markdown_expression_row_refusal_reaches_blocked_after_initialize`
  covers the live lifecycle route, including the absence of launches.
- The editor's `markdown_states_*` tests exercise the real language
  server with shipped registration files and a verified format 4
  manifest. They cover inline rows, YAML dispatch, raw selectors,
  state and YAML task completion, lifecycle codes and typed detail,
  source and owner ranges, and re-observation of a changed unsaved
  buffer. `dmls_has_no_claudine_dependency` verifies the crate boundary.
- `markdown_state_source_shape_matrix_uses_public_planning` covers
  omitted, null, scalar, mapping, mixed-invalid, all-invalid, and empty
  sequence values. The same test covers absent and null action markers,
  malformed and empty prompt declarations, prologue-only input, and
  explicit state null blocking a template default. The foreign name
  and selected rows cases are in `list_sequence_routes`.
  `an_empty_shell_result_is_a_valid_zero_row_plan` covers the empty
  shell control through the public resolver's runner boundary.
- Claudine's `loader_matrix` and duplicate-key cases own library loader
  admission for YAML, Markdown, JSON/JSON5, and JSONL/NDJSON. Darkmatter's
  `the_builtin_list_loader_admits_one_yaml_document_and_preserves_null`
  covers the distinct whole-YAML admission boundary.
  `list_declarations_keep_absent_and_empty_mappings_distinct_from_null`
  and the existing `list_yaml_validation` cases cover declared shapes,
  missing and null rows, the explicit empty list, and malformed members.

The changed input reads keep native YAML null in the parsed value and
check mapping and array shapes before traversing them. The editor only
projects observations of documents that its parsers admit. A failed parse
has no typed row observation. JSON/JSON5 and line-delimited observations
also check authored member counts before accepting a JSON map because
conversion would collapse duplicate keys. The focused Claudine run
passed all 67 tests. The first Darkmatter run passed all 29 tests.

### Package gates

The requested affected-scope command reported `change_class: package`
and packages `claudine`, `claudine-cli`, `darkmatter`,
`darkmatter-cli`, `darkmatter-lsp`, `test-toolkit`, and
`simplified-schema`. The command evaluated the entire worktree,
including the Phase 2 changes already present at the start.

Claudine's full `just test` exited 100. It ran 798 of 16,206 selected
tests, with 791 passes and seven failures before nextest stopped.
No test that ran reached 5 seconds. Nextest left 15,408 tests unrun
after the failures and excluded 16 tests in the canonical L1 scope.
All seven failures reproduced individually with `just test-slice`
and the exact test name. Each fixture writes an executable action into
a Markdown state row, which the Phase 2 admission rejects before the
prewarm assertions can run. These are the same failures reported in
the Phase 2 handoff. Phase 4 owns the executable fixture migration.

Within `composition::lifecycle::prewarm::sequence::tests`, the
failing tests were

- `a_disabled_handle_walks_nothing`
- `container_events_are_collected_with_their_lexical_frontmatter`
- `every_early_phrase_of_three_prompts_is_queued_before_any_step_runs`
- `nested_container_submissions_share_the_sequence_frontmatter`
- `task_stacks_resolve_with_the_tasks_captured_inputs`
- `task_stacks_use_task_playback_and_prompt_lifecycles_use_the_user_configuration`
- `task_inputs_unresolved_values_and_captures_are_left_late`

The affected Rust source files are enumerated in this document's
`source_files_during_phase_3` metadata. The spec needed no frontmatter
changes. Implementation verification runs on Linux. The changes reuse
the existing guarded file resolution, portable path identities, and
headless protocol fixtures. They add no native OS APIs or process paths.

### Final focused results

- Claudine's final focused slice passed 67 tests. The added
  `passive_yaml_call_retains_the_markdown_rows_and_their_authored_ordinals`
  passed separately through a YAML task calling a Markdown sequence.
  The boxed-error adjustment in the matrix test passed an exact rerun.
- Darkmatter's final focused slice passed 51 tests, including
  `markdown_states_projects_a_literal_map_action_at_the_operator`.
  It confirmed the projected key points to the Markdown operator and
  keeps the original data row as related information. The slice also
  passed the existing list editor and lifecycle error regressions.
- Claudine's `just lint` passed after the matrix test adjustment.
  All 15 diagnostic transport guards passed within that recipe.
- The downstream package sweep requires successful direct-package
  gates. The full Claudine test failure prevented that sweep.
  The targeted checks for the directly changed Darkmatter packages ran.
- `just check-tier-coverage claudine darkmatter` passed for both
  areas with zero stranded tests.

Phase 3's three implementation tasks are checked in the plan. The
required full Linux test gate remains blocked by the executable
fixture migration. The feature cannot be reported as passing that
gate.

## Phase 4

- Migrate executable fixtures through the same public boundaries their assertions cover. The subprocess traces and container example exercise Claudine's normal entry point with authored files (L1, F2 for the CLI/filesystem contract). Darkmatter independently replays the trace expectations (L1, F1 for the lifecycle policy with scripted host outcomes).
- Preserve the TTS prewarm assertions on early candidates, before-launch ordering, no-launch rejection, and provider settings. The existing L1 subprocess tests use the original prompts and recorder with the executable sequence moved to YAML (F2 for CLI orchestration, F1 for synthesized provider behavior).
- Keep executable schema, key-location, and dispatch assertions on the YAML contract through the installed-schema consumers and Claudine CLI. Keep state authoring, Markdown trigger selection, and early refusals on the Markdown contract. No input reader changes are planned in this phase. The existing input robustness matrices remain in force.
