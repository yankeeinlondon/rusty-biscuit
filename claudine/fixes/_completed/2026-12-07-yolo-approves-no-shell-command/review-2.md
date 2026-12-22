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
created: "2026-12-10T07:14:22-08:00"
spec: 2026-12-07-yolo-approves-no-shell-command/spec.md
implemented: false
description: "A **fix** review of `2026-12-07-yolo-approves-no-shell-command/spec.md`"
fix: 2026-12-07-yolo-approves-no-shell-command/review-2.md
previous: 2026-12-07-yolo-approves-no-shell-command/review-1.md
---

# Review 2: YOLO approves no shell command

The fix is production ready. The previous finding, R1-F1, is verified fixed
across every instance in its repair ledger. There are no new findings or
remaining defects to carry forward, and no decision needs an author ruling.

YOLO requests the provider's permission bypass while Claudine independently
approves document shell commands. The corrected guidance also explains that
an early refusal can omit the optional bypass-request fact even when the
invocation requested YOLO. The repair preserves the runtime behavior the
spec requires.

## Previous Finding Verification

Read [review-1.md](./review-1.md), including its finding, repair ledger, and
claimed result, before checking the implementation. It is the only earlier
review in this directory and contains no human rulings. The required
instances below are its nine child ledger rows; the parent is closed only
after checking all nine.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Caller guidance promises an optional diagnostic field on every YOLO refusal | R1-F1.1–R1-F1.9 | verified fixed | All nine rows below checked against the current source or published text. Fresh CLI controls confirm marked direct refusals and unmarked known-graph refusals. | Nothing. |
| R1-F1.1 — Caller composition guidance | Paragraph explaining the optional fact and its lifecycle selector | verified fixed | [Caller skill source](claudine/docs/use-skills/use-claudine/composition.md) limits the fact and sentence to a launch preflight, explicitly names the unmarked whole-graph audit, and says absence does not mean YOLO was off. The code-and-reason example remains independent of the field. | Nothing. |
| R1-F1.2 — Missing-approval handler guidance | Closing selector advice | verified fixed | [Preflight guide](claudine/docs/topics/pre-flight-checks.md), “Handling a missing approval,” now says the selector matches only refusals whose check knew the request, warns that it misses early refusals, and links to the explanation. | Nothing. |
| R1-F1.3 — Diagnostic field description | Optional detail schema shown to editor users | verified fixed | [Shell refusal template](darkmatter/user-events/shell/not-approved/event.md) describes the refusing check's knowledge and omission before launch settings are known. It remains an optional boolean. The event catalog and editor contract checks passed. | Nothing. |
| R1-F1.4 — Main refusal guidance | Conditional fact, extra sentence, and early-refusal explanation | verified fixed | The preflight guide's “Command needs approval and nothing can ask” section distinguishes direct launch checks from whole-graph and root-source checks and preserves other refusal reasons. Fresh `a_known_graph_refusal_keeps_the_ordinary_guidance` and direct-request controls agree. | Nothing; this instance was already clean. |
| R1-F1.5 — YOLO reproduction guidance | All three invocation forms and saved-rule control | verified fixed | The guide promises the refusal code and command outcome without promising the optional fact. All six isolated reproduction tests passed. | Nothing; this instance was already clean. |
| R1-F1.6 — Repository skill guidance | Marker boundary and unmarked cases | verified fixed | [Claudine skill](.claude/skills/claudine/SKILL.md) limits marking to a known launch request with an open approval window and names the unmarked graph, root-source, closed-window, and pre-run-probe paths. Source inspection confirms the marker's guard. | Nothing; this instance was already clean. |
| R1-F1.7 — README overview | YOLO permission explanation | verified fixed | [Claudine README](claudine/README.md) says provider bypass leaves Claudine shell approval separate and links the preflight guide; it makes no diagnostic-field guarantee. | Nothing; this instance was already clean. |
| R1-F1.8 — Conditional message and producer contract | Template guard and producer ownership | verified fixed | The template requires both `approval_required` and a true bypass fact. [Producer contract](darkmatter/lib/src/user_events/producer_contracts.rs) assigns that fact to Claudine's conditional marker. Fresh template tests verify absent, false, and true facts, preserved rule suggestions, and exclusion guidance. | Nothing; this instance was already clean. |
| R1-F1.9 — Published caller skill | Installed composition text and literal lifecycle example | verified fixed | Read `/home/build/.claude/skills/use-claudine/composition.md`: its corrected paragraph matches the source, including the early-refusal caveat. The fenced `{{ err.detail.command }}` example remains literal. Publication's claimed result is present on disk. | Nothing. |

This was a complete wording repair, not a partial repair or a newly found
sibling. Runtime diagnostic enrichment was not expanded to meet the old,
overbroad explanation.

## Unblocked Findings

