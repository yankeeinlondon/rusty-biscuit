---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Human md lifecycle refusals bypass the event templates
      result: fixed
    - id: R1-F2
      priority: high
      description: Generated explanations still travel as quoted detail and display notes
      result: unresolved
    - id: R1-F3
      priority: high
      description: Authored body producers do not retain available excerpt context
      result: unresolved
    - id: R1-F4
      priority: high
      description: Refusal projections discard facts needed to explain the repair
      result: fixed
    - id: R1-F5
      priority: high
      description: Remaining slow tests lack the required bounded remediation record
      result: unresolved
    - id: R1-F6
      priority: high
      description: Ten shipped templates still read source line numbers
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-06T22:39:16-08:00
spec: 2026-12-05-event-templates-own-their-messages/spec.md
implemented: false
description: "A **fix** review of `2026-12-05-event-templates-own-their-messages/spec.md`"
fix: 2026-12-05-event-templates-own-their-messages/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-06T23:25:37-08:00"
next: 2026-12-05-event-templates-own-their-messages/review-2.md
---

# Review 1: Event templates own their messages

The fix is **not production ready**. The passive template machinery works in
the exercised cases, but the migration has not completed its central message
and source-evidence contracts. There are six findings, all unblocked. This is
the first implementation review; there are no previous finding outcomes.

The review compared the work with the accepted spec at `dde17074b`, including
the committed implementation phases and the uncommitted final phase. It
examined the producers, shared preparation and presentation, DMLS projections,
shipped templates, tests, documentation, and both implementation records.
It did not change product code or the spec.

## Findings

### R1-F1 — Human md lifecycle refusals bypass the event templates (high)

**Authority: spec**, decision 1 says the template writes the message;
requirement 4 requires shared human content in `md` and the other views;
requirement 6 requires the new initialize-shell code and its remedy. A normal
`md compose doc.md` with an invalid lifecycle prints the native Rust error
instead of the successfully prepared message that `--output json` reports.
In particular, the initialize-shell refusal omits its new code and the
template's explanation and recovery advice.

**Class:** a pre-execution error wrapper reaches different reporting paths
for human and machine output.

In the darkmatter CLI package,
[root_lifecycle](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/cli/src/commands/compose/lifecycle.rs:66)
wraps the parser error in `WithAuthoredSource` using `Report::new`. That
preserves evidence for the machine reporter, but does not give the CLI's
top-level human reporter a classified failure to render. Its fallback prints
the wrapper's native `Display`.

Reproduced with freshly built binaries, a temporary launch directory, stdin
closed, and these otherwise ordinary documents:

```yaml
# Between Markdown frontmatter fences, with a nonempty body afterward:
initialize: 42

# Or:
initialize:
  - when: "1 +"
    info: hi

# Or:
initialize:
  - shell: echo hi
```

| Instance | Site / shape tested | Observed | Expected |
| --- | --- | --- | --- |
| R1-F1.1 | `md compose`, numeric stack | Native `Error: invalid lifecycle stack item...` | Shipped `lifecycle/invalid-type` entry |
| R1-F1.2 | `md compose`, malformed `when` | Native parser sentence | Shipped `expression/malformed` entry |
| R1-F1.3 | `md compose`, initialize shell | Native action-placement sentence | `lifecycle/not-allowed/shell`, shell-free explanation, remedy, captured site |
| R1-F1.4 | The same three inputs, JSON | Correct selected codes and prepared messages; clean | Preserve these results |
| R1-F1.5 | Ordinary removed-schema-key failure in `md` | Template message and placed excerpt; clean | Preserve this classified path |
| R1-F1.6 | Claudine initialize-shell and resume CLI fixtures | Both selected shipped codes and messages; clean | Preserve refusal before launch and existing cleanup assertions |

The three failing human cases exit 1 and run no shell. This is a reporting
defect, not a request to change execution order. Route the authored-source
wrapper through the existing classified reporting boundary, preserving its
records and original result. Add a human-output assertion beside JSON for
these parser refusals; synthetic catalog rendering does not exercise this
boundary.

### R1-F2 — Generated explanations still travel as quoted detail and display notes (high)

**Authority: spec**, decision 1 explicitly says this is a semantic rule:
renaming a sentence does not make it a fact; only external or authored text
may be quoted. It also explicitly forbids moving generated explanations into
display-only notes. Requirements 1 and 5 make the completed migration apply
to every template and producer. The current code deliberately retains native
sentences under `description`, `parser_message`, `validator_message`,
`replacement`, and sometimes `provider_message`.

**Class:** generated explanation text is relabeled as evidence instead of
being represented by typed operands and written by the template.

For example, `initialize: 42` produces a `description` saying that a stack
must be a list or dictionary, ending in `got number`. The lifecycle template
adds a generic introduction and prints that sentence. The code still owns
the actual explanation. Claudine's public `from_claudine_error` likewise
passes its own empty-`patterns` explanation straight through a
`config/invalid-value` template.

The sweep followed generated strings from their projectors to every affected
template family, and distinguished them from legitimate quotations. Public
API probes reused the native error shapes in the existing producer tests;
the real CLI probes additionally reached lifecycle, directive, expression,
and sequence-option errors. The following rows are the repair inventory;
multiple variants sharing one projection and template are named together.

| Instance | Site / shape tested or inspected | Observed | Expected |
| --- | --- | --- | --- |
| R1-F2.1 | Darkmatter `document_events`: expression parse / condition parse, invalid callbacks, `ContractViolation`, `Other` → `expression/malformed`, `expression/arguments/invalid-value` | Own parser/function sentences printed as `parser_message` or `description`; real `{{ 1 + }}` confirms the parser route | Typed parse/rule facts; template explains the error |
| R1-F2.2 | Darkmatter collection projection: invalid source, callback, pattern binding → `collection/not-iterable`, `collection/invalid-type`, expression template | Collection engine's generated explanation is quoted | Source kind, binding/member, and violated rule as facts |
| R1-F2.3 | Darkmatter directive projection: malformed map/filter region, transclusion, disclosure, toc-linking, file-links → `directive/malformed` | Real `::toc-linking` and `::map items bad` print own parser sentences | Directive, missing operand or rejected option, and typed parser reason |
| R1-F2.4 | Darkmatter execution projection: shell directive/suffix parsing → `shell/malformed`; lifecycle expression/shape/arity failures | `parser_message` / `description` still carry generated guidance | Typed grammar/rule facts and template wording |
| R1-F2.5 | Darkmatter schema grammar → `schema/malformed`; style validation → `style/invalid-value` | Own SimplifiedSchema/style explanations are treated as quotations | Typed grammar/style cause and operands; third-party validator wording remains allowed |
| R1-F2.6 | Claudine `from_claudine_error`: `ConfigValidation`, protect policy/mapping, policy discovery/ambiguity → `config/invalid-value`; unsupported MCP/policy operations → `command/invalid-value` | Five public config/policy error probes retain their complete supplied explanations in `description`; unsupported-operation arms use the same pattern | Distinct rule tokens and operands, not the generated sentence |
| R1-F2.7 | Claudine lifecycle facts: invalid property, stack shape, long-form action → `lifecycle/invalid-type` | All three public error probes print their generated `description` | Actual shape, action parameter, and rule facts |
| R1-F2.8 | Claudine loop facts: `LoopInvalid`, `InvalidAction` → `lifecycle/invalid-value` | Both public probes quote the loop/rule sentence | Rule identity and relevant key/action operands |
| R1-F2.9 | Claudine prep/proxy/initialize/requeue and unclassified action failure → `lifecycle/failed` | Public wrapper probes quote runtime explanations as `description` | Preserve a typed immediate cause or typed wrapper failure; template explains it |
| R1-F2.10 | Both lifecycle grammar projections → `lifecycle/removed` | `RemovedGrammar.replacement` can be a generated rule sentence, such as “a loop has no fail_fast” | A typed removed rule; a renamed event's replacement name remains a valid fact |
| R1-F2.11 | Claudine sequence declaration/group/side-effect/generic definition → `sequence/invalid-type` | All four public probes quote `description` | Typed declaration/group/action rule and operands |
| R1-F2.12 | Claudine sequence task-option, placement, unsupported/pending constructs → `sequence/not-allowed` | Native hints/rule sentences remain `description`; real task-option failure repeats its Rust hint | Typed option/construct/restriction facts and specific template advice |
| R1-F2.13 | Remote refusal projection → `expression/*`, `transclude/not-approved`; session-taint projection | Own invalid-permissions text can be `provider_message`; two taint detector fallback sentences also claim provider authorship | Preserve typed config refusal; distinguish absent provider text from a native detector verdict |
| R1-F2.14 | Setter/schema validation supplier suffixes → `validator_message`; supplied interpolation display note; Claudine reference-search display rows | Native supplier/search explanations survive in quotations or display notes. `document::evidence` clears notes only for references, shell, system, internal; a `parameters/*` reference refusal retains its rows | Supplier/search facts, template-written sentences; keep neutral relationship labels |
| R1-F2.15 | External YAML/JSON/JSON5, URL, OS and provider errors; schema-authored descriptions/replacement advice | Named quotations are legitimate; malformed-data and OS producer tests pass | Clean: retain literal quoted evidence and redaction |
| R1-F2.16 | Native `Display`, `RegistrationDiagnostic.message`, literal preparation fallback | Separate compatibility/native surfaces are explicitly allowed | Clean provided they do not become the successful catalog message |

Relevant owning code is Darkmatter's
[document-event projector](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs:226),
[execution projector](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/user_events/execution.rs:598),
and [display evidence filter](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/user_events/document.rs:193),
plus Claudine's
[config/error projector](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/diagnostics/user_events.rs:171),
[lifecycle facts](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/error/user_events/lifecycle_facts.rs:18),
and [sequence facts](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/error/user_events/sequence_facts.rs:15).

The producer tests' assertion that a message does not contain
`error.to_string()` is insufficient: the complete error has an outer prefix,
while the template quotes only its inner sentence. The tests pass with this
defect. Repair the facts at the source of each rule, update the affected
templates, contracts, docs, and skills, and assert those typed facts through
the public result. This is substantial work, but it is the fix's explicit
purpose; neither an escaping layer nor additional quotation names repairs it.

### R1-F3 — Authored body producers do not retain available excerpt context (high)

**Authority: spec**, decision 3 requires: “A producer that proves an offending
site in text it already holds must retain it and the available context.” It
also requires the same evidence in terminal, HTML, and DMLS hover. The
one-line fallback is allowed when surrounding source is unavailable; it does
not excuse discarding source that the parser or document snapshot holds.

**Class:** source evidence is truncated before it reaches the placement plan.

The renderer can display a full `CapturedSite`, but the ordinary body paths
often supply only a `DiagnosticExcerpt`, or nothing. The fallback in
`catalog::source_for` cannot recover neighbors that were discarded.
Darkmatter's source projection still retains one line in
[inclusion_site_source](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/markdown/compose/report_diagnostics.rs:1786).
The DMLS
[passive expression attachment](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/dmls/src/diagnostics/user_events.rs:12)
has the complete snapshot text but constructs only `DiagnosticExcerpt::at_offset`.

