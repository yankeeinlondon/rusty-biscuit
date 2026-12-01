---
$schema: feature-review.yaml
ready: false
findings:
    - id: R2-F1
      priority: low
      description: Nesting-limit documentation promises rejection before reading the ninth source
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-01T19:27:50+00:00"
spec: 2026-11-26-list-documents/spec.md
implemented: true
implemented-by: claude/sonnet
repaired-on: "2026-12-01T19:38:03+00:00"
description: "A **feature** review of `2026-11-26-list-documents/spec.md`"
feature: 2026-11-26-list-documents/review-2.md
previous: 2026-11-26-list-documents/review-1.md
next: 2026-11-26-list-documents/review-3.md
---

# List documents review 2

All ten previous findings are verified fixed. One new, low-priority finding
remains: the documentation describes the depth limit as preventing a file read,
although it prevents rendering after that file has been read. Correcting that
wording is the only remaining repair. No implementation change or human decision
is needed.

## Previous Finding Verification

The required instances below come from the first review's finding ledger,
including its clean controls. Results were checked against the source and
re-executed tests; the ledger's completion claims were not treated as evidence.
There is no earlier review or `## Human rulings` section in this directory.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Claudine rejects closed data-list rows by adding a run field | R1-F1.1 whole built-in list planning and recovering check; R1-F1.2 built-in data read; R1-F1.3 three formal execution routes; R1-F1.4 registered data read | verified fixed | Claudine's `plan_list_document` uses default rendering options, then attaches invocation state to its plan. The rerun `a_closed_list_state_validates_alike_for_load_data_and_a_sequence_reference` compares the closed-schema rows and checks recovery. `formal_sequence_routes_keep_the_legacy_sequence_id_view` and both legacy-ID tests verify the formal controls and registered data-read refusal. | None |
| R1-F2 — List declarations and templates lose their declaring checkout | R1-F2.1 built-in/registered template context; R1-F2.2 Claudine list reference; R1-F2.3 executable reference control; R1-F2.4 both schema carriers; R1-F2.5 explicit relative references and external sources | verified fixed | Darkmatter's shared preparation and registered-kind selection derive the source through `ListAuthority::source_context`. All six `list_foreign_checkout` cases passed, checking the selected repository's marker and schema read set. Claudine's three foreign-checkout parity cases passed for template reads, schema references, strict plans, and recovering checks. | None |
| R1-F3 — Guarded reads skip kind precedence and ordinary reads omit its dependencies | R1-F3.1 ordinary reads/observations; R1-F3.2 slot selection; R1-F3.3 editor completion and refresh; R1-F3.4 whole-YAML selection control; R1-F3.5 unshadowed and built-in controls | verified fixed | `recognized_list` uses gated discovery and records its roots, definitions, and import probes. Rerun registered-kind tests prove that a shadow returns the mapping and enters the read set, a granted slot honors it, and an ungranted definition refuses the read. The headless editor shadow-removal test passed. Whole-YAML selection, format 3, unshadowed format 4, and built-in fast-path controls also passed. | None |
| R1-F4 — Live list reads cannot fill schema slots without an enclosing slot | R1-F4.1 built-in/registered state slots; R1-F4.2 caller-requirement slots; R1-F4.3 Claudine list/formal preflight; R1-F4.4 enclosing-slot gate; R1-F4.5 passive validation/observation | verified fixed | `prepare_schema` receives the active session or the request's session. All eight `list_schema_slots` tests passed, as did registered state slots and Claudine's pure-slot, approval, refusal, expression-source, and dry-run parity cases. A direct CLI control resolved a pure state slot. Whole-YAML validation remains passive, and headless observations do not render templates. | None |
| R1-F5 — List schema diagnostics lose the authored location or list code | R1-F5.1 external declarations; R1-F5.2 Claudine projection; R1-F5.3 inline fields; R1-F5.4 CLI/editor passive projection; R1-F5.5 every bad union arm; R1-F5.6 missing-reference/template controls | verified fixed | Rerun `list_declaration_sites` tests verify external and inline pointers, related references, missing targets, and both built-in/registered union-arm diagnostics. Claudine's declaration-site parity test passed. CLI and headless editor tests assert one typed record at the authored field. A direct malformed-target run independently reported the schema file and field, its proven position, and the related list reference. | None |
| R1-F6 — A referenced union bypasses the caller-requirement schema restriction | R1-F6.1 referenced union with matching caller; R1-F6.2 missing caller and Claudine check; R1-F6.3 inline/chained controls; R1-F6.4 legal state unions and passive references; ledger's indirect JSON cases | verified fixed | `non_object_root` checks the resolved root before caller validation, including JSON root unions, local references, and `allOf`. All five `list_requirement_shapes` tests passed, including their indirect JSON cases. Claudine's strict/recovering union-refusal case passed. State unions remain valid, and passive checks leave external requirements unresolved. | None |
| R1-F7 — A template callback hides the schema-slot approval outcome | R1-F7.1 callback refusal; R1-F7.2 recovery around callbacks; R1-F7.3 direct control; R1-F7.4 pending/limit outcomes; R1-F7.5 recursion control; additional ledger consumers | verified fixed | `channel_outcome` unwraps callback errors before deciding whether a result is withheld or a budget is exhausted. Rerun data-read tests retain approval/deferral outcomes through callbacks and `try`; renderer tests check the bare refused-read and iteration-limit variants. Cycle/depth controls passed. Claudine's expression-source approval and iteration-code tests passed. Its projections unwrap the same errors; editor-only pending results do not enter Claudine execution. | None |
| R1-F8 — The obsolete sequence spelling loses its migration diagnostic on several routes | R1-F8.1 data read; R1-F8.2 CLI/editor whole-YAML validation; R1-F8.3 direct command and dry run; R1-F8.4 reference control; R1-F8.5 built-in/unregistered controls | verified fixed | Shared `misplaced_rows_key` reports the written `/list` and both edits. Rerun library, CLI, and headless editor migration tests passed; the latter checks suppression of the duplicate missing-row error. Both direct Claudine process tests passed, along with the reference-route control and format 3/built-in controls. | None |
| R1-F9 — Setup and automatic repair overwrite a registration from a newer reader | R1-F9.1 setup; R1-F9.2 doctor and automatic repair; R1-F9.3 reader refusal; R1-F9.4 fresh/older/current/explicit-publication controls | verified fixed | The installed-format lookup returns the typed newer-format refusal; setup and repair preserve it, including their locked paths. Library and CLI tests passed for preserving manifest/member bytes and reporting setup/doctor failure. Format-control tests passed for fresh format 3, retained format 4, older-format repair, and explicit publication. The reader tests retain unsupported-version refusal before member reads. | None |
| R1-F10 — A roster edit schedules the whole Claudine integration test binary | R1-F10.1 exact test-input selection; parent ledger's changed-test read sites | verified fixed | Each ConEmu test now reads its repository inputs inside its own test body and passes text to helpers. All five tests passed. Re-running the planner with only the roster and ConEmu paths selected exactly the five named `conemu_roster` tests for Claudine, with no unrestricted binary filter. | None |

