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
created: 2026-12-03T11:45:36+00:00
spec: 2026-11-18-ergonomic-sequences/spec.md
implemented: false
description: A **feature** review of `2026-11-18-ergonomic-sequences/spec.md`
feature: 2026-11-18-ergonomic-sequences/review-3.md
previous: 2026-11-18-ergonomic-sequences/review-2.md
---

# Review 3: Ergonomic Sequences

The feature is **production ready**. Both findings from review 2 are
verified fixed, including the previously partial timing repair. No new
findings or author decisions remain.

## Previous Finding Verification

The required instances below are the repair ledgers' child rows. I checked
the implementation and assertions, ran the focused checks described below,
and inspected the retained test output. The repair's completion flags and
`result` properties were not treated as verification evidence. Neither
earlier review contains a human ruling.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F3 — Native Windows context-construction guard still exceeds the L1 time budget | Every review-2 ledger row R1-F3.1–R1-F3.114: original timing cases, replacement assertions, additional native cases, shared scanner and all named consumers | **verified fixed** | The actual native package log records 7,755 passing tests, the formerly failing Claudine guard at 0.392 s, and a maximum of 4.823 s. The scanner change removes repeated whole-tail UTF-8 validation and skips impossible token starts. An independent before/after probe found identical inventories and sanitized bytes for 1,780 production files across all 11 consumer roots. New Claudine and Darkmatter guard runs pass; the audit below accounts for every child row, including the loaded-host measurements. | None. This closes the partial repair carried from review 1; it is not a new sibling. |
| R2-F1 — Operations section still promises operation on every step | Every review-2 ledger row R2-F1.1–R2-F1.14: canonical prose and tables, allowed/refused calls, group defaults, CLI and composition references, both skill audiences, schema guidance and adjacent completion-verdict prose | **verified fixed** | Read each named surface against the spec's executable/option contract. The Operations paragraph now names only composition tasks and links to the option table. Public graph and discovery tests pass for both `operation` and `flow`, including `prompt:` dispatch to Markdown/data sequences and ignored group defaults. The published caller skill carries the same target qualification. | None. No original instance or newly discovered sibling remains. |
| R1-F1 — Inline child sequences read the parent's lifecycle state | R1-F1.1–R1-F1.25, already closed by review 2 | **verified fixed** | The child runner creates its own live frontmatter from folded inputs; initialize/start/finalize, guards, loop gates, descendants and upward writes use that scope. The 196-test selected-source/referenced-state run and the scaling/container/pre-warm checks pass. Explicit inputs still cross isolated boundaries. | None; previous closure remains valid. |
| R1-F2 — Child sequences in selected data rows fail during execution | R1-F2.1–R1-F2.33, already closed by review 2 | **verified fixed** | `AuthoredTask` retains the selected file and row address separately from the consumer's reference context. All 55 selected-source CLI cases pass across six formats, three child dispatches and the additional group/task/operator/frozen-plan controls. Scoped graph and CLI grammar checks also pass. | None; previous closure remains valid. |
| R1-F4 — Native Windows lint still fails on oversized error results | R1-F4.1–R1-F4.9, already closed by review 2 | **verified fixed** | Checked the boxed data and Markdown payloads, their four wrappers, TOC representation, shared language-server cause and inclusive size assertions. New error-layout/rendering checks pass. The retained full Darkmatter output also verifies the typed schema source chain; the repair keeps typed causes rather than replacing them with text or suppressing lint. | None; previous closure remains valid. |
| R1-F5 — Skill and source comments retain superseded sequence behavior | R1-F5.1–R1-F5.16, already closed by review 2 | **verified fixed** | The named help/skill/output references retain the 0/1/2 dry-run contract; source and template guidance distinguish a root roster source from a child call. The new dry-run, inheritance, template and fleet checks agree. R2-F1 was the additional documentation instance found by review 2 and is now independently closed above. | None; previous closure remains valid. |

### Timing and scanner instance audit

This table accounts for all 114 timing/scanner child rows without repeating
their long test names from review 2. Existing native results are identified
as retained measurements; this review did not rerun Windows tests.