For each runtime row below, I used a five-line body: `Before one.`, `Before
two.`, the offending line, `After one.`, `After two.`. Default `context=2`
therefore has two available lines on each side. The unedited ordinary-text
control composes successfully.

| Instance | Site / offending line | Observed | Expected |
| --- | --- | --- | --- |
| R1-F3.1 | Body expression parse: `{{ 1 + }}` | Only the marked expression and caret | Marked line plus both preceding/following lines |
| R1-F3.2 | Body substitution warning: `{{ missing }}` | Only the marked substitution | Same available context |
| R1-F3.3 | Body directive parse: `::toc-linking` | Location link, no source block | Capture directive and available context at its proven span |
| R1-F3.4 | Transclusion reference: `::file ./missing.md` | One marked line | Available authored context |
| R1-F3.5 | Hyperlink reference: `[read](./missing.md)` | One marked line | Available authored context |
| R1-F3.6 | Image reference: `![show](./missing.png)` | One marked line | Available authored context |
| R1-F3.7 | DMLS passive substitution / condition projection | Source inspection confirms whole snapshot → one-line excerpt; protocol hover/snapshot tests pass but do not demand neighbors | Retain an anchored snapshot site; hover uses that capture |
| R1-F3.8 | Frontmatter schema constraint / removed key | Captured context and whole property appear; clean control | Preserve fences, bounds, and marked value |
| R1-F3.9 | Full-site presentation API, related/cause placements, moved site, unavailable capture | Focused L1 tests pass; clean | Preserve literal rendering, missing-site behavior, and independent evidence |

Retain the authored source `Arc` and proven anchor at these producer
boundaries. Do not reopen files in presentation. Extend the end-to-end tests
with neighboring text, including transcluded authoring files and DMLS
snapshot replacement. Keep the useful one-line fallback for callers that
really possess only one line.

### R1-F4 — Refusal projections discard facts needed to explain the repair (high)

**Authority: spec**, decision 1 says “Removing a prose field must preserve
the information it carried,” and requirement 5 requires changing a producer
when it cannot supply the facts a clear message needs. Two different,
realistic configuration or trigger errors now produce indistinguishable
facts and generic guidance. This is the opposite failure mode from R1-F2:
deleting the sentence without capturing its meaning also leaves the
migration unfinished.

**Class:** a detailed refusal is collapsed to a coarse category before the
template and lifecycle handler can distinguish its cause.

The Claudine package's
[from_config_problem](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/diagnostics/user_events.rs:287)
maps every non-syntax, non-unknown-key problem to `invalid_setting`, retaining
the pointer but no constraint or invalid value. Public probes using the
existing `ConfigProblem` fixture shape with `/timeout` and either “expected a
positive duration” or “expected a string, found an object” yield identical
detail and message: “The setting at /timeout holds a value Claudine cannot
accept. Correct it at the location below.” The author cannot learn which
correction is needed.

| Instance | Sibling site / shape | Observed | Expected |
| --- | --- | --- | --- |
| R1-F4.1 | Claudine config problem, same pointer, duration constraint versus object type | Identical `invalid_setting` detail/message | Typed expected shape or constraint and safe offending value |
| R1-F4.2 | Darkmatter `SchemaError::TriggerMatch`, unknown `file_nam` versus wrong type for `file_name` | Both public report projections retain only `reason: trigger_match`, `field: match`, and the same message | Rejected key, expected shape/value, and typed match-rule failure |
| R1-F4.3 | Darkmatter `ConfigReason::InvalidGlob`, `ExpansionFailed`, `CommittedTreeUnreadable` | `ConfigReason::facts` retains only pattern or nothing; inner cause is unavailable to the template. Source-confirmed sibling | Preserve typed expansion failure / named external I/O or glob evidence at capture |
| R1-F4.4 | Registration `FunctionsIncomplete`, `CatalogInvalid` | `RegistrationReason` retains function names or a unit variant; per-function/catalog cause is discarded. Source-confirmed sibling | Keep the reason each named function/catalog failed, as structured facts |
| R1-F4.5 | Claudine unknown config key; Darkmatter typed schema constraints | Public control returns the key, or minimum and property; clean | Preserve these specific explanations |
| R1-F4.6 | Data contract projection | Keeps expected/actual type and each failing data pointer; control run confirms this. Per-violation reason is still generalized to `contract_mismatch` | Keep existing evidence and preserve the original typed violation category when migrating it |
| R1-F4.7 | Heading normalization | `normalization_records` still sends `count`, `target`, and `would_become`; clean for that path | Do not restore a count indiscriminately where the producer did not know one |

The sibling sweep follows the log's admitted information losses through the
[schema projector](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/user_events/document_schema.rs:701),
[config facts](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/config/load/error.rs:245),
[registration reasons](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/config/registration.rs:899),
and [data projection](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs:466).
The configuration and trigger rows were reproduced through public results;
the marked source-confirmed rows identify additional capture sites rather
than claiming separate CLI reproductions.

Preserve the smallest typed cause needed for each distinct correction and
write its explanation in the template. Do not restore whole native sentences
or manufacture a new classification for every wording difference. Tests
must distinguish two causes with different repairs, rather than assert only
that a token exists and rendering avoided the fallback. Work already
scheduled elsewhere does not authorize dropping this spec's preservation
requirement.

### R1-F5 — Remaining slow tests lack the required bounded remediation record (high)

**Authority: spec**, final validation requires the affected areas' L1 suites;
this review's explicit slow-test readiness rule requires either tests below
5 seconds or a complete still-slow report after the bounded improvement
attempts. The final implementation log records outstanding macOS and DMLS
slow cases after “one” attempt that “changed no test,” with missing individual
names and alone measurements for groups. That does not establish the stated
exception. This is about observed test cost, not a demand for new cross-OS
proof.

**Class:** repeated process/server setup exceeds the L1 budget and the
record stops before the required measured remediation or complete exception
report.

| Instance | Site / ordinary test workload | Recorded result | Required outcome |
| --- | --- | --- | --- |
| R1-F5.1 | DMLS `current_member_diagnostics::sequence_task_guard_known`, `::sequence_task_guard_unknown` | Final Linux package run: 5.11 s, 5.07 s; about 3 s alone for the group; earlier same-cause work includes a reverted cache change | Reconcile the existing attempts across phases; do not restart an exhausted budget. Retain exact before/after, alone/package measurements and the remaining status |
| R1-F5.2 | Claudine CLI macOS `initialize_state_matrix` (29 slow tests) | Up to 6.4 s; individual names/alone times absent; one inspection, no changed test | Bounded measured improvement or complete still-slow exception record |
| R1-F5.3 | macOS `doctor` (3), `installed_registration` (2) | Up to 5.9 s / 7.8 s; not measured alone | Same |
| R1-F5.4 | macOS `pi_managed_rpc`, `loop_gate_ambient`, `context_command`, `codex_app_server` (one each) | 5.1–6.4 s; not measured alone | Same |
| R1-F5.5 | Earlier Windows/WSL spawn groups and Linux `lifecycle_prep::a_helper_called_on_every_outer_pass_runs_each_time` | Earlier runs slow; final record says Windows/WSL and the last Claudine Linux suite had none | Clean latest evidence for those runs; do not repeat already qualifying passes solely for this review |
| R1-F5.6 | This review's four L1 slices, 221 tests total | No test at or above 5 s | Clean; these slices do not erase the earlier full-run slow observations |

The implementation log's Phase 4, Phase 5, and Phase 6 sections are the
evidence ledger. Its grouping does not identify every remaining test, so
this review cannot truthfully invent the missing names or per-test times.
Recover those identities from the recorded runs when repairing the ledger.
Investigate the shared spawn/setup cost once per cause, preserve every
behavioral assertion, respect attempts already spent, and stop after the
allowed budget. Do not fix this with a tier rename, timeout, ignored test,
or another transfer to a later spec.

### R1-F6 — Ten shipped templates still read source line numbers (high)

**Authority: spec**, decision 3 and ruling 6 say: “A line number survives in
one place: the clickable location link,” and “no template reads a line
number.” The completed templates still interpolate source coordinates from
`detail.data_location.line`, `detail.line`, and mapped `i.line`. The passive
verifier rejects coordinate reads only outside `err.detail` and
`err.cause.detail`, so the catalog check accepts these violations.

**Class:** source-coordinate restrictions are bypassed through detail
payloads and map bindings.

The public `PreparedTemplate::render_value` sweep started with each shipped
template's own example and changed its data location to
`{file: rows.yaml, pointer: /1, line: 7}`. For `body/empty`, it changed the
existing excluded block's `line` to 7. All ten prepare and print the source
line. A real `load_data` contract failure also prints “line 1 of the file.”

| Instance | Site / shape | Observed | Expected |
| --- | --- | --- | --- |
| R1-F6.1 | `parameters/missing`, data location | “line 7” | Source coordinates only in location links |
| R1-F6.2 | `parameters/invalid-type`, data location | “line 7” | Same |
| R1-F6.3 | `parameters/invalid-value`, data location | “line 7” | Same |
| R1-F6.4 | `parameters/unknown`, data location | “line 7” | Same |
| R1-F6.5 | `parameters/removed`, data location | “line 7” | Same |
| R1-F6.6 | `parameters/malformed-path`, data location | “line 7” | Same |
| R1-F6.7 | `parameters/missing-file`, data location | “line 7” | Same |
| R1-F6.8 | `data/invalid-type`, contract violation | “line 7 of the file” | Same |
| R1-F6.9 | `data/malformed`, syntax and header-width branches | Data-location line is interpolated; header branch separately reads `detail.line` | Same in both branches |
| R1-F6.10 | `body/empty`, excluded-block map | Condition “at line 7” | Condition text and proven site links, no coordinate interpolation |
| R1-F6.11 | `err.location`, related/cause/trail coordinates and whole objects | Existing direct/indexed/aliased read tests reject them; clean | Preserve these guardrails |
| R1-F6.12 | CSV column ordinal, byte offset, output line count | These describe data fields, invalid bytes, or volume, not a source line to jump to | Clean: do not ban unrelated numeric facts by field name |

The darkmatter library's
[admit_read](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/user_events/template/expressions.rs:258)
contains the detail exemption. Remove the source-line prose from the ten
templates and retain coordinates as report-only facts where required by the
existing record contract. Use captured sites and existing links for human
navigation. Strengthen the shipped-template check for these coordinate paths
and their map aliases; do not introduce a blanket ban on a field named
`line` or `column`, since some are legitimate quantities.

## Verification and coverage level

Fresh Linux builds of `darkmatter-cli` and `claudine-cli` succeeded. The
catalog check verified **156 templates and 170 active classifications**.
These canonical nextest slices passed, with no test at or above 5 seconds:

- Darkmatter template safety/declarations, placed excerpts, DMLS template
  requests: 48 tests.
- Darkmatter document/reference/schema producers, occurrences, and DMLS
  document/hover requests: 158 tests.
- Claudine configuration projections and real resume/initialize-shell CLI
  paths: 5 tests.
- Claudine lifecycle/sequence fact projections: 10 tests.

