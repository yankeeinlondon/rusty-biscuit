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
packages: []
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
message-to-agent: |-
    Phase 1 is the fleet baseline and fixture inventory. Phase 2 can begin
    with Register Sequence Errors and Define State Schema. Preserve the
    whole-reference route for all captured fleets. The four non-research
    kind: sequence rosters and the unkinded components.yaml wrapper fall
    under the spec's compatibility rule. Phase 5 should run the saved
    pre-change binary and the new binary on the same day because some prompt
    previews render ctx.today. The local copies of claudine and
    claudine-fake-goose are in target/sequence-states-phase-1/. Pass a fresh
    absolute output directory to baseline/capture.sh for each capture because
    it appends exit records.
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