| Required child rows | Verification evidence |
| --- | --- |
| R1-F3.1–.18 | Inspected bounded replacement tests and retained native output for refusals, child warnings, fleet previews, list parity, forbidden shell roots, editor/report cases and task-input precedence. Assertions remain present. New task grammar, CLI grammar, inheritance, isolation and fleet runs pass. Fleet batches retain the ordered-roster guard, so splitting cannot silently omit a provider. |
| R1-F3.19–.25 | Checked the transport scanner, reused approval preparation, fresh permission directories, shell-program matrix, conditional-state work counters, owner-template site roster and split occurrence cases. Retained package/isolated output meets the stated timing rule. The new scaling and owner-template runs retain their count and coverage assertions. The new native package maximum is the conditional-state case at 4.823 s. |
| R1-F3.26–.32 | Checked the task-file event assertions, literal shell output, immutable executable hard-link/copy fixture setup, complete source-region migration scan and trigger-spelling controls. Retained full Linux and native output shows the required cases passing; source/fixture isolation and the original assertions remain intact. |
| R1-F3.33–.84 | Reconciled the 52 named doctor, dry-run, interactive/model, provider and editor timing observations with retained native package output and the passing full Linux output. These cases remain declared in their running targets. The scanner repair neither removes their assertions nor changes their tier. |
| R1-F3.85 | Read the actual native Claudine package output: `context_construction_guard::production_source_builds_contexts_only_through_the_builder` passes at **0.392 s**. The package's 7,755 tests have no five-second violation. This review's new Linux guard passes at **0.232 s**. |
| R1-F3.86–.87 | Read the unchanged scanner predicates and allowance checking. The planted fixture independently expects retained calls after raw strings, byte strings, Unicode/escaped character literals and lifetime syntax, and excludes test-only/path modules. It passes. The independent before/after source probe compares full maps, not just counts: **1,780 byte-identical files over 11 roots**, including 512 Claudine library files. |
| R1-F3.88–.93 | Checked complete source inventories and exact allowances for Claudine CLI/generator, Darkmatter library/CLI/language server, Messenger library/CLI, Simplified Schema full/minimal configurations and Biscuit File consumers. The retained full Linux runs pass each named guard; new Claudine/Darkmatter guard runs and the independent inventory comparison confirm the shared repair preserves their inputs. |
| R1-F3.94–.98 | New Claudine path, lifecycle and type-ownership guard runs pass, including independently expected positive/refused controls. The code still reads the shared scanner and exact allowances. |
| R1-F3.99–.106 | New Darkmatter context, path, dependency, schema-language, type-ownership and spawn guard runs pass. The retained complete Darkmatter run verifies the semantic-results and glob guards as well. Their source inventories are also in the independent byte comparison. |
| R1-F3.107–.112 | Read the unchanged Biscuit File/Simplified Schema path and dependency checks, Darkmatter CLI path controls and Claudine CLI's separate sanitizer consumers. All appear in the retained passing package output. No allowance, source root or assertion was removed by the repair. |
| R1-F3.113 | Actual native Darkmatter CLI package duration **5.964 s**. The retained host sampler reports 96.4–99.9% CPU and a runnable queue of 8–28 on 12 logical processors; the exact isolated measurement is **3.535 s**. This satisfies the review's loaded-host rule. |
| R1-F3.114 | Actual native package duration **5.061 s** under the same measured load, and exact isolated duration **4.193 s**. The assertions pass and the loaded-host rule is satisfied. |

The retained raw evidence is under
`/tmp/ergonomic-review-2-checks.WypqgD/`, particularly
`windows-claudine.log`, `windows-darkmatter-cli.log`,
`windows-darkmatter-load.log`, the two `windows-isolated-*.log` files and
the five area `*-test.log` files. Earlier native replacement measurements
are retained under `/tmp/ergonomic-review-repair.nkmIFo/`. These are local
review evidence, not newly produced cross-OS results.

### Task-option instance audit

