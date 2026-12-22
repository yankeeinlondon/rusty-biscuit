---
$schema: feature-review.yaml
ready: false
findings:
    - id: R3-F1
      priority: high
      description: Quoted mixed targets become directive syntax during approval discovery
      result: fixed
    - id: R3-F2
      priority: medium
      description: An absent property hides an unrelated malformed-data failure during discovery
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-12T21:45:47-08:00
spec: 2026-12-04-guarded-inclusion-targets/spec.md
implemented: true
description: A **fix** review of `2026-12-04-guarded-inclusion-targets/spec.md`
fix: 2026-12-04-guarded-inclusion-targets/review-3.md
previous: 2026-12-04-guarded-inclusion-targets/review-2.md
next: 2026-12-04-guarded-inclusion-targets/review-4.md
implemented-by: claude/opus
repaired-on: "2026-12-12T21:56:54-08:00"
---

# Review 3: Guarded inclusion targets

The fix is **not production ready**. Every required instance in the previous
repair ledger is fixed. Two additional siblings remain: quoted templates
can turn punctuation in a filename into directive syntax during approval
discovery, and an omitted property can hide a malformed-data error. Both
repairs fit the specification and require no human decision.

## Previous Finding Verification

Neither earlier review contains human rulings or blocked findings. Review 2
closed the recorded instances of all five Review 1 findings. This review
checked those repairs again and verified all 24 child rows of Review 2's
Repair Finding Ledger. A newly found sibling is distinguished below from an
original instance that was only partly repaired.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Collection selection reads pending command text during reference checks | R1-F1.1–R1-F1.18: selection callbacks, guard decoding, binding, pending sources, and caller wiring | **verified fixed** | All `reference_inclusion_targets` tests passed, including `pending_selections`; md's pending-selection process test and Claudine's independent-reference preview test passed. Read the callback detector and pending-source deferral. | None of the recorded instances. |
| R1-F2 — Unquoted mixed targets bypass their guards | R1-F2.1–R1-F2.18: leading/mid-token templates, guards, scanner/parser, early rewrite, references, and shared consumers | **verified fixed** | Guarded-inclusion, directive composition/analysis, shared cursor and target unit tests, reference tests, and the CLI deny-all case passed. Unquoted templates preserve their suffix and spaces. | R3-F1 is an additional quoted-template sibling at the rewrite-to-parser boundary; the recorded unquoted cases remain fixed. |
| R1-F3 — Unreached targets still deliver call advisories and fail denial policies | R1-F3.1–R1-F3.11: inactive/active target advisories, denial, references, discovery, and condition/prose controls | **verified fixed** | Every `held_advisory_*` test and both CLI inactive/active denial tests passed. Read the held-warning partition and delivery at reached inclusion sites. | Nothing. |
| R1-F4 — Constant-condition classification loses authored quoting and call syntax | R1-F4.1–R1-F4.10: guard owners, escaped expressions, operator/call distinction, denial, and preview | **verified fixed** | Condition unit tests, guarded-inclusion owner/shape tests, CLI exact-code tests, and Claudine's three shape previews passed. The classifier reads decoded, spanned syntax. | Nothing. |
| R1-F5 — Approval discovery suppresses target failures beyond the allowed lookup miss | R1-F5.1–R1-F5.14: malformed data, typed misses, child/path failures, collection locals, pending reads, and null-root URL | **verified fixed** | All original `guarded_discovery_*` tests passed, including malformed data per copy. The typed retry helper rejects malformed data and other non-excusable causes. | R3-F2 is a repair-induced sibling: a new preliminary classifier bypasses that typed helper when an unrelated property is absent. No original malformed-data row regressed. |
| R2-F1 — Empty template segments hide available inclusion targets from approval discovery | **R2-F1.1–R2-F1.24**, verified as detailed below | **verified fixed** | All 187 `guarded_inclusion` tests and the new reference control passed; read both collector branches and every absence decision listed in the ledger. | None of the required empty-segment, fallback, identity, or pending-target instances. R3-F1 and R3-F2 are additional inputs, not partial repairs of the recorded reproductions. |

Verification of the complete Review 2 child inventory:

