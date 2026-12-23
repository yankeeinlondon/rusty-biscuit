---
$schema: feature-review.yaml
ready: true
findings: []
human-review: true
human-review-items:
    - "Consider separate work to make preview checks and actual execution agree on wildcard schemas, invalid shell-task timeouts, and invalid nested values containing expressions. The Reported for follow-up section gives the inputs; review 4 explicitly excludes these existing differences from this fix's readiness decision."
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-08T09:14:50-08:00"
spec: 2026-12-05-event-templates-own-their-messages/spec.md
implemented: false
description: "A **fix** review of `2026-12-05-event-templates-own-their-messages/spec.md`"
fix: 2026-12-05-event-templates-own-their-messages/review-5.md
previous: 2026-12-05-event-templates-own-their-messages/review-4.md
---

# Review 5: Event templates own their messages

The fix is **production ready under the author's closing-review ruling**. There are no new findings, incomplete repairs, or verified regressions. The two prior source/fact findings are fully repaired within their enumerated instances; the slow-test finding is closed by the author.

This review follows [review 4](./review-4.md), **Human rulings, items 1–3**. Those decisions close the slow-test finding, make the diagnostic guard and its named exceptions the source-capture boundary, and limit this review to the repair ledgers, required ruling changes, passing test/lint gates, and realistic regressions. Accepted exceptions are not reopened. No additional search for siblings of the earlier migration findings was performed. The known preview/execution differences requested for separate follow-up are listed below and do not block this closing review.

A preview is a command's `--dry-run` check. A captured site is the source text retained when a problem is detected, so its message can show the correct authored lines later. DMLS is the editor language server.

## Previous Finding Verification

Every finding from review 4 is included below, together with its repair's guard and test-assertion work. Earlier findings are listed individually to make their carried status explicit. Their original verification remains closed; the current full suites supply regression evidence rather than reopening their scope.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Human md lifecycle refusals bypass the event templates | R1-F1.1–R1-F1.8 | **verified fixed** | Current Darkmatter lifecycle grammar/CLI tests and Claudine refusal tests pass; the six resume and two initialize-shell L2 cases pass with the two child codes and no-launch/cleanup assertions retained. | None. |
| R1-F2 — Generated explanations still travel as quoted detail and display notes | R1-F2.1–R1-F2.78 | **verified fixed** | Previously closed instances remain closed. Current sentence guards, producer-contract checks, typed configuration/schema tests, gallery, and catalog verification pass. | None of the required instances. R4-F2 was a separate sibling, now verified below. |
| R1-F3 — Authored body producers do not retain available excerpt context | R1-F3.1–R1-F3.35 | **verified fixed** | Current body-excerpt, captured-site, presentation, retained editor-snapshot, and Claudine authored-site tests pass; removed-key and mismatch terminal cases pass. | None of the required instances. R4-F1 was a separate sibling, now verified below. |
| R1-F4 — Refusal projections discard facts needed to explain the repair | R1-F4.1–R1-F4.22 | **verified fixed** | Current typed producer, configuration, schema, action-cause, and report tests pass; the catalog still admits the active producers. | None of the required instances. R4-F2's distinct discarded-value projection is verified below. |
| R1-F5 — Remaining slow tests lack the required bounded remediation record | R1-F5.1–R1-F5.12, including .9's md/dmls/seq/d4/prompt/d4g rows; R1-F5.13a–c | **verified fixed** | **Closed by review-4.md, Human rulings, item 1.** No renewed timing investigation or cross-OS timing run was performed. Both current Linux full suites record no L1 test at or above five seconds. Existing other-OS observations are retained below. | None under the author's ruling; this is not a claim that every recorded test is fast. |
| R1-F6 — Ten shipped templates still read source line numbers | R1-F6.1–R1-F6.17 | **verified fixed** | Current catalog coordinate-admission/mutation tests and quantity controls pass. | None. |
| R2-F1 — Claudine frontmatter refusal siblings discard available authored sites | R2-F1.1–R2-F1.19 | **verified fixed** | Current reporting, authored-site, supplied-value, missing-declaration, and inline-compose tests pass; mismatch terminal rendering passes. | None of the original instances. The later R4-F1 instances are separately verified below. |
| R3-F1 — Automatic-color terminal test depends on an inherited color capability | R3-F1.1–R3-F1.13 | **verified fixed** | Inspected the retained explicit child color capability, separate tmux-variable cleanup, forced/plain controls, and corrected unnumbered excerpt assertions. Both current L1 suites pass. Review 4's executed tmux and private WezTerm evidence remains the backend-specific verification; this review does not claim a fresh WezTerm run. | None. |
| R4-F1 — Schema-key and discarded-container producers still lose authored source captures | **Every row R4-F1.1–R4-F1.31**, including controls and accepted file-only exceptions | **verified fixed** | Inspected capture construction, supplier checks, offending-key pointers, carried parser sites, and their reporting consumers. Current CLI/API/editor tests listed below pass, including no-provider-launch and no-invented-source controls. The five source guards pass. | None within the ledger and the author-accepted guard boundary. |
| R4-F2 — Discarded nested values are described as undeclared or removed parent properties | **Every row R4-F2.1–R4-F2.17** | **verified fixed** | All five drop constructors use the typed shared constructor; current constructor, projection, completion, shipped-CLI, gallery, crosswalk, and editor tests pass. The container stays in `property`; the failed member's `pointer`, suggestions/replacement, and file-reference facts reach the templates. | None. |
| R4-H2 — Account for located diagnostics with a guard and named exceptions | R4-H2.1–R4-H2.6; R4-H2.7a–f; R4-H2.8–R4-H2.12 | **verified fixed** | Shared engine and all five tables inspected; all 21 guard tests pass in the full suites. Counts cover 84 constructions and the eight named file-only entries. Required exceptions, spec amendment, docs, repo skills, declared targets, and cross-package source-input wiring are present. | None. |
| R4-OS1 — Parallel-editor assertion depends on where a message wraps | R4-OS1 | **verified fixed** | The assertion removes the border and whitespace before matching the refusal, and retains nonzero-exit, no-editor-launch, no-created-directory, and no-child-output assertions. The current full Linux run executes and passes the test; review 4 records the full passing WSL rerun. | None. |

