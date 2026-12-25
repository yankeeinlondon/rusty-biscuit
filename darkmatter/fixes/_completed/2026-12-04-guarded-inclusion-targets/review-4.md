---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-12T23:18:54-08:00
spec: 2026-12-04-guarded-inclusion-targets/spec.md
implemented: false
description: A **fix** review of `2026-12-04-guarded-inclusion-targets/spec.md`
fix: 2026-12-04-guarded-inclusion-targets/review-4.md
previous: 2026-12-04-guarded-inclusion-targets/review-3.md
---

# Review 4: Guarded inclusion targets

The fix is **production ready** under the specification's contract. Both
Review 3 findings are verified fixed, including all 37 child rows in its
repair ledger. The earlier repairs remain intact. No new finding or human
decision is needed.

## Previous Finding Verification

Read all three earlier reviews, their repair records, and the specification.
There are no human rulings or blocked findings in those reviews. Review 3
had already closed the recorded instances of Reviews 1 and 2; they are
included below to make the status of every earlier finding explicit.
The additional instances the Review 3 repair found are checked alongside
the originally reported instances, rather than inferred from its completion
flags or `result` claims.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R3-F1 — Quoted mixed targets become directive syntax during approval discovery | R3-F1.1–R3-F1.20, including the repair's additional unguarded, repeated, pending-read, advisory, and passive-analysis sites | **verified fixed** | All quoted-name discovery, composition, reference, pending-data, encoding, advisory, and CLI cases passed. Read the shared template encoder and every consumer detailed below. | Nothing. No original instance is partially repaired, and no new sibling was found. |
| R3-F2 — An absent property hides an unrelated malformed-data failure during discovery | R3-F2.1–R3-F2.17, including concrete-result resolution, pending excusals, other missing-root consumers, and docs | **verified fixed** | All absent-root and original malformed-data tests passed. The CLI returns `data/malformed` for omitted/empty prefixes and a wrapper child. Read both retry boundaries and both collector decisions. | Nothing. No original instance is partially repaired, and no new sibling was found. |
| R1-F1 — Collection selection reads pending command text during reference checks | R1-F1.1–R1-F1.18 | **verified fixed** | All pending-selection reference tests, md's pending-selection test, and Claudine's independent-reference selection preview passed. Decoded guards, selecting callbacks, and pending collection sources still defer to execution. | Nothing. |
| R1-F2 — Unquoted mixed targets bypass their guards | R1-F2.1–R1-F2.18 | **verified fixed** | Mixed-target guard tests, shared cursor/target tests, composition/reference tests, and CLI deny-all control passed. Both leading and mid-token interpolations remain one target. | Nothing; the additional quoted-template sibling is closed as R3-F1. |
| R1-F3 — Unreached targets still deliver call advisories and fail denial policies | R1-F3.1–R1-F3.11 | **verified fixed** | All `held_advisory_*` cases and both CLI active/inactive denial cases passed. Read the precheck's held-warning partition and delivery only at reached composition/reference targets. | Nothing. |
| R1-F4 — Constant-condition classification loses authored quoting and call syntax | R1-F4.1–R1-F4.10 | **verified fixed** | Six-owner shape tests, condition unit tests, CLI exact-code denial, and Claudine preview tests passed. Decoding and spanned syntax preserve the distinction between `&&` and an authored `and(...)` call. | Nothing. |
| R1-F5 — Approval discovery suppresses target failures beyond the allowed lookup miss | R1-F5.1–R1-F5.14 | **verified fixed** | Original malformed-data, malformed-child/path, legitimate absence, collection-copy, and pending-data controls passed. Typed recovery still rejects other causes. | Nothing; the later absence-classification siblings are closed as R2-F1 and R3-F2. |
| R2-F1 — Empty template segments hide available inclusion targets from approval discovery | R2-F1.1–R2-F1.24 | **verified fixed** | All empty-segment discovery/reached-copy controls and independent reference tests passed. Read complete-target resolution, exact-site excusal identity, and pending-target handling. | Nothing. |

