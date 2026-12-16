---
spec: 2026-12-05-repo-relative-file-values/spec.md
created: "2026-12-16T14:51:30-08:00"
written-by: claude/opus
---

# Summary: repository-relative file values

## What was built

A schema-selected `file` value now has two parts. Its **spelling** is the
Git-style, repository-relative text (`sub/mod.md`) used in prose, effective
frontmatter, comparisons, shell placeholders, and printed output. Its
**identity** is the file that was actually selected, used by file functions,
transclusion, lifecycle actions, and reference checks. Because of this,
`contains(ctx.dirty_files, spec)` now works however the caller spelled the
path and wherever they launched from. A receiving document beside a
same-named neighbor still reads the file the sender selected, and a plain
string with the same text still uses ordinary lookup. Identity follows copies
through nested values, setters, `with:`, `proxy`/`prep`, sequences
(inline and referenced alike), transclusion, retry, and loops. When an action
writes a bound file into another document, it stores a reference that a
later read from that destination resolves to the same file (`sub/mod.md`,
`&/sub/mod.md`, or an absolute path). If no such reference exists, the write
fails with the new `system/file/unrepresentable-reference` error. Schema
defaults resolve from the file that declares them, including the selected
alternative of a union. The four Git lists are documented as
repository-relative. In the 22 shipped prompts, each `dirname(x)` became
`dirname(absolute(x))`.

**Packages changed:** `biscuit-file` (the selected-target API
`SelectedLocalTarget` and `faithful_path_text`), `simplified-schema`
(provenance for occurrences and declarations, and the default planner),
`darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli`,
and `test-toolkit`, plus repo skills, caller skills, and the shipped prompts.
Phases 1–5 are committed. **The repairs from reviews 1–6 are not committed
yet:** about 115 files, +9.4k/−1.2k lines, in `darkmatter`, `claudine`,
`simplified-schema`, and `.claude/skills`.

## Departures from the spec

1. **Bound body transclusion targets show the absolute path.** Darkmatter
   rewrites `::file {{ spec }}` and `::code {{ spec }}` to the selected file's
   absolute path, so composition, the reference graph, and reference checks
   all read the same token. As a result, diagnostics, the reference report's
   `target`, and a directive left as text when transclusion is disabled show
   `/abs/.../sub/mod.md` where the spec says prose uses the spelling. The
   change is recorded in the implementation log's `decisions-for-review` and
   was accepted in review 1's "Implementation decisions" table.
2. **All schema defaults now exist before first-pass readers, not only file
   defaults.** This goes beyond the spec. A repair found that
   `y: "{{ x }}"` read `null` when `x` had a string default. That
   contradicted the "in place before anything reads it" promise in
   `darkmatter/docs/topics/schemas/authoring-schemas.md`. The repair restored
   that promise for every type rather than adding a file-only exception. It
   is recorded in review 2's R2-F1.18 row and its `human-review-items`.
   Reviews 3 and 5 accepted it as matching the documented contract, but **the
   author never ruled on it** (see Follow-up 1).
3. **`normalize_frontmatter` (darkmatter) stays text-only.** It returns no
   identity, and outside a checkout it gives a document-relative path where
   composition gives an absolute one, because the API has no launch scope. The
   spec governs only composition's spelling, so this is a clarification
   rather than a contradiction. It is documented on the function and recorded
   in review 1's R1-F1.17 row.

The prompt migration to `dirname(absolute(...))` goes further than the spec's
audit of shell sites. It applies the spec's rule that built text uses
ordinary lookup, so it is an addition, not a departure. Plan-level
departures do not affect behavior. These include test-file homes, putting the
interpolation docs in `inline/fm-interpolation.md`, and using a schema error
for non-Unicode selected names. They are recorded in the implementation log.

## The review/fix cycle

Codex `gpt-6.1-sol` did every review, and `claude/opus` did every repair.

