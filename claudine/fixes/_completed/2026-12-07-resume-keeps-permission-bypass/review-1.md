---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Permanent resume permission tests omit required provider cases
      result: fixed
    - id: R1-F2
      priority: low
      description: Recovery timing documentation does not limit its promises to prompt documents
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-09T11:16:33-08:00
spec: 2026-12-07-resume-keeps-permission-bypass/spec.md
implemented: true
description: "A **fix** review of `2026-12-07-resume-keeps-permission-bypass/spec.md`"
fix: 2026-12-07-resume-keeps-permission-bypass/review-1.md
next: 2026-12-07-resume-keeps-permission-bypass/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-09T11:26:24-08:00"
---

# Review 1: resume keeps permission bypass

The fix is **not production ready**. The reviewed runtime paths behaved as
specified in the checks below, including a review-only permission audit of
all ten providers. Two repairs remain: keep the required provider permission
cases in the automated suite, and restrict the new timing documentation to
the prompt-document recovery path it describes. Neither repair needs an
author decision.

The review covered the spec, plan, implementation log, committed implementation
and remaining working-tree changes. Two agents independently read the decision
records and spec in parallel before the implementation comparison. This is the
first review; there are no previous findings to close or carry forward.

## Findings

### R1-F1 — Permanent resume permission tests omit required provider cases

**Priority: high. Authority: spec, acceptance criterion 1:** “Provider-free
launch tests exercise the final arguments or environment for each resumable
provider that supports a bypass,” including “the effective bypass, ordinary
permissions, both sources of the bypass request, and mode-specific support
where applicable.” The permanent suite does not cover the complete provider
set at that boundary.

This is a missing regression-test class: provider-owned resume rules can lose
or add a permission setting without a test exercising that provider's
generated launch command.

Claudine CLI's
[resume delivery tests](claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs)
already have the appropriate helper: it builds both the recorded and rebuilt
plans and passes each to
[build_harness_launch](claudine/cli/src/commands/wrap/harness_orch/launch.rs),
the function that constructs the provider's final launch arguments and
environment. Gemini, Qwen, Kimi, and Antigravity have no permission rows
through that helper. Goose's row requests an inline write grant with
`yolo: false`; it does not exercise the bypass request or an ordinary direct
launch. Codex lacks an explicit negative assertion for its bypass under
ordinary permissions, and OpenCode lacks that assertion for an ordinary
non-interactive launch.

The lower-level assembly test supplies Gemini's `--approval-mode=yolo`
manually, and a Kimi test checks de-duplication of a manually supplied
`--yolo`. These do not test the launch producer supplying the bypass.
Fresh-launch profile tests and resume-selector tests likewise stop before
the changed setting-replay boundary. The CLI-versus-frontmatter request
source is already exercised through Claude's end-to-end tests; the two
sources converge on the shared resolved intent, so no process-spawn matrix
per provider is needed.

**Sweep and reproduction.** I temporarily extended the existing launch-test
helper with one audit test per provider. Each used `Row::new(provider)`,
first with `yolo: false`, then `true`, on both recorded and rebuilt plans.
For each fresh/resumed pair it checked the effective request, the actual
provider-specific bypass argument or `GOOSE_MODE=auto`, and equality of the
child environments. Pi correctly applied no bypass. All ten audit tests
passed; the source was then restored byte-for-byte. This establishes that
the missing cases work today, while leaving the permanent coverage gap
visible. It is not a report of a currently failing provider launch.

