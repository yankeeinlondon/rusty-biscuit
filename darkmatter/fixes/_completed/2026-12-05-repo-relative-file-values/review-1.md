---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: Eager file leaves are not consistently materialized before use
    result: fixed
  - id: R1-F2
    priority: high
    description: Value-only handoffs discard selected file identity
    result: fixed
  - id: R1-F3
    priority: medium
    description: Validation confuses equal file text from different origins
    result: fixed
  - id: R1-F4
    priority: medium
    description: Reference baseline normalization corrupts overlapping path aliases
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-15T03:17:01-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-15T03:36:27-08:00"
next: 2026-12-05-repo-relative-file-values/review-2.md
---

# Review of repository-relative file values

The fix is **not production ready**. Four findings remain. The basic caller
spelling, bound file functions, structured writes, and several child-document
routes work, but ordinary document values and several value transfers still
select the wrong file or produce incorrect results. No finding needs an
author decision before repair. This is the first implementation review;
there are no previous findings to close or carry forward.

## Findings

### R1-F1 — Eager file leaves are not consistently materialized before use

**Authority: spec.** “Make a resolved eager value available to frontmatter
expressions that consume it” and “Apply the rule at each selected file leaf,
including lists, mappings, defaults, and selected union arms.” Acceptance
criteria 1–3 require consistent visible spelling and access to the selected
file. Document-owned nested and interpolated eager values violate these
requirements.

**Defect class:** file materialization runs only for some shapes at the
initial projection, leaving other selected leaves as ordinary path text
through dependency evaluation and later normalization.

In Darkmatter, the document-value branch of
[the schema projection](darkmatter/lib/src/markdown/compose/schema_validation.rs)
selects modes at a top-level key, skips a key containing pending expressions,
and does not bind file leaves inside mappings. Its default binding also
accepts only a one-segment property path. The later eager normalization
changes text without creating the missing binding. The
[pipeline](darkmatter/lib/src/markdown/compose/pipeline/mod.rs) runs dependent
frontmatter expressions before this normalization and can normalize the
unbound result again after shell processing.

Reproduce using the existing `file_value_composition` checkout: `sub/mod.md`
is staged, `docs/sub/mod.md` is a distinct neighbor, and the receiving document
is `docs/prompt.md`. Compose this document without caller setters:

```yaml
$schema:
  spec: file(required; eager)
base: ../sub
spec: "{{ base + '/mod.md' }}"
dirty: "{{ contains(ctx.dirty_files, spec) }}"
copy: "{{ spec }}"
```

The public composition result has `dirty: false`, `copy: ../sub/mod.md`,
`spec: docs/sub/mod.md`, and no file binding. Expected: `dirty: true`, both
strings spelled `sub/mod.md`, and both occurrences bound to the root file.
The final incorrect spelling can then direct a body file operation to the
neighbor. A literal nested eager file reproduces this without interpolation.

The sweep used the same checkout and public Darkmatter [composition result](darkmatter/lib/src/markdown/compose/pipeline/mod.rs),
changing only the value/schema shape. A shell row explicitly preapproved its
fixture command. All rows below ran at Level 1.

| Instance | Site and shape tested | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F1.1 | Document eager scalar produced by an expression | Dirty false; direct copy retains authored path; final value becomes `docs/sub/mod.md`; no binding | Spell and bind before dependent reads |
| R1-F1.2 | Literal eager leaf in an inline mapping | Dirty false; final value becomes `docs/sub/mod.md`; no binding | Dirty true; `sub/mod.md`, bound |
| R1-F1.3 | Same leaf in an imported named mapping type | Same failure as the inline mapping | Same result as the scalar control |
| R1-F1.4 | Same leaf inside a keyed dictionary | Dirty false; `../sub/mod.md` remains unbound | Dirty true; `sub/mod.md`, bound |
| R1-F1.5 | Eager mapping leaf produced by an expression | Dirty false; final neighbor spelling; no binding | Bind the resolved leaf before dependent reads |
| R1-F1.6 | Eager literal mapping leaf beside a templated string sibling | Same failure; unrelated template prevents initial binding | Bind the literal leaf independently |
| R1-F1.7 | Eager array item produced by an expression | Dirty false; final neighbor spelling; no binding | Preserve the selected item at its array position |
| R1-F1.8 | Missing nested eager leaf supplied by a schema default | Dirty false; default is inserted later, then normalized without identity | Insert, select, and bind before dependent reads |
| R1-F1.9 | Eager value returned by a frontmatter shell command | Dirty false after the command returns a path | Deferred dependents read the materialized result |
| R1-F1.10 | Eager file in a root-union arm selected by a templated discriminator | Final arm is selected, but dirty is false and identity is absent | Bind once that arm is selected |
| R1-F1.11 | Literal eager scalar, top-level eager default, imported top-level default | Clean: correct spelling, dirty true, binding present | Existing passing behavior |
| R1-F1.12 | Literal homogeneous eager file array | Clean: correct item spelling, dirty true, binding present | Existing passing behavior |
| R1-F1.13 | Caller eager/lazy leaves and ordinary string/file ambiguity | Clean in the existing contract tests: eager and planned identities retained; ordinary strings remain unbound | Existing passing behavior |

Repair the leaf materialization boundary, including newly resolved values
between dependency evaluations and after shell output. Carry its selected
path into subsequent validation and normalization instead of looking up the
spelling again. Add regressions for the failing rows, retaining the passing
scalar, lazy, array, and ambiguity controls. This does not require changing
schema selection rules or binding a document-owned lazy literal early.

### R1-F2 — Value-only handoffs discard selected file identity

**Authority: spec.** “A direct copy, including a nested member or list item,
a lifecycle `set`, and a whole-value `with:` expression” must carry identity.
The spec applies that rule to transclusion and sequence/group tasks, and
requires inline and referenced sequences to behave alike. Acceptance criteria
3, 4, and 6 require the bound target and agreement between shell preflight and
execution. Several transfers retain the string while discarding its binding.

**Defect class:** an already selected value crosses a transfer as plain JSON
or text, so the receiver resolves its displayed spelling from another
folder.

The failing boundaries are in Claudine's
[task working-state construction](claudine/cli/src/commands/wrap/sequence/task_run.rs)
and [sequence shell approval collection](claudine/lib/src/composition/preflight.rs),
and Darkmatter's [frontmatter transclusion preparation](darkmatter/lib/src/markdown/compose/transclusion/engine.rs),
[reference graph](darkmatter/lib/src/markdown/reference/graph.rs),
[collection body binding](darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs),
and [nested composition](darkmatter/lib/src/markdown/compose/nested.rs).

Three small reproductions illustrate the user-facing failures:

- Move an eager `notes` value and its task rows from a directly invoked
  `seq/tasks.yaml` into a file named by a root `sequence: seq/tasks.yaml`.
  The inline/direct route reads `prompts/router/notes.md`; the referenced
  route reads `seq/prompts/router/notes.md`, the fixture's `writer-lookup`
  neighbor. The row content is otherwise identical.
- Supply `spec=sub/mod.md` to `docs/prompt.md`, which has a same-named
  neighbor. Set `prologue: "{{ spec }}"`, or the corresponding epilogue/list
  form. Composition includes the neighbor, although the direct copy carries
  the caller's binding in the frontmatter state.
- Give a sequence prompt `spec: sub/mod.md` through its task `with:` and a
  lifecycle action `shell: "argv-recorder {{ absolute(spec) }}"`. With the
  fixture's prefix permission, preflight approves the sequence, then the
  action fails because the command is considered to have appeared after
  approval closed. The same direct composition succeeds.

The sweep followed the binding into execution, reference checking, and shell
approval decisions. The Darkmatter cases extend the existing
`file_value_transclusion` fixture; the Claudine cases extend
`with_file_provenance` and `file_value_contract`, using their real CLIs and
fake provider/argument recorder. All are Level 1.

