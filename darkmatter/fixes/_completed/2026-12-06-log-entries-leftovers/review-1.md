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
created: 2026-12-10T11:39:43-08:00
spec: 2026-12-06-log-entries-leftovers/spec.md
implemented: false
description: "A **fix** review of `2026-12-06-log-entries-leftovers/spec.md`"
fix: 2026-12-06-log-entries-leftovers/review-1.md
---

# Review 1: Log entries leftovers

The fix is production ready. No findings or pending human decisions remain.
The implementation preserves the specified behavior while reducing repeated
test work and correcting the component introduction.

## Scope and evidence

Reviewed the spec, plan, implementation log, and both implementation commits:
`3eda2a2d9` and `60b4ec871`. Two parallel readers independently collected the
implementer's decisions and deferred work before the implementation comparison.
The source changes are test infrastructure and assertions; production code,
public interfaces, diagnostic formats, and runtime defaults are unchanged.

The implementation's final verification tree is
`9e5d27fe17682b326332391c74303a148a60d93e`. Comparing it with reviewed commit
`9796654c1` shows changes only to this fix's spec, plan, and implementation
log. Its source, tests, and component documentation match the reviewed tree.
This supports reusing the recorded full-suite and lint evidence.

I independently ran these Linux Level 1 checks through `just test-slice`:

| Selection | Executed | Result | Longest test |
| --- | ---: | --- | ---: |
| Darkmatter CLI occurrence, timestamp, missing-target recovery, ordinary-warning, ICMP, composed-data, and JSON schema-result checks; Darkmatter library scripted ICMP checks | 116 | Passed | 1.241 s |
| Darkmatter CLI post-initialize and supplied-section matrices; language-server schema discovery and key parity | 173 | Passed | 2.891 s |
| Claudine CLI body-mode and restored-event checks | 144 | Passed | 3.482 s |

All 433 selected tests executed and passed. Tests excluded by the focused
selection are not counted as passes. Logs are at
`/tmp/log-leftovers-review-contracts.log`,
`/tmp/log-leftovers-review-fixtures.log`, and
`/tmp/log-leftovers-review-claudine.log`.

The saved review validates against `feature-review.yaml` using the current
`target/debug/md`, with no problems or warnings. The documentation rendering
was also repeated with that binary.

Both `just check-tier-coverage darkmatter` and
`just check-tier-coverage claudine` report zero stranded tests. The changed
modules are declared by their consolidated Level 1 test targets. The CLI
fake-provider feature is enabled by the canonical test configuration.

## Acceptance review

| Spec requirement | Verification and conclusion |
| --- | --- |
| 1. Final Linux suites and bounded timing work | Reused the source-matching final runs: Darkmatter 20,258 passed, 10 skipped; Claudine 17,837 passed, 16 skipped; neither reported a test at 5 s or longer. The independent slices above also had none. The log identifies the previous attempts by shared cause. |
| 2. Native Windows suites and named historical cases | The log records complete, unfiltered passes for all five packages on the matching source tree, with successful expected-test/report checks. It names each required historical failure, the original launch-refusal test, the eight line-wrap cases, and all four split schema/policy-stop cases with passing durations. Final-tree macOS checks cover the changed modules. These are recorded platform results, not new runs performed by this review. |
| 3. Shared language-server fixture preparation | Inspected both bundle formats, cache identity, locking, publication, copying, and fixture consumers. The content-derived identity includes the bundle inputs and format-specific descriptor. Construction occurs in a temporary sibling directory and publication occurs by rename under the per-key lock. Each test receives ordinary file copies, its own repository and home, and its own server session. Real registration loading remains in the server; the two fresh-install controls retain direct construction. The 58 discovery/key-parity tests passed in this review. |
| 4. Component layout and style explanation | Compared the introduction with the terminal trait and the Renderable layout/style guide. The explanation covers the three output targets and links to target limitations. Independently rendered the index through `md compose ... --output markdown` and `md render - --output html`; both commands succeeded. Both new links appear in the HTML and their targets exist. |
| 5. Public command contracts and migration audit | Every command requirement has named Level 1 coverage, detailed below. Independently repeated the migration-table search and inspected its production consumers and the classification paths. |
| 6. Lint and documentation checks | Reused the recorded passing `just lint` runs in both areas because the source matches. Repeated the rendered documentation check. No formatting command was run. |

The native Windows full-suite record is: `darkmatter` 14,316 passed,
`darkmatter-cli` 3,350 passed, `darkmatter-lsp` 2,477 passed, `claudine`
8,122 passed, and `claudine-cli` 7,893 passed, with skips recorded separately
in the implementation log. No unresolved assertion failure or timeout is
reported. WSL2 remains under the normal repository evidence process, as the
spec allows.