| Review | Findings by priority | What the repair did |
| --- | --- | --- |
| 1 | **High:** eager file values in nested, computed, defaulted, or shell-produced positions got their spelling late and no identity. **High:** identity was lost at about 50 handoffs: referenced sequence rows, prologue/epilogue, `::map`, directive setters, nested `as_markdown`, shell approval. **Medium:** validation chose a value's origin by matching equal text. **Medium:** a test redactor replaced `/var` inside `/private/var` (5 failing macOS baselines). | Fixed all 4 (70-row ledger, ~7.5 h). Added one materialization hook (`DocumentFiles::materialize`, darkmatter), occurrence-keyed origins (simplified-schema), and bound handoffs throughout Claudine. The cross-OS check then found 7 more failures specific to macOS or Windows, all fixed. |
| 2 | **High:** defaults inside list items, computed containers, and caller-supplied objects still arrived after their readers. **High:** directive setters lost identity for computed indexes (`files[index]`, `files[-1]`, `dict[key]`). | Fixed both (~4.7 h). Widened early defaults to every type (departure 2). One late row (quotes inside templates in the shared directive scanner) was disputed as outside the class. |
| 3 | **High:** the setter repair still dropped identity when a function call or `ctx` read was involved, and its test asserted the wrong file. **High:** union checks judged an imported default from the receiving document. | Fixed both (~3.5 h). The setter now uses the bindings from the body pass's single evaluation (`Evaluator::eval_bound`, darkmatter) instead of re-parsing the expression. |
| 4 | **High:** R3-F1 was still open: the real `md compose` and Claudine CLIs rejected imported defaults under an enforcing root-union `match()`. **High:** a neighbor beside the receiver made a missing declared default succeed. **Medium:** a file marker in an unselected alternative rewrote a string default (a regression from repair 3). | Fixed all 3 (~4.5 h). One DMLS expectation was disputed: the editor deliberately leaves a missing eager file to `md`. |
| 5 | **High:** when two union alternatives declared the same default path in different files, the first file was always used. Whole-file union alternatives lost their defaults' origin. | The reviewer's cycle verdict was **stop: rework the provenance model**. The repair did that rework (~4.9 h): `ResolvedSchema::contested_defaults` (simplified-schema) keeps every declaration, and Darkmatter picks the alternative that matches the value. |
| 6 | **Medium:** nested defaults reported an unselected alternative's lowered-schema location, though the file was correct. | Fixed (~3.8 h) in the default planner itself (`simplified-schema/lib/src/defaults.rs`), which now records which union alternative each depth chose. |
| 7 | None. Production ready. | — |

Reaching production ready took **seven reviews (six repair rounds, about
29 h of repair)**. Total findings ran 4 → 2 → 2 → 3 → 1 → 1 → 0. Two
findings were reopened as partly fixed (R2-F2, R3-F1). One finding (R4-F2)
was a regression introduced by a repair. No author ruling was needed during
the cycle. The spec's two rulings were settled before implementation. The
only item flagged for the author, the default-scope widening, was never
formally ruled on.

## Lessons learned

### 1. Default provenance was rebuilt after the fact instead of carried from the declaration

Most expensive: R2-F1, R3-F1 twice, R4-F1, R4-F2, R5-F1, and R6-F1, across
five rounds and about 21 h.

**What happened.** Simplified Schema kept one declaring file per value path
(`DefaultFiles`). Darkmatter worked out each default's origin, alternative,
and validation context afterward, at each consumer. Every repair added
another projection: early binding, a union-branch view, a failed-selection
view, or a completed-value view. The next review then found a shape that the
projection missed, such as a list index, an enforcing match, a missing
declared target, or a second alternative. R4-F2 was a projection that broke a
string alternative. R1-F3 (origin decided by equal text) belongs to the same
class: provenance keyed by a value instead of by the occurrence or
declaration. Review 3 also showed that the fixtures always had a neighbor
beside the receiver, which hid wrong-context lookups.

**What finally worked.** Provenance became per declaration and was decided
where defaults are produced. Simplified Schema keeps every contested
declaration with its alternative (R5) and records which alternative each
depth chose (R6). No consumer reconstructs it anymore.

**Prevention:**
- **How plans are written.** When a spec says "resolve from its source
  context", the plan must name the data structure that carries that source
  from where it is produced, and must name its key. "Per declaration" or "per
  occurrence" is acceptable. "Per value path" or "per text" is not. Rule 6 of
  this plan named an index, but not what the index was keyed by.
  Add this as a checklist item in the shared planning prompt under
  `prompts/`.
- **Simplified-schema repo skill**
  (`.claude/skills/simplified-schema/defaults.md`). State the invariant: a
  default's file and lowered pointer identify one declaration together, and
  they are decided by the planner, never by consumers.
- **Tests** (`rust-testing` skill). For any lookup that depends on origin,
  the fixture matrix covers four cases: target present only at the correct
  origin, only at the wrong origin, at both, and at neither. Both union
  alternatives are selected in turn.

### 2. Identity was re-derived at handoffs instead of travelling with the value

This covers R1-F1, R1-F2, and R2-F2 twice, over three rounds.