| Required child rows | Verification evidence |
| --- | --- |
| R2-F1.1, .4, .7, .9, .10, .14 | Read canonical Operations, executable/options/group tables, target-format descriptions and completion-verdict qualification. Every passage describes composition-document options separately from child-sequence dispatch. The public group test checks four composition legs, a shell and both child-sequence target classes. |
| R2-F1.2–.3 | Public controls verify all four eligible composition dispatches and eight refused executable/target forms. Each control succeeds before the option is added. Both `operation` and `flow` receive the exact `composition.task_option_invalid` result, executable identity, file and authored/graph property through discovery and graph preparation. |
| R2-F1.5, .8, .11–.13 | Read CLI/environment/frontmatter/schema guidance, source comments and both skill audiences. The installed `use-claudine/sequences.md` qualifies `prompt:` by its compose/inline-compose target, matching its canonical source. The repair's actual publication log confirms successful publication. |
| R2-F1.6 | New dry-run checks retain statuses 0/1/2. Public grammar and fleet tests retain executable classification, group-default scope and ordered root-roster ownership; inline/referenced execution checks retain inheritance. Retained full output verifies compact help routing. |

## Unblocked Findings

None.

## Blocked Findings

None.

## Spec Review and Verification Levels

The review covered the spec and both completed spikes, the current
implementation and the previous repair changes. No requirement was added
from documentation or from a stronger interpretation of configuration
formats. Existing implementation decisions remain within the spec's
authorized choices.

| User-facing requirement | Appropriate verification level | Evidence reviewed |
| --- | --- | --- |
| Eight executables, plain-reference restrictions, authored classification, per-executable options and supported source formats | L1 public API and CLI | New public task-grammar and 215-case CLI grammar runs pass, including target classes, option placement and located refusals. |
| Defined/default precedence, null clearing, isolation at both edges, inline/referenced equivalence and upward writes | L1 public preparation/execution and recorded CLI launches | New referenced-state, selected-source, provider/model, owner-template and container cases pass with exact values, outputs and launch identities. |
| Property isolation lowering across all five forms, round trips and forbidden placements | L1 public schema API | Fourteen focused Simplified Schema tests pass. Current shipped-schema verification passes; the preparation revision has advanced beyond the required original revision bump. |
| Sticky isolation through schema pruning and four Darkmatter inheritance sites; caller-relative defaults | L1 public composition/discovery/reference APIs | Read all four consumers and schema extraction before pruning. New isolation/default-origin checks pass, including baseline-free callers and retained partial compatibility. |
| Recursive provider checks, ordered runtime writes, dynamic targets, cycle handling and silent refusal | L1 public preparation and CLI; L2 for the terminal branch | Provider/dry-run checks retain nested trails, causal write evidence and dynamic advisories. Actual tmux execution verifies silent refusal before work. |
| Six-tier models, ten passive configuration adapters, limits, environment rules, memoization and diagnostic deduplication | L1 public lookup/selection and recorded CLI launches | New lookup/provider/model checks pass. Read candidate planning, shared format/field validation, read caps, cache keys and launch forwarding. No ambient lookup or new dependency was introduced in the resolver. |
| Tier-6 forwarding after overlays and child `MODEL` matching forwarded argv | L1 launch preparation and CLI | Read final-overlay ordering and the forwarding predicate. Retained full execution-preparation/MCP controls and new planned-model launch checks verify model provenance and the absence of a forwarded/exported placeholder. |
| Dry-run statuses, CLI conflicts, informational malformed-config fallthrough and no side effects | L1 CLI | All 151 dry-run cases pass with their exact statuses, diagnostic details, prompt previews and no-write/no-launch assertions. |
| Provider review rows, clipping/scrolling, submission, cancellation and read-only selections | L2 real terminal | Seven tmux tests execute, with backend proof `run=7 skip=0 panic=0`; row choices reach compiled offline providers. The spec preserves the existing picker and adds no terminal-encoder requirement. Existing L3 key tests remain declared; no L3 execution is claimed here. |
| Migrated research examples and complete provider coverage | L1 graph and hermetic CLI | New fleet tests verify full graphs, bounded previews, exact ordered rosters, model/provider selection and freshness behavior. |
| Test placement, running tiers and timing budget | Declared-target/tier audit and measured L1 runs | New five-area tier audit reports zero stranded tests. No newly run L1 test reaches five seconds. Retained full package/native measurements were checked separately above. |

### New commands and results

All new functional runs used the canonical `just`/nextest recipes on
Linux. CLI fixtures isolate home/workspace and use compiled offline
providers; no external provider was called. Temporary comparison programs
and logs live under `/tmp/`.