Every Review 3 child row was checked as follows. Test names below are in
Darkmatter's declared L1 targets unless identified as a CLI test. “Read”
means the implementation and its stated invariant were inspected in
addition to the associated public-result tests.

| Child ID | Required site or behavior | Verification evidence and result |
|---|---|---|
| R3-F1.1 | Quoted template → file discovery | Fourteen `quoted_name_file_*` cases passed: both matching delimiters under all seven guard/selection forms retain the child's command and edge. |
| R3-F1.2 | Quoted template → code discovery | Fourteen `quoted_name_code_*` cases passed: target edge retained without collecting commands from code. |
| R3-F1.3 | Quoted template → URL discovery | Fourteen `quoted_name_url_*` loopback cases passed: permitted Markdown child and command retained. |
| R3-F1.4 | Strict parser and both collectors | Read `rewrite_directive_targets` and both collector branches. All template targets use `evaluate_inclusion_target` and `encode_target_token`; the strict parser receives one data token. The preceding 42 cases exercise both branches. |
| R3-F1.5 | Unquoted-template controls | Every quoted-name discovery row also passed its unquoted-template control. |
| R3-F1.6 | Whole-expression controls | Every quoted-name discovery row also passed its whole-expression control. |
| R3-F1.7 | Space/opposite-quote/apostrophe controls | `quoted_name_controls_{file,code,url}` passed for plain spaces, the opposite delimiter, and `O'Brien`. |
| R3-F1.8 | Guarded late composition | All six `a_quoted_name_composes_*` cases passed, including own, block, and filter guards; existing reached-copy controls passed. |
| R3-F1.9 | Guarded reference evaluation | `a_quoted_template_whose_value_holds_its_quote_is_one_reference` passed for explicit reference validation and composition's reference check. |
| R3-F1.10 | Recursive discovery and CLI | `compose_a_quoted_template_whose_value_holds_its_quote` passed: actual md processes exit 0 and include the intended text directly and through a wrapper. |
| R3-F1.11 | Unguarded quoted templates | The six `a_quoted_name_composes_*` cases also passed their unguarded forms for all three directives. |
| R3-F1.12 | Unrestricted map copies | Three `a_quoted_name_in_an_unrestricted_map_is_one_target_per_copy_*` cases passed with the expected child text in item order. |
| R3-F1.13 | Unguarded reference graph | The quoted-template reference case also passed its unguarded forms. |
| R3-F1.14 | Pending command-created target data | `load_data_runtime::a_quoted_target_after_a_command_reads_as_one_token` passed, including guarded/unguarded controls with and without the preceding command. |
| R3-F1.15 | Undeclared-root/member advisories and ordering | All three `a_template_target_*` / `a_denied_advisory_stops_at_a_template_target` tests passed. Read `ScanSite`, root placement, member candidates, early/pending/late evaluators, and the blocking checks. Guarded-target advisory tests still exclude inactive sites. |
| R3-F1.16 | Encoded-token round trip | `an_encoded_target_reads_back_as_one_token` passed, including both quote-and-space values. |
| R3-F1.17 | Authored collection copies | Read expansion and target selection: collection copies retain authored provenance before the target is encoded. The three unrestricted-map cases prove the resulting per-copy values. |
| R3-F1.18 | Shell template candidates | Read `reads_pending_target` and `reads_pending_callback`: they inspect parsed expression dependencies, without interpolating values into directive syntax. Pending-selection public and CLI tests passed. |
| R3-F1.19 | Passive target analysis | The declared `directive_target_analysis` tests passed. Mixed templates remain outside whole-value nullability analysis, without evaluation or resolution. |
| R3-F1.20 | Comments, guides, and repo/caller skills | Read evaluator/rewrite docs, block-transclusion, interpolation, approval guidance, and repo/caller skills. Quoted mixed targets are consistently described as one complete path; caller guidance does not contradict this behavior. |
| R3-F2.1 | Quoted whole-target selector | Twenty-one `absent_root_malformed` whole-quoted cases passed across all directives and guard/selection forms. Omitted declared/undeclared, null, empty, and fallback variants retain located `data/malformed`. |
| R3-F2.2 | Unquoted whole-target selector | The corresponding 21 whole-unquoted cases passed. |
| R3-F2.3 | Quoted template selector | The corresponding 21 template-quoted cases passed through the shared target evaluator. |
| R3-F2.4 | Unquoted template selector | The corresponding 21 template-unquoted cases passed. |
| R3-F2.5 | Shared target judge | Read `judge_guarded_target`: missing roots alone neither excuse errors nor mark concrete results absent. Only actual null/empty segment values set `no_value`; unbound collection locals retain their separate rule. |
| R3-F2.6 | Markdown collector, file and URL | Read `guarded_miss`: the malformed expression fails before collection and records no matching excusal. File/URL rows above and the wrapper CLI case retain the typed failure. |
| R3-F2.7 | Code collector | Same boundary, verified by all code rows above and inspection of the code-target branch. |
| R3-F2.8 | Typed retries in both passes | Read both retry decisions and `excusable_target_failure`; original `guarded_discovery_malformed_data_*` and per-copy malformed-data cases passed. |
| R3-F2.9 | Null/empty/fallback/separate interpolations | Every malformed-data row checks null, empty, and fallback controls. `absent_root_a_separate_interpolation_keeps_malformed_data` passed all directive/guard/quoting combinations. |
| R3-F2.10 | Genuine absence and concrete children | All 21 `absent_root_genuine_absence` cases passed: omitted prefix still discovers the existing child; missing data file remains a recoverable lookup miss. Original command-created-data and empty-segment controls passed. |
| R3-F2.11 | Reached evaluator and reference consumer | All 38 `reference_inclusion_targets` tests and reached-failure controls passed. Read late evaluation: it uses the complete target evaluator without discovery's target judge. |
| R3-F2.12 | Recovery documentation | Approval guide and repo skill distinguish missing data/no value from malformed existing data, and show the omitted-prefix example. Caller wording remains consistent. |
| R3-F2.13 | Concrete result after absent-root read | All twelve `absent_root_concrete_*` cases passed: each malformed complete target reports `transclude/malformed-path` under seven guard forms, equal to the explicit-empty control. |
| R3-F2.14 | Judge and excusal comments | Read `TargetVerdict`, `judge_guarded_target`, and `ExcusedTarget` comments against their implementation. None claims that a missing root itself explains an unrelated failure. |
| R3-F2.15 | Pending excusals | Read `is_late_read`, `pending_excused`, and `resolve_pending`: dependency on a preceding command decides deferral, rather than root absence. Pending-data and command-write controls passed. |
| R3-F2.16 | Early absent outcome and reach detection | Read `evaluate_inclusion_target` and `inclusion_reach`: whole null/empty values alone produce `Absent`; reach is based on authored guards and provenance. Whole-target and guard tests passed. |
| R3-F2.17 | Other missing-root consumers and CLI | Read missing-root uses in blocking/reporting, frontmatter, shell candidates, page/collection handling, and interpolation. No other root observation excuses a target failure. `compose_an_absent_prefix_keeps_a_guarded_malformed_data_failure` passed with exit 1 and `data/malformed` for omitted/empty prefixes and a wrapper child. |

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No recurring finding remains. The token-boundary class from R1-F2/R3-F1
and the overly broad discovery-exception class from R1-F5/R2-F1/R3-F2 were
checked across their recorded readers and downstream decisions. The
additional sites found during the last repair are included above and are
fixed; this review adds no sibling or regression.

