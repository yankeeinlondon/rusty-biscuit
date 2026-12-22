---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F2
      priority: high
      description: Generated explanations still travel as quoted detail and display notes
      result: fixed
    - id: R1-F3
      priority: high
      description: Authored body producers do not retain available excerpt context
      result: fixed
    - id: R1-F5
      priority: high
      description: Remaining slow tests lack the required bounded remediation record
      result: fixed
    - id: R2-F1
      priority: high
      description: Claudine frontmatter refusal siblings discard available authored sites
      result: fixed
human-review: true
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-07T16:01:37-08:00"
spec: 2026-12-05-event-templates-own-their-messages/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-event-templates-own-their-messages/spec.md`"
fix: 2026-12-05-event-templates-own-their-messages/review-2.md
previous: 2026-12-05-event-templates-own-their-messages/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-07T16:14:17-08:00"
human-review-items:
    - "The compiled Claudine registration now prepares its YAML kinds and checks declared types at first use instead of at every process start (`load_embedded_deferred`, R1-F5.8); a defect the build check missed would stop the first lookup instead of the load."
next: 2026-12-05-event-templates-own-their-messages/review-3.md
---

# Review 2: Event templates own their messages

The fix is **not production ready**. Three previous findings are verified
fixed; three are partially fixed. One new finding covers frontmatter excerpt
sites missed by the earlier sweep. All four open findings have a repair
direction within the spec; none needs an author decision.

This review includes the current uncommitted repairs. It checked the spec,
the implementation records, the previous review and its repair ledger,
producers and reporting wrappers, passive template preparation, presentation,
DMLS requests, the shipped catalog and gallery, and the relevant tests and
documentation. There are no earlier human rulings in this directory.

## Previous Finding Verification

The required instances below include the child rows added during repair,
not just the instances in the first review's original finding tables.
The verification commands and their limits are recorded below.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Human md lifecycle refusals bypass the event templates | R1-F1.1–R1-F1.8: three parser refusals in human/JSON output, removed-key control, Claudine refusals, rejected calls, other pre-execution conversions | **verified fixed** | All eight `compose_lifecycle_grammar_refusals` tests pass. `schema_key_hints` passes. Inspected the classified conversion in Darkmatter CLI `compose/lifecycle.rs`; the authored-source wrapper and rejected calls reach it. Claudine's initialize/no-session L1 controls and the eight named resume/shell L2 cases pass, retaining no-launch and cleanup assertions. | None. |
| R1-F2 — Generated explanations still travel as quoted detail and display notes | R1-F2.1–R1-F2.65, including the expanded schema-keyword, supplier, remote, action, and sequence sweeps | **partially fixed** | Checked the repaired projections and their typed facts through Darkmatter's producer tests and real `md` cases, Claudine's configuration and composition projections, supplier tests, sentence guards, catalog/gallery, and L2 refusals. The removed internal `description` quotations are gone; keyword refusals use structured facts; supplier and search explanations have typed operands. Source inspection confirms R1-F2.63 still matches message text. The Windows-specific changes in R1-F2.64 were inspected, without claiming a new Windows run. | R1-F2.63: replace the message-text decision in `relate_to_permissions`. Other required rows are fixed or clean. |
| R1-F3 — Authored body producers do not retain available excerpt context | R1-F3.1–R1-F3.27: body constructs, child provenance, shell refusals, frontmatter controls, retained occurrences, DMLS snapshots, and schema-parse sibling | **partially fixed** | Every `compose_body_excerpt_context` test passes, including root/child shell and reference cases, boundaries, and excerpt-free machine/handler messages. DMLS hover tests retain snapshot neighbors; captured-site/presentation tests pass. Claudine wrapper-shell and supplied-value controls pass. A direct live schema-grammar refusal still shows only its marked line; its L2 test passes because it does not require neighbors. | R1-F3.27 remains. The claim that the frontmatter helper was generally clean in R1-F3.20 was too broad: additional consumers lose captures. Those newly verified siblings are R2-F1, not a regression of the repaired body paths. |
| R1-F4 — Refusal projections discard facts needed to explain the repair | R1-F4.1–R1-F4.22: configuration, trigger rules, glob/expansion/Git failures, registration causes, data constraints, heading counts, shell rules, adapters, action causes, persistence, and compile repair | **verified fixed** | Darkmatter's schema/configuration/document/orchestration producer tests pass, including distinct trigger rules, per-function/catalog causes, unset variables, data violations, and preserved heading operands. Claudine's configuration tests distinguish rules at one pointer, mask values, and retain database/path/hook operands. `lifecycle_failure_causes` proves three real action failures produce distinct facts and explanations. The affected test targets compile, including the repaired fixture references. Inspected the listed clean/control arms and empty-problem invariant. | None. This closes information retention; it does not claim every unrelated reporting route has a full excerpt. |
| R1-F5 — Remaining slow tests lack the required bounded remediation record | R1-F5.1–R1-F5.8, including macOS groups, the final Linux supplier test, and Windows/WSL inventories | **partially fixed** | Inspected `embedded_detail` and its parity test; the catalog tests pass. The ledger records improved DMLS alone/package measurements and a full Darkmatter run without slow tests. Matrix splitting and doctor fixture changes are present. The ledger explicitly leaves macOS measurements, Linux supplier work, and Windows/WSL follow-up unfinished. Reviewed the retained timing files; this review's 558 L1 checks have no test at or above 5 seconds. | R1-F5.2–R1-F5.4, R1-F5.7, and R1-F5.8. The timing work remains unblocked; missing cross-OS proof by itself is not the finding. |
| R1-F6 — Ten shipped templates still read source line numbers | R1-F6.1–R1-F6.17: ten templates, direct/map/cause reads, whole objects, declared positions, quantities, and DMLS projection | **verified fixed** | `shipped_messages_print_no_source_line`, the whole-catalog coordinate mutation test, direct/map/cause coordinate tests, quantity controls, and located DMLS refusal tests pass. The CSV header-width CLI case preserves the report line without printing it. Inspected `coordinate_among`/`holds_position` and the revised templates. | None. Numeric quantities and machine-only coordinates remain supported. |

## Unblocked Findings

### R1-F2 — Generated explanations still travel as quoted detail and display notes (high; remaining instance)

**Authority: spec**, decision 1 says, “Never classify a failure by matching
a sentence,” and requires supporting context to follow the same typed-fact
rule. The repair removed the original generated quotations, but the
remaining R1-F2.63 still decides which configuration finding caused a refusal
by searching its message for another message.

**Class:** a reporting decision consumes generated explanation text instead
of the typed cause already available.

In the Claudine CLI package,
[`relate_to_permissions`](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/cli/src/commands/document_check/mod.rs:1686)
uses `diagnostic.message.contains(error.as_str())`. Its comment also promises
that Darkmatter includes that text in every such refusal. This couples the
relationship to native wording even though the refusal now has
`remote_failure: invalid_configuration` and a configuration cause. The
existing real remote-read fixture passes today; that does not remove the
prohibited decision or make wording a stable identity.

| Child ID | Site | Shape tested or contract checked | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.63 | Claudine dry-run permission relation | Existing `a_remote_read_under_an_invalid_setting_is_refused_and_relates_to_the_configuration`: invalid network token plus remote `::file` | No request is sent and the relationship is present; the code still decides it by substring matching | Relate through the typed invalid-configuration cause/fact, independent of message wording |
| R1-F2.24 | Trigger field selection, sibling control | Public trigger-rule producer tests; inspected typed `TriggerMatch.field` | No parsing of the message prefix remains | Preserve typed field selection |
| R1-F2.20 / R1-F2.41 / R1-F2.61 | Remote expression and transclusion projections and their downstream classification | Producer tests and remote-read CLI control; inspected both refusal arms | `remote_failure` and the configuration cause survive; the read remains `transclude/not-readable` rather than becoming a duplicate config error | Preserve these typed inputs when changing the relation |
| R1-F2.14 / R1-F2.28–R1-F2.33 / R1-F2.58–R1-F2.60 | Supplier, search, selection, and display-note consumers | Typed producer/supplier tests and inspection of the migrated evidence | Repaired facts and neutral evidence rows; no additional failing instance established | Keep the repaired contracts |

The bounded sweep examined message comparisons in the changed event
projectors, remote/configuration projection, document-check relation, and
supporting-evidence consumers. Other observed `contains` uses deduplicate
display text or assertions; they do not select a failure cause. Use the
existing typed cause in this one remaining decision and update its comment.
Keep the no-request, one-config-row, and related-location assertions.

### R1-F3 — Authored body producers do not retain available excerpt context (high; remaining instance)

**Authority: spec**, decision 3 requires a producer holding the source to
retain “it and the available context.” R1-F3.27 still drops the context of a
live Claudine schema-grammar refusal even though the source was captured.

**Class:** an authored source capture is reduced to a single line before
the template's excerpt placement consumes it.

The Claudine library's
[`capture_schema_span`](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/frontmatter_excerpt.rs:213)
retains focused regions but leaves `captured` unset. Its
[`failure_diagnostics`](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/report_diagnostics/failure.rs:171)
consumer copies only `retained_line` into the event's display evidence.
The excerpt renderer cannot recover the discarded neighbors.

With this actual document, `claudine compose --goose doc.md` exits 1 before
provider launch:

```markdown
---
$schema:
    spec: file(required, match(**/*spec*.md))
spec: x
---
Plan.
```

| Child ID | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.27 | Live schema-grammar refusal | Document above, the existing L2 fixture's malformed comma separator | `doc.md:3`, then only the marked `spec: file(...)` line | Its two preceding and following available frontmatter lines too |
| R1-F3.27 control | Same document, `compose --dry-run` | Identical malformed declaration | Marked declaration with both neighbors on each side | Preserve this complete capture |
| R1-F3.1–R1-F3.19 / R1-F3.21–R1-F3.26 | Previously repaired body, reference, shell, child, and snapshot consumers | Existing root/child and retained-snapshot fixtures | Focused review tests pass with neighbors and provenance checks | Keep these repairs |

The complete frontmatter-helper sibling sweep is the R2-F1 table below.
It distinguishes this unchanged known instance from newly verified consumers.
Retain an authored site at this producer and require neighbors in an L1
result assertion and the existing L2 capture. Keep the absence of a caret
when no column is proven. Do not reopen the document during presentation.

### R1-F5 — Remaining slow tests lack the required bounded remediation record (high; remaining instances)

**Authority: the review's explicit slow-test readiness rule**, applied to
the spec's required validation, permits a still-slow exception only after
the bounded attempts and complete measurements are recorded. The repair
ledger explicitly reports unfinished work with no attempts or no
after-measurement. That is an honest partial repair, not the exception.

**Class:** slow process/server setup remains without the measured,
bounded remediation record needed to close it.

No new cross-OS campaign is requested by this review. These are already
observed timings carried from the previous review/repair, and no new timing
is inferred from absent evidence. No L1 test in this review reached 5 seconds.

| Child ID | Site / workload | Current evidence | What remains |
| --- | --- | --- | --- |
| R1-F5.1 | DMLS `current_member_diagnostics::sequence_task_guard_known`, `sequence_task_guard_unknown`, plus the two related guards | Repaired declaration-only loading; recorded alone improvements 4.02→2.89 s and 3.74→2.54 s; final full Darkmatter run records none slow | Closed; do not restart its attempt budget |
| R1-F5.2 | macOS `initialize_state_matrix`, originally 29 slow cases, up to 6.4 s | One split/guard attempt, measured on Linux only; 57→118 cases, slowest Linux slice 3.83→2.10 s | Recover individual original names and measure the changed cases on the affected host; preserve attempts already spent |
| R1-F5.3 | macOS `doctor` (3) and `installed_registration` (2), originally up to 5.9/7.8 s | Doctor fixture improvement measured on Linux; held-lock test still waits its production deadline; registration setup unchanged | Missing names and alone/package after-times on macOS, plus bounded remaining work |
| R1-F5.4 | macOS `pi_managed_rpc`, `loop_gate_ambient`, `context_command`, `codex_app_server` | No attempt spent according to repair; likely individual names identified in the ledger, Linux slices 1.50–2.86 s; macOS before 5.1–6.4 s | Identify the actual original cases rather than treating likely candidates as proven; complete allowed attempts or the still-slow record |
| R1-F5.5–R1-F5.6 | Earlier clean controls and review-1 slices | Later qualifying runs and focused passes are recorded | No rerun solely to replace passing evidence |
| R1-F5.7 | Linux `section_value_origin::a_task_with_section_is_cited_at_its_supplier` and three `dry_run_task_turn_writes` cases | Supplier case: 5.14 s final unloaded full run, 5.04 s loaded, 3.61 s alone. Task-turn cases: 5.01–5.14 s loaded, 3.4–4.1 s alone. No attempt spent | Investigate the shared spawn cost and record bounded attempts with alone/package times |
| R1-F5.8 | Windows/WSL process-heavy groups across five packages | Retained files list 941 Windows and 1,138 WSL slow identities; maxima 14.727/17.370 s. No alone measurements or attempt spent | Reconcile the Windows ledger count of 942 against its 941 retained lines; finish the recorded per-cause investigation and retain each remaining name/time |

The three task-turn names in R1-F5.7 are
`dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::initialize::matching`,
`dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::success::matching`,
and the latter test's `initialize::matching` variant. The per-test Windows
and WSL inventories inspected are
[Windows timings](/home/build/wt/rusty-biscuit/feat-fix-sequence/target/slow-tests/cross-check-2026-12-07-windows.txt)
and [WSL timings](/home/build/wt/rusty-biscuit/feat-fix-sequence/target/slow-tests/cross-check-2026-12-07-wsl.txt).
They are local evidence files, not a complete durable remediation record.

Honor earlier work when counting attempts; after two genuine attempts per
cause, report and stop. A new artifact format is not prescribed by this
finding, nor is moving the work to another spec. The missing observations
and unfinished attempts, rather than an execution ban or a new design
decision, are what remain.

### R2-F1 — Claudine frontmatter refusal siblings discard available authored sites (high; sibling of R1-F3)

**Authority: spec**, decision 3 requires retaining source and available
context and explicitly says the inline-compose mismatch “points at the
`sequence` key only when that key was authored.” Live `inline-compose`
shows only a file link for an authored `sequence`; other live schema
refusals discard the available neighbors or the declaration location.
These are ordinary documents, not constructed internal error values.

**Class:** shared frontmatter capture consumers preserve focused regions
but fail to transfer each diagnostic's authored anchor and context.

The Claudine library's
[`capture_properties`, `capture_schema_properties`, and `capture_validation_properties`](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/frontmatter_excerpt.rs:92)
all reach `focus`, which leaves the anchored capture unset. Only the
single-property `capture` path fills it afterward. The report consumer's
single-focus fallback cannot choose between multiple missing declarations,
and `retained_line` drops neighbors for a located required-value failure.
The CLI already holds the original text when it enriches these errors.

Reproduced with the current built CLI in an isolated temporary home and
launch directory, closed stdin, and a harmless local Goose stub. The valid
control (`count: 3` under `count: number(required)`) succeeds in both live
and dry-run modes. Changing one value to `nope` reaches the required-value
failure. A missing-input control succeeds after supplying its declared
value. The mismatch fixture is the existing minimal L2 shape with a
nonempty `prompt` and `sequence: []`.

| Child ID | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F1.1 | `capture_properties` → live inline-compose declaration refusal | Authored `prompt` and `sequence: []` | File link only; no `sequence` anchor or excerpt | Mark the authored `sequence` key and retain available context |
| R2-F1.2 | `capture_schema_properties` → live missing-input refusal | `$schema.topic: string(required)`, no `topic` value, neighboring frontmatter | Declaration is marked, but only that line is shown | Retain the declaration's available neighbors |
| R2-F1.3 | Same reader → one diagnostic per missing input | Required `topic` and `count`, both absent | Both entries have only `doc.md`; neither declaration is located | Each diagnostic keeps its own proven declaration and context |
| R2-F1.4 | `capture_validation_properties`, ordinary pointer → live required-value refusal | `count: nope` under `count: number(required)` | Only `doc.md:4` and the marked value | The value's authored context, as already shown by dry run |
| R2-F1.5 | Same reader, exact-pointer branch | Literal key `a.b`, declared as required number, value `nope` | Only marked `a.b: nope`; neighbors dropped | Keep the exact key's anchor and context without interpreting the dot as nesting |
| R2-F1.6 | Document-check missing-input report | R2-F1.2 fixture with `--dry-run` | File link only, although the schema declaration is in the captured document | Retain the declaration anchor and context there too |
| R2-F1.7 | Document-check mismatch and required-value reports, clean controls | R2-F1.1 and R2-F1.4 fixtures with `--dry-run` | Correct marked `sequence`/value with available context | Preserve these results |
| R2-F1.8 | Single-property capture, clean controls | `$schema: 42`, `$schema: ./absent.yaml`, removed `pre_checks` | Full appropriate property/context, including multiline removed value | Preserve this path |
| R2-F1.9 | Line-based capture consumers, clean controls | Invalid YAML flow sequence and near-miss `----` fence | Existing lower-level capture supplies context and caret | Preserve the already working source evidence |
| R2-F1.10 | Optional value and supplied-value consumers, clean controls | Optional `count: nope`; existing setter/proxy/sequence origin fixtures | Optional warning keeps context; supplied-value tests reject displaced document excerpts | Do not mark a displaced value while repairing authored cases |
| R2-F1.11 | Schema-span reader | Same grammar fixture as R1-F3.27, live and dry run | Known live failure, clean preview | Tracked by R1-F3.27; no duplicate repair required |
| R2-F1.12 | Tests that accept the missing anchor | Existing tmux mismatch fixture and report projection test | L2 explicitly asserts no authored YAML appears; L1 constructs the error without source and asserts only file-level evidence | Add source-bearing coverage and require the spec's authored `sequence` excerpt; retain the source-free API control |

The first two missing-input reproductions use these frontmatter declarations,
with a neighboring `other: neighbor` key and a nonempty Markdown body:

```yaml
$schema:
    topic: string(required)
```

```yaml
$schema:
    topic: string(required)
    count: number(required)
```

Carry each already proven site from the retained source into its diagnostic
using the existing `CapturedSite` mechanism. For the mismatch, use the
authored `sequence` key as the spec directs. Add L1 assertions for each
failing consumer and update the existing L2 mismatch assertion. This is a
capture-transfer repair; it needs neither a file-reading fallback nor a
second excerpt renderer. Preserve supplier provenance and source-free API
behavior.

## Blocked Findings

None. Existing spec decisions provide the repair direction for every item.
There are no pending human decisions or requests to change scope.

## Recurrence

R1-F2, R1-F3, and R1-F5 carry the still-open parts of the same findings in
`review-1.md`; these are partial repairs, not newly introduced regressions.
The first repair's ledger itself identified the remaining permission-text
decision, schema-span capture, and timing work.

R2-F1 is a **sibling the earlier R1-F3 sweep missed**. That sweep should have
followed every constructor of Claudine's `FrontmatterExcerpt` through its
report consumers: multi-property mismatch, schema declarations for missing
inputs, required-value validation including exact-pointer keys, and the
document-check missing-input projection. Checking only `capture` and a
body-oriented fixture did not establish that those other constructors
transferred their captures. The table above includes every constructor,
the failing consumers, the existing R1-F3.27 instance, and clean consumers.

No author ruling accepted these omissions. The previous review's
informational discussion of an unproven mismatch line was a mistaken
assessment of the implementation, not an author decision overriding the
spec's explicit authored-`sequence` requirement.

## Verification and coverage level

All runs below used the canonical recipes on Linux. This review did not
rerun full L1 suites or claim new cross-OS proof. It reused the repair's
recorded full-suite and lint results as historical evidence, preserving
their stated limitations and slow-test findings.

| Review run | Result |
| --- | --- |
| Darkmatter lifecycle grammar, body excerpts, typed CLI facts, sentence guards | 55 L1 tests passed |
| Darkmatter schema/configuration/expression/orchestration producers, template preparation/authoring and DMLS template requests | 108 L1 tests passed |
| Darkmatter catalog, captured excerpts, presentation, occurrences, and DMLS hover | 152 L1 tests passed |
| Darkmatter remaining producer families, lifecycle refusals, gallery, CSV location, and removed-key CLI | 71 L1 tests passed |
| Claudine configuration/runtime projections, supplier origins, wrapper shell, remote prerequisite, and real action causes | 80 L1 tests passed |
| Claudine composition projections and initialize/no-session entry paths | 92 L1 tests passed |
| `just user-event-catalog --check` in Darkmatter | 156 templates and 170 active classifications verified |
| `just check-tier-coverage darkmatter claudine` | No stranded tests |
| Claudine `just test-l2`, narrowed by the ten spec-named cases plus schema-parse capture | 11 tests passed in headless tmux; the same filters selected no Claudine-gen tests |

Total: **558 L1 and 11 L2 tests passed**. No test in these runs reached
5 seconds. This does not erase the previous slow observations in R1-F5.
Direct live/preview CLI probes additionally verified the frontmatter sweep
above; temporary fixtures were removed afterward. Product code and tests
were not changed by this review.

| User-facing requirement | Strongest verification examined | Assessment |
| --- | --- | --- |
| Closed fact contracts, nested reads, inactive branches, `detail-usage`, inheritance, passive calls and directives | L1 public preparation and whole-catalog checks | Appropriate level; exercised checks pass |
| Literal inserted values, placed excerpts, unavailable/moved/related sites, frozen source and message identity | L1 presentation/capture tests, six-view gallery, DMLS protocol hover | Appropriate level; production capture gaps remain R1-F3 and R2-F1 |
| Excerpt-free JSON and lifecycle messages, shared facts/classification/time, fallback and delivery | L1 occurrences, gallery, real CLI human/JSON tests | Appropriate level; examined paths pass |
| New resume/shell codes, safe ordered changes, exact/family selection, no launch and cleanup | L1 real producers plus the eight named tmux refusal tests | Appropriate level; parent stays raisable |
| Styled removed-key and mismatch presentation | Two named tmux L2 tests | Styling is verified; mismatch test currently accepts a missing required authored excerpt, R2-F1 |
| DMLS validation, completion, located refusals and retained snapshot hover | Ordinary L1 protocol requests | Appropriate level; exercised checks pass |

No keyboard-encoder behavior is specified, so no L3 verification is needed.

## Input robustness

The migration extends typed failure capture in existing configuration
readers; it does not introduce another file-format loader. The new template
metadata validator for `detail-usage` has this default: invalid shapes produce
a located typed preparation refusal, with no evaluation or publication.
The defined exceptions are absence (no usage map) and `{}` (an explicit empty
map); declaration accounting still rejects an unjustified unread field.

`detail_usage_metadata_matrix_fails_whole_and_keeps_absent_distinct` and
the strict-frontmatter/public authoring tests pass. They cover null and
empty values, wrong whole-field and member types, unknown consumers,
undeclared/read/unproven usage paths, duplicate keys, malformed/trailing
YAML, and unfinished fences. The validator admits a mapping rather than a
collection, so there is no element-filtering path. Inspection of the relevant
loader/validator found no new `serde(default)`, permissive `Option`, or
`filter_map(as_str)` shortcut for this field. Timestamp `.ok()` calls feed
an explicit refusal rather than an absent/default result. The template body
grammar and rendered event records are outside this matrix's scope.

## Implementation-record corrections

Corrected the two permitted implementation records in place, with dated
notes and verification evidence. The migration inventory still said stored
hashes, internal parser failures, and Claudine configuration refusals used
quotations that the repair has removed. The decision record still described
the repaired coarse-cause loss and claimed the live inline-compose mismatch
highlighted both keys; direct execution instead shows only a file link,
while preview marks `sequence` with context.

These factual corrections are not additional findings or human-review
items. The previous review's `next` link was added; its `implemented`,
`implemented-by`, results, and repair ledger were left unchanged. The spec
and its frontmatter were not edited.

## Repair

> **started at:** 2026-12-07T16:14:17-08:00

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F2   | Generated explanations still travel as quoted detail and display notes. **Class:** a classification, cause, or relation decision is made by matching generated message text when a typed fact or cause is available. Scan: message-receiver `contains`/`starts_with`/`strip_prefix`/`==` patterns over `claudine/{lib,cli}/src` and `darkmatter/{lib,cli,dmls}/src`, 1,434 raw hits, 191 outside test files, 47 production lines after removing inline test modules; a second scan over the migrated event modules gave 43 hits and no regex use. | fixed | Every child row is fixed or clean. |
| R1-F2.63 | Claudine dry-run permission relation `relate_to_permissions`: relate through the typed invalid-configuration cause, independent of wording; keep no-request, one-config-row, related-location assertions | fixed | The decision reads `detail.remote_failure == invalid_configuration` and relates to the configuration row at the cause's location through a new non-finishing `EventOccurrence::cause()`; the stored error string is gone. Decision: the cause's family cannot be the key, because the cause of a refused read can be `shell/allowlist/malformed`; the token identifies the refusal and the cause's location identifies the row, falling back to the verdict's first finding when Claudine's own load already reported that problem. Tests: `commands::document_check::tests::a_refusal_relates_to_the_configuration_by_its_typed_cause_never_by_wording` (wording-only control gets no relation), `dry_run_invocation_prerequisites::a_remote_read_under_an_invalid_setting_is_refused_and_relates_to_the_configuration` (now also asserts `remote_failure` and `cause.code`), `…::a_remote_read_under_two_invalid_settings_relates_to_the_first_configuration_finding`. |
| R1-F2.24 | Trigger field selection (sibling control): typed `TriggerMatch.field` preserved | clean | `SchemaError::trigger_match_field` reads the typed field; `user_event_schema_producers::a_trigger_refusal_field_comes_from_typed_data_not_the_message_prefix` passes. |
| R1-F2.20 / .41 / .61 | Remote expression and transclusion projections: `remote_failure` and configuration cause survive; read stays `transclude/not-readable` | clean | Untouched; `user_event_reference_producers::remote_and_resolver_failures_send_a_token_and_typed_operands`, `network_permission::*`, and the two L1 tests of R1-F2.63 assert the row stays `transclude/not-readable` with its cause. |
| R1-F2.14 / .28–.33 / .58–.60 | Supplier, search, selection, display-note consumers keep repaired typed contracts | clean | Untouched; `composition::schema::tests::*` (159) and `user_event_schema_producers::*` pass. |
| R1-F2.66 | DMLS `diagnostics/named_types.rs` related-information decision compares one error's text with another's (`to_string().contains`); expected a typed identity | fixed | `reports_definition_failure` walks the typed source chain and compares property plus `GrammarFault` (the whole record for a conversion failure). Test `diagnostics::named_types::tests::a_reported_error_relates_to_the_located_failure_by_its_typed_source_never_by_wording`. |
| R1-F2.67 | Claudine `composition/schema/supplied.rs` (two sites) decides "no match" and which supplied value from generated `NO_MATCH` wording; expected `ValidationProblemCode` and the typed file-reference failure | fixed | Matches `FileReferenceDiagnostic::NoMatch { raw }` against the caller record; the wording constant is deleted. Test `composition::schema::tests::a_caller_no_match_is_rebased_by_its_typed_failure_never_by_wording`. |
| R1-F2.68 | Claudine `composition/schema/classify.rs` promotes a problem to the unresolved-file-reference error by `NO_MATCH` wording; expected the typed failure class | fixed | Reads `problem.file_reference`. Test `…::an_unresolved_file_reference_is_classified_by_its_typed_no_match_never_by_wording`. |
| R1-F2.69 | Claudine `composition/schema/classify.rs` null-required fallback matches `null is not of type`; expected typed code plus instance value | fixed | No typed fact existed, so the validator gained `ValidationEvidence::NullValue` (a type error on a null instance); `classify.rs` reads it. Not serialized, and every other consumer matches evidence with a wildcard arm. Tests `…::a_null_required_value_is_promoted_by_typed_evidence_never_by_wording`, `validation_contract::a_null_under_a_type_that_admits_none_is_typed_and_another_wrong_type_is_not`. |
| R1-F2.70 | Unknown-key classification by `Additional properties` text in Claudine `config/load.rs` and Darkmatter `config/load.rs`; expected `ValidationProblemCode::UnknownKey` | fixed | Both use the typed code, which the validator always sets with `offending_property`. The Darkmatter side now also classifies an `unevaluatedProperties` failure as an unknown nested setting. Tests `config::load::tests::an_unknown_key_is_classified_by_its_typed_code_never_by_wording` (Claudine), `config::load::tests::an_unknown_nested_setting_is_classified_by_its_typed_code_never_by_wording` (Darkmatter). |
| R1-F2.71 | Darkmatter `expression/host/artifact.rs::reason_site` locates a lifecycle-artifact refusal by parsing its own reason sentences; expected the reader to return the typed site | fixed | `reason_site` and its table test are deleted. The lifecycle reader returns the reason with the site it judged; a JSON error takes `serde_json`'s own line and column. Test `lifecycle::host_profile::tests::a_refusal_carries_the_site_the_reader_judged_it_at` (includes an unknown key named `a.b[0]`, which the sentence parser split); `host_registration_locations::*` pass. |
| R1-F2.72 | Claudine `config/load.rs` rewords a problem by `is not valid under any of the schemas`; expected `ValidationEvidence::UnionTypeMismatch` | fixed | Keys on the failing `anyOf` keyword in `schema_path`. Decision: `UnionTypeMismatch` is set only when every arm rejects by type, so it would stop rewording constraint-level union failures the text match covered; the keyword covers the same set. Test `config::load::tests::a_union_refusal_is_reworded_by_its_failing_keyword_never_by_wording`. |
| R1-F2.73 | Sibling checks: finding dedup and equality (`document_check/mod.rs` repeated-position check, `findings/sink.rs`, `compose.rs` held-warning check, `schema/translate.rs`, `schema/mod.rs`, six `PartialEq`/dedup sites) compare whole records as identity | clean | All twelve compare the whole record (code, source, span, message, trail) as an identity; none interprets wording or selects a cause. |
| R1-F2.74 | Sibling checks: display-text idempotence (`report_diagnostics.rs` note and iteration suffix, `findings/presentation/reference.rs`, CLI `output/report.rs`, `error/mod.rs` and `md_host.rs` path suffix, `style/layer.rs`, prefix trimming in `lifecycle/validate.rs`, `call_precheck.rs`, `document_check/launch.rs`) select no cause | clean | Each only avoids repeating a note, path suffix, or function prefix in display text; the typed fact is set regardless. |
| R1-F2.75 | Sibling checks: external text is the only evidence (YAML duplicate-key and unknown-anchor errors, provider log and stderr keywords, authored `find` matcher) | clean | The matched text is `serde_yaml`'s, a provider's, or the author's own matcher; decision 1 treats external text as a fact. |
| R1-F2.76 | Sibling check: `ExpressionError::contains` / `starts_with` public helpers documented as test helpers; confirm no production caller decides by them | clean | A grep for error-typed receivers of `contains`/`starts_with` across Darkmatter and Claudine `src` finds only `str` receivers and test code. |
| R1-F2.77 | Sibling check: `markdown/delta/report.rs` picks a code-block change's display form from description prefixes; a display choice, not a failure classification | clean | `format_code_block_change` chooses a display form for a comparison row; no failure is classified. |
| R1-F2.78 | Found late: `simplified-schema` `validate.rs::resolve_problem_description` matched `Additional properties are not allowed` to skip a description | fixed | Reads `problem.code == UnknownKey`; `resolve_additional_properties_failure_is_none` carries a wording-only control and passes in the area's full run. |
| R1-F3   | Authored body producers do not retain available excerpt context. **Class:** a producer that holds the authored source and proves a site reduces its capture to less than the anchored site plus available context before the template's excerpt placement consumes it. Scan: `DiagnosticExcerpt::of_line(` 3 hits, `FrontmatterExcerpt::capture*(` 39 hits (6 outside tests), enrichment call sites 55. | fixed | Every child row is fixed or clean. |
| R1-F3.27 | Live schema-grammar refusal (`capture_schema_span` → `failure_diagnostics`): two preceding and following frontmatter lines shown, no caret | fixed | The capture keeps the `$schema.<property>` site with no caret. Live output: `plan.md:3`, the declaration marked between `---`, `$schema:`, `spec: "x"`, `---`. Tests: `composition::report_diagnostics::tests::a_retained_schema_parse_line_is_shown_without_inventing_a_column` (now asserts the captured site, neighbors, and no caret), `authored_site_context::a_live_schema_grammar_refusal_shows_its_declaration_between_its_neighbors_without_a_caret`, L2 `level2_schema_parse_renders_authored_line_in_tmux` (neighbor rows required). |
| R1-F3.27 control | Same document with `compose --dry-run`: marked declaration with neighbors preserved | clean | `authored_site_context::a_dry_run_schema_grammar_refusal_keeps_its_declaration_between_its_neighbors`. |
| R1-F3.1–.19 / .21–.26 | Previously repaired body, reference, shell, child, snapshot consumers keep their repairs | clean | The final full Darkmatter run passes, including every `compose_body_excerpt_context` test. |
| R1-F3.28 | Sibling checks in Darkmatter: `unknown_identifiers.rs` line-only excerpt (used only when no authored source is proven), `reference/types.rs`, the `anchored`/`anchored_line` sites in `report_diagnostics.rs`, `call_precheck.rs`, `transclusion/types.rs`, `markdown/types.rs`, `expression/diagnostics.rs`, DMLS `providers/mod.rs`, Darkmatter CLI | clean | `unknown_identifiers.rs` anchors on the loaded source and falls back to one line only when the line is proven solely in reconstructed text; `reference/types.rs` retains whenever its locator kept the source; DMLS anchors on the snapshot. |
| R1-F3.29 | Sibling checks in Claudine: blacklisted-shell excerpt in `failure.rs`, `warning.rs` retained sites, `document_check/positions.rs` | clean | Each attaches a site over retained text (`retaining`, or `CapturedSite::data_text` for plain YAML). |
| R1-F3.30 | Found late: a missing required property was published at the validator's "mapping that lacks the key" position, so `claudine sequence` (prompt task) and `md compose` linked `step.md:2:1` and drew a caret under the first frontmatter line | fixed | Darkmatter's `failure_diagnostics` places a missing property at the document's own `$schema.<path>` declaration, else the authored parent property that lacks it, else the file alone; a line and never a column. Before `step.md:2:1` with `▶ $schema:` and a caret; after `step.md:3` with `▶     topic: string(required)` and no caret. Decision: repaired at the record projection, because the validator's position is a documented contract DMLS needs for ranges. Tests `authored_site_context::a_live_sequence_prompt_tasks_missing_input_shows_its_declaration_without_a_caret`, `…_declared_in_another_file_names_the_file_alone`, `…_missing_nested_input_marks_the_mapping_that_lacks_it`; `compose_report_diagnostics::schema_missing_declared_here`, `schema_missing_declared_elsewhere`, `schema_missing_below_an_authored_mapping`. The `md-compose-08` corpus fixture and the Claudine `11-sequence-with-key-typo-live` snapshot pinned the old position and were updated. |
| R1-F3.31 | Found late: invented coordinates. `column.unwrap_or(1)` in `document_check/keys.rs` and `config_source`; Claudine `config/load.rs` published `config.yaml:1:1` for a root that is not a mapping; a blacklisted `::shell` on line 8 column 3 was published as `8:1`; Darkmatter's fence-mismatch record always used column 1; DMLS `document_events.rs` and `user_events.rs` defaulted a missing column to 1 | fixed | Each publishes the proven column or the line alone. Tests `dry_run_invocation_prerequisites::a_configuration_problem_with_no_position_names_its_file_alone`, `dry_run_launch_refusals::an_indented_blacklisted_body_shell_line_is_located_at_its_directive_in_a_{dry,live}_run`, `user_event_schema_producers::an_indented_near_miss_fence_is_located_at_its_dashes`. The `keys.rs`, `config_source`, `failure.rs`, `error/user_events.rs`, and DMLS sites have no input that reaches a line without a column (every producer sets both or neither), so the placeholder is removed without a test. `config_schema_matrix::an_empty_file_is_not_a_mapping_…` asserted a line for an empty file and now asserts the file alone. |
| R1-F3.32 | Found late: a sequence group with no `tasks:` (and a `loop` with no condition) was reported at the first key of the mapping that lacks the key, with a caret under that unrelated key | fixed | The task locator (`task_error_source`, new `lacks_required_key`) anchors at the authored `group` or `loop` key. Before `seq.yaml:6:7` under `fail_fast`; after `seq.yaml:5:5` under `group`, dry and live. Tests in new `missing_key_sites` (block and flow groups, nested, group, and root loops, each dry and live). |
| R1-F3.33 | Found late: the live `loop` refusal named the file alone although the run held the sequence source and the dry run located the same refusal | fixed | `CompositionError::locate_loop_refusal` carries the authored token through the existing frontmatter carrier from the three call sites that dropped it; a setter-supplied `loop` gets no site. Live output now equals the dry run (`seq.yaml:5:5`, `loop:` marked with context). Tests: new `loop_refusal_sites` (27: 18 rule cases live and dry, action-object and cap-template cases, a Markdown root, the supplied control). `MaxTooLarge` and `MaxUnresolved` have no reaching input (YAML load fails first; resolution always precedes the frame). |
| R1-F3.34 | Found late: other publishers of the validator's missing-key position: the legacy native block (`errors/blocks.rs`), `md schema validate`, and DMLS ranges | clean | None draws an excerpt or caret from it. `md schema validate` reports the validator's own documented position ("the mapping that lacks it"); DMLS needs a range for the editor; the legacy block holds no source text and the spec excludes legacy rendering from the excerpt rules. |
| R1-F3.35 | Found late: remaining live and dry-run differences seen while testing loops: a JSON root links the `loop` key live (`2:2`) and the value in a dry run (`2:10`); the dry run's unknown-loop-key row links the key and draws its caret under the value; a missing declared input is `in.md:4` live and `in.md:4:3` in a dry run; `loop.fail_fast` and a container `on_rate_limit` are file-only in both | clean | Every coordinate in these rows is proven by the producer that publishes it, and none reduces a capture: the two reports differ in which proven token they choose, not in whether a site is kept. Decision 3 requires a proven site and forbids an unproven caret; it does not require the two commands to choose the same token. |
| R2-F1   | Claudine frontmatter refusal siblings discard available authored sites. **Class:** the same as R1-F3, in consumers of a shared frontmatter capture that keep focused line runs but do not transfer each diagnostic's authored anchor and context. Scan: every `FrontmatterExcerpt` constructor (five arms of `frontmatter_block_spec`) followed to its one consumer, `failure_diagnostics`, plus the dry-run projections. | fixed | Every child row is fixed or clean. The capture now keeps one shared source and a site per located property; `failure_diagnostics` chooses one site per record and sets it only when it proves the record's line. |
| R2-F1.1 | `capture_properties` → live inline-compose mismatch: mark authored `sequence` key with context; a supplied `sequence` gets none | fixed | `composition::report_diagnostics::tests::an_authored_inline_sequence_mismatch_marks_the_sequence_key_with_its_context` (includes the supplied control); `inline_compose_sequence_mismatch::piped_entry_marks_the_sequence_key_and_keeps_distant_frontmatter_out`. |
| R2-F1.2 | `capture_schema_properties` → live missing input: declaration with neighbors | fixed | `…::a_missing_input_marks_its_declaration_with_the_neighboring_frontmatter`; `authored_site_context::a_live_missing_input_shows_its_declaration_between_its_neighbors`. |
| R2-F1.3 | Same reader, two missing inputs: each diagnostic keeps its own declaration and context | fixed | `…::each_missing_input_keeps_its_own_declaration_line_and_site`; `authored_site_context::each_live_missing_input_shows_its_own_declaration`. |
| R2-F1.4 | `capture_validation_properties`, ordinary pointer: `count: nope` with authored context | fixed | `…::a_wrong_typed_authored_value_is_marked_with_its_context_and_a_supplied_one_is_not`; `authored_site_context::a_live_wrong_typed_value_shows_its_line_between_its_neighbors`. |
| R2-F1.5 | Same reader, exact-pointer branch: literal key `a.b` anchored without reading the dot as nesting, with context | fixed | `…::a_key_holding_a_dot_is_anchored_as_one_key_with_its_context`; `authored_site_context::a_live_key_holding_a_dot_is_marked_as_one_key_between_its_neighbors`. |
| R2-F1.6 | Document-check missing-input report (`--dry-run`): declaration anchor and context | fixed | The row is at `doc.md:4:3` with the declaration marked; the locator uses text the check already holds and reads nothing. `authored_site_context::a_dry_run_missing_input_is_located_at_its_declaration_with_context`; `dry_run_check` missing-properties snapshots updated. |
| R2-F1.7 | Document-check mismatch and required-value reports (clean controls) | clean | `dry_run_check::` (154), `dry_run_missing_inputs::`, `dry_run_inline_prompt_declarations::` pass. |
| R2-F1.8 | Single-property capture (clean controls): `$schema: 42`, `$schema: ./absent.yaml`, removed `pre_checks` | clean | `compose_schema_cli::` and `compose_removed_validation_keys::` pass. |
| R2-F1.9 | Line-based capture consumers (clean controls): invalid flow sequence, near-miss `----` fence | clean | `…::a_line_located_frontmatter_failure_keeps_darkmatters_site_and_context`; `inline_compose_sequence_mismatch::malformed_frontmatter_keeps_parse_precedence_not_mismatch`. |
| R2-F1.10 | Optional-value and supplied-value consumers (clean controls): displaced value never marked | clean | `supplied_value_origin::`, `supplied_retry_origin::`, `dry_run_dropped_optionals::`, `…::a_supplied_value_captures_no_authored_site` pass. Decision: an authored line whose value a caller's override displaced can appear as an unmarked neighbor, because context is authored text of the capture; it is never marked and never a finding. `caller_schema_override::a_refusing_override_gives_its_own_verdict_and_no_override_gives_the_authored_one` asserted the displaced declaration's text was absent and now asserts it is unmarked and not reported. |
| R2-F1.11 | Schema-span reader: tracked by R1-F3.27 | fixed | Same repair and tests as R1-F3.27. |
| R2-F1.12 | Tests that accept the missing anchor: tmux mismatch L2 and the report projection L1; add source-bearing coverage, keep the source-free control | fixed | L2 `level2_tmux_mismatch_renders_styled_diagnostic_with_yaml` requires the marked `sequence: &seq` rows, context, `doc.md:3`, and no caret, on the original input. The source-free control `an_inline_sequence_mismatch_explains_itself_from_typed_facts_without_notes` is kept. The WezTerm twin `level2_wezterm_mismatch_renders_yaml_codeblock` carries the same new assertions and was not run: it needs a WezTerm window, which this headless session does not open. |
| R2-F1.13 | `capture_schema_properties` → live unresolved file reference (and the interactive-schema arm sharing the constructor): authored value site with context | fixed | `…::an_unresolved_file_value_and_an_uncollectable_declaration_are_marked_with_context`. |
| R2-F1.14 | Live sequence missing inputs (`SequenceMissingProperties`): no capture is built although discovery holds the owner's source; declaration site per owner | fixed | The live owner's missing input prints through the preflight report, which the R2-F1.6 repair locates. `authored_site_context::a_live_sequence_owners_missing_input_shows_the_declaration_in_the_file_that_wrote_it`. |
| R2-F1.15 | `capture` where the line is found by unique suffix but the exact property path does not resolve (re-rooted task path): site with context | fixed | A proven line with no property site gets an authored-line site. `…::a_path_rooted_under_its_task_keeps_the_located_line_with_context`. |
| R2-F1.16 | Existing L1 `inline_compose_sequence_mismatch` piped-output test asserts an unrelated comment stays out; its fixture places that comment inside the repaired context window | fixed | Replaced by `piped_entry_marks_the_sequence_key_and_keeps_distant_frontmatter_out`: the unrelated lines sit outside the context window and the marked `sequence` row is asserted. |
| R2-F1.17 | `capture_line` when the Darkmatter record carries no excerpt of its own: site with context instead of one line | clean | Only a frontmatter parse failure produces a line highlight, and Darkmatter's record for it always carries its own anchored excerpt; the authored-line fallback of R2-F1.15 covers the branch if a record ever arrives without one. |
| R2-F1.18 | Lifecycle `err.location` of an enriched frontmatter failure: both CLI sites build the lifecycle record before enrichment; check whether the proven line is lost there | fixed | Confirmed: a `blocked` handler read `err.location` with no line while the entry showed `lc.md:5`. Both sites now take the located occurrence; `err.message` stays free of excerpt text. `authored_site_context::a_lifecycle_handler_reads_the_located_line_and_a_message_without_the_excerpt` (staged boot) and `…::a_proxied_targets_lifecycle_handler_reads_the_located_line_and_a_message_without_the_excerpt` (re-materialization; with the assignment removed the handler wrote an empty line). |
| R2-F1.19 | Found late: tests that asserted a neighboring line's text was absent, or that no excerpt appeared: `compose_schema_cli::…::undecided_union_fixes_path_rules_out_the_feature_arm`, `wrap_inline_compose::inline_compose_without_an_eager_prompt_fails_before_launch_naming_it`, `level1_inline_compose_mismatch_pty` | fixed | Each asserts the neighbor is unmarked and not a finding; the PTY test is `level1_pty_mismatch_marks_the_authored_sequence_key_between_its_neighbors`. |
| R1-F5   | Remaining slow tests lack the required bounded remediation record. **Class:** repeated process or server setup pushes L1 tests past 5 s, and the record stops before a measured bounded attempt or a complete still-slow report. Scan: retained Windows file 942 lines (941 `PASS`, 1 `FAIL`), WSL file 1,138 lines; grouped by module. | fixed | Every child row is fixed or clean. Final package runs record no test at or above 5 s on macOS and WSL (all six packages) and on Linux for `claudine` and `simplified-schema`; the tests still slow are listed in R1-F5.8 and R1-F5.9 with their attempts. |
| R1-F5.1 | DMLS `current_member_diagnostics` guards: closed, budget not restarted | clean | No attempt added. The two named guards are under 5 s in every final package run on all four systems; see R1-F5.9 for the one sibling still slow. |
| R1-F5.2 | macOS `initialize_state_matrix`: one attempt spent (split, Linux-verified); recover names and measure on the affected host | fixed | Attempt 2 (last): the remaining thread fan-out test was split (`a_real_preflight_report_judges_the_inputs_initialize_left`, control moved to `a_real_sequence_launches_when_initialize_assigns_the_required_input`; Linux alone 0.986 → 0.914 s). macOS `claudine-cli` package run, all 8,628 tests, none at or above 5 s; the module's 120 cases peak at 3.154 s (before: 29 cases up to 6.4 s). The 29 original names cannot be recovered: no macOS record was retained on this host or in the timings store, and the split renamed the cases. |
| R1-F5.3a | macOS `doctor` refused-bundle tests (2): one attempt spent; macOS alone and package after-times | fixed | macOS package run: the 24 `doctor` tests peak at 3.866 s (before: up to 5.9 s); none slow. Linux alone 2.82 → 1.40 s and 2.84 → 1.45 s (carried from the first attempt). No further attempt needed. |
| R1-F5.3b | `doctor` held-lock test waits the 2 s production lock deadline: no attempt spent | fixed | Attempt 1: a `test-fixtures` seam (`CLAUDINE_TEST_DOCTOR_LOCK_DEADLINE_MS=400`, 20 polls of 20 ms) on the two blocked children; the retry runs without it, the deadline branch's error is asserted, and `config::write::tests::a_writer_with_no_test_hook_waits_two_seconds_for_a_lock` pins the production value. `doctor::a_repair_blocked_by_a_held_lock_fails_in_both_formats_keeps_every_file_and_a_retry_repairs_it`: Linux alone 3.305 → 1.700 s; package run macOS 2.915 s, Windows 6.880 → 4.862 s, WSL 8.118 → 2.056 s. |
| R1-F5.3c | macOS `installed_registration` (2): no attempt spent; names and times | fixed | Attempt 1: the test that ran about 37 validations was split into `…refuses_a_scalar_where_claudine_reads_text`, `…accepts_text_where_claudine_reads_text`, and `…inline_payload_requires_exactly_one_of_prompt_and_sections` (Linux alone 2.511 → 1.912 s). macOS `claudine` package run, 8,065 tests, none slow; the module peaks at 3.413 s (`installed_registration_registers_in_an_aliased_user_file_despite_a_permissions_conflict`; before: two tests at 5.9–7.8 s, names not retained). |
| R1-F5.4 | macOS `pi_managed_rpc`, `loop_gate_ambient`, `context_command`, `codex_app_server`: identify the actual cases; no attempt spent | fixed | The original four names were never retained, so the cause was removed for every multi-launch test in the four modules. Attempt 1: one test per row with a guard for `pi_managed_rpc` off-spellings (Linux alone 2.738 → 0.73 s), `loop_gate_ambient` places (2.265 → 0.79 s), and `context_command` width × report (1.109 → 0.50 s); the ungranted half of the `codex_app_server` test moved to its own test (2.438 → 1.216 s). A first macOS run then showed `context_command::context_reports_list_more_context_names_and_the_recent_commits_pair_once` at 5.477 s (two launches). Attempt 2 for `context_command`: split into `…_once_and_no_function_row` and `context_expressions_list_each_signature_once_and_the_recent_commits_pair_points_both_ways` (macOS 2.667 s). macOS after, package run: none slow; module peaks `pi_managed_rpc` 4.572 s, `codex_app_server` 3.370 s, `loop_gate_ambient` 2.612 s; `context_command` alone as a module peaks at 4.925 s (`context_deterministic_output`). One launch costs about 2.65 s inside the test fixture on that rig, so a two-launch test there sits near the limit. |
| R1-F5.5–.6 | Earlier clean controls and review-1 slices: no rerun | clean | Nothing rerun for these rows. |
| R1-F5.7 | Linux `section_value_origin::a_task_with_section_is_cited_at_its_supplier` and three `dry_run_task_turn_writes` cases: no attempt spent | fixed | Supplier test, attempt 1: its third launch moved to `a_task_section_without_a_supplier_is_cited_at_its_authored_value`; Linux alone 3.465 → 2.348 s, and 2.186 s after the per-process change of R1-F5.8; package run macOS 3.165 s, Windows 10.749 → 4.005 s, WSL 3.112 s. Task-turn cases: two launches each, nothing in the test to remove (`--perf` attributes 75 ms to the agent and 192 ms to the step); their cost is the per-process cost of R1-F5.8, alone 3.254 → 3.037 s. A full Linux run made before the per-process change, while the first rig round was starting, recorded eight at 5.06–5.22 s: five `dry_run_task_turn_writes` cases, `dry_run_body_mode::rejected_standalone_task_group_does_not_register`, `dry_run_body_sections::task_file_references_rewritten_sequence`, and `dry_run_check::unavailable_work_describes_referenced_shells_and_effects_without_dispatch`. The two full Linux `claudine` runs after it (17,015 and 17,016 tests) record none at or above 5 s. |
| R1-F5.8 | Windows/WSL process-heavy groups: reconcile 942 against 941; per-cause investigation with alone measurements | fixed | **Count:** the retained Windows file has 942 lines, 941 `PASS` and one `FAIL` (`lifecycle_failure_causes::three_failed_actions_send_three_causes_and_three_sentences`, 5.540 s, since fixed), so both figures were right. **Cause 1, the two rigs slow each other:** `claudine-cli` together took 2,599 s on WSL with 1,907 slow tests and 2,147 s on Windows with 1,431; one at a time, WSL took 878 s with none slow and Windows 1,291 s with 499. Recorded in the `os` skill. **Cause 2, per-process cost of a debug `claudine`:** attempt 1 measured it and changed nothing (`compose --dry-run` 0.46 s, 79% in the compiled registration profile; `sequence --dry-run` 1.34 s); attempt 2 (last) defers the compiled profile's YAML kind preparation and declared-type check to first use (`load_embedded_deferred`, parity pinned by `embedded_registration::a_deferred_load_is_the_eager_load_once_its_yaml_kinds_are_asked_for` and `…reports_every_refusal_of_the_eager_load`): `compose --dry-run` 0.465 → 0.256 s, real `compose` 0.564 → 0.356 s, Markdown-root `sequence --dry-run` 0.49 → 0.28 s, YAML-root `sequence --dry-run` 1.00 → 0.905 s. **After, every package run one rig at a time:** WSL none slow in all six packages. Windows `claudine`, `darkmatter`, `simplified-schema` none slow. **Still slow, Windows only:** 499 `claudine-cli` tests at 5.000–8.351 s (median 5.706 s), two-launch YAML-root tests in `dry_run_initialized_files` (100), `dry_run_body_mode` (71), `dry_run_later_state` (64), `dry_run_task_turn_writes` (44), `dry_run_launch_values` (32), `dry_run_group_scope` (32), `dry_run_body_sections` (27), and 27 smaller modules; every name and time is in `target/slow-tests/cross-check-2026-12-07-repair2-windows-claudine-cli-alone.txt` (the overlapped lists are beside it). They were not measured alone on Windows: on Linux the same tests are 2.9–3.2 s alone. Both attempts for this cause are spent. |
| R1-F5.9 | Found late: tests at or above 5 s in the Darkmatter packages on Windows with the rig otherwise idle, and one on Linux | fixed | **`md` launch matrices, attempt 1:** `compose_after_initialize` (four tests of 24 launches each, 5.009–5.482 s) and `supplied_section_recovery` (three tests of 24 launches, 5.241–6.081 s) now generate one test per row with four guard tests; 118 rows and 256 launches before and after; Linux slowest 3.03 → 0.96 s, Windows slowest 1.745 s. **Still slow, no test-side change available:** `darkmatter-lsp` `registered_error_codes::nested_event_fields::wrapper_and_aggregate_facts_reach_nested_lifecycle_fields`, Windows 5.887 s in its package run and Linux 5.015 s in one of three full runs (3.101 s alone; under 5 s in the other two); it is one editor session that prepares Claudine's installed bundle from text, and both attempts for that cause were spent in the previous cycle (R1-F5.1). `darkmatter-cli` `claudine_schema_bundle::sequence_documents_select_the_sequence_trigger_and_validate_through_the_cli` (Windows 4.725, 4.920, then 5.661 s) and `claudine_schema_bundle::depth_four_sequence_controls_and_defects_are_located` (3.826, 4.006, then 5.826 s) are one `md schema validate` launch each over that same bundle. `approval_prompt::without_a_terminal_a_command_shape_is_not_prompted_for` is a single launch (2.418, 2.895, then 5.575 s). No attempt was made on these last three: each is one process, so the time is the command's own. macOS and WSL record none of them slow. |

> **inventory complete:** 52 rows

### Outcome

**Complete.** Elapsed: about 6 hours 15 minutes.

Parent findings: 4 total = 4 fixed (R1-F2, R1-F3, R1-F5, R2-F1) + 0 already
fixed + 0 blocked + 0 unresolved + 0 disputed. The inventory held 52 rows;
nine `Found late:` rows were added after it (R1-F2.78, R1-F3.30–.35,
R2-F1.19, and R1-F5.9).

No finding or child is open. Tests still at or above 5 s after their
attempts are named in R1-F5.8 and R1-F5.9: 499 `claudine-cli` tests on
Windows, four Darkmatter tests on Windows, and one of those four once on
Linux.

Cross-OS check: required, because the repair changes diagnostic text that
tests compare, file and process handling in tests, and six packages. Every
package was run in full on every rig. Changes made after a rig's full run of
a package were test-only and were rerun there by module where they could
differ by system; `claudine-cli` on Windows and WSL was not rerun after the
`context_command` split, and `darkmatter` and `darkmatter-lsp` hold no change
after their last full runs.

| Verification | Result |
| --- | --- |
| `just test --no-fail-fast` in `claudine/` (Linux, final tree) | 17,016 passed, 0 failed, none at or above 5 s |
| `just test --no-fail-fast` in `darkmatter/` (Linux, final tree) | 20,139 passed, 0 failed, 1 at or above 5 s (R1-F5.9) |
| `just test` in `simplified-schema/` (Linux) | 2,810 and 2,333 (minimal features) passed, none slow |
| `just lint` in `claudine/`, `darkmatter/`, `simplified-schema/` | clean |
| `just user-event-catalog --check` in `darkmatter/` | 156 templates and 170 active classifications verified |
| `just check-tier-coverage darkmatter claudine simplified-schema` | no stranded tests |
| `just test-l2` in `claudine/`, the ten spec-named cases plus the schema-parse capture | 11 passed in headless tmux; the WezTerm mismatch case was not run |
| `just cross-check <package> --os macos`, full L1 of `claudine-cli`, `claudine`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `simplified-schema` | 8,628 + 8,065 + 14,345 + 3,306 + 2,469 + 2,810 passed, 0 failed, none at or above 5 s; `context_command` rerun after its split, 44 passed |
| `just cross-check <package> --os wsl`, the same six | 8,629 + 8,065 + 14,344 + 3,304 + 2,468 + 2,810 passed, 0 failed, none at or above 5 s in the runs made one rig at a time |
| `just cross-check <package> --os windows`, the same six | 7,471 + 7,966 + 14,277 + 3,284 + 2,464 + 2,809 passed, 0 failed in the final run of each; the first `claudine` run had 1 failure (`composition::report_diagnostics::tests::a_line_located_frontmatter_failure_keeps_darkmatters_site_and_context`, a rootless fixture path that is not absolute on Windows), fixed in the test and rerun in full; 499 + 0 + 0 + 3 + 1 + 0 tests at or above 5 s (R1-F5.8, R1-F5.9) |
