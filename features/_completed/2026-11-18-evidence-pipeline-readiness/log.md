---
implementation_1: "2026-11-20T12:49:13-08:00"
implementation_2: "2026-11-20T13:42:25-08:00"
---

# Review Fix Log

## Implementation of Review Findings #1

> **started at:** 2026-11-20T12:49:13-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-18-evidence-pipeline-readiness/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- review `implemented` confirmed `false` before repairs began

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Cold CLI startup exceeds the L1 test budget | fixed | Every child verified. The full `just test` gave 12681 passed, none ≥ 5.0 s; both reproduction commands gave 0 slow |
| R1-F1.1 | `implementation_phase_cli::hidden_helper_round_trips_…` ≤ 5 s in normal quiet-host run | fixed | Cause: macOS first-exec signature check on the re-created 397 MB debug binary (~4 s, before `main`), now paid once by the `claudine-first-exec` nextest setup script. 0.193 s alone; 0.574 s in narrowed `just test` (load 17.05); final narrowed `just test` 20 passed, 0 slow |
| R1-F1.2 | `implementation_phase::implementation_phase_denied_preflight_…` ≤ 5 s alone | fixed | Same cause. 5.260 s and 5.222 s before; 1.066 s alone after; 1.719 s in the final `just test-prompts` (load 9.66) |
| R1-F1.3–F1.8 | Six driver cases cleared under the loaded allowance; must not regress | fixed | All 1.6–4.0 s in module runs after the fix (the subagent's per-test table), and 0 slow in the final `test-prompts` run |
| R1-F1.9 | `implementation_phase_recomposes_after_interrupted_signed_advance` | fixed | Still 4.8–5.6 s after the signing fix. Root cause in production: the shipped driver ran one wasted loop pass after a recompose. `loop.until` now also checks the plan on disk; frozen fixtures and hashes updated; regression assertion added. 3.36–3.47 s alone; 4.369 s in the final `test-prompts` |
| R1-F1.S | Sibling sweep: every `CliProcessFixture` spawn of the binary, the helper fixture, the Goose delivery tests, and fixed 5 s constants in claudine | clean | The setup script works on the binary, so every claudine-cli spawn benefits. No fixed deadline is on these paths (`DISCOVERY_DEADLINE`, `CORRELATION_WINDOW` and others were checked). Goose tests 0.018 s |
| R1-F2   | Required driver input-refusal tests are missing | fixed | Both required driver cases added and passing; no runtime defect found |
| R1-F2.1 | Driver: malformed existing log → located diagnostic, zero launches, unchanged phase/HEAD/index | fixed | `implementation_phase_malformed_log_fails_before_launch` (duplicate key): diagnostic names the log path and the key; 0 launches; log byte-identical; phase 1; no journal; HEAD and index unchanged. 1.038 s |
| R1-F2.2 | Driver: invalid explicit plan phase → located diagnostic, zero launches, no advance | fixed | `implementation_phase_quoted_plan_phase_fails_before_launch` (`phase: '1'`): `…/plan.md: phase must be a positive integer`; 0 launches; plan byte-identical; no log or journal; HEAD and index unchanged. 1.922 s |
| R1-F2.3 | Helper in-process loader matrix retained | clean | Unchanged; passes in narrowed and full `just test` |
| R1-F2.4 | Direct helper CLI tests retained | clean | Unchanged; 3 tests pass, 0.12–0.57 s |
| R1-F2.5 | Driver/proxy positive controls; proxy sweep (router `plan=`, `implement-feature.md` `spec=`, custom `log=`) | clean | All 14 earlier driver tests pass. A temporary probe showed every proxy route refuses both inputs with the same diagnostics and no launch, because the proxies only forward `plan`/`spec`/`log` to the same driver and helper `begin` |
| U-1     | Not part of this review: `review_fix_rehearsal` (3 tests) fails in the full opt-in `just test-prompts` | pre-existing, unrelated | The tests expect a "follow-up pass" that the committed `just/review.just` does not implement. No input they stage (`just/review.just`, `implement-suggestions.md`, `feature-review.md`) was changed in this working tree |

### Progress

- starting the work on 'R1-F1 Cold CLI startup exceeds the L1 test budget' at 12:53:00
        - defect class: a process test waits on a fixed delay or one-time startup cost in the CLI or fixture setup, so a single test passes its behavior assertions but exceeds the 5 s L1 budget
        - orchestrator reproduction: `implementation_phase_denied_preflight_starts_neither_helper_nor_provider` measured alone, twice back to back, after a full build: 5.260 s and 5.222 s (load 31.6 while measuring). A warm repeat is just as slow, so the cost is not only first-exec signing; a fixed ~5 s wait is suspected
        - subagent 1 (R1-F1 diagnosis) reported:
                - root cause: every Cargo command re-creates the 397 MB `target/debug/claudine`, and macOS verifies a new file's code signature on its first exec, before `main` (about 4.0 s). The first claudine-cli test to spawn the binary paid it. The denied-preflight compose is 0.9–1.1 s of real work. Temporary timestamps showed spawn at …144.33 s and `main` at …148.99 s; the second spawn of the same file took 0.02 s; the inode changed across a no-op `cargo nextest run`
                - ruled out: environment variables, stdin and pipes, `GIT_TRACE2_EVENT`, fixture-home first-run state, and the fixed 5 s constants in claudine (`DISCOVERY_DEADLINE`, `CORRELATION_WINDOW`, …), none of which is on these paths
                - repair: macOS-only nextest setup script `claudine-first-exec` in `.config/nextest.toml`, filtered to `package(claudine-cli)`. It execs the binary once before any test runs, and does nothing if the binary is missing. The `os` skill (`.claude/skills/os/macos.md`) records the fact and the remedy
                - after the fix: helper round trip 0.193 s alone and 0.574 s through narrowed `just test` (load 17.05; 20 passed, 0 SLOW). Denied preflight 1.066 s alone and 1.558 s through `just test-prompts`
                - still slow: `implementation_phase_recomposes_after_interrupted_signed_advance`, at 5.593 s through `just test-prompts` (load 10.24; 1 SLOW) and 4.81–5.16 s alone. It is CPU-bound composition with no waiting
        - orchestrator check: the recomposes test alone took 4.797, 4.974 and 4.834 s (load 7.65 → 21.23), while `spec_router_opens_the_default_log` (router plus one launch) took about 1.6 s. The gap of about 3 s needs a cause; work continues
        - subagent 2 (recompose test) reported:
                - segment timing: test setup 0.58 s; router compose 4.19 s against 1.45 s for the spec-router baseline
                - root cause (production): after a recompose, the shipped driver's loop counter (frontmatter `phase`) was not updated by the branch's runtime `set`, so after the recomposed final phase the loop ran one more pass (`prepare_direct` 655 ms, materialize 571 ms, and a `begin` spawn) just to print "already implemented". Every user resuming an interrupted advance paid this
                - repair: `loop.until` in `prompts/_implement/implement-plan.md` also stops when the plan on disk records `phase > total_phases`; the drifted comment above the recompose `set` was corrected; both frozen route fixtures were updated and `shipped-hashes.json` refreshed
                - after: 3.431, 3.472 and 3.364 s alone (load 5.5–10.7); `BISCUIT_TEST_NARROW='test(implementation_phase)' just test-prompts` gave 14 passed, 0 SLOW (load 9.3); shipped prompt drift and contract gave 34 passed, 0 SLOW; `compose_initialize_acceptance` gave 24 passed; L2 `level2_lifecycle_shipped_implement` passed (4.8 s and 4.9 s); `just lint` exit 0
        - orchestrator: added a regression assertion to `implementation_phase_recomposes_after_interrupted_signed_advance` that the run prints no "already implemented" (no extra pass)
- work completed for 'R1-F1 Cold CLI startup exceeds the L1 test budget' at 13:16:00 (the area-wide gate runs during reconciliation)
- starting the work on 'R1-F2 Required driver input-refusal tests are missing' at 13:16:30
        - defect class: required rejection coverage stops at an inner component's boundary, so the outer entry point that reads persisted input before launching work is never shown to refuse that input and launch nothing
        - subagent 3 (R1-F2) reported:
                - R1-F2.1: new test `implementation_phase_malformed_log_fails_before_launch` (log with a duplicate `message_to_agent` key). The driver refuses during body composition, before the helper or provider runs: `markdown_body_empty(): … failed to parse "…/feature with spaces/implementation-log.md": Failed to parse frontmatter in unknown: duplicate entry with key "message_to_agent"`. Asserted: failure, path and key in the output, 0 launches, no journal, log byte-identical, plan phase 1, HEAD and index unchanged. 0.58 s alone
                - R1-F2.2: new test `implementation_phase_quoted_plan_phase_fails_before_launch` (`phase: '1'`). The helper's `begin` refuses: `…/feature with spaces/plan.md: phase must be a positive integer`. Asserted: failure, located diagnostic, 0 launches, no journal, plan byte-identical, no log created (no attempt opened), HEAD and index unchanged. 1.16 s alone
                - no runtime defect found; no production or prompt change was needed
                - proxy sweep (temporary throwaway test, removed afterwards): the router with `plan=`, `implement-feature.md` with `spec=`, and a custom `log=` through both all refused with the same diagnostics and launched nothing. The proxies only forward `plan`/`spec`/`log` through `proxy.with`, so they reach the same driver composition and helper `begin`
                - `BISCUIT_TEST_NARROW='test(implementation_phase)' just test-prompts`: 16 passed, none at or above 5.0 s. `BISCUIT_TEST_NARROW='test(implementation_phase)' just test`: 18 passed, none slow. `just lint`: clean
        - orchestrator review: both tests read correctly, use one edit per case on the valid fixture, and keep the R1-F1 regression assertion
- work completed for 'R1-F2 Required driver input-refusal tests are missing' at 13:26:30
- reconciliation (orchestrator) at 13:36:53:
        - inspected the combined diff: `.config/nextest.toml` (macOS-only setup script), `.claude/skills/os/macos.md`, the `loop.until` in the shipped driver plus both frozen copies and `shipped-hashes.json`, and the test file (two new tests, one new assertion, no leftover instrumentation)
        - the cross-OS check was skipped deliberately: the setup script is limited to macOS hosts, and the loop change is a platform-neutral expression covered by the drift and contract tests

### Completion Report

- **outcome:** complete. Elapsed time is about 48 minutes (12:49:13 → 13:37)
- **parent findings:** total 2 = fixed 2 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- **verified repairs:**
        - R1-F1: the cold-start cost was macOS signature verification on the first exec of the re-created debug `claudine` binary. A nextest setup script now pays it once before the tests run. The one test that stayed over budget exposed a wasted extra loop pass in the shipped driver after a recompose; that is fixed in the prompt, with a regression assertion
        - R1-F2: added the two required driver-level refusal tests (malformed log, quoted plan phase). Both refuse before launch with located diagnostics and leave state unchanged; every proxy route was checked
- **open finding IDs:** none
- **unrelated failure:** `review_fix_rehearsal` (3 tests, opt-in prompts target) fails because the committed `just/review.just` lacks the "follow-up pass" the tests expect. This predates this cycle and depends on nothing it changed (ledger row U-1)
- **changed files:**
        - `.config/nextest.toml` (R1-F1)
        - `.claude/skills/os/macos.md` (R1-F1, OS fact)
        - `prompts/_implement/implement-plan.md` (R1-F1.9)
        - `claudine/cli/tests/fixtures/shipped_implement_route/_implement/implement-plan.md`, `claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/_implement/implement-plan.md`, `claudine/cli/tests/fixtures/shipped_implement_route/shipped-hashes.json` (R1-F1.9)
        - `claudine/cli/tests/prompts/implementation_phase.rs` (R1-F1.9 assertion; R1-F2.1 and R1-F2.2 tests)
- **final verification (orchestrator):**
        - `just test` in `claudine`: 12681 passed, 15 skipped, "none at or above 5.0s" (load 16.98 at the end) → R1-F1, R1-F2.3, R1-F2.4
        - `just lint` in `claudine`: exit 0
        - `just check-tier-coverage claudine`: Stranded (0)
        - `BISCUIT_TEST_NARROW='test(implementation_phase) | test(goose_long_headless) | test(goose_headless_resume)' just test`: 20 passed, none ≥ 5.0 s → R1-F1.1
        - `BISCUIT_TEST_NARROW='test(implementation_phase)' just test-prompts`: 16 passed, none ≥ 5.0 s; recomposes 4.369 s, denied preflight 1.719 s → R1-F1.2–F1.9, R1-F2.1, R1-F2.2, R1-F2.5
        - `BISCUIT_TEST_NARROW='not test(review_fix_rehearsal)' just test-prompts`: 95 passed, none ≥ 5.0 s (includes the shipped prompt drift, contract and hash tests)
        - full `just test-prompts`: 3 failures, all `review_fix_rehearsal` (U-1, unrelated)

## Implementation of Review Findings #2

> **started at:** 2026-11-20T13:42:25-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-18-evidence-pipeline-readiness/review-2.md'
- this is iteration 2 of the review-to-implement cycle
- review `implemented` confirmed `false` before repairs began
- the single finding is a four-test edit in one file, so the orchestrator made the repair directly instead of delegating it to a subagent; nothing ran in parallel

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R2-F1   | Review-loop tests still require removed follow-up behavior | fixed | Every child row is fixed or clean. `BISCUIT_TEST_NARROW='test(review_fix_rehearsal)' just test-prompts`: 4 passed, 0 slow. Full `just test-prompts`: 99 passed, 0 slow. A slow test found during the repair was fixed with a test-profile `opt-level` for `markdown` |
| R2-F1.1 | `a_ready_review_gets_one_follow_up_pass…`: finding-free ready review terminates; no-op rerun | fixed | Renamed to `a_ready_review_ends_the_cycle_and_a_rerun_launches_nothing`. Trail `[review]`, review 1 not repaired; rerun exits 0 with "nothing to do" and an unchanged trail. 1.8–2.4 s |
| R2-F1.2 | `a_not_ready_review_is_repaired_and_the_ready_one_gets_its_follow_up_pass`: not-ready → repair → finding-free ready review terminates | fixed | Renamed to `a_not_ready_review_is_repaired_and_the_next_ready_review_ends_the_cycle`. Trail `[review, repair, review]`; the full-repair prompt branch was used; review 2 is ready and unrepaired. 3.72 s in the module run after the `markdown` optimization; it was 5.21 s before it |
| R2-F1.3 | `a_rerun_on_a_ready_spec_runs_its_open_follow_up_pass`: ready spec rerun prints "nothing to do", zero launches | fixed | Renamed to `a_rerun_on_a_completed_spec_launches_nothing`. The ready review has no findings and no legacy observations. Empty trail, exit 0, "already … nothing to do". 0.2–0.4 s |
| R2-F1.4 | `a_ready_review_with_nothing_open_launches_no_repair` positive control retained | fixed | Merged into the .1 test, which ran the same scenario once .1's stale finding was removed. Its `[review]` assertion is the first half of that test. Decision: merge instead of keeping two identical rehearsals, saving about 2 s of launches |
| R2-F1.5 | `Review` constructor / `write_review`: cannot express a ready review with findings | fixed | `Review::ready()` takes no arguments and writes `findings: []`. `not_ready` asserts it has at least one finding. `observations` is removed. `stub_entrypoint` passes (0.02 s) |
| R2-F1.6 | `just/review.just` startup readiness check preserved | clean | Unchanged. Exercised by .3 and by the rerun in .1 |
| R2-F1.7 | `just/review.just` post-review readiness check preserved | clean | Unchanged. Exercised by .1 (zero repair cycles) and .2 (one repair cycle) |
| R2-F1.8 | Discovered: the corrected .2 route was slow (5.21 s in the full prompt run) | fixed | Cause: unoptimized `markdown` (markdown-rs) tokenizer in each `claudine compose`. Root `Cargo.toml` now has `[profile.test.package.markdown] opt-level = 3`. Compose went from 0.76 s to 0.51 s and the test from 4.3–5.2 s to 3.7 s |

### Progress

- starting the work on 'R2-F1 review-loop tests still require removed follow-up behavior' at 13:43:10
        - defect class: test fixtures and expected launch sequences encode a retired review lifecycle (a repair pass after a ready review), so correct stop-on-ready behavior fails the suite
        - sweep: only `claudine/cli/tests/prompts/review_fix_rehearsal.rs` runs `just/review.just` (searched `claudine/cli/tests`, `claudine/lib/tests`, `scripts`, `tools`, `just`). Other "follow-up" hits in `claudine/cli/tests` are provider resume follow-ups in the L2 lifecycle tests and are not about the review lifecycle. No other fixture writes `ready: true` together with findings
        - `Review` now holds only `ready` and `findings`. `Review::ready()` takes no arguments and always writes an empty `findings` list; `Review::not_ready` requires at least one finding. The retired `observations` field is gone from the struct and from `write_review`, so the contradictory fixtures in .1 and .2 can no longer be written
        - R2-F1.1 and R2-F1.4: the two ready-review tests ran the same scenario once the stale finding was removed, so they are now one test, `a_ready_review_ends_the_cycle_and_a_rerun_launches_nothing`. It checks the trail is `[review]`, the output says "production ready", review 1 is still `implemented: false`, and a rerun exits 0 with "nothing to do" and launches nothing. This keeps the positive control (.4) and adds the rerun check that .1 asked for
        - R2-F1.2: `a_not_ready_review_is_repaired_and_the_next_ready_review_ends_the_cycle` gives the trail `[review, repair, review]`. Prompt 2 is the full repair (`### Inventory before implementation`), review 1 is marked implemented, and review 2 is ready and unrepaired
        - R2-F1.3: `a_rerun_on_a_completed_spec_launches_nothing` uses a finding-free ready review 1 and `completed: true`. The trail is empty, the exit code is 0, and the output says "already … nothing to do"
        - slow-test defect found during the repair: the corrected R2-F1.2 route makes three real `claudine compose` launches. It took 4.3–4.4 s alone and 4.3–5.7 s in module runs, and 5.212 s in the full `just test-prompts` run (load 11.5 on 10 cores), which is red
                - cause: a debug `claudine compose` of the shipped review or repair prompt took 0.76 s (0.86 s CPU), against 0.16 s for a one-line document. Bisecting the prompt showed the cost grows with content size. `sample` on a large composed document put most of the time in the `markdown` crate (markdown-rs) tokenizer, unoptimized
                - fix: added `[profile.test.package.markdown] opt-level = 3` to the root `Cargo.toml`, following the existing test-profile overrides for `jsonschema`, `simplified-schema`, `merman` and others. After it, the compose took 0.51 s and the test took 3.72 s in the module run. In the full prompt target the module had 0 slow tests
                - what is left in compose is spread across darkmatter's `is_in_code_region`, pulldown-cmark and htmlize, with no single hotspot. This repair does not chase it further
        - R2-F1.6 and R2-F1.7: `just/review.just` is unchanged. Its startup check (`review_ready == true || completed == true` → "nothing to do") and its post-review `ready == true` exit are exercised by .3 and by .1/.2
- work completed for 'R2-F1 review-loop tests still require removed follow-up behavior' at 13:58:40

### Completion Report

- **outcome:** complete. Elapsed time is about 28 minutes (13:42:25 → 14:10)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- child rows: 8. Fixed: .1, .2, .3, .4, .5 and the discovered .8. Clean: .6, .7
- verified repairs:
        - R2-F1: the review/fix rehearsal now asserts the current stop-on-ready lifecycle. It covers a ready review ending the cycle, a no-op rerun, not-ready → full repair → ready review ending the cycle, and a rerun on a completed spec launching nothing. The `Review` stand-in can no longer write a ready review that has findings
        - R2-F1.8: the composition cost behind the slow rehearsal is fixed at the build-profile level, following the repo's existing test-profile overrides
- open findings: none
- changed files:
        - `claudine/cli/tests/prompts/review_fix_rehearsal.rs` (R2-F1.1–.5)
        - `Cargo.toml` (root; R2-F1.8)
        - `just/review.just` is unchanged (R2-F1.6, R2-F1.7)
- final verification, run from `claudine` unless noted:
        - `BISCUIT_TEST_NARROW='test(review_fix_rehearsal)' just test-prompts`: 4 passed, 0 slow (R2-F1)
        - `just test-prompts`, run `4b43c6dd-c7e7-49ba-a4e2-3c649ace1d7b`: 99 passed, 0 slow (R2-F1, R2-F1.8)
        - `just lint`: exit 0
        - root `just check-tier-coverage claudine`: passed, 0 stranded
        - `just test`, run `e3519c59-a0ea-47ae-bcbb-3427e1d94a0c`: 12681 passed, 15 skipped; load rose from 9.6 to 16.2 on 10 cores during the run. Two unrelated tests were recorded slow: `level1_provider_overlay_home::a_repo_overlay_hides_exactly_the_documented_resource_classes` at 5.590 s and `…::an_explicit_provider_root_is_the_overlay_source_and_the_selector_names_the_overlay` at 5.036 s. The host was loaded (load 15.5), so the 10 s allowance applied. Measured alone they took 3.040 s and 3.097 s, so both are cleared
- cross-OS: not run. The change touches a test-profile optimization level and an opt-in prompt test that already runs only on Unix (`std::os::unix::fs::symlink`), so it has no notable cross-OS risk
