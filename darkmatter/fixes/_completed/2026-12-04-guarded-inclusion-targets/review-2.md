---
$schema: feature-review.yaml
ready: false
findings:
    - id: R2-F1
      priority: high
      description: Empty template segments hide available inclusion targets from approval discovery
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-12T20:53:20-08:00
spec: 2026-12-04-guarded-inclusion-targets/spec.md
implemented: true
description: A **fix** review of `2026-12-04-guarded-inclusion-targets/spec.md`
fix: 2026-12-04-guarded-inclusion-targets/review-2.md
previous: 2026-12-04-guarded-inclusion-targets/review-1.md
next: 2026-12-04-guarded-inclusion-targets/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-12T21:04:07-08:00"
---

# Review 2: Guarded inclusion targets

The fix is **not production ready**. Every recorded instance of the five
previous findings is fixed. One new sibling introduced by the discovery
repair mistakes an empty part of a filename template for an absent complete
target. It loses available children's commands during approval discovery and
rejects valid repeated inclusions during composition. The repair can stay
within the spec; no human decision is needed.

## Previous Finding Verification

The required instances below are the child rows of `review-1.md`'s Repair
Finding Ledger, including its late additions. There are no earlier reviews
or human rulings in this directory.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Collection selection reads pending command text during reference checks | R1-F1.1–R1-F1.18: four selection forms and both local consumers; own/block/map/filter gates; callback spans and binding; URL; inverse selection; pending source; Claudine and md wiring; escaped conditions | **verified fixed** | Reran every `reference_inclusion_targets::guarded_targets::pending_selections` test, the md pending-selection process test, and Claudine's independent-reference test. Read the shared pending-callback detector, decoded guard lookup, and collection source deferral. The public reference checks defer the undecidable copies, and composition supplies the final verdict. | Nothing from the recorded instances. |
| R1-F2 — Unquoted mixed targets bypass their guards | R1-F2.1–R1-F2.18: file/code/url across guard forms; quoted/whole controls; spaces and multiple expressions; scanner, strict parser, late-target classification, nullability, discovery, references, editor/graph consumers, other value-token readers, and the late mid-token case | **verified fixed** | Reran the guarded mixed-target cases, directive composition and analysis tests, cursor/directive-target unit tests, reference tests, CLI deny-all case, and 116 editor/graph scanner tests. Both leading and mid-token interpolations remain one target; guarded expressions stay unread when inactive. Other consumers inherit the corrected shared tokenizer. | Nothing from the recorded instances. The newly discovered empty-segment failure is in discovery's value classification, after tokenization. |
| R1-F3 — Unreached targets still deliver call advisories and fail denial policies | R1-F3.1–R1-F3.11: three directive owners, block/map/filter, active controls and locations, whole calls, references, discovery, ordinary interpolations and condition controls | **verified fixed** | Reran all `held_advisory_*` public tests and the CLI inactive/active denial test. Read precheck partitioning, held-warning storage, and delivery at the composition and reference boundaries. Inactive targets emit no call advisory; reached targets retain their warning and authored argument location; denial stops before target reads. Conditions and ordinary prose retain their existing checks. | Nothing. |
| R1-F4 — Constant-condition classification loses authored quoting and call syntax | R1-F4.1–R1-F4.10: six guard owners; escaped comparison and explicit call; exact denial; Claudine preview; operator/reads/interpolation/count controls; other semantic `and` consumers | **verified fixed** | Reran the owner/shape tests, condition unit tests, CLI exact-code tests, and Claudine preview parity. Decoded authored expressions retain location; spanned syntax distinguishes `&&` from explicit `and(...)`. Other `and` special cases judge evaluation semantics rather than authored constantness and need no change. | Nothing. |
| R1-F5 — Approval discovery suppresses target failures beyond the allowed lookup miss | R1-F5.1–R1-F5.14: whole/template evaluators × three directives × four guard forms; both collector branches; malformed child/path; legitimate absence; command-created files/data; per-copy malformed data; null-root URL; unbound collection local | **verified fixed** | Reran all `guarded_discovery_*` cases and the late-data/runtime controls. Read both typed retry boundaries and both collector consumers. Malformed existing data remains `data/malformed`; malformed child/path failures survive; absent/pending targets and collection locals keep the specified recovery. The ledger's exact null-root and unbound-local cases pass. | No original instance remains. R2-F1 is a new repair-induced sibling: applying the absence exception to a template component instead of its complete target. |

