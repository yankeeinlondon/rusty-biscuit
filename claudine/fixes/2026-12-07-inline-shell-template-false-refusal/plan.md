---
kind: plan
total-phases: 3
created: 2026-12-06
status: planned
phase: 4
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/tests/group_freshness.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
source_files_during_phase_2:
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/loop_break.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/os/build-hosts.md
source_files_during_phase_3: []
docs_updated_during_phase_3:
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - claudine/README.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
packages:
    - claudine
    - claudine-cli
source-code:
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/tests/group_freshness.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/loop_break.rs
documentation:
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - claudine/README.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/os/build-hosts.md
completed-phase: 3
implemented: true
---

# Fix sequence shell template schema lookup

## Summary and Definition of Done

Claudine types a shell placeholder from its owning sequence document in live
preflight, dry-run analysis, and the nested approval reread. The reproduction’s
inner template has the declared `file` shape on every pass. Running the
reproduction with `--yolo` succeeds and prints `first` followed by `inner` with
the absolute input path. A saved `file` rule also succeeds, a broad `string`
rule records the same `file` shape, and exact approval alone cannot cover the
later template. The cross-platform CLI tests verify the order and argument
boundaries with a native recorder.

The reread refuses newly authored templates and unchanged templates whose
current declaration produces an unapproved shape. The refusal reaches
`err.code == 'shell/failed'` and `err.detail.reason == 'approval_closed'`
before the container starts or dispatches a child. Task membership and order
stay frozen. A valid dry run reports success with no shell execution. The
implementation log contains the source trace, before-and-after regression
results, and the results of `just test` and `just lint` in `claudine/`.

[Functional specification](./spec.md)

## Phase 1 — Pin the approval behavior

### Necessary Rules

1. **Use the lexical sequence owner.** Add a `shell_schema_owner: Option<PathBuf>`
   to `Loader` and a documented, `#[doc(hidden)] pub` field of the same name
   on `PreflightTask` in `preflight/shape.rs`. The field carries the canonical
   path of the sequence document that supplies the shell declaration across
   rereads. Initialize it in both `Loader` constructors. Set it at the
   `plan.document_scope` transition in `walk_plan_inner`, the whole-document
   branch of `load_sequence_with` at the `frontmatter.is_some()` boundary,
   and the entered Markdown document in `load_markdown_sequence`. Save and
   restore it around each nested walk. Retain it through inline sequences and
   inline groups. `Loader::owner` also follows the path used for prepared
   values and can switch to a data path in `load_sequence_with`, so reusing it
   for schema identity would couple typing to value propagation. The old
   `owner_schema` checks `origin == source_path && owner == source_path`,
   which explains why the root walk and outer reread lose the declaration
   that the inner reread finds.
2. **Keep data-list and standalone-task boundaries explicit.** A selected or
   rendered list supplies rows under the enclosing sequence’s declaration.
   Its row schema stays with list rendering and admission. An external
   `kind: task`, group file, or named group catalog entry has untyped shell
   sites unless it enters a whole sequence document. Clear the shell owner
   around the recursive call in `load_external_task` and the file/catalog
   branch of `load_group_unrecorded`, then restore it even on an error.
   Inline containers inherit whichever shell scope is active there. The
   evidence is `source::plan_referenced`’s use of `SequenceDocumentScope` for
   whole documents, `load_sequence_with`’s distinction between whole documents
   and data rows, and `AuthoredTask::sequence_row`’s separate data address.
   The existing task/group fallback is documented on `Loader::owner_schema`.
3. **Restore provenance at the existing reread boundaries.** Store the
   lexical owner when `load_task` constructs `PreflightTask`. Restore it
   alongside `caller_owner` in `restore_task_owner`, used by
   `prepare_nested_sequence`, `prepare_nested_group`, and
   `prepare_deferred_target`. A whole-document proxy seeds from the target
   through `Loader::new` and the whole-document transition. In
   `task/sequence.rs::run_container_proxy`, set the synthetic sequence task’s
   field to the canonical target path when it becomes a whole-document task.
   The only other `PreflightTask` literal is the external-task stub in
   `claudine/cli/src/commands/wrap/sequence/task_run/tests.rs`; give it `None`.
   The destructuring in `task_run.rs` uses `..`. Root retry already enters
   `reread_preflight_graph_with_invocation`. The Markdown branch continues
   through `prepare_markdown_call` with its existing body and dynamic-list
   behavior. Whole Markdown documents use the same lookup on the graph walk,
   and their inline descendants use the existing nested reread.
