---
spec: "2026-12-06-symbol-index/spec.md"
created: "2026-12-17T01:54:18-08:00"
written-by: "claude/opus"
---

# Summary: symbol index

## What was built

This feature delivers a **measured design**, not shipping code. That is
what the spec's "Delivery and acceptance" section asks for. No user of
`hug`, `md` or DMLS gets new behavior yet. What exists now:

- **A planned design topic**, `tree-hugger/docs/cache-design/symbol-index.md`,
  linked as planned from `tree-hugger/docs/cache-design.md`. It holds the
  executable layout-2 SQLite DDL, the upgrade from layout 1 and the rollback,
  the claim/publish/invalidate transactions, the SQL lookup paths with their
  query plans, the selector and coverage contracts, and the editor flow.
- **Measurements** in `spikes.md`, taken on one Linux host:
    - Storing declarations fits the 2 GB cache target: an estimated 1,632 MB
      with declarations only, and 1,924 MB with links included.
    - A stored suggestion read takes 6.6 ms, with no source reads.
    - Useful first-use names appear after 484 ms.
    - A full link rebuild takes about 230 s, far over the 30 s bar. For that
      reason **no relationship kind is stored**: `depends_on` and
      `dependants` are resolved on demand.
- **A five-stage delivery order** in `implementation-log.md`, with the
  production checks each stage owes.
- **27 continuously compiled L1 tests** in
  `tree-hugger/lib/tests/l1/symbol_index_design.rs`. They run the topic's SQL
  fences word for word against the bundled SQLite.

**Packages changed:** `tree-hugger` only. The changes are in its `docs/`
tree and one L1 test module. The disposable trial harness was added to
`tree-hugger/lib` and then removed, leaving no net change to the library.
Its uncommitted Phase 4 cells are kept as `trial/phase4-harness.patch`.

> **Not yet committed:** the review repairs. That covers the changes to the
> topic, `symbol_index_design.rs`, the `main.rs` registration, the
> implementation-log corrections, and the three review files.

## Departures from the spec

1. **The author did not decide the disposition of the related specs.** The
   spec said the author would decide which planned work from
   `2026-12-06-cache-eviction`, `2026-12-06-blast-radius-search-loops` and
   `2026-12-04-runnable-test-dependents` is still needed. During Phase 5 the
   implementer found that the search-loops and runnable-test work had
   already landed. It recorded both as contracts later stages must keep,
   with no work left to schedule, and left only cache-eviction in stage 1.
   This is recorded in the log's `decisions-for-review` and its Phase 5
   table. Review 1 accepted it.
2. **A malformed `Cargo.toml` refuses capture instead of producing a
   coverage limit.** The spec says to report a coverage limit when an input
   cannot support proof. Today's package discovery in `tree-hugger` rejects
   invalid TOML with a located error, so nothing is captured. Only a manifest
   that parses but cannot be resolved becomes a typed `resolver_config`
   limit. This is recorded in the log's Phase 4 findings and in
   `decisions-for-review`.

Other implementer choices fill in points the spec leaves open; none
contradicts it. Each one is in the log's `decisions-for-review`, and
review 1 accepted all of them. Examples:

- the glob `*` crosses `::`
- `public: false` is refused
- `kinds` takes only an array
- the dormant link tables are kept in layout 2
- stored facts have no secondary indexes

## The review/fix cycle

| Review | Reviewer | Findings | What the repair did |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | **3 high, 1 medium.** (high) An area or checkout publication ignored input changes recorded after its claim. (high) A change to an input stored by absolute path, such as a global ignore file, never invalidated anything. (high) The stored record lookups dropped the declaration's simple name and end byte. (medium) An empty area or checkout was always marked partial, so it could never be a verified empty answer. | All four were fixed in the topic's SQL in about 10 minutes. The repair also created `symbol_index_design.rs` with 17 tests, each confirmed to fail against the pre-repair SQL. Separately, it corrected a log claim about retired captures. |
| 2 | codex/gpt-6.1-sol | **3 high**, one of them a partial repair. (high, recurring) Change routing still missed an area or checkout that reads a member snapshot a newer package refresh had since retired. (high) Withdrawing a completion marker, for example after eviction, stopped one level short of the checkout, so a stale checkout answer stayed "complete". (high) The *first* publication of an area or checkout could adopt a member that changed after the claim. | All three were fixed in about 9 minutes, and the fix found a fourth problem: aggregate publication never retired the previous head. 10 tests were added, giving 27, and each was proven to fail before the repair. The repair also corrected the log's claim that no test exercised the SQL. |
| 3 | codex/gpt-6.1-sol | None. | Not needed. The reviewer reran the 27 tests independently and ran a separate SQLite check of all seven marker families. |

It took **three reviews** to reach production ready (for this design
deliverable). The author ruled on nothing during the cycle. The only ruling,
the December 13 decision on layout 2, came before implementation and stood
unchanged.

## Lessons learned

