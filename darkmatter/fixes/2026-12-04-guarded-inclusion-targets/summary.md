---
spec: "2026-12-04-guarded-inclusion-targets/spec.md"
created: "2026-12-12T23:24:59-08:00"
written-by: "claude/opus"
---

# Summary: Guarded inclusion targets

## What was built

An author can now write `::file "{{focus}}" when="focus && file_exists(focus)"`
(or the same with `::code` or `::url`) and have a false guard skip the
inclusion. The guard can be the inclusion's own `when=`, an enclosing
`::block`, `::map`, or `::filter`, or a collection selection
(`filter=`/`while=`/`until=`). Darkmatter evaluates the guard before it reads,
resolves, or fetches the target, so a null value or a missing file under a
false guard is no longer an error. A quoted whole-expression target that
yields `null` or `""` now gets the same `transclude/missing` warning as the
unquoted form. It no longer fails with "Directive target cannot be empty".
`md validate refs`, `md graph --follow --validate`, the reference check
before `md compose`, and Claudine's dry run all follow the same guards.

Approval discovery still inspects every child it can reach, including
permitted remote Markdown under a constant-false guard, so commands still go
through approval before anything runs. A guarded target that names no
existing file no longer hides its siblings during discovery. A new
`condition/always-false` warning fires when a literal condition such as
`false` or `1 > 2` guards an inclusion. The warning is typed
(`err.detail.directive`), can be denied with `md compose --deny`, and is
completed and validated by DMLS in lifecycle handlers. The live
`prompts/_reviews/feature-review.md` now uses the guarded form.

**Packages changed:** `darkmatter` (library: target evaluation, inclusion
site index, guards, discovery, reference graph, the new event),
`darkmatter-cli` (combined compose report, tests), `darkmatter-lsp` (tests
only), `claudine` (library: `composition/prepare.rs`), and `claudine-cli`
(dry-run preview, tests). The change also touched Darkmatter docs, the
`darkmatter` repo skill, the `use-darkmatter` caller skill (published), and
the generated event catalog and lifecycle metadata.

## Departures from the spec

The spec's behavior was built as decided. The implementation log's
`decisions-for-review` records two small differences, and Review 1 accepted
both:

- **The event detail has an extra optional field.** The spec names one
  required field, `directive`. The closed detail schema also declares an
  optional `certain` boolean, because the shared event-placement path adds it
  to every attached event and a closed schema would otherwise reject it.
- **Bare tokens for safe concrete targets.** This departs from the plan, not
  the spec. A concrete evaluated target is written back without quotes when
  it reads back unchanged, and double-quoted otherwise. This keeps dry-run
  directive lines byte-stable, including Windows backslashes.

The spec's non-goal excluded editor diagnostics for guarded targets. Because
of that, DMLS still shows its nullable-target hint on a target guarded only
by its own `when=` (see Follow-up work).

## The review/fix cycle

All reviews were by `codex/gpt-6.1-sol`; all repairs were by `claude/opus`.

| Review | Findings | Repair |
| --- | --- | --- |
| 1 | **3 high, 2 medium.** High: (a) the reference check read a pending shell command's *text* as its output in collection selection predicates, so it reported a missing file that composition would omit; (b) an unquoted mixed target such as `{{ dir }}/notes.md` was evaluated before its guard; (c) call advisories inside unreached targets were still reported, so `--deny all` failed. Medium: (d) the constant-false check missed escaped strings like `"\"a\" == \"b\""` and wrongly flagged an explicit `and(false, true)` call; (e) discovery suppressed every target evaluation error, including malformed JSON data, not only a missing file. | All 5 fixed, plus 71 instance rows and 4 found late (about 3 h). Full Linux suites and cross-OS checks passed. |
| 2 | **1 high.** The repair for (e) judged a target "absent" when one part of a filename template was empty. For example, `./child{{ suffix }}.md` with `suffix: ""` names an existing `child.md`, but discovery skipped it. Its commands were never offered, and repeated copies failed with `NotPreApproved`. | Fixed, with 24 rows (about 45 min). Discovery now judges the complete target, and each excusal is matched to its own site and target instead of by substring. |
| 3 | **1 high, 1 medium.** High: a *quoted* path template (`'./notes/{{ name }}.md'` with `name: authors' notes`) was still interpolated as body text during discovery, so the apostrophe closed the token and the composition failed with `directive/malformed`. Medium: the Review 2 repair treated a missing property read as grounds to skip a target, which hid an unrelated `data/malformed` error. | Both fixed, with 37 rows (about 1 h 20 min). Quoted templates now go through the shared complete-target encoder, and the missing-root shortcut was removed. Cross-OS checks passed. |
| 4 | **None.** Production ready. | Not applicable. The reviewer corrected only a tense error in the implementation log. |

Reaching production ready took **four reviews** (three repairs). The author
did not have to rule on anything during the cycle. The one author ruling
(remote children stay in approval discovery) was made on 2026-12-06, before
implementation.

## Lessons learned

### 1. Discovery's "absent target" exception was inferred from proxies (Reviews 1, 2, 3)

**What happened.** The spec allows only two excuses during approval
discovery: the complete target yields no value, or the local lookup reports
`NoMatch`. Each attempt to implement that rule used a cheaper proxy:

- Phase 1 excused any failure whose span overlapped a guarded target, which
  caused finding (e).
- Repair 1 excused a target when one interpolation in it was empty, which
  caused the Review 2 finding.
- Repair 2 excused a target when the expression read a missing property,
  which caused the Review 3 medium finding.

