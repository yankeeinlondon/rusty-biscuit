---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Inline child sequences read the parent's lifecycle state
      result: fixed
    - id: R1-F2
      priority: high
      description: Child sequences in selected data rows fail during execution
      result: fixed
    - id: R1-F3
      priority: high
      description: Nine native Windows L1 tests remain over five seconds
      result: unresolved
    - id: R1-F4
      priority: high
      description: Native Windows lint still fails on oversized error results
      result: fixed
    - id: R1-F5
      priority: low
      description: Skill and source comments retain superseded sequence behavior
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-03T05:39:17+00:00
spec: 2026-11-18-ergonomic-sequences/spec.md
implemented: false
description: A **feature** review of `2026-11-18-ergonomic-sequences/spec.md`
feature: 2026-11-18-ergonomic-sequences/review-1.md
next: 2026-11-18-ergonomic-sequences/review-2.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-12-03T05:54:59+00:00"
---

# Review 1: Ergonomic Sequences

The feature is **not production ready**. Two realistic sequence forms produce
incorrect behavior. The implementation also records unresolved native Windows
test-speed and lint failures. None of the findings needs an author ruling.
This is the first review, so there are no previous findings to reconcile.

## Findings

### R1-F1 — Inline child sequences read the parent's lifecycle state

**Authority: spec**, Decision 2.2 puts task `with:` above caller state;
Decision 2.4 says moving an inline sequence into a file “changes nothing about
how it runs”; Decision 3.2 requires isolation on every implicit channel,
including authored values, CLI setters, and runtime writes. The current inline
container violates all three rules for ordinary lifecycle expressions.

**Defect class:** a child container's prepared values and its live lifecycle
expression workspace belong to different scopes.

In the Claudine library,
[`run_sequence`](claudine/lib/src/composition/sequence/task/sequence.rs:23)
creates a separate live frontmatter cell only for a referenced document
(`sequence.frontmatter.is_some()`). An inline child retains the enclosing live
cell. Supplying a filtered `event_frontmatter` does not replace that cell.
The unscoped inline path also falls back to the parent's full frontmatter in
[`referenced_owner_values`](claudine/lib/src/composition/sequence/task/sequence.rs:552).
Consequently, an event can read a parent value that the child's prepared state
has overridden or filtered out.

Run this as `claudine sequence root.yaml --goose --yolo`; it needs no provider
launch because the child has no tasks:

```yaml
kind: sequence
topic: parent
sequence:
    - name: child
      with: { topic: inner }
      start: [{ stdout: "CHILD {{ topic }}" }]
      sequence: []
finalize: [{ stdout: "PARENT {{ topic }}" }]
```

Observed: `CHILD parent`, then `PARENT parent`. Expected: `CHILD inner`, then
`PARENT parent`. Move `start` and `sequence: []` into `child.yaml` with
`kind: sequence`, and call it with `sequence: child.yaml`, retaining `with:`:
the expected output appears. This is an ordinary call-site override, not an
adversarial payload.

For the isolation probe, add `$schema: { guarded: "string(isolated)" }` and
`guarded: parent` to the root. An inline child's `start` prints `parent` for
`{{ guarded }}`; the referenced child prints an empty value. The same mismatch
occurs when `guarded` is supplied by `guarded=cli` or root
`initialize: [{ set: { guarded: runtime } }]`. An explicit
`with: { guarded: explicit }` prints the parent's value inline and `explicit`
by reference.

The sweep followed these values into lifecycle evaluation, task guards,
shell preparation/execution, prompt preparation, and the container loop gate.
The table distinguishes those consumers and the routes that reach them.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Inline sequence lifecycle workspace | `with.topic: inner` over root `topic: parent`; separately `initialize`, `start`, `success`, `finalize` | Every event prints `parent` | Every event prints `inner` |
| R1-F1.2 | Same workspace, implicit isolation | Authored, CLI-set, and runtime-set isolated `guarded` | All three parent values reach the event | No implicit value reaches the child |
| R1-F1.3 | Same workspace, explicit isolation bypass | `with.guarded: explicit` over isolated root value | Prints `parent` | Prints `explicit` |
| R1-F1.4 | Inline sequence inside a group leg | Isolated `guarded` plus `with.topic: inner` | Prints `parent / parent` | Prints empty guarded value and `inner` |
| R1-F1.5 | Inline sequence inside a standalone task file | Same inputs as preceding row | Prints `parent / parent` | Prints empty guarded value and `inner` |
| R1-F1.6 | Inline sequence inside another inline sequence | Same inputs | Prints `parent / parent` | Prints empty guarded value and `inner` |
| R1-F1.7 | Inline sequence inside a referenced sequence | Outer hop already filters `guarded`; inner `with.topic: inner` | Guarded value is empty, but topic is `parent` | Empty guarded value and `inner` |
| R1-F1.8 | Referenced-child controls for all preceding routes | Same child events and explicit inputs moved to a file | Correct filtered values and explicit overrides | Same result in both forms |
| R1-F1.9 | Child task `when` | No explicit inputs; `guarded != null` decides an append side effect | Inline appends; referenced child skips | Both skip because the inherited key is isolated |
| R1-F1.10 | Child task `when`, explicit-input control | `with.topic: inner`, guard `topic == 'inner'` | Both forms append | Both append; clean |
| R1-F1.11 | Child shell preparation | Required interpolation of implicitly isolated `guarded` | Both forms refuse the missing value before execution | Refusal in both; clean |
| R1-F1.12 | Child shell execution | `with.topic: inner`, command `echo CHILD {{ topic }}` using compiled fixture executable | Both print `CHILD inner` | Same result; clean |
| R1-F1.13 | Child loop gate | `with.topic: inner`, `until: "topic == 'inner'"`, maximum two passes | Both stop after one pass, despite inline event printing `parent` | One pass; gate control is clean |
| R1-F1.14 | Enclosing scope after the child | Root `finalize` prints `topic` after explicit child override | Both print `PARENT parent` | Parent remains unchanged; clean |
| R1-F1.15 | Child prompt preparation and launch | Isolated `guarded` plus `with.topic: inner`; compiled provider records the composed prompt | Both forms send `VALUE  / inner` | Same filtered prompt and explicit input; clean |

All seven container lifecycle events use the same unconditionally constructed
stack in `run_sequence_attempts`; `failure`, `blocked`, and `cancelled` have no
separate workspace selection that could avoid this defect. The four normally
reachable event probes above exercise that shared selection. Group and task-file
routes reach the same sequence runner; their outputs were reproduced separately.

**Recommended repair:** give every inline child its own live workspace seeded
from the normal caller-to-callee fold, including the isolated-key filter and
explicit inputs. Keep runtime writes shared upward as specified. Use this child
workspace consistently for events, guards, and descendants. Add paired inline
and referenced L1 execution tests for the failing rows; asserting only the
preflight map or a descendant shell misses the lifecycle defect.

### R1-F2 — Child sequences in selected data rows fail during execution

**Authority: spec**, Decision 1 preserves the full `sequence:` source grammar
and inline nested sequences; Decision 4.3 supports YAML, JSON, JSON5, JSONL,
NDJSON, and Markdown frontmatter and says selected rows use the consumer's
role. **Defect:** a normal data row containing a child sequence passes passive
checking but fails when the runtime rereads its task.

**Defect class:** execution rereads a selected row using an address against
the wrong source document.

In the Claudine library,
[`prepare_nested_sequence`](claudine/lib/src/composition/sequence/preflight/mod.rs:1127)
loads `task.origin_path` and looks up `task.authored.pointer()` there. For
selected data this lookup does not recover the task that preflight accepted.
It returns “nested sequence disappeared before preparation” even when no file
has changed. Both a referenced child and a `prompt:` dispatch to a child
sequence take this path.

Minimal reproduction:

```yaml
# root.yaml
sequence: "tasks.jsonl::name(label)"
```

```json
{"label":"fan","sequence":[{"name":"inner","side_effect":{"append_line":["ran.trace","ran"]}}]}
```

Save the JSON record as `tasks.jsonl`. With an isolated temporary home,
`claudine sequence root.yaml --goose --dry-run --json` exits 0 with only the
expected informational notice that side effects are not executed. The live
command with `--yolo` exits 1, reports the disappeared sequence, and creates no
trace. It should append `ran` once and exit 0. A loop is not needed to trigger
the defect.

For YAML/JSON/JSON5/Markdown, place the same row in `items` and select
`data.<extension> -> items::name(label)`. Markdown holds `items` in frontmatter.
For JSONL/NDJSON, use `data.<extension>::name(label)`. Each table entry below
was run against the built CLI. Referenced variants use an unchanged
`kind: sequence` child containing the same append task.

