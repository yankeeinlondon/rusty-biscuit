---
kind: fix
created: 2026-12-06
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
- claudine
- claudine-cli
needs-rulings: false
reviewed: false
review-iterations: 0
implemented: false
$schema:
  status: |-
    enum(
        draft-spec,
        finalized-spec,
        planned,
        implemented,
        review-findings,
        human-in-the-loop,
        completed,
        on-hold,
        abandoned
    ) -> an indicator of progress for this specification
  reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
  reviewed-by: string -> the agent and model used in the spec review
  reviewed-on: date -> the date the spec was reviewed
  review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented-by: string -> the agent who implemented the plan
open-rulings: []
---

# One rule for the state a parent passes to a child

## The defect

Claudine and Darkmatter reach a child document in three ways, and each
passes state differently:

| Edge | Does the parent's state pass? | Parent and child both hold a key | Who can isolate a key |
| --- | --- | --- | --- |
| Transclusion (`::file`, `prologue`, …) | yes | the child's value wins | the parent |
| Sequence task | yes | the parent's value wins | the parent and the child |
| `proxy` and `prep` | **no**, only `with:` | not applicable | not applicable |

The repository's design principle "One rule for passing state from parent
to child" requires one rule at all three. This fix makes the transclusion
row the rule everywhere, as the author ruled on 2026-12-06.

### Reproduction

```markdown
<!-- router.md -->
---
agent: codex
model: gpt-6.2-sol
topic: auth
initialize:
    - proxy: "./target.md"
---
```

```markdown
<!-- target.md -->
Review {{ topic }}.
```

```sh
claudine compose ./router.md
```

Today `target.md` has no `agent`, no `model`, and no `topic`. On a
terminal the caller is asked to choose an agent; a headless run fails
with a missing agent. No shipped schema isolates `agent` or `model`.
After the fix the run starts on Codex with `gpt-6.2-sol` and the prompt
reads `Review auth.` Replacing `proxy` with `prep` shows the same loss
today and the same result after.

The original report was `prompts/review.md`, which sets `agent` and
`model` and proxies to `prompts/_reviews/feature-review.md`, which sets
neither. Its `spec` value arrived only because it was a command-line
setter.

## The rule

Every value a document reads comes from one of three levels. From highest
to lowest precedence:

1. **Caller values.** What someone explicitly handed this document:
   command-line `key=value` setters and `--set`, a flow-control
   directive's `with:`, a sequence task's `with:`, and a transclusion
   directive's `set=` and `set.NAME=`.
2. **The document's own frontmatter.**
3. **The parent's state.** The live frontmatter of the document that
   reached this one: what it authored, what it inherited, and its runtime
   `set` writes.

Below these sit the existing fallbacks, in their existing order
(`default-values`, then schema defaults).

```yaml
initialize:
    - prep:
          target: "./get-ready.md"
          with:
              agent: "{{ agent }}"
              model: "{{ model }}"
```

Naming `agent` and `model` in `with:` raises them to caller values, so
they replace whatever `get-ready.md` authors. Without the `with:`, the
parent's `agent` and `model` still pass, at level 3: `get-ready.md` uses
them only for keys it leaves unset.

The rest of the rule:

- **Isolation belongs to the parent.** A parent passes every key except
  those isolated by a schema that governs the parent, plus Darkmatter's
  baseline. The child's schema has no say in what it receives. A child
  that must not take a parent's value authors its own.
- **A caller value reaches an isolated key.** Isolation filters level 3
  only.
- **`null` in the child means "not set".** The parent's value is used. A
  caller-level `null` really sets `null`.
- **Mappings merge key by key** between the child and the parent, by
  these same rules at every depth. Lists and scalars are values and are
  never combined. A caller value replaces the whole value at its key, as
  `with:` does today.
- **A parent that wants to win says so.** There is no other way to
  outrank the child than a caller-level form.

This is the rule Darkmatter already documents for transclusion in
[Frontmatter and Recursion](darkmatter/docs/topics/frontmatter-recursion.md).
Transclusion does not change. The work is in Claudine's calls.

