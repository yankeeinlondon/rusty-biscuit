---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F2
      priority: high
      description: Generated explanations still travel as quoted detail and display notes
    - id: R1-F3
      priority: high
      description: Authored body producers do not retain available excerpt context
    - id: R1-F5
      priority: high
      description: Remaining slow tests lack the required bounded remediation record
    - id: R2-F1
      priority: high
      description: Claudine frontmatter refusal siblings discard available authored sites
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-07T16:01:37-08:00"
spec: 2026-12-05-event-templates-own-their-messages/spec.md
implemented: false
description: "A **fix** review of `2026-12-05-event-templates-own-their-messages/spec.md`"
fix: 2026-12-05-event-templates-own-their-messages/review-2.md
previous: 2026-12-05-event-templates-own-their-messages/review-1.md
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
| R1-F2   | Generated explanations still travel as quoted detail and display notes. **Class:** a classification, cause, or relation decision is made by matching generated message text when a typed fact or cause is available. Scan: message-receiver `contains`/`starts_with`/`strip_prefix`/`==` patterns over `claudine/{lib,cli}/src` and `darkmatter/{lib,cli,dmls}/src`, 1,434 raw hits, 191 outside test files, 47 production lines after removing inline test modules; a second scan over the migrated event modules gave 43 hits and no regex use. | pending | |
| R1-F2.63 | Claudine dry-run permission relation `relate_to_permissions`: relate through the typed invalid-configuration cause, independent of wording; keep no-request, one-config-row, related-location assertions | pending | |
| R1-F2.24 | Trigger field selection (sibling control): typed `TriggerMatch.field` preserved | pending | |
| R1-F2.20 / .41 / .61 | Remote expression and transclusion projections: `remote_failure` and configuration cause survive; read stays `transclude/not-readable` | pending | |
| R1-F2.14 / .28–.33 / .58–.60 | Supplier, search, selection, display-note consumers keep repaired typed contracts | pending | |
| R1-F2.66 | DMLS `diagnostics/named_types.rs` related-information decision compares one error's text with another's (`to_string().contains`); expected a typed identity | pending | |
| R1-F2.67 | Claudine `composition/schema/supplied.rs` (two sites) decides "no match" and which supplied value from generated `NO_MATCH` wording; expected `ValidationProblemCode` and the typed file-reference failure | pending | |
| R1-F2.68 | Claudine `composition/schema/classify.rs` promotes a problem to the unresolved-file-reference error by `NO_MATCH` wording; expected the typed failure class | pending | |
| R1-F2.69 | Claudine `composition/schema/classify.rs` null-required fallback matches `null is not of type`; expected typed code plus instance value | pending | |
| R1-F2.70 | Unknown-key classification by `Additional properties` text in Claudine `config/load.rs` and Darkmatter `config/load.rs`; expected `ValidationProblemCode::UnknownKey` | pending | |
| R1-F2.71 | Darkmatter `expression/host/artifact.rs::reason_site` locates a lifecycle-artifact refusal by parsing its own reason sentences; expected the reader to return the typed site | pending | |
| R1-F2.72 | Claudine `config/load.rs` rewords a problem by `is not valid under any of the schemas`; expected `ValidationEvidence::UnionTypeMismatch` | pending | |
| R1-F2.73 | Sibling checks: finding dedup and equality (`document_check/mod.rs` repeated-position check, `findings/sink.rs`, `compose.rs` held-warning check, `schema/translate.rs`, `schema/mod.rs`, six `PartialEq`/dedup sites) compare whole records as identity | pending | |
| R1-F2.74 | Sibling checks: display-text idempotence (`report_diagnostics.rs` note and iteration suffix, `findings/presentation/reference.rs`, CLI `output/report.rs`, `error/mod.rs` and `md_host.rs` path suffix, `style/layer.rs`, prefix trimming in `lifecycle/validate.rs`, `call_precheck.rs`, `document_check/launch.rs`) select no cause | pending | |
| R1-F2.75 | Sibling checks: external text is the only evidence (YAML duplicate-key and unknown-anchor errors, provider log and stderr keywords, authored `find` matcher) | pending | |
| R1-F2.76 | Sibling check: `ExpressionError::contains` / `starts_with` public helpers documented as test helpers; confirm no production caller decides by them | pending | |
| R1-F2.77 | Sibling check: `markdown/delta/report.rs` picks a code-block change's display form from description prefixes; a display choice, not a failure classification | pending | |
| R1-F3   | Authored body producers do not retain available excerpt context. **Class:** a producer that holds the authored source and proves a site reduces its capture to less than the anchored site plus available context before the template's excerpt placement consumes it. Scan: `DiagnosticExcerpt::of_line(` 3 hits, `FrontmatterExcerpt::capture*(` 39 hits (6 outside tests), enrichment call sites 55. | pending | |
| R1-F3.27 | Live schema-grammar refusal (`capture_schema_span` → `failure_diagnostics`): two preceding and following frontmatter lines shown, no caret | pending | |
| R1-F3.27 control | Same document with `compose --dry-run`: marked declaration with neighbors preserved | pending | |
| R1-F3.1–.19 / .21–.26 | Previously repaired body, reference, shell, child, snapshot consumers keep their repairs | pending | |
| R1-F3.28 | Sibling checks in Darkmatter: `unknown_identifiers.rs` line-only excerpt (used only when no authored source is proven), `reference/types.rs`, the `anchored`/`anchored_line` sites in `report_diagnostics.rs`, `call_precheck.rs`, `transclusion/types.rs`, `markdown/types.rs`, `expression/diagnostics.rs`, DMLS `providers/mod.rs`, Darkmatter CLI | pending | |
| R1-F3.29 | Sibling checks in Claudine: blacklisted-shell excerpt in `failure.rs`, `warning.rs` retained sites, `document_check/positions.rs` | pending | |
| R2-F1   | Claudine frontmatter refusal siblings discard available authored sites. **Class:** the same as R1-F3, in consumers of a shared frontmatter capture that keep focused line runs but do not transfer each diagnostic's authored anchor and context. Scan: every `FrontmatterExcerpt` constructor (five arms of `frontmatter_block_spec`) followed to its one consumer, `failure_diagnostics`, plus the dry-run projections. | pending | |
| R2-F1.1 | `capture_properties` → live inline-compose mismatch: mark authored `sequence` key with context; a supplied `sequence` gets none | pending | |
| R2-F1.2 | `capture_schema_properties` → live missing input: declaration with neighbors | pending | |
| R2-F1.3 | Same reader, two missing inputs: each diagnostic keeps its own declaration and context | pending | |
| R2-F1.4 | `capture_validation_properties`, ordinary pointer: `count: nope` with authored context | pending | |
| R2-F1.5 | Same reader, exact-pointer branch: literal key `a.b` anchored without reading the dot as nesting, with context | pending | |
| R2-F1.6 | Document-check missing-input report (`--dry-run`): declaration anchor and context | pending | |
| R2-F1.7 | Document-check mismatch and required-value reports (clean controls) | pending | |
| R2-F1.8 | Single-property capture (clean controls): `$schema: 42`, `$schema: ./absent.yaml`, removed `pre_checks` | pending | |
| R2-F1.9 | Line-based capture consumers (clean controls): invalid flow sequence, near-miss `----` fence | pending | |
| R2-F1.10 | Optional-value and supplied-value consumers (clean controls): displaced value never marked | pending | |
| R2-F1.11 | Schema-span reader: tracked by R1-F3.27 | pending | |
| R2-F1.12 | Tests that accept the missing anchor: tmux mismatch L2 and the report projection L1; add source-bearing coverage, keep the source-free control | pending | |
| R2-F1.13 | `capture_schema_properties` → live unresolved file reference (and the interactive-schema arm sharing the constructor): authored value site with context | pending | |
| R2-F1.14 | Live sequence missing inputs (`SequenceMissingProperties`): no capture is built although discovery holds the owner's source; declaration site per owner | pending | |
| R2-F1.15 | `capture` where the line is found by unique suffix but the exact property path does not resolve (re-rooted task path): site with context | pending | |
| R2-F1.16 | Existing L1 `inline_compose_sequence_mismatch` piped-output test asserts an unrelated comment stays out; its fixture places that comment inside the repaired context window | pending | |
| R2-F1.17 | `capture_line` when the Darkmatter record carries no excerpt of its own: site with context instead of one line | pending | |
| R2-F1.18 | Lifecycle `err.location` of an enriched frontmatter failure: both CLI sites build the lifecycle record before enrichment; check whether the proven line is lost there | pending | |
| R1-F5   | Remaining slow tests lack the required bounded remediation record. **Class:** repeated process or server setup pushes L1 tests past 5 s, and the record stops before a measured bounded attempt or a complete still-slow report. Scan: retained Windows file 942 lines (941 `PASS`, 1 `FAIL`), WSL file 1,138 lines; grouped by module. | pending | |
| R1-F5.1 | DMLS `current_member_diagnostics` guards: closed, budget not restarted | pending | |
| R1-F5.2 | macOS `initialize_state_matrix`: one attempt spent (split, Linux-verified); recover names and measure on the affected host | pending | |
| R1-F5.3a | macOS `doctor` refused-bundle tests (2): one attempt spent; macOS alone and package after-times | pending | |
| R1-F5.3b | `doctor` held-lock test waits the 2 s production lock deadline: no attempt spent | pending | |
| R1-F5.3c | macOS `installed_registration` (2): no attempt spent; names and times | pending | |
| R1-F5.4 | macOS `pi_managed_rpc`, `loop_gate_ambient`, `context_command`, `codex_app_server`: identify the actual cases; no attempt spent | pending | |
| R1-F5.5–.6 | Earlier clean controls and review-1 slices: no rerun | pending | |
| R1-F5.7 | Linux `section_value_origin::a_task_with_section_is_cited_at_its_supplier` and three `dry_run_task_turn_writes` cases: no attempt spent | pending | |
| R1-F5.8 | Windows/WSL process-heavy groups: reconcile 942 against 941; per-cause investigation with alone measurements | pending | |

> **inventory complete:** 52 rows