**What happened.** Wherever a value crossed a boundary, it travelled as plain
JSON or text. The receiver then looked the spelling up again from its own
folder. This affected sequence owner state, preflight approval, prologue and
epilogue, collections, and nested composition. The first setter repair
re-parsed the expression with a narrower grammar than the evaluator used. The
second re-evaluated it with restricted rules and wrote a test that asserted
the wrong file.

**What finally worked.** One evaluation now returns the value together with
its bindings (`Evaluator::eval_bound` and `DataRanges`, darkmatter), and every
handoff carries that result.

**Prevention:**
- **Darkmatter repo skill** (`.claude/skills/darkmatter/compose.md`). Never
  rebuild provenance by re-parsing or re-evaluating authored text; carry the
  tracked value. Keep a checklist of the handoff seams in the skill: setters
  in dot and object form, `proxy`/`prep`, inline and referenced sequences,
  shell preflight, reference graph, collections, nested `as_markdown`, loops,
  and caches.
- **Review guidance in the shared repair prompt under `prompts/`.** A test
  that encodes an exception to the spec ("call-bearing copies select the
  neighbor") counts as an open finding, not a decision.

### 3. Phases closed with recorded gaps that contradicted the spec

This was behind most of review 1. Phase 2's "Schema Binding" was "partly
done" and was checked off in Phase 5. Four omissions, including the
validator index and binding interpolated eager values, were deferred "to
avoid another verification cycle". The gaps in referenced sequences were
written into the docs as "known limits". All of these became R1-F1, R1-F2,
and R1-F3.

**Prevention.** In the implement prompts under `prompts/_implement/`, a task
may be marked done only if every remaining gap is either allowed by the spec
or recorded as an explicit departure for the author to rule on. "Known limits"
text in `docs/` that contradicts a finalized spec blocks the phase.

### 4. Test redactors replaced overlapping path spellings in the wrong order

This was R1-F4, a cheap fix. It is repeated because most other redaction
helpers already sort longest-first by hand. **Prevention:** add one
longest-first path-redaction helper to `test-toolkit`, and point to it from
the `rust-testing` skill, so new test modules stop reimplementing it.

## Follow-up work

1. **Rule on the default-scope widening.** Every schema default, of any type,
   is now in place before first-pass readers. Confirm or narrow it (review 2,
   R2-F1.18). It is covered by the `composition_defaults::first_pass_readers`
   tests in darkmatter.
2. **Fix the spec frontmatter before closing.** `os-failing: macos` is stale:
   every package has passed on macOS since review 1's second repair round,
   and again in review 6's run. `status` still reads `finalized-spec`.
3. **Commit the review repairs.** Reviews 1–6 left their repairs uncommitted
   in this worktree.
4. **Reduce the cost of the container default plan.** In claudine-cli,
   `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file`
   takes 12–17 s on Linux and 43 s on Windows, and
   `…_supplies_its_body_steps_input` takes 10–12 s. Each `kind: task` or
   sequence-container schema variant compiles a branch-tracked `DefaultPlan`
   (simplified-schema) in about 1–1.4 s. Two attempts are spent: plan
   synchronization, and cheaper fixtures. What remains is structural: lazy
   branch-tracked scopes, or sharing plans across format variants.
5. **Repair the WSL2 rig's sweep timer.** Its runner path does not exist on
   `build-wsl`, so the disk filled during Phase 5 and the review 2, 4, and 6
   repairs. Each time, `just sweep build-wsl` had to be run by hand.
6. **Optional: carry the binding beside the directive occurrence** instead of
   the absolute-path token (departure 1). Diagnostics and the reference
   report would then show the spelling.
7. **Reuse the request's repository memo for structured writes.** Today each
   bound write runs a fresh `SourceRepositories::for_request` (darkmatter), and
   a destination with an aliased root falls back to an absolute reference.
   This was deferred because the memo would have to be threaded through the
   public `StackInputs`.
8. **Claudine's registered schema artifact refuses contested defaults.** This
   happens in `prepare_registered` (claudine) (review 5, R5-F1.31). Nothing
   shipped declares one today, but a future shipped schema with
   same-path defaults from different files will need an artifact format that
   can carry them.
9. **Decide the shared directive scanner's quote grammar.** In
   `scan_darkmatter_directives` (darkmatter), a quote inside `{{ }}` ends the
   option. About 15 raw consumers depend on this (R2-F2.20, disputed as
   outside this fix).
10. **Pre-existing bug, found during repair 1.** A `kind: task` Markdown file
    with no `$schema` fails its body step with `parameters/unknown /agent`
    when the run passes `--claude`.
11. **Tooling.** `simplified-schema` has no working `just test-slice` recipe.
    Reviewers had to use `BISCUIT_TEST_NARROW` with `just _test`.