### What changes for `proxy` and `prep`

- The target receives the caller document's live state at level 3, on
  every route.
- `with:` keeps its place above the target's frontmatter and below
  command-line setters.
- The rate-limit failover documented in
  [lifecycle.md](claudine/docs/topics/flow-control/lifecycle.md), where
  an `agent: claude` document proxies to a target that authors
  `agent: codex`, keeps working as written, because the target's value
  outranks the parent's.
- An inherited relative file value resolves from the document that
  authored it, not from the target and not from a document that only
  forwarded it.
- Inherited values last as long as the `with:` overlay does: through the
  target's retries, resumes, and loop iterations. They are never written
  to disk.

A `proxy` is still a clean handoff of execution. The source's attempt
state, retry and resume ceilings, live session, prompt tail, lifecycle
stacks, and loop frame are discarded. A `prep` target's frontmatter, loop
frames, and `set` writes still never merge back into the caller. Target
resolution, the hop limit, cycle detection, and `--dry-run` are
unchanged.

### What changes for sequence tasks

Two behaviors reverse:

1. **A task prompt's authored value now beats the sequence's live
   value.** Today the caller's live state replaces it.

    ```yaml
    # review.yaml
    kind: sequence
    rank: 2
    sequence:
        - name: inspect
          sequence: ./inspect.yaml     # authors rank: 1
    ```

    `inspect.yaml` reads `rank` as `2` today and as `1` after the fix.
    To send `2`, write `with: { rank: 2 }` on the call. The same applies
    to a runtime `set` in an earlier task: it changes what later tasks
    inherit, and no longer replaces a value a later task authors.

2. **A task's schema no longer isolates what the task receives.** Today
   `$schema: { rank: number(isolated) }` in the called file keeps the
   caller's `rank` out. After the fix that marker governs only what the
   called file passes to its own children.

An inline `sequence: [ … ]` and the same list in a referenced file must
still behave identically. An inline list has no frontmatter of its own,
so the file form is the one that moves: check the equivalence tests
against both.

### Chains

A document that reaches another is that document's parent, whatever
reached it first.

```text
a.md  (topic: auth)  --proxy-->  b.md  --proxy-->  c.md
```

`c.md` reads `topic` as `auth` unless `b.md` or `c.md` authors one, or a
schema governing `a.md` or `b.md` isolates it. This reverses the
documented behavior that a second-hop `proxy` without `with:` installs an
empty overlay.

A `with:` value is a caller value for the target it was written for and
no further. In the next hop it is ordinary parent state:

```text
a.md  --proxy with: { agent: codex }-->  b.md  --proxy-->  c.md  (authors agent: claude)
```

`b.md` runs Codex. `b.md` wrote no `with:`, so `c.md` receives `agent:
codex` at parent level and runs Claude. For `c.md` to run Codex, `b.md`
writes `with: { agent: "{{ agent }}" }` on its own `proxy`. The same
holds for a sequence task's `with:` and a `prep`.

Command-line setters stay caller values for every document in the
invocation, as they are today.

### Isolated run controls