Temporary review-only examples exercised public native-error projections and
all ten coordinate-reading templates. They were removed after execution;
no review harness was left in a compiled target. Direct CLI reproductions
were run from temporary directories with closed stdin. The examples above
describe their inputs and results without relying on temporary files.

| User-facing requirement | Strongest evidence examined | Assessment |
| --- | --- | --- |
| Passive grammar, closed facts, both conditional branches, maps, inheritance, fallback | L1 public preparation/catalog tests | Appropriate level; examined cases pass |
| Literal values, placement order, source changes/removal, retained occurrence | L1 shared-tree tests and DMLS protocol hover tests | Appropriate level; producer capture remains incomplete under R1-F3 |
| Same facts/prose/time and excerpt-free JSON/lifecycle records | L1 occurrence/presentation tests and real CLI runs | Appropriate level; human lifecycle route differs under R1-F1 |
| Resume and initialize-shell classification, no launch, safe typed changes | L1 real producer/CLI tests; implementation log records eight corresponding tmux L2 cases | Required boundaries represented; no L3 keyboard behavior is specified |
| Styled removed-key and inline-mismatch excerpts in a real terminal | Implementation log records the two named tmux L2 captures, with their updated assertions inspected | Appropriate level; the unrun WezTerm twin is explicitly missing evidence, not a pass |
| Full-suite completion and test speed | Implementer's final suites and timing ledger; review's focused slices | Full suites were not rerun during review; outstanding timing work is R1-F5 |

No new parser for an external file/configuration format was added by the
final enforcement change. The broader mechanism adds template metadata
validation: the existing L1 tests exercise absent/null/wrong-type/empty
`detail-usage`, invalid entries/consumers, and strict frontmatter loading
(duplicates, trailing content, malformed/unclosed YAML). Those tests passed.
The input robustness matrix does not apply to the template body grammar or
rendered event payloads. No matrix finding was inferred from `Option` or a
default without checking the actual validator.

Cross-OS proof is left to CI as requested. The recorded slow tests are
reported separately above; this review does not describe the entire
implementation history as an unqualified passing run.

## Implementation decisions (informational)

Two independent readers examined the spec and both implementation records in
parallel before the spec comparison. Neither found general permission to
depart from the completed contract. Temporary legacy allowances applied only
during migration. No recorded decision requires a human stop: accepted
internal choices are reversible, and verified departures have a repair
direction in the spec. The following inventory includes the choices flagged
for the author and deferred work; an entry here is not an approval of an
associated finding.

| Choice | Review disposition |
| --- | --- |
| 1. Common lifecycle refusal vocabulary; `verb` renamed to `action`; parent `target`/Claudine `command` removed | Keep the focused inherited contract; no compatibility aliases are required |
| 2. Identical seventeen-token enum in parent and both children | Keep; preserves inherited types and completion |
| 3. Optional lifecycle `err.app` for occurrence-free snapshot fallback | Keep this bounded fallback; occurrence records still require attribution |
| 4. Shape-only built-in metadata lives in the registry, including aliases | Keep; one source of function behavior |
| 5. Blocker explanations use the first prepared paragraph, initially only for migrated templates | Keep the final universal behavior; temporary branch removed |
| 6. Attribute Claudine when storing the occurrence | Keep; preserves shared preparation cells |
| 7. Mark every line of a multiline value, suppress old duplicate excerpt | Required by the spec, despite the compact sample |
| 8. DMLS refusal data uses classification/path/reason/subject; unknown calls use `host_call` | Keep the located typed result; no new author decision |
| 9. Attach optional evidence only if selected template declares it; exact deny matching | Keep closed contracts and exact semantics |
| 10. Human resume labels in status output, tokens in event facts | Keep separate native display labels |
| 11. Untyped config/protect/policy sentences quoted as `description` | R1-F2; deferred typing is required work, not a human choice |
| 12. Coarse config/registration/trigger/setting tokens replace detailed causes | R1-F4; capture needed distinctions |
| 13. Optional facts added to existing error variants; setter cause boxed | Keep; preserves existing variant checks and error-size constraints |
| 14. Private validator cache for template preparation | Keep; protects document validators from catalog eviction |
| 15. Typed near-miss suggestion only for one admissible wrong key | Keep the bounded implementation; no new multiple-key suggestion feature requested |
| 16. Incremental hint suppression during migration, final record hints/notes removed | Correct direction; remaining display-note bypass is R1-F2 |
| 17. Typed network remedy and dry-run consequence tokens | Keep; spec requires template-owned tool-specific advice |
| 18. Temporary prose in shared producers serving unmigrated expressions | Temporary rationale cannot justify the final R1-F2 instances |
| 19. Data coordinates kept for report consumers | Keep machine facts; their human line-number reads are R1-F6 |
| 20. Provider option rejection retains quoted option and `forwarded: true`, not every forwarded switch; unreachable native branch kept | No extra switch-list feature or dead-code cleanup required |
| 21. Supplier explanations appended to validator text | R1-F2; defer no further without typed supplier facts |
| 22. Registration projects identity only when declared; retains native compatibility message | Keep native compatibility text separate from event message |
| 23. Own-parser/style explanations treated as quotations | R1-F2; typing was deferred as large mechanical work but remains in scope |
| 24. Per-family suppression helpers during migration | Internal staging is acceptable; final residual explanatory rows are R1-F2 |
| 25. Concatenated backticks remain literal/escaped | Keep literal-data semantics; template authors can use existing markup/block branches without a new intrinsic |
| 26. Reference base/resolved/failure facts are lifecycle-only; tree-escape wording becomes coarse | Unprinted handler facts are allowed; preserve meaningful refusal causes under the information-retention repair |
| 27. Probe target bytes in transclusion projector to derive `binary` | Prefer capturing when composition reads them; no new effect engine is requested by this review |
| 28. Native invalid-permissions text called `provider_message` | R1-F2; carry the typed config verdict through the remote boundary |
| 29. Nested-literal/ICMP facts added; location fallback added for three observed Claudine variants | Keep observed repairs; speculative other location variants were not promoted to findings |
| 30. Data violation category, merge-key guidance, heading count, literal-boolean wording reduced | Retain the smallest known typed facts under R1-F4; do not invent facts, and note the clean normalization count path |
| 31. Public link-title `ignored` list | Keep; bounded operand capture authorized by the migration |
| 32. Entry-point parity reruns failed compose as JSON | Reversible test method; no author decision |
| 33. Argument title parentheses removed; malformed expression omitted from title | No separate polish finding; the functional findings take precedence |
| 34. Orchestration descriptions and generated replacement wording quoted | R1-F2 |
| 35. Legacy cause prose temporarily quoted in lifecycle wrapper | The phase rationale is historical; final wrappers must use typed causes, under R1-F2 |
| 36. Typed edit failures and `TerminalShortfall` instead of more codes | Keep; no classification split is needed merely for formatting |
| 37. Hint suppression extended to orchestration | Keep intended migration, subject to R1-F2/R1-F4 |
| 38. Empty agent body uses `output/empty`; mismatch marks prompt and sequence; shared cycle/hop wording; sequence paths handler-only; omitted task label; lowercase provider; existing cross-package classifications retained | No new ruling needed; preserve proven supplier sites and useful facts during repair |
| 39. `CapturedOccurrence::Display` prefers its typed source error | Keep native `Display` independent of a reason token |
| 40. Source-specific provider/runtime/snapshot reason aliases retained | Keep; a shorter canonical vocabulary is not required |
| 41. Two older provider quotations stay named `native_line` | Keep; naming consistency alone does not justify a fix cycle |
| 42. Open-string internal invariant; author-reachable fallback cases and second unclassified native entry | No closed-enum redesign requested; correct record classification claims as noted below |
| 43. Retired guardrail warning becomes `config/invalid-value` | Keep; existing code and a typed reason express author-owned configuration |
| 44. Untyped shell/system/internal evidence and tips dropped | Preserve load-bearing refusal meaning under R1-F4; optional tips and unproven line numbers need not be restored indiscriminately |
| 45. Typed shell-resolution cause selects its underlying code; approval-closed remains `shell/failed`; changed commands typed | Specific cause projection has a bounded recommendation within decision 1; no pending classification ruling requested |
| 46. Assertions weakened after fact removal; obsolete migration test removed; nested-string hover replaces absent shipped nested-list case | Remove obsolete migration tests; strengthen explanation/preservation assertions under R1-F2/R1-F4 |
| 47. Session-taint detector fallback called provider text | R1-F2; distinguish native detector facts from provider quotations |
| 48. Literal fallback also loses automatic excerpts | Keep template-only placement; do not add a second excerpt mechanism |
| 49. One-line evidence fills a placement without a full site | Explicitly allowed by the spec; plan premise was narrower. R1-F3 concerns source actually available to the producer |
| 50. Specific missing-input/picker/setter/model advice dropped | Optional example tips need no new feature; meaningful refusal distinctions remain required. Public picker-error controls already give interactive/no-match remedies, so do not assume the log's generalized picker concern describes every current path |
| 51. Short producer display rows retained for most families and moved after excerpts | Neutral facts may remain evidence; explanatory rows must migrate under R1-F2 |
| 52. Additional glob tokens and real-producer proofs | Keep; closes real fallback failures within scope |
| 53. File-argument templates give sigil advice even for ordinary misses | Keep as a reversible wording choice; no additional sigil feature required |
| 54. Heading anchor retained independently of excerpt coordinates | Keep; restores established navigation |
| 55. Six-view, 182-entry gallery; test-only related/cause placements | Keep; no shipped template must use every admitted placement form |
| 56. Multiline interpolation becomes a paragraph; literal generated backticks; code-span wrapping | No new literal-block syntax required; keep literal data and use existing template constructs for any later wording improvement |
| 57. Two test names still mention removed hints | No blocking naming-only request |
| 58. Direct macOS area runs when cross-check PATH lacked `just` | Accept recorded scope; cross-OS evidence itself is not a readiness gate here |
| 59. macOS wrapping/path assertions normalized; closed-port fixture; canonical comparison avoids choosing a public path spelling | Keep bounded test fixes; no new product path rule requested |
| 60. Final record continued in implementation-log rather than implementation.md; WezTerm twin, full macOS rerun, rig receipts deferred | Correct stale record statements; accept explicitly missing alternate-backend/receipt evidence without treating it as a pass |

The log also proposed deferred typed migrations, restoration of dropped
facts, multiline formatting, test renames, investigation of unobserved
expression locations, and slow-test work. The typed-message and retention
work is covered by R1-F2/R1-F4; slow work by R1-F5. The remaining reversible
or speculative items do not merit interrupting the author. A separate plan
for leftovers is not a ruling to remove these requirements from this fix.

## Implementation-record corrections

I corrected only the two permitted records, with dated notes:

- `implementation.md` still labeled Phase 4/5 families “legacy,” described
  the exemption set as present, and said later migrations were still to come.
  The current source and passing 156-template catalog check prove strict
  declaration enforcement is now in place. The record now says that and
  points to the later phase log. This does not claim all message semantics
  are compliant.
- The log's decision list incorrectly put `LinkingError`, `Sqlite`, and
  `PolicyApplyFailed` under `internal/bug`. Their current Claudine projector
  arms use `system/file/not-writable`, `system/file/not-readable`, and
  `system/file/not-writable`. The list and dated correction now state those
  verified classifications.

