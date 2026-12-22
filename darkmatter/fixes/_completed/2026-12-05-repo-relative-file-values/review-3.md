---
$schema: feature-review.yaml
ready: false
findings:
  - id: R2-F2
    priority: high
    description: Transclusion setters still discard identity when a copy needs the full expression context
    result: fixed
  - id: R3-F1
    priority: high
    description: Union selection judges imported file defaults from the receiving document
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-15T16:00:36-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-3.md
previous: 2026-12-05-repo-relative-file-values/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-15T16:16:38-08:00"
next: 2026-12-05-repo-relative-file-values/review-4.md
---

# Review of repository-relative file values

The fix is **not production ready**. The listed container-default repairs
work, but an imported default still fails when a union checks it from the
wrong directory. Setter transfers also remain incomplete: expressions that
copy a selected file can lose its identity because the transfer helper
rejects function calls or cannot read the context used by the original
expression. Both findings have ordinary authoring examples and can be
repaired within the specification without an author decision.

## Previous Finding Verification

The required instances below are the previous repair ledger's children,
including its late additions. A test that asserts the repair's chosen
behavior does not establish that the behavior satisfies the specification.
Neither earlier review contains a `## Human rulings` section. Review-1's
four findings were closed by review-2; no blocked or unresolved earlier
finding needs to be carried separately.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — Nested eager defaults still arrive after their readers | R2-F1.1–R2-F1.22: containers, readers, preflight, Claudine inputs, declaring files, unions, config placement, documentation, and default attribution | verified fixed | All listed regression cases passed in the 123-test Darkmatter and 113-test Claudine slices. The config-array test passed in the 77-test slice. Simplified Schema's 111-test slice passed, including declaring-file records for imported list/pattern defaults. Source and documentation checks are itemized below. | None of the listed reproductions remains. The imported-default union-context sibling is new finding R3-F1; the repaired literal/default-container cases remain fixed. |
| R2-F2 — Transclusion setters drop file identity for computed indexes | R2-F2.1–R2-F2.20: both setter forms, computed selectors, child reads, graph, approvals, constructors, scope, effect guard, documentation, quoting, and the disputed pending-input scan | partially fixed | Existing transclusion tests pass for variable, negative, dictionary, chained, conditional, constructor, scoped and quoted copies. However, R2-F2.17's test deliberately expects a copied file to select the neighbor when its index calls `length()`. Direct public composition confirms that wrong selection; downstream checks and approvals follow the neighbor too. R2-F2.18's new call exception records the same contract violation in the topic page and skill. | Keep R2-F2 open for the call-bearing copy in .17 and the associated documentation in .18. The complete remaining sweep below also includes newly checked context-dependent and nested copies. R2-F2.20 is not an established file-identity defect; see its row below. |

The R2-F1 verification covered every ledger child:

| Required instances | Evidence |
| --- | --- |
| .1–.8 | Public `file_value_composition` tests check literal/imported mappings and lists, computed containers, caller/data overrides, copied identity, dirty comparisons, lazy controls, and shell command collection. |
| .9–.10 | Claudine's actual CLI tests check defaults below sequence/task `default-values`, `with:`, proxy, prep, and inherited containers. |
| .11–.12 | Imported list, dictionary, and computed-container defaults return `types/note.md`, with the selected identity on both the default and its copy. Inspected all materialization callers' declaring-context plumbing. |
| .13–.15 | Existing tests pass for a template-selected root arm, a common default on several arms, and a default beside a nested template. These fixtures resolve the default from its ordinary document context; they do not cover R3-F1. |
| .16 | `config::load::tests::a_default_below_an_array_goes_into_its_element` passes. Inspected the shipped config schema: this remains a defensive path, not an added config field or admission rule. |
| .17 | Checked schema-validation and authoring-schema topics and the Darkmatter/Simplified Schema skill updates against the repaired preparation path. The union-origin defect is separately reported below. |
| .18 | All five `composition_defaults::first_pass_readers` regressions pass for string/nested/computed defaults, authored precedence, and null. |
| .19 | Inspected prepared and ordinary embedded schema loading. Both lack an on-disk declaring file by their documented contract; the default uses its host/document context. There is no imported disk file to preserve in this row. |
| .20–.22 | Root-pattern default, authored root-pattern eager leaf, and literal-trigger-versus-document-pattern tests pass. Inspected declaration preference and default-file lookup. |

## Unblocked Findings

### R2-F2 — Transclusion setters still discard identity when a copy needs the full expression context

**Authority: spec.** The Decision requires “A direct copy, including a nested
member or list item” to carry identity with spelling, and applies the same
rule to transclusion. Acceptance criteria 3 and 4 require a receiving
document beside a same-named neighbor to read the bound path. The remaining
R2-F2.17 reproduction is a list-item copy; calling `length()` to select the
item does not build new file text. No author ruling grants an exception.

**Defect class:** a value handoff reconstructs identity with a restricted
second evaluation instead of carrying the original expression's tracked
result, so a valid copy becomes an ordinary string.

In Darkmatter,
[`bind_setter_files`](darkmatter/lib/src/markdown/compose/transclusion/engine.rs)
filters the entire expression through `call_free`, including branches that
the expression never executes. Its
[`SetterLookup`](darkmatter/lib/src/markdown/compose/transclusion/engine.rs)
also resolves reserved namespaces to absence. Thus a call-free copy can
still take a different branch during reconstruction. Both dot and object
setter forms share these restrictions, including nested leaves and setters
inside a collection. Composition, reference checking, and shell preflight
all receive the resulting unbound string.