| Instance | Site and shape tested | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F2.1 | Claudine task state for rows loaded by a root `sequence:` reference | Runs with an empty file-binding map; provider reads `writer-lookup` | Same selected file and spelling as the direct sequence |
| R1-F2.2 | Referenced prompt lifecycle shell, prefix approval | Preflight succeeds; execution refuses the command before it runs | Approve and execute the same selected absolute argument |
| R1-F2.3 | The same prompt shell with template approval | Clean: executes with the root file's absolute argument | Keep this passing alternative |
| R1-F2.4 | Darkmatter `prologue`, scalar direct copy | Includes the receiving neighbor | Include the bound file |
| R1-F2.5 | Darkmatter `prologue`, list-item direct copy | Includes the receiving neighbor | Include the bound file |
| R1-F2.6 | Darkmatter `epilogue`, scalar direct copy | Includes the receiving neighbor | Include the bound file |
| R1-F2.7 | Darkmatter `epilogue`, list-item direct copy | Includes the receiving neighbor | Include the bound file |
| R1-F2.8 | Reference graph/check: scalar prologue | Checks a broken link in the neighbor instead of the clean bound file | Check the bound file; no issue |
| R1-F2.9 | Reference graph/check: list prologue | Same wrong-file issue | Check the bound file; no issue |
| R1-F2.10 | Reference graph/check: scalar epilogue | Same wrong-file issue | Check the bound file; no issue |
| R1-F2.11 | Reference graph/check: list epilogue | Same wrong-file issue | Check the bound file; no issue |
| R1-F2.12 | `::map files "item => item"` followed by `::file {{ item }}` | Mapper result loses identity; includes the neighbor | The direct mapped copy retains identity |
| R1-F2.13 | Dictionary collection, `::file {{ i.value }}` | The entry wrapper loses the value's binding; includes the neighbor | Place the original binding under the entry's `value` member |
| R1-F2.14 | `::file ./child.md set.bound_copy='{{ spec }}'`; child uses `absolute(bound_copy)` | Returns `docs/sub/mod.md` | Return the caller's selected `sub/mod.md` absolute path |
| R1-F2.15 | Frontmatter `as_markdown('::file {{ spec }}')` | Nested composition includes the neighbor | Nested child inherits the live binding |
| R1-F2.16 | Array collection with no mapper; filter predicate and sort callback reading `absolute(item)` | Clean: callback reads and retained item address the bound file | Keep bindings for selected/reordered originals |
| R1-F2.17 | Direct body `::file` and `::code`, and their reference checks | Clean in the existing contract tests | Keep selected-target behavior |
| R1-F2.18 | Proxy and prep inheritance; retry, resume, loop reuse; lifecycle direct-copy `set` | Clean in the existing contract tests | Keep bindings while the occurrence remains live |
| R1-F2.19 | Direct/inline sequence and referenced rows with an explicit task `with:` file literal | Clean in the existing contract tests and direct-sequence control | Preserve these routes while fixing owner-state transfer |
| R1-F2.20 | Explicit isolation, same-text plain replacement, child defaults, group merge | Clean in the existing contract tests | Drop or replace identity according to the winning occurrence |

Each failure has a bounded repair at the identified transfer: carry prepared
bindings with sequence owner values and shell preflight state; consult the
section occurrence's binding in composition and graph checks; retain tracked
mapper/setter results; and seed nested frontmatter composition with live
bindings. In dictionary iteration, the wrapper changes the binding's member
path. Existing containment and approval checks must still run on the selected
entry.

Remove the sequence “known limits” paragraphs from
[the sequence topic](claudine/docs/topics/flow-control/sequences.md) and
[its caller skill](claudine/docs/use-skills/use-claudine/sequences.md) when
these routes work, then republish the caller skill. Those paragraphs record
the omissions accurately; they do not authorize departing from the spec.

### R1-F3 — Validation confuses equal file text from different origins

**Authority: spec.** “Track identity for each value occurrence. Two equal
strings can have different origins,” and “Schema selection, `match(...)`,
completion, and diagnostics keep the original origin and use the selected
path where needed.” Acceptance criterion 2 specifically requires root-union
`match(...)` checks to judge the selected path. The retained text-keyed
origin lookup can reject a valid document or accuse a valid caller input.

**Defect class:** validation assigns file provenance by string equality
instead of the occurrence being checked.

Darkmatter's [caller projection and root-arm selection](darkmatter/lib/src/markdown/compose/schema_validation.rs)
retain a supplied-text map and a second pass for authored copies.
Simplified Schema's [caller origin lookup](simplified-schema/lib/src/validate.rs)
and [`match` validator](simplified-schema/lib/src/file_match.rs) consume
that map. The second authored-copy pass cannot undo a refusal already
produced under the wrong origin.

Reproduce from the `compose_setters::caller_file_origins` fixture. Keep its
root union and named `node` type, but give the two fields different valid
contexts:

```yaml
avatar: file(eager; match(./assets/*.png))
cover: file(match(../assets/*.png))
```

Launch from the fixture root, where `assets/avatar.png` exists. In
`sub/doc.md`, write `author.cover` as that file's actual absolute path, and
supply `author.avatar=assets/avatar.png`. The caller's `./assets` and the
document's `../assets` both select the intended file. Composition nevertheless
fails. Change only the authored cover to `../assets/avatar.png`, and it
succeeds. The cover is deliberately lazy here so this test is independent of
R1-F1's eager mapping defect.

| Instance | Site and shape tested | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F3.1 | Root-union selection/validation, named object field `author.avatar` beside absolute `author.cover` | Valid document refused | Judge each occurrence in its own context; succeed |
| R1-F3.2 | Same named type inside `authors[0]` | Valid document refused | Succeed |
| R1-F3.3 | Same named type inside `byid.primary` | Valid document refused | Succeed |
| R1-F3.4 | Same object with authored cover written explicit relative | Clean: succeeds | Same outcome as the absolute form |
| R1-F3.5 | Native Windows, existing invalid-cover fixture with native authored absolute text | Clean: reports only the genuinely invalid `/author/cover` | Preserve the caller input's valid status |
| R1-F3.6 | Same Windows fixture, only authored cover changed to `/` separators | Also reports valid `/author/avatar` as malformed | Report only `/author/cover` |
| R1-F3.7 | Existing independent top-level, nested caller, origin-refusal, and same-text authored-copy controls | Clean: all 35 existing caller-origin tests pass; the differing-context cases above are missing | Retain those outcomes while removing text-based cross-talk |

The valid object/array/dictionary cases were reproduced through the public
Darkmatter API on Linux. The separator cases were reproduced with the
existing native Windows `md.exe` from the implementation's standing build,
using an isolated temporary fixture and home. No remote source was changed
or rebuilt; this is targeted diagnostic evidence, not a new full-package
Windows result.

Use occurrence-specific origins for arm selection and validation. An
absolute operand view can remain if it preserves that distinction; the spec
does not require one particular validator architecture. Add the valid
same-text cases and preserve the native/portable diagnostic control. The
smallest repair must change neither `match` semantics nor path syntax.

### R1-F4 — Reference baseline normalization corrupts overlapping path aliases

**Authority: defect.** The reviewed Darkmatter CLI test helper
[normalizes workspace paths](darkmatter/cli/tests/l1/reference_report_baselines.rs)
in the wrong order. With macOS's ordinary `/var/...` and `/private/var/...`
spellings, it replaces the shorter path inside the canonical path, leaving
`/private<WS>/...`. Five existing Level 1 tests consequently fail. This is a
reproducible test defect, not a request for additional cross-OS evidence or
for a new public path-display contract.

**Defect class:** overlapping path replacements corrupt normalization because
the shorter spelling is processed first.

A Linux reproduction set the test process's temporary directory to an alias
whose canonical path contains the alias text as a suffix, matching the macOS
relationship. Running the entire `reference_report_baselines` module gave
10 passes and exactly the five failures recorded by the implementation.
Temporarily replacing longer workspace spellings first made all 15 existing
tests, plus a focused normalization probe, pass with unchanged baselines.
That experiment was reverted.

| Instance | Consumer tested under the aliased temporary directory | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F4.1 | `validate_refs_broken_markdown` | Child links retain a prefix before `<WS>`; fails | Normalize both workspace spellings to `<WS>` |
| R1-F4.2 | `validate_refs_broken_json` | Child source and diagnostic base/resolved paths retain that prefix; fails | Same normalization |
| R1-F4.3 | `validate_refs_listing_json` | Same failure | Same normalization |
| R1-F4.4 | `graph_validate_broken_markdown` | Child links retain that prefix; fails | Same normalization |
| R1-F4.5 | `graph_validate_broken_json` | Target/source/diagnostic paths retain that prefix; fails | Same normalization |
| R1-F4.6 | Remaining ten module tests: plain reports/listing/graph, clean and empty reports, missing input, Windows escape normalization | Clean: all pass in the original aliased run | Keep those outputs unchanged |

Order workspace spellings longest first before replacing paths, URIs, and
escaped forms, and retain a focused overlapping-alias regression. Re-blessing
the five files would encode the broken test normalization. Production source
respelling does not need to change to repair this finding.

## Implementation decisions (informational)