These record corrections are not findings or human-review items. No spec
frontmatter was edited.

## Repair

> **started at:** 2026-12-06T23:25:37-08:00
>
> An earlier run of this repair began at 2026-12-06T22:53:49-08:00 and was
> interrupted; its ledger rows are kept below.

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Human md lifecycle refusals bypass the event templates. **Class:** an error wrapped before execution is classified for the machine reporter but reaches the human reporter unclassified, so the two outputs disagree. | fixed | Every child row is fixed or clean; the wrapper and the call-rejection path both reach the classified reporter. `compose_lifecycle_grammar_refusals` passes in the final full run. |
| R1-F1.1 | `md compose`, numeric stack: shipped `lifecycle/invalid-type` entry in human output | fixed | Human output now shows `Invalid Lifecycle Shape: initialize (lifecycle/invalid-type)`, the template text, `doc.md:2`, and the marked line. Test `compose_lifecycle_grammar_refusals::a_numeric_initialize_stack_is_a_shipped_entry_on_the_terminal`. |
| R1-F1.2 | `md compose`, malformed `when`: shipped `expression/malformed` entry | fixed | Human output shows `(expression/malformed)`, template text, `doc.md:3`, marked `when` line. Test `a_malformed_when_is_a_shipped_entry_on_the_terminal`. |
| R1-F1.3 | `md compose`, initialize shell: `lifecycle/not-allowed/shell`, explanation, remedy, captured site | fixed | Human output shows `(lifecycle/not-allowed/shell)`, the shell-free explanation, the move-to-`start` remedy, `doc.md:3`, and the marked shell line; the marker file is never written. Test `an_initialize_shell_is_a_shipped_entry_with_its_remedy_and_site_on_the_terminal`. |
| R1-F1.4 | Same three inputs as JSON: preserve codes and prepared messages | clean | JSON codes, titles, and messages unchanged with empty stderr: three `*_is_the_same_shipped_entry_in_json` tests in the same module. |
| R1-F1.5 | Removed-schema-key failure in `md`: preserve classified path | clean | `schema_key_hints::compose_reports_a_removed_key_from_its_shipped_template_in_plain_and_json` passes. |
| R1-F1.6 | Claudine initialize-shell and resume CLI fixtures: preserve refusal before launch and cleanup assertions | clean | Claudine `compose_initialize_staged_boot::{an_unapproved_initialize_shell_is_refused_before_the_body_is_discovered, initialize_shells_are_forbidden_even_with_yolo_across_entry_paths}`, `lifecycle_initialize_zero_attempts::a_zero_attempt_resume_in_initialize_reports_no_session_without_finalize`, `sequence_containers::root_resume_reports_typed_no_session_error_and_cleans_up` pass. |
| R1-F1.8 | Sibling sweep: remaining pre-execution error conversions in both CLIs | clean | Other pre-execution conversions in the darkmatter CLI compose route (`stamp_lifecycle_shells`, bootstrap compose, both preflight approval walks, main compose) already produce `ClassifiedFailure` or an admitted `MarkdownError`; probed `composed: - shell: "echo {{ composed_thing.x }}"` gives `parameters/missing` in both outputs. `WithAuthoredSource` has no other use in either CLI. Other `Report::new` sites wrap `ConfigError` (deliberately native), `DocumentArgumentError` (admitted), or sit inside `ClassifiedFailure`. Claudine CLI has no equivalent wrapper; covered by the R1-F1.6 controls. |
| R1-F1.7 | Sibling: `md compose`, lifecycle call that can never bind: classified `expression/arguments/*` entry in human output | fixed | Sibling found by the sweep: `reject_incompatible_calls` in the same module returned the call-rejection error with `Report::new`, so the terminal printed the native `can never bind` sentence while JSON reported `expression/arguments/*`. Routed through `ClassifiedFailure`. Tests `a_rejected_lifecycle_call_is_a_shipped_entry_on_the_terminal`, `a_rejected_lifecycle_call_is_the_same_shipped_entry_in_json`; four existing tests that pinned the native sentence now assert the classified entry. |
| R1-F2 | Generated explanations still travel as quoted detail and display notes. **Class:** a sentence the producer generated is relabeled as quoted evidence or a display note instead of being carried as typed operands that the template words. | unresolved | Rows R1-F2.1 through R1-F2.62 are fixed or clean; `user_event_sentences` has empty pending lists and guards new sentence fields. R1-F2.63 remains open. |
| R1-F2.1 | Darkmatter expression parse / condition parse, invalid callbacks, `ContractViolation`, `Other`: typed parse/rule facts | fixed | See R1-F2.36 and R1-F2.37. |
| R1-F2.2 | Darkmatter collection projection (invalid source, callback, pattern binding): source kind, binding/member, rule as facts | fixed | `CollectionError` carries `CallbackRule`, `actual_type`, `declared`, `role`; `collection/not-iterable` sends `actual_type` + `declared`, `collection/invalid-type` sends `failure` + `role` + `field` + `entry_type`. Decision: an empty callback option (`filter=""`, `sort=""`, `while=""`, `until=""`) is now `Malformed` with `failure: empty_value`, as the empty positional callback already was, instead of adding a duplicate callback rule. Collection slices pass. |
| R1-F2.3 | Darkmatter directive projection (map/filter region, transclusion, disclosure, toc-linking, file-links): directive, operand/option, typed reason | fixed | `DirectiveFailure`/`DirectiveRule` decided at the refusal site; `directive/malformed` sends `failure` + `option`/`other_option`/`expected`/`found`/`syntax`. `compose_typed_event_facts` checks real `md compose` human and JSON output for `::toc-linking` and `::map items bad`. |
| R1-F2.4 | Darkmatter execution projection (shell directive/suffix parsing; lifecycle expression/shape/arity): typed grammar/rule facts | fixed | See R1-F2.38, R1-F2.39, and R1-F2.47. |
| R1-F2.5 | Darkmatter schema grammar and style validation: typed cause and operands; third-party validator wording stays quoted | fixed | See R1-F2.26, R1-F2.27, and R1-F4.14. |
| R1-F2.6 | Claudine `from_claudine_error` config/protect/policy and unsupported MCP/policy operations: rule tokens and operands | fixed | One `error::Refusal` type (`Check` token, `name`, `value`, `provider`) wraps 69 config, policy, linking, and MCP sites; `config/invalid-value` and `command/invalid-value` read `detail.rule`. Tests `a_configuration_refusal_sends_the_check_it_failed`, `a_semantic_configuration_refusal_names_its_rule`. |
| R1-F2.7 | Claudine lifecycle facts (invalid property, stack shape, long-form action): shape, parameter, rule facts | fixed | See R1-F2.46 and R1-F2.47. |
| R1-F2.8 | Claudine loop facts (`LoopInvalid`, `InvalidAction`): rule identity and key/action operands | fixed | `Fault<LoopRule>` and `Fault<LoopActionRule>`; `loop_config_matrix` and `sequence_grammar_matrix` pass (215). |
| R1-F2.9 | Claudine prep/proxy/initialize/requeue and unclassified action failure: typed immediate cause or wrapper failure | fixed | No producer sends `description` on `lifecycle/failed`; the field, its template block, and `describe_unclassified` are gone. Causes are `action_failure` tokens with operands (`file_reference` with `failure` + `reference_failure` + `reference`, `reserved_key`, `declaration_key`, `child_failed`, `cleanup_failed`, `output_open` with quoted `os_error`); prep, initialize, and requeue wrappers send their step and keep the child's occurrence as the event or its cause. Decision: host seams returning erased errors carry an `ActionFaultError` found in the chain, rather than widening `LifecycleHost::commit_set`. |
| R1-F2.10 | Both lifecycle grammar projections → `lifecycle/removed`: typed removed rule; a renamed event's replacement name stays a fact | fixed | See R1-F2.40 and R1-F2.48. |
| R1-F2.11 | Claudine sequence declaration/group/side-effect/generic definition: typed rule and operands | fixed | `Fault<SequenceRule>` at every producer. Test `a_refused_sequence_sends_the_rule_it_breaks`. |
| R1-F2.12 | Claudine sequence task-option, placement, unsupported/pending constructs: typed option/construct/restriction facts | fixed | `construct` and `description` removed; the template has one block per rule. |
| R1-F2.13 | Remote refusal and session-taint projections: typed config refusal; native detector verdict distinguished from provider text | fixed | See R1-F2.20, R1-F2.41, R1-F2.49, and R1-F2.61. |
| R1-F2.14 | Setter/schema validation supplier suffixes, interpolation display note, Claudine reference-search rows: supplier/search facts | fixed | See R1-F2.28 through R1-F2.33 and R1-F2.58 through R1-F2.60. |
| R1-F2.15 | External YAML/JSON/JSON5, URL, OS, provider errors, schema-authored text: stay quoted (clean control) | clean | YAML, JSON, OS, and Git quotations stay quoted; `user_event_sentences` and the producer tests pass. One lead-in leak found and fixed as R1-F2.17. |
| R1-F2.16 | Native `Display`, `RegistrationDiagnostic.message`, literal preparation fallback: stay separate surfaces (clean control) | clean | `assert_no_inner_sentence` and the fallback checks pass; native `Display` keeps its own message. |
| R1-F3 | Authored body producers do not retain available excerpt context. **Class:** a producer holding the whole authored source reduces it to one line (or nothing) before the placement plan, so the excerpt cannot show context the capture never kept. | unresolved | Rows R1-F3.1 through R1-F3.26 are fixed or clean. R1-F3.27 remains open. |
| R1-F3.1 | Body expression parse `{{ 1 + }}`: marked line plus neighbors | fixed | `compose_body_excerpt_context::a_body_expression_parse_failure_shows_both_neighbors_on_each_side`: two lines each side, caret, no frontmatter. |
| R1-F3.2 | Body substitution warning `{{ missing }}`: same context | fixed | `…::a_body_substitution_warning_shows_both_neighbors_on_each_side`. |
| R1-F3.3 | Body directive parse `::toc-linking`: captured directive and context | fixed | `…::a_body_directive_parse_failure_shows_the_directive_and_its_neighbors`; there was no source block before. |
| R1-F3.4 | Transclusion reference `::file ./missing.md`: authored context | fixed | `…::a_missing_transclusion_target_shows_both_neighbors_on_each_side`. |
| R1-F3.5 | Hyperlink reference `[read](./missing.md)`: authored context | fixed | `…::a_missing_hyperlink_target_shows_both_neighbors_on_each_side`. |
| R1-F3.6 | Image reference `![show](./missing.png)`: authored context | fixed | `…::a_missing_image_target_shows_both_neighbors_on_each_side`. |
| R1-F3.7 | DMLS passive substitution / condition projection: anchored snapshot site; hover uses it | fixed | DMLS protocol test `user_event_occurrences::classified_hover_shows_the_snapshot_neighbors_of_a_substitution_and_a_condition`; unit test `diagnostics::user_events::tests::a_replaced_buffer_leaves_the_old_snapshot_occurrence_its_own_text`. |
| R1-F3.8 | Frontmatter schema constraint / removed key: preserve fences, bounds, marked value (clean control) | clean | `…::a_frontmatter_finding_keeps_its_fences_bounds_and_marked_value`: fences kept, body not pulled in. |
| R1-F3.9 | Full-site presentation API, related/cause, moved site, unavailable capture: preserve (clean control) | clean | Existing `user_event_presentation` and `captured_excerpts` tests pass (48), plus four new `placed_excerpts` cases: shared source, one-line fallback, moved and inserted sites lose the excerpt. |
| R1-F4 | Refusal projections discard facts needed to explain the repair. **Class:** a detailed refusal is reduced to a coarse category token before the template and handler see it, so causes with different repairs produce identical facts. | fixed | Every child row R1-F4.1 through R1-F4.22 is fixed or clean. |
| R1-F4.1 | Claudine config problem, same pointer, different constraint: typed expected shape/constraint and safe value | fixed | `ConfigProblem.rule` is captured where the problem is created and sent as `detail.rule` with `actual_type`, masked `value`, `minimum`, `minimum_items`, `pattern`, `missing_key`, `replacement`, and related operands. Decision: one flat `rule` token beside the unchanged `reason` (alternative: one reason per cause, which would break existing `when:` selectors). Tests `refusals_of_one_setting_send_the_rule_each_broke_and_the_value_as_written` (one pointer, three causes, three messages), `rules_the_schema_cannot_state_name_the_settings_they_involve`, `a_refused_value_is_masked`. |
| R1-F4.2 | Darkmatter `SchemaError::TriggerMatch`: rejected key, expected shape/value, typed match-rule failure | fixed | `TriggerMatch` carries a typed `TriggerMatchRule` (12 rules); `schema/malformed` sends `rule` and per-rule operands (`keys`, `allowed`, `missing_key`, `count`, `children`, `failure`, `glob_error`, `others`). Test `trigger_refusals_send_the_rule_that_was_broken_and_its_operands`. |
| R1-F4.3 | Darkmatter `ConfigReason::InvalidGlob`, `ExpansionFailed`, `CommittedTreeUnreadable`: typed failure / named external evidence | fixed | `failure` (`syntax`, `recursive_prefix`, `remote_prefix`, `malformed_prefix`) with quoted `glob_error`; the unset variable's `name`; quoted `git_error`. Tests `glob_refusals_with_different_corrections_send_different_facts_and_messages`, `an_unexpandable_pattern_names_the_unset_variable`, `an_unreadable_committed_tree_quotes_gits_message`. |
| R1-F4.4 | Registration `FunctionsIncomplete`, `CatalogInvalid`: structured per-function/catalog reason | fixed | `functions: [{name, cause, pointer?}]` with eight causes; `cause` and `parser_message` on the catalog. Tests `incomplete_functions_each_carry_the_cause_that_decides_their_repair`, `an_invalid_catalog_tells_a_type_grammar_error_from_a_broken_catalog_rule`. |
| R1-F4.5 | Claudine unknown config key; Darkmatter typed schema constraints (clean control) | clean | `an_unknown_setting_names_its_key` (Claudine) and `a_frontmatter_value_below_its_minimum_sends_the_limit_and_the_property` (Darkmatter) pass. |
| R1-F4.6 | Data contract projection: keep evidence, preserve original typed violation category | fixed | `data/invalid-type` sends `violation` (12 tokens) and `constraint`, carried on a new `Diagnostic.contract_violation` field because the expression wrapper owns the occurrence. Test `contract_violations_keep_the_rule_that_was_broken`. |
| R1-F4.7 | Heading normalization count path (clean control; no count invented) | clean | Existing overflow assertion strengthened to check `count`, `target`, `would_become`. |
| R1-F5 | Remaining slow tests lack the required bounded remediation record. **Class:** repeated process or server setup pushes tests past the L1 budget, and the record stops before a measured attempt or a complete still-slow report. | unresolved | R1-F5.1 is fixed and Linux records no slow test in an unloaded full run. R1-F5.2 through R1-F5.4 have no macOS after-measurement, and R1-F5.8 records Windows and WSL slow tests with no attempt spent. |
| R1-F5.1 | DMLS `current_member_diagnostics::sequence_task_guard_known` / `_unknown` | fixed | Cause: `builtin_error_codes` and DMLS `template_detail` prepared every user-event template (about 1 s in debug) only to read detail names. One attempt: `user_events::catalog::embedded_detail`, a cached per-code reading of the detail declaration, checked against the prepared templates by `user_event_catalog::the_detail_only_reading_equals_each_prepared_templates_detail`. Linux, `darkmatter-lsp::l1`, alone before → after / package run before → after: `current_member_diagnostics::sequence_task_guard_known` 4.02 → 2.89 s / 5.43 s → under 5 s; `…::sequence_task_guard_unknown` 3.74 → 2.54 s / not recorded → under 5 s; `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown` 3.79 → 2.67 s / 5.07 s → under 5 s; `registered_error_codes::nested_event_fields::wrapper_and_aggregate_facts_reach_nested_lifecycle_fields` 4.06 → 2.97 s / 5.21 s → under 5 s. The final full Darkmatter run (20,066 tests) recorded no slow test. |
| R1-F5.2 | Claudine CLI macOS `initialize_state_matrix` (29 tests) | unresolved | One attempt, verified on Linux only. Cause: each test fanned two file states over threads and ran four `claudine` processes (eight in the two assigned-value tests). Change: one test per row and file state plus a guard `every_case_has_exactly_one_test`; every assertion kept (57 → 118 tests). Linux slowest matrix test in its slice 3.83 → 2.10 s. macOS: up to 6.4 s before (review); the 29 names and after-times are not measured, because `just cross-check … --os macos` builds on the rig and then stops with `just: command not found` (two tries), and no store on this host holds a macOS record. Next action: put `just` on the rig's login PATH, then run `just cross-check claudine-cli --os macos` once and record names and times. |
| R1-F5.3 | macOS `doctor` (3), `installed_registration` (2) | unresolved | One attempt, verified on Linux only. `doctor`: the refused-bundle fixture broke a library every member imports, so each importer prepared it again; it now breaks a file nothing imports, assertions unchanged. Linux alone/slice: `doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_the_human_report_and_is_left_without_fix` 2.82 → 1.40 s / 4.94 → 1.76 s; `…_is_a_fixable_error_in_json_and_is_left_without_fix` 2.84 → 1.45 s / 4.05 → 1.56 s; `doctor::a_repair_blocked_by_a_held_lock_fails_in_both_formats_keeps_every_file_and_a_retry_repairs_it` 3.90 → 3.71 s in the slice (waits a 2 s production lock deadline; not changed). `installed_registration` (claudine lib): no change made; cause is per-process preparation of the registration from text. macOS before: up to 5.9 s and 7.8 s (review); after not measured, same rig blocker as R1-F5.2. |
| R1-F5.4 | macOS `pi_managed_rpc`, `loop_gate_ambient`, `context_command`, `codex_app_server` | unresolved | No attempt spent: the shared cause is the per-process registration preparation (about 1.3 s per `claudine` process), whose remedy is serving registered YAML kinds from the shipped artifact, an artifact-format change outside this fix. Linux slice times now: `pi_managed_rpc::automatic_help_turned_off_by_environment_prints_nothing_and_stops_the_same` 2.86 s, `codex_app_server::automatic_help_follows_the_granted_version_and_keeps_the_stop_schedule` 2.62 s, `loop_gate_ambient::a_retired_loop_read_stops_compose_before_launch` 2.56 s, `context_command::context_reports_preserve_all_columns_at_minimum_supported_width` 1.50 s (the likely candidates; the review gave no names). macOS before 5.1–6.4 s (review); after not measured, same rig blocker as R1-F5.2. |
| R1-F5.5 | Earlier Windows/WSL spawn groups and Linux `lifecycle_prep::a_helper_called_on_every_outer_pass_runs_each_time` (clean on latest evidence) | clean | Linux: `lifecycle_prep::a_helper_called_on_every_outer_pass_runs_each_time` has one slow record (5.596 s, 2026-12-07 03:26 UTC); two later full Claudine runs (16,832 and 16,852 tests) recorded no slow test. The timings store on this host holds Linux rows only, so the Windows/WSL groups rest on the review's own reading of the latest evidence; nothing was rerun. |
| R1-F5.6 | Review's four L1 slices (clean control) | clean | Control; nothing to repair. |
| R1-F6 | Ten shipped templates still read source line numbers. **Class:** a source coordinate reaches message prose through a detail payload or a map binding that the coordinate check does not cover. | fixed | Verifier rule, decided per declared member inside `err.detail` and a proven `err.cause.detail`: a number-typed `line`, `line_number`, or `*_line` is a source coordinate; a number-typed `column` or `*_column` is one only when its object also declares a line coordinate; printing an object that holds a coordinate is refused (`expression/not-allowed`, reason `coordinate_read`). Decision: the interrupted run's rule (a position only when `line` sits beside `file` or a column) left `{line, condition}` and `authored_column` readable and was replaced; a per-declaration flag was rejected as about 35 schema edits, a name ban by R1-F6.12. Every child row is fixed or clean. |
| R1-F6.1 | `parameters/missing` data-location line | fixed | Sentence ends at the pointer; `data_location.line` is a `report` fact. `shipped_messages_print_no_source_line` renders with line 7 and finds none. |
| R1-F6.2 | `parameters/invalid-type` | fixed | Same corpus test, plus real producer `user_event_parameters_producers::a_loaded_value_the_schema_refuses_names_its_data_location`. |
| R1-F6.3 | `parameters/invalid-value` | fixed | `shipped_messages_print_no_source_line`. |
| R1-F6.4 | `parameters/unknown` | fixed | `shipped_messages_print_no_source_line`. |
| R1-F6.5 | `parameters/removed` | fixed | `shipped_messages_print_no_source_line`. |
| R1-F6.6 | `parameters/malformed-path` | fixed | `shipped_messages_print_no_source_line`. |
| R1-F6.7 | `parameters/missing-file` | fixed | `shipped_messages_print_no_source_line`. |
| R1-F6.8 | `data/invalid-type` contract violation | fixed | Real CLI `load_data::a_contract_mismatch_runs_no_later_action`: message has no `line 1`, record keeps `detail.data_location.line`. |
| R1-F6.9 | `data/malformed` syntax and header-width branches | fixed | Both branches: `load_data::an_explicit_name_list_of_the_wrong_width_is_located` (no `line 2`, `detail.line == 2` kept) and the corpus test's syntax and header-width variants. |
| R1-F6.10 | `body/empty` excluded-block map | fixed | Map item prints the condition only; `blocks[].line` is a `report` fact. Corpus test with block line 7; Claudine `dry_run_empty_inline_prompt`, `sequence_live_empty_prompt`, `dry_run_check::an_empty_body_names_the_blocks_that_were_left_out` assert the line appears only in the location link. |
| R1-F6.11 | `err.location`, related/cause/trail coordinate guardrails (clean control) | clean | `coordinates_are_never_read_or_printed` and the DMLS `err.location.line` case unchanged and passing. |
| R1-F6.12 | CSV column ordinal, byte offset, output line count stay legal (clean control) | clean | `quantities_named_like_coordinates_stay_readable`: `columns[].column`, `byte_offset`, `line_count`, string `native_line`, `lines` all render; completion still offers `column` on `columns[0]`. |
| R1-F6.13 | Sibling: declared but unread positions (`list/*` `data_location`, `validation_problems[].location`, `{file,key,line,column}` lists in `session/conflict`, `agent/missing`, `agent/unsupported`) | clean | No shipped template reads them; the corpus test enumerates every declared detail `line`/`column` and proves a read of each is refused. |
| R1-F6.14 | Sibling: `blocks[].authored_column` and line-only objects (`marks[].line`, `spans[].start_line`/`end_line`/`line_number`) refused | fixed | Refusal cases in `detail_source_positions_are_never_read_or_printed`. |
| R1-F6.15 | Sibling: coordinates under a proven `err.cause.detail` refused | fixed | `a_proven_cause_detail_coordinate_is_never_read`: `.line`, `.column`, and the whole object refused; `.file`, `.pointer` render. |
| R1-F6.16 | Sibling: other coordinate-like names (`row`, `position`, `collides_with`, `offset`, `native_line`, `line_shown`) | clean | Each is an ordinal, string, or boolean, not a source line. `darkmatter/user-events/` is the only template tree. |
| R1-F6.17 | DMLS located diagnostic for the new refusal | fixed | `template_refusals_publish_their_typed_reason_at_the_token`: `err.detail.changed[0].line` gives `expression/not-allowed`, `data.reason = coordinate_read`, ranged on the token. |
| R1-F3.10 | Sibling: `when=` on `::file`, `::block` condition, unclosed block, `::map`/`::filter` header keep context | fixed | Four tests in `compose_body_excerpt_context`. Mechanism: `DiagnosticExcerpt` optionally carries an anchored `CapturedSite` over the shared `Arc<str>` and `AuthoredSpan` retains its loaded text, so every opener located by `site_scope::authored_opener` gets context centrally. Decision: `AuthoredSpan` offsets became `u32` to keep `MarkdownError` under clippy's `result_large_err` limit (alternative: box the span in every variant); a range past 4 GiB locates nothing. |
| R1-F3.11 | Sibling: `::file-links` / `::toc-linking` option errors, `::code` target, body `load_data` call, link-title warning | fixed | Five tests in `compose_body_excerpt_context`. |
| R1-F3.12 | Sibling: a finding inside a transcluded child takes its neighbors from the child | fixed | `…::a_finding_in_a_transcluded_child_takes_its_neighbors_from_the_child`, `…::a_broken_link_in_a_transcluded_child_…`: `child.md:3` with child lines, no root lines. |
| R1-F3.13 | Sibling: tolerated child failure reported at the including line | fixed | `…::a_tolerated_child_failure_shows_the_inclusion_it_is_reported_at`. Decision: the location stays the including `::file` line; moving it to the child would change location semantics. |
| R1-F3.14 | Sibling: `body/empty` excluded block (Darkmatter and Claudine preview/live) | fixed | `…::an_empty_body_shows_the_lines_around_the_block_that_was_left_out`; Claudine `dry_run_empty_inline_prompt::a_chained_block_shows_the_lines_around_its_opener`. |
| R1-F3.15 | Sibling: unknown directive option (`::block … bogus=`, `::file … bogus=`) retains its site and shows it | fixed | `directive/invalid-option` sends `unknown_option`; the shipped template prepares and the excerpt shows. |
| R1-F3.16 | Sibling: `md validate refs` / `md graph --validate` entries | fixed | Same `LogEntry` path; blessed `reference_baselines` fixtures gained context rows only. |
| R1-F3.17 | Sibling: `md clean` renaming a record's file keeps the site | fixed | `captured_excerpts::an_excerpt_named_after_capture_names_its_site_too`; `clean_fidelity` passes. |
| R1-F3.18 | Sibling: Claudine document check and warning sites | fixed | 14 `dry_run_check` and 11 `error_renderer_corpus` human snapshots changed by added context rows only. |
| R1-F3.19 | Sibling: Claudine shell-audit excerpt (`loop_control.rs`) | fixed | See R1-F3.23 and R1-F3.24. |
| R1-F3.20 | Sibling: Claudine `FrontmatterExcerpt::retained_line` | clean | Holds only focused regions and already supplies `captured`. |
| R1-F3.21 | Sibling: `transclude/missing` for `::file-links ./nope` shows its excerpt | fixed | `transclude/missing` sends `absent_target`/`no_matches`/`name`; the template prepares for `::file-links ./nope`. |
| R1-F3.22 | JSON `message` and lifecycle `err.message` stay excerpt-free; blank edge lines trimmed | clean | `…::json_messages_stay_free_of_the_excerpt`, `…::a_lifecycle_handler_reads_a_message_without_the_excerpt`, `…::blank_lines_at_the_edges_of_the_context_are_trimmed`. |
| R1-F4.8 | Sibling: `InvalidShellRule` tells an unknown form from a refused template shape | fixed | `failure` (`unknown_form`, `template_shape`) with `parser_message`. Test `shell_rule_refusals_tell_an_unknown_form_from_a_refused_template_shape_and_a_missing_command`. |
| R1-F4.9 | Sibling: `LibraryInvalid` / `NamespaceInvalid` keep their cause | fixed | `cause` and `parser_message`; namespace also sends `failure`. Test `a_refused_library_or_namespace_keeps_the_cause_behind_it`. `not_one_object` is refused earlier and is unreachable through this path. |
| R1-F4.10 | Sibling: Claudine `Adapter` hook-translation errors | fixed | `agent/malformed` sends `failure` with `field`, `expected_type`, `event`, `provider`. Test `hook_translation_failures_send_the_field_or_event_they_are_about`. |
| R1-F4.11 | Sibling: `TargetFailure::CommittedUnreadable` keeps `git_error` | fixed | Record assertions in `config_notices` reach `git_error` through the public result. |
| R1-F4.12 | Sibling: `YamlKindInvalid`, `TriggerInvalid`, `TriggerPayloadInvalid`, `DeclaredTypeUnresolved` | clean | `Refusal::with_error` swaps these to the typed schema occurrence, so they inherit the R1-F4.2 facts. |
| R1-F4.13 | Sibling: Claudine `config_invalid` arm | clean | Reached only with an empty problem list. |
| R1-F4.14 | Sibling: callable-catalog individual rules (`CallableCatalog { message }`) | fixed | `SchemaError::CallableCatalog` carries a `CatalogFault` (28 rule tokens, callable name); the event sends `catalog`, `callable`, `callable_other`. |
| R1-F4.15 | Sibling: `target_links_refused` covers cycle, too many links, and not UTF-8 | fixed | `config/malformed-path` sends `link_failure` + `link` (`LinkFailure`), telling cycle, too many links, and not UTF-8 apart. |
| R1-F4.16 | Sibling: Claudine `LinkingError(String)`, `Sqlite(_)`, `ConfigCause::Path`, `AdapterError::Message` | fixed | See R1-F4.21 and R1-F4.22. |
| R1-F4.17 | Sibling: Claudine `persist.rs` problems and `typed_read_failure` carry no `rule` | fixed | `persist.rs` sets `ConfigRule::Refused`/`EditRefused`; `typed_read_failure` sets `ConfigRule::TypedRead` with the parser's words. |
| R1-F4.18 | Sibling: `FactsInvalid`, `LifecycleArtifactInvalid`, `ManifestUnjudged` | clean | The first two have one remedy (regenerate); the third is internal. |
| R1-F4.19 | Build repair met during the cycle: two `include_str!` paths in `user_events/classification.rs` named a feature directory that commit 99b7676d5 moved to `_completed` | fixed | Paths repointed; the lib test target compiles again. |
| R1-F2.17 | Sweep: YAML loader lead-in inside `SchemaDocument.parser_message` | fixed | The field holds only the YAML parser's words. |
| R1-F2.18 | Sweep: malformed stored hash sentence in `validator_message` | fixed | `StoredHashRule`/`StoredHashFault` send `hash_failure` + operands. Test `a_malformed_stored_hash_sends_the_rule_it_breaks`. |
| R1-F2.19 | Sweep: manifest/member YAML `parser_message` | fixed | Optional, and only the parser's words. |
| R1-F2.20 | Sweep: Darkmatter's own remote text sent as `provider_message` | fixed | `remote_failure` token (`RemoteCause`) carried through `ExpressionError::RemoteRead` and `TransclusionError::RemoteFetchFailed`. |
| R1-F2.21 | Sweep: `renderer_message` | clean | Quotes the `renderable` crate's words. |
| R1-F2.22 | Sweep: numeric admission sentence falling back into `parser_message` | fixed | A loader refusal sends `rule` (`number_inexact`, `number_not_finite`, `number_underflow`, `non_string_key`) and `number`, with no `parser_message`. Covered for frontmatter (lib and `md compose`), config and `permissions` target, and DMLS whole-YAML. |
| R1-F2.23 | Sweep: DMLS `diagnostics/frontmatter.rs` `error.message` | fixed | Only `LoadError::Parse` was the parser's words; seven other arms sent DMLS sentences as `parser_message` and now send `rule` and `alias`. LSP test for numbers; unit test on `load_error_to_diagnostic` for the limit and alias arms. |
| R1-F2.24 | Sweep: `trigger_match_field()` derived `field` by parsing a message prefix | fixed | `SchemaError::TriggerMatch.field` is typed. |
| R1-F2.25 | Corpus guard against a new own-sentence detail field | fixed | `user_event_sentences::no_shipped_detail_declares_an_unowned_sentence_field` allows only reviewed external-quotation names; fields still awaiting repair sit on its named pending lists, which must be empty when R1-F2 closes. |
| R1-F2.26 | R1-F2.5 part: SimplifiedSchema grammar → `schema/malformed`, and `TriggerMatchRule::TypeExpression` | fixed | `SchemaError::Grammar` carries a `GrammarFault` (30 rule tokens, 48 construct tokens, operands); the event sends `grammar` plus operands and no `parser_message`. `user_event_schema_producers::a_type_grammar_failure_sends_the_rule_and_its_operands` (9 cases, distinct facts and messages); `md compose` human and JSON case in `compose_typed_event_facts`. |
| R1-F2.27 | R1-F2.5 part: style validation → `style/invalid-value` | fixed | `validator_message` removed; `rule` and `allowed[]` sent. `a_style_value_refusal_sends_the_rule_and_the_template_words_its_remedy` covers 6 rules. |
| R1-F2.28 | R1-F2.14 part: supplier clause appended to `validator_message` | fixed | Both appenders call `ValidationProblem::attribute`; the event quotes `validator_words()` only and sends `via` and `setter_argument`. Decision: an end offset on the problem instead of moving the clause out of `message`, which about 40 native readers use. `supplied_value_origin::a_supplied_values_event_names_its_supplier_as_a_token`: authored, setter, data override, state, and parent give identical validator words, distinct `via`, distinct messages. |
| R1-F2.29 | R1-F2.14 part: reference-issue display notes on a classified `parameters/*` record | fixed | `document_reference::attach` drops the supplier sentence, reason phrase, and issue detail from the record's display notes. |
| R1-F2.30 | R1-F2.14 part: labelled fact rows (`failure:`, `property:`, `allowed by:`, `io error:`) | clean | Fact rows or external quotations. |
| R1-F2.31 | R1-F2.14 part: supplied-interpolation display note and `SourceRef::Supplied { supplier }` noun | fixed | `SourceRef::Supplied` holds typed `SupplyFacts`; the note is gone and the template words the supplier. `compose_typed_event_facts::a_supplied_expression_and_section_name_their_supplier_by_token`. |
| R1-F2.32 | R1-F2.14 part: CLI display notes (`commands/frontmatter.rs`, `io/mod.rs`, `output/report.rs`) | fixed | The three CLI note sites send facts or a labelled quotation; the combined report's not-checked empty-body row names the event title and code instead of the native error. |
| R1-F2.33 | R1-F2.14 part: supplier noun phrase sent as `detail.supplier` on six `transclude/*` templates and as `via` in the reference fallback | fixed | Supplier travels through the reference graph as a token with `supplier_action`, `supplier_key`, `supplier_event`, `setter_argument`. `compose_typed_event_facts::a_setter_supplied_value_is_named_by_token_not_in_the_quotation`. |
| R1-F2.34 | Sweep: remaining schema quotations (`InvalidDefault`, `TriggerPayloadCompile`, `BuildValidator`, `InvalidJsonSchema` `validator_message`; a grammar failure inside a `schema`/`type-definition` typed value; `SchemaDocument` without a source; `Convert`) | fixed | See R1-F2.42, R1-F2.43, R1-F2.54, R1-F2.55, and R1-F2.56. |
| R1-F2.35 | Regression from R1-F2.28: three Claudine `supplied_retry_origin` tests expect the supplying action's name on the terminal | fixed | `SupplySite` token and `SupplyFacts` at every supply site, so a lifecycle `set` is no longer worded as a setter; Claudine `supplied_retry_origin` and `section_value_origin` pass. |
| R1-F2.36 | R1-F2.1 part: parse, condition, and callback failures → `expression/malformed` | fixed | `syntax` + `expected` + `found`, or `failure` + `binding`/`protected`/`field`/`entry_type`. `compose_typed_event_facts` checks `{{ 1 + }}` in human and JSON output. |
| R1-F2.37 | R1-F2.1 part: function `ContractViolation` / `Other` → `expression/arguments/invalid-value` | fixed | `FunctionFault` sends `fault` plus operands, never `description`. `user_event_expression_producers::a_function_failure_sends_its_fault_and_operands_not_its_message`, `compose_typed_event_facts::a_failed_function_sends_its_fault_token_and_operands`. |
| R1-F2.38 | R1-F2.4 part: lifecycle expression/shape/arity and shell suffix | fixed | `ShapeFault` (`rule` + `subject`/`parameters`/`actual_type`/`count`/…), `SuffixRule` (`suffix_failure` + `suffix`). `compose_lifecycle_grammar_refusals`, `compose_typed_event_facts` (`initialize: 42`). |
| R1-F2.39 | R1-F2.4 part: shell directive, frontmatter shell, and shell-block parsing → `shell/malformed`; allowlist template shape; lifecycle value rules; action failures | fixed | `ShellSyntax` sends `syntax` + operands; `shape_failure`; `value_rule`; `action_failure` with quoted `os_error`. `compose_typed_event_facts::a_malformed_shell_text_sends_the_grammar_rule_it_breaks`, `::an_unwritten_document_sends_the_action_fault_to_the_documents_handler`, `user_event_orchestration_producers::an_action_failure_sends_its_fault_and_never_its_native_message`. |
| R1-F2.40 | R1-F2.10 part: Darkmatter lifecycle grammar → `lifecycle/removed` | fixed | Sends `rule` + `action`; a renamed event's replacement name stays a fact. |
| R1-F2.41 | R1-F2.13 part: Darkmatter remote refusal | fixed | Covered by R1-F2.20; the denied-read remedy no longer contradicts itself. |
| R1-F2.42 | R1-F2.34 part: `InvalidJsonSchema` pointer mixed into `validator_message` | fixed | `schema_path` plus the validator's words only. `user_event_schema_producers::an_invalid_json_schema_quotes_only_the_validators_words`. |
| R1-F2.43 | R1-F2.34 part: `BuildValidator`, `TriggerPayloadCompile`, `SchemaDocument` without a source, `Convert` | clean | Only the jsonschema crate's build error arrives (the other arm is unreachable); the last two send a reason and no sentence. |
| R1-F2.44 | R1-F2.34 part: SimplifiedSchema custom keyword errors (`format.rs`, `file_match.rs`: integer, URL scheme, `type-definition`, `schema`, `match`) reach `validator_message`; `md schema validate` contract for a grammar failure | fixed | See R1-F2.54, R1-F2.55, and R1-F2.56. |
| R1-F2.45 | Sweep: `lifecycle/failed` `prep_failed` sent the target's message as `description` | fixed | No longer sent. |
| R1-F4.20 | Sibling found while typing action failures: an unclassified lifecycle action failure (a `FileReferenceError` inside a side effect, the opener's words on a failed `--show`) now sends the action alone | fixed | Real CLI `lifecycle_failure_causes`: an escaping `ensure_file`, a reserved-key `set`, and a failing `shell` command give three different fact sets and messages, with no fallback and no native sentence. `md compose` case covers `unsupported_scheme`, `unsupported_user_home`, `reserved_key`. |
| R1-F2.46 | R1-F2.7 part: Claudine lifecycle shape producers → `lifecycle/invalid-type` | fixed | `ShapeFault`/`ShapeRule` facts projected. Test `a_refused_lifecycle_shape_sends_the_rule_it_breaks`. |
| R1-F2.47 | R1-F2.7 part: a refused lifecycle `set` shell value is collapsed to `ShapeRule::InvalidValue` and worded falsely; `lifecycle_set_shell_values` and `sequence_shell_templates` `*_set` tests red | fixed | The refused value's `ShellSyntax` travels through `RuntimeSetError::Shell` → `ActionExprError::ShellValue` and is reported as `shell/malformed` with `syntax`, `suffix_failure`, `suffix`, `other_suffix`. Both `lifecycle_set_shell_values` tests and all 319 `sequence_shell_templates` tests pass, plus a new `md compose` case. |
| R1-F2.48 | R1-F2.10 part: Claudine lifecycle grammar → `lifecycle/removed` | fixed | `RemovedSpelling` sends `rule`; `compose_removed_grammar` passes (32). |
| R1-F2.49 | R1-F2.13 part: session-taint detector fallback sentences sent as `provider_message` | fixed | Placeholder causes send `taint: error_result | error_frame`; real provider text stays quoted. Test `a_taint_without_provider_words_sends_a_token`. |
| R1-F2.50 | Claudine follow-ups: `harness/shell.rs` unparsed shell syntax, `parse_directive` without `syntax`, YAML `parser_text`, `Grammar { message }` in `schema/translate.rs`, `cli compose/mod.rs` duration `parser_message`, `ValidationProblemSite.setter` | fixed | (a) `harness/shell.rs` sends `single_command_only` + `operator`; (b) the audit fallback writes the parse error's `syntax` facts; (c) the inline directive failure sends Darkmatter's typed directive facts, YAML/JSON5 quote only the parser's words; (d) `SchemaParse.message` is native `Display` only (clean); (e) `DurationSyntaxError` carries a `DurationRule` and the unit, test tells `abc` from `5x`; (f) `ValidationProblemSite.setter` is filled. Also `compose/setters.rs` no longer sends the `Json5Error` wrapper text. |
| R1-F2.51 | Claudine `empty_prompt.rs` `finding_text` formats a line number sentence in Rust | clean | `finding_text` is native-only: `ComposedBodyEmpty` is always classified `body/empty`, whose detail comes from the typed cause, and the CLI renders the classified entry. `dry_run_empty_inline_prompt::an_excluded_inline_block_has_a_prompt_relative_line` covers dry-run JSON, the live refusal, and a human dry run. |
| R1-F2.52 | Sweep: Claudine quotations from serde_json, toml, YAML, regex, URL, JSON5, chrono, the OS, Git, the provider, and schema or document authors | clean | Each source is external or authored; listed per field in the sweep. |
| R1-F2.53 | Regression: `document_check::tasks::schema_aggregate_events::owner_and_body_keep_independent_problems_after_reconciliation` expects `via: setter`, gets `lifecycle_set` | fixed | The producer was right: the fixture puts the key in `assigned_at_run`, written by a lifecycle `set`, so `via: lifecycle_set` is correct and the old `setter` expectation was updated. |
| R1-F4.21 | R1-F4.16 part: `LinkingError` | fixed | `Refusal` with `link_*` checks and `root`. `AdapterError::Message` has no constructor (clean). |
| R1-F4.22 | R1-F4.16 part: `Sqlite(_)` and `ConfigCause::Path` send a reason only | fixed | `Sqlite` sends masked `database_error` and `operation` (`open`, `write`, `lock`, `query`); `ConfigCause::Path` sends `path`, `path_fault: empty_segment`, `position`. Tests tell `InvalidQuery` from `CannotOpen` and `a..b` from `hooks.`. |
| R1-F2.54 | R1-F2.44 part: the five custom keywords at the frontmatter, `InvalidDefault`, and style sites | fixed | `KeywordFault` as `ValidationEvidence::Keyword`; the event sends a nested `keyword` fact (`rule` or `grammar` + operands) instead of `validator_message`. Decision: nested under `keyword` because top-level `rule`/`name`/`option` already mean something else on `parameters/*` and `schema/malformed`. The jsonschema crate's custom errors carry only a string, so the fault travels in a bounded thread-local memo keyed by that message. `md compose` test covers every keyword variant except `integer_magnitude`, which the YAML reader refuses first; `keyword_faults` (simplified-schema) covers it. |
| R1-F2.55 | R1-F2.44 part: `md schema validate` prints the native grammar sentence | clean | Its `problems[]` entries carry no code or detail, only `message`: a native surface, now stated in `darkmatter/docs/cli/schema.md`, which points to the coded `md compose` event. |
| R1-F2.56 | R1-F2.44 part: other copies of a `ValidationProblem` message into `validator_message` (Darkmatter config `SchemaViolation`, `ManifestContract`, list render requirement/state, Claudine `result_facts.rs` and config load); a keyword refusal inside a union alternative; `InvalidDefault` with several refusals; `datetime_format_message` | fixed | One helper, `user_events::document_schema::ValidatorRefusal`, turns a keyword refusal into the typed `keyword` fact and anything else into `validator_words()`; all listed Darkmatter and Claudine sites use it, plus `DroppedOptional`. An unprepared config schema is `ConfigReason::SchemaUnprepared`, a token only. `datetime_format_message` is `KeywordFault::IsoFormat`. Several `InvalidDefault` refusals travel as a typed `refusals` list; union arms already produce one problem each. Guards: `user_event_sentences::no_producer_copies_a_validation_message_into_validator_message`, Claudine `validator_refusal_guard`. |
| R1-F2.57 | Sweep: `sequence/invalid-type` `template_type` sentence read badly | fixed | Reworded; `sequence_sources_cli` expectation updated. |
| R1-F2.58 | R1-F2.14 part: Claudine `report_diagnostics/failure.rs` reference-search rows | fixed | The generated notes, magic-search heading, legend, and `did you mean:` notes are gone; a direct `@` miss sends typed `payload` and `searched: [{tier, path}]`, worded by `parameters/missing-file`. `failure:`, `tried:`, and `relative to …` remain as fact rows. `compose_prompt_tiers` and `composition::resolve::tests` updated and passing. |
| R1-F2.59 | R1-F2.14 part: `warning.rs` drop note and `document_check` picker, selection, and launch notes | fixed | Typed `stage`, `choice`, `consulted`, `via: caller`, `real_run`; eight templates word the drop. The remaining `with_note` rows never reach a classified entry and hold typed content (clean). |
| R1-F2.60 | R1-F2.14 residue: `SelectionTrace::facts()` drops `LinkState::Unusable.why` and `link.note`; a nested non-keyword drop sends `drop.reason` with an instance-path prefix | fixed | `SelectionTrace::facts()` sends `why` as a typed token (`no_provider`, `unknown_provider`, `not_installed` + `binary`, `multiple_installed`, `none_installed`) and `see`; the three `agent/*` templates word them. A dropped optional sends its path as `detail.pointer` and only the validator's words as the quotation. Tests: `selection_trace` unit test, `a_drop_locates_a_problem_inside_the_value`. |
| R1-F2.61 | Regression: Claudine `dry_run_invocation_prerequisites::a_remote_read_under_an_invalid_setting_is_refused_and_relates_to_the_configuration` gets two `config/invalid-value` rows | fixed | The refusal keeps `transclude/not-readable` with `remote_failure: invalid_configuration` and carries the configuration error as its cause (`configuration_cause`), for transclusion and `ExpressionError::RemoteRead`. The test passes. |
| R1-F3.23 | R1-F3.19 part: wrapper-harness shell audit excerpt | fixed | Reached by a provider wrapper run whose memory file has a harness key and a refused `::shell`. `contextual_errors::a_refused_command_in_a_wrapper_harness_shows_its_marked_line_and_neighbors`. |
| R1-F3.24 | R1-F3.19 part: a blacklisted body `::shell` under `claudine compose`, and a loop iteration with unapproved bytes, show a location with no excerpt | fixed | Body directive entries carry their authored span and the authoring file's context; Claudine's `ShellApprovalUnavailable` carries the span. Darkmatter `compose_body_excerpt_context` (root `doc.md:6:1` and transcluded `child.md:3:1`, two neighbors each side, caret); Claudine `compose_shell_expansion_failure_renders_rich_block` assertion restored and `an_unapproved_command_in_a_loop_prompt_shows_its_marked_line_and_neighbors`. |
| R1-F2.62 | First full L1 run after the typed-fact conversion: 6 Darkmatter and 34 Claudine failures | fixed | By cause: two repository guards violated by new code (glob alias, `NO_COLOR` on a fixture) corrected; five producer losses restored as typed facts (`validator_message` on `parameters/malformed-path` without a reference, `ActionFault::OperatingSystem { os_error }`, prep `exit_code`, the `group_leg_name_missing` sentence, R1-F2.61); 29 expectations of Rust-written sentences moved to typed facts and template wording with their ordering, no-launch, and no-effect assertions kept. All 40 pass by exact name. |
| R1-F3.25 | Sibling: `ShellCommandDenied` (the user declined) and shell-block entries report a location with no excerpt | fixed | See R1-F3.26. |
| R1-F3.26 | R1-F3.25 part: declined commands (`ShellCommandDenied`) and shell-block entries, root and transcluded child; frontmatter `$(…)` | fixed | `composition::preflight::tests::a_declined_command_shows_its_marked_line_and_neighbors`, `approval_prompt::a_declined_command_shows_its_marked_line_and_neighbors`, `compose_body_excerpt_context::a_refused_shell_block_command_shows_its_marked_line_and_neighbors`, `…::a_refused_frontmatter_command_stays_within_its_own_frontmatter`. A transcluded child's refused frontmatter command was reported in the parent file and is now reported in the child. Lifecycle shell commands, supplied values, in-memory documents, and bodies with an unproven line map hold no authored site and get no excerpt. |
| R1-F5.7 | Load-sensitive Claudine tests seen once at 5.0–5.1 s in a full Linux run that overlapped three cross-check syncs (load average about 26) | unresolved | No attempt spent. `claudine-cli::l1 section_value_origin::a_task_with_section_is_cited_at_its_supplier`, Linux: 5.14 s in the final full run (16,917 tests, nothing else running), 5.04 s in a run that overlapped three cross-check syncs, under 5 s in two other full runs, 3.61 s alone. Three `dry_run_task_turn_writes` tests (`a_child_of_a_task_file_sequence_reads_its_entry_events::initialize::matching`, `a_task_file_sequence_s_events_reach_the_following_sibling::success::matching`, `…::initialize::matching`) reached 5.01–5.14 s only in the overlapped run and are 3.4–4.1 s alone. Next action: find the spawn cost in `section_value_origin` (it sits at the limit whenever the package runs). |
| R1-F2.63 | Claudine `document_check::relate_to_permissions` decides whether a refusal was caused by the invalid permissions verdict by checking that the diagnostic's message contains the configuration error's text | unresolved | Found at the end of the cycle and not repaired. Next action: key the relation on the refusal's typed `remote_failure: invalid_configuration` fact or its `cause`, and keep `dry_run_invocation_prerequisites::a_remote_read_under_an_invalid_setting_is_refused_and_relates_to_the_configuration` passing. |
| R1-F2.64 | Windows: `MarkdownError` grew to 144 bytes (paths are 8 bytes wider there) and `lifecycle_failure_causes` expected POSIX exit 127 | fixed | `FrontmatterParse.fault` is boxed; the test expects `cmd.exe`'s status 1 on Windows. `just cross-check darkmatter --os windows error_snapshots::markdown_error` (18 passed) and `just cross-check claudine-cli --os windows lifecycle_failure_causes` (1 passed). |
| R1-F5.8 | Windows and WSL slow tests in this cycle's cross-check, where both rigs ran every package at the same time | unresolved | No attempt spent. Distinct tests at or above 5 s, Windows / WSL: `darkmatter` 11 / 2 (max 8.1 / 11.0 s), `darkmatter-cli` 11 / 8 (7.3 / 11.1 s), `darkmatter-lsp` 92 / 63 (11.3 / 8.4 s), `claudine` 0 / 2 (– / 5.5 s), `claudine-cli` 828 / 1,063 (14.7 / 17.4 s), concentrated in spawn-bound `dry_run_*`, `sequence_shell_templates`, and `current_pid` modules. Every name and time is in `target/slow-tests/cross-check-2026-12-07-windows.txt` and `…-wsl.txt` (package-run times; none measured alone). The same suites on Linux record none, and the review read the earlier Windows/WSL runs as clean, so rig contention is the likely cause but is not proven. Next action: rerun `just cross-check claudine-cli` on one rig at a time and compare. |
| R1-F2.65 | Real-terminal tier after the conversion: 32 Claudine and 7 Darkmatter L2 failures | fixed | Three product defects repaired with L1 guards: an explicit reference's single probed path was dropped (`a_live_reference_failure_keeps_its_typed_document_remedy_and_resolution_evidence`); the fallback `agent/exited` event lost `provider` and `exit_code` (`an_unstructured_provider_exit_keeps_its_exit_code_for_the_failure_handler`); a document's own wrong value named its frontmatter only on the proxied route (`a_documents_own_wrong_value_names_the_frontmatter_on_the_direct_and_proxied_routes`). The rest were expectations of the old wording or one-line excerpt layout, updated with their behavioral assertions kept. `just test-l2 --no-fail-fast`: Claudine 299/299, Darkmatter 107/107. |
| R1-F3.27 | Sibling: a schema-parse entry (Claudine `level2_schema_parse_capture`) still shows its marked line with no neighbors | unresolved | Seen while repairing the L2 tier and not repaired: that producer still builds a one-line capture. Next action: retain the authored source and anchor at the schema-parse producer and assert neighbors in an L1 test. |

### Outcome

**Partial.** Elapsed: 16 h 35 m (2026-12-06T23:25:37-08:00 to
2026-12-07T16:01-08:00).

Parent findings: 6 total = 3 fixed (R1-F1, R1-F4, R1-F6) + 0 already fixed
+ 0 blocked + 3 unresolved (R1-F2, R1-F3, R1-F5) + 0 disputed.

Open rows and their next action:

| ID | Next required action |
| --- | --- |
| R1-F2.63 | Key Claudine's `relate_to_permissions` on the refusal's typed `remote_failure` fact or its `cause` instead of message text. |
| R1-F3.27 | Retain the authored source and anchor at the schema-parse producer; assert neighbors at L1. |
| R1-F5.2, R1-F5.3, R1-F5.4 | Put `just` on the macOS rig's login PATH, run `just cross-check claudine-cli --os macos` and `just cross-check claudine --os macos` once, and record names and times. R1-F5.4 has an attempt left. |
| R1-F5.7 | Find the spawn cost in `section_value_origin::a_task_with_section_is_cited_at_its_supplier`. |
| R1-F5.8 | Rerun `just cross-check claudine-cli` on Windows and WSL one rig at a time; treat what stays slow as one spawn-cost cause. |

Cross-OS check: required (path handling and process spawning changed,
compared diagnostic text changed, more than three packages affected).

Final verification:

| Command | Result |
| --- | --- |
| `just test --no-fail-fast` in `darkmatter/` (Linux) | 20,066 passed, 0 failed, none at or above 5 s |
| `just test --no-fail-fast` in `claudine/` (Linux) | 16,917 passed, 0 failed, 1 at or above 5 s (R1-F5.7) |
| `just test --no-fail-fast` in `simplified-schema/` (Linux) | 2,332 and 2,809 passed, 0 failed; run before the last schema-keyword edits, which were covered afterwards by lint and Darkmatter's suites only |
| `just lint` in `darkmatter/`, `claudine/`, `simplified-schema/` | pass |
| `just check-tier-coverage darkmatter`, `… claudine` | no stranded test |
| `just test-l2 --no-fail-fast` in `claudine/` | 299 passed, 0 failed |
| `just test-l2 --no-fail-fast` in `darkmatter/` | 107 passed, 0 failed |
| `just user-event-catalog --check` | 156 templates and 170 classifications verified |
| `just cross-check <package> --os windows`, full L1 of `simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli` | 38,098 tests run; 2 failed (R1-F2.64), both fixed and rerun on the rig by filter (18 and 1 passed); the full suites were not rerun after those two fixes or the later L2 repairs; 942 tests at or above 5 s (R1-F5.8) |
| `just cross-check <package> --os wsl`, the same six packages | 39,446 passed, 0 failed, on the tree before the Windows and L2 repairs; 1,138 tests at or above 5 s (R1-F5.8) |
| `just cross-check <package> --os macos`, the same six packages | no test ran: the rig stops with `just: command not found` after the build |