None.

## Blocked Findings

None.

## Verification against the spec

All requirements here concern policy decisions, command execution order,
provider launch settings, or editor responses. Level 1 is appropriate. The
spec explicitly asks for provider stand-ins and scripted approval answers;
it adds no keyboard-input or terminal-rendering requirement needing Level 2
or Level 3 evidence.

| Acceptance criterion | Evidence checked and verification level |
| --- | --- |
| 1. Isolated reproduction fails without approval and succeeds with an exact rule | Level 1 CLI tests: all six reproduction cases passed, covering invocation without a flag, with `--yolo`, and with `CLAUDINE_YOLO=true`. Unapproved runs exit 1 before command output; approved runs exit 0 with Git's output. |
| 2. Compose, inline compose, and referenced prompt launches keep provider bypass separate | Level 1 CLI process fixtures passed for flag, environment, authored value, and no-request controls. Command and provider witnesses show nothing dispatches when refused. Approved runs execute commands; direct and sequence launches record the requested provider mode. Inline mode already enables Goose's editing permissions in the no-request control, so its mode alone is not treated as distinguishing YOLO evidence. |
| 3. Root-source substitution, known nested tasks, and deferred targets keep approval timing | Level 1 `sequence_frozen_graph` and `lifecycle_wrapper_identity` cases passed. Known-graph refusal prevents earlier tasks, source refusal prevents task execution, and deferred targets under `--yolo` retain `shell/failed` with `approval_closed` before their initializer or command. A newly discovered source command remains refused despite a matching saved rule. |
| 4. Normal prompt choices, answers, blacklist, and exclusions | Level 1 scripted `shell_options::tests` passed. YOLO is absent from the production approval-options builder's inputs. Both diagnostic-marker states retain the same offered choices and answers, including denial and saving a shape; blacklist and exclusion controls still refuse. |
| 5. Existing codes/reasons, typed optional fact, remedies, and editor support | Level 1 CLI lifecycle readers, library occurrence checks, Darkmatter template tests, and DMLS completion/validation/hover checks passed. Ordinary and marked missing approvals retain their code and reason; nonmatching refusals remain unmarked; rule suggestions and exclusion remedies survive. |
| 6. Inheritance, overrides, isolation, nested calls, recovery, and dry runs | Level 1 `dry_run_launch_identity`, proxy/prep, retry/resume, and `yolo_transclusion` cases passed. They cover inherited true, child-authored false or true, call overrides, null behavior, sender isolation, invocation precedence, nested propagation, updated retry settings, and passive predictions without command or provider side effects. |
| 7. Approval-path audit, migration record, documentation, schemas, and gates | Inspected approval callers: deferred graph admission always supplies recorded approvals, and deferred source expansion and task validation install closed sets. The automatic handler and override installer are absent. Reviewed the internal-prompt migration inventory, supervised-child changes, schema inheritance declaration, generated contract integration, and current docs/skills. Fresh event-catalog verification passed. The repair records full Claudine and Darkmatter L1 and lint runs; this review reran the affected behavior and editor checks. |

The source-policy controls also passed: identical command text written in
a repository without approval is refused, both committed and working-copy
approval permits it, and a working-copy-only rule grants nothing. These
checks exercise the library's graph-approval result.

### Input robustness

The repair changes prose and the description of an existing optional field;
it adds no parser or loader. The underlying implementation changes `yolo`
inheritance and reads effective selection hints through existing loaders.
The default for an invalid hint type is a typed error. Exceptions are
intentional: absent and authored-null values allow inheritance, false and
true remain defined values, and an explicit null call input clears the
immediate value before fallbacks.

Reviewed the shared boolean validator and its callers. Fresh tests cover
true, false, null, invocation precedence, and rejection of string, number,
array, and object values through Claudine's public selection-hints result.
The CLI inheritance controls cover absence and null in called documents;
the DMLS cases check located wrong-type diagnostics with a valid control.
The preliminary hint reader's `.ok()` conversions mean “not determined by
this passive read”; full preparation remains responsible for errors. The
smell search found no newly added serde default or element filtering that
silently grants approval. No new document loader requires a duplicate
document-shape matrix.

### Review execution

Fresh Linux verification used the canonical `just test-slice` recipes:

| Scope | Result | Nextest run ID |
| --- | --- | --- |
| Claudine approval, frozen graph, dry/live prediction, and scripted prompt checks | 191 passed | `51fea135-a5c9-4ba7-b550-422dc5db4849` |
| Claudine proxy/prep, retry/resume, transclusion, source-policy, and diagnostic preservation checks | 24 passed | `804cf244-44aa-4dff-8fe5-e39d3d7ed031` |
| Claudine boolean hint and invocation-precedence checks | 2 passed | `a4202662-bb1a-40b3-9207-42ca3b8abe6d` |
| DMLS optional-fact completion/validation and YOLO hover/type checks | 4 passed | `9d220c1f-de85-451e-acbe-cf9f60b5c872` |
| Darkmatter marked/unmarked refusal templates and unchanged other reasons | 2 passed | `2230896c-9d7e-4b11-8c72-93087646349c` |