### Public behavior and verification level

These requirements concern command results, streams, event identity, and
dispatch. Level 1 is appropriate: none requires terminal input encoding,
interactive keys, or a visual styling claim. The spec assigns real-terminal
coverage to the event-templates work.

| Requirement | Named coverage inspected and executed | Strongest relevant check |
| --- | --- | --- |
| Default warning envelope | `user_event_occurrences::an_undefined_variable_is_one_json_warning` | L1 CLI: exit 0, empty stderr, exactly one diagnostic, all required classification fields and array fields, composed document. |
| Deny all and deny one code retain warning severity | `deny_all_preserves_the_undefined_variable_json_warning`; `exact_interpolation_selector_keeps_warning_grade` in the same module | L1 CLI: exit 1, empty stderr, null document, same warning classification. |
| Failed-handler identity and warning-only dispatch | `a_policy_stop_retains_the_json_envelope_and_warning_grade`; `a_warning_allows_composed_but_a_policy_stop_runs_failed_and_finalize_once` in the same module | L1 CLI: one handler marker, one clock record, exact code/time and complete event equality within the invocation; no failed stage for the warning-only run. |
| Unknown inclusion option | `ordinary_warning_events::unknown_file_option_keeps_its_included_text`; `exact_deny_reaches_the_same_classified_warning_and_handler` | L1 CLI: child remains included ordinarily; exact denial stops the run and retains warning severity. |
| Ungranted ping | `ordinary_warning_events::unapproved_ping_keeps_its_null_result_and_remedy`; `markdown::compose::tests::icmp::an_empty_grant_sends_no_ping`; granted-ping control | L1 CLI plus library transport instrumentation: the specified address produces the typed warning and null result; no probe is sent; the granted control does send. |
| Missing hyperlink | `compose_missing_target_recovery::an_absent_link_target_recovers_under_its_allowance` | L1 CLI: refusal without allowance; success with the link retained under the allowance, through ordinary and lifecycle composition. |
| Conflicting model inputs | `restored_events::selection_conflict_uses_the_active_entry` | L1 CLI: exit 2, one classified stderr header, empty stdout, no provider marker. The matching nonconflicting model case successfully launches the fake provider once. |
| Human timestamps and unchanged JSON contract | `user_event_timestamps` tests; the deny-all human route in `user_event_occurrences` | L1 CLI: spelled-out warning header, local time and offset, header compared with that invocation's event time, and parsed JSON equality after removing only observation time. |
| Retired selector remains refused | `user_event_occurrences::retired_interpolation_selector_is_refused` | L1 CLI: exit 2, unknown-identifier message, no composed output. |
| Schema validation keeps its per-file result | `schema_validate::schema_validate_json_type_problem_keeps_per_file_fields`; `compose_data_output::schema_and_parse_failures_are_located_in_the_frontmatter` | L1 CLI: validation's type/path/line/column/message fields remain distinct from composition's classified diagnostic envelope. |

### Migration-table audit

The table is read in production only by its lookup function. Its four
production callers are the Darkmatter CLI policy parser's accepted-code,
conflict, and recovery checks in `darkmatter/cli/src/args/policy.rs`, and
the library's blocking-policy check in
`darkmatter/lib/src/markdown/compose/policy.rs`. No alias, glob import, or
re-export adds another production consumer.

Undefined interpolations select classifications from their typed site;
reference diagnostics retain captured occurrences or typed reference facts;
Claudine restoration retains the captured event or reconstructs it from the
snapshot's own code; human rendering reads the captured occurrence. These
paths do not obtain their classification from the migration table.

### Test preservation and input robustness

Compared the original and replacement test bodies. The construct/mutation
matrix retains both file states and both allowance choices. Supplied-section
denials retain both stop causes, both sections, both setters, both invocation
routes, and their positive controls. The extracted empty-set controls retain
their original inputs and assertions. The Claudine splits retain the live
refusal, dry registration report, invalid container selection, and corrected
child selection. Generated-case guards cover the matrix dimensions.

The configuration-input robustness matrix does not apply: this work adds no
configuration reader, parser, or deserializer. The bundle helper writes
existing fixture formats; the changed CLI tests exercise existing readers.

## Implementation decisions (informational)

All decisions below have a recommendation within the spec and are safe to
retain. None merits interrupting the author or blocking a repair.