| Instance | Site | Shape tested | Observed result and permanent coverage | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Claude profile → final launch | Bypass requested / ordinary | Both correct; permanent final-launch checks and both request sources present. Clean. | Keep existing coverage. |
| R1-F1.2 | Codex profile → final launch | Bypass requested / ordinary | Both correct in audit; permanent bypass row exists, but the ordinary write-grant row does not assert absence of the bypass. | Add an ordinary-permission negative assertion. |
| R1-F1.3 | Gemini profile → final launch | Bypass requested / ordinary | Both correct in audit; only manually assembled bypass arguments are checked permanently. | Keep both generated-launch cases. |
| R1-F1.4 | Qwen profile → final launch | Bypass requested / ordinary | Both correct in audit; no permanent final-launch permission case. | Keep both generated-launch cases. |
| R1-F1.5 | Kimi profile → final launch | Bypass requested / ordinary | Both correct in audit; selector and manual flag de-duplication checks do not cover generated permissions. | Keep both generated-launch cases. |
| R1-F1.6 | Goose profile → final environment | Bypass requested / ordinary direct document | Both correct in audit; permanent environment test only covers an inline write grant. | Assert `GOOSE_MODE=auto` for the bypass and absence of that injection for an ordinary direct launch. |
| R1-F1.7 | OpenCode profile → final launch | Bypass requested / ordinary non-interactive | Both correct in audit; interactive suppression is permanently covered, but ordinary non-interactive bypass absence is not. | Add the ordinary non-interactive negative assertion; retain both existing mode cases. |
| R1-F1.8 | Kilo profile → final launch | Bypass requested / ordinary | Both correct; permanent ordinary, bypass, and interactive-suppression cases present. Clean. | Keep existing coverage. |
| R1-F1.9 | Pi profile → final launch | Bypass requested / ordinary | Neither applies a bypass; the permanent unapplied-request test and profile's no-bypass contract cover this decision. Clean. | Keep existing coverage. |
| R1-F1.10 | Antigravity profile → final launch | Bypass requested / ordinary | Both correct in audit; no permanent final-launch permission case. | Keep both generated-launch cases. |

The audit follows the bypass decision from each profile's fresh-launch
producer through recorded/rebuilt plan selection and resume assembly to the
arguments/environment consumed by the launch. Existing tests separately
prove changed-mode refusal, OpenCode's unsupported-setting refusal,
forwarded-argument ordering, and mode-specific suppression.

**Smallest repair:** extend the existing helper's tests with the missing
cases above. Reuse its recorded/rebuilt plan pairing and assert the actual
provider setting, rather than only `YOLO`. Keep the existing shared
request-source tests. No new production abstraction, live-provider runs, or
terminal tests are needed.

### R1-F2 — Recovery timing documentation does not limit its promises to prompt documents

**Priority: low. Authority: defect:** the newly added
[waiting reference](claudine/docs/topics/flow-control/flow-control-reference.md)
says that Ctrl-C “ends the wait,” without restricting this to prompt
documents. It appears in a section that also explains container retries.
A sequence author can therefore reasonably apply it to the documented
container `retry`, where it is false. The spec's boundary explicitly keeps
container retry behavior unchanged apart from delay validation; the repair
is to narrow the documentation, not extend cancellation support.

**Verified input:** a one-task sequence runs a fake Claude that exits 7. Its
`failure` handler writes a marker and requests
`retry: { max_attempts: 1, delay: "1.5s" }`. After the marker appeared and the
wait began, I sent SIGINT. The command exited 130 with one provider launch,
but took **1.486 seconds after the interrupt**: it slept through the delay.
Claudine CLI's
[container retry implementation](claudine/cli/src/commands/wrap/sequence/container.rs)
uses `std::thread::sleep`, as the implementation log correctly records.