## Verification and coverage

Seven canonical `just test-slice` runs on Linux passed **593 test executions
(590 distinct tests)**. No selected test reached five seconds. Existing
tests exercise public composition/preflight/reference results, actual CLI
processes, and language-server requests; no temporary source tests were
needed. These results are independent of the repair's reported suite runs.

| Requirement or boundary | Verification level and evidence | Result |
|---|---|---|
| Latest quoted-target and absent-root repairs | L1: `guarded_inclusion::quoted_name*` and `guarded_inclusion::absent_root*` | 163 passed |
| Spec behavior table, false/true guards, null versus empty, nested/repeated guards, guard-before-target observations, discovery exceptions, warning delivery/counts | L1: remaining `guarded_inclusion` cases | 187 passed |
| Complete-target values, authored locations, pending reads, references/selection, passive analysis, grammar and constant classification | L1: directive composition/analysis, all reference-inclusion-target tests, quoted pending-data case, shared condition/cursor/target unit tests | 171 passed |
| CLI repaired cases, warning denial, machine detail/location, lifecycle handling, DMLS completion and validation | L1: selected compose/call-warning/event CLI fixtures and all three `registered_error_codes::constant_false_guard` editor cases under both hosts | 14 passed |
| Frozen approval graph, repeated targets, commands in available children, refused approval, remote permissions/fetch failure/shared runtime | L1: `collection_discovery` and six guarded-network approval cases | 29 passed |
| Claudine composition/preview parity, constant classification/counts, pending-selection preview | L1: guarded/constant `entry_point_parity` and independent-reference selection case | 10 passed |
| CLI validation/graph wiring and normal transclusion; target sees preceding command's write | L1: all `compose_transclusion` cases, guarded `validate refs`/`graph --follow --validate` cases, command-write public composition case | 19 passed; three CLI tests overlap the 14-test run |