### Verification of review 4's capture instances

The main source checks were Darkmatter's [key_advice_diagnostic](darkmatter/lib/src/markdown/compose/report_diagnostics.rs:800), which attaches the loaded key's source, and Claudine's [authored_value_sites](claudine/lib/src/composition/report_diagnostics/warning.rs:125), which captures complete values, [offending_pointer](claudine/lib/src/composition/error/render/mod.rs:243), which identifies refused keys, and [retain_schema_keys](claudine/cli/src/commands/document_check/positions.rs:293), which carries their source into passive reports.

These groups account for all 31 child rows. Each was checked against its implementation and its current tests, rather than accepted from a completion flag.

| Child rows | Checked behavior and evidence |
| --- | --- |
| R4-F1.1–.4 | `key_advice_diagnostic` retains the loaded property's capture before classification. Normal/denied `schema_key_hints`, child-transclusion context, and Claudine root advice tests exercise the shipped binaries. The live advice control intentionally omits the wildcard schema line discussed under follow-up. |
| R4-F1.5–.6 | `retain_schema_keys` supplies the capture to the passive key rows. Inline and referenced `wth`/`whem` tests assert each source file's own neighbors. |
| R4-F1.7 | The capture and both failure projections use `offending_pointer`. Root unknown, removed, and combined-key cases each assert their own authored line and no provider launch. |
| R4-F1.8–.10 | `authored_value_sites` captures the complete property and shares one retained source. The API test checks scalar, mapping, list, and multiline values in Markdown and YAML. CLI tests cover live/dry dropped mappings, direct composition and sequence roots. Inspected the remaining shared emitter callers; the initialized reread remains deliberately source-free. |
| R4-F1.11–.15 | Unknown/removed-key, required-type, editor-hover, setter-origin, and machine-message controls pass. The DMLS test uses an ordinary open/diagnostics/hover session. Supplied values remain unmarked and serialized messages contain no excerpt. |
| R4-F1.16–.17 | Nested unknown/removed members are located at the child. YAML, JSON, JSON5, and JSONL selected-row tests check the row file's own source. |
| R4-F1.18–.20 | Call advisories and untyped collection warnings retain the proven loaded span; shell-block parse failures carry the authored span. The existing call-warning and root/child body-excerpt CLI cases pass. The unconstructed unterminated variant remains a control, as the ledger records. |
| R4-F1.21–.25 | Document and file style layers retain their own source; setters do not. Passive carried positions and live parser failures use held/carried text, including referenced files. Whole-property tests verify multiline marking. Existing snapshots and no-source JSON checks pass. |
| R4-F1.26 | Lifecycle call warnings/rejections retain the source at their proven positions; both call-warning CLI tests pass. |
| R4-F1.27 | Frontmatter command refusals retain their property through direct, graph-audited, root-body, and sequence-source routes; setter controls stay unmarked. The interactive-decline path is covered at the locator, as recorded, without creating a new interactive verification requirement. The nested source command is a named exception. |
| R4-F1.28–.29 | Retired-read and early sequence-refusal tests pass on the listed live/dry routes. Their locators retain authored sites without changing refusal behavior. The loop, lifecycle-blacklist, and verb-error file-only cases remain accepted exceptions. |
| R4-F1.30 | Timeout refusal tests cover direct, proxy, prompt-task, shell-task, handler, and supplied/expression controls. The direct route's existing error-path reread remains explicitly documented; its design is not reopened. |
| R4-F1.31 | Origin-row refusal templates still place no excerpt. Their live/dry producers are named exceptions; no new capture is required. |