Each repair closed its own finding and introduced the next one. This class
cost three review rounds and most of the roughly 5 hours of repair time.

**What worked.** The final repair judged only the complete target's
evaluated value and the resolver's typed failure. Each excusal records its
authored site and decoded complete target and must match both exactly.

**Prevention.**

- **How specs and plans are written:** when a spec defines a narrow
  exception, the plan should state it as a predicate on the final typed
  outcome. It should then list the "proxy true, real cause different" cases
  as required tests: an empty segment that still yields a concrete path, a
  missing root followed by an unrelated failure, and malformed existing
  data.
- **Repair prompt under `prompts/`:** any new recovery or excusal predicate
  should come with a test where its proxy condition holds but the excuse
  must not apply.

### 2. Target token boundaries had several rewrite paths, and only some used the encoder (Reviews 1, 3)

**What happened.** A target can be spelled three ways: a whole expression,
an unquoted template, or a quoted template. It is read by six consumers:
composition, discovery, references, pending reads, advisories, and the
editor. Phase 1 sent only whole expressions through the new encoder and
logged leaving templates on the old body path as a decision-for-review.
Review 1 found the unquoted template case (b). Repair 1 fixed that spelling
only, so Review 3 found the same token-boundary defect for quoted templates
whose value contains a matching quote followed by a space.

**What worked.** Every template target, in every reader, now goes through
the `darkmatter` functions `evaluate_inclusion_target` and
`encode_target_token`. The test `an_encoded_target_reads_back_as_one_token`
checks the encoding round trip.

**Prevention.**

- **How plans are written:** enumerate the spelling × reader matrix
  explicitly instead of naming a single "target" rule. Plan Rule 4 was read
  as covering only whole values.
- **Tests:** add a shared adversarial value set (spaces, both quote
  characters followed by whitespace, `=`, `::`, line breaks) that every
  target spelling must round-trip.
- **`darkmatter` repo skill (`compose.md`):** state the invariant that no
  directive target is spliced as body text.

### 3. Incomplete plan rules were logged as decisions instead of open work (Review 1)

**What happened.** Plan Rule 5 required held call advisories. The log
recorded "Not done in this phase" as a decision-for-review, and no later
phase picked it up, which caused finding (c). The pending-command guard
detector covered `when=` but not the selection predicates the spec names,
which caused finding (a).

**What worked.** Both were completed in Repair 1.

**Prevention.** The final phase of `prompts/_implement/implement-plan.md`
should check every numbered plan Rule against the log. A rule marked "not
done" should block the "implementation complete" status. A
decision-for-review should be a choice between valid options, never a
placeholder for unfinished work.

### 4. Normalization erased authored syntax (Review 1)

**What happened.** The constant-false classifier compared authored text to
evaluated text and failed on escaped quotes. The parser in the `darkmatter`
library also lowers `&&` to `and(a, b)`, so the classifier could not tell an
explicit call from the operator. This caused finding (d).

**What worked.** The classifier now uses decoded authored text with an
offset map and spanned syntax that keeps `&&` distinct from `and(...)`.

**Prevention.** Tests for a spec rule about authored syntax should use the
spec's own wording as cases: "a function call anywhere" calls for an
explicit-call test, and "parsed authored expression" calls for an escaped
literal. This belongs in the `rust-testing` skill's guidance on deriving
test cases from spec text.

## Follow-up work

1. **DMLS nullable-target hint on own-guarded targets** (`darkmatter-lsp`).
   DMLS still flags `::file "{{ focus }}" when="focus && file_exists(focus)"`,
   which is the form now used in `prompts/_reviews/feature-review.md`. The
   proposed fix is to have DMLS's passive directive-target analysis read the
   directive's own `when=` and suppress the hint when the guard tests that
   same value. The spec's non-goal deferred this; it is recorded in the
   implementation log's decisions-for-review.
2. **Caller-skill links that climb to the repo root.** In the
   `just publish-skills` publisher, a repo-root link such as
   `darkmatter/docs/transclusion/block-transclusion.md` is published as
   `./darkmatter/docs/…`, relative to the installed skill, so it does not
   resolve there. This existed before the fix (`fm-transclusion.md` has the
   same problem) and was noted in the Phase 5 log.
3. **Windows and WSL slow tests.** Review 4 carries the inventory forward:
   `user_event_catalog::*` at 5–12 s on WSL and Windows, Claudine
   `installed_registration::*` at about 8.5 s on WSL, and hundreds of
   `claudine-cli` process-spawn tests at or above 5 s on Windows and WSL. No
   isolated timings or speed-up attempts were recorded. This needs its own
   fix with before and after measurements.
4. **Windows null-directory template (verify only).** Phase 1 recorded that
   `::file "{{ dir }}/log.md" when="dir"` with `dir: null` fails with
   `transclude/malformed-path` on Windows, because `/log.md` is an absolute
   path there. The test row was changed instead of the product. The Review 2
   repair now excuses any resolution failure of a template with a no-value
   segment at its own site, which probably resolves this, but no Windows run
   has checked that exact case. Add a Windows-shaped regression test or
   confirm with `just cross-check darkmatter --os windows`.
5. **Minor, existing behavior (optional).** `md graph --output json` counts
   transclusion `line` numbers after false `::block` regions are removed.
   Claudine's live output also prints a `::block` constant-false warning
   before an earlier `::file` one, so warnings are not in source order. Both
   are noted in the Phase 4 log and neither is required by the spec.