4. **Load authored types through the existing resolver.** Replace
   `source_schema` with a walk-local `owner_schemas` map keyed by the canonical
   owner path. Store an optional `Arc<EffectiveSchema>` and the paths observed
   for freshness per entry. Read the root or current reread source from
   `Loader::source`. For owners already reached, reuse the walk’s captured
   `ReferencedDocument` parse through `entered_document`, using a direct
   canonical-key lookup on `Loader::documents`. Use
   `ReferencedDocument::markdown_source` for stored Markdown and
   `source::whole_document_source` for a data mapping. An active owner
   restored outside the current walk’s captured files comes from
   `NestedSources::load`, which rereads the file and reuses an unchanged
   parse.
   Set the bodyless YAML projection’s Markdown source to `ComposeSource::File`
   on the schema lookup view so Darkmatter has the declaring file for local
   named types and diagnostics. Use `source_context_for(owner)` and its file
   resolution context, with `file_resolution_context.for_source(owner)` for
   callers without an invocation. `DarkmatterSchemas::base_dir_for` uses the
   Markdown source or that context’s directory, and `load_authored_schema_types`
   is the existing passive authored-only loader used by
   `composition/preflight.rs::resolve_graph_shell_approvals`. Pass `None` for
   the fallback directory and default caller input records. Keep the scalar
   fallback for absent or unresolved declarations and leave error reporting
   for schema load failures with the document’s existing admission path.
5. **Keep one scope for projection and guard narrowing.** Change
   `owner_schema` to take `&mut self` alone and return
   `Option<Arc<EffectiveSchema>>`. Use it at both current callers,
   `prepare_site` and the guard path in `record_prompt_reference`, passing
   `schema.as_deref()` to `DeclaredTypes::for_schema`. Keep the site’s authored
   origin, error location, resolution context, and eligible guard unchanged.
   `prepare_container_events` in `preflight/containers.rs` and
   `collect_lifecycle_shell` already use `prepare_site` for shell and
   whole-value set captures, and `check_sequence_tree` drives the same
   `Loader::walk_plan`. Inline `$schema` stays in `prepared_task_schema` and
   `TaskExecution::judge_inline_check` for admission and isolation. Preserve
   `PreparedInterpolation` reuse, host globals, and Darkmatter’s guard scope.
6. **Refresh at the scope’s existing boundary.** Prepare each owner’s schema
   at most once per walk, including absent and failed lookups. Each live
   reread starts a new `Loader`, so it reads the current declaration and schema
   dependencies. Keep `NestedSources`’ document/inline-check memo and the dry
   run’s `PassiveSession` observations and Darkmatter preparation memo. For
   the group fast path, record the owning file and the schema files read by
   that projection in the existing `authored_sources` and `capture_log`.
   Use `simplified_schema::resolve::buffers::recording` around the passive
   loader to capture the bytes actually used, including transitive imports.
   Use the union of the recorded paths and `EffectiveSchema::dependencies()`.
   Store recorded text as bytes in `authored_sources`. A dependency lacking
   observed bytes during a live walk gets `None`, which forces a reread
   through `sources_unchanged`. Reuse the dry run’s existing shared
   observations for passive reads. Keep the captured
   owner and dependency paths in the walk memo and append them on each use so
   every consuming group gets them even after a memo hit. Use the existing
   per-group deduplication in `load_group`. This preserves
   `run_group_container`’s fast path and catches a schema-only edit even
   when every sequence and group source is unchanged. The spec’s reproduction
   and the source trace settle the cause. No spike or broader timing run is
   needed. Existing scaling and group freshness tests cover the work boundary.