Reproduce with the existing `file_value_transclusion` checkout. A caller
supplies `spec=sub/mod.md` from the root; `docs/sub/mod.md` is a different
file beside the receiving documents:

```yaml
---
$schema:
  spec: file(required; eager)
files: "{{ [spec] }}"
---
::file ./child.md set.bound_copy='{{ files[length(files) - 1] }}'
```

With `docs/child.md` containing `{{ absolute(bound_copy) }}` and
`::file {{ bound_copy }}`, the child prints the path of `docs/sub/mod.md`
and includes its body. The following expressions have the same failure:

```text
file_exists(spec) ? spec : other
ok ? spec : absolute(other)          # ok is true; the call is not executed
spec || absolute(other)              # spec is present; the call is not executed
ctx.repo_root != null ? spec : other
ctx.repo_root != null ? files[index] : other
```

All six expressions retain the root file when copied in frontmatter, passed
directly to `absolute()`, or used directly as a `::file` target. Across both
setter forms, the child instead reads the neighbor; reference validation
reports the neighbor's deliberately broken link, and preflight approves
`echo neighbor` rather than the root file's `echo caller`.

The table retains the original child IDs and adds new children to this
still-open class. “Clean” means a public reproduction produced the expected
selection, or the stated invariant rules this identity-loss mechanism out.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F2.1 | Dot setter | `files[index]` | Clean: root file | Root file |
| R2-F2.2 | Object setter leaf | `files[index]` | Clean: root file | Root file |
| R2-F2.3 | Dot setter | `files[-1]` | Clean: root file | Root file |
| R2-F2.4 | Object setter leaf | `files[-1]` | Clean: root file | Root file |
| R2-F2.5 | Dot setter | `dict[chosen]` | Clean: root file | Root file |
| R2-F2.6 | Object setter leaf | `dict[chosen]` | Clean: root file | Root file |
| R2-F2.7 | Scalar/literal-selector controls, both forms | `spec`, `files[0]`, `dict['main']` | Clean: root file | Root file |
| R2-F2.8 | Child transclusion after computed setter | Original variable/negative/key selectors | Clean: caller body | Caller body |
| R2-F2.9 | Reference graph after computed setter | Original selectors; broken neighbor | Clean: no issue, root visited | Root visited |
| R2-F2.10 | Shell preflight after computed setter | Original selectors; distinct commands | Clean: `echo caller` | `echo caller` |
| R2-F2.11 | Frontmatter and direct-target controls | Original computed selector | Clean: identity retained | Identity retained |
| R2-F2.12 | Receiving schema, plain replacement, cache and precedence | Existing eager-child/match, concatenation, equal-state cases | Clean in existing public tests | Bound copies keep identity; built/plain text uses lookup |
| R2-F2.13 | Conditional and fallback controls | Call-free ternary and logical-or, both forms | Clean: selected root file | Selected root file |
| R2-F2.14 | Constructor controls | Dot list/object; object-form list/nested member | Clean: copied leaves select root | Per-leaf identity |
| R2-F2.15 | Chained-selector controls | `nested[chosen].x`, `(files)[index]` | Clean: root file | Root file |
| R2-F2.16 | Collection-scope control | `files[i]` inside `::map` | Clean: each item's own file | Each item's own file |
| R2-F2.17 | Dot and object setters' call guard | `files[length(files) - 1]` | Neighbor; existing test asserts this wrong result | Copy retains root identity, with no repeated effectful evaluation |
| R2-F2.18 | Topic, skill, and helper contract | Function-call exception to copying | Explicitly promises plain lookup for this copy | Describe the specification's copy-versus-built-text rule |
| R2-F2.19 | Authored-option recovery | Option's own quote inside a template; both forms/styles | Clean: root file; built-text control selects neighbor | Preserve each result |
| R2-F2.20 | Disputed pending-shell target scan | Raw target's inner quote | No established identity-loss instance: this map identifies unresolved shell inputs, before such an output has a selected-file identity | No grammar change or author decision is required to repair this finding |
| R2-F2.21 | Dot and object setter condition | `file_exists(spec) ? spec : other` | Neighbor | Root identity |
| R2-F2.22 | Dot and object setter, unused branch | `ok ? spec : absolute(other)` | Neighbor, although the call never runs | Root identity |
| R2-F2.23 | Dot and object setter, unused fallback | `spec \|\| absolute(other)` | Neighbor, although the call never runs | Root identity |
| R2-F2.24 | Dot and object setter's namespace lookup | `ctx.repo_root != null ? spec : other` | Neighbor after reconstruction cannot read `ctx` | Root identity |
| R2-F2.25 | Same lookup feeding item selection | `ctx.repo_root != null ? files[index] : other` | Neighbor | Root identity |
| R2-F2.26 | Child file operand | `absolute(bound_copy)` for the six failing expressions, both forms | Neighbor's absolute path | Root's absolute path |
| R2-F2.27 | Child transclusion | `::file {{ bound_copy }}` for all six expressions, both forms | Neighbor's body | Caller body |
| R2-F2.28 | Reference graph/validation | Same six copies; only neighbor links to a missing file | `MissingLocalTarget` from neighbor | No issue; visit root |
| R2-F2.29 | Shell preflight | Same six copies; files hold distinct commands | `echo neighbor` | `echo caller` |
| R2-F2.30 | Full-evaluator controls | Same six expressions in frontmatter, direct `absolute()`, and direct `::file` | Clean: root file throughout | Preserve tracked selection |
| R2-F2.31 | Built-text control | `spec + ''`, both setters and direct operands | Clean: neighbor, its reference issue and command | Preserve ordinary lookup for new text |
| R2-F2.32 | Constructor and nested object-form leaves | Call-bearing selector inside dot list/object and object-form list/mapping | Neighbor for the copied leaf in all four shapes | Root identity on the copied leaf |
| R2-F2.33 | Context-dependent setter in collection scope | `ctx.repo_root != null ? i : other`, both forms | Neighbor for the bound item | Item's bound root identity |