| Required child rows | Evidence and result |
|---|---|
| R2-F1.1–R2-F1.6 | All 42 `empty_segment_{quoted,unquoted}_{file,code,url}_*` tests passed: empty/null segments under seven guard/selection forms retain the same commands and edges as the literal controls. |
| R2-F1.7–R2-F1.8 | Read the Markdown and code collector branches. They resolve the rendered complete target before considering an excusal; failures opening or processing a child do not enter `guarded_miss`. The preceding public tests verify both edge consumers. |
| R2-F1.9–R2-F1.11 | All six `empty_segment_reached_copy_*` tests passed for map and filter copies through the saved discovery graph. |
| R2-F1.12–R2-F1.14 | The independent reference test passed for all three directives and both quoting forms. Every discovery row also checks literal and whole-expression fallback controls. |
| R2-F1.15–R2-F1.16 | Whole null/empty target tests, original typed-error controls, pending-local cases, command-created target/data cases, and `empty_segment_a_missing_copy_leaves_its_sibling_available` passed. |
| R2-F1.17–R2-F1.18 | `empty_segment_an_absent_property_is_judged_by_the_complete_target` passed for omitted declared/undeclared segments and the concrete whole-expression result. |
| R2-F1.19 | `empty_segment_an_excusal_names_only_its_own_target` passed. Read `ExcusedTarget::excuses`: a placed token requires its own authored start and exact decoded complete target. |
| R2-F1.20–R2-F1.21 | `empty_segment_a_target_waiting_on_a_command_stays_excused` and missing-data controls passed. Both pending producers and both typed retries record the enclosing complete token. |
| R2-F1.22 | The unchanged null-root mixed-target test passed for all directives, quoted/unquoted, under deny-all. |
| R2-F1.23 | Read `evaluate_inclusion_target`, `evaluate_late_target`, reference `build_node`, `reads_pending_target`, and `skips_unresolved`. These judge the complete value or its typed resolution, rather than treating one empty template segment as an absent target. |
| R2-F1.24 | The approval guide and repo skill now distinguish an empty segment from an absent complete target and retain the `child{{ suffix }}.md` example. The caller skill's narrower wording remains accurate. The separate new recovery defect in R3-F2 also requires correcting the repo skill's recovery description. |

## Unblocked Findings

### R3-F1 — Quoted mixed targets become directive syntax during approval discovery

**Priority: high. Authority: spec.** The whole-expression/quoting decision
requires: “An interpolated result stays data, so a path containing quotes,
spaces, or directive-like text cannot introduce a new option or directive.”
A normal filename containing a possessive apostrophe and a space fails the
shipped command even though the file exists. This is an additional sibling
of R1-F2's failure to preserve a mixed target as one argument.

Defect class: a quoted path template is interpolated as ordinary body text,
then parsed again as directive syntax instead of being preserved as one
target value.

In Darkmatter,
[the early target rewrite](darkmatter/lib/src/markdown/compose/directive_targets.rs:519)
encodes whole expressions and unquoted templates, but explicitly leaves
quoted templates to
[ordinary body interpolation](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:235).
During discovery, that inserts the value inside the authored quotes without
encoding the complete target. The
[quoted-value reader](darkmatter/lib/src/markdown/compose/parse_utils.rs:365)
then treats a matching quote followed by whitespace as a closing delimiter.
The remaining filename is read as an option. Data-range tracking prevents
new directive keywords but does not protect this token boundary.

Create `notes/authors' notes.md` containing `CHILD`, then compose:

```md
---
name: authors' notes
---
Intro

::file './notes/{{ name }}.md' when="true"

Outro
```

`md compose doc.md --output json` exits **1**, returns no document, and
reports `directive/malformed` (`Expected '=', found '.'`) at the authored
inclusion. Unquoting the same template, or making it a whole expression
such as `"{{ './notes/' + name + '.md' }}"`, exits **0** and includes the
file. `::code` has the same failure and successful controls. A containing
Markdown child also fails at its own authored inclusion.

The sweep used the existing temporary-file and loopback fixtures. It varied
only the name: `plain notes` (control), `authors' notes`, and `the "final"
report`. Local targets used `./notes/{{ name }}.md`; remote targets put
the same value in the fragment of the allowed loopback `/guarded.md` URL,
so a successful discovery still read the same command-bearing child. Both
quote delimiters, the opposite-quote control, unquoted templates, and whole
expressions were checked under own `when`, block/map gates, positional
filter, and map `filter=`, `while=`, and `until=`. Every matching-quote
failure reproduced under all seven forms.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R3-F1.1 | Quoted template rewrite → file discovery | Matching apostrophe/double quote followed by space; all seven guard forms | `directive/malformed`; child commands are not offered | Preserve the complete path and discover the existing child's commands |
| R3-F1.2 | Quoted template rewrite → code discovery | Same | Same parse failure; no target edge | Preserve the target edge without reading code for commands |
| R3-F1.3 | Quoted template rewrite → URL discovery | Same, allowed loopback child | Same parse failure before the child can be walked | Preserve the URL and discover the permitted child's commands |
| R3-F1.4 | Strict directive parser and both collector consumers | Rendered targets from .1–.3 | Filename suffix becomes an option; discovery aborts | Pass one encoded data token to the existing parser |
| R3-F1.5 | Unquoted-template rewrite, all three directives | Identical values and guard forms | **Clean:** command/target edges retained | Keep the existing encoding |
| R3-F1.6 | Whole-expression rewrite, all three directives | Identical complete path/URL supplied as one value | **Clean:** command/target edges retained | Keep the existing encoding |
| R3-F1.7 | Quoted-template controls, all three directives | Spaces without matching quote; opposite quote; `O'Brien` without whitespace after the quote | **Clean:** discovery retains the target | Preserve these results |
| R3-F1.8 | Reached late-target evaluator and direct composition | Both failing quote/name pairs; all three directives; own/map/filter occurrences | **Clean:** direct composition includes the intended local/remote content | Preserve late evaluation and value handling |
| R3-F1.9 | Reference graph's independent late-target evaluator | Same as .8, explicit validation and compose's reference check | **Clean:** 36 public checks return zero issues and retain the full target; remote verification remains disabled as configured | Preserve the complete reference |
| R3-F1.10 | Recursive discovery and shipped CLI | Existing wrapper child containing the local file/code reproductions | Same located parse failure in `wrapper.md` | Compose the child as the literal/whole-value control does |