| Command or selected modules | Result |
| --- | --- |
| Claudine `just test-slice`: context/path/type guards and public `task_grammar` | 29 passed |
| Claudine slice: `sequence_selected_source`, `sequence_referenced_state` | 196 passed |
| Claudine slice: passive default models, provider prediction, `sequence_task_providers`, `sequence_planned_model` | 155 passed |
| Claudine slice: `dry_run_check` | 151 passed |
| Claudine `just test-cli sequence_grammar_matrix::` | 215 passed |
| Claudine slice: scaling, container state, pre-warm and lifecycle guards | 53 passed |
| Claudine slice: scoped graphs, owner templates and `research_sequence_artifacts` | 145 passed |
| Darkmatter slice: context/path/dependency/type/schema-language/spawn guards | 69 passed |
| Darkmatter slice: isolated keys/inheritance, data-default origins and Markdown error layouts/rendering | 34 passed |
| Simplified Schema `just _test simplified-schema --features work-counters,terminal isolated` | 14 passed |
| Claudine `BISCUIT_TEST_LEVEL_REQUIRED=2 BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2 sequence_review_screen sequence_container_ctrl_c` | Seven CLI tests passed in detached tmux. The command subsequently exits 1 because the same required-backend setting reaches the generator, where the filter selects zero tests; this is not reported as a successful whole-area recipe. |
| Root `just check-tier-coverage claudine darkmatter simplified-schema biscuit-file messenger` | Zero stranded tests |
| Claudine `just shipped-schemas --check` | Passed, including lower-artifact freshness prerequisites |
| Independent old/new source-sanitizer comparison | Full maps equal for 1,780 files across 11 production roots |
| `git diff --check` | Passed |

There were **1,061 passing selected L1 executions and seven actual L2
executions**. Full package/lint and native results cited in the previous
finding audit are retained repair evidence, not additional runs by this
review. A filter typo was refused before executing tests and corrected.
No test assertion failed or needed a retry.

## Input Robustness Matrix

For authored sequence configuration, the default invalid-shape outcome
remains a located error before execution. The public task-grammar and CLI
grammar tests exercise the shared validators; each field does not need an
independent copy of the same matrix.

- **`with` and `default-values`:** absent and empty mappings contribute no
  values; whole null and non-mappings are refused. A mapping's null entry
  retains the declared clearing/default behavior. Root/inline/task-file/
  group-leg wiring and reserved-key refusals are exercised. Objects have no
  collection-element cells.
- **Executable options and classification markers:** option legality reads
  authored presence, including null, before payload validation. Authored
  null `prompt`/`sequence` markers classify as absent, as the spec requires.
- **Native provider model fields:** absent, null, empty and whitespace
  strings mean no configured model. Wrong document/intermediate/model
  types produce informational unreadable detail and fall through. Each
  provider has positive and invalid-type controls; the common extractor
  owns the other scalar shapes, with Pi's two-field merge checked separately.
- **Native provider loaders:** JSON, JSONC/JSON5, TOML and YAML duplicate,
  trailing-content and format-specific controls run through public lookup.
  Bounds, non-files, invalid UTF-8, fallthrough and deduplication are tested.
  Malformed native configuration is deliberately informational rather than
  an authored-sequence error.
- **Sequence loaders:** six supported formats retain their public grammar
  and selected-source controls, including malformed content, duplicate
  handling and located data addresses. JSONL/NDJSON intentionally skip blank
  lines while retaining record locations.

The requested smell search found no silent field filtering, defaulting or
discarded parse failure in the changed field validators/provider loaders.
The grammar's `filter_map(ExecutableField::from_key)` selects known
executable keys for mutual-exclusion checking; it does not discard malformed
field values.

## Recurrence

No new or remaining finding repeats an earlier class. The previously
recurring test-speed and documentation classes now have verified repairs
for their full required inventories.

## Implementation Record

No newly verified false statement in the implementation log requires an
in-place correction. Its old timing/lint failures describe pre-repair runs,
and the existing dated null-default correction agrees with the current
public grammar tests. There is no separate implementation record in this
feature directory. The spec was not edited.