| Child ID | Site / source | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | YAML selected row | Inline `sequence` | Exit 1, disappeared sequence, no append | Exit 0, one append |
| R1-F2.2 | JSON selected row | Inline `sequence` | Same failure | Exit 0, one append |
| R1-F2.3 | JSON5 selected row | Inline `sequence` | Same failure | Exit 0, one append |
| R1-F2.4 | Markdown frontmatter selection | Inline `sequence` | Same failure | Exit 0, one append |
| R1-F2.5 | JSONL selected row | Inline `sequence` | Same failure | Exit 0, one append |
| R1-F2.6 | NDJSON selected row | Inline `sequence` | Same failure | Exit 0, one append |
| R1-F2.7 | YAML selected row | `sequence: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.8 | JSON selected row | `sequence: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.9 | JSON5 selected row | `sequence: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.10 | Markdown frontmatter selection | `sequence: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.11 | JSONL selected row | `sequence: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.12 | NDJSON selected row | `sequence: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.13 | YAML selected row | `prompt: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.14 | JSON selected row | `prompt: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.15 | JSON5 selected row | `prompt: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.16 | Markdown frontmatter selection | `prompt: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.17 | JSONL selected row | `prompt: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.18 | NDJSON selected row | `prompt: child.yaml` | Same failure | Exit 0, one append |
| R1-F2.19 | All six selected-source forms | Inline group containing the append task | Exit 0, one append in every format | Same; clean control |
| R1-F2.20 | All six selected-source forms | `task: task.yaml`, whose executable is an inline sequence | Exit 0, one append in every format | Same; clean control |
| R1-F2.21 | All six selected-source forms | Direct append side effect | Exit 0, one append in every format | Same; clean control |
| R1-F2.22 | Whole formal YAML and JSON sequence files | Same inline child, without selection/operator | Exit 0, one append | Same; clean control |
| R1-F2.23 | JSONL group after an earlier row appends a blank line to the data file | Group with the same append leg | Exit 0, one append | Same; clean control |

The related rereaders are `prepare_nested_group` and `reread_inline_check` in
the same module. The group controls above are clean for the exercised inputs.
`reread_inline_check` also uses `origin_path` plus the authored pointer and
falls back to its frozen check if that lookup misses; it must use the repaired
source identity too, so admission does not silently miss a declaration edit.
The sequence reread later fails outright, so the fallback does not rescue any
of the failing rows.

The existing
[`sequence_grammar_matrix`](claudine/cli/tests/l1/sequence_grammar_matrix.rs:114)
explicitly expects this failure in its JSONL/NDJSON nested-loop cases. A test
passing by expecting the defect does not satisfy the source-format contract.

**Recommended repair:** retain and use the selected row's authored source and
address at every reread, using the existing source/address machinery. Preserve
the frozen child list and shell-approval boundary. Replace the expected-failure
cases with successful child execution and cover the same reader through a
referenced child and generic `prompt:`. No new source syntax is necessary.

### R1-F3 — Nine native Windows L1 tests remain over five seconds

**Authority: spec**, the cross-cutting definition of done requires passing
package tests; the review's explicit test-speed rule makes an L1 test over
five seconds a failure. The implementation log's “Quiet native Windows timing
rechecks” records nine such failures after three attempts, with 3% processor
utilization on twelve logical processors. These are known failures, not a
request for additional cross-OS evidence.

**Defect class:** ordinary L1 verification exceeds its execution-time budget.

These timings are the implementer's recorded evidence, not new Windows
measurements by this review. The sweep includes all twelve quiet rechecks,
including the three that cleared, rather than selecting one slow example.

| Child ID | Site / test | Shape tested | Observed quiet result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Claudine CLI `dry_run_launch_refusals::a_blacklisted_body_shell_line_is_refused` | Existing refusal fixture | 5.294 s | At most 5 s |
| R1-F3.2 | Darkmatter `invalid_trigger_warnings::compose_approval_failure_keeps_a_child_only_warning` | Existing child-warning fixture | 6.687 s | At most 5 s |
| R1-F3.3 | Claudine CLI research graph `agent_permissions` | Shipped fleet preview | 5.102 s | At most 5 s |
| R1-F3.4 | Claudine CLI research graph `coordinator_example_previews_the_model_config_roster` | Coordinator preview | 5.181 s | At most 5 s |
| R1-F3.5 | Claudine CLI research graph `local_runners` | Shipped fleet preview | 5.134 s | At most 5 s |
| R1-F3.6 | Claudine CLI research graph `non_interactive_sessions` | Shipped fleet preview | 5.851 s | At most 5 s |
| R1-F3.7 | Claudine CLI research graph `remaining_rows::non_interactive_sessions` | Remaining fleet rows | 5.232 s | At most 5 s |
| R1-F3.8 | Claudine CLI `sequence_list_parity::inline_list_and_load_data_share_prepared_rows_and_live_results` | Existing live parity fixture | 6.100 s | At most 5 s |
| R1-F3.9 | Claudine CLI `sequence_shell_templates::forbidden_roots_are_still_refused` | Existing shell-template refusal matrix | 5.225 s | At most 5 s |
| R1-F3.10 | Darkmatter `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` | Editor fixture | 4.955 s | At most 5 s; cleared |
| R1-F3.11 | Darkmatter `compose_report_diagnostics::other_families_report_their_positions_and_no_reference_details` | Report fixture | 3.792 s | At most 5 s; cleared |
| R1-F3.12 | Claudine CLI research graph `signals` | Shipped fleet preview | 4.966 s | At most 5 s; cleared |

The research graph tests share the prefix
`research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::`.
Their fixtures are in
[`research_sequence_artifacts.rs`](claudine/cli/tests/l1/research_sequence_artifacts.rs).
The other fixtures are in their correspondingly named files under
`claudine/cli/tests/l1/` and `darkmatter/lib/tests/l1/`.

**Recommended repair:** inspect repeated discovery/preparation and process
starts first; reuse fixture setup or split independent assertions into bounded
cases while retaining their coverage and a roster guard. Re-measure each
failing case alone and in its package run. Do not raise timeouts, rename these
tests into a skipped tier, or treat assertion success as a passing speed gate.

### R1-F4 — Native Windows lint still fails on oversized error results

**Authority: spec**, the cross-cutting definition of done requires `just lint`
to pass. The implementation log's final native Windows result records 21
`result_large_err` errors that stop both Darkmatter and Claudine lint before
the remaining targets execute. This is an existing failed gate, not missing
proof that a gate was run.

**Defect class:** large error payloads exceed the linted result-size limit on
native Windows.

The implementation already compacted the TOC invalid-glob message, but its
record explicitly says the following sibling types remain. The counts below
are the recorded native Windows diagnostics; this review did not rerun that
host's lint.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Darkmatter [`DataError`](darkmatter/lib/src/markdown/compose/expression/data/error.rs:72) | Native Windows library lint | 11 diagnostics | No result-size errors |
| R1-F4.2 | Darkmatter [`YamlBlockError`](darkmatter/lib/src/markdown/yaml_block.rs:34) | Same gate | 4 diagnostics | No result-size errors |
| R1-F4.3 | Darkmatter [`FrontmatterRepairError`](darkmatter/lib/src/markdown/cleanup/frontmatter.rs:36) | Same gate | 2 diagnostics | No result-size errors |
| R1-F4.4 | Darkmatter [`LeafLocateError`](darkmatter/lib/src/markdown/hash/write.rs:554) | Same gate | 2 diagnostics | No result-size errors |
| R1-F4.5 | Darkmatter [`FileTreeError`](darkmatter/lib/src/markdown/reference/file_tree/mod.rs:50) | Same gate | 2 diagnostics | No result-size errors |
| R1-F4.6 | Darkmatter [`TocLinkingError`](darkmatter/lib/src/markdown/compose/toc_linking/types.rs:26) | Same final attempt, after compacting invalid-glob text | Earlier warnings cleared | No result-size errors; recorded clean sibling |

The failed Darkmatter build is shared by both lint recipes; it is not two
independent sets of 21 errors. The same record reports Linux and macOS lint
passing, which does not clear the native layout failure.

**Recommended repair:** compact the largest stored payloads, following the
existing TOC repair, while preserving structured error codes, detail, and
source chains. Re-run both canonical lint recipes through their remaining
targets. A narrow representation repair is preferable to suppressing the
lint or flattening typed errors into strings. No author decision is needed.

### R1-F5 — Skill and source comments retain superseded sequence behavior

**Authority: spec**, “Documentation to update” requires the Claudine repo
skill to describe the shipped behavior; the definition of done requires
current documentation. The authoring instructions also require reviewing
comments alongside behavior changes. These statements now describe the
opposite of the implemented and specified behavior:

- The dry-run row in the Claudine
  [`cli-commands.md`](.claude/skills/claudine/cli-commands.md:96) says “exit 0 or
  2.” The shipped warning fixtures exit 1, as Decision 7 requires.
- The module documentation in
  [`sequence_referenced_state.rs`](claudine/cli/tests/l1/sequence_referenced_state.rs:1)
  says “the caller's frontmatter does not reach it.” The same file now tests
  that caller values do reach referenced children, as Decision 2.4 requires.
- The comment on the Claudine library's
  [`is_executable_key`](claudine/lib/src/composition/sequence/reserved.rs:73)
  still says “six executable fields” after adding the two explicit forms.

**Recommended repair:** update the skill to the `0 / 1 / 2` contract, replace
the module's retired boundary explanation with the caller-to-callee rule,
and remove the stale count. Preserve the correct code and tests.

## Verification and test levels

The review used the `claudine`, `rust-testing`, `just`, `rust`, `biscuit-file`,
and `os` guidance. Two independent agents read the implementation log and spec
in parallel before the comparison. Neither found a separate implementation
record or a “Decided during implementation” heading; the log's frontmatter
contains the decision inventory.

| User-facing requirement | Appropriate level | Evidence and result |
| --- | --- | --- |
| Executable grammar, option restrictions, authored classification | L1 public library and CLI | Public `task_grammar` matrix passed, including placements and invalid shapes; selected-source runtime gap is R1-F2 |
| Defined/default channels, isolation, inline/referenced equivalence | L1 public preparation and live execution | Existing precedence/referenced-state suites passed; paired live reproductions expose R1-F1 |
| Simplified Schema isolation lowering across property forms | L1 public schema API | 14 focused tests passed; canonical recipe also ran 2,323 minimal-feature tests, all passing |
| Darkmatter's four inheritance entry points, sticky union, default provenance | L1 public composition/discovery/reference API | 16 focused isolation/default tests passed |
| Passive lookup across ten providers, limits, format errors, caching | L1 public lookup and selection | Default-model cases passed in the 88-test grammar/precedence/model slice |
| Provider/model precedence and actual launch identity | L1 CLI with compiled offline providers | 177 referenced-state/provider cases passed; recording-provider assertions observe launch behavior |
| Overlay-aware model forwarding | L1 launch preparation and CLI | 15 execution-preparation tests and the Codex MCP-without-repo forwarding case passed |
| Dry-run informational/warning/error outcomes, malformed defaults | L1 CLI report and exit status | Eight focused diagnostic/forwarding cases passed; direct `{}`/`null` control yielded exits 0/2 |
| Interactive provider review rendering and silent refusal in a terminal | L2 actual terminal | Implementation record reports six detached tmux tests passing on Linux, macOS, and WSL2; reviewed target/tier wiring, did not rerun L2 |
| Package test speed and native Windows lint | Canonical gates | Recorded failures remain R1-F3 and R1-F4 |

The new requirements do not introduce a terminal encoder-dependent keypress
promise requiring additional L3 verification. The existing interactive picker
is covered at its real-terminal boundary in the implementation record. No
cross-OS evidence gap is treated as a finding.

Review runs passed 88 + 177 + 15 + 8 Claudine tests, 16 Darkmatter tests, and
14 focused plus 2,323 minimal-feature Simplified Schema tests. None of those
tests reached five seconds. `just check-tier-coverage` passed for Claudine,
Darkmatter, and Simplified Schema with zero stranded tests. The focused
Simplified Schema `test-slice` command initially refused that area's custom
recipe; the run used `BISCUIT_TEST_NARROW` through `just test` instead. Its
minimal-feature companion intentionally ran its full suite.

The live defect reproductions used temporary homes/workspaces, no external
provider services, compiled offline provider/echo fixtures when needed, and
disabled audio publication. The review did not change production code, run
formatting, commit, or edit the spec. Pre-existing working-tree edits remain.

## Input robustness matrix

The review applies the matrix to the changed task/default/config readers,
not to the Markdown text grammar or output serializers. The plan's Phase 7
contract states the default outcome: invalid authored configuration returns a
located error and runs/publishes nothing; an invalid third-party provider
candidate returns informational unreadable detail and falls through.

The relevant exceptions and shared-validator coverage are:

- Value maps: absent and `{}` add no entries; null entries have the established
  clearing/fallback meaning; a whole null or wrong whole-field type is
  refused. Public grammar tests exercise the shared validator across steps,
  legs, task files, formal roots, and inline containers, plus reserved keys.
  Collection-element shapes do not apply to these object-valued fields.
- Selection hints: null is absent; candidate arrays retain their explicit
  selection rules. The provider suite checks malformed types and empty
  authored/explicit lists before launch, and exercises dynamic values.
- Provider model extraction: absent, null, empty, or whitespace-only model
  text supplies no model; a wrong root, intermediate object, or model type
  yields unreadable detail. A positive control and a bad field type cover
  all ten provider adapters; shared extraction handles the other shapes.
- Provider loaders: strict JSON, JSONC, TOML, and YAML have separate format
  tests for duplicates, trailing garbage, and supported syntax. The tests
  include YAML null/second-document cases and JSONC comments/trailing commas.
  File/inline byte caps, invalid UTF-8, non-regular files, path overrides,
  fallthrough, and deduplication are exercised at the public lookup result.
- Sequence data: YAML, Markdown frontmatter, JSON/JSON5's shared branch, and
  JSONL/NDJSON's shared branch retain duplicate/invalid-document checks.
  JSON5 syntax and blank line-delimited records follow the declared loader
  contracts. R1-F2 concerns valid records after loading, not an invalid-shape
  coercion; its positive controls and six-format sweep are above.

The targeted smell search covered the changed grammar, data loader, caller
fold, selection hints, and provider default modules. The executable-key
`filter_map` is classification of known field names, not silent filtering of
malformed collection elements. No additional invalid-shape finding emerged
from that search or the exercised public matrices. This does not substitute
for fixing the valid-input execution defects.

## Implementation decisions (informational)

I recommend retaining the following choices. None needs a human to select an
option, and none belongs in `human-review-items`. The spec pre-authorizes
artifact regeneration, provider metadata repair, research migration, and
documentation/skill updates; several entries below record how or when those
authorized changes were made.

- Add `composition.task_target_invalid` for malformed plain-reference syntax,
  rather than conflate it with an incompatible document class or a catch-all.
- Regenerate artifacts in Phase 1 to keep freshness checks usable, then again
  after Phase 2. Increment Simplified Schema from the actual baseline's 5 to
  6, rather than apply the snapshot's obsolete literal revision numbers.
- Count forbidden options by written-key presence, including null. Keep
  executable exclusivity ahead of option validation. Consolidate misplaced
  task options under `composition.task_option_invalid`, preserving the
  existing container/declaration errors and useful hints.
- Keep blank/non-string target errors under `SequenceReferenceInvalid` for
  existing report reconciliation, reserving the added code for plain-target
  grammar errors.
- Accept sequence input syntax in Phase 1 and implement its value fold in
  Phase 4; this was a completed phase dependency, not deferred shipped work.
- Reject root `isolated` constraints during lowering, consistently with
  existing root constraints, rather than add a separate parser rule.
- Keep Markdown sequence `kind` as `string(isolated)`, preserving wrappers
  with another authored kind beside `sequence:`.
- Apply union-library isolation at use sites to retain shared definitions.
  Leave the already-refused `removed(...)` root `fail_fast` declaration
  unannotated because that declaration accepts no constraints.
- Extend shared common attributes for formal YAML roots rather than duplicate
  a hand-maintained subset; the spec explicitly permits either approach.
- Use a memoized, non-assembling isolated-key read for broken/deferred schemas
  and hot inheritance paths; keep the assembled schema's set consistent.
- Clear raw Darkmatter fallback records at transclusion boundaries; included
  children inherit the value the parent took, while Claudine supplies its
  dedicated defaults channel for executable child calls.
- Update the old `ignore_invalid` tests/docs to the required isolation
  behavior. This is a spec-directed behavior change.
- Expose provider default specifications through the provider behavior trait
  and keep the lookup matrix together instead of adding another dispatch
  match.
- Name inline default sources `DefaultModelSource::Env` and distinguish
  invalid paths and non-file candidates in unreadable detail. Keep
  `UnreadableConfig` as a plain structured value with detail/message methods.
- Collapse concurrent cache misses with per-key `Arc<OnceLock>` cells; keep
  cold/reused counters on that cache rather than expand a separate invocation
  report without a consumer.
- Prefer Kilo-native config names within a location; report invalid redirects
  and continue ordinary fallback except for Kimi's exclusive override; treat
  empty/null config documents as no model; require Gemini/Qwen `model.name`.
- Include the working directory in cache identity for providers with a
  single project config directory as well as those searching ancestors.
  Synthetic Windows environments prefer exact variable spelling, then a
  deterministic case-insensitive match.
- Preserve shared `argv` inheritance for existing positional arguments;
  authors can isolate it explicitly. Do not silently remove that established
  behavior merely because other harness controls are isolated.
- Add successful model identities in a task-ordered dry-run JSON `models`
  array, rather than inflate informational finding counts.
- Give the unchanged Agent CLI/Reasoning Level preview fixtures
  `assigned=opencode`, rather than expand early row discovery and its shell
  approval scope. Reuse existing late-input rules for Agent Errors/Steering
  previews rather than rewrite those coordinators.
- Require a written `default-values` declaration to be a mapping, including
  whole-null refusal; retain null entries inside a valid map. This is the
  final Phase 7 rule and supersedes the initial whole-null acceptance.
- Compact the TOC invalid-glob message into `Box<str>` to reduce error size;
  the remaining native Windows errors are ordinary repair work in R1-F4.
- Move the diagnostic-code table into a child module to satisfy the source
  size gate; refresh only the intentionally changed generated baselines.
- Measure passive lookup with temporary in-process fixtures, including a
  Windows candidate plan on Linux, rather than keep an opt-in measurement
  test as routine correctness coverage. The implementation records its
  measurement method and results.
- Split expensive schema/report/fleet/context matrices into bounded cases
  without dropping their assertions. Serialize build-dependent final checks
  after concurrent builds replaced running binaries.
- Keep standalone finding paths as supplied without filesystem access;
  normalize local aliases only for cross-traversal reconciliation and retain
  Windows share spellings to avoid contacting a synthetic server.
- Use the generator's read-only `check --area` equivalent. I independently
  verified that `claudine providers generate --check` exits 2 for an unknown
  flag and that its help offers `--dry-run` and `--yes`, not `--check`.
- Use canonical recipe narrowing for the Test Toolkit case and authorized
  host copies for uncommitted cross-OS checks, avoiding the comparison
  recipe's synthetic commit.

The implementer presented alternatives in the log but requested no unresolved
ruling. Public diagnostic additions and the JSON model array have reasonable
spec-compatible defaults; there is no reason to interrupt the author just to
reaffirm them.

The deferral inventory is also resolved explicitly:

- Isolation plumbing, caller folding, model-selection/report wiring, and user
  docs were deferred between phases and subsequently implemented.
- `sections:` classification remains deferred as the spec requires, until
  inline sections ship. It is not missing scope in this feature.
- Early row bindings for the two unchanged rotation coordinators were not
  expanded; their existing fixture escape hatch is retained as described
  above. Cache-counter publication has no unimplemented required consumer.
- Earlier cross-OS verification deferrals were followed by recorded runs on
  all four environments. Unix-only detached tmux tests do not claim native
  Windows coverage. The remaining actual failures are R1-F3 and R1-F4, which
  cannot be deferred out of readiness.
- Existing opt-in measurements and ignored external-resource cases stayed
  outside ordinary L1. Existing plugin-summary `err` advice and an empty
  steering summary were recorded during successful skill publication; no
  required skill publication was reported as unfinished.

## Implementation record correction

Corrected the log's initial whole-null defaults entry in place and added a
dated note. It now identifies that behavior as superseded by Phase 7. The
built CLI reproduced the documented final `{}`/`null` control, including the
error location. This correction is not a finding or a human-review item.

## Repair

> **started at:** 2026-12-03T05:54:59+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Inline child sequences read the parent's lifecycle state. Child containers can seed their prepared values and live expressions from different scopes. | fixed | Focused sequence scope and frozen admission tests passed (195); independent live override and schema-edit probes passed. The discovered scaling and early-speech consumers were repaired and verified in R1-F1.23–R1-F1.25. |
| R1-F1.1 | Inline sequence lifecycle workspace — `with.topic: inner` over root `topic: parent`; separately `initialize`, `start`, `success`, `finalize`. Every event prints `inner`. | fixed | `inline_authored` and its referenced control assert the exact `inner` output for initialize, start, success, and finalize. |
| R1-F1.2 | Same workspace, implicit isolation — Authored, CLI-set, and runtime-set isolated `guarded`. No implicit value reaches the child. | fixed | Paired authored, CLI, and runtime tests assert an empty child `guarded` value and the original root value after the child. |
| R1-F1.3 | Same workspace, explicit isolation bypass — `with.guarded: explicit` over isolated root value. Prints `explicit`. | fixed | `inline_explicit` and its control assert `explicit` in the child and the isolated parent value in the root. |
| R1-F1.4 | Inline sequence inside a group leg — Isolated `guarded` plus `with.topic: inner`. Prints empty guarded value and `inner`. | fixed | `*_group_leg` pairs assert empty implicit `guarded` and `inner` topic. |
| R1-F1.5 | Inline sequence inside a standalone task file — Same inputs as preceding row. Prints empty guarded value and `inner`. | fixed | `*_task_file` pairs assert empty implicit `guarded` and `inner` topic. |
| R1-F1.6 | Inline sequence inside another inline sequence — Same inputs. Prints empty guarded value and `inner`. | fixed | `*_inside_inline` pairs assert empty implicit `guarded` and `inner` topic. |
| R1-F1.7 | Inline sequence inside a referenced sequence — Outer hop already filters `guarded`; inner `with.topic: inner`. Empty guarded value and `inner`. | fixed | `*_inside_reference` pairs assert empty implicit `guarded` and `inner` topic. |
| R1-F1.8 | Referenced-child controls for all preceding routes — Same child events and explicit inputs moved to a file. Same result in both forms. | clean | Paired referenced event assertions and existing Markdown isolation case pass with the same filtered and explicit inputs. |
| R1-F1.9 | Child task `when` — No explicit inputs; `guarded != null` decides an append side effect. Both skip because the inherited key is isolated. | fixed | `*_guarded_rows` assert exactly one control append and no append for the guard reading isolated `guarded`. |
| R1-F1.10 | Child task `when`, explicit-input control — `with.topic: inner`, guard `topic == 'inner'`. Both append; clean. | clean | `*_guards_and_writes` assert the guard on explicit `topic` matches in both call forms and that its runtime write reaches the root. |
| R1-F1.11 | Child shell preparation — Required interpolation of implicitly isolated `guarded`. Refusal in both; clean. | clean | `*_shell_refuses_missing_isolated_value` assert a missing `guarded` diagnostic, nonzero status, and no success output. |
| R1-F1.12 | Child shell execution — `with.topic: inner`, command `echo CHILD {{ topic }}` using compiled fixture executable. Same result; clean. | clean | `*_shell_uses_explicit_value` assert the exact recorder output for the `inner` topic. |
| R1-F1.13 | Child loop gate — `with.topic: inner`, `until: "topic == 'inner'"`, maximum two passes. One pass; gate control is clean. | clean | `*_loop_state` asserts one pass and no cap failure when `topic == 'inner'`. Loop lifecycle event evidence is in R1-F1.17. |
| R1-F1.14 | Enclosing scope after the child — Root `finalize` prints `topic` after explicit child override. Parent remains unchanged; clean. | clean | Every paired event probe asserts the root still reads its original `topic` after the call. |
| R1-F1.15 | Child prompt preparation and launch — Isolated `guarded` plus `with.topic: inner`; compiled provider records the composed prompt. Same filtered prompt and explicit input; clean. | clean | `*_prompt_has_folded_values` assert a single provider launch and exact composed prompt with empty `guarded` and `inner` topic. |
| R1-F1.16 | Child initialize writes survive refresh and child runtime writes remain visible to the caller. | fixed | `*_guards_and_writes` and the initialize schema-edit test assert child writes survive refresh and reach the parent. Runtime state merges writes back with their writer paths. |
| R1-F1.17 | Loop lifecycle expressions and cap checks see writes from the child scope. | fixed | `*_loop_state` asserts the loop lifecycle reads the finalize write, the cap sees the folded input, and exactly one pass runs. |
| R1-F1.18 | A container proxy receives the current child scope and its isolation rules. | fixed | `*_proxy_has_folded_values` and `*_proxy_passes_its_explicit_input` assert the target receives the child topic and explicit proxy inputs, with isolated lifecycle fields filtered. |
| R1-F1.19 | Inline schemas isolate values on incoming and outgoing child hops. | fixed | `*_schema_isolates_both_edges` and `*_schema_explicit_input_stays_at_its_edge` pair call forms and assert incoming filtering, explicit bypass, and outgoing filtering. |
| R1-F1.20 | Preflight approvals, templates, and provider predictions use the same scope for inline calls without explicit inputs. | fixed | `*_template_uses_folded_values_without_task_options` assert inherited prepared template values and omitted isolated values. Shell approval and provider-recording controls exercise the other preflight projections. |
| R1-F1.21 | A child initialize that adds an isolated schema key changes the scope seen by its start event. | fixed | `initialize_can_isolate_an_inherited_runtime_value_before_start` asserts `INITIAL ancestor`, `START [] [kept]`, and `ROOT ancestor`. A same-value child write survives the fresh isolation filter. |
| R1-F1.22 | A schema edited before child admission filters the child's explicit value on the next implicit hop. | fixed | `an_edited_inline_schema_isolates_explicit_inputs_from_frozen_children` asserts `CHILD explicit` and `GRANDCHILD []` after the earlier edit. |
| R1-F1.23 | Conditional shell approval accounts for shared child state and preserves linear work and both approved commands. | fixed | The exact Linux regression reproduced before the update and passed in 1.430 s afterward. It requires zero inline shell-state copies, the original group overlay copies, linear preparation work for both scopes, and both approved branches at each size. Independent live runs selected `yes` and `no` for explicit true and false child values. |
| R1-F1.24 | Speech pre-warm reads an inherited ordinary value and retains its linear work bound. | fixed | The exact Linux regression reproduced both the isolated fixture value and the stale nonzero-copy expectation. With an ordinary `topic`, it preserves the exact `Release starts` candidate and two resolutions per container. It asserts zero pre-warm state copies at all three sizes and passed in 1.635 s. |
| R1-F1.25 | Static pre-warm uses the child’s call scope before preparing inherited text. | fixed | The first exact regression reproduced isolated `title` leaking into inline speech and ordinary `topic` missing from referenced speech. Preflight’s folded values now drive early inline, YAML, and called-Markdown speech, and the prompt occurrence supplies its own fold. Lexical and explicit-input regressions passed at 0.900 s and 0.871 s. The full pre-warm slice passed 34 tests (max 1.909 s), including pending-write isolation, late `with`, and linear copies. |
| R1-F2 | Child sequences in selected data rows fail during execution. Runtime rereaders can address an accepted task against a different document than the one that supplied it. | fixed | Linux passed 210 focused tests across source loading, grammar, admission, caching, scoped graphs, and shell rows. All 55 native Windows selected-source tests passed, maximum 3.998 s. Physical addresses and immutable expression-row values retain the original reference lookup, approval, and roster contracts. |
| R1-F2.1 | YAML selected row — Inline `sequence`. Exit 0, one append. | fixed | `sequence_selected_source::yaml::inline_sequence` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.2 | JSON selected row — Inline `sequence`. Exit 0, one append. | fixed | `sequence_selected_source::json::inline_sequence` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.3 | JSON5 selected row — Inline `sequence`. Exit 0, one append. | fixed | `sequence_selected_source::json5::inline_sequence` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.4 | Markdown frontmatter selection — Inline `sequence`. Exit 0, one append. | fixed | `sequence_selected_source::markdown::inline_sequence` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.5 | JSONL selected row — Inline `sequence`. Exit 0, one append. | fixed | `sequence_selected_source::jsonl::inline_sequence` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.6 | NDJSON selected row — Inline `sequence`. Exit 0, one append. | fixed | `sequence_selected_source::ndjson::inline_sequence` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.7 | YAML selected row — `sequence: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::yaml::sequence_reference` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.8 | JSON selected row — `sequence: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::json::sequence_reference` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.9 | JSON5 selected row — `sequence: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::json5::sequence_reference` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.10 | Markdown frontmatter selection — `sequence: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::markdown::sequence_reference` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.11 | JSONL selected row — `sequence: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::jsonl::sequence_reference` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.12 | NDJSON selected row — `sequence: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::ndjson::sequence_reference` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.13 | YAML selected row — `prompt: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::yaml::prompt_dispatch` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.14 | JSON selected row — `prompt: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::json::prompt_dispatch` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.15 | JSON5 selected row — `prompt: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::json5::prompt_dispatch` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.16 | Markdown frontmatter selection — `prompt: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::markdown::prompt_dispatch` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.17 | JSONL selected row — `prompt: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::jsonl::prompt_dispatch` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.18 | NDJSON selected row — `prompt: child.yaml`. Exit 0, one append. | fixed | `sequence_selected_source::ndjson::prompt_dispatch` asserts exit 0, exactly one `ran` trace line, and no audio publication. |
| R1-F2.19 | All six selected-source forms — Inline group containing the append task. Same; clean control. | clean | Each format’s `inline_group` control asserts exit 0 and exactly one `ran` trace line. |
| R1-F2.20 | All six selected-source forms — `task: task.yaml`, whose executable is an inline sequence. Same; clean control. | clean | Each format’s `standalone_task` control asserts exit 0 and exactly one `ran` trace line through its task file. |
| R1-F2.21 | All six selected-source forms — Direct append side effect. Same; clean control. | clean | Each format’s `direct_side_effect` control asserts exit 0 and exactly one `ran` trace line. |
| R1-F2.22 | Whole formal YAML and JSON sequence files — Same inline child, without selection/operator. Same; clean control. | clean | `whole_yaml_sequence` and `whole_json_sequence` each assert exit 0 and exactly one `ran` trace line. |
| R1-F2.23 | JSONL group after an earlier row appends a blank line to the data file — Group with the same append leg. Same; clean control. | clean | `blank_jsonl_line_does_not_shift_group_address` adds a blank line in a prior row, then checks one trace line from the original group. |
| R1-F2.24 | Inline admission checks reread the selected task’s declaration and detect edits. | fixed | `selected_declaration_is_read_before_initialize` asserts the tightened check refuses before either initialize or child writes a trace. |
| R1-F2.25 | Runtime source identity preserves the frozen roster and shell approval boundary. | fixed | `selected_reread_keeps_frozen_children` asserts an added row never runs. `selected_reread_refuses_a_new_shell` asserts closed-approval refusal and that the original child never starts. |
| R1-F2.26 | A selected row whose executable key is projected by `::map` still rereads the projected executable and its authored declarations. | fixed | `projection_maps_the_executable_at_each_depth` asserts the nested child executes through `::map(steps,sequence)`. The independent CLI probe wrote exactly one trace line. |
| R1-F2.27 | Source address and reference resolution stay distinct when the data file is in a different directory from its owner. | fixed | `selected_reference_uses_the_consumers_directory` and `nested_selection_keeps_its_own_reference_directory` use conflicting targets to prove the intended owner-relative resolution. The independent CLI probe wrote exactly one trace line. |
| R1-F2.28 | A sequence inside a group defined by a selected row retains that row's source address. | fixed | `selected_group_leg_keeps_its_address` and the independent CLI probe assert exit 0 and exactly one trace line. |
| R1-F2.29 | Group freshness tracks selected data bytes and rereads its edited events and variables. | fixed | `selected_groups_reread_when_their_data_file_changes` and `selected_group_start_reads_refreshed_variables` each assert the edited start behavior and one leg trace. |
| R1-F2.30 | Deferred sequence and prompt dispatch retain the selected task address and its audited resolution context and approval rules. | fixed | `deferred_sequence` and `deferred_prompt` each assert one trace after an earlier row selects a target at runtime. The resolved task keeps the original approval checks. |
| R1-F2.31 | Reread diagnostics identify the selected file and authored row while relative declarations keep the owner’s resolution scope. | fixed | Selected schema admission names `tasks.yaml` and `items[1]`. A decoy schema beside the data proves lookup stays owner-relative. `a_disappeared_executable_names_its_selected_row` asserts the typed location is `tasks.yaml` and `items[0].sequence`. The schema cache key includes both coordinates. |
| R1-F2.32 | A child in an expression-derived executable array uses its frozen task value and resolves references in the owner’s scope. | fixed | Four `expression_*` tests assert the frozen row executes through inline, referenced, prompt, and nested group calls. The inline case mutates the array source input and still observes the original row. |
| R1-F2.33 | Shell-derived sequence rows keep their existing non-executable string shape. | clean | `shell_output_is_classified_as_a_list` asserts the expected string names and verifies the shell source produces no executable tasks. |
| R1-F3 | Nine native Windows L1 tests remain over five seconds. Ordinary L1 verification can exceed its execution-time budget through repeated setup or preparation. | unresolved | The original slow cases and all 52 timing flags from the six-worker package run cleared in the final three-worker package run. All 15,298 Claudine and 19,198 Darkmatter assertions passed. The Claudine context-construction guard newly exceeded the L1 budget on the third Windows attempt. The remaining consumer and follow-through are recorded in R1-F3.85. |
| R1-F3.1 | Claudine CLI `dry_run_launch_refusals::a_blacklisted_body_shell_line_is_refused` — Existing refusal fixture. At most 5 s. | fixed | Both split cases assert the refusal status, retain exactly `composition.shell_approval` in dry-run, and prove no launch or marker. Linux took 1.068 and 1.450 s. Native Windows serial maximum was 2.950 s, and in-package durations were 2.269 and 3.907 s. |
| R1-F3.2 | Darkmatter `invalid_trigger_warnings::compose_approval_failure_keeps_a_child_only_warning` — Existing child-warning fixture. At most 5 s. | fixed | All four independent text and JSON cases preserve exit 1, one child warning, and the matching refusal. Linux maximum 0.100 s. Native Windows maxima were 0.494 s serial and 1.023 s in-package. |
| R1-F3.3 | Claudine CLI research graph `agent_permissions` — Shipped fleet preview. At most 5 s. | fixed | Full graph control and four bounded previews assert exact roster order, provider, and model without launches or audio. Linux maximum 2.045 s. Native Windows maxima were 2.446 s serial and 4.682 s in-package. |
| R1-F3.4 | Claudine CLI research graph `coordinator_example_previews_the_model_config_roster` — Coordinator preview. At most 5 s. | fixed | Four bounded model-config previews assert the exact tasks, providers, and models without a launch or audio. Linux maximum 1.636 s. Native Windows maxima were 2.260 s serial and 4.249 s in-package. |
| R1-F3.5 | Claudine CLI research graph `local_runners` — Shipped fleet preview. At most 5 s. | fixed | A full graph and two bounded previews assert the local-runner roster, tasks, providers, and models. Linux maximum 2.058 s. Native Windows maxima were 2.900 s serial and 4.480 s in-package. |
| R1-F3.6 | Claudine CLI research graph `non_interactive_sessions` — Shipped fleet preview. At most 5 s. | fixed | A full graph and four bounded previews retain every non-interactive case. The first two shards cover the former initial checks. Linux maximum 2.492 s. Native Windows maxima across the group were 2.919 s serial and 4.619 s in-package. |
| R1-F3.7 | Claudine CLI research graph `remaining_rows::non_interactive_sessions` — Remaining fleet rows. At most 5 s. | fixed | Shards two through four cover the former remaining non-interactive rows with exact selection and no side effects. Linux maximum 2.492 s. Native Windows maxima were 2.919 s serial and 4.619 s in-package. |
| R1-F3.8 | Claudine CLI `sequence_list_parity::inline_list_and_load_data_share_prepared_rows_and_live_results` — Existing live parity fixture. At most 5 s. | fixed | Both cases assert the exact three prepared rows, three provider launches, and three empty outputs. Linux maximum 1.502 s. Native Windows maximum was 2.119 s serial and 3.630 s in-package. |
| R1-F3.9 | Claudine CLI `sequence_shell_templates::forbidden_roots_are_still_refused` — Existing shell-template refusal matrix. At most 5 s. | fixed | Separate `err`, `timing`, and `current` cases assert the exact refusal and no executed command. Linux maximum 1.349 s. Native Windows maxima were 1.870 s serial and 3.047 s in-package. |
| R1-F3.10 | Darkmatter `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` — Editor fixture. At most 5 s; cleared. | fixed | Separate editor documents preserve diagnostics, hover, completion, nullable rejection, and absence of effects, with a live tool control. The generated-verb case took 2.562 s serial and 3.897 s in the native package. The nullable case took 4.119 s in the native package. Linux focused maximum 1.828 s. |
| R1-F3.11 | Darkmatter `compose_report_diagnostics::other_families_report_their_positions_and_no_reference_details` — Report fixture. At most 5 s; cleared. | fixed | Ten separate report cases preserve exact code, status, document positions, and absent reference detail. Linux maximum 0.086 s. Native Windows maxima were 1.240 s serial and 0.623 s in-package. |
| R1-F3.12 | Claudine CLI research graph `signals` — Shipped fleet preview. At most 5 s; cleared. | fixed | A full graph and four bounded previews retain the complete signals roster and exact task and model results. Linux maximum 2.013 s. Native Windows maxima were 2.511 s serial and 4.277 s in-package. |
| R1-F3.13 | Related Claudine refusal and control cases keep exact live and dry-run assertions within bounded tests. | fixed | Thirty-eight split cases preserve live and dry-run refusal and positive controls. Linux focused checks passed. The complete native refusal module passed 43 tests, maximum 3.907 s. |
| R1-F3.14 | All shipped fleet graph and preview cases preserve coverage of the complete roster in bounded tests. | fixed | Each shipped fleet has its full graph control and bounded previews. The roster guard asserts exact ordered coverage for all three sources. The Linux module passed 124 tests and the native Windows module passed its 121 selected tests, maximum 4.682 s. |
| R1-F3.15 | Related Darkmatter child-warning and denial cases preserve warning counts, output, and effect checks in bounded tests. | fixed | Fifty split warning and denial cases retain the expected warning counts, refusal, and absence of effects. The native Windows module passed all 83 selected cases, maximum 1.023 s. The Linux focused maximum was 0.140 s. |
| R1-F3.16 | Related diagnostic report families preserve independent position and detail assertions in bounded tests. | fixed | The related report cases retain independent position, document, and policy assertions. The native module passed all 27 cases, maximum 1.016 s. The 17 related Linux cases passed, maximum 0.329 s. |
| R1-F3.17 | The editor depth control and generated, nullable, and variadic probes preserve document-specific editor results within the timing budget. | fixed | The depth-four control keeps distinct editor paths and hover assertions, observes no effects, and retains the live counter control. Linux took 1.881 s and the native package case took 2.983 s. The complete native editor module passed 42 tests. |
| R1-F3.18 | Task-input precedence approval cases keep their live and dry-run assertions within the same timing budget. | clean | All seven native Windows serial baseline cases passed at 2.803–2.934 s. The repaired candidate passed all seven at 2.794–3.360 s, with the same exact output and launch assertions. |
| R1-F3.19 | The production-source transport guard stays within the L1 timing budget and checks every registered scan. | clean | The first native lint invocation took 5.374 s and the loaded package run took 6.263 s. An individual native sample passed in 3.477 s and updated native `just lint` ran the unchanged complete guard in 3.511 s. The exact scan assertions passed each time. |
| R1-F3.20 | Late-template shell approval checks each decision and its saved rules within the L1 timing budget. | fixed | Native baseline package 8.017 s and individual 3.97 s. One discovered candidate now serves five independent permission directories and caches, each asserting exactly one prompt and the saved rules. Linux final 0.195 s, native serial 0.683 s, native final package 1.197 s. |
| R1-F3.21 | The corresponding resolved-site approval test covers all decisions without re-capturing its request. | clean | The native full run completed in 2.298 s. One request serves every decision; each gets a fresh configuration directory and asserts the offered rules, exact command, saved rules, and permit or denial outcome. |
| R1-F3.22 | The shell-program approval matrix covers every adapter, lifecycle event, and command shape within the L1 timing budget. | fixed | Earlier native package had 74 cases at or above 5 s, max 15.633 s. Reused preparation preserves 96 cases × five isolated decisions and ten single-command boundaries. Linux focused 109 passed, max 1.434 s. Native serial 106 passed, max 1.476 s. The final native package passed those 106 and the first-task control, max 2.199 s. |
| R1-F3.23 | Conditional shell-state scaling retains exact branch, step, and copy counts within the L1 timing budget. | clean | The native package took 5.071 s at 100% CPU with eight runnable threads queued on 12 cores. The single native case passed in 3.12 s and Linux full took 1.673 s. All three sizes must stay together to measure both increments. |
| R1-F3.24 | Inline-template owner preparation covers all six sites, four value shapes, and three build routes within the L1 timing budget. | fixed | Native baseline package 5.158 s and individual 6.32 s. Six site tests retain the complete four-value and three-build grid, with a roster guard. All seven passed, max 1.206 s in final Linux, 1.717 s in native serial, and 1.990 s in the final native package. |
| R1-F3.25 | The occurrence-matrix tolerance case asserts the full, reduced, and repaired diagnostic counts within the L1 timing budget. | fixed | Earlier native package 7.393 s and serial 5.835 s. Each of the 16 combinations now exercises its original, reduced, and repaired counts in independent launches with the same status assertions. Linux focused 48 passed (max 1.475 s), the native replacements passed serially at 1.585–1.864 s, and all 48 passed in the native package (max 1.679 s). |
| R1-F3.26 | The task-file child start test preserves exact entry and matching outcomes within the L1 timing budget. | clean | Earlier Linux package 5.052 s under load, individual 3.296 s, and later package 3.500 s. Native loaded package 6.960 s, individual 4.690 s, and updated package 4.599 s. The exact entry-event assertions passed. |
| R1-F3.27 | The task-file sequence finalize test preserves exact following-sibling state within the L1 timing budget. | clean | Earlier Linux package 5.007 s under load, individual 3.318 s, and later package 3.313 s. Native loaded package 6.823 s, individual 4.637 s, and updated package 4.653 s. The exact following-sibling assertions passed. |
| R1-F3.28 | First-position shell commands read a literal property as written within the L1 timing budget. | clean | Native earlier loaded package 6.049 s, updated individual 4.078 s, and updated package 4.184 s. The 12-core rig read 99% CPU and a runnable queue of 15 during the earlier CLI phase. Each run checked the exact literal output. |
| R1-F3.29 | Frozen implementation-prompt routes keep their exact recorded commands and avoid repeated executable copies in each fixture. | fixed | Earlier native package empty-default 11.926 s, six siblings 5.123–8.228 s. The fixture links immutable binaries where supported with a copy fallback. All seven passed with the same exact launches and commands and no real commits. Maxima were 1.959 s in the Linux slice, 2.844 s in native serial, and 3.480 s in the updated native package. |
| R1-F3.30 | CLI refusal and sequence fixture siblings share immutable recorder and provider binaries while keeping their per-fixture state separate. | fixed | The relevant CLI suites share immutable installers for their provider, recorder, and echo fixtures. Linux focused 158 passed. The recorder tests remain selected in L1, both passed exactly, and the tier audit reported zero stranded tests. Native Windows passed all 552 selected cases across the four affected suites, maximum 4.184 s. |
| R1-F3.31 | The Darkmatter repository migration guard scans the complete declared scope within the L1 timing budget. | fixed | Earlier native package 10.796 s and serial 6.105 s. Four disjoint regions constrain Git and filesystem work. Their union matches independent expected paths and the unrestricted and unfiltered controls, including edited, ignored, untracked, and prompt files. Maxima were 0.134 s in Linux, 0.824 s in native serial, 1.222 s in the six-worker native package, and 0.966 s in the final three-worker package. |
| R1-F3.32 | The renamed-trigger guard scans its complete declared scope within the L1 timing budget. | fixed | Earlier native package 10.961 s and serial 2.361 s. Canonical starting paths, listed no-follow entry types, and a file-level gate avoid redundant filesystem and line work while preserving exact positives and negatives. Linux workspace 0.208 s, updated native serial 0.750 s, six-worker native package 0.846 s, and final three-worker package 4.692 s. |
| R1-F3.33 | Native package timing for `claudine-cli::l1 doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_the_human_report_and_is_left_without_fix` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.017 s. The individual check passed in 3.551 s. The three-worker package passed in 3.697 s. |
| R1-F3.34 | Native package timing for `claudine-cli::l1 doctor::a_repair_blocked_by_a_held_lock_fails_in_both_formats_keeps_every_file_and_a_retry_repairs_it` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.333 s. The individual check passed in 4.240 s. The three-worker package passed in 4.374 s. |
| R1-F3.35 | Native package timing for `claudine-cli::l1 doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.745 s. The individual check passed in 3.843 s. The three-worker package passed in 4.063 s. |
| R1-F3.36 | Native package timing for `claudine-cli::l1 dry_run_body_mode::a_group_with_a_failed_start_cannot_register_the_earlier_write_back` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.143 s. The individual check passed in 3.037 s. The three-worker package passed in 3.152 s. |
| R1-F3.37 | Native package timing for `claudine-cli::l1 dry_run_body_mode::a_prompt_file_accepts_the_suggested_provider_flag_or_its_own_mapping` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.922 s. The individual check passed in 3.418 s. The three-worker package passed in 3.588 s. |
| R1-F3.38 | Native package timing for `claudine-cli::l1 dry_run_body_mode::admitted_group_from_whole_root_reference_registers` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.128 s. The individual check passed in 3.533 s. The three-worker package passed in 3.697 s. |
| R1-F3.39 | Native package timing for `claudine-cli::l1 dry_run_body_mode::admitted_standalone_task_group_registers` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.328 s. The individual check passed in 3.768 s. The three-worker package passed in 3.933 s. |
| R1-F3.40 | Native package timing for `claudine-cli::l1 dry_run_body_mode::referenced_group_conflict_precedes_competing_group` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.000 s. The individual check passed in 3.531 s. The three-worker package passed in 3.703 s. |
| R1-F3.41 | Native package timing for `claudine-cli::l1 dry_run_body_mode::referenced_registering_group_respects_capacity` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.125 s. The individual check passed in 3.674 s. The three-worker package passed in 3.855 s. |
| R1-F3.42 | Native package timing for `claudine-cli::l1 dry_run_body_mode::rejected_group_from_whole_root_reference_does_not_register` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.141 s. The individual check passed in 3.673 s. The three-worker package passed in 3.871 s. |
| R1-F3.43 | Native package timing for `claudine-cli::l1 dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.293 s. The individual check passed in 3.733 s. The three-worker package passed in 3.910 s. |
| R1-F3.44 | Native package timing for `claudine-cli::l1 dry_run_body_mode::rejected_standalone_task_group_does_not_register` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.453 s. The individual check passed in 4.048 s. The three-worker package passed in 4.212 s. |
| R1-F3.45 | Native package timing for `claudine-cli::l1 dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` meets the L1 budget. | clean | The six-worker native run passed its assertions in 6.032 s. The individual check passed in 4.312 s. The three-worker package passed in 4.398 s. |
| R1-F3.46 | Native package timing for `claudine-cli::l1 dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.342 s. The individual check passed in 3.788 s. The three-worker package passed in 3.881 s. |
| R1-F3.47 | Native package timing for `claudine-cli::l1 dry_run_body_sections::earlier_sequence_finalize_adds_section` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.138 s. The individual check passed in 3.645 s. The three-worker package passed in 3.781 s. |
| R1-F3.48 | Native package timing for `claudine-cli::l1 dry_run_body_sections::earlier_sequence_success_adds_section` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.040 s. The individual check passed in 3.603 s. The three-worker package passed in 3.838 s. |
| R1-F3.49 | Native package timing for `claudine-cli::l1 dry_run_body_sections::entry_merges_literal_section` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.464 s. The individual check passed in 3.769 s. The three-worker package passed in 3.969 s. |
| R1-F3.50 | Native package timing for `claudine-cli::l1 dry_run_body_sections::entry_replaces_blank` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.192 s. The individual check passed in 3.664 s. The three-worker package passed in 3.684 s. |
| R1-F3.51 | Native package timing for `claudine-cli::l1 dry_run_body_sections::prompt_success_adds_section` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.377 s. The individual check passed in 3.728 s. The three-worker package passed in 3.957 s. |
| R1-F3.52 | Native package timing for `claudine-cli::l1 dry_run_body_sections::root_start_adds_section` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.270 s. The individual check passed in 3.524 s. The three-worker package passed in 3.739 s. |
| R1-F3.53 | Native package timing for `claudine-cli::l1 dry_run_body_sections::task_file_references_rewritten_sequence` meets the L1 budget. | clean | The six-worker native run passed its assertions in 6.066 s. The individual check passed in 4.375 s. The three-worker package passed in 4.651 s. |
| R1-F3.54 | Native package timing for `claudine-cli::l1 dry_run_collection_deferrals::a_map_beside_an_unrelated_write_composes` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.023 s. The individual check passed in 3.699 s. The three-worker package passed in 3.741 s. |
| R1-F3.55 | Native package timing for `claudine-cli::l1 dry_run_collection_deferrals::a_map_transform_reading_outputs_is_not_checked` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.195 s. The individual check passed in 3.745 s. The three-worker package passed in 3.790 s. |
| R1-F3.56 | Native package timing for `claudine-cli::l1 dry_run_collection_deferrals::inline_item_binding::a_sequence_inline_prompt_map_reading_its_item_is_not_an_undeclared_read` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.071 s. The individual check passed in 3.621 s. The three-worker package passed in 3.768 s. |
| R1-F3.57 | Native package timing for `claudine-cli::l1 dry_run_dropped_optionals::a_referenced_documents_body_step_refuses_its_invalid_optional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.043 s. The individual check passed in 3.324 s. The three-worker package passed in 3.447 s. |
| R1-F3.58 | Native package timing for `claudine-cli::l1 dry_run_dropped_optionals::an_inline_prompt_task_refuses_its_documents_invalid_optional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.293 s. The individual check passed in 3.329 s. The three-worker package passed in 3.480 s. |
| R1-F3.59 | Native package timing for `claudine-cli::l1 dry_run_group_scope::a_catalog_entry_leg_bracket_read_is_conditional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.206 s. The individual check passed in 3.794 s. The three-worker package passed in 3.926 s. |
| R1-F3.60 | Native package timing for `claudine-cli::l1 dry_run_group_scope::a_catalog_entry_leg_dotted_read_is_conditional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.005 s. The individual check passed in 3.798 s. The three-worker package passed in 3.968 s. |
| R1-F3.61 | Native package timing for `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_bracket_read_is_conditional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.107 s. The individual check passed in 3.795 s. The three-worker package passed in 4.022 s. |
| R1-F3.62 | Native package timing for `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_dotted_read_is_conditional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.177 s. The individual check passed in 3.853 s. The three-worker package passed in 3.975 s. |
| R1-F3.63 | Native package timing for `claudine-cli::l1 dry_run_group_scope::a_group_file_leg_parenthesized_read_is_conditional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.263 s. The individual check passed in 3.841 s. The three-worker package passed in 4.051 s. |
| R1-F3.64 | Native package timing for `claudine-cli::l1 dry_run_group_scope::an_inline_prompt_on_a_leg_is_conditional` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.027 s. The individual check passed in 3.479 s. The three-worker package passed in 3.614 s. |
| R1-F3.65 | Native package timing for `claudine-cli::l1 dry_run_initialized_files::a_templated_sequence_inline_prompt_inclusion_is_not_checked::generated` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.113 s. The individual check passed in 3.531 s. The three-worker package passed in 3.631 s. |
| R1-F3.66 | Native package timing for `claudine-cli::l1 dry_run_interactive_session::model_presence::inline_task::populated` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.136 s. The individual check passed in 3.472 s. The three-worker package passed in 3.627 s. |
| R1-F3.67 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_body_interpolation_on_the_step_position_passes_both_runs_in_every_spelling::s0` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.020 s. The individual check passed in 3.435 s. The three-worker package passed in 3.581 s. |
| R1-F3.68 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.199 s. The individual check passed in 3.421 s. The three-worker package passed in 3.532 s. |
| R1-F3.69 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s0` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.435 s. The individual check passed in 3.449 s. The three-worker package passed in 3.539 s. |
| R1-F3.70 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s1` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.297 s. The individual check passed in 3.434 s. The three-worker package passed in 3.505 s. |
| R1-F3.71 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_loop_pass_value_is_known_only_at_launch_in_every_spelling::s2` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.043 s. The individual check passed in 3.374 s. The three-worker package passed in 3.511 s. |
| R1-F3.72 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_page_block_on_later_outputs_is_conditional_in_every_spelling::s3` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.224 s. The individual check passed in 3.448 s. The three-worker package passed in 3.716 s. |
| R1-F3.73 | Native package timing for `claudine-cli::l1 dry_run_later_state::a_root_body_step_on_later_outputs_is_the_probes_empty_body_in_every_spelling::s3` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.155 s. The individual check passed in 3.328 s. The three-worker package passed in 3.486 s. |
| R1-F3.74 | Native package timing for `claudine-cli::l1 dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s0` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.081 s. The individual check passed in 3.642 s. The three-worker package passed in 3.800 s. |
| R1-F3.75 | Native package timing for `claudine-cli::l1 dry_run_later_state::an_enum_property_on_a_true_step_position_passes_in_every_spelling::s1` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.005 s. The individual check passed in 3.649 s. The three-worker package passed in 3.872 s. |
| R1-F3.76 | Native package timing for `claudine-cli::l1 dry_run_later_state::an_enum_property_on_later_outputs_is_refused_by_discovery_and_not_judged_in_every_spelling::s2` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.035 s. The individual check passed in 3.450 s. The three-worker package passed in 3.553 s. |
| R1-F3.77 | Native package timing for `claudine-cli::l1 dry_run_later_state::schema_after_a_write_of_its_key_is_not_judged` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.282 s. The individual check passed in 3.701 s. The three-worker package passed in 3.934 s. |
| R1-F3.78 | Native package timing for `claudine-cli::l1 dry_run_later_state::schema_after_an_unrelated_write_is_the_proven_constraint` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.164 s. The individual check passed in 3.415 s. The three-worker package passed in 3.688 s. |
| R1-F3.79 | Native package timing for `claudine-cli::l1 dry_run_later_state::with_chain_to_a_written_key_is_known_at_the_tasks_turn` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.158 s. The individual check passed in 3.675 s. The three-worker package passed in 3.844 s. |
| R1-F3.80 | Native package timing for `claudine-cli::l1 dry_run_later_state::with_chain_under_another_name_is_known_at_the_tasks_turn` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.102 s. The individual check passed in 3.632 s. The three-worker package passed in 3.810 s. |
| R1-F3.81 | Native package timing for `claudine-cli::l1 dry_run_later_state::with_literal_under_a_write_of_its_key_passes_both_runs` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.111 s. The individual check passed in 3.651 s. The three-worker package passed in 3.809 s. |
| R1-F3.82 | Native package timing for `claudine-cli::l1 pi_managed_rpc::automatic_help_turned_off_by_environment_prints_nothing_and_stops_the_same` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.242 s. The individual check passed in 4.131 s. The three-worker package passed in 4.396 s. |
| R1-F3.83 | Native package timing for `claudine-cli::l1 section_value_origin::a_task_with_section_is_cited_at_its_supplier` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.082 s. The individual check passed in 4.389 s. The three-worker package passed in 4.549 s. |
| R1-F3.84 | Native package timing for `darkmatter-lsp::l1 current_member_diagnostics::sequence_task_guard` meets the L1 budget. | clean | The six-worker native run passed its assertions in 5.579 s. The individual check passed in 4.464 s. The three-worker package passed in 4.631 s. |
| R1-F3.85 | Native package timing for `claudine::l1 context_construction_guard::production_source_builds_contexts_only_through_the_builder` meets the L1 budget. | unresolved | The guard took 5.389 s in the final three-worker native package, 0.941 s in the preceding six-worker package, and 0.678 s in the one-worker exact recheck. All assertions passed. The native sample was 30.8–46% CPU with an empty runnable queue on 12 cores, so the load allowance did not apply. Profile the native filesystem walk, source reads, and lexical scan, and verify the repair in a full package run within five seconds. |
| R1-F4 | Native Windows lint still fails on oversized error results. Large stored error payloads can make native Windows result layouts exceed Clippy’s limit. | fixed | Native Windows baseline reproduced 21 result-size diagnostics and the first layout repair surfaced six DMLS diagnostics. The complete updated `just lint` passed in both Darkmatter (155 s) and Claudine (227 s). Linux full Darkmatter tests and lint passed, and native size guards passed at 0.040 and 0.033 s. |
| R1-F4.1 | Darkmatter [`DataError`](darkmatter/lib/src/markdown/compose/expression/data/error.rs:72) — Native Windows library lint. No result-size errors. | fixed | Boxed optional tabular data retains `ContractMismatch`, the typed coercion failure, `/0/b`, raw offset 6, and the projected code and location in the load-data tests. The complete native Darkmatter `just lint` passed. |
| R1-F4.2 | Darkmatter [`YamlBlockError`](darkmatter/lib/src/markdown/yaml_block.rs:34) — Same gate. No result-size errors. | fixed | The shared Markdown error shrink leaves `YamlBlockError::MarkdownParse` and its typed malformed YAML control intact. The complete native Darkmatter `just lint` passed. |
| R1-F4.3 | Darkmatter [`FrontmatterRepairError`](darkmatter/lib/src/markdown/cleanup/frontmatter.rs:36) — Same gate. No result-size errors. | fixed | The shared Markdown error shrink leaves `FrontmatterRepairError::Extraction` and its transparent cause intact. Frontmatter repair tests preserve typed refusals and unrepairable YAML diagnostics. The complete native Darkmatter `just lint` passed. |
| R1-F4.4 | Darkmatter [`LeafLocateError`](darkmatter/lib/src/markdown/hash/write.rs:554) — Same gate. No result-size errors. | fixed | The malformed leaf test still returns `LeafLocateError::Document` with the input path and no attempted edit. The complete native Darkmatter `just lint` passed. |
| R1-F4.5 | Darkmatter [`FileTreeError`](darkmatter/lib/src/markdown/reference/file_tree/mod.rs:50) — Same gate. No result-size errors. | fixed | File tree constructor and snapshot tests preserve Markdown error delegation and distinguish path and file failures. The complete native Darkmatter `just lint` passed. |
| R1-F4.6 | Darkmatter [`TocLinkingError`](darkmatter/lib/src/markdown/compose/toc_linking/types.rs:26) — Same final attempt, after compacting invalid-glob text. No result-size errors; recorded clean sibling. | clean | The 21-diagnostic Windows baseline reported no TOC result-size warning. The existing compact payload and `invalid_glob_shows_pattern_and_message` pass their focused check. |
| R1-F4.7 | The shared Markdown error payload fits native Windows and keeps typed schema details and source chains intact. | fixed | Boxed optional description preserves author and problem text. The new guard checks the 136-byte workspace limit, and schema tests downcast `Error::source()` directly to `SchemaError`. The complete native Darkmatter `just lint` passed. |
| R1-F4.8 | The language server’s shared schema assembly error fits the native Windows result budget and retains diagnostic and source details. | fixed | One shared typed schema error reaches the overlay and slot caches. The 23-test Linux slice covered layout, ranged causes, passive refusal, and authorized slot validation. The native Windows layout case passed in 0.033 s and the full area lint passed. |
| R1-F4.9 | The error-size regression guard accepts every size permitted by the workspace’s Clippy limit. | fixed | The exact native pre-edit guard reproduced a 136-byte `DataError`. Both guards now use the inclusive workspace Clippy limit without changing the compact representations. The Linux suite passed. The native package passed the shared error and assembly guards in 0.040 and 0.033 s. |
| R1-F5 | Skill and source comments retain superseded sequence behavior. Reference material can continue to describe superseded sequence contracts. | fixed | The original focused Linux runs passed 148 and 2 cases. The repaired help-check consumer passed exactly at 0.074 s and in the 19-test scope and help slice. Normal help and the renderer test verify the 0 / 1 / 2 contract for all three commands. |
| R1-F5.1 | The repo skill describes the 0 / 1 / 2 dry-run exit contract. | fixed | `cli-commands.md` states clean or informational 0, warning-only 1, and error or usage 2. Focused status tests cover each case. |
| R1-F5.2 | Referenced-state test module docs explain caller inheritance and isolation. | fixed | The module introduction explains child-authored values, caller inheritance, isolation, and explicit inputs. Its live child scope tests passed. |
| R1-F5.3 | Executable-key documentation describes all forms without a fragile count. | fixed | The documentation links to the canonical executable key list. The registration parity test covers every executable and option. |
| R1-F5.4 | Sibling references agree with the shipped contracts. | clean | The sequence guide, composition dry-run topic, caller CLI table, and runtime check classifier already agree. The wrapper-only `NotLaunched` status applies to a different preview route. Roster-only documentation correctly refers to the declaring owner. |
| R1-F5.5 | Referenced sequence template tests describe the current caller input precedence. | fixed | The template section describes direct and root roster fallback and nested, group-leg, and task-file inheritance. The corresponding live cases passed. |
| R1-F5.6 | Generated `compose --help` states the dry-run 0 / 1 / 2 contract. | fixed | The rebuilt `compose --help` visibly lists 0, 1, and 2 with their outcome meanings. |
| R1-F5.7 | Generated `inline-compose --help` states the dry-run 0 / 1 / 2 contract. | fixed | The rebuilt `inline-compose --help` visibly lists 0, 1, and 2 with their outcome meanings. |
| R1-F5.8 | The repo skill CLI reference states the same dry-run exit contract. | fixed | The repo CLI reference describes all three dry-run statuses and agrees with the tested result classes. |
| R1-F5.9 | The canonical output topic documents the dry-run warning exit status. | fixed | The canonical output table now includes warning-only exit 1 and agrees with its existing report description. |
| R1-F5.10 | The library caller-inheritance test comments distinguish root roster ownership from child calls. | fixed | Library template and discovery test comments distinguish the declaring roster from a called sequence. Focused cases affirm root-owned values and an inherited input satisfying a called child’s schema. |
| R1-F5.11 | The repo skill index records the warning-only dry-run status. | fixed | The repo skill index includes warning-only exit 1. The warning-only dry-run test passed. |
| R1-F5.12 | The caller skill explains authored input inheritance for referenced children and root roster ownership. | fixed | The caller sequence skill explains the inherited inputs for referenced templates, guards, and events. Its description agrees with the canonical sequence topic and live child tests. |
| R1-F5.13 | The fleet research guide identifies the shared roster as the root sequence source when describing its values. | fixed | The fleet guidance identifies the shared roster as a root source and explains how its template receives the root’s runtime write. |
| R1-F5.14 | Generated `sequence --help` states the same 0 / 1 / 2 contract as compose and inline-compose. | fixed | The rebuilt `sequence --help` visibly lists 0, 1, and 2 with the same meaning as both compose commands. |
| R1-F5.15 | The repo skill’s template guidance distinguishes root roster values from folded child inputs. | fixed | The repo skill’s template guidance distinguishes root roster ownership from folded child inputs. Both root and nested-call focused cases passed. |
| R1-F5.16 | The help-routing test distinguishes the compact help from the long manual using the current shared dry-run wording. | fixed | The exact Linux test reproduced the obsolete sentinel at 0.036 s and passed in 0.074 s with the replacement. Native Windows passed in 0.112 s. The test checks both help spellings and compact 0 / 1 / 2 outcomes for all three commands. |

