---
spec: 2026-12-06-blast-radius-search-loops/spec.md
created: 2026-12-16T16:13:23-08:00
written-by: claude/opus
---

# Summary: Blast radius search loops

## What was built

`hug blast-radius` and incoming `hug refs` now return the same reports as
before, but much faster on large changes. Each search level asks the cache
one batched question covering every candidate file and every searched name.
A file whose trusted name indexes contain none of those names is skipped
without loading its occurrences. Each remaining file's evidence (imports,
module-bound locals, Rust impl clauses, declared relations, ordinary and
field occurrences) is grouped by name once per level. A changed declaration
now looks only at the groups for its own names, so declarations with no
uses in a file cost nothing there.

On the frozen large change, `darkmatter/lib --depth 2 --json` went from
291.5 s to 99.6 s, about 2.9× faster. The other packages ran 2.3–3.6× faster.
All 21 stdout, stderr and status files matched the predecessor byte for
byte, and so did the 36 outputs from the small loader fixture.

Packages changed: `tree-hugger` (library: cache store and reader,
`SymbolCache`, package reference search, work counters) and
`tree-hugger-cli` (tests only; no production code). Documentation was
updated in `tree-hugger/docs/blast-radius.md`,
`tree-hugger/docs/cache-design/entry-format.md`, and four
`.claude/skills/tree-hugger/` pages.

## Departures from the spec

None in behavior. Two points are recorded but are not departures:

- **Workload substitution.** The spec's measured snapshot (1,459 changed
  files, 799 Rust) was no longer available. The fix used a frozen
  replacement captured with the old binary first: 2,618 tracked differences
  and 1,487 Rust paths, about 1.8× larger. The spec's Acceptance section
  explicitly allows this. It is recorded in the implementation log, Phase 1
  "Freeze Workload" and Phase 4 "Compare Frozen Reports".
- **Plan-level split.** The plan asked for one `FileEvidence::build` that
  took both the file and the level's seeds. The private helper in the
  `tree-hugger` library's `package/references/search.rs` became two methods:
  `build`, which indexes the file only, and `matches`, which pairs that
  index with seeds. This keeps the evidence-index counter free of
  per-seed work. It is in the log's `decisions-for-review`, and review 1
  accepted it.

## The review/fix cycle

| Review | Reviewer | Findings (by priority) | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | none | No repair needed. The reviewer fixed one stale row in the implementation log: the evidence table said the stable `bin/hug` binary was still the predecessor, but Phase 4 had replaced it. This was not filed as a finding. |

One review reached production ready. The author did not have to rule on
anything (`needs-rulings: false`, `human-review: false`, no open rulings).

## Lessons learned

There were no review findings, so these lessons come from friction recorded
in the implementation log. Most expensive first:

1. **Plan acceptance work across phases rather than putting it in the phase
   that produces the code.** The `search_level` counter tests in the
   `tree-hugger` library could not run until Phase 3, when evidence
   indexing existed. The plan's Phase 2 checkpoint therefore could not prove
   the bounds it described. The frozen report comparison also moved from
   Phase 3 to Phase 4. Neither move caused a defect, but each phase closed
   with part of its proof still pending. That is when a regression would
   have been hardest to locate. *What worked:* naming the deferred tests in
   the log and closing them in the next phase. *Prevention:* when a plan
   says a phase checkpoint will run a test, check that the code under test
   exists by the end of that phase. Add this check to the plan-writing
   prompt under `prompts/`.
2. **Evidence records described a moment, not the final state.** The Phase 1
   evidence-layout table described the stable binary as of Phase 1. Phase 4
   replaced that binary without updating the row, and the reviewer had to
   compare bytes to settle the contradiction. *Prevention:* when a later
   phase changes an artifact that an earlier log section describes, update
   that row in place, or have the evidence table name its phase. Put this
   in the implementation prompt's log rules under `prompts/`.
3. **Read-only Git observation rewrote the frozen index.** `git status`
   refreshed stat data in the copied index even with
   `GIT_OPTIONAL_LOCKS=0`. *What worked:* keeping a pristine copy, and
   having the report runner compare and restore it around every run.
   *Prevention:* add this behavior and the restore approach to the
   `rust-devops` skill's Git notes, so the next frozen-workload fix builds
   it in from the start.
4. **Repo skill drift was found by accident.** The `tree-hugger` skill's
   `cli-architecture.md` still named a `loader_mentions` helper that Phase 2
   removed, and `api-reference.md` did not list the new counters until
   Phase 4. *Prevention:* when a phase removes or renames a private symbol
   that a repo skill names, the phase should search `.claude/skills/` for
   that symbol. Add the search to the implementation prompt's per-phase
   drift step.

## Follow-up work

None was left by the reviews. These items are already tracked elsewhere:

- `2026-12-04-runnable-test-dependents` (this spec's `next-spec`) follows
  dependents through more levels to reach tests. It inherits the per-level
  lookup and evidence index.
- The spec's non-goals remain open for future scheduling if wanted: parallel
  search across files, cross-package reference search, and a persistent
  store for resolved references. After this fix, the remaining cost is
  mostly resolver work. The spec's profile attributed about 19 s of the old
  83 s to resolver work, so measure the new profile before choosing between
  these.