1. **The package → area → checkout hierarchy was never modeled as one
   dependency graph.** This was the most expensive lesson: it caused 6 of
   the 7 findings across both rounds. Each SQL statement handled its own
   step on its own terms:
    - publication checked its own claim but not the members it adopted;
    - routing started from `published` captures only and followed one edge;
    - marker withdrawal stopped after one witness edge, because
      `recursive_triggers` is off.

   Each repair fixed the shape the reviewer reported, and the next review
   found a sibling: the retired member state, the second level of the
   hierarchy, and the first publication before any witness existed. **What
   worked** was treating it as a closure. The repair defined who reads whom
   (published *and* retained retired captures, through every level), had
   routing and withdrawal walk that whole closure, and tested every
   combination of input kind × anchor × aggregate shape × capture state.
   **Prevention:** a design that adds layered snapshots should include a
   *dependency matrix*: rows for each capture state and hierarchy depth,
   columns for each consumer (routing, withdrawal, publication guard,
   freshness). Each cell needs a test.
    - **Where it belongs:** the way plans are written, in the
      design-deliverable plan template under `prompts/`.
    - **Repair prompt:** the shared repair prompt under `prompts/` should
      require a finding's sweep to vary hierarchy depth and lifecycle state,
      not just the reported shape.

2. **The design's SQL lost its executable tests when the trial was
   removed.** The plan's last task deleted the harness, and the Phase 4
   layout-2 cells had never been committed. Until review 1, nothing in the
   tree ran the topic's SQL. All four review 1 defects passed through
   Phase 4's own checks because those checks ran trial code, not the
   topic's fences. **What worked** was `symbol_index_design.rs`: it extracts
   the topic's `sql` fences and runs them exactly as written, and each test
   is proven load-bearing against the pre-repair text.
   **Prevention:** a plan whose deliverable includes executable SQL or DDL
   should keep a continuously compiled test of the *published* text. A
   disposable harness should never be the only proof.
    - **Where it belongs:** the plan-writing prompt under `prompts/`, plus a
      note in the `rust-testing` skill about testing documented code fences.

3. **Verification checked identities instead of whole results.** This
   caused two of review 1's findings:
    - The parity checks compared declaration IDs and paths, so they missed
      lookups that never returned the name or end byte.
    - The coverage tests had no empty-scope control, so "complete with zero
      members" was never distinguished from "missing evidence".

   **What worked** was comparing every record field against an
   independently stated expected record, and using a coverage matrix that
   includes the empty and missing cases. **Prevention:**
    - A verification step should compare the complete output contract
      against stated expectations.
    - It should always pair a verified-empty case with a missing-evidence
      case.
    - **Where it belongs:** the `rust-testing` skill, and the plan's
      verification wording.

4. **The plan carried facts as of the day it was written.** This cost
   little, but it repeated across phases: schema and extractor versions,
   and which related specs had landed, had moved by Phase 1 and again by
   Phase 5. **Prevention:** the plan should state such facts as checks to
   rerun at the start of each phase ("verify `EXTRACTOR_REVISION`; confirm
   whether X has landed"), not as settled values.
    - **Where it belongs:** the plan-writing prompt under `prompts/`.

## Follow-up work

1. **Stages 1–5 of the delivery order**, each as its own spec when its turn
   comes:
    1. Cache eviction on layout 1, plus the per-language Cargo feature tiers
       in `tree-hugger`. Darkmatter must not link Tree Hugger before these
       tiers exist.
    2. The layout-2 upgrade, checkout inventory, refresh, eviction
       accounting, and name parity. This stage must also prove native path
       keys and their ordering on all four operating systems.
    3. `hug index query`/`refresh`, Rust public routes, the Darkmatter
       functions `get_symbols`, `find_symbol` and `get_public_symbols` with
       their `expression/symbol-index/*` events, and the DMLS suggestion
       worker. This stage owes the three CLI wiring tests (a valid query, an
       invalid glob, and conflicting scopes). Claudine's
       `try(get_public_symbols(), [])` schema is wired afterward.
    4. The remaining predicates and `depends_on`/`dependants`, resolved on
       demand.
    5. Proven Rust cross-package routes in blast-radius.
2. **Decisions to settle before the selector ships (stage 2/3):**
    - **Unknown-member order.** The topic promises unknown selector members
      are reported in written order. That needs `serde_json`'s
      `preserve_order` workspace feature or a custom map visitor; the
      alternative is to change the topic to say "key order".
    - **Glob wildcard.** Decide whether the glob `*` should stop at `::`
      boundaries.
3. **Syntax-tree body guard (stage 4).** It replaces the trial's textual
   `!`/`#` check, which also wrongly refuses `!=` and negation.
4. **`extends` file-only equivalence is unproven.** `darkmatter/lib` had no
   `extends` site, so retained `extends` answers are discarded on any edit in
   their package. Proving it needs a sample that has such sites.
5. **Unfollowed Rust public-route forms** remain typed limits:
    - glob, `cfg`-gated, `pub(crate)`/`pub(in …)` and block-scoped
      re-exports (258 of them in `claudine/lib`);
    - `#[path]` modules.

   Following these raises suggestion recall.
6. **Degraded capture for a malformed `Cargo.toml`** (optional). Today the
   whole capture is refused. A capture with declarations only and a
   `resolver_config` limit would change discovery in `tree-hugger`'s
   `package/scope` and needs its own spec.
7. **Slow tests on Windows and WSL2.** About 22 `resolution_*`, `symbols_*`
   tests are pre-existing and unrelated (5–12 s, listed in review 3). They
   were reported but not repaired.