7. **Keep the approval contract and execution order.** `prepare_site` keeps
   static `TaskPosition` and emits `TemplateRequired` for later placeholder
   commands, including later tasks following a skipped step. Saved rules
   still cover candidates through Darkmatter’s policy matcher. The run
   records the candidate shape, and `ShellCandidate::authorized_by` checks
   exact texts only for `AnyMode` and exact shape membership for templates.
   Preserve the authored, approval, and prompt-target checks in
   `verify_nested_graph`, the blacklist and exclusions, the frozen task
   list, and the existing fill checks. Keep the registered
   `darkmatter/user-events/shell/failed/event.md` contract and template.
   `system_facts.rs` already projects `SequenceShellResolution`’s
   `approval_closed` flag, so DMLS, the catalog, and event text need no edit.
8. **Keep the input and testing boundaries.** The production change selects
   an existing schema projection using existing file and schema loaders. It
   changes no format parser, deserializer, or field validator, so the Input
   Robustness Matrix does not apply. Test schema lookup and freshness with
   valid declarations and real temporary files. Use `biscuit_file` path
   helpers and the existing L1 fixture builders. Keep parent-to-child state
   layers, isolation, originating file values, shipped prompts, and saved
   policy syntax as specified. The behavior correction needs no new crate
   dependency or CI cell.

### Wave 1

The four tasks own distinct test files. Prepare them concurrently and run the
baseline slices after they converge. All sessions are non-interactive.

- [x] **Graph shape regressions**
  - Extend `preflight/tests/prepared_shell_values.rs` and reuse its `write`,
    `load`, and `graph` helpers. Use a root with `input: string(required)` and
    a real input file supplied as an absolute fixture value. Put the later
    command in an inline list in `sub/nested.yaml`, whose `$schema`
    declares `input: file(required)`. Add the same case with
    `$schema: ./files.schema.yaml` and a `kind: schema` file under `sub/` to
    prove the owner’s resolution context. Add `when: input` to the shell
    leaf in this case to exercise the guarded lookup.
  - Compare the matching authored `ShellCandidate` from the initial live
    graph, the outer `prepare_nested_sequence` reread, and the inner reread.
    Use each frozen `PreflightAction::Sequence`, the live graph’s
    `nested_sources()`, an `EffectiveState` with the supplied absolute
    input, and the recorded placement. Use the frozen inline task from the
    outer sequence’s steps for the inner reread. Assert `TemplateRequired`,
    the placeholder’s `typing.approval.text() == "file"`, equality of
    `shape()`, and authorization of the reread candidates under the initial
    approved set. Cover a `when: "false"` predecessor, the `success` shell
    on an empty inline container, and an inline group leg using
    `prepare_nested_group` as its reread.
  - Compare the inline list to the same later task extracted into a whole
    sequence file with the same governing schema. For the data-selection
    control, use `sequence: ./rows.yaml -> rows` within the `file` owner, and
    place `$schema: {input: 'string(required)'}` beside `rows:` in that file.
    Assert the owner’s `file` shape. For the standalone control, reference a
    `kind: task` file under the same owner and assert the fallback `string`
    shape for the same command text.
  - Use `resolve_graph_shell_approvals` with the in-process permissions
    helper used by `preflight/tests.rs`’s `approve` fixture. Assert that the
    broad `string` rule accepts the candidate and records its `file` shape,
    and that a policy containing the exact first command and the exact
    current inner command refuses the later template before any task runs.
    Name the primary comparison `shell_schema_owner_initial_and_reread_agree`
    and use the same `shell_schema_owner_` prefix for the other tests.

- [x] **Dry-run shape regression**
  - Extend `preflight/tests/check_tree.rs` using its `check` helper and the
    same two-file shape and authored absolute input. Expose the walked
    candidates only under `#[cfg(test)]` as `pub(super) template_candidates`
    on `SequenceCheck` in `preflight/check.rs`. Initialize the field in
    `finish` and move the loader’s candidates into it at the end of
    `check_sequence_tree`. Assert no root or task failures and a `file` hole
    at the authored site. Name the test
    `shell_schema_owner_dry_run_uses_the_document_declaration`.