**Recommended repair:** reuse the existing complete-target evaluator and
encoder for quoted templates during discovery as well. Preserve guard
timing, authored locations, pending reads, and literal-token behavior. The
existing evaluator already handles mixed templates; this needs no new
escaping language or permissive parser. Add public approval assertions for
both quote delimiters and a representative shipped-CLI case, keeping the
clean late/reference and unquoted/whole controls.

### R3-F2 — An absent property hides an unrelated malformed-data failure during discovery

**Priority: medium. Authority: spec.** Discovery must use “the resolver's
typed failure” and preserve “errors that make discovery unable to establish
a target or command shape.” An optional omitted filename prefix plus a
malformed existing data file is an unusual but plausible document. The new
root-absence shortcut suppresses the data error even though the same target
with the prefix explicitly empty correctly fails. This is a repair-induced
sibling of R1-F5 and R2-F1's overly broad discovery exceptions.

Defect class: a missing-property observation is used as the cause of an
evaluation failure, bypassing classification of the actual typed error.

In Darkmatter,
[the guarded-target judge](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:765)
returns `Skip` for **any** failed expression that also recorded a missing
root: `(value.is_err() && !roots.is_empty())`. That does not establish why
evaluation failed. A later `load_data` can have opened an existing file and
returned `DataError::Malformed`. Discovery skips the token before
`excusable_target_failure` can reject that cause.

With `bad.json` containing `{ bad json`, compose:

```md
---
$schema:
  prefix: string
---
Intro

::file "{{ load_data(prefix + 'bad.json').path }}" when="false"

Outro
```

The public approval API returns an empty successful discovery. The shipped
`md compose --output json` exits **0** with only `condition/always-false`.
Setting `prefix: ''`, setting `prefix: null`, or spelling the same source
as `(prefix || '') + 'bad.json'` instead returns **`data/malformed`** and
exits **1**. All versions read the same existing malformed file. A wrapper
child reproduces the silent success as well.

The sweep checked all three directives, quoted/unquoted whole targets and
mixed templates, under the same seven guard/selection forms as R3-F1.
It compared an omitted declared property, an omitted undeclared property,
explicit null, and explicit empty string. It also moved the property read
into a separate interpolation and used an explicit fallback. The test data
loader itself was unchanged; this is a target-recovery decision, not a
new file-format parsing defect.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R3-F2.1 | Whole-target selector, quoted | Missing prefix read inside the malformed-data expression; all directives/guards | Successful empty discovery | Located `data/malformed` |
| R3-F2.2 | Whole-target selector, unquoted | Same | Same suppression | Same typed failure |
| R3-F2.3 | Template selector, quoted body pass | Same expression inside `./{{ … }}` | Same suppression | Same typed failure |
| R3-F2.4 | Template selector, unquoted target pass | Same | Same suppression | Same typed failure |
| R3-F2.5 | Shared `TargetJudge` failure classification | Omitted schema-declared and undeclared roots | Both cause `Skip`, regardless of the actual error | Exempt unbound collection locals or typed recoverable causes; do not infer a cause from the root list |
| R3-F2.6 | Markdown collector's `guarded_miss`, file and URL | Tokens excused by .1–.4 | Successful empty child graph | Propagate the original data failure before resolution |
| R3-F2.7 | Code collector's `guarded_miss` | Same | Successful empty target graph | Same propagation |
| R3-F2.8 | Typed retry decisions in both interpolation passes | Malformed-data control without the root shortcut | **Clean:** `excusable_target_failure` rejects malformed data; original malformed/per-copy tests pass | Keep this existing typed boundary |
| R3-F2.9 | Other property/value arrangements | Explicit null/empty prefix, fallback, or separate prefix interpolation; all directives/guards | **Clean:** every malformed-file case returns `data/malformed` | Make omitted-prefix cases agree |
| R3-F2.10 | Genuine absence and concrete-result controls | Same absent prefix with valid JSON or a missing JSON file | **Clean:** valid local child is discovered; typed lookup miss is excused | Preserve concrete results and legitimate missing-file recovery |
| R3-F2.11 | Reached target evaluator and reference consumer | Same target expression; active versus inactive guard | **Clean by invariant:** both use `evaluate_inclusion_target` without `TargetJudge` or root-based error recovery; active errors propagate, inactive targets are unread. Existing reached-failure and guard-order tests pass | Preserve this behavior |
| R3-F2.12 | Approval guide and repo skill projection | Rule for malformed data versus an absent root | Guide says malformed data remains fatal; repo skill describes the broad root shortcut and also promises every other failure remains fatal | Describe the corrected typed exception consistently |

