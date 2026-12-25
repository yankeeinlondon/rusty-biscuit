---
spec: "2026-12-06-one-state-passing-rule/spec.md"
created: "2026-12-09T06:03:41-08:00"
written-by: "claude/opus"
---

# Summary: One state passing rule

## What was built

Every way a Claudine document reaches a local child now hands state down by one rule:
sequence tasks, root and nested sequence references, inline containers, and lifecycle `proxy`
and `prep`. Darkmatter's `::file` transclusion already used this rule. A child starts with its own
frontmatter. From highest to lowest, the inputs are invocation setters (`key=value`, `--set`,
and the provider and model flags), the call's `with:`, the child's own values, the parent's live
state, and then fallbacks. Only the sender's `isolated` schema markers keep a key back. Inherited
file values resolve beside the file that supplied them, even when each leaf of a mapping comes
from a different document. Inherited `$( … )` text stays literal. The spec's two-file router now
runs on Codex with `gpt-6.2-sol` and reads `Review auth.`. An inline list and the same list moved
to its own file run the same way.

Two behavior changes are deliberate. A called document's authored value now beats its caller's
live value. An invocation model setter now beats a task's `with.model`, including
`with: {model: null}`. Both are documented in
`claudine/docs/topics/flow-control/flow-control-reference.md#what-a-called-document-receives`
and `claudine/docs/topics/composition.md`.

All child inputs now come from one library entry point, `build_child_inputs` in Claudine's
`composition/child_inputs.rs`. It layers inherited state beneath the child with Darkmatter's
shared `inherit_beneath` merge.

**Packages changed:** `darkmatter` (library), `claudine` (library), and `claudine-cli`. Docs,
the `claudine` and `darkmatter` repo skills, the `use-claudine` caller skill, `prompts/_prompt.md`,
and `prompts/_pr/dirty.md` were updated too.

## Departures from the spec

Each item below is recorded in the implementation log's `decisions-for-review`, and review 1
accepted it.

1. **Darkmatter: a value the parent wrote itself resolves beside the included child.** Say a
   parent authors a relative path as a plain string and includes a child with `::file`. If that
   child is the first to declare the property as a file, the path still resolves beside the
   child. The spec says it should resolve beside its supplier. The old behavior was kept for
   Darkmatter compatibility, which the spec also asks for. Values the parent had itself inherited
   now keep their supplier.
2. **A document's own runtime `set` beats an invocation setter for that document's own reads.**
   Documents it calls still get the setter. The reason given: the spec covers what passes from
   parent to child, not behavior inside one document.
3. **An inline list with no frontmatter reads the enclosing document's resolved value for a
   setter key, not the raw setter text.** This keeps shell approval and execution in agreement.
4. **Planning a root that references a whole sequence file.** If the referenced file's row
   template reads no values, the planner uses the root's frontmatter as written. As a result, a
   `{{ … }}` root value reaches a `$state` default as plain text on that path. The trade-off was
   better-located errors. Rows, commands, and prompts are unaffected.
5. **A passive `--dry-run` of a routing document shows the router's provider and model, even
   when the target authors its own.** The cause is that a passive dry run never follows a handoff.
   This is documented as current behavior in `flow-control-reference.md`.
6. **Root-selected rows resolve paths beside their data file.** This covers
   `sequence: ./data.yaml -> items`. It also moves implicit write targets and check-finding
   locations there. The work read ruling 5 as overriding the spec's "selected rows keep their
   existing interpretation".
