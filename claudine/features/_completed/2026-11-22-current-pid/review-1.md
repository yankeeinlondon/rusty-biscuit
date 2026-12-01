---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: The removed-nesting guard fails on new negative examples
    result: fixed
  - id: R1-F2
    priority: high
    description: Checked PID selectors can read a null placeholder
    result: fixed
  - id: R1-F3
    priority: high
    description: PID declaration locations are inaccurate or missing
    result: fixed
  - id: R1-F4
    priority: high
    description: Required launch boundaries lack durable PID checks
    result: fixed
  - id: R1-F5
    priority: high
    description: The required string-only argument check is missing
    result: fixed
  - id: R1-F6
    priority: high
    description: Recorded Level 1 runs exceed the time limit
    result: fixed
  - id: R1-F7
    priority: low
    description: The guides misstate PID availability and the shape of current
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: false
created: "2026-11-30T14:15:01+00:00"
spec: 2026-11-22-current-pid/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-current-pid/spec.md`"
feature: 2026-11-22-current-pid/review-1.md
next: 2026-11-22-current-pid/review-2.md
implemented-by: claude/opus
repaired-on: "2026-11-30T14:31:19+00:00"
---

# Review 1 — Process IDs in `current`

**Production readiness is false.** Claudine correctly reported the wrapper and child PIDs in the normal, failed, resumed, and cancelled launches checked on Linux. The review found a failing repository guard, disagreements between evaluation and editor tooling, missing regression tests, and slow Level 1 cases. Every repair can proceed under the existing decisions.

## Findings

### R1-F1 — The removed-nesting guard fails on new negative examples (high)

**Authority (regression).** Darkmatter's migration guard permits explicit negative tests and documentation that explain the removed nesting. Its inventory passed before Phase 4, according to the [implementation log](./implementation-log.md#phase-2). The new Claudine fixture and context guide are ordinary inputs to that guard, and the focused Darkmatter run now fails it. [Migration guard](darkmatter/lib/tests/l1/current_root_migration_guard.rs)

**Defect class.** A repository-wide inventory omits new sites that intentionally use a retired spelling.

**Invariant.** Moving a negative example into a new reviewed fixture must preserve the guard's result once the inventory records it. Adding a use outside that inventory must still fail the guard. The guard's own scratch-fixture tests passed, including its checks on how changed and untracked files are scanned.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Claudine CLI boundary tests | Four literal occurrences across comments and test inputs | The migration guard reports lines 78, 78, 81, and 82. Both negative CLI cases pass. | The inventory accounts for all four occurrences and both cases keep proving rejection. |
| R1-F1.2 | Claudine context guide | Two explanatory occurrences on line 177 | The migration guard reports both as unexpected. | The inventory accounts for the explanatory uses, or the guide explains the same rule without spelling both retired paths. |
| R1-F1.3 | Darkmatter resolver and preexisting negative examples | Updated resolver count and unchanged test, guide, and skill sites | The repository scan reports no discrepancy at these sites. | Existing exact counts continue to pass. |

Record the intentional occurrences, including any count change in the guard itself, and rerun the guard and the boundary fixture. Keep the exact-count check. [Claudine boundary fixture](claudine/cli/tests/l1/current_boundaries.rs) · [Context guide](claudine/docs/topics/state-management/context-variables.md)

### R1-F2 — Checked PID selectors can read a null placeholder (high)

**Authority (spec).** The [resolver contract](./spec.md#resolver-and-tooling-parity) requires runtime evaluation, launch checking, and DMLS type checking to agree. The [implementation design](./plan.md#necessary-rules) specifies one member projection for dotted and supported literal-key paths, while bare `current` stays a key listing. In a dry run, `min(current['claudine_pid'], 5)` passes the numeric check and then fails because the runtime gave `min` a null. DMLS accepts the same call without a diagnostic in a document identified by the installed Claudine host.

**Defect class.** Static member projection assigns a live value's type to an expression that evaluates a placeholder object.

**Invariant.** An expression that selects a live PID and an expression that indexes an enumerated key must have consistent meaning in the evaluator and checker. Use `current.claudine_pid` and `(current.claudine_pid)` as equivalent controls. Compare literal-key access and a parenthesized bare base with those controls. Change the member to `agent_pid` before launch to prove that a genuine null stays distinct from the wrapper PID. An unknown dotted member must stay unknown.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Claudine body, frontmatter, inline prompt, and transclusion | Dotted value, `current['claudine_pid']`, `(current).claudine_pid`, and pre-launch agent or unknown member | The dotted wrapper read is positive. Literal-key and parenthesized-base reads silently render empty. Pre-launch agent renders empty and the unknown dotted member fails. | The static type and runtime value agree for each spelling. |
| R1-F2.2 | Prompt lifecycle actions and guards, and root sequence lifecycle actions | A PID is appended or tested for non-null before and after launch | Dotted wrapper reads are positive, and the positive guard fires. The two placeholder selectors render empty or send the guard down the other branch. The dotted agent PID is populated only in the launched prompt's terminal event. | The selection semantics agree with the type assigned to each expression and preserve scope ownership. |
| R1-F2.3 | Prompt loop gate and `until` | Test whether the wrapper PID is non-null with a one-pass cap | The dotted condition finishes. Both placeholder selectors make the loop exhaust its cap. | The checker and runtime describe the same value, so the author can distinguish a placeholder from an event-time read. |
| R1-F2.4 | Darkmatter call projection used by Claudine launch checking and DMLS | `min` and `keys` with dotted and literal-key selectors, and `min((current).claudine_pid, 5)` | The checker accepts the numeric call on each spelling. It reports the bracketed operand of `keys` as a number even though it evaluates to null. The numeric placeholder calls fail at execution. | Only selectors that actually read a live member take its number type. A placeholder or unsupported selector is checked according to its runtime meaning. |
| R1-F2.5 | Bare root and selected-host controls | `keys(current)` and the same dotted read under the default and another host | Existing public tests list both keys without refresh under Claudine and admit neither member under the other catalogs. | Enumeration remains passive and the runtime member stays host-specific. |

The smallest repair is to preserve enumeration semantics and give reads from the placeholder object their actual null or unknown type. Keep dotted live reads on the catalog projection and document the selector boundary. Verify the choice through the shared checker and evaluation, including an editor diagnostic for the failing numeric call. [Darkmatter subject projection](darkmatter/lib/src/markdown/compose/expression/scope/projection.rs) · [Expression evaluator](darkmatter/lib/src/markdown/compose/expression/mod.rs) · [Current resolver](darkmatter/lib/src/markdown/compose/context/current.rs)

### R1-F3 — PID declaration locations are inaccurate or missing (high)

**Authority (spec).** The [namespace contract](./spec.md#namespace-schema) requires diagnostics at the offending declaration and preservation of definition locations. The [implementation design](./plan.md#necessary-rules) calls for navigation through both body and frontmatter provider paths. In a registered Claudine document, go-to-definition works on a PID read in the body and returns an empty result on the same dotted read in a lifecycle action. An equivalent inline YAML declaration also changes a collision's column from the key to its value.

**Defect class.** Author-facing queries lose the location of the declaration that owns a checked expression member.

**Invariant.** Moving an authored member between block and inline YAML changes its physical coordinates while preserving the exact key that is targeted. Moving an identical dotted PID read from the body into a recognized expression site keeps its definition target. Renaming the referenced member changes the target or removes it when the member is unknown.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Darkmatter host registration, built-in member collision | Replace a PID key by `cwd`. Try both block form and `$schema: { cwd: "number(integer)", … }`. | Block refusal points to the key. Inline refusal points to line 4, column 17, the value. | Inline refusal points to column 12, the authored `cwd` key. |
| R1-F3.2 | Darkmatter host registration, repeated extension member | Two extension files with shared `shared_pid` in block, unquoted inline, and quoted inline forms, followed by disjoint names | Both block member locations are on their keys. Inline locations are columns 24 and 26, both values. Disjoint names produce just the two correct namespace refusals. | Both inline member locations start at column 12. Namespace findings and the disjoint case retain their results. |
| R1-F3.3 | Darkmatter host registration, prohibited member syntax | Block and inline `"<string>": number` plus the existing block `$extends` case | The pattern's block refusal is on the key. The inline refusal is on column 24 instead of column 12. The `$extends` block case gives the expected declaration line and shares the member locator. | Both diagnosed forms point to their own authored key. |
| R1-F3.4 | DMLS body go-to-definition | Registered body reads of both PIDs with the original block-format bundle | Requests land on the correct individual keys. The editor consumes the recorded member column directly, so the inline column error also affects this route. | Both block and inline definitions land on their keys. |
| R1-F3.5 | DMLS frontmatter metadata and lifecycle | A title interpolation, a `when` guard, and an `info` interpolation with dotted PID reads | All three definition requests return an empty list. Lifecycle hovers show the selected PID and its type. The title supplies the ordinary property hover. | Use the same selected member definition wherever the editor recognizes a frontmatter expression. |
| R1-F3.6 | Non-member refusal and base definition controls | Plain `current`, `extend: true` on `ctx`, and DMLS `current.today` with the context partial in the checkout | Mode refusals point to the authored fields. The existing DMLS base definition test passes. | Preserve those locations and keep other hosts from acquiring Claudine definition targets. |
| R1-F3.7 | Two built-in collisions in one extension | Inline `$schema` with keys named `time` and `cwd` in the installed fixture | The loader refuses the profile and reports only `time`, at its value. The next collision is hidden. | Locate both offending keys in one load. |

Use the parsed YAML key location for the registration's member positions, including inline keys. Report the built-in collisions together. Route expression definition requests in frontmatter through the same selected-host lookup as the body. Keep a test with column assertions as well as line assertions. [Namespace positions](darkmatter/lib/src/config/registration/namespaces.rs) · [Body definition provider](darkmatter/dmls/src/providers/dsl.rs) · [Frontmatter definition provider](darkmatter/dmls/src/providers/frontmatter.rs)

### R1-F4 — Required launch boundaries lack durable PID checks (high)

**Authority (spec).** [Acceptance criteria 2–4](./spec.md#acceptance-criteria) require the PID in terminal and cleanup events after cancellation and post-spawn errors, an empty PID through pre-spawn failure, and fresh state after resume. The existing tests exercise several of these routes separately from their PID consumers. A direct Linux probe of resume, cancellation after a provider wrote its own PID, and an executable with a missing interpreter confirmed the expected results. Those probes do not run in the permanent suite.

**Defect class.** Tests stop before the lifecycle consumer or omit an attempt transition, so they cannot detect a lost or stale PID even when both halves pass separately.

**Invariant.** Before the next successful spawn, the attempt reads null. After a spawn, that attempt's lifecycle reads its own immediate child. A failed replacement clears the visible PID and preserves the existing failure routing. Replace a successful child by a child that refuses, fails, or is interrupted, and compare lifecycle output with the PID the fixture actually observed.

| Instance | Site | Shape tested | Observed result or evidence | Expected regression coverage |
| --- | --- | --- | --- | --- |
| R1-F4.1 | First attempt and start failure | Normal provider compared with an executable whose interpreter is missing | In both Linux probes `initialize` and `start` saw null. With no child, `failure` and `finalize` also saw null. The spawn-helper test stops before those events. | Assert the event values and absence of a partial-capture warning through the CLI, including the existing preflight-blocked route. |
| R1-F4.2 | Post-spawn setup failure | Injected error after recording the child | The L1 spawn test checks only the observation cell. The separate CLI test exercises a child exit with a failure status. | Show that a real post-spawn error reaches the failure and cleanup event readers with that child's PID. |
| R1-F4.3 | Cancellation | Interrupt after the fake provider writes its launch marker, compared with the existing interrupted `start` fixture | Manual L1 probe returned 130 and `cancelled` and `finalize` both recorded the fixture PID. Existing signal tests check event order or text without checking PID values. | Assert the observed PID for both terminal reads after launch and null for the same reads when cancellation precedes a spawn. |
| R1-F4.4 | Session resume | A Claude fixture emits a session ID, fails, then accepts a resume of that session | Linux probe produced two distinct child IDs, with the first failure reading child one, the resumed `start` reading null, and success and cleanup reading child two. Existing resume tests assert the re-entry or command line without comparing PIDs. | Extend an existing resumable fixture with these PID assertions. |
| R1-F4.5 | Captured and inherited output | Captured and inherited spawn routines at L1, plus the interactive retry in detached tmux at L2 | Both L1 tests publish the result's PID to the attempt. The L2 test checks mode and terminal behavior without reading the PID. | Add a PID comparison to an existing real-terminal inherited-output case to cover the launch selection and lifecycle together. |
| R1-F4.6 | Structured, wire, and retained launch | Normal structured launch, wire result, retained child ready, unready with no fallback, fallback starts, fallback fails to spawn | The resume probe covers the structured event path. Existing L1 driver tests run the wire and retained paths and compare the cell with the result or retained child. Failed fallback shows sticky launch state and a null cell. | Retain the mode-specific controls. For the retained error branches, carry the observed value through a lifecycle consumer or exercise terminal routing at the harness boundary. |
| R1-F4.7 | Retry, loop, proxy, prep, sequence siblings, parallel group legs | Existing CLI PID fixtures compare each child to its own event and check the next start or enclosing scope | The focused Linux run passed these controls, including the caller's PID after `prep` returns and null in the root sequence container. | Preserve these L1 assertions and their per-attempt comparisons. |
| R1-F4.8 | Discovered: the new spawn-fault seam reads the environment in production source | fixed | Full Claudine L1 failed `context_construction_guard::production_source_builds_contexts_only_through_the_builder` on `std::env::var` in `spawn/observation.rs`; added its reasoned `test-fixtures`-only allowance; the guard passes. |

Extend the existing signal, resume, and inherited-output fixtures with PID assertions. A deterministic failure at the harness boundary is sufficient for post-spawn setup and fallback errors. Reuse a launch marker to coordinate cancellation. L1 is enough for event ownership and the signal delivered to the wrapper. The real-terminal inherited-output check uses L2, and this PID contract has no L3 keyboard requirement. [CLI PID tests](claudine/cli/tests/l1/current_pid.rs) · [Resume fixture](claudine/cli/tests/l1/lifecycle_shell_templates.rs) · [Signal fixture](claudine/cli/tests/l1/wrap_sigint.rs) · [Spawn boundary tests](claudine/cli/src/commands/wrap/exec/spawn/tests/observation.rs) · [Terminal fixture](claudine/cli/tests/level2/level2_lifecycle_control.rs)

### R1-F5 — The required string-only argument check is missing (high)

**Authority (spec).** [Acceptance criterion 5](./spec.md#acceptance-criteria) calls for rejection of a numeric PID passed to a string-only parameter. The replacement checks use `keys` and `first`, which accept objects and arrays, respectively. `upper` converts numbers to strings. Simplified Schema already supports a text-only parameter spelled `string(no-coerce)` that the test can use.

**Defect class.** A substitute negative control proves a different type boundary from the one required.

**Invariant.** A text-only parameter accepts a text literal and rejects a PID expression even when the numeric value would have a valid textual representation. A normal numeric call and an agent PID with a numeric fallback remain accepted.

| Instance | Site | Shape tested | Observed result or evidence | Expected result |
| --- | --- | --- | --- | --- |
| R1-F5.1 | Darkmatter shared call checking | `min`, nullable fallback, `upper`, `keys`, and `first` fixtures | L1 proves numeric admission, permitted conversion, and collection-argument rejection. | A test-only text-only function accepts text and refuses either non-null PID before evaluation. |
| R1-F5.2 | Claudine launch validation, direct and sequence | Lifecycle misuse and sequence scope tests | L1 tests prove numeric typing and collection rejection. The CLI probe confirmed `basename(current.claudine_pid)` also permits conversion, so it cannot stand in for a strict text parameter. | Run an exact text-only control through the shared launch checker. |
| R1-F5.3 | DMLS body and frontmatter expression diagnostics | `keys`, `first`, numeric `min`, and `min` with a fallback | Collection misuse is reported and the valid dotted numeric uses pass. No text-only argument is exercised. | Reuse the host function fixture pattern to prove the same strict argument verdict from the editor. |
| R1-F5.4 | Catalog isolation | Identical Markdown analyzed under the default and a host without the extension | The existing L1 editor and checker tests confirm they gain neither PID member. | Preserve host isolation with the new negative control. |

Keep the collection tests and `upper` as a conversion control. Add a strictly typed fixture function to exercise the existing policy. This does not require a production function or a change to conversion rules. [Claudine launch checks](claudine/lib/src/composition/lifecycle/tests/call_check.rs) · [DMLS PID checks](darkmatter/dmls/tests/l1/current_members.rs) · [DMLS host function fixture](darkmatter/dmls/tests/l1/host_function_diagnostics.rs) · [Strict text constraint](simplified-schema/docs/topics/language/types.md#string-constraints)

### R1-F6 — Recorded Level 1 runs exceed the time limit (high)

**Authority (defect).** The [implementation log](./implementation-log.md#release-checks) records ordinary fixture inputs taking longer than the repository's five-second Level 1 limit. Eight macOS cases were still slow alone. The two native Windows timings have neither a qualifying isolated result nor documented load evidence for the allowance. This finding concerns recorded test speed, independent of the cross-OS evidence needed for release.

**Defect class.** Process-spawning Level 1 tests exceed the documented runtime budget.

**Invariant.** A change in scheduling can clear a parallel result between five and ten seconds only with the documented load evidence and an individual result within five seconds. Changing operating systems leaves the test's assertions and tier intact.

| Instance | Site | Shape measured | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F6.1 | `current_boundaries::bare_current_names_the_pid_members_and_bare_ctx_does_not` | macOS dry run | One of the eight cases recorded at 5.27–5.87 s, including runs alone. Linux 1.176 s. | At most 5 s alone. |
| R1-F6.2 | `current_boundaries::a_nested_current_path_is_an_error::case_1_ctx_nesting` | macOS unknown nested context read | Same recorded macOS range. Linux 0.892 s. | At most 5 s alone. |
| R1-F6.3 | `current_boundaries::a_nested_current_path_is_an_error::case_2_env_nesting` | macOS unknown nested environment read | Same recorded macOS range. Linux 0.889 s. | At most 5 s alone. |
| R1-F6.4 | `current_boundaries::a_pid_under_ctx_is_an_unknown_context_variable::case_1_wrapper` | macOS wrapper ID under `ctx` | Same recorded macOS range. Linux 0.889 s. | At most 5 s alone. |
| R1-F6.5 | `current_boundaries::a_pid_under_ctx_is_an_unknown_context_variable::case_2_agent` | macOS child ID under `ctx` | Same recorded macOS range. Linux 0.877 s. | At most 5 s alone. |
| R1-F6.6 | `current_boundaries::claudine_context_lists_neither_pid_member::case_1_descriptors` | macOS descriptor command | Same recorded macOS range. Linux 0.666 s. | At most 5 s alone. |
| R1-F6.7 | `current_boundaries::claudine_context_lists_neither_pid_member::case_2_values` | macOS context-values command | Same recorded macOS range. Linux 0.683 s. | At most 5 s alone. |
| R1-F6.8 | `current_pid::a_dry_run_previews_the_wrapper_and_no_child` | macOS dry run | Same recorded macOS range. Linux 1.014 s. | At most 5 s alone. |
| R1-F6.9 | `registrations_command::a_published_bundle_loads_as_the_compiled_host_and_again_after_a_republish` | Native Windows publication round trip | 9.73 s in parallel. WSL2 4.95 s and Linux 3.444 s. | Qualifying native Windows timings. |
| R1-F6.10 | `registrations_command::registrations_detail_prints_the_exact_contents_of_a_listed_file` | Native Windows published member read | 6.23 s in parallel. Linux 2.366 s. | Qualifying native Windows timings. |
| R1-F6.11 | Other cases in the same focused runs | Claudine CLI route, launch, and registration controls | All 49 Linux cases finished below 5 s. The log gives qualifying individual times for the six loaded Linux initialization cases and the earlier doctor case. | Keep their existing tier and assertions. |

On macOS, compare the same binary and arguments inside and outside `CliProcessFixture` with the same process environment. The recorded one-second direct context invocation gives a control for isolating the overhead. On Windows, measure the two named cases individually and in a package run, recording load. If the round trip stays slow, keep the single CLI publication check and assert the second publication or catalog equality through the public library API where that exercises the same boundary. [Test speed rules](.claude/skills/rust-testing/test-speed.md)

### R1-F7 — The guides misstate PID availability and the shape of current (low)

**Authority (spec).** [Availability around spawn](./spec.md#availability-around-spawn) says a failure after `start` can happen without a child. It also says a failed fallback leaves a null PID while preserving the earlier successful spawn for failure routing. The [namespace decision](./spec.md#claudine-registers-the-pid-fields-as-an-additive-extension-of-current) makes `current` a superset of `ctx` under a host with additions.

The Claudine lifecycle table puts a fallback that fails to spawn on the `blocked` row and gives `failure` a child PID whenever a provider started. That leaves authors without the documented `failure` plus null case. The direct Linux spawn failure fired `failure` and `finalize` with null. The retained fallback test confirms the sticky launched bit and cleared visible PID, and the harness uses that bit for routing. Correct the lifecycle table, diagram, and context guide together. Describe the shared base and host additions consistently in Darkmatter's expression table, state-management overview, and current-resolver module comments. [Lifecycle guide](claudine/docs/topics/flow-control/lifecycle.md#process-ids-in-events) · [Claudine context guide](claudine/docs/topics/state-management/context-variables.md#process-ids-in-current) · [Darkmatter expression guide](darkmatter/docs/topics/darkmatter-expressions.md#the-lazy-current-namespace) · [Darkmatter state overview](darkmatter/docs/topics/state-management/index.md) · [Resolver comments](darkmatter/lib/src/markdown/compose/context/current.rs)

## Input robustness

The changed readers handle a namespace YAML member and a generated catalog record. Invalid input is refused at a source location where the format supplies one. The host publishes no profile from a refused input. The acceptance criterion for installed artifacts separately requires their recorded catalog hash to match.

| Field or loader | Control and exceptions | Evidence |
| --- | --- | --- |
| YAML `extend` | Authored `true` extends `current`. Omission and `false` select ordinary declaration, which is refused for `current`. | The standalone tests and verified-bundle CLI probes admitted the control and distinguished omission and false from explicit null, `~`, an empty value, quoted booleans, a number, and empty string, sequence, and mapping. Invalid values were located at `extend`. The structural and standalone validators each have an exercised refusal branch. |
| YAML `namespace` and `$schema` | Only `current` can use extension mode. `$schema: {}` is an explicit empty extension. A written null property inside the mapping is a Simplified Schema declaration. | The standalone and registration L1 tests cover omission, wrong type, and bad payloads. The CLI refused null, absent, or array `$schema` and ill-formed member values. A valid flow mapping was accepted after readdressing the artifact. Member decisions with inaccurate source columns are captured in R1-F3. |
| Whole YAML document | A commented flow mapping is valid. A duplicate key, invalid trailing content, and second YAML document are refused. | Simplified Schema validates the standalone loader and the structural member. Installed-bundle tests confirm loader locations, including the second document boundary. |
| Catalog record `current_extension` | The key must exist. Explicit null represents no extension. A non-null record must be one object with a named root and no base collisions. | Public catalog reconstruction tests cover the record round trip, required key, no-extension control, invalid root, non-object definition, and built-in collision. The private generated artifact uses the same reconstruction after file admission. |
| Installed lifecycle artifact | Original published bundle and republished bundle load to the same compiled catalog. A digest-consistent artifact with the wrong inner catalog hash is refused. | Both public publication cases passed in the focused Claudine CLI run. |

## Verification by acceptance criterion

| Spec criterion | Strongest relevant evidence | Result |
| --- | --- | --- |
| 1. Process identity, environment, and existing reporting | L1 spawned provider and wrapper with PID files and spoofed environment, plus existing JSONL, event serialization, and report query tests | Dotted identity passes. The environment injection test is separate from the inherited sentinel test. Existing event and report assertions preserve omission, nulls, and numeric values. |
| 2. Availability, dry run, terminal errors, and cancellation | L1 CLI tests, direct Linux probes, and the existing detached tmux signal route | Dotted values were correct in the probes. Several paths still need persistent PID assertions (R1-F4). |
| 3. Spawn modes and fallback | L1 driver fixtures and L2 interactive and signal routes through tmux | Low-level observation and fallback behavior pass. Mode-specific lifecycle coverage is incomplete (R1-F4). |
| 4. Attempt isolation | L1 retry, loop, proxy, prep, sequence, and concurrent group fixtures, plus a direct L1 resume probe | Existing PID fixtures pass. Session resume needs a permanent assertion (R1-F4). |
| 5. Tooling, shapes, and enumeration | L1 Claudine and Darkmatter checking, plus actual DMLS requests over stdio | Dotted numeric reads, nullable fallback, host isolation, and enumeration controls pass. Selector semantics, editor navigation, and the strict text check remain open (R1-F2, R1-F3, R1-F5). |
| 6. Extension rules and publication | L1 public catalog loaders, `md schema validate`, and Claudine publish/load round trip | Admission and hash checks pass. Some declaration locations are inaccurate (R1-F3). |
| 7. Shell approval | L1 shipped CLI for direct and sequence cases, with typed positive controls and a forced-approval option case | PID bytes were refused before execution. Guard-only reads worked without shell approval. |
| 8. Portable identity and no extra process discovery | L1 portable spawn fixtures, a counting refresh provider, and source inspection at the PID observation boundary | Reads use the current wrapper process ID and the child observation. Enumeration uses declarations without querying the refresh provider. Rig speed findings are in R1-F6. |

The focused Linux runs completed 49 Claudine CLI boundary and registration cases, 24 selected wrapper and spawn cases, eight Claudine library cases, and two detached tmux cases. Simplified Schema passed 19 targeted cases and 2,255 minimal-feature cases. The focused Darkmatter run passed 42 of 43 cases and failed the migration guard. Remote timings come from the implementation log.

## Implementation decisions (informational)

- **Registration and catalog.** The implementer reported every duplicate extension at its namespace, plus every repeated member at its own key, and reused Darkmatter's compiled base instead of copying it into each host record. Tests live alongside the existing namespace tests. The author already approved a coordinated reader and bundle update without a compatibility shim. These choices fit that ruling. The implementation also reused the loader's existing error positions and the loaded YAML for member locations. R1-F3 covers what needs correcting in that location path.
- **Typing and diagnostics.** The implementer kept `claudine_pid` non-null in the declaration, with the existing partial-capture warning for an evaluator without evidence. Built-in members gained static projection through the shared catalog while live guard narrowing stayed disabled. The catalog and root name are shared across DMLS callers. `upper` remained a positive conversion case, and collection calls replaced the planned negative control. R1-F2 and R1-F5 cover the needed parity and verification changes. Existing diagnostics still handle unknown `current` paths and unknown `ctx` members. Direct JSON dry-run probes confirmed the two PID names under `ctx` keep the warning and failure outcome.
- **Navigation.** The implementer uses the context partial's built-in position and opens it where the document's checkout supplies the file. Elsewhere hover identifies the shipped source. This follows the plan and avoids publishing a generated copy only for navigation. The collection-specific editor test was deferred because it shares the expression scope builder.
- **Attempt state.** The first loop pass reuses the entering cell, later passes create one in the CLI callback, and pre-launch sites without a cell observe a null child. Loop predicates use the shared resolver for built-in members and reject unknown paths. The test double for retained launches scripts readiness and injects spawn faults deterministically. An existing resumable fixture and focus-safe signal fixtures can carry the deferred assertions in R1-F4.
- **Existing outputs.** The implementer deferred new omission and report-null tests because the existing serialization and query tests cover those shapes. The wrapper injection test and the new spoofed-environment test cover separate parts of the environment contract. The reporting comment was retained because hook expressions still read the metadata it describes.
- **Docs and evidence.** Caller skills summarize and link to long canonical pages, whose passages cannot be transcluded independently in the current layout. The implementer reused unchanged upstream evidence and left the full rig matrix to CI. The scoped Windows invocation used positional filters after shell quoting failed. The scoped macOS run used nextest after the remote recipe could not find `just`. Existing test-fixture lint warnings and a Windows-only unused import were left outside this change. The [implementation log](./implementation-log.md#record-corrections-on-2026-11-30) now qualifies the speed verdicts and corrects the checked location and fixture claims.

## Repair

> **started at:** 2026-11-30T14:31:19+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | The removed-nesting guard fails on new negative examples | fixed | Defect class: a repository-wide inventory of a retired spelling omits new sites that use it on purpose. Sweep of the working tree (tracked and untracked, guard extensions plus non-internal `prompts/`) found 14 files; only the two named were uninventoried. A temporary untracked probe with one occurrence still failed the guard ("new occurrence outside the allowlist"), so the exact-count check still bites. |
| R1-F1.1 | Claudine CLI boundary tests: inventory accounts for all four occurrences; both negative cases keep proving rejection | fixed | `current_root_migration_guard.rs` gains `("claudine/cli/tests/l1/current_boundaries.rs", 4)` with a reason; both `a_nested_current_path_is_an_error` cases pass (7/7 `current_boundaries`). |
| R1-F1.2 | Claudine context guide: explanatory uses accounted for, or reworded | fixed | Reworded to "`current` has no `ctx` or `env` member to nest them under", so no new inventory entry. |
| R1-F1.3 | Darkmatter resolver and preexisting negative examples keep exact counts | clean | All existing counts unchanged (resolver 6, guard 26); guard 4/4 passes after every later doc edit, including R1-F7's. |
| R1-F2 | Checked PID selectors can read a null placeholder | fixed | Defect class: static member projection assigns a live value's type to an expression that evaluates a placeholder object. Decision: the checker now follows the evaluator. Only the dotted variable path (`current.x`, `(current.x)`) takes the catalog type; a member or bracket step on bare `current` (`current['x']`, `(current).x`) is a new `BindingId::CurrentListing` typed `null` and never narrowed, for built-ins and PIDs alike. Rejected alternative: teach the evaluator to read `current['x']` live, which needs a `resolve_index` answer forwarded through every wrapping lookup (lexical, loop, Claudine) and still leaves `(current).x` reading the placeholder; the plan's literal-key rule is conditioned on evaluator support, which `current` does not have (`current['today']` was already `null`). Files: Darkmatter `scope/projection.rs`, `directive_targets.rs`; docs `darkmatter-expressions.md` ("Only the dotted path reads a member"), Claudine context guide, darkmatter repo skill. |
| R1-F2.1 | Body, frontmatter, inline prompt, transclusion: static type and runtime value agree per spelling | fixed | `lazy_roots::extended_current::only_the_dotted_path_reads_a_live_member` (dotted 4242; placeholder spellings empty, no provider call, no warning) and `frontmatter_and_a_child_read_the_placeholder_through_a_step`; CLI `current_pid::selectors::a_bracket_read_in_the_body_is_refused_before_launch`, `a_member_step_in_an_inline_prompt_is_refused_before_launch`. |
| R1-F2.2 | Lifecycle actions/guards and root sequence lifecycle: selection agrees with type, scope ownership kept | fixed | Lib `call_check::a_placeholder_pid_selector_is_refused_on_a_guard_and_a_loop_gate` (refused at `success[0].when`), `a_sequence_site_types_the_current_process_members` (bracket refused); CLI `a_bracket_guard_is_refused_before_launch`, `a_dotted_guard_reads_the_wrapper`, `a_presence_guard_on_the_placeholder_takes_the_null_branch`. |
| R1-F2.3 | Loop gate and `until`: checker and runtime describe the same value | fixed | Gate refused at `loop.gate[0].when`; CLI `a_member_step_loop_gate_is_refused_before_launch`, `a_dotted_loop_gate_reads_the_wrapper`; lib `looping::expression::a_condition_reads_a_placeholder_through_a_step_on_bare_current` (placeholder `null`, dotted live). `while`/`until` carry no call check, so no static type can disagree with them. |
| R1-F2.4 | Darkmatter call projection (launch checking and DMLS): only live member reads take the number type | fixed | `call_check::a_step_on_bare_current_is_typed_as_its_null_placeholder` (`min(current['claudine_pid'], 5)` and `min((current).claudine_pid, 5)` rejected; `keys(current['claudine_pid'])` accepted as `keys(null)`); `lazy_roots::the_call_check_types_a_placeholder_read_as_null`; DMLS `current_members::a_placeholder_selector_is_refused_where_the_dotted_read_is_not` (diagnostic on exactly the placeholder lines). |
| R1-F2.5 | Bare root and selected-host controls: enumeration passive, member host-specific | clean | Unchanged and passing: `bare_current_names_the_extension_members_and_observes_nothing`, `current.rs::bare_current_lists_the_extension_members_without_observing_them`, `default_and_other_catalogs_gain_neither_member`. |
| R1-F3 | PID declaration locations are inaccurate or missing | fixed | Defect class: author-facing queries lose the location of the declaration that owns a checked expression member. Causes: a text heuristic (`key_start`, removed) located members, and frontmatter go-to-definition never looked at expressions. Member positions now come from the parsed YAML key location; per-file refusals are a list. One DMLS lookup, `expression_member_definition`, serves body and frontmatter, and also gives host globals (`seq`/`loop`/`group`) definitions, a sibling gap of the same class. Every new test asserts line and column. Sibling note: the generated catalog record check (`catalog.rs::check_current_extension`) still names only the first collision; it reads generated JSON, not authored text, and refuses the record whole, so there is no author location to lose. |
| R1-F3.1 | Built-in collision, inline form, points to the authored key | fixed | `host_namespaces::an_extension_member_colliding_with_a_built_in_is_refused_at_its_key`: block (9,5), inline (4,12), quoted inline (4,12). |
| R1-F3.2 | Repeated extension member, inline forms, point to keys; namespace findings kept | fixed | `a_second_extension_is_refused_on_every_extension_and_each_repeated_member`: block keys column 5; unquoted and both quoted inline forms (4,12); namespace refusals at (n,12); disjoint case only the two namespace refusals. |
| R1-F3.3 | Prohibited member syntax, inline form, points to key | fixed | `an_extension_must_name_every_member`: block pattern (8,5), inline `"<string>"` (4,12), `$extends` (8,5). |
| R1-F3.4 | DMLS body go-to-definition lands on keys for block and inline | fixed | DMLS `current_members::an_extension_member_defines_at_its_installed_namespace_key`: both PIDs, block and inline (one key quoted), asserts line plus start and end character. |
| R1-F3.5 | DMLS frontmatter metadata and lifecycle go-to-definition | fixed | `frontmatter_expression_reads_define_where_body_reads_do`: `title` interpolation, `when` guard, `info` interpolation, and `seq.index`, under block and inline extensions. |
| R1-F3.6 | Non-member refusal and base definition controls preserved | clean | Mode refusals still at authored fields, now with columns (3,12) and (4,9); `a_base_member_defines_in_the_context_partial_of_the_checkout` passes; new `other_hosts_gain_no_claudine_definition_targets`. |
| R1-F3.7 | Two built-in collisions in one extension are both reported | fixed | `every_built_in_member_an_extension_redeclares_is_refused_at_its_key`: inline `time` (4,12) and `cwd` (4,26) in one load; block (8,5) and (9,5). |
| R1-F4 | Required launch boundaries lack durable PID checks | fixed | Defect class: tests stop before the lifecycle consumer or omit an attempt transition, so a lost or stale PID goes undetected. Added `test-fixtures` seam `CLAUDINE_TEST_SPAWN_FAULTS` (`pass`, `refuse`, `fail-after-publish`, `fail-after-exit`) in `spawn/observation.rs`, documented in `claudine/docs/topics/testing.md`, listed in the CLI context-construction guard; fake Codex records `pid-<n>.txt` and takes `FAKE_CODEX_EXEC_PLAN`. Each test compares event reads with the PID the fake recorded for itself. No production defect found. Mutation check: making `clear_visible` a no-op fails the failed-fallback test. |
| R1-F4.1 | First attempt and start failure: null in events, no partial-capture warning, preflight-blocked route | fixed | `current_pid::launch_boundaries::a_first_attempt_reads_no_child_before_its_spawn`, `a_provider_whose_interpreter_is_missing_leaves_every_event_without_a_child` (Unix), `a_refused_spawn_leaves_every_event_without_a_child` (every OS), `a_preflight_blocked_run_reads_no_child`; failures assert no partial-capture warning. 0.68–1.16 s. |
| R1-F4.2 | Post-spawn setup failure reaches failure/cleanup with that child's PID | fixed | `a_setup_failure_after_the_spawn_reaches_failure_and_finalize_with_that_child`: `failure` and `finalize` read the fake's PID; `err.msg` carries the injected error. |
| R1-F4.3 | Cancellation after launch reads observed PID; before spawn reads null | fixed | `wrap_sigint::compose_cancelled_after_launch_reads_the_child_in_cancelled_and_finalize` (waits on the fake's launch marker; exit 130; both events read its PID); the existing interrupted-`start` fixtures now assert null in `cancelled` and `finalize`. |
| R1-F4.4 | Session resume: fresh attempt null at start, child two after | fixed | `lifecycle_shell_templates::a_resume_after_failure_reads_a_fresh_child`: start null, failure = child 1, resumed start null, success and finalize = child 2, children distinct, argv carries `resume`. Uses the fake Codex the file's resume test already uses. |
| R1-F4.5 | Inherited output at L2: PID comparison in a real-terminal case | fixed | Both `level2_lifecycle_retry_refreshes_interactivity_markers_*` cases assert failure = attempt 1 and success/finalize = attempt 2 (recorder logs `$$`); 2/2 pass in detached tmux, ran (not skipped) under `BISCUIT_TEST_LEVEL_REQUIRED=2`. |
| R1-F4.6 | Structured, wire, retained launch: retained error branches carried through a lifecycle consumer | fixed | CLI `retained::a_ready_retained_child_is_read_by_its_terminal_events`, `an_attempt_ended_without_a_fallback_keeps_the_retained_child`, `a_fallback_launch_is_the_child_its_terminal_events_read`, `a_fallback_that_fails_to_spawn_reads_no_child_and_still_routes_to_failure`. A child that never becomes ready with no fallback is unreachable through any shipped provider (Codex and Pi always offer one), so it stays covered by the in-crate driver test `a_retained_child_without_a_fallback_stays_visible`. Sibling gap: Kimi wire launch had no consumer check; added `a_wire_session_child_is_read_by_its_terminal_events`. |
| R1-F4.7 | Retry, loop, proxy, prep, sequence siblings, group legs: assertions preserved | clean | Unchanged existing per-attempt tests pass in the scoped run and the full L1 run. |
| R1-F5 | The required string-only argument check is missing | fixed | Defect class: a substitute negative control proves a different type boundary from the one required. Departure from the review's suggestion: a host function signature refuses `string(no-coerce)` ("constraint `no-coerce` is not valid on `string`", pinned by `a_function_signature_refuses_no_coerce`); hosts declare a text-only parameter with the registration fact `reject_sources(param, [Number])`, which the fixtures use, now documented in `darkmatter/docs/topics/host-functions.md`. No production function or conversion rule changed. Sweep: the nullable case gained `min(current.agent_pid, 5)` as a nullable match next to the fallback control; enumeration controls are real `keys(current)` compositions (clean). |
| R1-F5.1 | Darkmatter shared call checking: text-only fixture refuses either PID | fixed | `call_check::current_extension_tests::a_text_only_parameter_refuses_either_pid`: text accepted; both PIDs and `1234` refused; handler ran 0 times; removing `reject_sources` makes it fail. |
| R1-F5.2 | Claudine launch validation, direct and sequence: exact text-only control | fixed | Lib `a_text_only_parameter_refuses_either_pid_at_launch` (`reject_incompatible_calls` at `success[0].say.text`, and `prepare_direct_with_schema` on the body) and `a_text_only_parameter_refuses_either_pid_at_a_sequence_site`, with the fixture entered through `HostFunctions::enter()`. |
| R1-F5.3 | DMLS body and frontmatter diagnostics: strict argument verdict | fixed | DMLS `current_members::a_text_only_parameter_refuses_either_pid_in_body_and_frontmatter`: `dm.expression.incompatible_call` on exactly the `title` line and the three body PID/number lines. |
| R1-F5.4 | Catalog isolation preserved with the new control | fixed | Darkmatter default and another host: `text_only(current.claudine_pid)` is an unknown member, not a type refusal; DMLS `a_text_only_parameter_without_the_extension_reads_an_unknown_member`; existing isolation tests pass. |
| R1-F6 | Recorded Level 1 runs exceed the time limit | fixed | Defect class: process-spawning L1 tests exceed the runtime budget through once-per-run or once-per-process cost, not their own work. Root cause, measured on bolt with the same binary and arguments: macOS checks a freshly written binary's signature on its first run (fresh 430 MB `claudine`: 4.37 s first `--version`, 0.01 s warm; `claudine context` with the fixture's environment 5.30 s fresh vs 0.85 s warm), so the first eight tests to start paid it. `CliProcessFixture` adds almost nothing. Production also prepared Claudine's registered profile twice (`RegistrationInventory::claudine()` check, then `claudine_hosts()`). Fixes: macOS-only nextest setup script `claudine-first-exec` in `.config/nextest.toml` (binary found from `NEXTEST_DYLD_FALLBACK_LIBRARY_PATH`); `bundle::compiled_profile()` prepares once per process; the round-trip test republishes in process. `os` skill updated. |
| R1-F6.1–F6.8 | macOS `current_boundaries` and `current_pid` dry-run cases at most 5 s alone | fixed | bolt before: alone 5.24–5.59 s (load ~2.1), group 5.32–5.75 s. After: alone 0.61–1.05 s (load 8.7–14.1), group 0.73–1.27 s (load 4.5–11.8); setup script 4.24–4.44 s once per run. |
| R1-F6.9 | Native Windows publication round trip qualifying timing | fixed | Keeps one CLI publish plus the full load-and-compare; the republish runs `registration::publish` in process and asserts `PublishOutcome::Current` with every installed byte and modification time unchanged. build-win (12 cores, queue length 0): alone 4.04 s, group 4.51 s (before 6.26 s in a group). Linux 2.22–2.65 s (before 3.21–3.41 s). |
| R1-F6.10 | Native Windows published member read qualifying timing | fixed | build-win alone 3.91 s, group 3.56 s; Linux 2.35–2.56 s. Improved only through the production dedupe; already under budget on this rig. |
| R1-F6.11 | Other cases keep tier and assertions | clean | Tiers and assertions unchanged. Scoped maxima: Linux 2.56 s, Windows 3.94 s, macOS 3.20 s (load ~12); `wrap_sigint` and `lifecycle_shell_templates` on macOS 38 passed, max 3.32 s. Full Linux L1: none at or above 5.0 s in either area. |
| R1-F7 | The guides misstate PID availability and the shape of current | fixed | Defect class: user docs describe availability or shape from a simplified model instead of the routed runtime state. Behavior checked in code first (`loop_control.rs` routing, sticky spawned bit in `observation.rs`, visible-PID clear in `semantic.rs`). Sweep over `agent_pid`, `blocked`, fallback, and superset in `claudine/docs`, `darkmatter/docs`, `.claude/skills`, `simplified-schema/docs`: remaining hits correct or unrelated. Migration guard 4/4 after the edits. `just publish-skills` exits 0 in both areas (the darkmatter run first exposed an unescaped `{{ … }}` added to `use-dmls/schemas.md` by R1-F3, fixed to `{{{ … }}}`). |
| R1-F7.1 | Claudine lifecycle table, diagram, and context guide: failed fallback and `failure` + null | fixed | `lifecycle.md` "Process IDs in events": `blocked` is pre-launch only; new rows for `failure`/`cancelled` + `finalize` with no provider (null) and for a controlled launch that never became ready (no fallback keeps the first child; a started fallback shows its own; a failed fallback reads null and routes to `failure`); Mermaid diagram redrawn with the spawn and fallback branches. Context guide null list split the same way. Also corrected `composition.md` and caller skill `use-claudine/lifecycle.md`; `looping.md` was already correct. |
| R1-F7.2 | Darkmatter expression table, state overview, resolver comments: shared base plus host additions | fixed | Same wording everywhere: `current` has every `ctx` key; without an extension that is its whole shape; under an extending host it is a superset; `ctx` is never extended. Edited `darkmatter-expressions.md` (table and lazy-namespace section), `state-management/index.md`, `state-management/context-variables.md`, `current.rs` module and `CURRENT_ROOT` comments, Claudine guide "Binding time", repo skills `schema.md` and `library-surfaces.md`. The AC29 documentation contract (`current_root_documentation_contract.rs`) pinned the retired "mirrors `ctx` key for key" wording; it now pins the corrected sentences and passes. |

### Outcome

**Complete.** Elapsed about 2 h (14:31 to 16:30 UTC).

Parent findings: 7 = 7 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

Final verification on Linux:

| Command | Result |
| --- | --- |
| `just test --no-fail-fast` in `darkmatter/` | 18,830 run: 18,829 passed, 1 failed, none at or above 5.0 s. The failure is `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively::darkmatter_features`, which rejects `darkmatter/features/2026-11-30-log-entries/event.md` (`classification`: "expected enum member, found `Semicolon`"). That file belongs to a separate in-flight feature, was already modified before this repair, and is not touched by it. |
| `just test --no-fail-fast` in `claudine/` | 15,864 run: 15,863 passed, none at or above 5.0 s. The one failure was the context-construction guard (R1-F4.8), fixed afterward; the guard alone passes. |
| `just lint` in `darkmatter/` and `claudine/` | exit 0 in both |
| `just test-l2 level2_lifecycle_retry_refreshes_interactivity_markers` in `claudine/` | 2 passed (detached tmux) |
| `just check-tier-coverage claudine` and `darkmatter` | no stranded tests |
| Migration guard and AC29 documentation contract | pass |
| Remote timings (R1-F6) | bolt (macOS) and build-win (Windows), recorded in the R1-F6 rows; scoped groups pass on both |
