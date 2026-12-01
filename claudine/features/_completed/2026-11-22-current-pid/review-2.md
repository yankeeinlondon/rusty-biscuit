---
$schema: feature-review.yaml
ready: false
findings:
  - id: R2-F1
    priority: high
    description: The editor loses PID information inside frontmatter expressions
    result: fixed
  - id: R2-F2
    priority: high
    description: A built-in member collision hides a second current extension
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-30T16:29:06+00:00"
spec: 2026-11-22-current-pid/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-current-pid/spec.md`"
feature: 2026-11-22-current-pid/review-2.md
previous: 2026-11-22-current-pid/review-1.md
next: 2026-11-22-current-pid/review-3.md
implemented-by: claude/opus
repaired-on: "2026-11-30T16:40:01+00:00"
---

# Review 2 — Process IDs in `current`

**Production readiness is false.** The seven repairs from review 1 passed their original checks. Two new sibling cases remain. The editor loses the declared PID type or navigation in valid frontmatter expressions, and the registration loader can hide a duplicate extension when a member also collides with a built-in name. Both repairs can proceed under the existing spec.

## Previous Finding Verification

The required instances come from the [review 1 repair ledger](./review-1.md#finding-ledger). Linux results below are from this review unless explicitly attributed to the repair.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — The removed-nesting guard fails on new negative examples | R1-F1.1–.3, CLI negative fixtures, context guide, and existing inventoried uses | **verified fixed** | All four Darkmatter migration guard tests passed on the working tree. The two CLI nested-path cases also passed. The guard records the fixture's four intentional occurrences, and the guide expresses the rule with no additional retired spellings. | None. |
| R1-F2 — Checked PID selectors can read a null placeholder | R1-F2.1–.5, composition and transclusion, lifecycle and sequence checking, loop gate and condition, DMLS, and passive enumeration | **verified fixed** | Darkmatter composition tests verified that a dotted read consults the provider and bracket or postfix reads on the key listing return null without observing it. Claudine's selector tests exercised the body, inline prompt, lifecycle guard and loop gate. The sequence and loop library tests confirmed the same distinction, and DMLS refused numeric calls on the two placeholder forms. Bare-root enumeration and catalog isolation controls passed. | None. The dotted-path and null-placeholder decision stands. |
| R1-F3 — PID declaration locations are inaccurate or missing | R1-F3.1–.7, built-in and repeated keys, prohibited member syntax, body and frontmatter definitions, reserved-root and built-in controls, and multiple built-in collisions | **verified fixed** | The public registration tests passed block, flow and quoted key locations, both reserved-root controls, and the two-built-in collision in one file. DMLS tests passed the body, title, quoted lifecycle guard and action, and host-global definitions, with host isolation and the shipped base control. Direct requests over a freshly installed bundle also returned both PID declarations for the body, title and quoted guard and action. | Two new siblings were reached by changing expression layout or combining collision classes. See R2-F1 and R2-F2. |
| R1-F4 — Required launch boundaries lack durable PID checks | R1-F4.1–.8, pre-spawn and blocked events, post-spawn error, cancellation, resume, inherited output, structured/wire/retained/fallback launches, attempt isolation, and the context-construction guard | **verified fixed** | Linux Level 1 tests compared event reads with each fake provider's recorded PID and checked null before launch or on refused fallback. They covered both cancellation timings, a resumed second attempt, loop/retry/proxy/prep, and sibling and overlapping group launches. The driver covers a retained child that never becomes ready with no fallback. The CLI covers a retained child refusing the task when no fallback follows. Two Level 2 inherited-output retry checks passed with tmux backend proof `run=2 skip=0`. The CLI context-construction guard passed. | None. |
| R1-F5 — The required string-only argument check is missing | R1-F5.1–.4, shared call checker, direct and sequence launch checking, DMLS body and frontmatter, and catalog isolation | **verified fixed** | The text-only fixture rejects numeric sources through the function's registration facts. The shared checker, both Claudine launch paths, and DMLS refused both numeric PID uses where text was required. The DMLS fixture also independently exercised the wrapper PID in a title expression. The shared checker accepted text and called no handler. Host-isolation tests confirmed that an unselected extension leaves the PID member unknown. | None. |
| R1-F6 — Recorded Level 1 runs exceed the time limit | R1-F6.1–.8, macOS boundary and dry-run cases, R1-F6.9–.10, Windows registration round trip and member read, and R1-F6.11, unchanged coverage | **verified fixed** | Inspected the macOS pre-execution setup and the shared compiled-profile preparation. The repair ledger records 0.61–1.05 s alone and 0.73–1.27 s grouped for the eight macOS cases. The Windows round trip still publishes through the CLI, compares the installed catalog and verifies the in-process republish kept every byte and modification time. The repair records 4.04 s alone and 4.51 s grouped for that test, and 3.91 s alone and 3.56 s grouped for the file read. Linux independently reran the named cases in the focused group with zero at or above 5 s. | None. The remote timings are from the repair, and this review did not rerun the remote rigs. |
| R1-F7 — The guides misstate PID availability and the shape of current | R1-F7.1–.2, Claudine lifecycle and context guides, and Darkmatter's base and extension descriptions | **verified fixed** | Claudine's table, diagram and context guide describe the failed fallback as a failure with a null PID, consistent with the CLI test. Darkmatter's expression and context material describes the shared base plus selected-host additions, and the documentation contract passed. | None. |

## Unblocked Findings

### R2-F1 — The editor loses PID information inside frontmatter expressions (high)

**Authority (spec).** Acceptance criterion 5 says, “Claudine launch checking and DMLS agree on both members and their types. Cover completion and hover.” The resolver and tooling contract requires the same catalog for editor and runtime membership. The [plan](./plan.md#phase-1--prepare-the-host-extension) also calls for the same body and frontmatter navigation. A PID in an inline prompt or YAML title gets no PID hover. A long guard rewritten as a YAML block scalar can run successfully while losing all three editor answers.

**Defect class.** Editor feature routing loses the expression under the cursor when the same expression moves to a different frontmatter field or YAML scalar layout.

**Invariant.** In a document selected by Claudine's registration, the two dotted reads have the same declared types and definition targets wherever the editor recognizes a Markdown or frontmatter expression. A syntactic rewrite from a quoted guard to an equivalent folded block preserves those answers. Removing the expression delimiters in a text field or selecting a catalog without a PID declaration removes the PID answers.

I published Claudine's compiled registration into a temporary home and sent completion, hover and definition requests to the shipped DMLS binary for both names at each site. I ran the quoted and folded lifecycle guard separately in Claudine with the fake Goose provider. Both exited 0 and wrote the guard's marker. For example, this folded form resolves the same wrapper check as `when: "current.claudine_pid > 0 && current.agent_pid == null"`.

```yaml
start:
  - when: >-
      current.claudine_pid > 0 &&
      current.agent_pid == null
    then:
      - info: Starting
