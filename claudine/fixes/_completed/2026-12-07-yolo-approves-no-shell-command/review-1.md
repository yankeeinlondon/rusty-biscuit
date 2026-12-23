---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: low
      description: Caller guidance promises an optional diagnostic field on every YOLO refusal
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-10T06:44:11-08:00"
spec: 2026-12-07-yolo-approves-no-shell-command/spec.md
implemented: true
description: "A **fix** review of `2026-12-07-yolo-approves-no-shell-command/spec.md`"
fix: 2026-12-07-yolo-approves-no-shell-command/review-1.md
next: 2026-12-07-yolo-approves-no-shell-command/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-10T06:51:28-08:00"
---

# Review 1: YOLO approves no shell command

The runtime behavior checked in this review matches the fix's requirements.
The fix is not ready because one caller-facing explanation promises more
diagnostic information than the spec requires or the implementation supplies.
The repair is a wording correction and caller-skill republication; no runtime
change or author ruling is needed.

## Findings

### R1-F1 — Caller guidance promises an optional diagnostic field on every YOLO refusal

**Priority: low. Authority: spec.** Under “Errors and editor support,” the spec
says to add the optional boolean only “When the launch path already knows
that YOLO requested provider bypass,” and explicitly says “An earlier refusal
with unresolved launch settings still gets the regular approval guidance.”
The caller skill instead says, “When a run that asked for YOLO is refused for
a missing approval, `err.detail.provider_bypass_requested` is `true` and the
message says YOLO covers only the provider's tool permissions.” This makes
an optional observation sound guaranteed.

A normal `claudine sequence seq.yaml --yolo` with a referenced prompt
containing an unapproved `::shell` command is refused by the known-graph
audit. That audit correctly emits the ordinary missing-approval guidance,
without the extra YOLO sentence. The passing
`yolo_shell_approval::a_known_graph_refusal_keeps_the_ordinary_guidance` and
`sequence_with_the_flag::refused` tests exercise this case. An author who
uses the advertised field to identify every YOLO refusal would miss it.

The defect class is documentation treating conditional diagnostic enrichment
as a complete record of whether the invocation requested bypass. Related
guidance was checked together:

| Site | Result |
| --- | --- |
| [Caller skill: composition](claudine/docs/use-skills/use-claudine/composition.md), paragraph beginning “When a run that asked for YOLO” | Overpromises the field and extra sentence for every missing approval. |
| [Preflight guide: handling a missing approval](claudine/docs/topics/pre-flight-checks.md#handling-a-missing-approval) | Code-and-reason example works without the optional field; advice about filtering on the field follows the page's explicit explanation that early refusals omit it. |
| [Preflight guide: command needs approval](claudine/docs/topics/pre-flight-checks.md#command-needs-approval-and-nothing-can-ask) | Correctly qualifies the field and explicitly describes early refusals without it. |
| [Claudine repo skill](.claude/skills/claudine/SKILL.md), shell-approval section | Correctly lists known-graph, root-source, closed-window, and pre-run-probe refusals as unmarked. |
| [Darkmatter refusal template](darkmatter/user-events/shell/not-approved/event.md) and producer contract | Correctly make the boolean optional and the extra sentence conditional. |

**Recommended repair:** qualify the caller-skill paragraph to match the
preflight guide: only a launch boundary that already knows the request adds
the fact; its absence does not establish that YOLO was disabled. Keep the
code-and-reason example, which works either way. Run `just publish-skills`
from `claudine/` afterward. Do not
expand runtime enrichment merely to satisfy the broader wording.

## Verification against the spec

These requirements concern approval decisions, provider process arguments or
environment, execution order, and editor responses. Level 1 is appropriate:
the spec explicitly calls for scripted approval prompts and provider stand-ins.
None requires a terminal's keyboard encoder or visual rendering evidence.

| Acceptance criterion | Evidence reviewed and verification level |
| --- | --- |
| 1. Isolated reproduction refuses every YOLO form and runs with an exact rule | Level 1 subprocess tests in `yolo_shell_approval`: all six reproduction tests passed. |
| 2. Compose, inline compose, and referenced prompt launches separate provider bypass from shell approval | Level 1 subprocess tests in `yolo_shell_approval` passed for flag, environment, authored value, and no-request controls. Witness files check commands and provider launches; refused inline runs preserve the source file. Goose's inline mode already enables its editing permissions, so its `auto` mode is deliberately not treated as a distinguishing bypass witness there. |
| 3. Source substitutions, known nested commands, and deferred targets preserve approval timing | Level 1 tests in `sequence_frozen_graph` passed, including no earlier step on known-graph refusal, no deferred initializer or command, and `shell/failed` with `approval_closed` under `--yolo`. The late source-generator tests also reject a newly discovered command despite a matching saved rule. |
| 4. Prompt choices, answers, blacklist, and exclusions remain unchanged | Level 1 scripted `shell_options::tests` passed for allow-once, denial, saved shape, exclusion, and blacklist controls. The production options builder no longer accepts a YOLO argument. |
| 5. Typed diagnostics, unchanged reasons, template remedies, and editor contract | Level 1 occurrence and lifecycle-reader tests passed. Targeted Darkmatter template and DMLS results are recorded below. |
| 6. Inheritance, overrides, isolation, nested calls, recovery, and passive predictions | Level 1 `dry_run_launch_identity`, lifecycle proxy/prep, retry/resume, and `yolo_transclusion` tests passed. They observe effective body values, provider modes, command records, and absence of dry-run side effects. |
| 7. Approval audit, migration inventory, generated contracts, docs, and gates | The automatic handler and override installer have no source references. Deferred graph admission always receives the recorded approvals; step and lifecycle rereads close their approval windows. The migration inventory identifies covered and uncovered commands and supervised targets. The implementation log records the full Claudine L1 run and lint; the documentation mismatch is R1-F1. |

The cross-repository tests also passed: identical command text from a source
without a rule is refused, both committed and working-copy approval permits
it, and a working-copy-only rule grants nothing. These checks exercise the
public graph-approval result rather than trusting agreement between helpers.

### Review execution

- Claudine focused run: **191 passed**, nextest run
  `7f7293dd-a412-4dd6-96ac-f3da8e70a1e9`. Selected modules:
  `yolo_shell_approval`, `dry_run_launch_identity`, `sequence_frozen_graph`,
  and `shell_options::tests`.
- Claudine lifecycle, transclusion, per-source policy, and occurrence run:
  **51 passed**, nextest run `30f2f1fb-e2a6-4298-8d3f-5d2db557482c`.
- Darkmatter refusal-template and DMLS completion, validation, and hover
  checks: **5 passed**, nextest run
  `bb7ee17b-afb0-4517-bc04-69bc6bf936e6`.
- `just user-event-catalog --check` from `darkmatter/`: **158 embedded
  templates and 172 active classifications verified**.
- Across these three focused runs, **247 tests passed** and none reached
  five seconds.
- `just check-tier-coverage claudine`: **0 stranded tests**. The new CLI
  module is declared by the consolidated L1 target, and its `test-fixtures`
  feature is enabled by the canonical recipe and CI. The changed DMLS
  modules are also declared by their L1 target.
- The implementation's final full Linux run records **17,835 passed**,
  no tests at or above five seconds, and clean `just lint`. This review
  changes only review records, so that full-suite evidence is reused.
- `git diff --check` was clean after the review-record edits. The only
  changes are this review and the implementation-log correction; the spec
  remains unchanged.

### Input robustness

This change reuses the existing YAML/frontmatter loaders and boolean hint
validator; it introduces no new configuration parser. The schema change
removes inheritance isolation rather than changing the accepted value type.
Absent and authored-null values deliberately allow inheritance; false and
true remain defined values; an explicit call's null clears the immediate
value and allows fallbacks. The new public CLI result tests cover these
outcomes and invocation precedence. Existing hint-validator tests reject
string, number, array, and object values, and the editor tests check located
wrong-type errors.

The hint-only reader's `.ok()` conversions were inspected: failure means the
preliminary read cannot decide, and full preparation remains responsible for
the error. They are not a new permissive configuration default. No new serde
default or element-filtering parser was added. The unrelated document-loader
matrices do not need duplication for a schema isolation change.

## Implementation decisions (informational)

Two parallel readers independently inspected the spec and implementation
record. The following choices do not warrant an author interruption; the
recommendation is to retain them unless R1-F1 requires a wording change.

- Generated the shipped schema artifacts in Phase 1 instead of Phase 3 so
  freshness checks could pass with the source edits.
- Kept explicitly supplied policy for the owning document and derived
  repository policy for other source files through the public
  [PerSourcePolicy](claudine/lib/src/composition/preflight.rs) type in the
  Claudine library. This preserves library callers' supplied policy while
  enforcing source-specific approval.
- Placed the two-repository tests beside the library graph decision rather
  than exposing graph internals solely to test them from the CLI crate.
- Grouped open approval checks by source file, preserved the tested discovery
  order, and merged approvals only after each source passed its own policy.
- Replaced an existing test of the unwanted automatic approval with explicit
  refusal/approval controls; made the missing-config test shell-free; used
  `stdout` instead of a new late shell command in an unrelated deferred-path
  resolution test.
- Bound `env.YOLO` to effective state during sequence validation probes,
  root-body preparation, task validation, and launch so approval and
  execution see the same values.
- Added a frontmatter-only hint read for called documents and roots with
  possible schema/default contributions. The additional read serves the
  required effective-state selection.
- Read dry-run hints through the passive session and reported unresolved
  `env.YOLO` as “not checked” instead of inventing a false value.
- Left pre-run root-probe diagnostic enrichment absent. The probe does not
  select a launch, and the spec permits ordinary guidance before launch
  settings are resolved; no approval behavior depends on this optional fact.
- Cleared `yolo` alongside agent/model in the dirty-tree PR handoff, keeping
  the push/diagnosis/interactive-triage route aligned with its clean-tree
  counterpart. This falls within the requested supervised-prompt migration.
- Preserved and tested the shared null-setter rule: `with.yolo: null`
  clears child-authored and inherited immediate values; fallbacks can refill
  them. No YOLO-specific inheritance exception was added.
- Split process-heavy matrix rows into separate dry/live or refused/approved
  tests, including older rows, without dropping assertions.
- Changed one signal-test fixture from a block scalar with a trailing newline
  to a quoted command so a saved exact rule could represent it.
- Left historical trace headers as historical recordings and retained the
  pre-existing order between shell and schema refusals in a mixed-error test.
- Recorded contention between Windows and WSL2 on their shared physical host
  in the OS skill rather than treating inflated timings as a new defect.

Work left unexecuted or unchanged, with its stated reason:

- Changed macOS/Windows Level 3 cases were compiled but not executed because
  they require focused terminals. The spec adds no keyboard behavior that
  would make those runs an acceptance prerequisite.
- Changed opt-in prompt tests were compiled but not run because they read
  live internal prompts. Their test tier remains opt-in.
- The macOS Level 2 format-fixture path comparison remains unverified; the
  log identifies the possible `/var` versus `/private/var` spelling issue.
  Cross-OS evidence is not a readiness gate for this review.
- The optional root-probe diagnostic fact was omitted as described above.
- Uncovered direct prompt commands were inventoried with their required
  approvals rather than installing broad new permissions, as the spec directs.
- The log records existing installed-skill link rewriting, a missing design
  prompt, and cross-check filter quoting as unrelated limitations. This
  review did not investigate those implementations or establish new defects
  in them.
- Remaining Windows/WSL2 slow tests were reported after the recorded
  measurements and test splits; see the next section. The earlier absence
  of cross-OS checks was subsequently closed by recorded passing L1 runs.

### Reported slow tests

No slow test was observed on Linux in this review. The following is carried
from the implementation record, not newly measured cross-OS evidence:

| Test or recorded group | Reported measurements and action |
| --- | --- |
| Four `yolo_shell_approval::sequence_*` rows | Windows package run 6.6–7.8 s before splitting refused/approved runs; afterward Windows alone 2.1–3.1 s, WSL2 package 1.3–1.9 s, macOS package 2.0–2.8 s. Linux before 3.0–3.1 s, after 1.2–1.6 s. |
| `dry_run_launch_identity` rows | Split dry/live runs. Windows `chained_task_matches` before 9.9 s in package, after 2.3 + 3.5 s alone; `probe_authored_yolo_matches` before Windows 4.8 s / WSL2 6.6 s, after Windows 2.2 + 3.5 s alone. Slowest Windows module test afterward 4.56 s alone. A post-split full-package maximum is not supplied. |
| `composition::prepare::service::tests::a_composed_prompt_resolves_current_through_the_invocation` | Windows package 9.6 s, alone 1.0 s; pre-existing, no edit. |
| `doctor::registration::tests::an_invalid_member_with_an_updated_digest_is_an_error::case_1_schema_library` | Windows package 5.4 s, alone 4.3 s; no edit. |
| `claudine_schemas_embedded::a_blank_types_table_on_an_embedded_yaml_kind_keeps_the_profile` | Windows package 5.1 s, alone 3.8 s; no edit. |
| `claudine_schemas_embedded::accepted_metadata_verdicts_agree_with_the_shipped_bundle_on_disk` | Windows package 6.7 s, alone 3.8 s; no edit. |
| `claudine_schemas_matrix::a_non_string_top_level_trigger_key_is_an_error` | Windows package 5.6 s, alone 3.8 s; no edit. |
| `claudine_schema_discovery::a_non_boolean_yolo_is_reported_at_yolo` | Windows package 6.3 s, WSL2 11.7 s while disk was full, macOS 2.3 s. No isolated Windows measurement or additional edit is recorded; the implementation attributes the module's cost to LSP startup and already shares one session across three documents. |
| `markdown::compose::tests::file_interpolate::toc_fragments::a_repeated_holder_checks_each_copy_against_its_own_target` and `schemas_named_type_memo::named_type_memo_reuses_every_path_past_256_files_and_reparses_only_an_edit` | Windows 5.2 s each, unchanged; no isolated times or attempts recorded. |
| Other recorded slow groups | Claudine library: 11 WSL2 cases at 5.1–7.6 s, described as older schema/doctor cases. Claudine CLI: 531 Windows / 228 WSL2 slow results; DMLS: 110 Windows / 160 WSL2 slow results. The log supplies aggregate counts rather than every name and individual time. These are reported as such, without treating them as new findings. |

## Implementation-record correction

Corrected the open-window diagnostic summary in
[implementation-log.md](./implementation-log.md) in place and added a dated
verification note. It had claimed the bypass fact and extra sentence were
always present under YOLO. The passing known-graph refusal controls prove
that early refusals intentionally omit both. This record correction is not
a finding; R1-F1 concerns the separate caller guidance still needing repair.

There are no previous findings to carry forward in this first review, and
no decision needs a human ruling.

## Repair

> **started at:** 2026-12-10T06:51:28-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Caller guidance promises an optional diagnostic field on every YOLO refusal. Defect class: author-facing text describes a conditional diagnostic enrichment as if it recorded, for every refusal, whether the run requested bypass. Sweep: `git grep -n "provider_bypass_requested"` outside specs (10 non-Rust hits) plus `git grep -i yolo` over `claudine/docs`, `claudine/README.md`, `darkmatter/docs`, `darkmatter/user-events`, and `.claude/skills` filtered for refusal/approval/message wording (6 non-research hits) | fixed | All children closed: three sites reworded (F1.1–F1.3), five checked clean, skill republished. Wording-only repair; runtime enrichment unchanged, as the review directs. The existing passing controls `yolo_shell_approval::a_known_graph_refusal_keeps_the_ordinary_guidance` and `sequence_with_the_flag::refused` already prove the behavior the corrected text now describes, so no new test was needed. |
| R1-F1.1 | [Caller skill: composition](claudine/docs/use-skills/use-claudine/composition.md), paragraph beginning “When a run that asked for YOLO”: says the field and extra sentence appear only when a launch boundary already knew the request, and that absence does not mean YOLO was off; keeps the code-and-reason example | fixed | Paragraph now limits the field and sentence to a document's own preflight just before a YOLO launch, names the whole-graph audit as an unmarked case, says absence does not mean YOLO was off, and keeps the code-and-reason example as working either way. |
| R1-F1.2 | [Preflight guide: handling a missing approval](claudine/docs/topics/pre-flight-checks.md#handling-a-missing-approval), closing sentence “Add `&& err.detail.provider_bypass_requested == true` to treat a run that asked for YOLO differently; the field is absent otherwise.” Expected: the selector is described as matching only marked refusals, not every refusal of a YOLO run | fixed | Same class as F1.1: "treat a run that asked for YOLO differently; the field is absent otherwise" implied the selector catches every YOLO run. Reworded to say it matches refusals whose check knew of the request, that it misses early refusals (linked to the section that lists them), and that absence is not "YOLO was off". Anchor `#command-needs-approval-and-nothing-can-ask` checked against the heading at line 567. |
| R1-F1.3 | [Shell refusal template](darkmatter/user-events/shell/not-approved/event.md) detail field description (DMLS hover/completion text): “whether the run asked the provider to bypass…”. Expected: describes the field as present only when the refusing check already knew of the request | fixed | Description now reads "true when the refusing check already knew the run asked … ; absent from refusals made before launch settings are known, even under YOLO". No test or generated artifact quotes the old text (`git grep` returns only this line; `globals.lifecycle.json` lists field names only). `just user-event-catalog --check`: 158 embedded templates and 172 active classifications verified. Darkmatter L1 passed (see Outcome). |
| R1-F1.4 | [Preflight guide: command needs approval](claudine/docs/topics/pre-flight-checks.md#command-needs-approval-and-nothing-can-ask) paragraphs on the bypass fact and early refusals | clean | Lines 589–607 make the field conditional ("the refusal comes from a check that already knows that request"), and they explicitly say whole-graph and root-source refusals have no `provider_bypass_requested` even under YOLO. |
| R1-F1.5 | [Preflight guide: YOLO reproduction](claudine/docs/topics/pre-flight-checks.md) passage stating all three YOLO forms fail with `shell/not-approved/non-interactive` | clean | Lines 465–468 state only the code and the outcome. They make no claim about the optional field or message. |
| R1-F1.6 | [Claudine repo skill](.claude/skills/claudine/SKILL.md) shell-approval section | clean | Lines 2320–2328 limit marking to `mark_provider_bypass` at a launch boundary with an open window, and list known-graph, root-source, closed, and pre-run probe refusals as unmarked. |
| R1-F1.7 | [Claudine README](claudine/README.md) YOLO bullet | clean | Line 99 says only that YOLO covers provider permissions and links the preflight guide. It makes no diagnostic claim. |
| R1-F1.8 | Template `::block` adding the YOLO sentence in `darkmatter/user-events/shell/not-approved/event.md`, and the producer contract `claudine.provider_bypass_refusal` in `darkmatter/lib/src/user_events/producer_contracts.rs` | clean | The block is guarded by `err.detail.provider_bypass_requested == true`, so the sentence appears only with the field. The producer contract belongs to `with_provider_bypass_requested` alone, the conditional marker, so it claims no other producer supplies the field. |
| R1-F1.9 | Published `use-claudine` caller skill (`just publish-skills` from `claudine/`) reflects R1-F1.1 | fixed | `just publish-skills` published `use-claudine`. The installed `~/.claude/skills/use-claudine/composition.md` line 186 carries the corrected paragraph, and its fenced `{{ err.detail.command }}` example survived verbatim. |

> **inventory complete:** 10 rows

### Outcome

**Complete.** Elapsed about 22 minutes (06:51:28 to 07:13:50).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Of the 9 child rows, 4 are fixed and 5 are clean. No row remains open.

No cross-OS check is needed. The change touches only prose and a schema field's description string: no paths, processes, terminal output, compared diagnostics, or `cfg` code. Its blast radius is the two areas tested below.

Final verification on Linux:

- `just test` in `darkmatter/`: 20,215 passed, 10 skipped, none at or above 5 s.
- `just test` in `claudine/`: 17,835 passed, 16 skipped, none at or above 5 s.
- `just lint` in `claudine/` and `darkmatter/`: clean.
- `just user-event-catalog --check` in `darkmatter/`: 158 embedded templates and 172 active classifications verified.
- `just publish-skills` in `claudine/`: `use-claudine` published, and the corrected text was confirmed in the installed copy.
- `git diff --check`: clean.