**223 tests passed; none reached five seconds.**
`just user-event-catalog --check` verified 158 embedded templates and 172
active classifications. The consolidated Claudine L1 target declares
`yolo_shell_approval`; its test-fixture feature is enabled by the canonical
recipe and CI. The editor modules are declared by their L1 target too.
`just check-tier-coverage claudine` found zero stranded tests.
`git diff --check` was clean after writing the review records.

The previous repair records full Linux runs of 17,835 passing Claudine tests
and 20,215 passing Darkmatter tests, no tests at or above five seconds, and
clean lint in both areas. Those broad results are reused rather than
represented as fresh full-suite runs. This review changes only review
records. Cross-OS evidence is left to the repository's CI process, as the
review instructions require.

### Reported slow tests

No slow test was measured in this review. The following preserves the
previous review and implementation record's reported measurements; missing
figures remain explicitly missing and are not new findings.

| Test or recorded group | OS, before/after measurements, and recorded attempts |
| --- | --- |
| `yolo_shell_approval::sequence_{without_a_request,with_the_flag,with_the_environment,with_authored_yolo}` | Windows package 6.6–7.8 s before attempt 1 split refused/approved runs; afterward Windows alone 2.1–3.1 s, WSL2 package 1.3–1.9 s, macOS package 2.0–2.8 s. Linux before 3.0–3.1 s, after 1.2–1.6 s. No post-split Windows package figure recorded. |
| `dry_run_launch_identity` paired dry/live rows | Attempt 1 split each pair. Windows `chained_task_matches` package 9.9 s before, 2.3 + 3.5 s alone afterward; `probe_authored_yolo_matches` Windows package 4.8 s / WSL2 6.6 s before, Windows 2.2 + 3.5 s alone afterward. `direct_authored_yolo_matches` Windows 5.3 s / WSL2 2.1 s before. Slowest Windows module test afterward 4.56 s alone; post-split Windows package maximum not recorded. |
| `composition::prepare::service::tests::a_composed_prompt_resolves_current_through_the_invocation` | Windows package 9.6 s, alone 1.0 s; unchanged, no repair attempt. |
| `doctor::registration::tests::an_invalid_member_with_an_updated_digest_is_an_error::case_1_schema_library` | Windows package 5.4 s, alone 4.3 s; unchanged, no repair attempt. |
| `claudine_schemas_embedded::a_blank_types_table_on_an_embedded_yaml_kind_keeps_the_profile` | Windows package 5.1 s, alone 3.8 s; unchanged, no repair attempt. |
| `claudine_schemas_embedded::accepted_metadata_verdicts_agree_with_the_shipped_bundle_on_disk` | Windows package 6.7 s, alone 3.8 s; unchanged, no repair attempt. |
| `claudine_schemas_matrix::a_non_string_top_level_trigger_key_is_an_error` | Windows package 5.6 s, alone 3.8 s; unchanged, no repair attempt. |
| `claudine_schema_discovery::a_non_boolean_yolo_is_reported_at_yolo` | Windows package 6.3 s; WSL2 11.7 s with a full disk; macOS 2.3 s. No Windows isolated time or subsequent timing repair recorded. One LSP session already serves all three documents. Fresh Linux focused run: 2.123 s. |
| `markdown::compose::tests::file_interpolate::toc_fragments::a_repeated_holder_checks_each_copy_against_its_own_target` and `schemas_named_type_memo::named_type_memo_reuses_every_path_past_256_files_and_reparses_only_an_edit` | Windows 5.2 s each; unchanged. No isolated times or attempts recorded. |
| Other reported groups | Claudine library: 11 WSL2 schema/doctor cases at 5.1–7.6 s. Claudine CLI: 531 Windows / 228 WSL2 slow results. DMLS: 110 Windows / 160 WSL2 slow results. Earlier records provide aggregate counts rather than every test name, timing, or attempt. Windows and WSL2 package runs shared one physical host and overlapped. |

## Recurrence

None. R1-F1's documentation class is closed across the full ledger; no
unchanged instance, repair regression, or missed sibling remains.

## Implementation record

The dated correction already in [implementation-log.md](./implementation-log.md)
accurately distinguishes marked launch refusals from unmarked early checks.
Fresh tests confirm it. No additional false behavioral statement was
established that requires an in-place record correction.

The previous review's `next` now names this review. Its `implemented` and
`implemented-by` claims are unchanged; the verification table above records
this review's independent assessment. The spec was not edited.