```

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | DMLS metadata interpolation | Quoted and literal-block `title`, plus a quoted custom `tagline`, each with both PID reads | Completions and definitions were present. Hover described the title field or yielded no PID type. | All three requests identify the member under the cursor, including the child member's nullable type. |
| R2-F1.2 | DMLS metadata interpolation | Folded `title` containing the same reads | Completions were present. Hover and definition missed both names. | Each request uses the same expression as in the quoted value. |
| R2-F1.3 | DMLS inline composition inputs | Quoted `prompt` and a quoted value inside `sections` | Completions and definitions were present. Hover missed both PID types. | Hover uses the expression under the cursor and exposes each declared type. |
| R2-F1.4 | DMLS lifecycle condition | Quoted `start[].when` versus the same condition split across lines in literal and folded block scalars | All three queries worked in the quoted control. Neither PID had completion, typed hover or navigation in either block form. Claudine executed the quoted and folded guards successfully. | Preserve the quoted editor answers in both block forms. |
| R2-F1.5 | DMLS lifecycle action interpolation | Quoted, literal and folded `info`, with both reads in a single scalar | Quoted and literal forms completed and navigated both names and gave their types. The second quoted interpolation returned two identical suggestions and edit ranges. In the folded value, neither definition resolved, and only the first interpolation got a typed hover. | Select the interpolation under the cursor once and answer for its member in every form. |
| R2-F1.6 | DMLS loop condition | Quoted and folded `loop.until` | All three queries worked in the quoted control. None answered for either PID in the folded condition. | Preserve the quoted editor answers in the folded condition. |
| R2-F1.7 | DMLS loop gate | Quoted and folded `loop.gate[].when` | All three queries worked in the quoted control. None answered for either PID in the folded condition. | Preserve the quoted editor answers in the folded condition. |
| R2-F1.8 | DMLS body and sequence event controls | Body interpolation and a quoted sequence `start[].info` | Both names showed their types and navigated to their installed declarations. Completion offered each body name once. The second interpolation in the sequence action showed the same duplicate suggestion as the prompt action. | Keep the typed answers and offer each matching name once. |
| R2-F1.9 | Visibility and plain-text controls | Same body with no matching Claudine trigger, and unmarked PID text in a Claudine title and body | No PID completion, typed hover or definition. | Keep these reads outside the expression and host rules. |

Use the same cursor-to-expression selection for frontmatter hover and definition, and let completion recognize continued expressions through the same scalar information. Darkmatter's DMLS already decodes YAML values and projects some expression spans back to the source. Reuse those facilities to match the cursor to the right interpolation and to handle block guards. Keep completion edits limited to ranges the projection can identify. A small DMLS fixture with both names in one value catches the first-expression fallback. [DMLS frontmatter completion](darkmatter/dmls/src/providers/frontmatter.rs#L106), [DMLS frontmatter hover](darkmatter/dmls/src/providers/frontmatter.rs#L2089), [DMLS definition cursor](darkmatter/dmls/src/providers/frontmatter.rs#L2780)

### R2-F2 — A built-in member collision hides a second current extension (high)

**Authority (spec).** Acceptance criterion 6 requires that “a member colliding with a built-in `current` member or with a second extension in the same host is refused at the offending declaration.” The [author's namespace decision](./spec.md#claudine-registers-the-pid-fields-as-an-additive-extension-of-current) also refuses a second extension. A host author who copies a namespace while experimenting with a telemetry extension can leave a repeated `agent_pid` and accidentally redeclare `time`. The installed bundle is refused, but the author only sees the `time` conflict.

**Defect class.** Per-file validation discards a parsed declaration before the host-level collision check can see it.

**Invariant.** A parsed `current` extension's authored root and named keys still take part in duplicate detection when a built-in collision makes that file ineligible for publication. Moving a built-in collision between two extensions leaves the repeated-member and duplicate-root diagnostics unchanged. Renaming the repeated member removes that member's two diagnostics and keeps the two root diagnostics.

I started with a freshly published Claudine bundle, changed a namespace member or added `schemas/telemetry.yaml`, and updated the manifest file digests. I ran `md schema validate --output json` on the same Markdown for every case and checked the located `dm.host.registration` diagnostics. That command can exit 0 when the Markdown is valid and the host is refused with a warning. The diagnostic text confirmed the registration was not loaded in every refusal case.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F2.1 | Installed bundle, no conflict | Published `current.yaml` alone | No registration diagnostic. | Accept the bundle. |
| R2-F2.2 | Per-file built-in check | Add `time: string` to `current.yaml` only | One built-in diagnostic at `current.yaml:12:5`. The public library tests also located two separate built-in collisions in one file. | Report every offending built-in key. |
| R2-F2.3 | Host-level duplicate check | Add `telemetry.yaml` with a repeated `agent_pid`, or rename it to `project_pid` | Repeating `agent_pid` produced two located root and two located member diagnostics. Renaming it left both root diagnostics. | Keep the root and named-member decisions independent. |
| R2-F2.4 | Per-file refusal reaching the host-level check | Add `time: string` in either file, retaining the repeated `agent_pid` | Only the one built-in key was reported, whether it was in `current.yaml` or `telemetry.yaml`. | Report the built-in key plus both roots and both repeated member keys. |
| R2-F2.5 | Host-level check when both files fail local validation | Add `time: string` in both files and repeat `agent_pid` | Both built-in keys were reported. Both roots and both `agent_pid` keys were omitted. | Report both built-in keys, both roots and both repeated `agent_pid` keys. |
| R2-F2.6 | Host-level root decision without a repeated new member | Give the second extension a disjoint `project_pid` and add `time: string` to `current.yaml` | Only the built-in collision was reported. | Report the built-in key and both roots, with no repeated `project_pid` diagnostic. |
| R2-F2.7 | Standalone namespace loader and generated catalog controls | A valid single extension and a built-in collision in the generated record | The standalone loader parses one file. Generated catalog reconstruction holds at most one extension and rejects its built-in collision in the public reconstruction test. | Keep host-wide authored collision reporting in the installed catalog preparation. |

Keep the parsed declaration and authored positions available to the duplicate check even when local validation adds a built-in collision diagnostic. Keep rejecting the whole host when any diagnostic is present. A focused public loader test with mixed collisions can exercise the shared decision without requiring a new error format. [Darkmatter catalog preparation](darkmatter/lib/src/config/registration/namespaces.rs#L125), [cross-file duplicate check](darkmatter/lib/src/config/registration/namespaces.rs#L207), [per-file collision check](darkmatter/lib/src/config/registration/namespaces.rs#L399)

## Blocked Findings

None.

## Recurrence

- **R2-F1** is a sibling of review 1's **R1-F3 — PID declaration locations are inaccurate or missing**. That repair added the frontmatter definition route and verified the original single-line ranges. Its sweep missed frontmatter values with no existing hover route and YAML block styles where the cursor has no exact projection. The table above traces completion, hover and definition across those readers and their controls.
- **R2-F2** is a sibling of the same earlier finding on the registration side. The earlier sweep exercised standalone built-in collisions and cleanly parsed extensions that collide with one another. It did not carry a declaration with a local built-in error forward to the host-level root and member checks. The table above checks both declaration orders, simultaneous local refusals and the disjoint-member control.

## Input Robustness

The input under review is the YAML namespace member, the installed manifest and lifecycle artifact, and the generated catalog record. Invalid registration input must produce a located refusal where a source location exists and must publish no host profile. Valid shape exceptions are listed below.

| Validator or loader | Control and exceptions | Evidence |
| --- | --- | --- |
| Namespace `extend` | Omission and `false` select ordinary mode. Only an authored boolean `true` requests extension mode. | Simplified Schema Level 1 tests checked explicit null, empty value, quoted boolean, number, empty string, sequences and mapping. The public registration tests refused ordinary `current` and extension on the other reserved roots at the authored field. |
| Namespace name and `$schema` | A named `current` extension can explicitly declare `$schema: {}`. Named members may import bundled type definitions. | The standalone tests checked absent, null, wrong-type and malformed payloads. Darkmatter's public tests checked an empty extension, prohibited dynamic members, imports and multiple built-in collisions. R2-F2 covers the remaining mixed-collision cases. |
| YAML document loader | A commented flow mapping remains valid and has the same authored keys as the block form. | The Simplified Schema tests exercised duplicate keys, trailing garbage and a second YAML document. Darkmatter registration tests kept the parser's location. Block, bare flow and quoted flow key positions passed. |
| Generated catalog record | An explicit null extension represents no extension. A non-null entry supplies one named object. | Public record tests checked the required entry, wrong root, malformed definition and built-in collision. Record round-trip and default-host isolation passed. |
| Installed lifecycle artifact | A freshly published and an unchanged republished bundle agree with the compiled catalog. | The Claudine CLI round trip passed. A file with matching manifest integrity but a mismatched inner catalog hash was refused. The mixed namespaces in R2-F2 also produced a host refusal. |

## Verification by Acceptance Criterion

| Criterion | Strongest evidence and result |
| --- | --- |
| 1. Real process IDs and existing outputs | Level 1 CLI fixtures ran real child processes, compared wrapper and child IDs, and exercised a spoofed environment, separate environment injection and wire event metadata checks. Existing JSONL and report projections still consume the same captured values. |
| 2. Availability before launch and through cleanup | Level 1 CLI tests checked dry-run, preflight blocking, refused spawn, post-spawn error, successful and failed exit, and cancellation before and after spawn. The fake process and event log establish the expected ID independently. |
| 3. Spawn modes and fallbacks | Level 1 covered structured, captured, wire and retained launches and each fallback condition. Two Level 2 tmux tests compared the inherited-output attempt IDs with actual lifecycle reads. These requirements concern which process ran. They require no OS keyboard input. |
| 4. Attempt isolation | Level 1 CLI tests covered retry, resume, loops, proxy, prep, sequence siblings and overlapping group legs. Each asserted the owning child's ID and a null agent PID in fresh attempts or container work where applicable. |
| 5. Typing and editor parity | Level 1 public checks passed numeric and nullable calls, the string-only negative control, host isolation and passive enumeration. Direct DMLS requests found the frontmatter gap in R2-F1. |
| 6. Registration and artifact agreement | Level 1 published bundles, public loader tests and CLI probes verified hash mismatch and ordinary extension rules. The mixed namespace probe found incomplete collision diagnostics in R2-F2. |
| 7. Shell approval | Level 1 CLI tests refused PID interpolation into shell command bytes in direct and sequence-based composition and passed control commands and event-time guard reads. |
| 8. Portable process observation | Level 1 source and provider-counting checks confirmed that reads use the wrapper's own process ID and the observed immediate child, and that enumeration causes no refresh or process discovery. The spawn call uses Rust's portable child ID API. |

Focused Linux runs passed 139 Claudine Level 1 tests, 185 Darkmatter Level 1 tests, 103 Simplified Schema Level 1 tests plus 2,255 minimal-feature tests, and both detached tmux Level 2 tests. The canonical Level 1 runs recorded zero tests at or above five seconds. The full Darkmatter run recorded by the repair had a red corpus test for a draft in another feature. This review used the focused tests above.

The [implementation log](./implementation-log.md#record-corrections-on-2026-11-30) now records that the existing fake Codex already supports resume and that a transclusion can omit a heading section. Both corrections were verified with local runs.

## Repair

> **started at:** 2026-11-30T16:40:01+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | The editor loses PID information inside frontmatter expressions. **Defect class:** each editor request (completion, hover, definition) chose the frontmatter expression under the cursor by its own route, using only the exact position map, so a read lost its answers when it moved to another field or YAML scalar style, and a value with several interpolations fell back to the first or was answered twice. | fixed | One shared selector, `darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs::select`, now serves all three requests. For block and multi-line scalars it uses a cursor-only position map, kept only when its decoded text equals the parser's, and never used for edits or diagnostics. The DSL provider declines frontmatter offsets, which removes the duplicate route. The frontmatter provider also offers host functions, so no completion is lost. Every child row is verified below. `cargo nextest run -p darkmatter-lsp --features effects-instrumentation --lib --test l1` passed 2,207 tests with 0 failures. The full area gate is in the Outcome. |
| R2-F1.1 | Quoted and literal-block `title`, quoted custom `tagline`: hover and definition identify the member under the cursor, with the nullable child type | fixed | `current_member_sites::every_frontmatter_expression_site_answers_for_the_member_under_the_cursor` (`title-quoted`, `title-literal` and `tagline-quoted` cases). For each read it asserts exactly one `current.<member>` completion whose edit range runs from `current` to the cursor. It also asserts a hover naming the member, its declared type (nullable for `agent_pid`) and its description, and a definition on the member's key in the installed `current.yaml`. |
| R2-F1.2 | Folded `title`: hover and definition use the same expression as the quoted value | fixed | Same test, `title-folded` case, with the two reads on separate folded lines. |
| R2-F1.3 | Quoted `prompt` and a quoted `sections` value: hover exposes each declared type | fixed | Same test, `prompt-quoted` and `sections-quoted` cases. |
| R2-F1.4 | Literal and folded `start[].when`: completion, hover and definition match the quoted control | fixed | Same test, `start-when` case, with quoted, literal and folded guards split across lines as in the review's example. |
| R2-F1.5 | Quoted, literal and folded `info` with two interpolations: one suggestion per name, the interpolation under the cursor answers | fixed | Same test, `start-info` case, with both reads in one value in all three styles. Asserting exactly one completion catches the old duplicate, and asserting the second read's member catches the first-expression fallback. |
| R2-F1.6 | Folded `loop.until`: all three requests match the quoted control | fixed | Same test, `loop-until-quoted` and `loop-until-folded` cases. The quoted control also needed R2-F1.10. |
| R2-F1.7 | Folded `loop.gate[].when`: all three requests match the quoted control | fixed | Same test, `loop-gate-when` case (quoted and folded). |
| R2-F1.8 | Body interpolation and quoted sequence `start[].info`: typed answers kept, each matching name offered once | fixed | Same test, `sequence-start-info` case, plus `current_member_sites::body_interpolations_answer_once_per_read`. |
| R2-F1.9 | No-trigger body and unmarked PID text: no PID completion, hover or definition | clean | `current_member_sites::unidentified_documents_and_unmarked_text_get_no_pid_answer` covers every site above in a document no Claudine trigger selects, plus PID text without `{{ }}` in a Claudine title and body. None of these get a PID completion, typed hover or definition. |
| R2-F1.10 | Sweep: loop `while`/`until`/`gate[].when` predicates are typed as expressions in every scalar style | fixed | `overlay/event_views.rs` (`is_loop_predicate`) read these predicates as action data, so they had no expression answers. They are now read as expressions, covered by the R2-F1.6 and R2-F1.7 cases. |
| R2-F1.11 | Sweep: a `{{ }}` callback inside a folded collection block keeps hover, completion and semantic tokens | fixed | `collection_editor::callback_in_a_folded_block_keeps_hover_completion_and_tokens` failed before the change and passes now. Semantic tokens use the same cursor map (`locate`). |
| R2-F1.12 | Sweep: a type-definition argument written as a folded block gets a hover and is never edited through an inexact projection | fixed | `type_definition_arguments::a_folded_block_argument_is_hovered_but_not_edited` failed before the change. It also asserts that no edit is offered, so edits still require an exact map. |
| R2-F1.13 | Sweep: semantic tokens for an untyped stack `when` guard | clean | The guard gets no semantic tokens in any scalar style, quoted included, so this is not a layout-dependent loss. The spec's editor parity (criterion 5) covers types, completion and hover, which all now hold here. Diagnostics stay exact-only by design, and references and rename have no expression routing. |
| R2-F2 | A built-in member collision hides a second current extension. **Defect class:** a per-file refusal during host registration discarded a declaration whose name and keys had already been parsed, so the host-wide duplicate checks never saw it and their diagnostics vanished. | fixed | `prepare_one` in `darkmatter/lib/src/config/registration/namespaces.rs` now returns the parsed identity (name, mode and authored member positions) with every local refusal. `prepare_catalog` passes refused ordinary files to the duplicate-name check and refused `current` extensions to `duplicate_extensions`. A redeclared built-in member is reported only as built in, never also as repeated. Any refusal still rejects the whole host, and the error format is unchanged. The sweep fixed the same class for trigger labels and function catalogs (R2-F2.8–.9). Focused runs: Darkmatter registration/namespace filter 623 passed, Claudine registration/shipped/globals filter 341 passed, and Claudine CLI `registrations_command`/`installed_registration`/`current_pid::registration` 16 passed. The full gates are in the Outcome. |
| R2-F2.1 | Published `current.yaml` alone is accepted | clean | `host_namespaces::one_extension_alone_is_accepted`: no diagnostics, and the profile is published. |
| R2-F2.2 | Every offending built-in key in one file is reported | clean | `host_namespaces::a_built_in_member_alone_is_refused_at_its_key` reports only the built-in key at `current.yaml:7:5`. `every_built_in_member_an_extension_redeclares_is_refused_at_its_key` (two collisions in one file) still passes. |
| R2-F2.3 | Repeated `agent_pid` reports both roots and both members; renamed member keeps both root diagnostics | clean | `host_namespaces::a_repeated_member_is_refused_with_both_roots` reports both roots at 2:12 plus the members at `current.yaml:6:5` and `telemetry.yaml:5:5`. `a_disjoint_second_extension_is_refused_at_both_roots` (`project_pid`) reports only the two roots. |
| R2-F2.4 | Built-in key in either file plus repeated `agent_pid`: built-in, both roots and both members reported | fixed | `host_namespaces::a_built_in_member_in_the_first_extension_hides_no_collision` and `…_in_the_second_extension_…` assert each diagnostic as (file, line, column, kind) and that nothing is published. Both failed before the fix, reporting only the built-in key. |
| R2-F2.5 | Built-in key in both files plus repeated `agent_pid`: both built-ins, both roots and both members reported | fixed | `host_namespaces::built_in_members_in_both_extensions_hide_no_collision`. `time` appears once per file as a built-in diagnostic, not also as a repeated member. |
| R2-F2.6 | Disjoint `project_pid` plus built-in in `current.yaml`: built-in and both roots, no member diagnostic | fixed | `host_namespaces::a_built_in_member_beside_a_disjoint_second_extension_keeps_both_roots` failed before the fix. |
| R2-F2.7 | Standalone namespace loader and generated catalog controls unchanged | clean | The single-file Simplified Schema loader is untouched. `an_extension_record_round_trips_and_a_built_in_record_refuses_one` and `an_extension_record_breaking_the_rules_is_refused_at_its_entry` pass unchanged. `catalog.rs::from_host_record`/`from_globals_record` run fail-fast record checks with no cross-entry check over authored positions. |
| R2-F2.8 | Sweep: a trigger refused on its own (payload, identifying rule, unused declared type) still shares its `name` with the duplicate-label check | fixed | `darkmatter/lib/src/config/registration.rs` used to drop the label before `duplicate_labels` ran. `host_registration::a_trigger_refused_on_its_own_still_shares_its_label` failed before the fix. Library labels were already pushed before `declared_types` runs (clean). |
| R2-F2.9 | Sweep: a function catalog refused only for incomplete facts still takes part in the function and alias name-collision check | fixed | `load_functions` now returns the parsed set with its refusal. `host_registration_companions::an_incomplete_catalog_still_takes_part_in_the_name_check`, with the incomplete catalog first or second, failed before the fix. A catalog that does not load at all has no parsed names (clean). |
| R2-F2.10 | Sweep: an ordinary namespace refused locally (unresolved `$schema`, not one object, reserved name) still takes part in the duplicate-name check, and a locally refused `current` extension of any kind still yields both root refusals | fixed | `host_namespaces::a_namespace_refused_in_its_own_file_still_takes_part_in_duplicate_checks`, in both file orders. It includes pattern-key and `$extends` extensions. An invalid envelope, non-UTF-8 text or a non-namespace file has nothing parsed (clean). |
| R2-F2.11 | Sweep: unused `types` declarations in other namespace files when the catalog is refused | clean | This is a different class: a per-file check skipped because another file failed, not a cross-file duplicate check. The host is refused either way, and criterion 6's collision rules do not cover it. Enabling it would report the same import failure twice. |

### Outcome

**Complete**, in about 51 minutes.

- Parent findings: 2 = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Open findings: none. All instance and sweep rows are closed as fixed or clean.
- One unrelated failure: `darkmatter::l1 shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively::darkmatter_features` fails on `darkmatter/features/2026-11-30-log-entries/event.md`. That file is an in-progress draft from a separate feature, with uncommitted edits made outside this repair, and its `classification` schema does not parse. This repair touched neither the file nor the test.

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` | Fail-fast stopped on the unrelated corpus failure above. |
| `just test --max-fail 2` in `darkmatter/` | 18,846 of 18,847 passed and 10 skipped. The only failure was the corpus case above, and no test took 5 s or more. |
| `just lint` in `darkmatter/` | Passed, including the wasm32 check. |
| `just check-tier-coverage darkmatter` | 0 stranded. |
| `just test` in `claudine/` | 15,864 passed, 16 skipped, and no test took 5 s or more. |
| `just lint` in `claudine/` | Passed. |
| `just check-tier-coverage claudine` | 0 stranded. |

No cross-OS check was run. The changes are platform-neutral scalar-position and registration logic, tested with in-memory fixtures, with no path, process or `cfg` code.