## Unblocked Findings

### R2-F1 — Empty template segments hide available inclusion targets from approval discovery

**Priority: high. Authority: spec.** “Mixed targets such as
`"{{dir}}/log.md"` remain path templates,” and Requirement 3 requires
“upfront approval for a command in an available child below a false guard.”
An optional empty filename suffix is a realistic template input. The
complete filename still names an existing child, but the approval walk
silently omits it. Repeated active inclusions then fail even when that
child contains no commands.

Defect class: recovery for an absent complete target is incorrectly selected
from the null or empty value of one component of a concrete target template.

In Darkmatter, [the discovery absence classifier](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:605)
evaluates an individual interpolation. Both
[quoted-template rewriting](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:291)
and [unquoted-target rewriting](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:683)
use its empty/null result to skip the target. The
[collector's excused-target check](darkmatter/lib/src/markdown/compose/preflight/collect.rs:1024)
then omits the unresolved template. The full path is never established,
although its literal text supplies a valid filename.

Approval discovery walks candidate child documents before shell commands
can run. Its saved graph records which file or URL each inclusion may
reach. Repeated inclusion checks compare the active target against that
record. A child edge is one such recorded parent-to-child link.

Create `child.md` containing `CHILD`, then compose:

```md
---
suffix: ""
names: [a]
$schema:
  suffix: string
  names: string[](required)
---
Intro

::map names
::file "./child{{ suffix }}.md" when="true"
::end-map

Outro
```

`md compose doc.md --output json` exits **1**, with `internal/bug` and no
document. The public compose error is `ShellExpansionError::NotPreApproved`,
wrapped with the authored inclusion location and item `names[0]`: the
repeated target was not found by preflight. Replacing the target with
`./child.md` exits **0** and includes `CHILD`. Removing the map also
composes successfully. The same CLI comparison fails for `::code` only
when repeated.

For the approval failure independently, give `child.md` this body:

```md
Child

::shell touch marker
```

Use `::file "./child{{ suffix }}.md" when="false"`. The public
[approval-discovery API](darkmatter/lib/src/markdown/compose/preflight/mod.rs) result has **zero commands and zero child
edges**. The literal `./child.md` control has **one command and one edge**
under the same false guard. No command was executed by this probe.

The sweep reused the existing guarded-inclusion fixture helpers and the
loopback remote responder. For local targets it used
`./child{{ suffix }}.md`; for remote targets an allowed loopback URL with
`{{ suffix }}` immediately before `guarded.md`. Each case changed the
suffix to `""` or `null`, with `suffix: string | null` in the schema.
Both quoted and unquoted targets were tested under an own false `when`,
false block, false map and filter region gates, positional filter predicate,
and map `filter=`, `while=`, and `until=`. Literal and whole-expression
fallback controls used the same files and guards.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R2-F1.1 | Quoted template evaluator → `::file` discovery | Empty/null segment; every guard/selection form above | No child edge or child command | Inspect the concrete existing child, including its commands, regardless of guard |
| R2-F1.2 | Unquoted template evaluator → `::file` discovery | Same | Same omission | Same inspection |
| R2-F1.3 | Quoted template evaluator → `::code` discovery | Same | No code target edge | Record the concrete target; do not read code content for commands |
| R2-F1.4 | Unquoted template evaluator → `::code` discovery | Same | Same omission | Same target edge |
| R2-F1.5 | Quoted template evaluator → `::url` discovery | Same, permitted loopback child | No child edge or child command | Inspect the allowed concrete remote child |
| R2-F1.6 | Unquoted template evaluator → `::url` discovery | Same | Same omission | Same inspection |
| R2-F1.7 | Markdown collector's excused-target decision (`::file` and `::url`) | Targets left unresolved by the two evaluators | Successfully returns an empty child graph | Preserve an available concrete target, rather than excusing its unresolved spelling |
| R2-F1.8 | Code collector's excused-target decision | Same | Successfully returns no code target | Preserve the concrete target |
| R2-F1.9 | Repeated file target matching in composition | Quoted/unquoted empty segment; reached map/filter copies and selecting callbacks | `NotPreApproved`; shipped md exits 1 for map case | Include `CHILD`, as the literal control does |
| R2-F1.10 | Repeated code target matching in composition | Same | Same refusal; shipped md exits 1 for map case | Render the existing file as code |
| R2-F1.11 | Repeated URL target matching in composition | Same, allowed loopback URL | Same refusal through the public API | Include the existing remote child |
| R2-F1.12 | Reference validation's independent target evaluator | Same reached map/filter templates, all three directives | Accepts the existing target with zero issues | Clean; preserve its handling |
| R2-F1.13 | Literal target controls | Same existing local/remote files and every guard form | Available child commands/edges retained; reached copies compose | Clean |
| R2-F1.14 | Whole-expression fallback controls | `suffix \|\| './child.md'`, or the corresponding full URL, quoted as one expression | Available child commands/edges retained under the four initial guard forms | Clean; absence of the suffix does not mean absence of the fallback result |
| R2-F1.15 | Whole-expression absent-target controls | A complete target evaluates to null/empty, quoted/unquoted | Existing guarded-inclusion tests preserve omission and reached warnings | Clean; retain this required behavior |
| R2-F1.16 | Typed failure and pending-local controls | Malformed existing JSON; missing data file; unbound local before copy expansion; earlier command writes a target | Previous-finding tests pass with their required outcomes | Clean; retain the R1-F5 repair's actual guarantees |

**Recommended repair:** decide whether the *complete target* is absent or
unresolvable. An empty component of a mixed template can contribute empty
text to an otherwise concrete path. Preserve discovery of that path and its
commands, while keeping genuine null/empty whole targets, typed local
misses, pending command reads, and unbound collection locals recoverable.
Do not weaken repeated-target matching to accept targets discovery missed.
This is a bounded correction at the existing evaluation/recovery boundary;
it needs no new syntax, general escaping layer, or public API change.
Add public preflight assertions for commands and target edges, and a reached
repeated-target control through the saved discovery graph. Update the new template
absence wording in the approval guide and repo skill to describe the
narrowed exception.

## Blocked Findings

None. R2-F1 has a repair within the specification and requires no author
ruling or later human-review item.

## Recurrence

R2-F1 repeats the overly broad discovery-exception class of **review-1.md,
R1-F5 — Approval discovery suppresses target failures beyond the allowed
lookup miss**. It is a regression introduced by the repair's new
`yields_no_value` helper, rather than an unchanged malformed-data instance.
The previous malformed-data sweep and every recorded child row are repaired.
The repair additionally tested null-root templates that name no usable URL,
but did not test a template whose empty component leaves an existing valid
filename. The two template evaluators, both collector consumers, and the
three repeated-target matching consumers all needed that control. They are
swept together above. This finding has a concrete boundary: establish the
full target and keep available-child discovery; it does not request a new
recovery framework.

## Verification and coverage

All verification ran on Linux. **432 existing tests passed** across five
canonical `just test-slice` runs, with none taking five seconds:

| Requirement or repair surface | Level and verification | Result |
|---|---|---|
| Composition table; nullable/quoted/mixed targets; guard ordering; collection scope; authored locations; dry-run deferrals; discovery failures and warnings; reference selection | L1 public API: guarded inclusion, directive composition, and guarded reference suites | 169 passed |
| Remote approval, denied hosts, failed fetches and request sharing; saved repeated-target checks; command-created files/data; JSON warning/denial; language-server event code/detail; md repair wiring | L1 public APIs, loopback transport, CLI processes, and language-server requests | 24 passed |
| Library/md/Claudine/preview parity and pending-selection preview wiring | L1 existing Claudine CLI fixtures | 9 passed |
| Constant classification, escaped values, complete token boundaries, authored sites, passive nullability | L1 unit/public analysis tests | 114 passed |
| Shared scanner's editor, graph, collection, shell, and semantic-token consumers | L1 language-server unit tests | 116 passed |

The longest selected existing test took 1.404 seconds. These are focused
results, not a claim that the entire package suites were rerun.

Additional temporary L1 probes used the existing declared
`guarded_inclusion` module and fixture helpers, then were removed without
changing the implementation or its tests. Two regression assertions failed
as expected: one required the available child's command to be discovered;
the other required its repeated inclusion to compose. Observation sweeps
recorded the full instance table, including the permitted remote child and
the clean literal/fallback controls. Eight direct shipped-md process probes
confirmed the local file/code repeated failures and their successful
literal/unrepeated controls. Probes used fixture-owned directories and
configuration, with no interactive approval or terminal windows.

The scratch evidence is in `/tmp/guarded-review2-*.log`,
`/tmp/guarded-review2-matrix-*.txt`,
`/tmp/guarded-review2-selections-*.txt`,
`/tmp/guarded-review2-runtime-sweep.txt`, and
`/tmp/guarded-review2-cli.json`. The reproduction and expected outcomes above
are the durable record.

Both `just check-tier-coverage darkmatter` and
`just check-tier-coverage claudine` passed with zero stranded tests. The
relevant integration modules are declared by their consolidated L1 targets;
the slice runs prove compilation and selection. L1 is appropriate for every
requirement here: file resolution, command discovery, composition, machine
diagnostics, previews, and language-server completion/validation. The spec
requires no terminal keyboard or emulator behavior needing L2/L3.

The input robustness matrix does not apply. These changes read Markdown
and expression grammar, not a new or changed configuration/file-format
loader. Existing data-loader errors are propagated through the target
boundary, and their typed outcomes were checked.

The required overview, directive, expression, approval, map/filter, event,
README, skills, and live-prompt updates are present. The implementation log
records caller-skill publication and both required live prompt previews;
this review inspected the guarded prompt source without adding internal
prompts to the normal suite. Historical phase notes describe intermediate
implementations, including the gaps review 1 repaired. No statement in the
implementation log or a separate implementation record was verified false
and requiring an in-place factual correction; the new regression is a code
finding, not a rewrite of those historical notes.

### Reported slow tests

This review's selected Linux tests and temporary probes were below five
seconds. The following measurements are carried from review 1 and its repair;
they were not remeasured here and do not block this Linux review:

| Reported tests/environment | Recorded measurements and attempts |
|---|---|
| New Claudine preview tests on Windows: `entry_point_parity::constant_false_shape_false_warns_in_the_preview` and `constant_false_shape_escaped_comparison_warns_in_the_preview` | 5.2 s and 7.6 s in the package run. The three `constant_false_shape_*` tests took 3.10, 3.23, and 3.28 s in the isolated group; per-name mapping not recorded. No code-change attempt recorded. |
| Earlier Windows/WSL `entry_point_parity::guarded_inclusion_*` | About 6.2 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| Windows Darkmatter `user_event_catalog::*` | Three tests, 5.3–6.7 s; individual names and isolated/after figures not recorded; no attempt recorded. Earlier runs reported 1 then 32 slow tests out of 14,609. |
| Windows Darkmatter CLI `schema_robustness_matrix::property_definition_column` | 5.6 s; isolated/after figures not recorded; no attempt recorded. |
| Windows DMLS `lifecycle_host_profile::resume_pacing::*` | Two tests, about 5.3 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| WSL Darkmatter `provider_network::incomplete_domain_is_fatal_on_all_three_surfaces` | 5.7 s; isolated/after figures not recorded; no attempt recorded. |
| WSL DMLS `edit_action_editor::claudine_*` | Two tests, 5.9–7.0 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| Earlier WSL DMLS `claudine_editor_parity`, `affected_refresh`, `claudine_task_guards`, `claudine_schema_discovery` | 16 tests of a 119-test slice at or above 5 s, up to 16 s; individual names and before/after figures not recorded; no attempt recorded. |
| WSL Claudine library | Four unnamed slow tests; durations and isolated/after figures not recorded; no attempt recorded. |
| Earlier WSL `validate_refs::compose_and_reference_commands_report_inclusion_failures_alike` and `dry_run_group_scope::*` | 5.6 s and 5–12 s respectively; remaining names and isolated/after figures not recorded; no attempt recorded. |
| Claudine CLI package runs on Windows, WSL, and macOS | Repair reports 778 Windows and 1,109 WSL slow tests, plus one unnamed macOS test. Earlier review reports Windows counts of 506 then 157, WSL 1,254, and one macOS test. Per-test inventories/durations were not supplied; no attempts recorded for these groups. |

## Repair

> **started at:** 2026-12-12T21:04:07-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | Empty template segments hide available inclusion targets from approval discovery. Class: approval discovery chooses absent-target recovery from the absence of one read inside a target expression (a template component, or a root read inside a larger expression) instead of from the complete target's value, and later matches the excusal by loose text. Sweep: `grep -n 'yields_no_value\|excused_targets\|pending_excused\|tolerated' darkmatter/lib/src` (2 `yields_no_value` callers, 3 `excused_targets` producers, 1 consumer closure feeding 2 collector branches), plus a read of every absent-target decision (`evaluate_inclusion_target`, `evaluate_late_target`, reference `build_node`, `reads_pending_target`, `skips_unresolved`) | fixed | Every child row is fixed or clean. Discovery now judges each guarded target token as a whole (`judge_guarded_target`, which replaces `yields_no_value` in `inline/interpolation.rs`), and excusals are matched by authored site plus exact decoded target (`ExcusedTarget` in `context/report.rs`, `guarded_miss` in `preflight/collect.rs`). Repeated-target matching in composition is unchanged and still refuses targets discovery missed. |
| R2-F1.1 | Quoted template evaluator → `::file` discovery, empty/null segment under every guard/selection form: inspect the concrete existing child and its commands | fixed | `guarded_inclusion::empty_segment_quoted_file_{own_guard,false_block,false_map,excluding_filter,map_filter,map_while,map_until}`: with suffix `""` and null, the preflight approval set and child edges equal the literal `./child.md` control (1 command, 1 edge). All returned `([], [], [])` before the fix. |
| R2-F1.2 | Unquoted template evaluator → `::file` discovery, same shapes: same inspection | fixed | `empty_segment_unquoted_file_*` (same 7 guard/selection forms), same assertion. |
| R2-F1.3 | Quoted template evaluator → `::code` discovery: record the concrete target edge without reading code content | fixed | `empty_segment_quoted_code_*` (7 forms): a code target edge equal to the literal control, and no command read from the code. |
| R2-F1.4 | Unquoted template evaluator → `::code` discovery: same target edge | fixed | `empty_segment_unquoted_code_*` (7 forms), same assertion. |
| R2-F1.5 | Quoted template evaluator → `::url` discovery, allowed loopback child: inspect the remote child | fixed | `empty_segment_quoted_url_*` (7 forms), served by the `network_approval::Responder` loopback at `/guarded.md`: the remote child's command and edge equal the literal URL control. |
| R2-F1.6 | Unquoted template evaluator → `::url` discovery: same inspection | fixed | `empty_segment_unquoted_url_*` (7 forms), same assertion. |
| R2-F1.7 | Markdown collector's excused-target decision (`::file`/`::url`): preserve an available concrete target instead of excusing its unresolved spelling | fixed | The `::file`/`::url` branch walks the rendered concrete target (rows .1, .2, .5, .6). `guarded_miss` now runs only on `resolve_target` errors and excuses only a `NoMatch` or an exactly matching site and target. Checked by reading `collect.rs` around lines 1094 and 1131: child open and processing errors never reach it. |
| R2-F1.8 | Code collector's excused-target decision: preserve the concrete target | fixed | The code branch uses the same `guarded_miss` (rows .3 and .4). |
| R2-F1.9 | Repeated `::file` target matching in composition (map/filter copies, selecting callbacks): include `CHILD` | fixed | `empty_segment_reached_copy_{quoted,unquoted}_file`: the review's `::map` reproduction and a `::filter` copy with `when="true"` and suffix `""` compose and include `CHILD`. |
| R2-F1.10 | Repeated `::code` target matching in composition: render the existing file as code | fixed | `empty_segment_reached_copy_{quoted,unquoted}_code`: the existing file is rendered as code. |
| R2-F1.11 | Repeated `::url` target matching in composition: include the existing remote child | fixed | `empty_segment_reached_copy_{quoted,unquoted}_url`: the loopback child is included. |
| R2-F1.12 | Reference validation's independent target evaluator: stays clean with zero issues | clean | New `reference_inclusion_targets::guarded_targets::a_reached_template_with_an_empty_segment_is_its_concrete_target` covers all three directives, quoted and unquoted. Explicit validation and the compose reference check both record the concrete target, with zero issues. The evaluator was not changed. |
| R2-F1.13 | Literal target controls under every guard form: commands/edges retained, reached copies compose | clean | Every `empty_segment_*` row also asserts the literal control. |
| R2-F1.14 | Whole-expression fallback controls (`suffix \|\| './child.md'`, full URL): commands/edges retained | clean | Every `empty_segment_*` row also asserts the `"{{ suffix \\|\\| '<literal>' }}"` fallback control. |
| R2-F1.15 | Whole-expression absent-target controls (null/empty complete target, quoted/unquoted): omission and reached warnings retained | clean | Existing whole-value null/empty tests pass unchanged (for example `guarded_inclusion_a_guarded_null_or_empty_target_composes_without_a_warning`), within the 187-test `guarded_inclusion::` slice and the full suite. A whole value that is null or `""` is still `TargetVerdict::Skip`. |
| R2-F1.16 | Typed failure and pending-local controls (malformed JSON, missing data file, unbound local before copy expansion, command-written target): R1-F5 outcomes retained | clean | The malformed-data rows, `guarded_discovery_reports_a_malformed_data_target_per_collection_copy`, `guarded_discovery_excuses_a_whole_target_from_a_data_file_not_yet_written`, and the command-created target tests pass. New `empty_segment_a_missing_copy_leaves_its_sibling_available`. An unbound collection local is still skipped: it is told apart from an absent property by new `collection_blocks::scopes::body_bindings`, with unit test `scopes::tests::body_bindings_name_each_region_body_frame`. |
| R2-F1.17 | Found by sweep: a whole-value target whose expression reads an absent root but still evaluates to a concrete value (`{{ concat(missing, './a.md') }}`) is skipped by `yields_no_value`: judge the complete value, keeping unbound collection locals recoverable | fixed | A whole value that reads an absent root but yields a concrete value is now walked. New `empty_segment_an_absent_property_is_judged_by_the_complete_target` includes `{{ './child' + (undeclared ? '-x' : '') + '.md' }}`, which failed before the fix. Decision: only an unbound collection local, or an evaluation that fails while reading a valueless root, still skips. The rejected alternative was skipping on any missing root, which is the defect itself. |
| R2-F1.18 | Found by sweep: a template component reading an absent (non-collection-local) property is skipped although composition renders it as empty text: establish the complete target | fixed | The same test covers undeclared and schema-declared-but-omitted template segments, quoted and unquoted: each walks `child.md` with 1 command and 1 edge. |
| R2-F1.19 | Found by sweep: the collector's `guarded_miss` excuses any directive whose raw target merely *contains* a pooled excused text (expression or token): match the excusal to its own complete target | fixed | Substring matching is gone. Each excusal carries the authored site and the decoded complete target, and `ExcusedTarget::excuses` requires both to match. New `empty_segment_an_excusal_names_only_its_own_target`: next to an excused `::url "{{ focus }}"`, a different guarded target containing the same text now fails with `transclude/malformed-path`. Before the fix it was silently excused. Rejected alternative: matching on text alone, which lets two sites with identical text excuse each other. |
| R2-F1.20 | Found by sweep: `pending_excused` (target and body passes) records a template's late component text; the pending-command recovery is legitimate and must keep working with the corrected matching | fixed | Both `pending_excused` producers now record the enclosing complete token (`GuardedTokens::excused`). New `empty_segment_a_target_waiting_on_a_command_stays_excused` covers whole and template targets, quoted and unquoted: the command is still offered and nothing is walked. |
| R2-F1.21 | Found by sweep: `excusable_target_failure` retry for a template component (lookup miss, unavailable, pending observation): legitimate typed recovery, keep it and its identity consistent with R2-F1.19 | fixed | The retries in both passes still require `excusable_target_failure`, and now record the whole enclosing token, not the component. Covered by the missing-data-file and pending tests (.16, .20). |
| R2-F1.22 | Found by sweep: null-root template URL (`{{ dir }}/notes.md` under `when="dir"`, an R1-F5 required row) must stay silent under its guard once the template is rendered | fixed | `guarded_inclusion_an_unquoted_mixed_target_with_a_null_root_is_silent_under_its_guard` passes unchanged. A rendered template with a no-value segment (`TargetVerdict::Render { no_value: true }`) is recorded as its rendered complete target, and is excused only for a `resolve_target` failure at its own site. |
| R2-F1.23 | Found by sweep: other absent-target deciders (`evaluate_inclusion_target`, `evaluate_late_target`, reference `build_node`, `reads_pending_target`, `skips_unresolved`) decide from the complete target: confirm clean | clean | Read each one. `evaluate_inclusion_target` returns `Absent` only when `whole.is_some()`. `evaluate_late_target` and reference `build_node` go through it. `reads_pending_target` concerns only pending frontmatter roots. `skips_unresolved` judges the complete target's resolution error. None decides absence from a component. |
| R2-F1.24 | Approval guide and repo skill wording of the template-absence exception: describe the narrowed rule | fixed | Updated `darkmatter/docs/inline/preflight-checks.md` (the paragraph at lines 88-104, with the `./child{{ suffix }}.md` example and the `/notes.md` case, plus its Mermaid label) and `.claude/skills/darkmatter/compose.md` (around lines 731-739). `SKILL.md` has no such wording. The caller skill `use-darkmatter` says only that a guarded target naming no file is skipped, which is still accurate, so `just publish-skills` was not needed. |

> **inventory complete:** 25 rows

### Outcome

**Complete.** Elapsed: about 45 minutes (21:04 to 21:49).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All 24 child rows are closed: 18 fixed and 6 clean. No rows remain open and no tests are slow.

Final verification (Linux unless named):

- `just test` in `darkmatter`: 21,013 passed, 0 failed, none at or above 5 s (darkmatter 14,877; darkmatter-cli 3,410; darkmatter-lsp 2,699; zed-dmls-cli 27).
- `just lint` in `darkmatter`: clean.
- `just check-tier-coverage darkmatter`: 0 stranded.
- Claudine `just test-slice 'test(/^entry_point_parity::/) | test(/^dry_run_independent_references::/)'`: 100 passed.
- Cross-OS check (applies because darkmatter has more than three dependent packages; no path or OS-specific code changed). `just cross-check darkmatter`, the `darkmatter` package's L1 suite only (not darkmatter-cli or darkmatter-lsp):
        - Windows (build-win): 14,810 passed, 0 failed, none slow.
        - WSL (build-wsl): 14,877 passed, 0 failed, none slow.
        - macOS (bolt): 14,878 passed, 0 failed, none slow.