**Recommended repair:** stop treating any missing root as grounds to
discard an unrelated evaluation error. Keep the separate unbound
collection-local rule and the existing typed retry helper. Restrict any
remaining no-value recovery to a cause that actually establishes that
condition. Retain the concrete omitted-prefix control and the original
malformed/per-copy controls. Update the new judge's comments and the repo
skill accordingly; no new recovery framework is needed.

## Blocked Findings

None. Both findings have bounded repairs within the existing decisions.

## Recurrence

- **R3-F1, review-1.md R1-F2:** an additional mixed-target token-boundary
  sibling the earlier sweep missed. Its recorded quoted controls checked
  missing data and guard handling, not values containing a matching quote
  followed by whitespace. The unquoted repair encodes a complete target,
  but leaves the quoted-template rewrite on the ordinary body path. The
  sweep above covers both rewrite paths, the strict parser, both
  collectors, late composition, references, and recursive discovery.
- **R3-F2, review-1.md R1-F5 and review-2.md R2-F1:** a new regression in
  the most recent repair's `judge_guarded_target`, not an unchanged
  original malformed-file instance. The repair added a missing-root
  shortcut alongside typed recovery. Its sweep checked concrete results
  from absent properties and malformed data separately, but did not check
  a missing property read before a different operation failed. Both
  template evaluators and both collector decisions are included now.

The discovery-exception class has recurred as repairs introduced new
classifiers. R3-F2 is medium because the combined input is unusual; adding
another generalized recovery layer would be disproportionate. The boundary
is already defined: preserve complete concrete targets, unbound collection
locals, and typed allowed recovery, while retaining other typed errors.

## Verification and coverage

All new verification ran on Linux. Four canonical `just test-slice` runs
passed **427 existing-test executions (426 distinct tests)**:

| Requirement or surface | Verification level and selected evidence | Result |
|---|---|---|
| Spec table, guard/target ordering, nullable and mixed targets, collection scope, advisory delivery, discovery exceptions, and all Review 2 repair rows | L1 public composition/preflight APIs: `guarded_inclusion` plus the new reference control | 188 passed |
| Reference selection/defer behavior, target values and passive analysis, command approval, repeated-target matching, allowed/denied remote children, and shared fetch runtime | L1 public APIs: `reference_inclusion_targets`, `directive_targets_compose`, `directive_target_analysis`, `collection_discovery`, `network_approval` | 82 passed |
| Machine warning/detail/location, exact-code denial and lifecycle handler, CLI reference/graph wiring, late data, grammar/constant classification, and language-server completion/validation | L1 unit tests, CLI processes, and language-server requests selected in `/tmp/guarded-review3-wiring.log` | 147 passed |
| Library/md/Claudine preview parity and pending-selection reference wiring | L1 existing Claudine CLI fixtures: guarded/constant entry-point cases and independent selection preview | 10 passed |

Temporary L1 observations reused the existing declared `guarded_inclusion`
test module and fixture helpers. They swept the two classes through public
API results, including 36 independent reference checks. Their printed
results reproduce the failures above; their successful test statuses are
not regression assertions that the defective behavior is correct. All
temporary source additions were removed, restoring the original test file
byte for byte. Twelve shipped-md process probes independently checked the
local failures, controls, and wrapper-child cases. No probe executed a
shell command or opened a terminal/browser window.

The durable reproductions and instance tables are above. Scratch evidence:
`/tmp/guarded-review3-primary.log`, `guarded-review3-library.log`,
`guarded-review3-wiring.log`, `guarded-review3-claudine.log`,
`guarded-review3-sweep.log`, `guarded-review3-missing-root.log`,
`guarded-review3-cli.json`, and `guarded-review3-nested.json`, all under
`/tmp/`.

Both `just check-tier-coverage darkmatter` and
`just check-tier-coverage claudine` passed with zero stranded tests. The
relevant L1 modules are declared in their consolidated targets, and the
slice runs prove selection. L1 is appropriate for these requirements:
composition, resolution, command discovery, machine diagnostics, previews,
and editor requests require no terminal input encoder or emulator
rendering evidence. There is no missing L2/L3 requirement.