Two parallel reviewers independently read the spec and implementation log,
including every `decisions-for-review` entry. The spec contains substantive
author rulings but no general authorization to defer unfinished behavior.
The inventory below includes choices later superseded and work deferred in
the phase notes. None needs a human stop or later human-review item: accepted
choices are ones this review recommends keeping; unmet contracts have
unblocked findings above.

| Implementation choice | Review judgment |
| --- | --- |
| Expose the spelling helper and supporting types publicly | Keep; useful host-facing capability, consistent with the spec |
| Pass a selecting checkout root rather than the whole context | Keep; sufficient input for this projection |
| Reuse the existing probe-result enum | Keep; a separate enum is not required by the contract |
| Normalize Windows separators even in lossy Git-list fallback text | Keep; replacement-character behavior remains unchanged |
| Recognize nested checkouts only from request-known information | Keep; the spec explicitly limits new discovery |
| Validate an absolute operand copy instead of implementing the plan's selected-file index | The architecture is permitted, but origin separation is defective: R1-F3 |
| Temporarily pass absolute file operands between implementation phases | Superseded by selected-target dispatch; no remaining decision |
| Label unnamed caller suppliers “the caller” | Keep; internal attribution choice |
| Reuse the existing typed schema-resolution error for a non-Unicode selected name | No realistic failure requiring a new public error contract demonstrated here; no finding |
| Replace empty `.git` markers with actual repositories or explicit request roots in fixtures | Keep; tests must model a captured checkout |
| Migrate all sibling-path derivations in 22 prompts and two frozen copies to `dirname(absolute(...))` | Keep; the initially author-flagged choice was subsequently implemented and follows the text-construction rule |
| Encode bound body directive operands as absolute target tokens instead of adding an occurrence registry | Keep the approach; absolute report/disabled-directive tokens are a documented cost. Other inclusion routes still need R1-F2 |
| Preserve inherited caller bindings when a global setter reaches a transcluded child; explicit directive setters replace them | Keep the precedence distinction; a whole-value expression setter must still copy identity under R1-F2 |
| Admit a bound file before probing it | Keep; selection grants no permission |
| Avoid existence observations for bound `absolute()`; retain containment checks for it and links | Keep; the answer does not depend on existence |
| Make lifecycle working-state bindings authoritative | Keep; avoids retaining overwritten identities |
| Build destination repository context per bound structured write rather than thread a shared memo through public inputs | Accepted implementation tradeoff; the checked writes preserve identity. Shared memo work remains deferred |
| Use a faithful absolute stored reference when root aliases prevent relative verification | Keep; the spec allows the verified absolute fallback |
| Refresh event goldens and generated schemas ahead of the final documentation phase | Accept; final artifacts were regenerated and guardrails added |
| Carry bound overrides in caller records and seed Claudine working states with prepared bindings | Keep; complete the missing transfers in R1-F2 |
| Project caller files before frontmatter shell approval, at the cost of extra preparation | Keep; required to approve the command that executes |
| Supply bindings to direct lifecycle preflight and template-hole evaluation | Keep; referenced prefix approval remains defective in R1-F2 |
| Change old raw/native caller-value expectations to repository-relative spelling | Required by the spec; no decision to revisit |
| Place new tests beside existing provenance fixtures instead of the plan's proposed modules | Keep; tests are compiled by declared targets and selected by L1 |
| Close the aliased-checkout containment hole discovered during verification | Keep; the new bound target must respect existing boundaries |
| Record equivalent request root aliases through canonical root comparison | Keep; avoids changing spelling merely because the checkout has another name |
| Respelling an admitted source into the tree's path spelling | Keep; the rejected alternative caused behavior failures. R1-F4 fixes the reported test failures without changing this choice |
| Permit passive spelling to compare selecting checkout roots, without probing the selected entry or its folders | Keep this bounded root-alias reconciliation; no demonstrated need for additional entry discovery |
| Put interpolation documentation in its existing topic and the canonical contract in schema validation | Keep; appropriate documentation placement |
| Document missing referenced-sequence bindings as limits | This does not satisfy the spec; repair under R1-F2 and remove the limits |
| Mark schema binding complete despite four recorded omissions | Completion is overstated for observable behavior; R1-F1 and R1-F3 cover it. Internal merge/setter plumbing need not follow the plan literally if occurrence semantics hold |

Additional phase-note deferrals were also considered:

- The planned validator index and binding-aware preparation merge/setter
  plumbing were omitted to reuse existing machinery and avoid another
  estimated four-hour verification cycle. That estimate does not excuse the
  observable failures in R1-F1 and R1-F3; no separate architectural finding
  demands a particular helper or index.
- Binding interpolated eager files before dependents was deferred on the
  assumption that visible results remained correct. Direct reproduction
  disproved it; the implementation record was corrected, and R1-F1 covers it.
- The planned non-Unicode malformed-path event was deferred first to catalog
  work and then omitted. The spec does not prescribe that plan-specific token;
  no additional finding is raised for an unrepresentable-name edge case.
- Root-referenced task bindings and referenced lifecycle shell bindings were
  left unthreaded and documented. R1-F2 covers both, including the clean
  template-approval alternative.
- Frontmatter inclusions, collection mapper results, frontmatter nested
  Markdown, and directive setter expressions were recorded as uncovered.
  They now have concrete failing reproductions in R1-F2. Filter/sort callback
  reads were also listed as uncovered; their checked array case works.
- The static created-file collector still resolves text; no separate deferral
  rationale is recorded. This review found no
  separate demonstrated wrong result warranting another requirement for it.
- A selected name containing literal interpolation delimiters can be rescanned;
  the implementation worked around that in its unrepresentable-write test.
  This requires a deliberately unusual filename and recursive lookup. It is
  recorded here without introducing an escaping subsystem or another finding.
  No further deferral rationale is recorded.
- The Windows mixed-separator origin error remained open; R1-F3 confirms it
  and finds the valid-document object/array/dictionary siblings on Linux.
- The macOS alias display was left open after the implementation rejected an
  alternative and exhausted its repair rounds. The review recommends keeping
  production display and fixing the test normalizer under R1-F4; no author
  choice is necessary.
- Shared destination memo reuse and alias reconciliation were deferred because
  of public input plumbing; verified absolute storage is a safe existing fallback.
- The WSL sweep timer points at an absent runner path. Manual cleanup allowed
  verification to finish. This host-maintenance note is outside this fix's
  behavior, and no repository change for the timer was reviewed here.
- Pre-existing slow suites were left unchanged after measurements or classified
  as existing contention-sensitive work. Their reported evidence is retained below.

## Verification and requirement coverage

The review ran canonical `just test-slice` recipes. Temporary probes extended
existing fixture modules and were removed afterward; no implementation or
permanent test changes are part of this review. The spec and its frontmatter
were not edited. The only other retained edit corrects verified false binding
statements and records the alias-normalization diagnosis in
[the implementation log](./implementation-log.md).

| Acceptance criterion | Strongest verification reviewed | Result |
| --- | --- | --- |
| 1: Git-list comparisons from root/subdirectory, all caller spellings, clean control | L1 public API and both real CLIs | Existing caller cases pass; document-dependent comparison gaps are R1-F1 |
| 2: Caller/document/default/with spelling, nested leaves, ambiguity, selected matches, lazy behavior | L1 projection/evaluation tests and public-API probes | R1-F1 and R1-F3 remain |
| 3: Bound file functions/actions/transclusions, plain strings, missing lazy file, mutation boundary | L1 public reads, actual writes, reference checks, CLI tests | Existing direct reads/actions pass; uncovered inclusion transfers are R1-F2 |
| 4: Proxy/transclusion/sequence/reuse/isolation/replacement | L1 real Claudine CLI with fake provider and public Darkmatter composition | Several routes pass; referenced owner state and other copied-value transfers fail under R1-F2 |
| 5: Launch checkout/worktree, outside/separate/no checkout, separators and boundary | L1 selected-target, spelling, alias and CLI tests; implementation's recorded native OS runs | Local selected-target/alias controls pass. R1-F4 explains the recorded reference baseline failures |
| 6: Shell spelling, absolute arguments below root, preflight/approval parity | L1 real CLIs with argument recorder, prefix and template controls | Direct composition passes; sequence prefix approval fails under R1-F2 |
| 7: Structured persistence and reread from shadowed, unshadowed, missing and foreign-checkout destinations | L1 public structured effects and stored-reference tests | Checked cases pass |
| 8: Printed Markdown/frontmatter and Markdown inside data reports | L1 `md` CLI tests comparing deliverables | Checked cases pass |