L1 is the appropriate level for every requirement here: target evaluation,
path resolution, approval discovery, JSON diagnostics, preview content, and
editor completion/validation do not depend on a terminal emulator's display
or keyboard encoding. There is no unverified L2/L3 interaction requirement.
Loopback tests prove remote requests and permission boundaries without an
external service or a focus-changing terminal/browser window.

The reviewed tests are compiled by their declared consolidated `l1` targets
and selected by the live L1 recipes. `just check-tier-coverage darkmatter`
and `just check-tier-coverage claudine` report zero stranded tests.

The input robustness matrix does not apply: the change reads Markdown and
expression syntax, rather than adding/changing a configuration or data-format
loader. The malformed-JSON fixtures test propagation of an existing loader's
typed failure, not a new parsing contract.

Inspected the required topic pages, README overview, error-event guidance,
repo/caller skills, and live optional-focus prompt. The implementation log
records both required live dry runs and caller-skill publication; these
remain historical implementation evidence, rather than newly executed
checks. Normal behavior tests use fixtures and do not depend on internal
prompts. The permitted-remote-child decision is preserved. No design or
scope decision needs the author to revisit it.

Corrected the implementation log's Review 3 failure description to identify
it as behavior before the repair, and added a dated note with the current
CLI and public-API evidence. This is a record correction, not a finding.
The specification was not edited. Review 3's implementation claims remain
unchanged; only its `next` link was added.

Scratch run logs are `/tmp/guarded-review4-core.log`,
`/tmp/guarded-review4-consumers.log`, `/tmp/guarded-review4-entrypoints.log`,
`/tmp/guarded-review4-approval.log`, `/tmp/guarded-review4-claudine.log`, and
`/tmp/guarded-review4-reference-wiring.log`. The first, 163-test run used
`just test-slice 'test(/^guarded_inclusion::(quoted_name|absent_root)/)'`
and returned nextest run ID `95787419-6521-4a4a-9ec0-3741b6c823f3`.

### Reported slow tests

