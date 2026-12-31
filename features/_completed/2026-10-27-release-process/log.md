---
implementation_1: "2026-11-23T14:03:59-08:00"
implementation_2: "2026-11-23T14:13:59-08:00"
---

# Release process implementation log

## Implementation of Review Findings #1

> **started at:** 2026-11-23T14:03:59-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-27-release-process/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the earlier implementation record is `implementation-log.md`; this file was empty when the cycle started
- the single finding is a few-line test change, so the orchestrator made it directly rather than through a subagent

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Normal notes tests depend on the live internal prompt | fixed | every child row below verified; normal suite passes with the live prompt absent or reworded |
| R1-F1.1 | Node test `the shipped prompt asks for the required sections and a JSON reply`: live-prompt check runs only on explicit request | fixed | moved unchanged into opt-in `.github/actions/draft-release-notes/prompt.test.ts`, run only by root `just test-prompts` (informational); temp copy: live 1 pass, absent 1 fail, reworded 1 fail, normal suite 52/52 in all three |
| R1-F1.2 | Rust wrapper `release_notes_command_line`: independent of the live prompt | fixed | `prompts/release.md` removed from the shared source list; the `command line` group no longer contains the live-prompt test; wrapper passes (0.83 s) |
| R1-F1.3 | Rust wrapper `release_notes_drafting`: no live-prompt source requirement | fixed | shared source list no longer names the prompt, so the `must exist` assertion cannot fire on it; its Node group passes with the prompt absent (temp copy, 52/52); wrapper passes |
| R1-F1.4 | Rust wrapper `release_notes_reply_validation`: no live-prompt source requirement | fixed | shared source list no longer names the prompt, so the `must exist` assertion cannot fire on it; its Node group passes with the prompt absent (temp copy, 52/52); wrapper passes |
| R1-F1.5 | Rust wrapper `release_notes_input_confinement`: no live-prompt source requirement | fixed | shared source list no longer names the prompt, so the `must exist` assertion cannot fire on it; its Node group passes with the prompt absent (temp copy, 52/52); wrapper passes |
| R1-F1.6 | Rust wrapper `release_notes_report_loader`: no live-prompt source requirement | fixed | shared source list no longer names the prompt, so the `must exist` assertion cannot fire on it; its Node group passes with the prompt absent (temp copy, 52/52); wrapper passes |
| R1-F1.7 | Rust wrapper `release_notes_splice`: no live-prompt source requirement | fixed | shared source list no longer names the prompt, so the `must exist` assertion cannot fire on it; its Node group passes with the prompt absent (temp copy, 52/52); wrapper passes |
| R1-F1.8 | Adapter behavior tests using temporary-Git prompt fixtures: preserve | clean | unchanged; `draft reads the trusted prompt at H` and fallback tests still commit `prompts/release.md` into their own temp repository and pass in the normal suite (52/52) |
| R1-F1.9 | Production `trustedPrompt` / `draftNotes`: preserve | clean | `notes.ts` not edited in this cycle (the action directory is untracked, so this rests on the edit record above, not on `git diff`); covered by R1-F1.8 tests |
| R1-F1.10 | Sweep: any other test added by this feature that reads a live internal prompt | clean | `grep` of `release/`, `evidence-client/`, `tools/test-toolkit/tests`, `scripts/ci`, `.github` for `prompts`: only the two sites above read the live prompt; the Python hits are pre-existing synthetic fixtures under temp dirs |
| R1-F1.11 | Regression guard: normal suite must not resolve repository paths, and the opt-in test must have a recipe | fixed | new `notes_adapter_suite_reads_no_repository_file` asserts `notes.test.ts` has no `import.meta.url` and the root `justfile` names `prompt.test.ts`; passes |

### Progress

- starting the work on 'R1-F1: Normal notes tests depend on the live internal prompt' at 14:04:40
        - defect class: a normal-tier behavior test reads mutable internal authoring material (a live `prompts/` file) instead of fixture input, so editing or removing a draft fails unrelated tests
        - swept every test this feature added for live `prompts/` reads; only the Node assertion and the Rust shared source list matched
        - removed the live-prompt test from `notes.test.ts` (and its now-unused `dirname`/`fileURLToPath` imports)
        - added opt-in `prompt.test.ts` holding the same assertion, reading the path through `PROMPT_PATH`, and a `release notes prompt` step in root `just test-prompts`
        - decision: retained the assertion as opt-in rather than deleting it, because it checks the spec's required prompt contents (functionality, public interfaces with migration, fixes, bump) and the repository already has an informational opt-in recipe; a Node file avoids adding a Cargo `prompt-tests` feature to `test-toolkit` for a TypeScript test
        - removed `prompts/release.md` from the source list of all six Rust wrappers
        - added the regression guard test `notes_adapter_suite_reads_no_repository_file`
        - updated `docs/cicd/test-inputs.md` to name the Node opt-in test beside the Cargo `prompt-tests` convention