7. **Docs convention:** `composition.md` keeps a one-line migration note ("an invocation model
   used to yield to a task's `with.model`"). Normally `docs/` describes only current behavior.

Plan departures that do not change behavior are also in the log. Invocation setters are recovered
from labeled layers instead of being threaded as one captured object. `prep` passes its inputs to
a sequence through `SharedComposeArgs::handed`. The lifecycle sender snapshot stays `Option`.

## The review/fix cycle

All four reviews were by `codex/gpt-6.1-sol`. Claude/Opus did the repairs.

| Review | Findings by priority | What the repair did |
| --- | --- | --- |
| 1 | **6 found (4 high, 2 medium).** High: a parent's runtime write on a root sequence reference beat the referenced document's own value. File origins were rebuilt by comparing values for equality, so mapping leaves and equal scalars got the wrong supplier. Provider selection read raw enclosing `agent`/`model` and brought back cleared or isolated values. Null invocation setters were dropped. Medium: an empty child `model: ''` used the parent's model at launch. Prompt `default-values: null` or reserved names were silently accepted. | Fixed all 6 over 136 ledger rows (78 fixed, 58 clean) in 4 h 49 min. Removed `enclosing_target` and the empty-model retry. `of_state` now uses authored structure and recorded sources. Prompt declarations go through the shared validator. Full Claudine and Darkmatter suites ran on Linux, plus a cross-OS run. |
| 2 | **3 found (2 high, 1 low).** High: null setters were still lost on nested sequence/group `prep`, carried over from review 1. The repair had marked that context "clean". Also new: `prep` snapshots at document-loop gates and nested containers lost supplier, fallback, and isolation data. One case came from `CallSender::holding`, which the review 1 repair had introduced. Low: docs promised one error code for a malformed `default-values`, but a schema-first `parameters/invalid-type` can appear first. | Fixed all 3 in about 40 min. Removed `CallSender::holding`. Nested container events and gates got the owning scope's real sender. The error-code docs and the caller skill were corrected and republished. |
| 3 | **1 found (high).** Nested container `proxy` built the child's inputs from a cloned task, so it used the outer document's authored map. This picked the wrong file and demoted authored values to fallback rank. It also resolved `with:` paths beside the target instead of beside the call. The bug also hit groups extracted to group or catalog files and task files. | Fixed in about 28 min: 29 rows (12 fixed, 17 clean). Both proxy arms now pass the container's captured sender. `TaskExecution::handoff` and `Sender::handoff` were removed. Added a 51-test `container_proxy_state` suite. |
| 4 | **None.** All 29 review 3 instances and the earlier findings were verified, with 364 fresh tests and 4 CLI probes. | Production ready. |

It took **four reviews** to reach production ready. **The author was not asked to rule on
anything**: no finding was blocked, and every repair fit inside the spec. Reviews 2 and 3 were
flagged as recurrences.

**The review repairs are not committed yet.** The last fix commit, `ca9fadab0`, came before
review 1. Reviews 1 to 3 changed about 80 files that are still uncommitted in the worktree.

## Lessons learned

### 1. Known spec conflicts were logged as "decisions" instead of being fixed (most expensive)

**What happened.** Five of review 1's six findings were already in the implementation log's
`decisions-for-review`. Each one admitted that it contradicted a spec rule or acceptance
criterion: dropping null setters, the empty-model exception, the raw enclosing-provider lookup,
rebuilding origins from equal values, and an exception for root `initialize` writes. The sixth,
accepting a malformed prompt `default-values`, was also logged. The spec had no open rulings, so
none of these was really a choice. Review 1 rejected all of them, and fixing them was the most
expensive repair of the cycle (136 rows, almost 5 hours).

**What worked.** The reviewer tested each logged "decision" against the spec's text and turned
the unauthorized ones into findings.

**Prevention.** Add a rule to `prompts/_implement/implement-plan.md`. If the implementer finds
that it is breaking a spec rule or acceptance criterion, it is a defect to fix in that phase,
not a decision for review. It can also stop the work for a ruling when the spec truly cannot be
met. `decisions-for-review` is only for choices the spec leaves open. Have
`prompts/_reviews/feature-review.md` check that section first, because it is a list of known
departures.

### 2. Each repair fixed the route it was shown, and missed sibling routes (three reviews in a row)

**What happened.** Reviews 1, 2, and 3 found the same kind of bug: a child's sender was rebuilt
from local data instead of carrying its recorded sources. The data came from equal values in
review 1, `CallSender::holding` in review 2, and cloned task metadata in review 3. Each fix
covered the producers that the review had listed. Repair 1 created a new copy of the bug
(`holding`), and its ledger marked the context behind nested `prep` "clean" without tracing
where that context gets copied. That is why the null-setter finding came back. Exit-status checks
hid all of this: every broken command still exited 0.

**What finally worked.** Two things. First, removing every other way to build a sender
(`CallSender::holding`, `TaskExecution::handoff`, `Sender::handoff`), so the only thing that can
be passed is a real captured `CallSender`. Second, a test matrix that covers every producer:
event kinds × container kinds (nested, inline group, group file, catalog, task file) × target
type × input shape. The fixtures put different text in `spec.md` and `sub/spec.md`, so the
wrong supplier can never quietly read a file that exists.

**Prevention.**
- **How plans are written** (`prompts/plan.md`): when a spec changes data that flows across
  calls, the plan lists every producer of that call as a matrix up front, with one test per
  cell. Include extracted declaration locations and every lifecycle event.
- **Type design, in Claudine's repo skill** (`.claude/skills/claudine/`): record that
  `CallSender` has exactly one constructor and that lifecycle contexts must not rebuild a sender
  from values. A second constructor is a review red flag.
- **Repair prompt** (`prompts/_fix/handler.md`): to mark a context "clean", the ledger has to
  follow every place that clones or copies it into a descendant. A new fallback constructor
  added during a repair needs a sweep of its own.
- **Tests:** keep the distinct-content supplier fixture as the standard pattern for file-origin
  tests, in the `rust-testing` skill. Assertions must check prompt content, not only exit status.

### 3. Docs described the intended error behavior, not the tested behavior (cheap, but recurring)

**What happened.** The new frontmatter docs and the caller skill promised that a malformed
`default-values` always fails with `sequence/invalid-type`. An existing test asserts that schema
validation reports `parameters/invalid-type` first.

**Prevention.** In `prompts/_docs.md`: every error code that a doc names must match a test that
asserts that code. Look up the test before writing the sentence.

## Follow-up work

1. **Preview through a handoff.** A passive `--dry-run` of a routing document reports the
   router's provider and model, not the target's own (departure 5). Following a handoff in a
   passive preview is new behavior, and the docs currently call it a non-goal. If wanted, write a
   feature spec in Claudine's preview path (`commands/document_check/`) that predicts a static
   `proxy`/`prep` target's selection without firing any events.
2. **Error timing for a malformed declaration in a called prompt.** A sequence run refuses a task
   prompt's malformed `default-values` only when that task's turn comes, after earlier tasks have
   already launched. Also, a document that proxies away in `initialize` never has its own
   declaration checked. Both behaviors are unchanged from `main`. Possible fix: check called
   prompt declarations in sequence preflight.
3. **Shared recipe quoting.** `just test-l2` and `just cross-check` put their arguments into bash
   without quoting, so a nextest filterset with parentheses (`-E 'test(/…/)'`) fails. This lives
   in the shared `just/` recipes.
4. **Windows/WSL2 `claudine-cli` slow tests.** On Windows, 5 tests in `dry_run_body_mode`,
   `dry_run_body_sections`, `authored_site_context`, and `doctor` take 5.2–6.2 s even on an idle
   rig. The cost is about 1.7 s per `claudine` spawn on Windows. On WSL2, 85 tests are slow
   only when run alongside other tests. These tests predate this fix. Reducing the cost needs a
   Darkmatter kind-index API, so the passive advisory pass does not have to prepare every YAML
   kind from text.
5. **Drift in the opt-in prompt tests.** `pr_flow_rehearsal::` (11 of 13 fail),
   `shipped_prompt_contract::` (3), `shipped_prompt_route_drift::` (3), older `shipped_prompts::`
   (6), and `shipped_implement_router::` (1) fail in the opt-in prompts binary even with this
   fix's prompt edits reverted. `complete.yaml` also still has legacy missing references.
6. **Departures to confirm or reverse** (1–4 and 6 above). Each log entry names the exact code
   and tests to change if the author rejects it.