Keep one evaluation per expression and transfer that evaluation's bindings
to the setter options. Darkmatter already tracks these selections correctly
on the other surfaces shown above. Retaining the original result also keeps
the actual namespace values and collection scope, without maintaining a
second definition of which expressions count as copies. Preserve the existing
ordinary-text, precedence, isolation, and occurrence-specific cache behavior.
Replace the regression test's neighbor expectation and correct the topic and
skill exception in the same repair.

### R3-F1 — Union selection judges imported file defaults from the receiving document

**Authority: spec.** “A caller setter resolves from the launch directory, a
document value or default from its source context,” and “Apply the rule at
each selected file leaf, including lists, mappings, defaults, and selected
union arms.” Acceptance criterion 2 requires eager defaults and selected
arms to expose the correct spelling. This is a newly found sibling of
R2-F1's default preparation; its enumerated container cases remain fixed.

**Defect class:** an inserted default's declaring origin reaches file
binding after branch validators have already tested its relative text from
the receiving document, so a valid file is rejected before it can bind.

In Darkmatter,
[`DocumentFiles::materialize`](darkmatter/lib/src/markdown/compose/document_files.rs)
prepares the default and retains its declaring context, but invokes the
schema walk with its raw relative value. The property and root union
validators in
[`rewrite.rs`](darkmatter/lib/src/markdown/schemas/rewrite.rs)
judge that value before the leaf callback selects the file from the
default's context. An eager file nested inside an object union has the same
problem even when the leaf itself is not a union. Final schema validation
then rejects the raw, unbound default.

Use the existing imported-default fixture, with `types/note.md` present
and **no** `docs/note.md`:

```yaml
# types/types.yaml
kind: schema
types:
  Paths:
    spec: file(eager; default(./note.md)) | literal(none)
    label: string
```

```yaml
---
# docs/prompt.md
$schema:
  paths: Paths@../types/types.yaml
paths:
  label: the note
copy: "{{ paths.spec }}"
---
ABS={{ absolute(copy) }}
```

Public `Markdown::compose_with` returns `SchemaValidationFailed` at
`/paths/spec`, naming the default's declaring schema but judging
`./note.md` from the receiver. Expected: `paths.spec` and `copy` both show
`types/note.md`, with identity selecting `types/note.md`. Adding an unrelated
`docs/note.md` makes the composition succeed and select `types/note.md`.
That neighbor must not decide whether the declaring schema's file exists.

The sweep used 36 public compositions: six receiving shapes, each with a
plain eager leaf and a file-or-literal union leaf, under three lookup setups.
Only one field or fixture condition changed per control. In the table,
“declaring-only” means only `types/note.md` exists; “shadowed” adds
`docs/note.md`; “rooted” uses `&/types/note.md` as the default.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F1.1 | Property-union branch check | Imported mapping's `spec`, declaring-only | Schema rejection for union leaf; plain eager control succeeds | Both select the declaration's file |
| R3-F1.2 | Same check below array traversal | `(Paths@../types/types.yaml)[]`, declaring-only | Union leaf rejected; plain eager succeeds | Same bound default and copied identity |
| R3-F1.3 | Same check below dictionary traversal | Dictionary of imported `Paths`, declaring-only | Union leaf rejected; plain eager succeeds | Same bound default and copied identity |
| R3-F1.4 | Root pattern's imported value | Root `<string>` selecting `Paths`, declaring-only | Union leaf rejected; plain eager succeeds | Same bound default and copied identity |
| R3-F1.5 | Object-union branch validator | Imported `Paths` versus an object requiring `label: literal(other)`, declaring-only | Both plain and union eager leaves rejected | Choose the note object's arm and bind its default |
| R3-F1.6 | Root-union branch validator | Literal `kind: note` arm containing imported `Paths`, declaring-only | Both plain and union eager leaves rejected | Choose the note arm and bind its default |
| R3-F1.7 | Early dependent read and final schema verdict | `copy` and `absolute(copy)` in all six shapes | Failing cells return no composed result; error names default, not an authored value | Readers see spelling/identity; valid default is accepted |
| R3-F1.8 | Shadowed-destination control | All six shapes, both leaf declarations, with `docs/note.md` added | Clean: all 12 compositions bind and copy `types/note.md` | Preserve selection independently of the neighbor |
| R3-F1.9 | Repository-rooted reference control | All six shapes and both leaf declarations using `&/types/note.md` | Clean: all 12 compositions bind and copy `types/note.md` | Preserve reference handling |
| R3-F1.10 | Non-union leaf controls | Mapping, list, dictionary, and root pattern, declaring-only | Clean: all four plain eager leaves bind and copy `types/note.md` | Preserve repaired R2-F1 behavior |