The shipped `shared.yaml` schema isolates `yolo`, `timeout`, `mode`,
`verbosity`, the lifecycle events, and the other run controls listed in
[Keys a child never inherits](claudine/docs/topics/schemas.md#keys-a-child-never-inherits-isolated).
They stay with the parent. A router that wants its target to run with
`yolo: true` names it in `with:` or the target authors it.
`prompts/review.md` sets `yolo: true` and is in that position.

## The `default-values` redirect

A provider or model flag (`--codex`, `-m`) given to a YAML or data
sequence is written to `default-values.agent` and `default-values.model`
instead of becoming a caller value for every task. This is the one place
that is functionally close to an exception, and it stays:

- the `default-values` declaration is isolated, so the mapping itself
  never passes to a child;
- its entries travel on the fallback channel, below all three levels,
  filtered by the same parent-side isolation.

So the flag supplies an agent to tasks that have none and never replaces
one a task authors. Without the redirect the flag would be a caller value
and would override every task's own `agent`.

This fix adds no key-specific handling for `agent` or `model` anywhere.
The check in
[`prep_target.rs`](claudine/cli/src/commands/prep_target.rs) that clears
the inherited provider and model flags when the overlay names `agent` or
`model` is replaced by the shared layering.

The fallback channel reaches a `proxy` or `prep` target on every route.
Today only the sequence routes carry it, through
[`handoff_data_defaults`](claudine/lib/src/composition/sequence/document.rs).

## One implementation

There is one place that answers "what does this child receive from this
parent, and at what level", and every edge in Claudine calls it.

Where the edges build a child's inputs today:

| Edge | Site |
| --- | --- |
| Sequence task | [`called_layers`](claudine/lib/src/composition/sequence/caller_values.rs), with `isolated_keys` beside it |
| `proxy` in a provider run | `ActiveDocumentCoordinator::repoint_prompt_state` in [`coordinator.rs`](claudine/cli/src/commands/wrap/harness_orch/loop_control/coordinator.rs) |
| `proxy` from `claudine compose` setup and its loop | the handoff loop in [`prep.rs`](claudine/cli/src/commands/compose/prep.rs) |
| `proxy` from a sequence root or task | [`container.rs`](claudine/cli/src/commands/wrap/sequence/container.rs) and [`iterate.rs`](claudine/cli/src/commands/wrap/sequence/iterate.rs) |
| `prep` | `CliPrepRunner::run` in [`prep_target.rs`](claudine/cli/src/commands/prep_target.rs) |

Requirements:

1. The layering moves out of the sequence module into one entry point
   that is not sequence-specific. Its inputs are the parent's live state
   and input layers, the explicit caller values, and the resolved child.
   Its output is the child's input layers with each value's level and
   file-resolution origin.
2. The parent-under-child merge is Darkmatter's, not a second
   implementation of it. Darkmatter already merges a parent's or a
   host's state beneath a document's own values, mapping by mapping,
   with `null` as "not set" (see "External State" in
   [Frontmatter and Recursion](darkmatter/docs/topics/frontmatter-recursion.md)).
   If Claudine cannot reach that merge through Darkmatter's public API
   as it stands, the API is widened; the merge is not copied.
3. The isolated set is the parent's alone:
   [`document_isolated_keys`](claudine/lib/src/composition/schema/mod.rs)
   for the parent, which already includes the baseline. The callee half
   of `isolated_keys` is removed, here and in sequence preflight.
4. A proxy request carries the parent's live state and input layers from
   the point the directive fired. `commit_proxy` already runs once per
   hop, after the target resolves, for every producer; the child's layers
   are computed there and `ProxyHandoff` hands them to consumers. No
   consumer calls `merge_frontmatter_overlay` with a bare `with:` map.
5. `PrepCall` carries the same, and `CliPrepRunner::run` installs what
   the entry point returns.
6. No site lists keys to exclude. The names sequences reserve (`seq`,
   `group`, `loop`, generated fields, sequence declarations) are not
   document state and are excluded in the entry point, once.
7. Inherited values are redacted in `Debug` output as `with:` values are
   today.
8. Code comments and type documentation that state "forwarding is
   explicit", or that a sequence caller's value replaces the callee's,
   are corrected in the same change.

## Documentation

- `CLAUDE.md`, "One rule for passing state from parent to child": add
  the three levels and parent-side isolation, in a few lines.
- [flow-control-reference.md](claudine/docs/topics/flow-control/flow-control-reference.md):
  the `proxy` precedence list, "Forwarding a value down a chain must be
  explicit" and its example, the `with:` comparison table, and the
  statement that `with:` is a `prep` target's only caller values.
- [flow-control.md](claudine/docs/topics/flow-control/flow-control.md):
  the `proxy` and `prep` sections, each with one value that passes, one
  the target overrides, and one `with:` forces.
- [sequences.md](claudine/docs/topics/flow-control/sequences.md) and
  [sequence.md](claudine/docs/cli/sequence.md): the precedence and
  isolation bullets under task inputs, the `rank` example, the precedence
  diagram, and the provider-selection text that says an inherited live
  `agent` beats a prompt's authored one.
- [schemas.md](claudine/docs/topics/schemas.md) and
  [frontmatter-properties.md](claudine/docs/topics/frontmatter-properties.md):
  isolation is the parent's at every edge.
- [frontmatter-recursion.md](darkmatter/docs/topics/frontmatter-recursion.md):
  no behavior change; state that the rule is the one Claudine's calls
  follow, if the page gains a reader from that direction.
- The caller skills under `claudine/docs/use-skills/use-claudine/`
  (`lifecycle.md`, `composition.md`, `sequences.md`), republished with
  `just publish-skills`, and the repo skill `.claude/skills/claudine/`.

One diagram of the levels, lowest to highest, appears on the
flow-control reference page and is linked from the sequence pages rather
than repeated.

## Acceptance criteria

1. `router.md` above runs `target.md` on the router's `agent` and
   `model`, and `target.md` reads `topic`, with no `with:` written.
2. The same holds on each route: a `proxy` from `initialize`, from a
   terminal event (`success`, `failure`, `finalize`), from a document
   loop, from a sequence root, and from a sequence task.
3. A `prep` target reads its caller's non-isolated values with no
   `with:`, and nothing the target sets returns to the caller.
4. At every edge (sequence task, `proxy`, `prep`), a key the child
   authors keeps the child's value when the parent holds it too; a child
   `null` takes the parent's value; a mapping on both sides merges key by
   key.
5. At every edge, `with:` replaces the child's authored value, and a
   command-line setter replaces the `with:` value.
6. At every edge, a key isolated by the parent's schema or the baseline
   does not pass, and `with:` still supplies it. A key isolated only by
   the child's schema does pass.
7. In a three-document chain the last target reads a non-isolated value
   authored by the first with no `with:` on either hop, and does not read
   one the first or the middle document's schema isolates.
    A first-hop `with:` value does not replace a value the last target
    authors unless the middle document forwards it in its own `with:`.
8. A runtime `set` in the parent before the directive fires is the value
   an unset child key takes.
9. An inherited relative `file` value resolves from the document that
   authored it, through one hop and through two.
10. Inherited values survive the target's `retry`, `resume`, and loop
    iterations, and neither document's bytes change.
11. A `default-values` entry in the parent reaches a `proxy` or `prep`
    target as a fallback on every route, below the parent's live value;
    the `default-values` mapping itself does not pass.
12. A provider flag on a YAML sequence still lands in
    `default-values.agent`, and a task prompt that authors `agent` keeps
    it.
13. An inline `sequence: [ … ]` and the same list moved to a file with
    no other frontmatter run identically.
14. One function decides a child's inputs. No sequence, `proxy`, or
    `prep` site merges values into a child on its own, lists keys to
    exclude, or reads the child's schema for isolation.
15. Transclusion output is unchanged: Darkmatter's existing recursion
    tests pass unmodified.
16. Tests that assert the old behavior are rewritten to assert the new
    one, not deleted: the overlay-layering tests for an omitted `with:`,
    the L2 lifecycle-control test for a downstream proxy, and the
    sequence tests for caller-over-callee precedence and callee
    isolation.
17. Shipped prompts and sequences under `prompts/` that relied on a
    sequence's live value overriding a task's authored one, or on a
    task-side `isolated`, are found and rewritten with `with:`.
18. The documentation above matches the behavior.

## Rulings

Ruled by the author on 2026-12-06:

1. Caller values are always highest. A child's own values outrank its
   parent's, in every merge: flow control, sequence calls, and
   transclusion. A flow-control `with:` is a caller value.
2. The parent alone decides whether a key is isolated, in every
   operation. A parent that wants its value to outrank the child's must
   pass it explicitly, at caller level.
3. The redirect of a provider or model flag to `default-values` on a
   YAML sequence stays, and is not an exception to the rule.
4. A value has caller level only where a parent explicitly passes it. A
   `with:` raises its values for the target it names; when that target
   reaches a further document without its own `with:`, they pass at
   parent level.