- [x] **Native recorder regressions**
  - Extend `claudine/cli/tests/l1/sequence_shell_templates.rs` using its
    existing `Sequence` fixture, which wraps `CliProcessFixture`, installs the
    native `argv-recorder`, and reads ordered argument records. Use the spec’s
    two-file graph with `argv-recorder first` and
    `argv-recorder inner {{ input }}`. Create `input with space.md` in the
    fixture workspace and pass `input=input with space.md` as a single CLI
    argument. Run separate fixture instances for `--yolo` and for the saved
    `exact argv-recorder first` plus `template argv-recorder inner {{ file }}`
    policy without `--yolo`. Spawn via `sequence.fixture.command()` with
    `ARGV_RECORDER_FILE`, as in `Sequence::run_env`, and keep the subprocess
    output for the exit code and JSON assertions.
  - Assert status code `0` and exactly `["first"]`, then `["inner", path]`.
    Check the path argument is absolute and compare it to the fixture file
    with `biscuit_file::canonicalize_simplified`. Let the two-element vector
    prove that spaces survived. Use the same fixture shape in a third test
    with `--dry-run --json`, asserting `outcome: success`, zero errors and
    warnings, two `dm.check.not_checked` shell findings, and an empty recorder.
    Name these tests `shell_schema_owner_yolo`, `shell_schema_owner_saved_file`,
    and `shell_schema_owner_passive_cli`.

- [x] **Closed approval regressions**
  - Add the runtime refusal cases to `task/tests/referenced_owner_schema.rs`.
    Use `Fixture::build` to freeze the graph, then `execute_step(0, …)` with
    a test `TaskShellRunner` that rewrites the file synchronously before
    returning success. Use `execute_step(1, …)` with the `Recorder` and
    `FakeTaskShell` with the same runtime. Run fresh fixtures for changed
    authored command text and unchanged text with `file(required)` changed
    to `string(required)`. Use an absolute input value that satisfies both
    declarations. Put an `info` sentinel in the affected container’s
    `start` event and assert it is absent from the recorder. Read the failed
    `TaskOutcome`’s `error.info.to_value()` and assert `code == "shell/failed"`
    and `detail.reason == "approval_closed"`, with no inner runner call or
    committed output.
  - Extend `task/tests/group_freshness.rs` for the same schema-only rewrite
    through a standalone schema file. Put an inline group with a template
    and `start` sentinel directly after the rewriting task in the root
    sequence. Put a different command using the same hole in the root’s
    `success` event to prime the schema memo before the group walk. Reuse that
    module’s `RewritingShell`. Assert the schema file is recorded in the
    group’s sources, the group’s own YAML is unchanged, and the changed
    schema produces the same refusal before `start` or any leg. Name this
    test `shell_schema_owner_group_schema_edit_is_refused` and use the same
    `shell_schema_owner_` prefix for the sequence refusals.

### Baseline checkpoint

- [x] **Capture failing baseline**
  - From `claudine/`, run `just test-slice` once per baseline row below,
    passing `'test(/::<name>$/)'` with the row’s test name substituted. Run
    the slices sequentially before the production correction so the recipe’s
    fail-fast behavior cannot skip a baseline assertion. Record the worktree
    HEAD, test names, and observed assertions in `./implementation-log.md`.
    Establish the cause of fixture or build failures before treating them as
    defect evidence.

    | Test | Expected baseline |
    | --- | --- |
    | `shell_schema_owner_initial_and_reread_agree` | Initial discovery has `string` where the test expects `file`. |
    | `shell_schema_owner_dry_run_uses_the_document_declaration` | The passive walk’s hole has `string`. |
    | `shell_schema_owner_yolo` | Live execution refuses during reread. |
    | `shell_schema_owner_saved_file` | The typed rule fails in preflight. |
    | `shell_schema_owner_passive_cli` | The CLI reports success and records no commands. |
    | `shell_schema_owner_group_schema_edit_is_refused` | The schema dependency is absent from group freshness tracking. |