No test measured in this review was slow. Carrying forward the earlier
reports below does not make them new findings or claim new measurements.
Missing individual names or isolated/after measurements are gaps in those
records; they are stated here rather than inferred. No attempt on these
groups was made during this review.

| Reported tests/environment | Recorded measurements and attempts |
|---|---|
| Windows, Darkmatter `absent_root_genuine_absence_file` | 5.27 s in the package run; Linux 0.63 s. Repair attempt 1 split the loop into 21 directive/guard tests. Afterward each was at most 0.65 s alone on Windows and none reached 5 s in the Windows package run. Fixed; no second attempt needed. |
| WSL, Darkmatter `user_event_catalog::*` and installed-shell tests | Latest repair: 14 catalog tests at 5.1–11.8 s; `installed_shells::posix_shells_classify_aliases_builtins_and_functions` 5.2 s; `installed_shells::injection_shaped_names_never_execute` 6.6 s, all in package runs. Individual catalog names and isolated/after figures not recorded; no attempt recorded. |
| WSL, Claudine installed-registration tests | Latest repair: `installed_registration::installed_registration_a_closed_document_schema_holds_over_the_inline_union` 8.3 s; `installed_registration_accepts_text_where_claudine_reads_text` 8.8 s, in package runs. Isolated/after figures not recorded; no attempt recorded. |
| Windows, Darkmatter CLI | Latest repair: `validate_refs::commands_keep_specific_codes_for_tolerated_failures_conditions_and_references` 5.0 s and `schema_robustness_matrix::property_definition_column` 5.6 s in package runs. Isolated/after figures not recorded; no attempt recorded. The schema case was also reported earlier at 5.6 s. |
| Windows, Darkmatter catalog and other tests | Latest repair: 14 tests at 5.0–8.9 s in the first package run, mostly `user_event_catalog::*`; none reached 5 s in the later run. Earlier reports name three catalog tests only by group at 5.3–6.7 s and counts of 1 then 32 slow tests. Individual names/isolated figures and code-change attempts not recorded. |
| Windows, Claudine constant-shape previews | `entry_point_parity::constant_false_shape_false_warns_in_the_preview` 5.2 s and `constant_false_shape_escaped_comparison_warns_in_the_preview` 7.6 s in earlier package runs. An isolated three-test group took 3.10, 3.23, and 3.28 s without a per-name mapping. No code-change attempt recorded. This review's Linux executions were below 5 s. |
| Earlier Windows/WSL, Claudine `entry_point_parity::guarded_inclusion_*` | About 6.2 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| Windows, DMLS `lifecycle_host_profile::resume_pacing::*` | Two tests at about 5.3 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| WSL, Darkmatter network test | `provider_network::incomplete_domain_is_fatal_on_all_three_surfaces` 5.7 s; isolated/after figures not recorded; no attempt recorded. |
| WSL, DMLS editor tests | Two `edit_action_editor::claudine_*` tests at 5.9–7.0 s. An earlier 119-test slice over `claudine_editor_parity`, `affected_refresh`, `claudine_task_guards`, and `claudine_schema_discovery` had 16 slow tests, up to 16 s. Individual names and isolated/after figures not recorded; no attempt recorded. |
| Earlier WSL, Claudine library | Four unnamed slow tests; durations and isolated/after figures not recorded; no attempt recorded. |
| Earlier WSL reference/group checks | `validate_refs::compose_and_reference_commands_report_inclusion_failures_alike` 5.6 s; several `dry_run_group_scope::*` tests 5–12 s. Remaining names and isolated/after figures not recorded; no attempt recorded. |
| Earlier Claudine CLI package runs, Windows/WSL/macOS | Reports list 778 Windows and 1,109 WSL slow tests, plus one unnamed macOS test; earlier review counts include Windows 506 then 157 and WSL 1,254. Per-test inventories, durations, isolated/after figures, and attempts were not supplied. These counts describe different historical runs and are not combined into a current inventory. |
