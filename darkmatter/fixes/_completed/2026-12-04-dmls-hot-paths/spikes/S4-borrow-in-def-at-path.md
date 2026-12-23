---
spike: S4
spec: 2026-12-04-dmls-hot-paths
question: Does walking the schema by reference in `def_at_path` remove the per-entry clone cost?
answer: yes, and it was nearly the whole overlay build. The server's own overlay-build stage for the lifecycle document goes from 12–26 ms to 1–2 ms per request; completion goes from 27 ms to 3.3 ms and semantic tokens from 14 ms to 2.4 ms
confidence: high
date: 2026-12-04
---

## Answer

`frontmatter_authoring` (`darkmatter/dmls/src/overlay/schema.rs`) looks up the
schema definition of every frontmatter entry. Each lookup began by copying the
whole root schema shape, and copied again at each ancestor to merge that
ancestor's inline-object alternatives.

The prototype reads the definition in place:

- the root is borrowed;
- an ancestor with **one** inline-object alternative is borrowed;
- only an ancestor with **several** is merged into a new shape, as today;
- the caller receives a reference inside a closure, so the leaf definition is
  not copied either.

The result is the same by construction: a "merge" of one shape copies its
properties and nothing else, and only the properties are read.

## Measurements

Lifecycle document, release build, medians. "Overlay build" is the server's own
`overlay_build_ms` from its request log.

| Request | Today | Borrowing | Overlay build today | Borrowing |
| --- | --- | --- | --- | --- |
| Completion | 27 ms | 3.3 ms | 26 ms | 2 ms |
| Semantic tokens (full) | 14 ms | 2.4 ms | 12 ms | 1 ms |
| Hover | 34 ms | 11 ms | 25 ms | 2 ms |
| Code action | 21 ms | 9.5 ms | 12 ms | 1 ms |
| Keystroke | 44–47 ms | 34–35 ms | | |
| 20 queued changes | 887 ms | 664–696 ms | | |

The review expected the overlay build to "roughly halve". It fell by more than
ten times, so the review's finding that the overlay is rebuilt for every
request (its R6) matters much less than it did: a rebuild now costs 1–2 ms.

The tiny document, which has no schema of its own, also improved (hover 3.0 to
1.3 ms, completion 2.9 to 1.1 ms): the copied root there is the built-in
baseline shape.

What is left in hover and code action is their provider stage (7–8 ms), which
recomputes the document's diagnostics.

## Not measured

The review's target of "`frontmatter_authoring` under 2% of dispatch-thread
CPU" was not checked. The stack sampler hung the session under the driver
twice and gave 86 usable samples. The stage times above answer the same
question.

## Two lookups, two rules

`darkmatter/dmls/src/providers/frontmatter.rs` has a second `def_at_path` that
already borrows. It descends the **first** inline-object alternative of each
ancestor; the overlay's merges **all** of them. They are not interchangeable,
and the spike did not try to unify them.