The input robustness matrix does not apply: this work changes Markdown and
expression grammar, not a configuration or file-format loader. The data
error probes exercise propagation of an existing loader's public error.

The required overview, directive, expression, approval, map/filter, event,
README, caller/repo skill, and live-prompt changes are present. The
implementation record contains the two required live prompt previews and
caller-skill publication. This review inspected the live guarded prompt
without adding internal prompts to ordinary tests. The only verified false
statement corrected in that record is its unqualified claim that a quoted
template is safe; the dated correction explains the public API and shipped
CLI evidence. The spec was not edited.

### Reported slow tests

No selected test or temporary probe in this Linux review took five seconds.
Earlier measurements below are carried forward as reported, not remeasured
or treated as new findings. Review 2's later repair reports no slow tests in
its Linux suite or its three cross-OS Darkmatter-library runs; that does
not replace measurements for the other packages and earlier runs.

| Reported tests/environment | Recorded measurements and attempts |
|---|---|
| Windows Claudine previews: `entry_point_parity::constant_false_shape_false_warns_in_the_preview` and `constant_false_shape_escaped_comparison_warns_in_the_preview` | 5.2 s and 7.6 s in the package run. Three `constant_false_shape_*` tests took 3.10, 3.23, and 3.28 s in the isolated group; per-name mapping not recorded. No code-change attempt recorded. |
| Earlier Windows/WSL `entry_point_parity::guarded_inclusion_*` | About 6.2 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| Windows Darkmatter `user_event_catalog::*` | Three tests, 5.3–6.7 s; individual names and isolated/after figures not recorded; no attempt recorded. Earlier runs reported 1 then 32 slow tests out of 14,609. |
| Windows Darkmatter CLI `schema_robustness_matrix::property_definition_column` | 5.6 s; isolated/after figures not recorded; no attempt recorded. |
| Windows DMLS `lifecycle_host_profile::resume_pacing::*` | Two tests, about 5.3 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| WSL Darkmatter `provider_network::incomplete_domain_is_fatal_on_all_three_surfaces` | 5.7 s; isolated/after figures not recorded; no attempt recorded. |
| WSL DMLS `edit_action_editor::claudine_*` | Two tests, 5.9–7.0 s; individual names and isolated/after figures not recorded; no attempt recorded. |
| Earlier WSL DMLS `claudine_editor_parity`, `affected_refresh`, `claudine_task_guards`, `claudine_schema_discovery` | 16 tests of a 119-test slice at or above 5 s, up to 16 s; individual names and before/after figures not recorded; no attempt recorded. |
| WSL Claudine library | Four unnamed slow tests; durations and isolated/after figures not recorded; no attempt recorded. |
| Earlier WSL `validate_refs::compose_and_reference_commands_report_inclusion_failures_alike` and `dry_run_group_scope::*` | 5.6 s and 5–12 s respectively; remaining names and isolated/after figures not recorded; no attempt recorded. |
| Claudine CLI package runs on Windows, WSL, and macOS | Earlier repair reports 778 Windows and 1,109 WSL slow tests, plus one unnamed macOS test. Earlier review reports Windows counts of 506 then 157, WSL 1,254, and one macOS test. Per-test inventories/durations were not supplied; no attempts recorded for these groups. |

## Repair