### Verification of review 4's fact instances

Claudine's [dropped_optional](claudine/lib/src/composition/schema/translate.rs:455) captures the child's typed failure at all five construction sites; its [dropped_optional_diagnostic](claudine/lib/src/composition/report_diagnostics/warning.rs:24) projects those facts for the shared templates.

| Child rows | Checked behavior and evidence |
| --- | --- |
| R4-F2.1–.5 | All five drop sites call `dropped_optional`. API tests prove authored/override/composed facts, final-stage projection, nested/escaped pointers, missing children, and unchanged scalar/type cases. |
| R4-F2.6–.8 | The shared diagnostic projection and unknown/removed templates distinguish the member that failed from the container discarded. API tests validate six selected codes against producer contracts; real CLI tests check authored, composed, and caller-supplied values, the schema's advice, launch count, and no false parent accusation. |
| R4-F2.9–.10 | Darkmatter nested-key controls, unchanged typed/constraint/reference drops, and the valid no-drop control pass. |
| R4-F2.11–.12 | API preparation reaches the missing-required-child and malformed-reference cases. The existing projection test covers the missing-file and unreadable-file arms with typed drops; this review does not misrepresent those two as document-level executions. |
| R4-F2.13, .17 | Completion tests name the offending child, retain suggestions/replacement, emit one row per undeclared key, and keep a valid object clean. The event projection checks the resulting `output/invalid-value` facts. |
| R4-F2.14–.16 | Both crosswalk entries include `parameters/removed`. The seven changed template contracts, producer declarations, gallery, generated lifecycle fields, documentation, and repo/caller skill sources agree. The catalog, artifact-freshness, gallery, and DMLS detail-field tests pass. |

### Guard and ruling verification

The guard is a source scan in [the shared test helper](darkmatter/cli/tests/common/located_diagnostic_guard.rs), which review 4, Human rulings, item 2 explicitly permits. Its shared engine finds the listed constructor forms and source-line assignments, counts constructions by file and enclosing function, and checks the corresponding capture/exception entries. Its self-tests exercise unaccounted and additional constructions, stale/duplicate/empty entries, absent capture evidence, missing capturers, and changed file-only anchors.

The five tables cover Darkmatter library/CLI/DMLS and Claudine library/CLI with counts **42, 5, 7, 15, 15**. The explicitly required exceptions are present: initialized reread, nested sequence source command, retired loop reads, blacklisted lifecycle shell, unknown lifecycle verb, and origin-row refusals. They retain the accepted behavior. The spec has the required dated amendment; `darkmatter/docs/errors/user-events.md` explains the boundary without naming the fix; the contributor skills describe how to maintain it.

All five guard modules are declared in their consolidated L1 targets. Cross-package users declare both shared files in `source-inputs` and spell their reads inside the guard tests. Tier coverage passes. The scan's documented limits are accepted implementation choices: it checks source constructions rather than execution routes, and does not follow renamed imports, macro expansion, or aliases. No stronger compiler-enforced contract is imposed by this review.

## Unblocked Findings

None.

## Blocked Findings

None. No decision is needed before repair.

## Recurrence

No new finding repeats an earlier class. R4-F1 and R4-F2 are repaired siblings identified in review 4, not partial repairs or newly discovered siblings in this review.

## Spec Coverage and Verification

The closing review checked the specification through the author's later rulings. Verification uses the level appropriate to each requirement:

| Requirement | Verification level and result |
| --- | --- |
| Template-owned wording, closed detail contracts, passive directive/expression admission, typed facts and inherited contracts | L1: shipped corpus, producer-contract, sentence, syntax/refusal, and deterministic gallery tests pass; catalog check verifies 156 templates and 170 active classifications. |
| Captured source, whole-property marking, provenance, retained snapshots, passive presentation, and excerpt-free machine/lifecycle messages | L1: capture/presentation/API tests, shipped CLI cases, DMLS protocol diagnostics/hover, effect-instrumentation tests, and the five guards pass. Accepted guard exceptions apply. |
| Resume and initialize-shell classification, safe facts, exact/family handling, refusal before launch, cleanup ordering | L1 producer/CLI tests pass. The six resume and two initialize-shell L2 terminal cases also pass. |
| Styled terminal excerpts for removed keys and inline-compose mismatches | L2: the two tmux cases named in the spec pass through a real terminal with their rendering assertions. |
| Docs, skills, generated consumers and test placement | Source/contract inspection, current freshness tests, catalog check, lint, and tier-coverage checks pass. |

