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
created: 2026-12-09T11:49:31-08:00
spec: 2026-12-07-resume-keeps-permission-bypass/spec.md
implemented: false
description: "A **fix** review of `2026-12-07-resume-keeps-permission-bypass/spec.md`"
fix: 2026-12-07-resume-keeps-permission-bypass/review-2.md
previous: 2026-12-07-resume-keeps-permission-bypass/review-1.md
---

# Review 2: resume keeps permission bypass

The fix is **production ready**. Both previous findings are verified fixed,
including every child instance in the repair ledger. This review found no
new defects, partial repairs, regressions, or missed siblings. No author
decision or post-cycle human review is needed.

The review covered the specification, plan, implementation log, previous
review and repair ledger, the implementation commit `dd9ba0ba4`, and the
current working-tree changes. Review 1 contains no human rulings, and there
are no earlier open findings in this directory. Its accepted implementation
decisions remain unchanged.

## Previous Finding Verification

Evidence below comes from source inspection and this review's test runs,
not the repair's completion flags. All provider delivery tests exercise
fresh and resumed launches through Claudine CLI's
[final launch builder](claudine/cli/src/commands/wrap/harness_orch/launch.rs),
using both the recorded launch plan and a rebuilt plan.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Permanent resume permission tests omit required provider cases | R1-F1.1–R1-F1.10 below | verified fixed | All 19 permanent [resume delivery tests](claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs) passed; all ten provider profiles checked against the rows. The shared CLI/frontmatter request-source checks also passed. | Nothing. |
| R1-F1.1 — Claude permission delivery | Bypass, ordinary permissions, both request sources | verified fixed | `claude_resume_keeps_an_applied_bypass` and `claude_resume_keeps_ordinary_permissions` assert the final permission argument. The three `resume_settings::a_resumed_claude_session_keeps_*` subprocess tests verify CLI bypass, document bypass, and ordinary permissions. | Nothing; previously clean coverage retained. |
| R1-F1.2 — Codex ordinary permissions | Ordinary launch must omit the bypass; retain bypass case | verified fixed | New `codex_resume_keeps_ordinary_permissions` asserts absence of `--dangerously-bypass-approvals-and-sandbox` on both launches; `codex_resume_keeps_bypass_and_output_after_the_selector` retains the positive case. Both passed. | Nothing. |
| R1-F1.3 — Gemini permission delivery | Requested and ordinary bypass states | verified fixed | New `gemini_resume_follows_the_opener_permissions` checks `--approval-mode yolo` exactly once when requested and absent otherwise, on fresh and resumed launches. Passed. | Nothing. |
| R1-F1.4 — Qwen permission delivery | Requested and ordinary bypass states | verified fixed | New `qwen_resume_follows_the_opener_permissions` checks generated `--yolo` once/absent on both launches. Passed. | Nothing. |
| R1-F1.5 — Kimi permission delivery | Requested and ordinary bypass states | verified fixed | New `kimi_resume_follows_the_opener_permissions` checks generated `--yolo` once/absent on both launches. Passed. Its assertion reads the resumed arguments, so a correct fresh launch alone cannot satisfy it. | Nothing. |
| R1-F1.6 — Goose environment delivery | Bypass and ordinary direct launch; retain inline grant case | verified fixed | New `goose_resume_follows_the_opener_permissions` checks `GOOSE_MODE=auto` versus no injected mode on both launches and equal child environments. Existing `goose_resume_keeps_environment_delivery` retains the inline grant case. Both passed. | Nothing. |
| R1-F1.7 — OpenCode ordinary non-interactive permissions | Ordinary non-interactive bypass absence; retain mode cases | verified fixed | New `opencode_resume_keeps_ordinary_non_interactive_permissions` checks bypass absence on both launches. `opencode_and_kilo_resume_follow_the_mode_specific_bypass` retains non-interactive bypass and interactive suppression. Both passed. | Nothing. |
| R1-F1.8 — Kilo permission delivery | Bypass, ordinary, interactive suppression | verified fixed | Existing shared mode test and `kilo_resume_keeps_auto_without_bypass` passed; the latter checks ordinary resume has `--auto`, structured output, and no bypass. | Nothing; previously clean coverage retained. |
| R1-F1.9 — Pi unapplied bypass request | Unsupported bypass stays unapplied | verified fixed | `pi_resume_keeps_an_unapplied_bypass_request_unapplied` passed; Pi's profile declares no bypass. The test checks effective `YOLO=false`, no bypass argument, and retained trust/transport settings. | Nothing; previously clean coverage retained. |
| R1-F1.10 — Antigravity permission delivery | Requested and ordinary bypass states | verified fixed | New `antigravity_resume_follows_the_opener_permissions` checks generated `--dangerously-skip-permissions` once/absent on both launches. Passed. | Nothing. |
| R1-F2 — Recovery timing documentation does not limit its promises to prompt documents | R1-F2.1–R1-F2.6 below | verified fixed | All six passages checked, along with both published caller-skill pages. The container still uses its existing sleep; no runtime extension was introduced. | Nothing. |
| R1-F2.1 — Flow-control reference | Scope the order, diagram, cancellation paragraph; state container behavior | verified fixed | [Waiting before the next attempt](claudine/docs/topics/flow-control/flow-control-reference.md#waiting-before-the-next-attempt) explicitly names prompt documents in all three places and separately explains the uninterrupted container sleep. | Nothing. |
| R1-F2.2 — Caller lifecycle skill | Scope waiting/cancellation and republish | verified fixed | [Lifecycle skill source](claudine/docs/use-skills/use-claudine/lifecycle.md) scopes the order and cancellation to a prompt document and explains container sleep. Published `/home/build/.claude/skills/use-claudine/lifecycle.md:115` contains the same rule and preserves literal interpolation syntax. | Nothing. |
| R1-F2.3 — Darkmatter re-entry guide | Scope document wait and distinguish containers | verified fixed | [Re-entry](darkmatter/docs/topics/lifecycle/error-handling.md#re-entry) begins its wait rule with “In a document” and closes with an explicit exception for Claudine sequence/group waits. | Nothing. |
| R1-F2.4 — Sequence topic page | Explain container retry wait beside example | verified fixed | [Sequence failure guidance](claudine/docs/topics/flow-control/sequences.md#why-a-prompt-task-failed-errcause) states that Ctrl-C takes effect after the container sleep and links to prompt-document timing. | Nothing. |
| R1-F2.5 — Caller sequence skill | Explain container retry sleep and republish | verified fixed | [Sequence skill source](claudine/docs/use-skills/use-claudine/sequences.md) states delayed Ctrl-C handling beside container retry. Published `/home/build/.claude/skills/use-claudine/sequences.md:171` contains that text. | Nothing. |
| R1-F2.6 — Main resume guide | Keep the wait-order link in its prompt-session context | verified fixed | [Resume guide](claudine/docs/topics/flow-control/flow-control.md#resume) still links from its session-recovery example to the now explicitly scoped reference. | Nothing; previously clean passage retained. |

The R1-F1 repair adds seven tests, reusing the existing launch helper rather
than introducing production machinery. The provider inventory changes match
those seven new provider references. R1-F2 narrows the documentation as
requested; it does not change the spec's container-retry boundary.

## Unblocked Findings

None.

## Blocked Findings

None.

## Requirement verification

| Spec acceptance criterion | Verification level and evidence | Result |
| --- | --- | --- |
| 1. Preserve permission mode, grants, provider settings, and forwarded arguments; refuse incompatible or unsupported settings before spawn | L1: all 19 final-launch delivery tests, 15 resume-assembly tests, and five spawned fake-provider settings tests passed. Reviewed provider-owned replay rules and the shared effective environment used by compatibility checking and launch. Includes both request sources, ordinary permissions, interactive suppression, write grants, preserved forwarded order, changed `permission_mode`, and OpenCode's unsupported system-prompt refusal. | Met. |
| 2. Claude and Codex perform a permission-requiring write after resuming the same session | Opt-in real-provider tier: inspected both declared tests in [real resume permissions](claudine/cli/tests/real/real_resume_permissions.rs). They check disk content against the opening number, two matching session banners, and one full-ID transcript containing both turns. The implementation log records successful Linux runs for Claude Code 2.1.340 and Codex CLI 0.174.0, including full session IDs and written numbers. | Met by recorded live evidence; this review did not repeat external service calls. |
| 3. Default/fixed/exponential delays, strict validation, eligibility, unchanged budgets, cancellation cleanup | L1: shared validator/evaluator tests, control arithmetic tests, cancellation guard tests, injected wait tests, and spawned invalid-delay entry-point tests passed. Inspected wait-before-reread placement and both invocation/parent cancellation paths. Covers 2/4/8-second waits without sleeping those durations, no waiting after exhaustion or missing/unsupported session, no new launch after cancellation, and one cleanup without repeated finalize. | Met. |
| 4. Recognized Claude overload at exit zero resumes the same session after a delay | L1: spawned `provider_overload_recovery` tests and Claude summary tests passed. They assert transient overload classification, recorded delay, same-session continuation, rereading edits made during the wait, and fresh retry without a session. Interim retry notices and ordinary overload prose remain negative controls. | Met. |
| 5. Sequence receives the final task cause without changing typed outer identities | L1: all 14 `sequence_task_causes` tests passed. Direct, inline, alias, final retry failure, proxy target, plain exit, recovered success, cancellation, and loop rate-limit results are exercised. Tests assert once-only child reporting, typed authored/preparation/launch errors, and guarded container retry replaying earlier tasks. Reviewed the completed-document result through both prompt runner paths. | Met. |
| 6. Editor support, docs, caller skills, area tests/lint | L1: five DMLS protocol tests passed for option/value completion, located literal refusals, registered codes and detail fields, and independent outer/cause narrowing. Checked the requested topic pages, README links, repo skill, caller-skill sources, and published timing passages. Review 1's repair records full `just test` runs of 17,705 Claudine and 20,209 Darkmatter tests, no Linux slow tests, both area lints, and caller-skill publication. This review independently reran the focused checks below and tier coverage. | Met; full-suite/lint evidence is reused from the repair record, not presented as a fresh run. |

The changed behavior concerns child arguments, environments, files, error
events, and cancellation signals/tokens. L1 is appropriate for those
requirements. The two live-provider tests verify the provider behavior that
fixtures cannot establish. This fix makes no terminal-rendering or physical
key-encoding promise requiring L2 or L3 evidence.

### Input robustness

The changed authored operands are scalar `delay` and `backoff`; both
directives use the same validators. Invalid operands produce a located
refusal and return no recovery action. The exceptions are omitted delay
→ no wait and omitted backoff → fixed. Explicit null is rejected rather
than treated as absence. Constant expressions are checked as their folded
literals; state-dependent delay is checked when the handler evaluates it,
and state-dependent backoff is refused during preparation.

The shared tests exercise absent, null, empty, wrong scalar and collection
types, valid duration units/fractions, malformed syntax, zero, underflow,
overflow, both legal backoffs, invalid backoffs, and computed non-string
delays. Retry has positive and invalid wiring cases, including literal and
computed delay refusals. Markdown and YAML entry-point tests verify located
refusals before launching. Reading the parser, evaluator, and their
defaulting/filtering sites found no permissive fallback for an invalid
operand. No document loader changed; this fix does not add a duplicate-key,
trailing-content, or format-syntax decision needing a separate loader matrix.

## Checks run for this review

All commands used the canonical `just test-slice` recipes, sequentially to
avoid rebuilding the spawned binary with competing feature sets.

| Check | Result on Linux |
| --- | --- |
| Claudine launch delivery, resume assembly, fake-provider settings, overload recovery, sequence causes, document entry points, injected waits | 70 passed; slowest 2.506 s (`sequence_task_causes::a_recovered_task_reports_no_failure`). |
| Claudine shared delay validator/evaluator and Claude overload summaries | 17 passed; slowest 0.090 s. |
| Darkmatter duration facts, control arithmetic/budgets, recovery cancellation guards | 12 passed; slowest 0.056 s. |
| DMLS resume options, delay diagnostics, codes/detail, independent cause narrowing | 5 passed; slowest 2.713 s. |
| Darkmatter shipped schema corpus after writing the review | 27 passed; slowest 1.220 s. |
| `just check-tier-coverage claudine darkmatter` | No stranded tests. Confirmed `real_resume_permissions` is declared in the `real` binary and selected by `just test-real`. |
| `git diff --check` | Clean. |

**131 focused tests passed.** No test measured in this review reached five
seconds. No production code or tests were changed by this review.

### Reported slow tests

These are carried from the implementation log and Review 1; they are not
fresh measurements or remaining findings. No changed test was slow on this
review's Linux host.

| Test or reported group | OS and package-run time | Alone / after recorded work | Attempts and measurement limits |
| --- | --- | --- | --- |
| `recovery_delay_entry_points::a_yaml_sequence_retry_delay_prepares_and_a_zero_one_is_located` (replaced) | Windows 6.47 s; WSL2 10.08 s | Original Windows alone 3.88 s. Split tests alone: Windows 2.22/2.33 s; WSL2 2.21/2.18 s. This review: Linux 1.310/1.333 s in the focused run. | One change: split positive/refusal cases into separate tests with one spawn each, preserving assertions. No full Windows/WSL2 after-change package measurement recorded. |
| `sequence_task_causes::a_direct_task_timeout_reaches_the_sequence_as_the_cause` | Windows 5.20 s | Windows alone 3.54 s; this review's Linux focused run 2.066 s. | Analysis only, no optimization change or Windows after measurement. Review 1 corrected the false claim that fractional timeouts were unsupported. No further attempt made in this review. |
| Phase 3 other reported tests | Windows: 889 CLI, 3 Darkmatter, 9 DMLS; WSL2: 1,207 CLI and 8 Claudine tests | Reported maxima 11.0 s Windows and 16.4 s WSL2; individual alone/after values absent. | Record attributes load to concurrent package runs and says the changed tests were absent from those slow records. No optimization attempts recorded for this group. The aggregate record does not supply individual names. |
| Phase 4 other reported tests | Windows: 943 CLI; WSL2: 1,260 CLI tests | Individual alone/after values absent. Reported Windows groups include `dry_run_body_sections` up to 12.9 s and `dry_run_task_turn_writes` up to 10.2 s. | Predominantly `dry_run_task_turn_writes`, `dry_run_initialized_files`, `dry_run_body_mode`, `dry_run_later_state`, `dry_run_root_probe`, `dry_run_body_sections`, `dry_run_schema_key_occurrences`, and `research_sequence_artifacts`; no optimization attempts recorded. Aggregate counts do not enumerate every test. |

## Implementation record correction

Updated the implementation log's earlier documentation correction to past
tense and added a dated note: it still described the timing reference as
unscoped after R1-F2 had corrected it. The reference and source/published
caller skills now distinguish prompt-document cancellation from container
sleep. This is a record correction, not a finding or human review item.

## Recurrence

None. Both previous defect classes are closed; no unchanged instance,
repair-induced regression, or newly found sibling remains.