> **started at:** 2026-12-12T21:56:54-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Quoted mixed targets become directive syntax during approval discovery. Class: an interpolated value inside a quoted inclusion-target template is pasted as raw text between the authored quotes and re-parsed, so its own quote characters can end the token. Sweep: every caller of the early target rewrite, the body pass, the strict parser, both collectors, collection expansion, late/reference evaluators, and shell candidates (read-only sweep, 10 sites) | fixed | Every child row closed. `rewrite_directive_targets` (`darkmatter/lib/src/markdown/compose/directive_targets.rs:545`) now has one template arm: quoted and unquoted templates go through `evaluate_inclusion_target` and `encode_target_token`. No new escaping or parser change. With the old `continue` arm restored, the new tests at every level fail with `Expected '=', found '.'`. |
| R3-F1.1 | Quoted template → file discovery, both matching quotes, seven guard forms: discover the existing child's commands | fixed | `guarded_inclusion::quoted_name_file_*` (14 rows: 7 guard forms × apostrophe/double quote; local `"` rows are `cfg(not(windows))` because Windows forbids `"` in names, and the URL rows cover that delimiter there). Each row equals the literal-path discovery result. |
| R3-F1.2 | Quoted template → code discovery: keep the target edge without reading code | fixed | `guarded_inclusion::quoted_name_code_*` (14 rows): target edge kept, no command read from code. |
| R3-F1.3 | Quoted template → URL discovery: discover the permitted loopback child | fixed | `guarded_inclusion::quoted_name_url_*` (14 rows): name in the fragment of loopback `/guarded.md#`; child commands discovered. |
| R3-F1.4 | Strict directive parser and both collectors: receive one encoded data token | fixed | The parser is unchanged and now receives one encoded token; covered by the 42 `quoted_name_*` rows through both collectors. |
| R3-F1.5 | Unquoted-template rewrite control: keep encoding | clean | Every `quoted_name_*` row also asserts the unquoted template gives the same result. |
| R3-F1.6 | Whole-expression rewrite control: keep encoding | clean | Every `quoted_name_*` row also asserts the whole expression gives the same result. |
| R3-F1.7 | Quoted controls (spaces, opposite quote, `O'Brien`): keep discovery result | clean | `quoted_name_controls_{file,code,url}`: `plain notes` in both quotes, `authors' notes` in `"`, `O'Brien` in `'`. |
| R3-F1.8 | Late-target evaluator and direct composition of guarded targets: keep intended content | clean | `directive_targets_compose::a_quoted_name_composes_*` (own `when="true"`, `::block`, `::filter`); existing `empty_segment_reached_copy_*` and `guarded_inclusion_target_after_a_command_sees_its_write` pass. |
| R3-F1.9 | Reference graph's late-target evaluator: keep the complete reference | clean | `reference_inclusion_targets::guarded_targets::a_quoted_template_whose_value_holds_its_quote_is_one_reference` (guarded rows). |
| R3-F1.10 | Recursive discovery and shipped CLI (wrapper child): compose like the controls | fixed | CLI `compose_transclusion::compose_a_quoted_template_whose_value_holds_its_quote`: real `md compose --output json`, direct and through a wrapper child, outcome success with `[Intro, CHILD, Outro]`. |
| R3-F1.11 | Unguarded quoted template in ordinary composition (no guard; all three directives): the sweep found the early rewrite skips it and the body pass breaks it; expected one target | fixed | `directive_targets_compose::a_quoted_name_composes_{file,code,url}_{apostrophe,double_quote}` include the child from an unguarded line. |
| R3-F1.12 | Quoted template in an unrestricted `::map` body (no selection condition): same body-pass path; expected one target per copy | fixed | `a_quoted_name_in_an_unrestricted_map_is_one_target_per_copy_{file,code,url}`: each copy's child in item order. |
| R3-F1.13 | Reference graph `build_node` for an unguarded quoted template (`md validate refs`): parses the body-pass text; expected the complete reference | fixed | The same reference test covers the unguarded line, explicitly and through compose's reference check: one complete target, zero issues. |
| R3-F1.14 | Pending command-created target reads (`resolve_pending`) for a quoted template: shares the early rewrite; expected deferral then one encoded token | fixed | `load_data_runtime::a_quoted_target_after_a_command_reads_as_one_token`, guarded and unguarded, with and without the command; fails without the fix. |
| R3-F1.15 | Consumer of the move: undeclared-property advisories, member-read sites, and warning order that quoted templates received from the body pass | fixed | Found: the earlier repair had already dropped undeclared-property and member advisories for unquoted templates (`::file ./{{ ghost }}x.md` reported nothing, while prose `{{ ghost }}` reported `dm.expression.undeclared_property`). Found late: guarded templates read by `evaluate_late_target` lost them too, already at HEAD. Decision: report the target evaluator's reads instead of dropping them, for template targets only (whole values keep their single skipped-target warning); alternative of leaving quoted templates in the body pass was rejected because it keeps the defect. Done through a `ScanSite` evaluator setting (`interpolation/evaluator.rs`) set by `InclusionTarget::template_site`, `MemberFrame::Body` in the target pass, `resolve_pending`, and `evaluate_late_target`, and the target pass's roots merged into `rewrite_body`'s ordered candidates; the target pass's blocking guard judges them, so `--deny` stops at the target. Locations match the HEAD body pass (quoted member advisory `9:21`). Tests: `a_template_target_reports_its_reads_as_the_body_does`, `a_template_target_read_keeps_its_authored_order`, `a_denied_advisory_stops_at_a_template_target`. Order note: a template target's member warnings now precede the same stage's body warnings, as whole-value target warnings already did. |
| R3-F1.16 | `encode_target_token` round trip for values holding `'` + space and `"` + space | fixed | `directive_targets::tests::an_encoded_target_reads_back_as_one_token` now includes `./notes/authors' notes.md` and `./notes/the "final" report.md`. |
| R3-F1.17 | Collection expansion copies the authored body before interpolation and renders no target | clean | Collection expansion copies authored text before interpolation; the target pass then encodes each copy (proved by R3-F1.12). |
| R3-F1.18 | Shell-expansion template candidates in discovery | clean | `reads_pending_target`/`reads_pending_callback` (`shell_expansion/template/candidate.rs`) read expression roots statically and never see rendered values. |
| R3-F1.19 | Passive directive-target analysis of quoted mixed targets | clean | Passive analysis skips mixed targets; `::file '{{log}}/single.md'` added to the `directive_target_analysis` integration case, count stays 6. |
| R3-F1.20 | Comments and docs describing which templates the early rewrite encodes (`rewrite_directive_targets` docs, approval guide, repo skill) | fixed | Updated `rewrite_directive_targets` docs and inline comments, `darkmatter/docs/transclusion/block-transclusion.md`, `darkmatter/docs/inline/interpolation.md`, `darkmatter/docs/inline/preflight-checks.md` (each with the `authors' notes` example), and `.claude/skills/darkmatter/compose.md` (also corrected three stale statements: unquoted templates "keep early timing", "directive targets are not observed", and that the target pass installs no member sites). Caller skill `use-darkmatter/authoring.md` does not contradict the behavior; no publish needed. |
| R3-F2 | An absent property hides an unrelated malformed-data failure during discovery. Class: the observation that a property was absent is taken as the reason an evaluation failed or a target names nothing, so the typed error is never classified. Sweep: every `missing_roots_since`/`observing_missing_roots`/`no_value`/`ExcusedTarget` decision in compose and the reference graph (read-only sweep, 9 sites) | fixed | Every child row closed. `judge_guarded_target` (`darkmatter/lib/src/markdown/compose/inline/interpolation.rs:848`) skips only for an unbound collection local or a null/`""` whole value; failing expressions reach `excusable_target_failure`, and `no_value` is set only by an empty segment. An absent root evaluates to `null` and never errors, so it cannot be a failure's typed cause. Reproduced first (`absent_root_malformed::file::own_guard::whole_quoted` returned an empty discovery). |
| R3-F2.1 | Whole-target selector, quoted: located `data/malformed` | fixed | `guarded_inclusion::absent_root_malformed::{file,code,url}::<7 guards>::whole_quoted`: each runs prefix omitted+declared, omitted+undeclared, `''`, `null`, and `(prefix \|\| '')`; all give one `data/malformed` with the same code, line, and column as `''`. |
| R3-F2.2 | Whole-target selector, unquoted: same | fixed | Same macro, `::whole_unquoted` (21 tests). |
| R3-F2.3 | Template selector, quoted body pass: same | fixed | Same macro, `::template_quoted` (21 tests). |
| R3-F2.4 | Template selector, unquoted target pass: same | fixed | Same macro, `::template_unquoted` (21 tests); 84 tests in all for .1–.4. |
| R3-F2.5 | Shared `TargetJudge` classification: do not infer a cause from the root list | fixed | The judge no longer infers a cause from the root list (see parent). |
| R3-F2.6 | Markdown collector `guarded_miss`, file and URL: propagate the data failure | fixed | The judge no longer records these targets as excused, so `guarded_miss` has nothing to excuse; file and URL rows of the macro. |
| R3-F2.7 | Code collector `guarded_miss`: same | fixed | Same; code rows of the macro. |
| R3-F2.8 | Typed retry decisions (`excusable_target_failure`) in both passes: keep | clean | Existing `malformed_data_rows!` (24 tests) and `guarded_discovery_reports_a_malformed_data_target_per_collection_copy` pass. |
| R3-F2.9 | Explicit null/empty prefix, fallback, separate interpolation: keep `data/malformed` | clean | Null, `''`, and fallback variants run inside every macro row; new `absent_root_a_separate_interpolation_keeps_malformed_data` (3 directives × 7 guards × 2 quotings). |
| R3-F2.10 | Genuine absence and concrete-result controls (valid JSON, missing JSON file): keep | clean | New `absent_root_genuine_absence_{file,code,url}`: valid JSON → same non-empty discovery as `''`; missing JSON → typed lookup miss excused. `empty_segment_an_absent_property_is_judged_by_the_complete_target`, `empty_segment_a_target_waiting_on_a_command_stays_excused`, `guarded_discovery_excuses_a_whole_target_from_a_data_file_not_yet_written` pass. Slow test: `absent_root_genuine_absence_file` took 5.27 s on Windows in the package run (0.63 s on Linux). Attempt 1 split the 84-discovery loop into one test per directive and guard form (`absent_root_genuine_absence::{file,code,url}::<guard>`, 21 tests). Afterward each test took at most 0.65 s alone on Windows, and none reached 5 s in the Windows package run. |
| R3-F2.11 | Reached evaluator and reference consumer: keep | clean | `reference_inclusion_targets` 38/38 and existing reached-failure tests pass; neither consumer uses `TargetJudge`. |
| R3-F2.12 | Approval guide and repo skill: describe the typed exception consistently | fixed | `.claude/skills/darkmatter/compose.md` rewritten to the typed rule; `darkmatter/docs/inline/preflight-checks.md` gains the unset-prefix example. Caller skill wording ("a guarded target that names no file is skipped") remains accurate. |
| R3-F2.13 | `judge_guarded_target`'s `no_value \|= !roots.is_empty()`: a target that read an absent root but rendered a concrete value is excused, so `guarded_miss` excuses any resolution failure for it; expected only a typed lookup miss is excused | fixed | Reproduced first: 12 `absent_root_concrete_{file,code,url}_{whole,template}_{quoted,unquoted}` tests returned an empty discovery; now `transclude/malformed-path` under all 7 guards, equal to `''`. Decision: `guarded_miss` keeps excusing any resolution failure for a target recorded as excused, because a target is now recorded only when a segment really was null/`""` (spec: "yields no value"), and the documented `{{ dir }}/notes.md` → `/notes.md` case and two existing tests depend on it; restricting to `NoMatch` was rejected as contradicting the docs. |
| R3-F2.14 | `ExcusedTarget` doc comment ("fails because a root has no value") and the judge's doc comment | fixed | Rewrote the judge's doc comment and `ExcusedTarget` in `darkmatter/lib/src/markdown/compose/context/report.rs`; added a why-comment at the changed line. |
| R3-F2.15 | Late-read excusal (`pending_excused`) keyed on authored structure | clean | `is_late_read` decides it: a read-side call starting after the first command; absent roots play no part. |
| R3-F2.16 | Early rewrite's `Absent` outcome and `inclusion_reach` guard detection | clean | `Absent` comes only from a `Null`/`""` whole value (root name used only in the warning text); errors propagate through `?`; `inclusion_reach` reads guard structure only. |
| R3-F2.17 | Other missing-root consumers (pipeline unknown-identifier warnings, frontmatter, shell candidates, collection blocks) | clean | `pipeline/mod.rs` `blocking_guard`, frontmatter interpolation and shell expansion, `rewrite.rs`, page and collection blocks use missing roots only for undeclared-property warnings; `candidate.rs` has none. None excuses a discovery failure. CLI wiring: `compose_transclusion::compose_an_absent_prefix_keeps_a_guarded_malformed_data_failure` exits 1 with `data/malformed` (omitted prefix, `''`, wrapper child). |