The repair ledger also records two Windows test corrections, X-W1 and X-W2,
rather than additional review findings. Inspection confirms the native-path
expectation, component-wise path joins, diagnostic identity, and unwrapped
snapshot changes described there. The repair's Windows results are recorded in
the previous review; this review does not claim a new Windows run.

The previous review's optional request to reaffirm setup's refusal policy does
not require another decision. Preserving a newer registration follows the
existing repair requirement, and the verified behavior is appropriate.

## Unblocked Findings

### R2-F1 (low) — Nesting-limit documentation promises rejection before reading the ninth source

**Authority: defect in the published behavior description.** The spec requires
“Apply a nesting limit before recursing,” which the implementation does. The
[list guide](darkmatter/docs/topics/list-documents.md#lists-that-read-lists)
instead promises `dm.list.depth` “before the ninth is read,” and the public
limit's [source comment](darkmatter/lib/src/markdown/lists/authority.rs#L24)
repeats that stronger guarantee. This gives an incorrect expectation about
which files can appear in a failed call's read set.

Using the same nine-file chain as
`list_data::a_ninth_nested_list_exceeds_the_depth_limit`, a direct run of the
repository-built CLI with an isolated home returned exit 1 and `dm.list.depth`.
Its `read_set` contained all nine files, including `l9.yaml`. The loader reads
and parses the candidate before `PreparedList::prepare` enters its list identity
and rejects the ninth active render. The recursion guard itself works.

| Site | Written claim | Verified behavior | Smallest repair |
| --- | --- | --- | --- |
| `darkmatter/docs/topics/list-documents.md:339` | Reject before reading the ninth list | The ninth source is read; its render is refused | Say “before rendering the ninth list” |
| `darkmatter/lib/src/markdown/lists/authority.rs:24` | The ninth distinct list fails before it is read | The constant limits active renders after source loading | Describe refusal before the ninth render |

The sibling wording search covered the list implementation, loading guide,
list guide, repository skill, and Darkmatter caller skills. Other references
describe the nesting limit without promising an unopened source. Change the
two descriptions; adding a pre-read detection layer would exceed the spec and
cost more than this wording defect warrants. Existing depth tests already
verify the required runtime behavior, so no new test is needed.

This is a new documentation finding, not a partial repair or sibling of a
previous finding.

## Blocked Findings

None.

## Recurrence

None. All prior defect classes are repaired; R2-F1 concerns an independent
overstatement of when the nesting guard runs.

## Requirement verification and test level

All requirements here need Level 1: public API results, filesystem state,
subprocess output, or headless language-server messages. The spec makes no
terminal-emulator, keyboard, mouse, or visual styling promise requiring
Level 2 or Level 3 evidence.

| User-facing requirement | Strongest relevant verification checked |
| --- | --- |
| Built-in kind, closed root, row/declaration shape checks, migration advice | Level 1 public YAML validation, CLI JSON reports, and headless editor diagnostics |
| Shorthand, null preservation, typed/ordered defaults, ID collisions, generated fields, validation on a copy | Level 1 `list_rendering`, `list_data`, and complete-row Claudine parity assertions |
| Caller values, isolation, file origins, referenced source context | Level 1 lookup and foreign-checkout tests; source tracing of caller-file origins through Claudine's prepared values and the shared context |
| Shared sequence rendering, legacy run-state validation, initialization, task execution boundary, recovery | Level 1 Claudine parity, route, process, and lifecycle-handler tests |
| Read authority, nested dependencies, memo reuse under different callers, denied reads, cycles/depth, iteration limits | Level 1 public composition and renderer tests, including enclosing-slot and callback cases; direct CLI depth/read-set probe |
| Authored origins through `as` and destination validation | Level 1 data-read tests for authored and template locations, plus public renderer origin assertions for generated fields |
| Registration formats, installed/embedded list metadata, precedence, newer-version preservation | Level 1 member-admission matrix, verified-snapshot tests, Claudine publication/setup/doctor tests, and installed/compiled roster composition |
| Editor completion, closed-row misspellings, open rows, missing/denied/edited sources, stale facts, passive call checking | Level 1 headless `typed_list_editor`, `lifecycle_list_errors`, and in-process `list_row_shapes`; no templates evaluated during observation |
| ConEmu composition and fleet compatibility | Level 1 composition of the actual ConEmu/roster documents under installed and compiled registration; inspection of the recorded fleet dry run and retained roster syntax |
| Documentation and caller guidance | Read list authoring/loading, registration, diagnostics, editor, and Claudine sequence guidance against the implemented paths; R2-F1 is the remaining mismatch |

No verification-level mismatch was found. The relevant integration modules are
declared by their consolidated L1 targets and appeared in actual test runs.
`just check-tier-coverage darkmatter claudine` reported zero stranded tests.

### Input robustness matrix

Invalid load-bearing shapes produce a located failure and no returned list.
Exceptions are explicit: absent optional declarations omit that check; empty
rows and empty template/schema mappings are valid; an unrecognized or absent
kind retains ordinary-data behavior. Valid `$state` unions are allowed, while
caller requirements must resolve to one object schema. Passive checks do not
follow declaration references.

| Shared validator or loader | Shapes and outcomes checked |
| --- | --- |
| Kind and rows admission | Recognized/unrecognized kinds; missing, null, wrong-type, empty, mixed-invalid and invalid-only rows; string shorthand; missing/null/non-string/blank names; reserved fields including null. Shared live and passive tests verify the same shape decisions. |
| Template and schema carriers | Absent, null, wrong-type and empty declarations; malformed expressions even on empty lists; blank/missing references; valid and invalid union arms; inline, chained and JSON requirement targets. Tests observe the public list result, typed error, or whole-YAML report. |
| Registration metadata | The shared member-admission tests exercise block and rows-property shapes, all required fields, and absent/null/wrong/mixed/all-wrong/empty key lists through the shared validator, with controls for every field using it. Cross-field and format restrictions are covered separately. |
| YAML data loader | Direct CLI control rendered ordered defaults. Duplicate `list` keys and a second YAML document each returned `dm.data.malformed`, exit 1, and no document. Declaration errors retained both call and data locations. |
| Whole-YAML and registration loaders | Reviewed the shared located YAML loader and existing public duplicate/invalid-content coverage. Registration version shape tests distinguish invalid types from supported and unsupported integer versions. Claudine's reference reader retains its strict YAML parsing. |

The smell search covered the list modules, manifest reader, and shared member
envelope for permissive defaults, discarded element conversions, and ignored
parse errors. No additional finding resulted. The declaration constructor's
empty-vector fallback follows successful strict rows validation; diagnostic
location fallbacks preserve the error rather than converting invalid input into
a successful list.

### Executed checks

| Command/scope | Result |
| --- | --- |
| Darkmatter `just test-slice`: public list suites, registered list kinds, headless typed-list editor | 150 passed |
| Darkmatter `just test-slice`: renderer guards, list CLI/YAML editor diagnostics, lifecycle list errors | 32 passed |
| Claudine `just test-slice`: parity, list routes, ConEmu, registration formats, setup and newer-format repair/doctor | 63 passed |
| Claudine `just test-slice`: strict/dry-run retired-key CLI routes, reference control, iteration-code projection | 4 passed |
| Simplified Schema `just test list_rendering_envelope::` | 8 metadata tests passed; the recipe's automatic no-default-features run also passed all 2,301 tests |
| Darkmatter `just test-slice`: unsupported/wrong-type version and format 3/4 snapshot controls | 3 passed |
| `just check-tier-coverage darkmatter claudine` | Zero stranded tests |
| Planner with only the roster and ConEmu paths | Exactly five named Claudine tests selected |
| Isolated-home CLI probes | Ordered defaults and pure slots succeeded; malformed target, duplicate key, second document, and excessive depth failed as expected |

No test in these successful runs reached five seconds. The longest selected
test was 3.051 seconds. These are focused review runs, not a claim to have
repeated the full area suites. Simplified Schema's slice recipe could not reuse
its build; its standard recipe with a positional filter supplied the successful
eight-test run above and automatically ran its minimal-feature suite.

The supplemental
`collection_blocks::budget::a_budget_an_inner_callback_exhausts_is_the_regions_exhaustion_for_both_kinds`
slice waited on another worktree's test lock and was stopped before execution.
Its assertion and `collection_blocks/engine.rs::callback_failure` were checked
in source: callback-wrapped iteration exhaustion is projected as the region's
iteration failure. It is not counted among the executed checks.

## Implementation record corrections

Corrected stale statements in `implementation-log.md` about schema-slot
availability, source admission, guarded kind discovery/read accounting,
referenced-schema locations, future-format publication, `dasherize`, and
recursion detail. Added a dated note describing the old claims, current
behavior, and verification. Also corrected its explanation of metadata
allocation: IDs depend on earlier IDs; the complete row count determines
`count` and `is_last`.

These corrections are not findings or requests for human review. The spec was
not edited. The previous review's `implemented` and `implemented-by` claims
were preserved; only its `next` link was added.

## Repair

> **started at:** 2026-12-01T19:38:03+00:00

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R2-F1   | Nesting-limit documentation promises rejection before reading the ninth source. Defect class: published prose overstates when a guard runs relative to an earlier step. | fixed | A wording-only repair; the sibling search found no other such claim. See the child rows. |
| R2-F1.1 | `darkmatter/docs/topics/list-documents.md` says the limit fires before the ninth render, and notes the file is already in the read set | fixed | The line now reads "before the ninth renders (its file has already been read, so it appears in the read set)". |
| R2-F1.2 | The `MAX_ACTIVE_LISTS` doc comment in `darkmatter/lib/src/markdown/lists/authority.rs` describes refusal before the render | fixed | The comment now reads "fails with `dm.list.depth` before it renders; its source has already been read." |
| R2-F1.3 | Sibling wording in the loading guide, other docs, and the repo and caller skills | clean | A grep for "before the ninth", "before it is read", and "before reading the" matched only the two sites above. The other hits (`lifecycle/index.md`, `loading-data.md`, `schema.md`) concern unrelated reference reads. |

No behavior changed, so no test was added. Existing `list_data::a_ninth_nested_list_exceeds_the_depth_limit` already covers the runtime behavior, as the review states.

### Outcome

**Complete.** Elapsed time: a few minutes. Parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0. No open findings or child rows.

| Command | Result |
| ------- | ------ |
| Wording-only edit (one doc line, one comment line) | The edit was checked by reading the changed lines back. No `just test` or `just lint` was run, because no code, test, or behavior changed. |