Judge a default occurrence from its declaring context during the branch
checks as well as during target selection. Keep the existing schema rules
for selecting an eager file, ambiguous alternatives, pending values, and
invalid-default attribution. This needs no new file-reference syntax or
permission policy. Add public regressions with the target present only
beside its declaring schema; the current always-shadowed fixture masks the
failure. The schema-validation topic's declaring-file explanation should
remain true for union checks too.

## Blocked Findings

None. Both repairs implement the existing spelling-and-identity contract.
Neither needs a public-format, security-policy, or scope decision. The
previous repair's non-file-default preparation choice uses the existing
default engine and needs no author reaffirmation.

## Recurrence

- **R2-F2 continues the identity-handoff class from review-1.md R1-F2 and
  review-2.md R2-F2.** The original variable/negative/key-selector repairs
  work. The repair's call-free reconstruction adds another restriction and
  its .17 test blesses the wrong file. Its reduced namespace lookup also
  misses context-selected siblings. The earlier sweep should have checked
  copy decisions using a function, a skipped fallback call, and a captured
  context value, then followed those values into child reads, graph checks,
  approvals, nested containers, and collection scope. The table now carries
  those sites. This is not an author-approved exception.
- **R3-F1 repeats default preparation's class from review-1.md R1-F1 and
  review-2.md R2-F1**, with the additional origin-sensitive branch decision.
  The previous declaring-file fixtures always supplied a receiver-side
  neighbor, allowing the wrong-context existence check to succeed. The
  missing sweep was the same imported default with only its declaring
  target present, through property, object, and root unions. All six
  receiving shapes and the shadowed/rooted controls are checked here.

Repeated syntax reconstruction is producing successive setter omissions.
The contract nevertheless has a concrete boundary: retain the identity
already attached to the evaluated result when that result copies a file;
new text keeps ordinary lookup. These findings concern that stated boundary
and ordinary inputs, rather than an expanded escaping or hostile-input
guarantee. Acceptance criteria 2–4 require the affected defaults and child
reads, so both findings are high priority.

## Verification and requirement coverage

Temporary probes extended the existing public-API checkout fixtures. They
were removed, and both test files were restored byte-for-byte to their
pre-review contents. No production or permanent test changes were made.
The spec was not edited. Full package and cross-OS runs were not repeated.

| Acceptance criterion | Verification level and evidence | Result |
| --- | --- | --- |
| 1: Git comparisons, path spellings, launch directories, both CLIs | L1 public composition and actual `md`/Claudine CLI fixtures | Existing controls pass |
| 2: Eager/document/default/with values, nesting, ambiguity, matches, lazy values | L1 existing composition, caller-origin, recursive/union, default and Claudine tests; 36 imported-default probes | Listed repairs pass; R3-F1 remains |
| 3: File functions, transclusion/actions, plain text, missing lazy candidate, mutation boundary | L1 selected-path reads, real structured writes/rereads, CLI boundary checks, and setter probes | Direct cases pass; R2-F2 remains |
| 4: Proxy/transclusion, inline/referenced sequences, reuse, isolation, replacement | L1 Claudine CLI with fake provider; Darkmatter transfer/cache tests | Listed sequence/default repairs pass; setter copies remain R2-F2 |
| 5: Checkout/worktree, outside/separate/no repository, symlinks and separators | L1 launch-spelling tests and CLI symlink/alias tests; inspected target-specific coverage and existing remote record | Local controls pass; no new native-OS result claimed |
| 6: Shell spelling, absolute arguments, approval parity | L1 actual CLI argument recorders, sequence parity and public command discovery | Existing controls pass; wrong copied-file approvals are R2-F2 |
| 7: Structured persistence and reread in each destination context | L1 `file_value_effects`, including lazy destinations, nested checkout, lists/mappings/JSONL and refused mutation escape | Pass |
| 8: Printed frontmatter and Markdown inside a data report | L1 actual `md` deliverable assertions | Pass |

Successful focused runs on Linux:

- Darkmatter composition/transclusion/mutation/defaults: **123/123**.
- Claudine file-value/provenance/approval: **113/113**, with the four slow
  tests reported below.
- Darkmatter read/CLI/caller-origin/config-array/launch-spelling slice:
  **77/77**.
- Simplified Schema defaults/file-match slice: **111/111**, through
  `BISCUIT_TEST_NARROW` and the shared `just _test simplified-schema
  --features work-counters,terminal` recipe.
- Darkmatter reference/combined-report slice under an overlapping alias:
  **106/106**, with unchanged baselines.
- Darkmatter recursive rewrite/caller, CLI union and context/lookup guards:
  **45/45**.
- Temporary direct-target control: **1/1**, checking the six expressions
  that fail when transferred by setters.

The diagnostic probes deliberately failed after collecting their public
results: the 36-composition default sweep took 0.575 s, the 16-case setter
sweep covering composition/reference/preflight took 0.969 s, and the
container/scope follow-up took less than one second. These were review
probes, not failures in the existing suite.