The selected existing suites passed: 60 Darkmatter `file_value_` tests;
28 existing Claudine `file_value_` tests; 44 biscuit-file selected-target,
stored-reference and tree tests; and 30 spelling, tracked-expression and
binding-container unit tests; and all 35 existing caller-origin tests after
removing the probes. Additional controls and the failing probes are
itemized above. The biscuit-file recipe also ran its syntax-only companion
checks. No newly measured test reached five seconds; the slowest sequence
probes were about 2.7 seconds. Full package suites and full cross-OS suites
were not repeated for this review. There is no terminal-encoding, keyboard,
focus, or browser behavior in these requirements, so Level 1 is appropriate.

The configuration robustness matrix adds no separate loader matrix here:
this change transfers and projects already-parsed values, not a new file
format, configuration loader, or field-shape validator. Markdown/template
syntax is excluded by the review's matrix rule. The changed sequence
preparation paths retain existing format admission. The load-bearing
origin/selection decisions are exercised through public results in R1-F1
and R1-F3, rather than through private parsing tests.

### Reported slow tests

These are implementation-record measurements, not new review measurements.
They do not add findings. The record gives group counts rather than every
identity and timing; missing figures are left unspecified here.

- Linux, final documentation run: six Darkmatter LSP tests at 5.05–5.34 s in
  the package run: `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema`,
  `claudine_task_guards::{a_misplaced_group_when_stays_unknown, task_guards_root_folded, task_guards_root_literal}`,
  `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`,
  and `registered_error_codes::container_events::reads::inline_sequence`.
  Related tests measured 4.0–4.9 s alone in the preceding phase. The record's
  “attempt 1” was measurement only; it records no optimization change, no
  after-change figures, and no second attempt. Earlier runs reported the same
  families at 5.0–7.3 s under contention.
- Linux, Claudine's pre-existing slow set: final phase reports 532 tests at
  least 5 s with host load near 20; the slowest named cases are
  `task_input_precedence::{a_present_setter_target_outranks_a_missing_task_file_with, a_missing_setter_target_outranks_a_task_file_with, a_task_file_with_decides_without_a_setter}`
  at 8.0–8.8 s in that run. Earlier runs reported 526–774 slow tests, including
  `dry_run_body_mode::{admitted_standalone_task_group_registers, standalone_task_group_conflict_precedes_competing_group}`
  at 11.2/10.9 s in-package and 8.9 s alone, and
  `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching`
  at 10.0 s in-package and 8.2 s alone. Those cases were recorded before this
  fix. No optimization attempt or after-change measurements are recorded.
- Final remote package runs reported slow counts for Windows (Darkmatter 12,
  CLI 8, LSP 75; Claudine 16, CLI 1,067), WSL2 (Darkmatter 8, CLI 1,
  LSP 87; Claudine 67, CLI 1,047), and macOS (Claudine CLI 123). The log does
  not enumerate all identities, before/after figures, or attempts for those
  sets. These are reported as existing suites, not new speed evidence from
  this review.

## Repair