### Outcome

**Partial** after 4 h 49 min 3 s.

5 total = 4 fixed + 0 already fixed + 0 blocked + 1 unresolved + 0 disputed.

- **R1-F3**. Clear the remaining timing failures and verify both native Windows L1 suites.
- **R1-F3.85**. Profile `context_construction_guard::production_source_builds_contexts_only_through_the_builder` in `claudine::l1` on native Windows and verify it stays within five seconds in the package suite.

- Linux `NEXTEST_TEST_THREADS=8 just test --max-fail 6` passed 16,554 Claudine tests (maximum 4.403 s) and 19,285 Darkmatter tests (maximum 4.501 s).
- Linux `just lint` passed in Claudine and Darkmatter. `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 sequence_review_screen sequence_container_ctrl_c` passed seven detached Claudine terminal checks.
- `just check-tier-coverage claudine darkmatter` found zero stranded tests. `just publish-skills` published `use-claudine`.
- Native Windows `just lint` passed in both areas on the final source. Focused native timing covered the recorded review cases, the occurrence split, and the repository-scan changes. The Windows validation used the existing revision with the source patch on an isolated checkout, preserving the signing requirement.
- Native Windows `NEXTEST_TEST_THREADS=3 just test --status-level pass --max-fail 6` completed both full package runs. Claudine passed 15,298 of 15,298 selected tests, maximum 5.389 s, with 1 timing failure. Darkmatter passed 19,198 of 19,198 selected tests, maximum 4.692 s.
- Native Windows one-worker exact timing recheck through `just test`. `context_construction_guard::production_source_builds_contexts_only_through_the_builder` passed in 0.678 s.
- `git diff --check` passed.