`just check-tier-coverage darkmatter claudine simplified-schema` reports
zero stranded tests. Inspected consolidated L1 module declarations,
target declarations, and CI features for the affected tests. They compile
and are selected by L1. No keyboard, terminal encoder, glyph styling,
browser, or focus requirement is introduced; Level 1 is appropriate here.

The input robustness matrix adds no format-admission cases. These changes
operate on schema-selected values and internal origin metadata after the
existing loaders; the config change only places already prepared defaults.
No new field reader or document loader was added. Inspected the changed
`Option`, defaulting, `filter_map`, and `.ok()` sites: they do not introduce
new missing/null/type admission defaults. The semantic failures in the two
findings are tested through public results rather than a private parser.

### Reported slow tests

The same four Claudine tests remain slow on Linux. Two prior attempts for
their shared default-plan compilation cost are already recorded: attempt 1
changed synchronization/scratch-memory release, measured 11.83 s without
improvement, and was reverted; attempt 2 tried cheaper fixtures, whose plain
dry run still took 8.9 s, while a Markdown sequence alternative was refused
as `sequence/not-allowed`. This review makes no third attempt and no new
solo or full-package timing claim.

| Test in `claudine-cli::l1` | Earlier recorded alone / module or package | Review-2 slice | Review-3 slice |
| --- | --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | 11.8 s alone; 13.1–16.5 s in-module | 13.995 s | 13.425 s |
| `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` | 9.4 s alone; 13.3 s under load | 10.835 s | 11.185 s |
| `preflight_execution_parity::a_task_files_inline_body_step_runs_its_approved_command` | About 7.2 s; alone/package split not recorded | 8.757 s | 7.572 s |
| `preflight_execution_parity::a_task_files_inline_body_step_refuses_an_unapproved_command_before_the_run` | About 7.2 s; alone/package split not recorded | 7.554 s | 8.068 s |

Earlier records also report the following; these are not new measurements
or readiness findings:

- Linux `with_file_provenance::a_task_file_with_resolves_from_the_task_file_in_another_directory`:
  3.9–5.7 s. Six earlier DMLS cases were 5.0–6.5 s:
  `claudine_task_guards::{task_guards_root_block, task_guards_root_literal,
  task_guards_inline_sequence}`,
  `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema`,
  `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`,
  and `registered_error_codes::container_events::reads::task_file`.
- The latest repair reports seven Linux DMLS cases at 5.0–6.0 s under load
  and 3.8–4.7 s alone, without listing their identities. It reports 575 slow
  Claudine tests at host load around 18; earlier counts ranged 526–921.
  `dry_run_body_mode::admitted_standalone_task_group_registers` was 11.0 s,
  within its recorded 10.0–13.1 s range. Complete identities and
  before/after figures for those sets are absent from the record.
- Review-1 also reports older Linux
  `task_input_precedence::{a_present_setter_target_outranks_a_missing_task_file_with,
  a_missing_setter_target_outranks_a_task_file_with,
  a_task_file_with_decides_without_a_setter}` at 8.0–8.8 s; two
  `dry_run_body_mode` cases at 11.2/10.9 s in-package and 8.9 s alone; and
  `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching`
  at 10.0 s in-package and 8.2 s alone. No new attempt is claimed.
- Native Windows
  `claudine_editor_parity::depth4_start_then_branch_hovers_generated_verbs_and_parameters`
  timed out at 16.7 s in the latest repair's package run and passed alone
  at 6.56 s. It is unchanged by this work. That repair also reports 12 slow
  WSL tests without a complete identity/timing list. Older cross-OS counts
  and their record gaps remain as reported in review-1; no remote speed
  attempt or new cross-OS run was made here.

## Implementation record corrections

Corrected the implementation log's current claims that list/computed/caller
container defaults remained broken and that the five alias-report baselines
were still an open cost. Added a dated note distinguishing repaired cases,
the newly found union-origin failure, and the actual verification. Historical
phase measurements remain intact. These corrections are informational,
not findings or requests for human review.

## Repair