## Phase 2 — Correct owner lookup and freshness

- [x] **Thread schema ownership**
  - Implement Rules 1–5 in `preflight/mod.rs`, `preflight/shape.rs`,
    `task/sequence.rs`, and the CLI task stub. Keep each ownership swap paired
    with restoration before returning a result. For a test-only legacy
    stack restore, set the active owner from the task field at
    `preflight/runtime_fixture.rs::RuntimeFixture::restore` before
    `collect_lifecycle_shell` and restore the previous scope before returning.
  - Use the existing parsed source and owning context at the shared lookup.
    Update the comments on `Loader`, `owner_schema`, and lookup callers that
    describe the old scan-root restriction. Retain the candidate and command
    source locations.

- [x] **Track schema freshness**
  - Implement Rule 6 in `preflight/mod.rs` using the existing captured-source
    and group-scoped lists. Document `PreflightGraph::sources_unchanged` and
    `PreflightGroup::sources` to include schema dependencies. Keep checks at
    the existing `Start` boundary in `task/group.rs` and `task/sequence.rs`.
  - Run the same focused slice from Phase 1. All new shape, policy, reread,
    frozen-runner, and native recorder assertions must pass. Run the existing
    `group_freshness`, `scaling_tests`, `prepared_shell_values_tests`,
    `scope_site_conformance`, `sequence_containers`, and
    `sequence_shell_templates` tests with the final suite. These cover
    data parsing reuse, fixed bytes, typed sites, refusal and retry, and the
    group fast path.

## Phase 3 — Document and verify the fix

### Wave 2

- [x] **Document approval scope**
  - In `claudine/docs/topics/pre-flight-checks.md` under **Sequence Execution**,
    show a root with a first task and `sequence: ./nested.yaml`, then the
    referenced document’s `$schema` and an inline `echo inner {{ input }}`
    task. Show `template echo inner {{ file }}` and explain that a broad
    `template echo inner {{ string }}` rule records the same `file` shape.
    Explain the enclosing declaration for inline tasks and events, the
    admission role of an inline `$schema`, and the deny-only reread.
  - Update the group freshness paragraph under the frozen task graph example
    in `claudine/docs/topics/flow-control/sequences.md`, the shell approval
    overview in `claudine/README.md`, and **Structured shell authorization**
    in `.claude/skills/claudine/SKILL.md`. The skill’s `topics` directory
    points at the canonical docs, so the update reaches its pre-flight guide
    directly. Update the sequence approval excerpt in
    `claudine/docs/use-skills/use-claudine/sequences.md` with the owner rule and
    a reference to the canonical example. Keep code examples fenced so
    publication preserves the placeholder. Run `just publish-skills` from
    `claudine/` with a temporary destination argument and check the composed
    excerpt.

- [x] **Verify exact reproduction**
  - Build the current worktree with
    `cargo build --locked --color=never -p claudine-cli --bin claudine --message-format=json-render-diagnostics`
    and take the executable path from the `claudine` compiler artifact. Run
    it from `./reproduction/` with `sequence root.yaml input=input.md --yolo`.
    Capture exit `0`, `first`, and `inner` with the absolute `input.md` path.
    Run again with `--dry-run --json` appended and capture exit `0` and the
    passive report. Use the test recorders’ zero invocations as the
    independent evidence that the dry run executed no shell commands.

### Final checkpoint

- [x] **Record verified results**
  - Run `just test` and `just lint` in `claudine/` after the wave converges.
    Fix failures caused by this change and rerun the affected checks. Check the
    diff for unrelated edits, added policy exceptions, document drift, and
    changes to values, frozen task order, or diagnostics. Keep the changes in
    the session worktree and preserve the edits already present at baseline.
  - Complete `./implementation-log.md` with the confirmed cause, red and
    green test evidence, worktree reproduction, suite and lint results, and
    the environments actually exercised. Record the group schema dependency
    edge and the data-list and standalone-task scope decisions for final
    review. Check off each completed task and leave the fix ready for review.