| Decision or deliberately unperformed work | Review judgment |
| --- | --- |
| Retain the dependency's already-split `initialize_state_matrix` structure and names rather than adopt the plan's proposed names | Keep. The meaningful split already exists; renaming would add no coverage and would disrupt comparison with historical timings. The plan's request to reserve this for the author does not make a reversible naming choice require a ruling. |
| Count the two `dry_run_body_mode` splits separately from exhausted shared process-startup repairs | Keep. These changes divide independent subprocess work; they do not make another attempt at general startup optimization. This follows the spec's explicit permission to split independent cases. |
| Extract one empty-`--set` control per route and section, with a private fixture | Keep. It removes repeated identical calls without losing inputs or assertions. The corrected comment accurately says the empty list supplies no section; the old comment claimed it cleared a value that the invocation never supplied. |
| Expect `[x](gone.md)` for the recovered `[x](./gone.md)` input | Keep. This preserves the existing normalized link target. The spec requires preservation of the link, not byte-for-byte preservation of its original spelling. The plan's more specific spelling does not justify changing production composition. |
| Add one successful provider launch control | Keep. It proves that the missing launch marker in the refusal run is meaningful. One extra subprocess in this case is proportionate to that assurance. |
| Measure Windows cases in three serial batches instead of 70 cross-check invocations | Keep. Nextest runs each test in its own process; one worker prevents competition among the selected tests. The OS skill explicitly documents this method. It preserves the measurement's purpose while avoiding repeated rig setup. |
| Classify package-run Windows timings as loaded-host results | Accept with the record's stated limit: direct CPU samples were unavailable for the Darkmatter library and language-server legs. Serial remeasurement covered every 5–10 s case; the log does not present the missing samples as measured evidence. No local slow-test finding follows from this other-OS record. |
| Cache bundle assembly beside the test executable using a content-derived key, lock, temporary directory, and rename | Keep. The spec explicitly permits sharing immutable preparation across processes. Ordinary file copies preserve private writes; the two formats remain separate. Retaining old keys until build-artifact cleanup is reasonable for test infrastructure. |
| Keep server registration loading private; select two direct-construction discovery controls | Keep. This avoids bypassing the behavior the tests prove. Additional general server-startup and registration optimization is intentionally bounded by the earlier two attempts. |
| Reuse existing public-contract tests and add assertions only where needed; make no production changes | Keep. The observed contracts already hold. The additions test outputs and actual dispatch rather than inferring side effects from warning text. |
| Discard overlapping Windows/WSL2 timings as performance comparisons and collect subsequent Windows-only evidence | Keep. The OS skill documents the shared-rig interference. The final Windows evidence replaces those noncomparable timings. |
| Do not further optimize the already-split initialize matrix or the two Darkmatter process matrices | Keep. The implementation records the applicable exhausted attempts, and the final Linux runs show no remaining slow cases. |
| Use focused final-tree macOS checks and leave final-phase WSL2 runs to the normal evidence process | Keep. The spec expressly permits these choices. Earlier full macOS results are distinguished from the final focused checks. |
| Leave unrelated diagram links and other pages' dated feature references untouched | Keep. The spec scopes the documentation repair to the component introduction and preserves the historical matrix. |
| Leave handler, human-interaction, and agent-stream entries for future work; leave template/editor/restoration/real-terminal work with the event-templates fix; leave `prompts/fix.yaml` tooling separate | Keep. These are explicit scope boundaries in the spec, not newly deferred acceptance work. |

### Reported slow tests

No test in this review's Linux runs reached 5 s. The source-matching full
Linux implementation runs also report none.

The implementation log's complete native Windows timing ledger names 70
package-run cases at 5.0–7.142 s: three Darkmatter library tests, 50
language-server tests, and 17 Claudine CLI tests. Every case was remeasured
serially at 1.854–4.669 s. Under the spec's loaded-host assessment, no case
remains slow. The ledger records the unavailable load samples, earlier
noncomparable aggregate timings, and attempts already spent; this review
does not claim new Windows timing measurements or require another repair.

### Historical finding closure

There is no previous review of this fix. The separate earlier log-entries
review's remaining timing work is accounted for without editing its artifacts:

| Historical entry | Reviewed outcome |
| --- | --- |
| `R1-F10`, original Windows timing finding | Recorded complete five-package pass; original launch-refusal case passed at 2.397 s. |
| `R1-F10.44`, Darkmatter CLI | Recorded complete pass with no package-run case at 5 s; matrix inputs preserved. |
| `R1-F10.45`, language server | Shared immutable assembly implemented; real private loading preserved; remaining startup cost and spent attempts recorded. |
| `R1-F10.46`, Claudine CLI | Independent subprocess cases split; complete pass and serial timing follow-up recorded. |
| `R1-F10.47`, depth-four schema cases | Both recorded passes below 5 s: 3.596 s and 3.646 s. |
| `R1-F10.48`, child policy-stop cases | Both recorded passes below 5 s: 3.931 s and 4.227 s. |

No verified false behavioral statement was found in the implementation
record, so no correction to that record was needed. The spec was not edited.

## Findings

None.
