---
spec: "2026-12-04-blast-radius/spec.md"
created: "2026-12-18T08:20:32-08:00"
written-by: "claude/opus"
---

# Summary: `claudine blast-radius`

## What was built

`claudine blast-radius` compares the working tree with a Git base and reports:

- the files and declarations that changed
- the tests to run, in three brackets from nearest to widest
- the documents that may need an edit
- how much of the repository each search covered

`claudine blast-radius select-tests` turns the nearest bracket into exact test
filters under one 200-test budget for the whole change. Neither command runs a
test. Test selection covers Rust only; a changed file in another language is
reported with its tests not selected.

A Markdown author gets the same report from `blast_radius()`, and can look up
declarations with `get_symbols()`, `find_symbol()` and `get_public_symbols()`.
A document can list the code it describes under a `blast-radius` frontmatter
key. The report flags that document when the code changes, and DMLS suggests
names for the list.

**Packages changed:** `sniff`, `tree-hugger`, `tree-hugger-cli`,
`simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`,
`claudine` and `claudine-cli`.

> **Not yet committed:** the plan's last phase (documentation, measurements and
> one small report fix), both review repairs, and the three review files. The
> last commit, `5ad5c0e6f`, ends at Phase 5.

## Departures from the spec

1. **The symbol index uses the cache's existing tables, not the new database
   layout.** The spec left the index design to `2026-12-06-symbol-index`, which
   delivered a design ("layout 2") but no production code. The first repair
   instead put the unused `package` and `file` tables in `tree-hugger` to work.
   This meets the rule that a symbol query must not walk source files, and
   layout 2 stays planned. Recorded in the implementation log's
   `decisions-for-review` and in review 1's repair ledger.
2. **Cache cleanup is only partly in place.** The spec takes it from
   `2026-12-06-cache-eviction`, which is still unimplemented. The first repair
   added a smaller version: when a symbol function publishes a package's file
   list, analyses unused for 30 days are removed, at most once a day. There is
   no size limit, and running only `hug` or the report never triggers it. The
   behavior is described in `tree-hugger/docs/cache-design.md`, but neither the
   log nor a review records it as a departure.

## The review/fix cycle

| Review | Reviewer | Findings | What the repair did |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | **6 high.** The test budget dropped whole groups that partly fit. Symbol queries read every source file. The `--document-root` option was missing. Tests that reach a changed file through another package's code were filed under the wrong package. Naming a Rust module ignored declarations in its separate file. A dependent package vanished from the report when none of its tests could be picked. | Fixed all six in 4 h 49 min, along with 8 related problems found late. |
| 2 | codex/gpt-6.1-sol | **1 high, recurring.** A dependent package still vanished when a test or golden-file edit was combined with another interface change. | Fixed in 4 h 41 min. The review listed 7 failing cases; the repair found and fixed 19 more. |
| 3 | codex/gpt-6.1-sol | None. | Not needed. |

It took **three reviews** to reach production ready. The author had to rule on
nothing. Review 1 leaves one optional confirmation: that layout 2 can stay
planned.

## Lessons learned

1. **"Found nothing" was treated as "nothing is affected".** This caused the
   vanishing dependents in review 1, all of review 2, and most of the second
   repair.
    - **What happened:** the code in `darkmatter` that builds the brackets
      dropped a dependent package when its list of tests was empty, even with a
      proven use of the changed code. The first repair covered each kind of
      interface change alone, but not two together. One searchable change then
      hid another that could not be searched.
    - **What worked:** recording whether a search was complete separately from
      what it found, and deciding certainty for each change. The second repair
      checked every place that combines evidence, using 33 fixtures.
    - **Prevention:** add a rule to the sweep sections of
      `prompts/_implement/implement-suggestions.md` and
      `prompts/_reviews/feature-review.md`: when a decision combines several
      reasons, test them in pairs, and test "incomplete search" beside "no
      result". The summary of `2026-12-06-symbol-index` asked for a similar
      rule in the repair prompt, and neither prompt has one yet.

2. **A missing prerequisite was noticed but not settled.** This led to the
   largest repair in review 1.
    - **What happened:** the plan's December 8 refresh noted that no earlier
      plan would deliver the symbol index and left that "for the author to
      decide". Implementation started anyway and read every source file
      instead, taking 1.3 to 2.6 seconds per query in `darkmatter/lib`.
    - **What worked:** the smallest storage that met the rule, described under
      departure 1.
    - **Prevention:** in `prompts/plan.md`, and in the plan-refresh section of
      `prompts/_reviews/feature-review.md`, require a check that each
      prerequisite delivers the code the plan uses. If it does not, add that
      work as a phase or set `needs-rulings: true`.

3. **The plan lost exact details from the spec.** This caused two findings.
    - **What happened:** the spec says a 214-case test should give 200 selected
      and 14 left over. The plan named the 214-case fixture without the result,
      and the implementer's test asserted the wrong count. The plan also said
      "root arguments" where the spec says `--document-root`, so the option
      shipped as `--root`.
    - **What worked:** tests that assert the spec's own numbers, and a test of
      the built command using the specified option.
    - **Prevention:** have `prompts/plan.md` copy every worked example, with
      its result, and every public name from the spec word for word. Have
      `prompts/_implement/implement-plan.md` check them against the spec before
      a phase closes.

4. **Test fixtures were simpler than real code.** This caused two findings.
    - **What happened:** the module tests used only `mod name { … }` inside one
      file, not the usual separate file. The file-read tests missed the case
      where one package reads a file and another package's test reaches it.
    - **What worked:** fixtures for seven module layouts, and cross-package
      fixtures checked through `select-tests`.
    - **Prevention:** add a short list of required fixture shapes for code
      analysis to the `rust-testing` skill: separate-file modules, a consumer
      in another package, and two targets with the same name.

## Follow-up work

1. **Refresh and implement `2026-12-06-cache-eviction`.** It still needs the 2 GB
   size target and cleanup after any cached request. Its spec assumes the
   package file lists are unused, which is no longer true.
2. **Build symbol index layout 2**, following the delivery stages in
   `2026-12-06-symbol-index`. Nothing in this feature waits on it.
3. **Speed up the report.** On this repository a two-file change takes about
   16 to 18 seconds with a warm cache, and a 95-file change took 3 min 52 s.
   Two savings are already identified:
    - in `tree-hugger`, match file reads to the changed paths before working
      out each package's test targets
    - in `darkmatter`, skip the document walk when no test reads a Markdown file
4. **Time symbol suggestions on a large package.** The spec's target is under
   200 ms. The only large-package timings predate the first repair.
5. **Add test selection for JavaScript and TypeScript**, then the remaining
   languages, in the order the spec sets.
6. **Close the known Rust gaps**, which review 1 accepted:
    - Cargo features are not modeled, so optional dependencies give leads only
    - only the root workspace manifest is understood
    - a whole module re-exported under another name is not followed
    - past depth 2, the path shown to a test can omit steps
7. **Decide on a fix for slow schema defaults in `simplified-schema`.** In one
   profiled `claudine sequence --dry-run`, 2.6 of 4.7 seconds went to preparing
   defaults for two large schemas. This predates the feature and may explain
   many slow `claudine-cli` tests. A real gain needs a redesign of
   `simplified-schema/lib/src/defaults.rs`.
8. **Fix argument quoting in `just cross-check` and Claudine's
   `just test-l2`.** A test filter containing parentheses breaks both recipes.
9. **Repair `just check-test-interrupts` for `tools/evidence-store` and
   `tools/test-audit`.** Both failed in Phases 3 and 6, in code this feature did
   not touch.