**Smallest repair:** label the reference's wait order, diagram, and
cancellation paragraph as applying to **prompt documents**, and explicitly
state that sequence/group retry waits retain their existing behavior. Check
the corresponding new re-entry paragraph in
[Darkmatter's lifecycle guide](darkmatter/docs/topics/lifecycle/error-handling.md)
and the caller skill's “Waiting before the next attempt” paragraph for the
same scope ambiguity. The main `resume` guide already discusses a provider
session, which supplies that context. Republish the caller skill if edited.

## Requirement verification

| Requirement | Strongest relevant evidence | Review result |
| --- | --- | --- |
| Permission mode, grants, supported settings, refusals, forwarded arguments | L1 final-launch and spawned fake-provider tests; review-only ten-provider audit | Current audited behavior correct; permanent gaps are R1-F1. |
| Claude and Codex write after resuming the same session | Opt-in real-provider tests and recorded live results | Test source checks the disk result, remembered number, two matching session banners, and the provider transcript. Log records successful Claude Code 2.1.340 and Codex CLI 0.174.0 runs. Not rerun during review. |
| Default/fixed/exponential waits, eligibility, budget, strict duration errors | L1 lifecycle evaluation, pure control tests, and injected waiter tests | No-wait default, fixed waits, 2/4/8-second exponential waits, exhaustion, missing session, unsupported provider, and invalid literal/computed delays covered. |
| Cancellation during a document recovery wait | L1 injected invocation-interrupt and parent-token tests; spawned fake-provider recovery | No new attempt or launch; cancellation cleanup once; no repeated finalize when waiting from finalize. These promises concern signals/tokens, not terminal keyboard encoding. |
| Claude overload despite process exit zero | L1 parser/summary tests and spawned fake-provider recovery | Transient network classification, requested delay, same session, wait-before-reread, and fresh retry without a session verified. Interim retry notices and ordinary prose are negative controls. |
| Sequence receives final classified task cause | L1 spawned sequence tests | Direct, inline, alias, retry, proxy, plain exit, recovered success, cancellation, loop rate limit, typed authored/preparation/launch errors, and once-only child reporting covered. |
| Editor completion and validation | L1 language-server protocol tests | Both new options, backoff values, both codes, declared/unknown detail fields, located malformed delay, and independent outer/cause narrowing verified. |
| Documentation, skills, and area validation | Source comparison and implementation log's full-suite/lint/publication evidence | Timing scope needs R1-F2. Full area suites and lint were recorded passing by the implementer; review used focused suites. |

The live tests are declared in the `real` test binary and selected by
`just test-real`; ordinary tests use compiled fake providers. No requirement
in this fix depends on rendered terminal styling or physical keyboard
encoding, so L2/L3 terminal evidence is not needed for the changed behavior.

### Input robustness

The changed configuration operands are the scalar `delay` and `backoff`.
Both directives share their validators. The default is a located refusal
with no recovery action for invalid input; the exceptions are omitted delay
→ no wait and omitted backoff → fixed. Explicit null is refused rather than
treated as absence. Constant interpolations are validated as their folded
literals; state-dependent delays validate when evaluated, while
state-dependent backoff is refused.

The shared tests cover absent, null, wrong scalar type, collection type, and
empty inputs; valid fractional/spelled-out durations; malformed, zero,
underflow, and overflow durations; both legal backoffs and invalid choices;
computed strings and computed non-strings. Retry has control and invalid
wiring cases, including malformed literal and computed delays. Markdown and
YAML entry-point tests assert location and absence of a provider launch.
The changed code reads authored operands before schema coercion. Inspection
of `Option`, defaulting, `.ok()`, and filtering sites found no new path that
silently drops a bad delay/backoff. No document loader changed, so duplicate
keys, trailing content, and YAML document syntax remain the existing loaders'
responsibility.

### Checks run for this review

- Claudine focused slice: **63 passed**, covering resume assembly/delivery,
  CLI settings, overload recovery, sequence causes, wait dispatch, and both
  document entry points. Slowest test: 2.656 s on Linux.
- Darkmatter/DMLS focused slice: **23 passed**, covering duration facts,
  control arithmetic, cancellation accounting, option completion, refusal
  diagnostics, and independent cause narrowing. Slowest: 2.666 s on Linux.
- Claudine shared validator and Claude summary slice: **17 passed**.
  Slowest: 0.076 s on Linux.
- Review-only provider audit: **10 passed**, one per provider, covering both
  request states through both plan paths. Slowest: 0.021 s. Temporary test
  changes were restored; the missing permanent checks remain R1-F1.
- Direct CLI probes: fractional wall-clock timeout and sequence retry-wait
  cancellation, with isolated homes/workspaces and fake providers.
- `just check-tier-coverage claudine darkmatter`: no stranded tests.
- `git diff --check`: clean.

### Reported slow tests

No test measured by this review reached five seconds on Linux. Other-host
measurements below are carried from the implementation log, not treated as
fresh Linux failures or readiness findings.

| Test or reported group | OS and package-run time | Alone / after recorded work | Recorded work and limits |
| --- | --- | --- | --- |
| `recovery_delay_entry_points::a_yaml_sequence_retry_delay_prepares_and_a_zero_one_is_located` (replaced) | Windows 6.47 s; WSL2 10.08 s | Original alone on Windows 3.88 s. Split tests alone: Windows 2.22/2.33 s; WSL2 2.21/2.18 s; Linux approximately 1.1 s each in implementation record. | Split into `a_yaml_sequence_retry_delay_prepares` and `a_yaml_sequence_zero_retry_delay_is_located`, preserving assertions. Full other-host package runs were not remeasured afterward. Both pass under five seconds in this review's Linux slice. |
| `sequence_task_causes::a_direct_task_timeout_reaches_the_sequence_as_the_cause` | Windows 5.20 s | Windows alone 3.54 s; this review's Linux slice 2.235 s | Record described an analysis attempt, with no code change. Its claim that fractional timeouts cannot shorten the test was false and has been corrected. No Windows after-change measurement exists. This other-host record does not create a finding. |
| Other tests reported in Phase 3 | Windows: 889 CLI, 3 Darkmatter, 9 DMLS tests; WSL2: 1,207 CLI and 8 Claudine tests | Maximum reported 11.0 s on Windows, 16.4 s on WSL2; individual alone/after measurements absent | Record attributes contention to concurrent package runs and says the changed tests were absent from those slow records. No optimization attempts recorded for these groups. |
| Other tests reported in Phase 4 | Windows: 943 CLI tests; WSL2: 1,260 CLI tests | Individual alone/after measurements absent | Predominantly `dry_run_task_turn_writes`, `dry_run_initialized_files`, `dry_run_body_mode`, `dry_run_later_state`, `dry_run_root_probe`, `dry_run_body_sections`, `dry_run_schema_key_occurrences`, and `research_sequence_artifacts`; unrelated tests were not optimized. The aggregate source does not enumerate every test name, so this review cannot supply missing individual measurements. |

## Implementation decisions (informational)

These choices need no human ruling or post-cycle author review. They either
implement the spec's provider-specific contract, preserve an explicit
boundary, or are inexpensive internal choices. The documentation exception
below is an ordinary repair, not a decision reserved for the author.

1. Constant interpolation is treated as the literal it produces for both
   parameters. State-dependent backoff stays invalid. This is compatible
   with the spec; the stronger expression-backoff wording is in the plan.
2. The duration event inherits its parent's detail fields and declares
   unused fields through `detail-usage` plus a producer contract, preserving
   the catalog's inheritance rules and subtype matching.
3. Computed non-string delays use the existing invalid-value family;
   malformed duration strings use its duration child. Literal numbers and
   booleans use the existing argument-value check; null/collections retain
   the existing invalid-type refusal. Units remain mandatory.
4. Duration detail carries the authored property path and event, without a
   redundant action field. The path already names the action.
5. Darkmatter tracks resume counts without adding them to progress text.
   Showing that internal counter is not a spec requirement.
6. Exponential arithmetic saturates at `Duration::MAX` as previously
   documented; a zero base remains zero.
7. Unsupported-setting detection occurs inside launch construction and is
   translated to the registered refusal before spawning. Compatibility
   checking still takes precedence.
8. Both resume refusal variants restore inline edits before cleanup,
   matching the launch-failure path.
9. Goose restores its saved model instead of receiving a repeated model
   option; Pi keeps its existing omission of print flags. Claude retention
   reads forwarded snapshot/bare options. Cloud/background retention
   exceptions were not separately modeled; the wrapper's reviewed recovery
   path uses local sessions, and no reachable lost-setting case was found.
10. The forwarded tail is removed at its two valid recorded positions, with
    the existing whole-argv fallback for a broken recording. Production
    launch stages preserve that contiguous-tail invariant.
11. Codex's previously incomplete sandbox option now includes
    `workspace-write`, consistent with the existing write-grant mode.
12. Content-less Claude assistant error frames now fail consistently for
    every error kind, and recognizable terminal 529 text selects overload
    classification even when another generic error kind was supplied.
13. DMLS publishes parser duration refusals without repeating other schema
    diagnostics. The parser's first-error behavior means it reports only
    the first invalid delay; collecting every refusal is deferred.
14. Exit 130 and interrupted occurrences suppress failed-exit causes. A
    proxy's final document supplies the result; a final plain exit does not
    inherit the source document's obsolete classified failure.
15. Document retry waits share resume's cancellable waiter while keeping
    their existing calculation and placement. Container retry sleeps stay
    unchanged, as the spec requires; their documentation scope needs R1-F2.
16. Test waiters use a thread-local unit-test hook and a request-snapshot
    process hook behind `test-fixtures`, avoiding dispatcher signature churn.
17. Resume refusals retain the existing cleanup-only failure route. The
    enclosing container supplies the documented retry example; the refused
    document does not recover itself. Existing misleading examples were
    removed rather than changing refusal semantics.
18. Live checks use an authored missing-output error to trigger resume
    instead of a timed wait. They remove ambient `MODEL`, pin Claude's
    model, and use Codex's configured default, while checking the write and
    session continuity required by the spec.
19. The provider-free overload fixture uses valid `2 min` instead of the
    plan's malformed `2 mins`. Existing zero-delay retry fixtures omit the
    operand, preserving immediate retry under the new positive-value rule.
20. The slow YAML entry-point test was split without dropping assertions.
    Other-host full-run remeasurement was deferred and is reported above.
21. Timeout causes still omit a session ID when their existing producer
    omits it. This change forwards the available occurrence instead of
    expanding that producer's contract.
22. Repairs to unrelated installed caller-skill links and broad remediation
    of other-host slow suites were not folded into this fix. The timeout
    optimization rationale was corrected in the record as described below.
23. Shipped prompts and sequences were deliberately left unchanged. Moving
    individual prompts to resume and deciding whether whole sequences are
    safe to replay remain the later work explicitly excluded by the spec.
    Earlier phase deferrals of live checks, docs, and validation were
    completed in Phase 4 rather than left outstanding.

## Implementation record corrections

The implementation log was corrected in place, with dated verification
notes, for two false statements:

- One second is not the smallest supported timeout. A built CLI run with
  `timeout: 0.2s` and a 0.05-second watchdog interval recorded the expected
  wall-clock timeout and finished in 0.63 s on Linux. The record now
  distinguishes analysis from an implemented speed improvement and leaves
  the Windows timing unchanged.
- The documentation did not consistently restrict its wait promises to
  prompt documents, contrary to the decision record's claim. The sequence
  SIGINT probe confirmed the existing delayed cancellation. The corrected
  record states the intended scope; the documentation repair is R1-F2.

These record corrections are not additional findings. The spec and its
frontmatter were not edited. Implementation is ready for the two unblocked
repairs above; no human rulings are pending.

## Repair

> **started at:** 2026-12-09T11:26:24-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Permanent resume permission tests omit required provider cases. Class: a provider's resumed launch has no permanent test asserting the provider-specific bypass setting both when the opener applied it and when it ran with ordinary permissions. Sweep: every provider with a `resume_settings` profile (`grep -ln resume_settings claudine/cli/src/commands/wrap/profile/*.rs`: 10 providers) checked against the `resume_delivery.rs` rows. | fixed | All 10 child rows closed (7 fixed, 3 clean). 7 tests added to `resume_delivery.rs`, each over both the recorded and replayed plans through `build_harness_launch`; asserts the provider-specific bypass setting, not only `YOLO`. `just test-slice 'test(/resume_delivery::/)'`: 19 passed. Kimi mutation confirmed the new tests detect a dropped resume bypass. The new `Provider::` test references moved the committed `claudine/docs/providers/dispatch-inventory.json` counts (2047 → 2054 sites); regenerated with `CLAUDINE_UPDATE_INVENTORY=1`, diff limited to `resume_delivery.rs` entries. |
| R1-F1.1 | Claude: bypass and ordinary final-launch cases | clean | Existing `claude_resume_keeps_an_applied_bypass`, `claude_resume_keeps_ordinary_permissions`, and the CLI/frontmatter request-source end-to-end tests cover both states at `build_harness_launch`; passed in the `resume_delivery::` slice (19/19). |
| R1-F1.2 | Codex: ordinary launch resumes without `--dangerously-bypass-approvals-and-sandbox` | fixed | Added `codex_resume_keeps_ordinary_permissions` in `claudine/cli/src/commands/wrap/launch_plan/tests/resume_delivery.rs`: asserts `YOLO=false` and no `--dangerously-bypass-approvals-and-sandbox` on fresh and resumed args, recorded and replayed plans. Bypass row `codex_resume_keeps_bypass_and_output_after_the_selector` kept. |
| R1-F1.3 | Gemini: bypass resumes with `--approval-mode yolo`; ordinary resumes without it | fixed | Added `gemini_resume_follows_the_opener_permissions` (shared helper `assert_argument_bypass_follows_the_opener`): `yolo: true` → `--approval-mode yolo` exactly once on fresh and resumed launch; `yolo: false` → zero occurrences; both plan paths. |
| R1-F1.4 | Qwen: bypass resumes with `--yolo`; ordinary resumes without it | fixed | Added `qwen_resume_follows_the_opener_permissions` (`--yolo` once with bypass, absent without; both plan paths). |
| R1-F1.5 | Kimi: bypass resumes with `--yolo`; ordinary resumes without it | fixed | Added `kimi_resume_follows_the_opener_permissions` (`--yolo` once/absent; both plan paths). Load-bearing check: deleting Kimi's `ResumeOption::switch("--yolo", …)` made it fail at the resumed-args assertion; source restored (no diff in `kimi.rs`). |
| R1-F1.6 | Goose: bypass resumes with `GOOSE_MODE=auto`; ordinary direct launch injects no `GOOSE_MODE` | fixed | Added `goose_resume_follows_the_opener_permissions`: `yolo: true` → `GOOSE_MODE=auto` on fresh and resumed env; ordinary direct launch → no `GOOSE_MODE` on either; resumed env equals fresh env; both plan paths. Existing inline write-grant row kept. |
| R1-F1.7 | OpenCode: ordinary non-interactive launch resumes without `--dangerously-skip-permissions`; existing mode cases kept | fixed | Added `opencode_resume_keeps_ordinary_non_interactive_permissions` (ordinary `run` opener: no `--dangerously-skip-permissions` fresh or resumed). `opencode_and_kilo_resume_follow_the_mode_specific_bypass` kept for both mode cases. |
| R1-F1.8 | Kilo: bypass, ordinary, and interactive-suppression cases | clean | Existing `opencode_and_kilo_resume_follow_the_mode_specific_bypass` (bypass + interactive suppression) and `kilo_resume_keeps_auto_without_bypass` (ordinary) pass. |
| R1-F1.9 | Pi: unapplied bypass request stays unapplied | clean | Existing `pi_resume_keeps_an_unapplied_bypass_request_unapplied` passes; Pi's profile declares no bypass, so ordinary and requested launches are identical in permission terms. |
| R1-F1.10 | Antigravity: bypass resumes with `--dangerously-skip-permissions`; ordinary resumes without it | fixed | Added `antigravity_resume_follows_the_opener_permissions` (`--dangerously-skip-permissions` once/absent; both plan paths). |
| R1-F2 | Recovery timing documentation does not limit its promises to prompt documents. Class: a passage describing the cancellable recovery wait (eligibility check, re-read, Ctrl-C ends the wait) is not scoped to prompt documents, so it reads as applying to a sequence or group `retry`, whose wait is an uncancellable sleep. Sweep: `grep -n -i "ctrl-c\|before the next attempt\|cancel.*wait\|delay"` over the changed docs and skills (flow-control, flow-control-reference, sequences, composition, lifecycle, error-handling, use-claudine skill files, README, repo skill). | fixed | All 6 child rows closed (5 fixed, 1 clean). Wording is limited to documented, observed behavior: container `retry` calls `std::thread::sleep` (`claudine/cli/src/commands/wrap/sequence/container.rs`), the only container retry site (`grep -rn "Decision::Retry"`: 1), and the review's SIGINT probe showed exit 130 with no second launch. No runtime change, per the spec's retry boundary. `just publish-skills` run in `claudine/`. |
| R1-F2.1 | `claudine/docs/topics/flow-control/flow-control-reference.md` "Waiting before the next attempt": order, diagram, and cancellation paragraph scoped to prompt documents; container retry wait stated | fixed | Section now opens by scoping itself to prompt documents; diagram entry node reads "prompt document: …"; cancellation paragraph starts "In a prompt document"; new closing paragraph states a sequence/group `retry` sleeps through `delay`, Ctrl-C takes effect when it ends, exit 130, no new attempt (matches the review's SIGINT probe and `container.rs` `std::thread::sleep`). |
| R1-F2.2 | `claudine/docs/use-skills/use-claudine/lifecycle.md` "Waiting before the next attempt" paragraph scoped to prompt documents | fixed | Order and Ctrl-C sentences prefixed "In a prompt document"; added the sequence/group sleep behavior. `just publish-skills` in `claudine/` republished `use-claudine`; installed `lifecycle.md` contains the new text. |
| R1-F2.3 | `darkmatter/docs/topics/lifecycle/error-handling.md` "Re-entry" wait paragraph | fixed | The page links to Claudine containers next to this paragraph, so the bullet now starts "In a document" and the closing pointer states a Claudine sequence or group `retry` has its own wait that cancellation does not end early. |
| R1-F2.4 | `claudine/docs/topics/flow-control/sequences.md` container retry with `delay` example: states how the container wait behaves | fixed | Added "A container retry's wait cannot be interrupted" paragraph after the replay warning, linking to the reference's prompt-document wait. |
| R1-F2.5 | `claudine/docs/use-skills/use-claudine/sequences.md` container retry example | fixed | Added one sentence on the container sleep after the container retry example; republished (installed `sequences.md` line 171 shows it). |
| R1-F2.6 | `claudine/docs/topics/flow-control/flow-control.md` overload example link to the wait order (resume context) | clean | The sentence sits under the prompt-document `resume` overload example and links to the reference section, which is now scoped; no container claim made. |

> **inventory complete:** 18 rows

### Outcome

**Complete.** Elapsed: about 23 minutes (11:26 to 11:49 PT, 2026-12-09).

- Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0
  unresolved + 0 disputed.
- Open findings: none.
- Cross-OS check: not required. The change adds unit tests that compare
  argument and environment values (no paths or line endings), plus docs; it
  touches no path handling, process spawning, terminal output, or `#[cfg]`
  code, and its blast radius is `claudine-cli` test code only.
- Final verification on Linux:
        - `just test` in `claudine/`: 17,705 passed, 0 failed, none at or
          above 5 s. An earlier run failed six `completion_delayed::` tests
          because `just lint` rebuilt `target/debug/claudine` without
          `test-fixtures` during the run; all six passed alone, and the
          final run was made with nothing else building.
        - `just test` in `darkmatter/`: 20,209 passed, 0 failed, none slow.
        - `just lint` in `claudine/` and `darkmatter/`: clean.
        - `just check-tier-coverage claudine darkmatter`: no stranded tests.
        - `git diff --check`: clean.