> **started at:** 2026-12-15T16:16:38-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F2 | Transclusion setters discard identity when a copy needs the full expression context. **Class:** a value handoff rebuilds file identity by evaluating the authored expression a second time with restricted rules instead of keeping the tracked bindings of the first evaluation, so a valid copy turns into a plain string. Sweep: `grep -rn "evaluate_with_bindings\|whole_value_span\|call_free\|SetterLookup\|set_files"` over `darkmatter/` and `claudine/`; only `bind_setter_files` reconstructs, 3 callers. | fixed | Every child closed. One evaluation now: `Evaluator::eval_bound` (`interpolation/evaluator.rs:418`) returns the value with its file bindings; `interpolate_text_deferring` stores it on `TextEdit::bound`, and `DataRanges` keeps exact bound runs through `after_edits`/`after_splices`/`with_data`. `bind_setter_files(directives, current, data)` (`transclusion/engine.rs`) now only looks up the run that wrote each `set.NAME` value or object-form leaf and keeps it when that value equals the held value. Removed `call_free`, `SetterLookup`, template masking and authored-line projection. Rejected: widening the second evaluation (still runs calls twice) and a separate report sidecar (duplicates `DataRanges` bookkeeping). Mutation check: forcing an early return fails the new consumer, map, pending, constructor and whole-template tests. |
| R2-F2.1–.16 | Original selector, consumer, constructor, chained, collection-scope and built-text controls; expected results as in the review table | already fixed | Existing selector, consumer, constructor, chained, cache/isolation and `::map` cases pass unchanged in `file_value_transclusion` (56/56) and `compose_setters` (114/114). |
| R2-F2.17 | `files[length(files) - 1]`, both setter forms → root identity, no repeated effectful evaluation; flip the test that asserts the neighbor | fixed | Test renamed `file_value_transclusion_setter_with_a_call_in_the_index` and now expects the root; comment rewritten. The call runs once, in the body pass. |
| R2-F2.18 | Topic (`transclusion.md` function-call exception), repo skill (`darkmatter/compose.md` `call_free` text), and helper docblocks → describe copy-versus-built-text rule | fixed | `darkmatter/docs/topics/transclusion.md`: exception removed; function-selected indexes, conditions, `\|\|` and `ctx` reads listed as copies, with the `length()` example; built text such as `spec + ''` and `'./{{ spec }}'` explained. `.claude/skills/darkmatter/compose.md` and the `engine.rs`, `types.rs`, `report.rs` docblocks describe bindings carried from the body pass. Caller skill `use-darkmatter/authoring.md` already stated the rule without exception. |
| R2-F2.19 | Option's own quote inside a template, both forms/styles → root; built-text control → neighbor | already fixed | The three `option_quote` tests pass; reading the composed line removes the need for masking. |
| R2-F2.20 | Disputed pending-shell target scan | clean | No code change; the pending-shell target scan identifies unresolved shell inputs before any selected-file identity exists, as the review states. |
| R2-F2.21 | `file_exists(spec) ? spec : other`, both forms → root | fixed | `setter_condition_calling_a_function` (dot and object forms) → root. |
| R2-F2.22 | `ok ? spec : absolute(other)`, both forms → root | fixed | `setter_unused_arm_with_a_call` → root. |
| R2-F2.23 | `spec \|\| absolute(other)`, both forms → root | fixed | `setter_unused_fallback_with_a_call` → root. |
| R2-F2.24 | `ctx.repo_root != null ? spec : other`, both forms → root | fixed | `setter_condition_reading_ctx` → root. |
| R2-F2.25 | `ctx.repo_root != null ? files[index] : other`, both forms → root | fixed | `setter_ctx_condition_selecting_an_item` → root. |
| R2-F2.26 | Child `absolute(bound_copy)` for the six expressions → root's absolute path | fixed | The .21–.25 cases assert the child's `absolute(bound_copy)` is the root's absolute path. |
| R2-F2.27 | Child `::file {{ bound_copy }}` for the six expressions → caller body | fixed | `consumers_of_*`, one test per expression across both forms: child `::file` includes the caller body. |
| R2-F2.28 | Reference graph for the six copies → no issue, root visited | fixed | Same `consumers_of_*` tests: `validate_references` reports no issue and visits the root. |
| R2-F2.29 | Shell preflight for the six copies → `echo caller` | fixed | Same tests: `compose_preflight` approves `echo caller`. |
| R2-F2.30 | Frontmatter, direct `absolute()`, direct `::file` controls → root | clean | Primary evaluation paths unchanged; `eval` now delegates to `eval_bound` and drops the extra value. `inline::interpolation` + `interpolation::evaluator` 145/145; `file_value_composition`/`file_value_reads` pass. |
| R2-F2.31 | `spec + ''` built text, setters and direct operands → neighbor | clean | `setter_concatenation_is_plain_text`, new `built_text_setter_selects_the_neighbor_in_every_consumer` (neighbor, its broken link, `echo neighbor`), and `constructed_or_literal_text_uses_ordinary_lookup` pass. |
| R2-F2.32 | Call-bearing selector in dot list/object and object-form list/mapping leaves → root per leaf | fixed | `setter_constructors_with_a_call_carry_each_leaf` covers dot list, dot object, object-form list and mapping. |
| R2-F2.33 | `ctx.repo_root != null ? i : other` inside `::map`, both forms → item's root | fixed | `setter_ctx_condition_in_a_map_reads_the_item`; the body pass evaluates with the item frame. |
| R2-F2.34 | Composition caller (`pipeline/phases.rs` transclusion phase) must take the body pass's bindings | fixed | `pipeline/phases.rs` transclusion phase passes the body pass's `DataRanges`. |
| R2-F2.35 | Pre-flight walk caller (`preflight/collect.rs`), prepared body and condition-blind expansion → same bindings | fixed | `preflight/collect.rs` passes the prepared body's and the expansion's `scan_data`; preflight assertions in the consumer tests pass. |
| R2-F2.36 | Reference graph caller (`reference/graph.rs` `prepare_content`) → same bindings | fixed | `reference/graph.rs` reads the same `DataRanges` from `prepare_content`; graph assertions pass. |
| R2-F2.37 | A setter template that awaits shell output and is filled by `resolve_pending` → carries the bindings of that evaluation | fixed | `setter_evaluated_after_a_command_carries_the_binding`: a condition true only after `::shell git init made` runs, then selects `spec` → root. |
| R2-F2.38 | `SetterLookup` re-export and its `lookup_parity` inventory row/test → removed with the reconstruction | fixed | `SetterLookup`, its re-export and `lookup_parity` coverage removed; `lookup_parity.rs` equals HEAD and its inventory guard matches every `EvaluationLookup` impl (`test(/lookup_parity/)` passes). |
| R2-F2.39 | Other handoffs: directive targets, lifecycle `set`/`with:`/operands, `compose_tracked`, collection items, Claudine sequence `with:` (run and preflight), `proxy`/`prep` `with:`, loops and child inputs → carry their single evaluation's bindings | clean | Sweep found no other second evaluation: directive targets, lifecycle `set`/`with:`/operands, `compose_tracked`, collection items, and Claudine sequence `with:` (run and preflight), `proxy`/`prep`, loops and child inputs copy recorded `FileValueBindings` from their one evaluation. Claudine `file_value_contract` 28/28 and `preflight_execution_parity` 20/20 after the change. |
| R3-F1 | Union selection judges imported file defaults from the receiving document. **Class:** a branch, arm, or verdict decision judges an inserted default's relative file text from the receiving document's context instead of the default's declaring context, so a valid default is rejected before binding. Sweep: every validator compiled with the document `base_dir` that sees prepared defaults (`ArmValidators`, `validate_instance`, composition verdict) and every caller of them. | fixed | Every child closed. One rule for every judge: an eager string leaf at or below a filled default is judged as the absolute path of the file it selects from its declaring context, and its JSON Pointer is bound to that context for `match()`. Composition: `DocumentFiles::select_default_leaves` (`document_files.rs`) before the arm walk; verdict: `declared_default_view` (`schema_validation.rs`); non-compose: one shared `EffectiveSchema::select_default_files` used by `validate_instance` (`schemas/mod.rs`). Leaves counted by `rewrite::eager_leaves_below`/`declares_eager_file_at`, reusing `fragments_below`, so a `literal(none)` arm does not block. Rejected: resolving every string under a default (misjudges literal/pattern arms); diffing authored values in `validate_instance` (inherited keys look like defaults); per-validator copies. |
| R3-F1.1 | Imported mapping's `spec` union leaf, declaring-only → binds `types/note.md` | fixed | `file_value_declared_note_mapping_{plain,union}_declaring_only`. |
| R3-F1.2 | Same below array traversal | fixed | `…_list_union_declaring_only` failed before the fix at `/paths/0/spec`; passes. |
| R3-F1.3 | Same below dictionary traversal | fixed | `…_dictionary_union_declaring_only` failed before the fix at `/paths/main/spec`; passes. |
| R3-F1.4 | Root pattern's imported value | fixed | `…_root_pattern_{plain,union}_declaring_only`. |
| R3-F1.5 | Object-union branch choice, plain and union leaves → note arm, bound default | fixed | `…_object_union_{plain,union}_declaring_only` choose the note arm and bind the default. |
| R3-F1.6 | Root-union branch choice, plain and union leaves → note arm, bound default | fixed | `…_root_union_{plain,union}_declaring_only`. |
| R3-F1.7 | Early `copy` / `absolute(copy)` readers and final verdict in all six shapes → spelling/identity, accepted | fixed | Every matrix case asserts `copy == types/note.md`, the bound identity, and `ABS=` the absolute `types/note.md`. |
| R3-F1.8 | Shadowed-destination control → still `types/note.md` | clean | 12 `…_shadowed` cases kept as regressions; all select `types/note.md`. |
| R3-F1.9 | `&/types/note.md` rooted control → unchanged | clean | 12 `…_rooted` cases kept as regressions. |
| R3-F1.10 | Non-union leaf controls (mapping, list, dictionary, root pattern) → unchanged | clean | Four `…_plain_declaring_only` non-union cases pass. |
| R3-F1.11 | Composition's final verdict judges raw defaults inserted before conversion and by a newly matched trigger (`schema_validation.rs` `operand_view`) → judged from the declaring file | fixed | `file_value_trigger_union_default_resolves_from_the_trigger_file` (written match and default-only match); failed before the fix. |
| R3-F1.12 | Defaults declared in a referenced `$schema` file or trigger layer, through a union → declaring file | fixed | `file_value_referenced_schema_union_default_resolves_from_the_referenced_file`; failed before the fix. |
| R3-F1.13 | `md schema validate` (`validate_instance`) of a document with an imported eager default, plain and union, declaring-only → accepted | fixed | Reproduced: `schema_validate::schema_validate_judges_an_imported_default_from_its_declaring_file` (cli) exited 1 before the fix; passes. |
| R3-F1.14 | DMLS frontmatter diagnostics for the same document → no false diagnostic | fixed | Reproduced: `required_defaults::an_imported_file_default_is_judged_from_the_type_file_that_declares_it` (DMLS) published `parameters/invalid-value` at `/paths/spec` before the fix; passes. |
| R3-F1.15 | Claudine pre-validation (`validate_authored_values`) at launch and sequence preflight → no false launch failure | fixed | Reproduced: `composition::schema::defaults_tests::an_imported_file_default_is_judged_from_its_declaring_file` and cli `file_value_contract::file_value_an_imported_union_default_{launches_from_its_declaring_file,passes_sequence_preflight}` failed before the fix; pass. |
| R3-F1.16 | Claudine status classification and launch-control verdict → do not report the default invalid | fixed | The same `defaults_tests` case asserts status is not `Invalid` and launch controls keep the default with no refusals; both go through the repaired `validate_instance`. Those two assertions were not shown failing independently, since the earlier pre-validation assertion panicked first. |
| R3-F1.17 | `match(...)` on an imported default → judged against the declaring file's selection | fixed | `file_value_imported_default_match_is_judged_from_its_declaring_file` (`match(./*.md)`, plain and union); failed before the fix. |
| R3-F1.18 | `darkmatter/docs/inline/schema-validation.md` declaring-file text (says defaults use the document's context) → defaults, including union checks, resolve from their declaring file | fixed | `darkmatter/docs/inline/schema-validation.md` (line-131 bullet, "Properties with a default", and a new bullet: a default resolves from the file that declared it, for arm and branch choice, `match()` and the verdict, with an example). `.claude/skills/darkmatter/compose.md` and `.claude/skills/simplified-schema/SKILL.md` updated; no caller skill needed a change. |
| R3-F1.19 | Claudine post-compose verdicts (`files.operands`, completion) → judge the bound default | fixed | The cli compose test runs the post-compose verdicts against the bound default. |
| R3-F1.20 | Claudine `default-values`, `with:`, sequence caller values; Darkmatter config; inline `$schema` default → unchanged | clean | Claudine `file_value_contract` 30/30 and `with_file_provenance` pass; inline `$schema` default tests and the config-schema slice (15/15) pass. |
| R3-F1.21 | Missing-default attribution (no note anywhere) → still reported at the default | clean | New `file_value_imported_default_selecting_no_file_is_still_attributed_to_the_default` (plain and union); `composition_defaults` and `compose_schema` slices pass. |
| R3-F1.22 | Found late: `validate_typed_shell_values` (`schema_validation.rs`) judges unsubstituted defaults among shell-result keys | clean | It keeps only problems under keys whose value is shell output, and shell output is never converted to an object, so no default can sit under such a key; a probe could not reach it. |
| R3-F1.23 | Found late: public `EffectiveSchema::normalize_frontmatter` rewrite (`rewrite_file_value`) | clean | It inserts no defaults; the caller supplies the whole instance, so no declaring-context default reaches its validators. |
| R2-F2.40 | Found late: object-form value written as one template (`set='{{ {bound_copy: spec} }}'`) or a bare list member (`set='{ bound_copy: {{ [spec] }} }'`); a `{{{ spec }}}` literal | fixed | `object_form_whole_templates_carry_their_files` carries the files; `setter_literal_template_carries_nothing` keeps the literal plain. |

> **inventory complete:** 47 rows

### Outcome

**Complete.** Elapsed about 3 h 30 min (16:16 → 19:47 PST).

- **Parent findings:** 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R2-F2, R3-F1).
- **Open finding or child IDs:** none.