> **started at:** 2026-12-15T03:36:27-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Eager file leaves are not consistently materialized before use. Class: a document's own eager file values get their spelling and identity only once, at the start, and only for literal top-level strings or arrays; values created, revealed, or filled in later get only their text rewritten. Sweep: `grep -rn FileValueBindings darkmatter/lib/src/markdown/{compose,schemas}` 75 hits; `grep -n "file_values\|FileValue\|bind"` in frontmatter shell expansion 0 hits | fixed | New `compose/document_files.rs` `DocumentFiles::materialize` is the one hook that selects, spells (`spell_selected_path`), and binds each resolved document-owned eager leaf; called after caller adoption, after each key the interpolation loop stores (`store_resolved`, main and fallback loops), in `run_with_registry`, after shell expansion, and in Darkmatter preflight. Schema walker (`schemas/rewrite.rs` `Walk`) returns a list of changes, follows `properties`/`patternProperties`/`additionalProperties`/items/`$ref`, and applies a root union only when every accepting arm yields the same changes (selection rules unchanged). Lazy literals, pending templates/shell, caller-owned paths and URLs are skipped. All children closed; `file_value_` slice 89/89 at repair time, full darkmatter L1 21535/21535, macOS round 2 and Windows/WSL package runs pass |
| R1-F1.1 | Document eager scalar produced by an expression: spelled and bound before dependent reads | fixed | `file_value_document_expression_scalar_is_materialized_before_dependents` (dirty true, value and copy `sub/mod.md`, bound) |
| R1-F1.2 | Literal eager leaf in an inline mapping: dirty true, `sub/mod.md`, bound | fixed | `file_value_document_inline_mapping_leaf_is_materialized` |
| R1-F1.3 | Same leaf in an imported named mapping type: same as scalar control | fixed | `file_value_document_imported_mapping_type_leaf_is_materialized` |
| R1-F1.4 | Same leaf inside a keyed dictionary: dirty true, `sub/mod.md`, bound | fixed | `file_value_document_dictionary_value_is_materialized`; walker now follows `patternProperties` and object `additionalProperties`. This test was not observed failing before the fix (written after the failing set); the review's reproduction is the before evidence |
| R1-F1.5 | Eager mapping leaf produced by an expression: bound before dependent reads | fixed | `file_value_document_expression_mapping_leaf_is_materialized` |
| R1-F1.6 | Eager literal mapping leaf beside a templated sibling: bound independently | fixed | `file_value_document_literal_leaf_beside_a_templated_sibling_is_materialized` |
| R1-F1.7 | Eager array item produced by an expression: selected item kept at its position | fixed | `file_value_document_expression_array_item_is_materialized` |
| R1-F1.8 | Missing nested eager leaf supplied by a schema default: inserted, selected, bound before dependent reads | fixed | `file_value_document_nested_default_is_materialized_before_dependents`; `bind_file_defaults` no longer limited to one segment |
| R1-F1.9 | Eager value returned by a frontmatter shell command: deferred dependents read the materialized result | fixed | `file_value_document_shell_output_is_materialized_before_deferred_dependents` |
| R1-F1.10 | Eager file in a root-union arm selected by a templated discriminator: bound once the arm is selected | fixed | `file_value_document_root_union_arm_selected_by_a_template_is_materialized` |
| R1-F1.11 | Control: literal eager scalar, top-level eager default, imported top-level default stay correct | clean | `file_value_document_eager_value_is_spelled_before_dependents_and_lazy_keeps_its_text`, `file_value_schema_default_is_bound_before_dependents`, `file_value_imported_default_resolves_from_its_declaring_file` pass |
| R1-F1.12 | Control: literal homogeneous eager file array stays correct | clean | Literal eager array tests in `file_value_composition` pass within the 89/89 slice |
| R1-F1.13 | Control: caller eager/lazy leaves and string/file ambiguity unchanged | clean | `file_value_plain_string_with_the_same_text_is_unbound`, all `file_value_caller_*`, and `compose_setters` 113/113 (incl. `caller_file_origins`) pass; new lazy control `file_value_document_lazy_literal_keeps_its_text_and_no_binding` |
| R1-F1.14 | Sweep: later eager normalization (`normalize_frontmatter` → `rewrite_file_value`) respells with a separate resolver and creates no identity; must use the selected path / binding | fixed | Normalization no longer calls `make_portable_relative_in_context` for file leaves: a bound leaf takes its binding's spelling, an unbound eager leaf is selected once by `DocumentFiles::select` and bound; coercion write-back uses `respell_bound`. Slices `rewrite` 174/174, `schema_validation::tests` 83/83 |
| R1-F1.15 | Sweep: Darkmatter preflight collection calls the same caller projection (`preflight/collect.rs`), inheriting the document-leaf gap; preflight must agree with composition | fixed | `file_value_preflight_approves_the_bytes_a_materialized_file_runs_with` fails with the preflight hook disabled (approved `printf %s ../sub/mod.md`) and passes with it; preflight slices 146/146 and 121/121 |
| R1-F1.16 | Sweep: a `with:`/`set` value produced by the child document's own expression lands in the child's document frontmatter and hits the same gap | fixed | Claudine `file_value_contract::file_value_a_documents_own_expression_is_spelled_and_bound_before_its_readers` (`spec=sub/mod.md dirty=true read=root`); `file_value_contract` 12/12, `with_file_provenance\\|caller_file_provenance` 77/77. Not observed failing before (written after the Darkmatter fix) |
| R1-F1.17 | Sweep: public `normalize_frontmatter` API returns value without bindings by design; check it is consistent with the composition result | clean | Inside the launch checkout `normalize_frontmatter` gives the same spelling as composition; its `///` docs now state it returns text without identity and gives a document-relative path outside a checkout where composition is absolute (the API has no launch scope). Decision: document rather than thread launch scope into `EffectiveSchema` (would change public rewrite expectations; spec requires the composition spelling only). Its wrong doc example (`spec.md`) corrected to `area/spec.md` |
| R1-F2 | Value-only handoffs discard selected file identity. Class: a value whose file was already selected is handed across a boundary as plain JSON or text, so the receiver looks up its spelling again from its own folder. Sweep: `FileValueBindings` 144 hits, `file_values` 178, `sender.snapshot/call_sender/bound_snapshot` 12 hits (4 unbound) across darkmatter/lib, claudine/lib, claudine/cli | fixed | Darkmatter: prologue/epilogue, reference graph, `::map` mappers, dictionary entries, directive `set.`/object `set=` copies (with cache key), nested `as_markdown`, preflight and graph setter overlays carry bindings. Claudine: referenced root rows, guards, nested containers, proxy/prep senders, preflight approvals (graph walk, call layers, `record_call_inputs`, body documents), loops, failure lifecycle views, exact and template shell tasks carry bindings; root values resolve from their source context. Docs known-limits removed and skills published. All children closed; full claudine L1 18231/18231; macOS round 2 all five packages pass; Windows failures fixed and rerun |
| R1-F2.1 | Claudine task state for rows loaded by a root `sequence:` reference: same selected file as the direct sequence (`judge_referenced_root_document`, `run_step_task`) | fixed | Referenced root document's prepared bindings now reach the task working state (`judge_referenced_root_document`, `run_step_task`); `with_file_provenance::file_value_rows_owned_by_a_root_reference_keep_the_documents_binding` (parity with `…_directly_invoked_document_keep_its_binding`) failed before, passes |
| R1-F2.2 | Referenced prompt lifecycle shell with prefix approval: approve and execute the same selected absolute argument (`resolve_graph_shell_approvals`) | fixed | `resolve_graph_shell_approvals` stamps commands with the `ComposeReport.file_values`; `file_value_contract::file_value_sequence_prompt_lifecycle_shell_runs_the_prefix_approved_selected_file` failed before, passes |
| R1-F2.3 | Control: same prompt shell with template approval keeps passing | clean | `file_value_contract::…_fills_the_template_with_the_selected_file` passes |
| R1-F2.4 | Darkmatter `prologue` scalar direct copy includes the bound file | fixed | `section_target_text` reuses the body directive's bound-target rewrite in composition, preflight and graph; `file_value_transclusion_section_copies_include_the_bound_file` (scalar/list prologue/epilogue) failed before, passes; control `…_section_built_text_uses_ordinary_lookup` |
| R1-F2.5 | Darkmatter `prologue` list-item direct copy includes the bound file | fixed | Same test, list-item prologue |
| R1-F2.6 | Darkmatter `epilogue` scalar direct copy includes the bound file | fixed | Same test, scalar epilogue |
| R1-F2.7 | Darkmatter `epilogue` list-item direct copy includes the bound file | fixed | Same test, list-item epilogue |
| R1-F2.8 | Reference graph/check scalar prologue checks the bound file | fixed | `…_section_reference_check_selects_the_bound_file`: failed before with `MissingLocalTarget` in `docs/sub/mod.md`; now walks the bound file with no issue |
| R1-F2.9 | Reference graph/check list prologue checks the bound file | fixed | Same test, list prologue (shares the fixed code path; only the first shape was observed failing because the test stops at its first case) |
| R1-F2.10 | Reference graph/check scalar epilogue checks the bound file | fixed | Same test, scalar epilogue (same code path) |
| R1-F2.11 | Reference graph/check list epilogue checks the bound file | fixed | Same test, list epilogue (same code path) |
| R1-F2.12 | `::map files "item => item"` then `::file {{ item }}`: mapped direct copy keeps identity | fixed | Collection callbacks evaluated with bindings (`call_tracked`); `…_a_mapper_copy_keeps_the_item_binding` failed before; negative control `item => item + ''` reads the neighbor |
| R1-F2.13 | Dictionary collection `::file {{ i.value }}`: binding placed under the entry's `value` member | fixed | Entry files placed under `value`; `…_a_dictionary_entry_value_keeps_its_binding` covers `i.value`, `{key, value}` destructuring and `e => e` |
| R1-F2.14 | `::file ./child.md set.bound_copy='{{ spec }}'`: child's `absolute(bound_copy)` returns caller's selected file | fixed | `bind_setter_files` carries a whole-value `{{ path }}` setter's binding via new `ComposeOptions::directive_file_values`, adopted only where the directive `set` won the key (global setters keep precedence). `…_a_directive_setter_copy_carries_the_binding` failed before (returned `docs/sub/mod.md`); negative control `{{ spec + '' }}` gets the neighbor |
| R1-F2.15 | Frontmatter `as_markdown('::file {{ spec }}')`: nested child inherits the live binding | fixed | Nested frontmatter composition seeded with live caller-input bindings; `…_frontmatter_as_markdown_reads_the_bound_file` failed before; built-text control still reads the neighbor |
| R1-F2.16 | Control: array collection filter/sort callbacks keep bindings | clean | New control `…_filter_and_sort_callbacks_keep_item_bindings` passes |
| R1-F2.17 | Control: direct body `::file`/`::code` and their reference checks | clean | Existing `…_file_and_code_targets…` and `…_reference_check_selects_the_bound_file` pass |
| R1-F2.18 | Control: proxy/prep inheritance; retry, resume, loop reuse; lifecycle direct-copy `set` | clean | `with_file_provenance::` proxy/prep shadow tests, `file_value_an_equal_text_plain_write_clears_the_identity`, `file_value_a_whole_value_set_keeps_the_identity`, `file_value_a_retry_copy_keeps_the_identity`, `file_value_a_loop_pass_keeps_a_written_identity` pass |
| R1-F2.19 | Control: direct/inline sequence and referenced rows with explicit task `with:` file literal | clean | `file_value_an_inline_sequence_task_binding_ignores_a_receiving_shadow`, `file_value_a_referenced_sequence_task_binding_matches_the_inline_one`, `write_with_routes` direct/root/nested pass |
| R1-F2.20 | Control: explicit isolation, same-text plain replacement, child defaults, group merge | clean | Darkmatter `…_explicit_replacement_and_isolation…`, `…_constructed_or_literal…`; Claudine `file_value_an_explicitly_supplied_isolated_value_keeps_its_identity`, `file_value_a_childs_default_outranks_the_sequences_live_binding`, `file_value_a_same_text_write_merged_from_a_group_clears_the_identity` and siblings pass |
| R1-F2.21 | Remove the sequence "known limits" paragraphs from `claudine/docs/topics/flow-control/sequences.md` and `claudine/docs/use-skills/use-claudine/sequences.md`, then `just publish-skills` | fixed | Known-limits text replaced in `claudine/docs/topics/flow-control/sequences.md`, `claudine/docs/use-skills/use-claudine/sequences.md`, and `.claude/skills/claudine/SKILL.md`; `just publish-skills` run in `claudine/` and `darkmatter/` (both exit 0) |
| R1-F2.22 | Sweep: referenced-row `when:` guard (`root_step_guard`) built without bindings | fixed | `file_value_a_referenced_rows_guard_reads_the_documents_binding` failed before, passes |
| R1-F2.23 | Sweep: nested sequence/group container state (`sequence_values`) drops `prepared.file_values` | fixed | `file_value_rows_owned_by_a_nested_document_keep_its_binding`, `file_value_an_inline_nested_list_inherits_the_documents_binding`, `file_value_a_nested_documents_events_keep_its_binding`, `file_value_a_nested_markdown_documents_events_keep_its_binding` failed before, pass |
| R1-F2.24 | Sweep: container `proxy`/`prep` sender (`own_sender` → `call_sender`) unbound | fixed | `file_value_a_nested_containers_prep_hands_on_the_binding` fails with the fix reverted, passes |
| R1-F2.25 | Sweep: root sequence `proxy`/`prep` sender (`root_call_sender`) unbound | fixed | `file_value_a_root_sequences_prep_hands_on_the_binding` fails with the fix reverted, passes |
| R1-F2.26 | Sweep: whole-reference caller layers (`whole_reference_layers`) snapshot without bindings | fixed | Bound snapshot used; template tests pass with and without it (the graph's bound whole-reference call appears to supersede the site), so no failing reproduction exists |
| R1-F2.27 | Sweep: sequence preflight inputs snapshot ignores `OwnerValues.file_values` | fixed | `call_layers` uses the owner bindings; the four `file_value_an_eager_receiver_*` tests pass with and without it (no failing reproduction) |
| R1-F2.28 | Sweep: directive `set.` overlay in Darkmatter preflight collection, reference graph, and remote transclusion | fixed | Same setter carry in preflight and graph; `…_preflight_walks_the_bound_file` and `…_setter_reference_check_selects_the_bound_file` fail with the new calls disabled and pass with them. Remote children use the same child-options builder (no remote test: needs a network fixture) |
| R1-F2.29 | Sweep: Claudine composition runner failure lifecycle frontmatter (`harness_plan`/`shell_approval`) built without bindings | fixed | `file_value_contract::file_value_a_refused_shells_blocked_event_reads_the_selected_file` |
| R1-F2.30 | Sweep: loop `initialize` and gate views built without bindings (check against R1-F2.18) | fixed | `file_value_contract::file_value_a_loops_initialize_and_gate_read_the_selected_file`; loop views keep a caller binding only for keys whose value is unchanged (`engine.rs::bound_view`) |
| R1-F2.31 | Sweep: prewarm classification views drop bindings (speculative cache) | clean | `prewarm/classify.rs` makes any function call ineligible (`SkipReason::FunctionCall`), so a prewarmed phrase reads only plain text identical with or without a binding, and the cache is keyed by final text; the preflight view was bound anyway because it also feeds early shell binding |
| R1-F3 | Validation confuses equal file text from different origins. Class: file-value provenance is decided by matching a value's text against caller-supplied texts rather than by the occurrence being checked. Sweep: `with_supplied_values\|without_supplied_values\|supplied_values()\|SuppliedValues\|adopt_supplied_values` 15 code sites in darkmatter/lib and simplified-schema/lib; no other consumers | fixed | Origins now keyed by occurrence: `CallerOrigins::with_supplied_occurrences` (JSON pointer → context) bound per instance by `CallerOrigins::judging`; `MatchKeyword::check` asks `validate::occurrence` (`Occurrence::{Supplied, Authored}`) for its node. Decision: bind by node identity inside the validated instance (jsonschema 0.55 gives keywords no instance path); rejected re-judging by problem pointer (failures collapse to the `anyOf` wrapper) and respelling caller text (changes path syntax). Root-arm selection adds an `Authored` applicability so a document-only `match` failure still types the caller's leaves. `caller_file_origins` 42/42; all children closed including native Windows |
| R1-F3.1 | Root-union, named object `author.avatar` beside absolute `author.cover`: succeed | fixed | `an_authored_named_object_path_equal_to_a_supplied_one_keeps_the_document_origin` failed before, passes |
| R1-F3.2 | Same named type inside `authors[0]`: succeed | fixed | `an_authored_array_item_path_equal_to_a_supplied_one_keeps_the_document_origin` failed before, passes |
| R1-F3.3 | Same named type inside `byid.primary`: succeed | fixed | `an_authored_dictionary_value_path_equal_to_a_supplied_one_keeps_the_document_origin` failed before, passes |
| R1-F3.4 | Control: authored cover written explicit relative still succeeds | clean | `an_authored_relative_path_beside_a_supplied_one_is_the_control` passes |
| R1-F3.5 | Control: Windows invalid-cover fixture with native absolute text reports only `/author/cover` | clean | Native Windows full `darkmatter` run: `caller_file_origins::a_launch_path_the_document_authors_stays_refused_beside_the_same_supplied_path` PASS; Linux pass |
| R1-F3.6 | Windows, authored cover with `/` separators: report only `/author/cover` | fixed | Native Windows full `darkmatter` run: `caller_file_origins::a_portable_spelling_of_a_launch_path_the_document_authors_refuses_only_the_cover` PASS (also `an_authored_{named_object,array_item,dictionary_value}_path_equal_to_a_supplied_one_keeps_the_document_origin` and `a_supplied_path_equal_to_an_authored_one_elsewhere_keeps_the_caller_origin` PASS) |
| R1-F3.7 | Control: existing 35 caller-origin tests keep their outcomes | clean | All 35 existing tests pass; new cross-talk tests `a_supplied_path_equal_to_an_authored_one_elsewhere_keeps_the_caller_origin` (failed before) and `a_launch_path_the_document_authors_elsewhere_stays_refused_beside_the_same_supplied_path` pass |
| R1-F3.8 | Sweep: `match` keyword chooses origin by string equality (`MatchKeyword::check` via `JudgedIn`) | fixed | Text lookup removed from `MatchKeyword`; unit test `file_match::tests::a_supplied_occurrence_is_judged_from_its_origin_and_an_equal_authored_text_is_not` |
| R1-F3.9 | Sweep: arm-scoped validators and validator cache key carry the supplied-text map (`scoped_to`, `key_bytes`) | fixed | Validators compile without supplied values; cache key no longer carries them; `scoped_to` drops them. simplified-schema `file_match`/`schema_identities`/`validate::`/`caller` 102/102; darkmatter cache-validity/rewrite-arm-validators/layering suites 81/81 |
| R1-F3.10 | Sweep: authored-copy detection by text plus a second pass that cannot undo a first-pass refusal | fixed | `authored_copies`/`collect_authored_copies`, the second validation pass, and `without_supplied_values` deleted; docs `darkmatter/docs/topics/schemas/definition.md` and repo skill `.claude/skills/darkmatter/requests.md` updated |
| R1-F4 | Reference baseline normalization corrupts overlapping path aliases. Class: when a test placeholder helper rewrites several spellings of one directory and one spelling contains another, replacing the shorter first corrupts the longer. Sweep: `git grep -c -E '"<(WS\|TMP\|ROOT\|…)>' -- '*.rs'` 7 files; 25 placeholder `.replace` hits in 14 test files triaged | fixed | Both helpers now sort workspace spellings longest first and dedupe (`longest_first` in `reference_report_baselines.rs`, `spellings_of` in `compose_combined_report.rs`); no baseline re-blessed; regressions `a_canonical_spelling_that_contains_the_workspace_normalizes_without_its_prefix` and `a_canonical_root_that_contains_the_workspace_normalizes_without_its_prefix`. `just test-slice 'test(/^reference_report_baselines::/) \| test(/^compose_combined_report::/)'`: 106/106 pass, both with ordinary TMPDIR and with TMPDIR set to a Linux symlink alias whose canonical path ends with the alias text |
| R1-F4.1 | `validate_refs_broken_markdown` under an aliased temp dir | fixed | Failed under the aliased TMPDIR with the sort removed; passes with it |
| R1-F4.2 | `validate_refs_broken_json` under an aliased temp dir | fixed | Failed under the aliased TMPDIR with the sort removed; passes with it |
| R1-F4.3 | `validate_refs_listing_json` under an aliased temp dir | fixed | Failed under the aliased TMPDIR with the sort removed; passes with it |
| R1-F4.4 | `graph_validate_broken_markdown` under an aliased temp dir | fixed | Failed under the aliased TMPDIR with the sort removed; passes with it |
| R1-F4.5 | `graph_validate_broken_json` under an aliased temp dir | fixed | Failed under the aliased TMPDIR with the sort removed; passes with it |
| R1-F4.6 | Control: remaining ten module tests unchanged | clean | All ten pass in the aliased run with and without the sort; baselines unchanged |
| R1-F4.7 | Sweep: `darkmatter/cli/tests/l1/compose_combined_report.rs` replaces raw then canonical spelling with no sort (same class) | fixed | Same longest-first sort added; its new regression fails without the sort and passes with it; whole module passes plain and aliased |
| R1-F4.8 | Sweep: other multi-spelling redaction helpers (`darkmatter/cli/tests/common/mod.rs`, `claudine/cli/tests/common/wrap.rs`, `dry_run_check.rs`, `recursive_schema_golden.rs`, `sniff` snapshots, `level2_lifecycle_control.rs`, both `error_renderer_corpus.rs`) | clean | Read each: `common/mod.rs` `paths_to_redact`, `dry_run_check.rs`, `recursive_schema_golden.rs`, sniff `snapshots.rs` sort longest first; `claudine/cli/tests/common/wrap.rs` and `level2_lifecycle_control.rs` `diagnostic_tail` replace the canonical (longer) path first; both `error_renderer_corpus.rs` scan positionally, so `/var/…` cannot match inside `/private/var/…` |
| R1-F3.11 | Found late: eager-file rewrite through `$ref` steps can validate an intermediate copy, so a supplied value inside a property-level union reached that way is judged from the document when choosing the rewrite arm (assigned with R1-F1.14) | fixed | The walker now judges the original instance inside the `CallerOrigins::judging` scope; `schemas::rewrite::tests::a_supplied_value_behind_a_reference_keeps_its_origin_after_a_sibling_is_rewritten` fails on the old walker and passes |
| R1-F3.12 | Found late: simplified-schema has no working `just test-slice` recipe | clean | simplified-schema `just test-slice` refuses (its `just test` does not use `_test_local_all`); ran `BISCUIT_TEST_NARROW='…' just _test simplified-schema --features work-counters,terminal`, 102/102 and `shipped_artifact` 124/124. Full `just test` there runs at the closing gate |
| R1-F1.18 | Found late: eager values without a launch checkout were spelled relative instead of absolute | clean | Spec rule "Without a launch checkout, local spellings are absolute" now holds for nested/expression eager values too; four expectations updated: lib `compose_setters::caller_file_origins::an_authored_sibling_keeps_the_document_origin`, cli `compose_setters::origins::a_union_arm_selects_with_the_origin_of_a_nested_file_setter`, `recursive_schema_rewrite::composition_rewrites_an_eager_file_seven_levels_into_a_recursive_type`, `schema_union_pipeline::compose_rewrites_an_eager_file_union_item_and_keeps_lazy_items` (fake `.git`, not a checkout) |
| R1-F1.19 | Found late: a caller/setter value that is itself a template (`x={{ … }}`) is caller-owned, so `DocumentFiles` skips it and its eager file leaf stays unbound after evaluation | fixed | `composed_template` treats a caller value as a template only when it holds `{{ … }}` and is not a `FileReference` (`{{VAR}}` env references stay with the caller projection); `DocumentFiles` selects an evaluated caller template from the caller's origin. Lib `file_value_composition::file_value_caller_template_is_selected_from_the_launch_directory` failed before (`SchemaValidationFailed`), CLI `compose_setters::pending_values::a_templated_file_setter_selects_from_the_launch_directory` (top-level, nested, object) passes; `schema_validation::tests::caller_remote_file_value_interpolates_from_the_request_environment` still passes |
| R1-F2.32 | Found late: two `::map` copies with equal setter text shared one cached child, so a plain item got the bound item's file | fixed | Setter files are now part of the child cache key; covered by the `::map` case of the R1-F2.14 test (one bound and one plain item) |
| R1-F2.33 | Found late: object-form directive setter `set={ x: '{{ spec }}' }` carries no file binding | fixed | `bind_setter_files` handles `set_object`; `file_value_transclusion_an_object_setter_copy_carries_the_binding` failed before (neighbor), passes for composition, built text, `set.NAME=` precedence, preflight approval and reference check |
| R1-F2.34 | Found late: child cache key may omit `inherited_file_values`, so two parents with equal state text but different bindings could share a cached child | fixed | Options fingerprint encodes `inherited_file_values`; `file_value_transclusion_equal_state_text_with_different_files_is_not_shared` failed before under `CacheAccessMode::ReadWrite`, passes in both modes and orders; unit `inherited_file_values_partition_identity_by_selected_entry` asserts the fingerprint differs |
| R1-F2.35 | Found late: a nested container's whole-value `set` dropped the identity | fixed | `file_value_a_nested_containers_whole_value_set_keeps_the_identity` |
| R1-F2.36 | Found late: exact shell tasks bound at preflight resolved text, on every route including the direct one | fixed | Darkmatter reads bindings from the `ResolutionContext`; `reapproval::compose_approval_value`, `ResolvedShellValue`, `containers.rs::prepare_shell_call`, and late task values now pass `with_file_values`. `file_value_a_{direct,root_referenced,nested}_shell_task_runs_the_selected_file` |
| R1-F2.37 | Found late: a template shell filled at the turn lost the binding | fixed | `file_value_a_later_template_shell_task_runs_the_selected_file` fails with `templates.rs` reverted, passes |
| R1-F2.38 | Found late: a loop condition read the spelling through ordinary lookup | fixed | `SharedFrontmatter::file_values()` returns its bindings; `LoopExpressionLookup` passes them and implements `file_bindings`. `file_value_contract::file_value_a_loop_condition_reads_the_selected_file` failed (1 pass instead of 2), passes |
| R1-F2.39 | Found late: target templates read during sequence preflight input discovery were unbound | fixed | Four `early_binding_state` sites in `inputs.rs` use `Scope::bound_values()` (no failing reproduction) |
| R1-F2.40 | Found late: in sequence preflight input discovery, values a `with:` option resolves reach `sender.call` as plain JSON, dropping any copied binding | fixed | `call_layers` passes the evaluated `with:` files (kept for parity; reverting it changes no observable result in three decoy layouts, because the selected file comes from the walk's call inputs); the observable drop was in the preflight walk, row R1-F2.41 |
| R1-F2.41 | Found late: Claudine sequence preflight walk evaluated a nested call's `with:` without bindings, so an exact-stamped shell ran the wrong file | fixed | `record_prompt_reference`, `load_sequence_with`, `load_markdown_sequence` and the prompt `effective` call evaluate `with:` with bindings (`resolve_target_value_tracked`, `PreparedWith::evaluated_files`); `with_file_provenance::file_value_a_nested_calls_whole_value_with_runs_the_selected_file` failed before (ran the decoy), passes |
| R1-F2.42 | Found late: inline `sequence:` list with `with:` and YAML sequence references recorded in preflight never call `record_call_inputs`, so the CLI approval fallback rebuilds plain `reference.with` records without bindings | fixed | Both preflight sites now call `record_call_inputs` with bound layers, so approval no longer uses the text fallback; `file_value_contract::file_value_a_referenced_rows_call_approves_the_bound_file` and `file_value_an_inline_lists_call_approves_the_bound_file` fail with the lib change reverted (approval saw `docs/sub/mod.md`) and pass; `file_value_contract\|with_file_provenance` 83/83, `preflight_execution_parity` 18/18, preflight unit slices 32+19+200+112 pass |
| R1-F2.43 | Found late: a Markdown `kind: task` file whose inline list has a body step, and which no task calls with `prompt:`, is never registered as a prompt document; its `::shell` is never discovered and the run fails with `internal/bug` `shell_not_pre_approved` (also for literal commands) | fixed | `register_body_document` registers the enclosing Markdown file of an inline list with a body step; an empty `with:` call is also recorded at the container position execution looks up. `preflight_execution_parity::a_task_files_inline_body_step_runs_its_approved_command` and `…_refuses_an_unapproved_command_before_the_run` failed before (`internal/bug shell_not_pre_approved`), pass; `preflight_execution_parity` 20/20; `claudine/docs/topics/flow-control/sequences.md` updated |
| R1-F2.44 | Found late: the R1-F2 setter carry added an `EvaluationLookup` (`SetterLookup`) absent from the lookup-parity inventory, whose default `resolve` read a document `env`/`local`/`ctx` key instead of the reserved root (closing-gate guard failure) | fixed | `SetterLookup` now overrides `resolve`: `fm.` members read the document, a reserved root resolves to an empty namespace (never the same-named document key), a whole `fm` carries nothing. Classified `DocumentOnly` in the lookup inventory with probe `lookup_parity::a_document_only_lookup_never_reads_a_reserved_root_from_the_document`; `lookup_parity` + `file_value_transclusion` slice 23/23 |
| R1-F3.13 | Found late: the R1-F3 repair added an optional context outside `SchemaSource` (closing-gate guard failure) | fixed | `validate::bound_origin` returned `Option<FileResolutionContext>`, which the simplified-schema context guard forbids outside `SchemaSource`; replaced by `validate::occurrence(node) -> Occurrence::{Supplied(ctx), Authored}`, which states who authored the node. `context_construction_guard::only_the_capture_module_builds_a_context_or_reads_the_process` failed at the first gate run and passes in the closing gate |
| R1-F2.45 | Found late: Claudine SubtreeCompose drift baseline named the pre-refactor function (closing-gate guard failure) | fixed | The R1-F2.40 refactor moved the one `SubtreeCompose::new` site of `compose_approval_value` into the shared helper `approval_subtree` (still one call, used by `compose_approval_value` and `compose_approval_value_tracked`); baseline entry renamed with its reason kept. `composition_seams::subtree_compose_baseline_holds_the_line` failed in the first closing gate and passes in the second |
| R1-F1.20 | Found late: the R1-F1.18 expectation update in `schema_union_pipeline::compose_rewrites_an_eager_file_union_item_and_keeps_lazy_items` canonicalized the launch path (failed on macOS cross-check) | fixed | Expectation now built from the document's addressed path (`process.cwd()`), not `canonicalize_simplified`; macOS printed `/var/folders/…` while the test expected `/private/var/…`. Passes on Linux; macOS rerun in the cross-OS rows |
| R1-F2.46 | Found late: macOS cross-check round 1 failed `file_value_a_referenced_rows_call_approves_the_bound_file`, `file_value_an_inline_lists_call_approves_the_bound_file`, `file_value_a_nested_calls_whole_value_with_runs_the_selected_file` (approval and execution spelled the bound file through different path aliases) | fixed | Approval discovery prepared the root sequence's own values under the launch context (`Discovery::options_for` used `apply_to` without `resolving_document_from`), so on macOS (`/var` vs `/private/var`) approval and the run spelled the selected file differently. Fixed in `preflight/inputs.rs`; same correction applied to the CLI's root event values (`wrap/sequence/mod.rs` `root_event_values`, `PrepareOptions::resolving_document_from` made `pub`) for consistency with the run's own preparation. Regression `with_file_provenance::file_value_a_nested_calls_whole_value_with_runs_the_approved_bytes_through_an_aliased_checkout` (Unix; root opened through a symlink) fails without the fix. macOS: `./scripts/cross-check.sh --os macos claudine-cli` on the 3 failing tests + the new one passed 5/5; `file_value_contract` exact rule now uses the addressed path |
| R1-F2.47 | Found late: macOS cross-check round 1 failed `dry_run_body_sections::writing_an_unrelated_key_keeps_the_known_section` (live run exit 1, empty stderr) | clean | Did not recur: alias TMPDIR on Linux alone and in module; macOS alone ×2 and whole `dry_run_body_sections::` module ×2 (86/86 each). Test file unchanged this cycle, uses no file values, and its fixture uses a referenced `sequence: ./nested.md` that the new `register_body_document` does not touch; recorded as a load flake in the full macOS run |
| R1-F2.48 | Found late: sequence preflight reported a false `parameters/missing` for a body step of an inline list whose call supplies the input via `with:` (copy or literal) | fixed | The passive input check of a body step inside an inline list read only `reference.call`, which inline lists never set, so it composed the step with no `with:` values. `CheckedTask` gains `body_call` (moved in from the walk's recorded body calls) and `check_body_task` falls back to it. `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` fails with the fallback removed ("Missing Parameter: spec") and passes; `file_value_contract\|with_file_provenance` 85/85; check-tree, missing-input, body-section and baseline slices 138/138; `dry_run_task_turn_writes` 240/240 |
| R1-F1.21 | Found late: Windows cross-check round 1 failed `file_value_composition::file_value_preflight_approves_the_bytes_a_materialized_file_runs_with` (expectations built with `faithful_path_text`, then compared against the shell-quoted rendering) | fixed | Expectation is native (`absolute()` returns the native spelling per darkmatter/docs/topics/darkmatter-expressions.md); the final assertion un-escapes the shell-quoted Windows path before matching. On Windows, preflight-collected commands equal executed commands. Windows positional rerun: 1/1 pass (round 3); Linux pass |
| R1-F3.14 | Found late: Windows cross-check round 1 failed `recursive_schema_caller_files::a_caller_file_through_a_root_union_match_copy_names_the_launch_file` (assertion expected only the native/escaped spelling of the bound file) | fixed | Verdict correctly named the launch file and its `--set` origin; only the quoted spelling differed (`operand_of` writes `faithful_path_text`, `C:/…`); assertion also accepts that spelling. A second production operand spelling (`selected_file_value` uses `to_string_lossy`) gives no wrong result because `operand_view` overwrites every bound key with the faithful text. Windows positional rerun 1/1 pass (round 2) |
| R1-F2.49 | Found late: Windows cross-check round 1 failed `file_value_contract::file_value_a_referenced_rows_call_approves_the_bound_file` and `…_an_inline_lists_call_approves_the_bound_file` (test's `exact` rule did not match Windows command quoting) | fixed | Windows renders the native argument double-quoted, so the `exact` rule from `selected.display()` never matched; on Windows the helper uses a `prefix argv-recorder` rule (preflight still stamps the exact bytes, and differing run bytes are refused), Unix keeps the `exact` rule. Windows positional rerun of `file_value_a_referenced_rows_call_approves_the_bound_file`, `file_value_an_inline_lists_call_approves_the_bound_file`, `file_value_an_inline_lists_call_supplies_its_body_steps_input`: 3/3 pass; Linux `file_value_contract` 20/20 |

> **inventory complete:** 70 rows

### Outcome

**Complete.** Elapsed: about 7 h 27 min (03:36 to 11:03, 2026-12-15).

Parent findings: 4 total = 4 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

Final verification on Linux, after the last code change:

| Command | Result |
| --- | --- |
| `just test` in `simplified-schema/` | 2856 + 2370 passed |
| `just test` in `darkmatter/` | 21535 passed, 6 slow (see below) |
| `just test` in `claudine/` | 18231 passed; 921 at or above 5 s under concurrent load |
| `just lint` in `simplified-schema/`, `darkmatter/`, `claudine/` | pass |
| `just slow-tests fresh` | exit 0 |
| `just test-slice` on the test files edited after the full runs (`file_value_contract::`, the two Windows-fixed Darkmatter tests) | pass |

A cross-OS check was required: the work changes path handling, diagnostics that contain paths, and more than three packages. Each OS ran the L1 suites of `simplified-schema`, `darkmatter`, `darkmatter-cli`, `claudine` and `claudine-cli`:

| OS | Runs | Result |
| --- | --- | --- |
| macOS (`bolt`) | Round 1, all five packages | 5 failures: R1-F1.20, R1-F2.46, R1-F2.47 |
| | Round 2, all five packages, after fixes | All pass: 2856, 15318, 3461, 8388 and 9521 tests (110 slow in `claudine-cli`) |
| Native Windows (`build-win`) | Round 1, all five packages | 4 failures: R1-F1.21, R1-F3.14, R1-F2.49 |
| | Rounds 2–3, positional reruns of the failing tests and `file_value_an_inline_lists_call_supplies_its_body_steps_input` | All pass |
| WSL2 (`build-wsl`) | One run, all five packages | All pass |

- Windows round 1 package counts: 2855, 15227, 3434, 8289 and 8079 tests. Slow counts were 9 (`darkmatter`), 25 (`darkmatter-cli`), 7 (`claudine`) and 1288 (`claudine-cli`).
- The first Windows attempt hit `The paging file is too small (os error 1455)` while it overlapped the WSL leg on the same machine. It was rerun alone after the clone's `target\` was discarded.
- Windows was not rerun in full after rounds 2–3.
- WSL2 ran on the tree from before the macOS/Windows repairs, which changed only Claudine preflight code and tests. Counts: 2856, 15317, 3459, 8388 and 9520 tests (1215 slow in `claudine-cli`).

#### Slow tests still at or above 5 s

- **Tests added this cycle, Linux.** All share one cause. Each `kind: task` or sequence-container schema variant compiles `simplified_schema::DefaultPlan` with branch tracking, at about 1–1.4 s per variant (114k scopes) against 45–90 ms for a plain prompt.
    - `claudine-cli` `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file`: 11.8 s alone, 13.1–16.5 s in the module (6.2 s on macOS, 14.2 s on Windows).
    - `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input`: 9.4 s alone, 13.3 s under load.
    - `preflight_execution_parity::a_task_files_inline_body_step_runs_its_approved_command` and `…_refuses_an_unapproved_command_before_the_run`: about 7.2 s.
    - Same cause, pre-existing test: `with_file_provenance::a_task_file_with_resolves_from_the_task_file_in_another_directory` measured 3.9–5.7 s.
    - Attempt 1 changed `simplified-schema/lib/src/defaults.rs` to stop two threads compiling one plan and to free scratch memory off-thread. No wall-clock gain (11.83 s), so it was reverted.
    - Attempt 2 tried cheaper fixtures: a `--dry-run` plain fixture took 8.9 s, and a Markdown sequence document was refused (`sequence/not-allowed`). `kind: task` is the only route.
    - Remaining options are structural changes to `DefaultPlan` (lazy branch-tracked scopes, or sharing plans across `format` variants). They were not attempted.
- **Pre-existing `darkmatter-lsp`, Linux package run, no attempt this cycle:** `claudine_task_guards::{task_guards_root_block, task_guards_root_literal, task_guards_inline_sequence}` (5.0–5.6 s), `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema` (5.2 s), `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` (6.4 s), `registered_error_codes::container_events::reads::task_file` (6.5 s).
- **Claudine's pre-existing slow set:** 921 on Linux, inflated by concurrent subagent slices and remote-leg load. No attempt this cycle.

Nonblocking observation outside this spec: a `kind: task` Markdown file with no `$schema` fails its body step with `parameters/unknown /agent` when the run passes an agent setter such as `--claude`. This happens with or without this cycle's changes.