- work completed for 'R1-F1: Normal notes tests depend on the live internal prompt' at 14:08:30

### Completion Report

- **outcome: complete**; elapsed about 6 minutes (14:03:59 to 14:10)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 11 (9 from the review, 2 added by the sweep): 8 fixed, 3 clean (R1-F1.8, R1-F1.9, R1-F1.10)
- open findings: none
- changed files:
        - `.github/actions/draft-release-notes/notes.test.ts`: live-prompt test and unused imports removed (R1-F1.1, R1-F1.2)
        - `.github/actions/draft-release-notes/prompt.test.ts`: new opt-in live-prompt test (R1-F1.1)
        - `justfile`: `test-prompts` runs the new file (R1-F1.1, R1-F1.11)
        - `tools/test-toolkit/tests/ci_workflow_contracts.rs`: prompt removed from the wrappers' source list; guard test added (R1-F1.2 to R1-F1.7, R1-F1.11)
        - `docs/cicd/test-inputs.md`: opt-in prompt tests description (drift)
- verification:
        - `node --experimental-strip-types --test .github/actions/draft-release-notes/notes.test.ts` (Node 26.13): 52 pass, 0 fail
        - temporary copy of the action and `strict-json` with no `prompts/` directory, then with `quoted data` reworded: normal suite 52/52 both times; `prompt.test.ts` fails as intended (1 fail) both times, passes (1/1) on the live checkout
        - `BISCUIT_TEST_NARROW='test(notes_adapter) | test(release_notes)' just test test-toolkit`: 8 passed, none at or above 5 s
        - `just test test-toolkit`: 612 passed, 4 skipped, none at or above 5 s
        - `just lint` in `tools/`: passed
        - `just --dry-run test-prompts`: justfile parses
        - no cross-OS check: the change only removes a file read and moves a Node test; no path or OS-specific code changed

## Implementation of Review Findings #2

> **started at:** 2026-11-23T14:13:59-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-27-release-process/review-2.md'
- this is iteration 2 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the single low finding is a comment-and-guide correction with no behavior change, so the orchestrator made it directly rather than through a subagent

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R2-F1   | Rehearsal documentation incorrectly describes sniff-detection-cli as ineligible | fixed | Both required sites corrected; sibling sweep clean; release gates pass |
| R2-F1.1 | Rehearsal source comment says the bump includes ineligible packages and stops at `queue-cli` | fixed | `release/lib/examples/version_bump_check.rs` comment rewritten; assertion and code unchanged; `cargo check --example version_bump_check` passes |
| R2-F1.2 | Guard guide's rehearsal step says the same | fixed | `release/docs/guard.md` "Rehearse a version bump" step 2 rewritten; notes that a `sniff-detection-cli`-only bump conforms |
| R2-F1.3 | Sibling descriptions of the rehearsal's eligibility outcome | clean | `git grep` for `test-version-bumps`, `version_bump_check`, `rehears`, `not release-eligible`, `None of these packages` over `release/`, `docs/`, `.claude/skills/`: only the module `//!` doc (no eligibility claim), `release/README.md:11` and `release/docs/dependencies.md:10` (no eligibility claim), and `release/justfile` (recipe only) |
| R2-F1.4 | `implementation-log.md` statements | already fixed | Corrected by the reviewer (review-2 "Implementation record corrections"); the grep above finds no remaining statement |
| R2-F1.5 | Claim that the guard stops at `queue-cli` matches the code | clean | `release/lib/src/manifests.rs:65` returns on the first ineligible bumped member; members iterate in path order, so `queue/cli` precedes `sniff/cli`, `tree-hugger/…`, `unchained-ai/cli`; the rehearsal asserts exactly one `ineligible-package` code |

### Progress

- starting the work on 'R2-F1' at 14:14:11
        - defect class: prose describing a check's expected outcome misstates the eligibility facts the check actually depends on
        - no recurrence list in the review; no blocked findings or human-in-the-loop items
        - eligibility policy, assertion, fixture scope, and test behavior kept as the review required
- work completed for 'R2-F1' at 14:15:51

### Completion Report

- **complete**; elapsed about 3 minutes (14:13:59 to 14:17)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- open finding IDs: none
- changed files (this cycle):
        - `release/lib/examples/version_bump_check.rs` (comment only; R2-F1.1)
        - `release/docs/guard.md` (R2-F1.2)
        - `features/2026-10-27-release-process/log.md`, `review-2.md` (metadata)
- verification:
        - `just test` in `release/`: 94 passed, 0 skipped, none at or above 5 s
        - `just lint` in `release/`: exit 0
        - `cargo check --locked --offline -p release --example version_bump_check`: passes
        - `just check-tier-coverage release`: 0 stranded
        - the bumped-version rehearsal was not rerun: the change touches only a comment and prose
        - no cross-OS check: no code behavior changed