**Final verification on Linux (this host)**

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` | 21,635 passed, 10 skipped, 8 slow |
| `just test` in `claudine/` | 18,242 passed, 16 skipped, 572 slow under host load |
| `just lint` in `darkmatter/` and `claudine/` | exit 0 |
| `just check-tier-coverage darkmatter claudine` | 0 stranded |

**Cross-OS check**

The check was required: path handling changed, and the blast radius is five packages (`darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli`). Each OS ran `just cross-check <package> --os <os>`.

| OS | Result |
| --- | --- |
| Native Windows | Every package passed: 15,325 / 3,435 / 2,731 / 8,290 / 8,089. |
| macOS | Every package passed: 15,416 / 3,462 / 2,738 / 8,389 / 9,531. The first `darkmatter` attempt found `bolt` unreachable over SSH; the rerun passed. |
| WSL2 | `darkmatter`, `darkmatter-cli`, `darkmatter-lsp` and `claudine` passed: 15,415 / 3,460 / 2,737 / 8,389. `claudine-cli` was stopped at its 2-hour limit with 5,835 of 9,532 tests run and no failure or timeout; the other 3,697 were **not run**. The rig's load average was about 11 on 12 cores. |

No OS failed. The spec's existing `os-failing: macos` was left unchanged, although macOS passed all five packages here.

**Slow tests**

No test added or changed by this repair reaches 5 s; the slowest new test is 2.4 s.

Pre-existing slow tests:

- **Linux DMLS:** eight tests ran 5.0–5.6 s in the package run. Five of them measured 3.9–4.6 s run together alone: `registered_error_codes::container_events::reads::{catalog_file, group_file}`, `claudine_task_guards::task_guards_root_block`, `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations`, and `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`. This is contention, and it matches the earlier record. No attempt was made this cycle.
- **Linux Claudine:** `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` ran 12.6 s and `…_supplies_its_body_steps_input` ran 10.6 s. Their two earlier attempts are recorded above, so no third was made. With bound recording turned off they measured the same (11.76 s), so this change does not cause them. The other 570 Linux slow tests come from a run under load and are within the recorded 526–921 range.
- **Windows `claudine-cli`:** six tests went over the cross-check's 30 s mark: `dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::initialize::matching` (35.2 s), `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::{initialize,start}::matching` (31.1 s, 33.4 s), `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` (35.4 s), `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` (43.1 s), and `task_input_precedence::a_present_setter_target_outranks_a_missing_task_file_with` (33.6 s).
- **WSL2 `claudine`:** `shared_type_validation_baseline::shipped_routes::standalone_task_invalid` ran 33.5 s.

No speed attempt was made on the Windows and WSL2 tests; they are reported, not chased.