No keyboard-encoder behavior is added or changed; L3 is not required for this fix. The repair adds no configuration loader or deserializer. Its Rust source scan is a text grammar, and its changed event fields are output projections, so the configuration input-robustness matrix does not apply to this closing repair.

Fresh verification on Linux:

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` | 20,171 passed, 10 skipped; no L1 test at or above 5 s |
| `just test --no-fail-fast` in `claudine/` | 17,111 passed, 16 skipped; no L1 test at or above 5 s |
| `just lint` in both areas | Both passed |
| `just user-event-catalog --check` in `darkmatter/` | 156 templates, 170 active classifications verified |
| `just check-tier-coverage darkmatter claudine` | Passed; no stranded tests |
| `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2` with the ten spec-named Claudine case filters | 10 passed in background tmux sessions; missing support is a hard failure; the filtered generator target selects zero tests |

The first Claudine L1 attempt stopped after six completion-fixture failures: I ran lint concurrently, and its transport recipe rebuilt the shared CLI without the test-fixture feature. This was a verification setup error. After both commands finished, the canonical six-test slice passed with no code change; the full suite was then rerun alone with `--no-fail-fast`. The table reports that complete run, not the invalidated attempt.

The six-test diagnostic slice is retained in `/tmp/event-review5-completion-slice.log`; the invalidated attempt remains in `/tmp/event-review5-claudine-test.log`.

Full command output is retained in `/tmp/event-review5-darkmatter-test.log`, `/tmp/event-review5-claudine-test-final.log`, the matching `-lint.log` files, `/tmp/event-review5-catalog.log`, `/tmp/event-review5-tier.log`, and `/tmp/event-review5-claudine-l2-required.log`. Cross-OS runs recorded by the repair were read as historical evidence and not rerun or represented as fresh executions.

### Reported slow tests

Review-4.md, Human rulings, item 1 closes R1-F5 for this fix. No timing repair was attempted. Both fresh Linux full suites record no L1 test at or above five seconds.

The most recent repair record reports no slow tests on macOS; a separate WSL Claudine CLI run reports `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` at **5.071 s**, previously **5.080 s**. In its first concurrent Windows/WSL pass, Windows recorded **6 / 6 / 114 / 0 / 673** slow tests across Darkmatter library/CLI/DMLS and Claudine library/CLI, maximum **9.872 s**; WSL recorded **5 / 1 / 59 / 0 / 1,143**, maximum **16.330 s**. Those loaded-run identities and times are retained in `target/slow-tests/repair5/windows-slow.txt` and `wsl-slow.txt`. The earlier ledger's individual before/after/isolated figures and spent attempt budgets remain historical reports. No missing figure or still-slow identity reopens this finding.

## Reported for follow-up

Review-4.md, Human rulings, item 3 explicitly excludes these existing differences from this fix's findings and asks that encountered cases be reported for separate follow-up:

- A schema containing `"<string>": unknown` and near-miss advice can pass the passive route but stop the live route with `schema/malformed` (“The baseline schema is not a simple object schema”). The repair records this at R4-F1.4; the live capture regression test intentionally omits that schema line.
- A sequence shell task with `timeout: nope` is refused by the live route while the passive route can report no finding. The repair records this at R4-F1.30; its current live timeout test passes.
- An optional nested unknown/removed key beside a template expression can be reported as a drop by the dry run while the live run refuses before provider launch. The current `a_composed_unknown_nested_key` and `a_composed_removed_nested_key` CLI tests exercise and preserve both outcomes. The repair records this at R4-F2.3.

The first two observations are carried from the repair record, not claimed as new independent reproductions. The third is also exercised in this review's full suite. These are neither newly found siblings nor failed repairs under the author's stated scope. The one nonblocking human-review item points to this follow-up list; no ruling is pending.

## Implementation Record Correction

Corrected the implementation log's current note that near-miss advice lacks a source capture. The repaired warning retains the loaded property's site; the current normal/denied shipped-CLI tests assert its marked line and neighbors exactly once, while the JSON test confirms source text stays out of the message. The replacement note is dated 2026-12-08 and identifies the old claim, current behavior, and verification.

This review changes `review-5.md`, adds the previous review's `next` link, and corrects that implementation-log statement. The previous review's implementation claims and the specification are unchanged.

