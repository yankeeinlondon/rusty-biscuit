---
$schema: feature-review.yaml
ready: false
findings:
  - id: R12-F1
    priority: high
    description: Parallel write-back conflicts lose their preflight order
    result: fixed
  - id: R12-F2
    priority: high
    description: Darkmatter terminal report tests inherit the caller's color preference
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T15:12:05+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-12.md
previous: 2026-11-22-better-errors-and-dry-run/review-11.md
next: 2026-11-22-better-errors-and-dry-run/review-13.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-28T15:29:35+00:00"
---

# Review 12 — Better errors and a diagnostic dry run

The feature needs another repair cycle. A later parallel write-back conflict can replace the earlier failure seen by a live run's lifecycle. Darkmatter's terminal report fixtures also depend on the color preference inherited by the test pane. Both repairs fit the existing contract.

## Previous Finding Verification

The required instances come from review 11's repair ledger. The later verification and repair entries close earlier carried findings, including the Windows timing cases, and reviews 1–11 contain no human rulings. [Review 11 ledger](./review-11.md#finding-ledger) · [Review 7 verification](./review-7.md#previous-finding-verification) · [Review 8 verification](./review-8.md#previous-finding-verification) · [Review 9 verification](./review-9.md#previous-finding-verification) · [Review 11 verification](./review-11.md#previous-finding-verification)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R11-F1 — Dry runs judge stale prompt content after a known lifecycle write | R11-F1.1–.7, R11-F1.S1–.S7 | **verified fixed** | The paired launch and preview tests passed for entry additions and replacements of both sections (.1), rewritten missing sections with an independent body reference (.2), inline, group, task-file and selected Markdown sources with destination and YAML controls (.3), and earlier side effect, prompt, container, root start and merge writers (.4). Chained and inline explicit prompts preserved both the task-turn deferral and the earlier static refusal (.5). Direct composition tests covered new and existing section and prompt values (.6). Root reference and body probes kept their early verdicts, and initializer-created sections and pending network approval stayed unchecked without a write or fetch (.7). Darkmatter's file-write and malformed-inclusion tests covered body versus field writes, templated destinations, both write orders and the matching declaration views (S1–S2). The CLI cases then checked body conditions, section references and tolerance (S3), the root reread (S4), appended closing syntax and a settled section (S5), stale structural interpolation and its early controls (S6), and stale ordinary expressions plus an absent value supplied by merge (S7). [Section cases](claudine/cli/tests/l1/dry_run_body_sections.rs) · [Task-turn cases](claudine/cli/tests/l1/dry_run_task_turn_writes.rs) · [Darkmatter file-write cases](darkmatter/lib/tests/l1/lifecycle_created_files.rs) · [Darkmatter reference cases](darkmatter/lib/tests/l1/reference_malformed_inclusions.rs) | None for the verified read boundaries. |
| R11-F2 — Nested body steps rehearse the wrong composition mode | R11-F2.1–.6, R11-F2.S1–.S4 | **verified fixed** | The body-mode suite passed for blank, literal and section-only text on all four nested routes (.1), used and unused reference locations (.2), launch interactivity and provider input (.3), normalized repeated references and shared explicit registrations in both orders (.4), direct, root and explicit mode controls (.5), and ordinary, eager and supplied inputs with the owning document's independent verdict (.6). Shared chained reads launched twice and each single genuine collision refused before launch (S1). Both frozen-graph refresh tests ran their original legs (S2 and S4). The failed explicit-leg fixture kept both missing-target rows without a collision (S3). A separate paired probe changed the registered file's `prompt:` between root attempts and confirmed that the frozen graph still chose the original mode. [Body-mode cases](claudine/cli/tests/l1/dry_run_body_mode.rs) · [Frozen graph on retry](claudine/cli/src/commands/wrap/sequence/mod.rs#L731) | R12-F1 covers the new case of competing conflicts. The prior cases exercised one conflict per invocation. |

## Unblocked Findings

### R12-F1 — Parallel write-back conflicts lose their preflight order

**Authority (spec).** The spec says to select the typed failure “in the old preflight order, including the order within each stage” and to report all independently established preflight problems together. [Document findings and lifecycle errors](./spec.md#document-findings-and-lifecycle-errors) · [A real run uses the same checks](./spec.md#a-real-run-uses-the-same-checks)

The defect class is prioritizing a conflict by when its evidence becomes available. Once a group is known to have two inline writers for the same file, that conflict belongs at the group's position in the preflight walk. Spelling the same file as `./child.md` or `child.md` preserves it. Removing its registration or the registered document's inline `prompt:` clears it and lets the later conflict become the primary failure.

Start with two parallel groups. In the first, `left` and `right` both select the same body row from `child.md`. Add `prompt: ./child.md` as the next sequence task to register that document's inline mode. In the second group, `front` and `back` both explicitly reference `second.md`, which also has an inline prompt. The built CLI reports both conflicts and launches zero providers. A root `finalize` action writing `err.msg` to a file records `second.md` as the cause of exit 1. The pre-feature CLI records `child.md` on the same input. Moving the registration just before the first group restores `child.md` on the current build. The recorded code, category, disposition, and origin have the same values for these two conflicts, so the message is the evidence of which typed error reached the lifecycle. [Lifecycle baseline fixture](claudine/cli/tests/l1/sequence_preflight_baselines.rs)

Claudine's [`check_write_back_collisions`](claudine/lib/src/composition/sequence/preflight/mod.rs#L2339) compares targets across legs. It returns an immediate collision before publishing earlier candidates that still need a prompt registration. [`finish_write_back_checks`](claudine/lib/src/composition/sequence/preflight/mod.rs#L2399) resolves those candidates at the end of the walk. In a live run, a later immediate collision exits the walk before that step. When both conflicts belong to one group, the recovering walk also drops the earlier candidate. When both are deferred, the final check projects the first only.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R12-F1.1 | Inline group with a later registration and a competing group | Place the explicit registration between the groups or after both. Vary `./child.md` and `child.md`. Compare registration before the first group and the case with only that group. | With the later registration plus the competing group, dry JSON shows both in authored order, and live `finalize` records the second target. Both controls select the first target. | Keep both failure rows and select the first group's conflict for both spellings, including when the registration follows the competing group. |
| R12-F1.2 | Group file, catalog entry, and standalone task file | Move the first group's legs to a referenced group file, a selected entry in a group catalog, or a group reached through a `kind: task` file. | All three show both rows with the first group's trail and select the second target in live `finalize`. The earlier CLI selects the first target. | Select the conflict at the first group's occurrence on all routes. |
| R12-F1.3 | Groups inside referenced sequences and other groups | Put the first group and its registration inside a referenced sequence. In another case, put both groups inside separate legs of a parent group. | Both reports retain the enclosing trail. Live selects `second.md` on both routes. The earlier CLI selects `child.md`. | Preserve the order of the group checks through both kinds of nesting. |
| R12-F1.4 | Multiple targets in one group | Place the two pairs of legs in the same group. Compare an early registration and a variant in which both targets are registered later. | When one conflict is immediate and one depends on later registration, live selects whichever the group can prove during its own check, and dry JSON shows only that row. With two later registrations, the first target wins live and dry JSON drops the second target. | Select the first conflicting pair by the existing order after resolving both targets. Report each independently proven target once under the group. |
| R12-F1.5 | Candidate rejection and a genuine first known conflict | Remove registration, remove the registered file's `prompt:`, or put the second group first. | Both ordinary read-only controls clear the candidate. A genuinely earlier immediate conflict remains primary. | Keep these outcomes and allow shared chained readers. |
| R12-F1.6 | Earlier input-discovery refusal and later reporting | Replace the competing group with a missing prompt. Try the collision with both early and late registration. | The live input-discovery refusal still wins, and the passive report keeps the independently proven collision. The pre-feature CLI also selects the missing prompt. | Keep the existing stage boundary even when the missing prompt appears later in source order. |
| R12-F1.7 | Group refresh and root retry | Run the existing frozen-leg fixtures. On a separate root retry, add an inline prompt to a previously chained registered document, using the explicit registration before or after the group. | Both fixture tests execute the frozen legs. The added-inline probes also launch the original chained text and use the frozen registration. | Keep the frozen legs and registration authoritative on retry. |

Keep the collision candidates in their existing walk order through resolution. Use the existing prompt discovery results to settle registrations before choosing among graph-stage failures, including a registration that follows the competing group. Preserve the input-discovery and retry boundaries. The recovering walk can keep each distinct conflicting target under its group. Extend the lifecycle baseline to assert the selected target and zero launches, with a separate dry JSON assertion for the rows. [Prompt discovery inventory](claudine/lib/src/composition/sequence/preflight/inputs.rs#L129) · [Graph walk](claudine/lib/src/composition/sequence/preflight/mod.rs#L1357) · [Typed-cause selection](claudine/lib/src/composition/sequence/preflight/check.rs#L648)

### R12-F2 — Darkmatter terminal report tests inherit the caller's color preference

**Authority (defect).** The real-terminal tests for the shared reference report assert colored output while starting the built CLI without setting the pane's color preference. A developer whose test pane inherits `NO_COLOR=1` can get failing tests while `md` produces the correct plain report. The spec requires both terminal report rendering and plain output, and the repo's CLI output testing guidance calls for setting color explicitly on the child. [Report formats](./spec.md#report-formats) · [CLI output testing guidance](.claude/skills/rust-testing/cli-output-testing.md#host-dependent-output) · [Terminal report fixtures](darkmatter/cli/tests/level2/level2_reference_report.rs)

The defect class is letting ambient presentation settings choose the behavior a terminal fixture claims to verify. A rich-output test must keep its verdict when the caller changes their personal color preference. An explicit plain-output control must produce the plain form.

With the session's `NO_COLOR=1`, the two `md compose` refusal captures failed. In the wide pane the reason had no foreground color. In the narrow pane the reference was correctly printed as plain text with literal backticks, so the rich fixture's reference-only row assertion failed. A fresh tmux server can pick up the harness client's color settings. An existing server supplies its own environment unless the session or shell sets the variables directly. I reran the full reference-report test module with each tmux pane's preference set at creation and both force-color overrides cleared. All six tmux cases passed with color enabled and all six failed with `NO_COLOR=1`. The existing Claudine stream tests explicitly clear the setting inside panes that assert rich output and passed in the same session. [Tmux session environment](biscuit-test-harness/src/tmux.rs#L73) · [Claudine pane setup](claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs#L435)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R12-F2.1 | Darkmatter compose refusal at 120 columns with stdout redirected | Run the same fixture with and without a pane color opt-out. | The rich test fails on the missing color under the opt-out and passes with color enabled. | Set the pane to rich output before running the fixture and keep both stderr styling and empty stdout assertions. |
| R12-F2.2 | Darkmatter compose refusal at 30 columns with stdout redirected | Repeat with the narrow pane. | The opt-out puts backticks around each reference and fails the rich row assertion. With color enabled the case passes. | Verify the rich narrow layout consistently. |
| R12-F2.3 | Darkmatter validate refs at wide and narrow widths | Run the report at 120 and 30 columns with both color preferences. | Both captures pass with color enabled. With the opt-out, the wide capture fails its reason-color assertion and the narrow capture fails its reference-only row assertion. | Set the child preference once for both layouts. |
| R12-F2.4 | Darkmatter severity and graph validation captures | Run the severity and hint fixture and the `graph --validate` fixture with both color preferences. | Both captures pass with color enabled. With the opt-out, the severity capture fails its yellow-warning assertion and the graph capture fails its reason-color assertion. | Keep the severity and graph placement assertions independent of the caller's environment. |
| R12-F2.5 | Darkmatter WezTerm location link | Trace the separate WezTerm command and run the same built CLI on a pseudo-terminal with WezTerm capabilities. | The fixture sends no color setting. In the pseudo-terminal, the rich CLI emitted OSC 8 links and `NO_COLOR=1` with both force-color overrides absent selected plain text without them. The WezTerm backend was unavailable for a real capture. | Clear the preference for the link probe as well. Confirm the link on the existing WezTerm tier. |
| R12-F2.6 | Claudine stream fixtures and Darkmatter plain and data reports | Run the existing Claudine tmux captures with the session setting and the Darkmatter plain and structured output suites. | The Claudine helper scopes its rich and no-color modes. Darkmatter's redirected plain and JSON tests passed. | Keep those controls and preserve the CLI's existing `NO_COLOR` behavior. |

Set the intended color mode in Darkmatter's test commands. The tmux cases share one pane helper. The WezTerm case can set the same preference on its link command. Keep the production renderer's color handling. [Darkmatter pane command](darkmatter/cli/tests/level2/level2_reference_report.rs#L192) · [WezTerm command](darkmatter/cli/tests/level2/level2_reference_report.rs#L435) · [Terminal fallback](biscuit-terminal/lib/src/output/profile.rs#L120)

## Blocked Findings

None.

## Recurrence

- **R12-F1** is a regression introduced by the repair to **R11-F2.S1**, parallel write-back claims. The repair correctly distinguished shared chained reads from shared inline write-backs. Its tests exercised earlier and later registrations with a single conflict. The sweep needed to follow both immediate and deferred claims through failure selection within a group, selection across groups, and the passive and lifecycle consumers. The original mode discrepancy remains verified fixed. [Review 11 ledger](./review-11.md#finding-ledger)
- **R12-F2** is a sibling of **R8-F5**, the real-terminal fixtures that rejected valid 256-color task bars. Review 8 checked the Claudine stream fixtures across supported terminal color states. The current failure is in Darkmatter's shared report captures, where the test environment can select plain output before the fixture inspects its rows. The Claudine controls used in review 8 still pass. [Review 8 finding](./review-8.md#r8-f5--the-real-terminal-task-stream-tests-reject-valid-256-color-bars-high)

## Input Robustness Matrix

An invalid required shape produces a located refusal and prevents execution or publication at the affected boundary. The two new findings occur after valid fixture input has loaded. The current public test run verifies the loaders and field validators that feed those decisions.

| Shared loader or validator | Exceptions and evidence |
| --- | --- |
| Sequence sources and row fields | An empty list means zero steps, and an omitted source has its own result. Authored null and wrong collection shapes are rejected, while an expression may resolve to null under its existing rule. Bad elements keep their authored positions, including mixed and all-invalid lists. String shorthand and selected rows remain valid. A body step may omit an executable. Group legs and standalone tasks require one. [Public graph tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Sequence task, loop and launch controls | An omitted cap uses the default and an admitted interpolation can supply it. Null, a type mismatch, a nonpositive or fractional cap, and empty or malformed authored values receive located typed refusals. A valid cap can coexist with independent launch and lifecycle checks. [CLI cap cases](claudine/cli/tests/l1/dry_run_loop_caps.rs) · [Launch checks](claudine/cli/tests/l1/dry_run_launch_values.rs) |
| Shared document loaders | Markdown and YAML exercise separate duplicate-key paths. YAML rejects a second document. JSON and JSON5 share duplicate and trailing-token checks, including an admitted JSON5 comments-and-trailing-commas control. JSON Lines permits blank lines and locates a bad record on its original line. Valid siblings remain available. [Loader probes](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Schema and permission configuration | Omission and explicit null take defaults where the schema declares them. Authored removals fail on presence even for null, and empty collections keep their declared meanings. Invalid permission settings leave dependent checks unchecked. Scalar bounds, patterns and uncertainty in union branches retain typed evidence. [Configuration wiring](claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs) · [Validation contract](simplified-schema/lib/tests/l1/validation_contract.rs) |

The loader review checked optional and defaulted properties, filtered collection reads, and fallible parses that could drop evidence. The write-back probes use valid controls from the same Markdown and YAML fixtures and vary just the registration, order, or route needed for the observed decision.

## Verification

| User-facing requirement | Verification level and evidence |
| --- | --- |
| Passive diagnostics, authored ordering, exit status and continued previews | Level 1 CLI fixtures on sequence, compose and inline-compose. These exercise usage precedence and forwarding, human stream separation, JSON, sibling recovery, and subsequent previews. The public graph tests exercise source and occurrence identity. |
| No effects during a dry run | Level 1 shell and lifecycle marker fixtures, read-only source counters, and loopback permission tests prove the applicable reads and the absence of writes, prompts, launches and requests that require approval. Paired lifecycle writes prove when later inputs and text stay unchecked. |
| Provider, model, inputs, launch settings and original live stop points | Level 1 paired CLI and lifecycle baseline tests record provider input, launch counts, selected failure and persisted lifecycle fields. The new collision ordering probes also record the live `err.msg` and verify zero launch. The refreshed-mode retry has a Level 2 capture. |
| Shared error records, authoring messages and legacy formats | Level 1 tests cover schema parity, catalog fixtures and snapshots, legacy plain and JSON reference output, portable locations, combined Darkmatter reports, and editor agreement across UTF-8, UTF-16, LF and CRLF. |
| Terminal rendering, stream attribution and links | Level 2 Claudine captures exercised color encodings, attribution, narrow width and no-color output. Darkmatter's tmux captures prove the report layout and expose the fixture environment gap in R12-F2. The separate WezTerm link assertion was unavailable in this run. The spec has no keyboard-input requirement. |

On Linux, Claudine passed 1,870 focused Level 1 tests, 74 public graph tests, and 16 live preflight baselines. Darkmatter passed 67 focused Level 1 tests and 14 editor integration tests. Simplified Schema passed 22 public validation contract tests and 2,229 minimal-feature tests. The canonical Level 1 runs reported zero tests at or above five seconds. Claudine's 16 headless Level 2 cases passed. Tier coverage reported zero stranded tests in all three areas.

The implementation log now scopes the Phase 3 failure-order claim to its verified baselines and records the two-group observation from the current and pre-feature CLIs. [Implementation record correction](./implementation-log.md#2026-11-28-review-12-correction)

## Repair

> **started at:** 2026-11-28T15:29:35+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R12-F1 | Parallel write-back conflicts lose their preflight order. Collision priority depends on when writer evidence is discovered instead of the graph walk order. | fixed | The pre-repair live fixture selected `second.md` despite the earlier group's proven conflict. Confirmed collisions now use graph walk order, while prompt discovery retains its earlier stop point and dry runs retain every independent target. Focused CLI, library, and tmux checks verified the required routes. |
| R12-F1.1 | Inline groups with registration before, between, or after competing groups, including both file spellings and a single-group control. Retain both rows and select the first group. | fixed | The late-registration regression was red on the original live lifecycle cause. Before, between, after, and single-group fixtures assert the selected target; the paired selected legs and registration spellings normalize to the same file. |
| R12-F1.2 | Group file, selected group catalog entry, and standalone task file preserve the first group's occurrence and trail. | fixed | The group-file, selected-catalog, and task-file cases each assert the first cause, both rows, and the group occurrence trail. |
| R12-F1.3 | Referenced sequence and nested group routes preserve graph walk order and enclosing trails. | fixed | The referenced sequence and nested group cases assert the first cause and each full enclosing trail. |
| R12-F1.4 | One group's immediate and deferred target pairs retain pair order and report each distinct target once. Include early registration and both-deferred controls. | fixed | The two-immediate, two-deferred, and mixed cases assert both targets in pair order. A third writer for the second target leaves only its first pair. |
| R12-F1.5 | Missing registration or missing inline prompt rejects a candidate, an earlier real conflict wins, and shared chained readers still run. | already fixed | Both registration-removal controls leave just the other collision. The earlier-immediate control selects that group, chained readers launch twice, and failed explicit legs add no false claim. |
| R12-F1.6 | Input-discovery refusal wins live while passive output retains the proven collision, with early and late registration. | already fixed | The early- and late-registration cases keep the missing prompt as the live cause and show exactly the missing prompt and collision in dry JSON. |
| R12-F1.7 | Group refresh and root retry keep the frozen legs and registration, including changes to the registered document before a retry. | already fixed | Group refresh and root retry fixtures preserve their original legs. Both registration orders were tested with a failure handler adding an inline prompt between attempts, preserving six chained launches. The focused tmux retry passed. |
| R12-F1.S1 | Trace group claims, registration and target identity through graph-stage cause selection, passive diagnostics, and the live lifecycle consumer. | fixed | The group walk collects canonical target pairs in postorder. The same ordered queue records every proven target in recovery and returns the first in live preflight. CLI fixtures check exact error-row counts and trails, four lifecycle facets, the selected target in `err.msg`, and zero launches. |
| R12-F1.S2 | A graph-stage refusal before or after a group competes in walk order with its confirmed collision. An unregistered candidate never masks the graph refusal. | fixed | Paired graph refusals prove that an earlier resolved collision wins, an earlier graph refusal wins over a later collision, and an unregistered candidate cannot mask a graph refusal. |
| R12-F1.S3 | Public graph builders without discovery and dynamic plans settle registrations reached by the walk. | fixed | Expression plans, selected data rows, and direct graph builders settle the same priority. The referenced-owner library case proves a later templated registration uses that document's own values. |
| R12-F1.S4 | Inner and outer groups each report distinct cross-leg targets in group and pair order. | fixed | An overlapping inner and outer group fixture proves their independent cross-leg collisions, exactly one row per target per group. Live selects the inner check, while dry JSON groups by authored occurrence. |
| R12-F2 | Darkmatter terminal report tests inherit the caller's color preference. Ambient presentation settings can change what a fixture claims to verify. | fixed | Rich fixtures now pin the tested process's color mode in both pane backends. The plain terminal control exercises the same report with color disabled. The 17-case detached run proved seven tmux and ten WezTerm executions. |
| R12-F2.1 | Wide compose refusal retains styled stderr and empty stdout under caller color opt-out. | fixed | A pane with color disabled reproduced the missing foreground. The repaired 120-column capture verifies the styled stderr report and empty redirected stdout. |
| R12-F2.2 | Narrow compose refusal retains rich wrapping and empty stdout under caller color opt-out. | fixed | The 30-column capture verifies the stacked rich reference rows at stderr's own width and empty redirected stdout. |
| R12-F2.3 | Wide and narrow validate refs use the same explicit rich preference. | fixed | Both validate widths use the same rich command in a pane set to opt out. The wide columns align and every narrow reference and location stays whole. |
| R12-F2.4 | Severity and graph captures retain styling, hints, and placement. | fixed | The severity capture preserves red errors, yellow warnings, and hint wrapping. The graph capture preserves the styled report after the tree. |
| R12-F2.5 | WezTerm location probe scopes rich output and verifies the OSC 8 link. | fixed | The controlled WezTerm baseline lost the OSC 8 link. The repaired capture verifies the file URL and its line, column, and heading attributes with the pane still opted out. |
| R12-F2.6 | Claudine stream captures and Darkmatter plain and structured reports preserve their independent output contracts. | already fixed | All 15 Claudine stream fixtures passed with caller color opt-out. Darkmatter's 55 focused plain and structured report cases passed using their existing child configuration. |
| R12-F2.S1 | Nearby Darkmatter compose-error WezTerm fixtures keep their promised style and hyperlink behavior under caller color opt-out. | fixed | Eight ordinary compose-error captures passed after scoping color in their existing shared runner. The five cases that already passed under opt-out retained their previous assertions. |
| R12-F2.S1.1 | The ordinary error excerpt preserves gutter dimming in a rich WezTerm pane. | fixed | The baseline lost excerpt gutter dimming under the controlled WezTerm opt-out. The rich child restores the asserted dim cells. |
| R12-F2.S1.2 | The schema validation block preserves its styled description and location link. | fixed | The controlled baseline lost the schema description italics. The repaired capture again checks its styled description, bullet, and location link. |
| R12-F2.S1.3 | A separate schema problem preserves its own styled description in WezTerm. | fixed | The controlled baseline lost the single-problem description italics. The repaired capture checks the description text and italic cells. |
| R12-F2.S2 | A terminal child explicitly launched with color disabled preserves the report's plain content and emits no styled cells for its findings. | fixed | The new plain terminal control uses the pane's explicit `NO_COLOR=1` and checks the literal backticks, reason, location, and summary, with default cell styles throughout. |
| R12-F2.S3 | Schema validation retains dim styling for the failing property's description under pane color opt-out. | fixed | The schema validation baseline retained the problem text but lost dim SGR. The repaired WezTerm capture verifies both together under the same pane environment. |

### Outcome

**Complete** in 49 minutes 34 seconds. Parent findings: 2 = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All 23 child rows are closed.

- Claudine `just test` passed 15,104 selected Level 1 tests. Darkmatter `just test` passed 18,605. Neither run recorded a test at or above five seconds.
- `just lint` passed in both areas, including Darkmatter's Zed WebAssembly check.
- `just check-tier-coverage claudine darkmatter` passed with zero stranded tests.
- Claudine `just test-l2 level2_sequence_task_stream_capture level2_lifecycle_retry_launches_the_refreshed_mode_and_permission` passed 16 detached tmux cases with `NO_COLOR=1`.
- Darkmatter `just test-l2 level2_reference_report level2_errors level2_schema_validate` passed 17 cases with pane color opt-out. Backend proof recorded seven detached tmux and ten headless WezTerm executions.