> **inventory complete:** 39 rows

### Outcome

**Complete.** Elapsed 1 h 21 min (21:56:54 to 23:18 PST).

- Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Every one of the 37 child rows is fixed or clean.
- Open findings: none.
- Cross-OS check was needed. The blast radius covers more than three packages (the Darkmatter library feeds `md`, DMLS, and Claudine).

Final verification (after the last change):

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` (Linux) | 21,174 passed, 10 skipped, none ≥5 s |
| `just test` in `claudine/` (Linux) | 17,864 passed, 16 skipped, none ≥5 s |
| `just lint` in `darkmatter/` | passed |
| `just check-tier-coverage darkmatter` | 0 stranded |
| `just test-slice 'test(/^guarded_inclusion::absent_root/)'`, after the slow-test split | 118 passed |
| `just cross-check darkmatter --os windows`, rerun after the split | 14,971 passed, none ≥5 s |
| `just cross-check {darkmatter,darkmatter-cli,claudine} --os windows`, first run | darkmatter 14,953 / darkmatter-cli 3,394 / claudine 8,133 passed; 0 failed |
| `just cross-check {darkmatter,darkmatter-cli,claudine} --os wsl` | 15,036 / 3,416 / 8,232 passed; 0 failed |
| `just cross-check {darkmatter,darkmatter-cli,claudine} --os macos` | 15,037 / 3,418 / 8,232 passed; 0 failed; none ≥5 s |

Slow tests at or above 5 s that this repair did not introduce:

- No attempt was made on any of them this cycle.
- None is a test this repair added or changed.
- Each was measured once, in its package run.

| OS | Package | Tests and times |
| --- | --- | --- |
| WSL | darkmatter | 14 `user_event_catalog::*` tests, 5.1–11.8 s; `installed_shells::posix_shells_classify_aliases_builtins_and_functions` 5.2 s; `installed_shells::injection_shaped_names_never_execute` 6.6 s |
| WSL | claudine | `installed_registration::installed_registration_a_closed_document_schema_holds_over_the_inline_union` 8.3 s; `installed_registration_accepts_text_where_claudine_reads_text` 8.8 s |
| Windows | darkmatter-cli | `validate_refs::commands_keep_specific_codes_for_tolerated_failures_conditions_and_references` 5.0 s; `schema_robustness_matrix::property_definition_column` 5.6 s |
| Windows | darkmatter | first run only: 14 tests, 5.0–8.9 s, mostly `user_event_catalog::*`; none was slow in the rerun |

