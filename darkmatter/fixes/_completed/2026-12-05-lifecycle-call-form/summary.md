---
spec: "2026-12-05-lifecycle-call-form/spec.md"
created: "2026-12-13T12:30:14-08:00"
written-by: "claude/opus"
---

# Lifecycle call form: summary

## What was built

Authors can now write a lifecycle action as a call, for example
`set_frontmatter(spec, 'open-rulings', [])`. This is the notation that
`claudine context --side-effects` already displayed. A call is accepted as a
list item and as the whole value of a stack root (every event, a `loop:` gate,
and sequence and group stacks). It is not accepted as the whole value of
`then:`/`else:`. The call's operands are ordinary expressions that are
evaluated once to typed values, so `[]` is written as an array, not as the text
`"[]"`. They are bound positionally against the same signatures as the mapping
form. Each call goes through the same dispatch, state-write, file-resolution,
child-state, and host-policy paths as its mapping. `set('key', v)` requires a
literal destination. `shell(…)` runs the exact bytes approved at preflight and
refuses a command whose value is only available later, such as `seq.index`,
pointing the author to the mapping form. Errors use registered codes, including
three new ones: `lifecycle/invalid-value/call-shape`,
`lifecycle/invalid-value/set-destination`, and
`lifecycle/not-allowed/shell-call`. Their typed facts and source carets are the
same in `md`, Claudine, and DMLS. DMLS completes outer verbs and the
expressions inside the arguments. Every row of the Claudine capability report
now shows a runnable call example.

**Packages changed:** `darkmatter` (parser, signatures, executor, preflight,
schemas, user-event catalog), `darkmatter-cli` (`md compose`,
`md schema validate`), `darkmatter-lsp` (DMLS), `claudine`, and `claudine-cli`.
The shared `simplified-schema` expression parser was reused without change.

## Departures from the spec

None of these changes a ruling the author made. All are recorded in the
implementation log under `decisions-for-review` or "Departures and limits for
review", and review 1 accepted each one as reasonable.

- **Claudine can give a call and its mapping different codes.** A refused call
  reports the lifecycle code. A bare unknown verb (`- bogus`) or a mapping
  keeps the schema's `parameters/*` code, so the same mistake can be
  classified differently depending on how it is written. Extending the
  lifecycle code to mappings was rejected because it would change codes that
  existing tests and handlers depend on. Recorded in the log's last
  `decisions-for-review` item.
- **`md schema validate` classifies only the first parse or count refusal in
  each event.** Later invalid calls in the same event keep their located
  `parameters/*` problem, and the document is still refused. Making the
  parser recover after an error was judged too large for this fix. Recorded in
  review 1's repair (the multiple-refusals row) and in
  `darkmatter/docs/cli/schema.md#refused-lifecycle-calls`.
- **The DMLS editor is less precise than the hosts in two places.**
    - It places a caret inside a call only for single-line plain or quoted
      values. Block, folded, tagged, and alias values are highlighted as a
      whole.
    - It does not flag late shell reads that only a host knows about
      (`seq.index`) or reads that a guard proves present. The host's
      preflight still refuses both.
- **Parser-owned literal types use the expression code.** `break(5)` reports
  `expression/arguments/invalid-type`, while the mapping `break: 5` keeps
  `expression/arguments/invalid-value`.
- **Some errors cannot reach the document's own handler.** `call-shape` and
  `set-destination` refusals happen during preparation, so the guides show
  their `err.code` examples in a `prep` caller's `failure` handler.
  Phase 5 tests confirmed that route.
- **Not covered by an end-to-end test:** `expression/arguments/ambiguous` at
  the outer verb. With the shipped catalogs it cannot occur, because every
  overload pair has a different number of arguments.
- **Plan-level departures (the spec is unaffected):**
    - `mapping_options` for `resume` also lists `delay` and `backoff`. They
      are derived from the long-form keys rather than from the plan's
      hand-written list.
    - Shell-call stamps for prompt documents are matched by reference
      path/position and then by approval-time `with:` values, not by a
      retained reference index.
    - Loop documents re-resolve and re-approve shell calls in each iteration
      instead of carrying a stamp across iterations.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 2 high, 0 medium, 0 low. **(a)** Claudine's direct, inline, and referenced-prompt preparation reported a mistyped call operand (`merge_frontmatter('./x.md', 5)`, `warn(keys(true))`) under the generic schema code `parameters/invalid-type` instead of `expression/arguments/invalid-type`. **(b)** Call errors lost or widened proven source positions: a late shell read was marked at the start of its operand instead of at the read, and errors in referenced sequence and group files gave only a file name. | Both fixed in 3 h 21 min across 45 child rows. Review 1 inventoried 40; the repair found 5 more, all in Darkmatter: `md compose` of a transcluded child, `md schema validate` (unclassified, and only the first refusal), and a child's missing or extra operands. Claudine's schema fallback and Darkmatter's composition schema stage now call the shared passive call checker, which added `markdown/schemas/call_refusal.rs` in `darkmatter`. `resolve_shell_call` (`darkmatter`) carries the span of the read. Claudine's recovering sequence walk locates every stored failure before reporting. Full gates passed on Linux, macOS, Windows, and WSL2, apart from three load-sensitive tests that this repair did not touch. |
| 2 | codex/gpt-6.1-sol | None | Verified all 45 rows fixed or clean using 332 focused test runs and independent CLI probes. Corrected the implementation log, which still described the classification loss as current behavior. |

The fix was production ready after **two reviews**. The author had to rule
only before planning, when the four spec rulings (placement, positional-only
operands, literal `set` destinations, and shell byte approval) were closed on
2026-12-06. No review raised a question for the author.

## Lessons learned

### 1. Two layers judged the same scalar, and the earlier one erased the classification

This was the most expensive problem. It caused finding (a), its five
late-found siblings, and two corrections to the implementation log.

**What happened.** The plan let the schema's string arm accept any text so
that the lifecycle parser could diagnose it. In practice, schema validation
runs first in several host paths and reports its own generic problem:

- Claudine's direct, inline, and referenced-prompt preparation
- `md compose` of a transcluded child
- `md schema validate`

Phase 5 found the problem for parser-admission errors and patched
`prefer_removed_grammar` (`claudine`). That patch covered only one layer, so
checker-detected operand types still lost their code. The log then claimed
that all refusals kept their codes, and review 1 had to correct it. The
repair then found the same gap in three further Darkmatter routes.

**What worked.** The repair made one judge authoritative.
`lifecycle::reject_incompatible_calls` (`darkmatter`) now runs wherever schema
validation rejects a lifecycle scalar. The classified record travels as
`MarkdownError::LifecycleCall` (`darkmatter`). Each route got an invocation
test that asserts the exact code, and the tests fail when the fix is
disabled.

**Prevention.**

- **Spec and plan writing.** When a fix adds a new error classification, the
  plan should include a *delivery-route matrix*: every host entry point that
  can see the input (direct, inline, referenced prompt, container, `prep`
  handler, dry run, transclusion, `md schema validate`, and DMLS), each with
  an expected code. Each row needs one invocation test. This belongs in the
  shared planning prompt under `prompts/`.
- **The `darkmatter` repo skill** (user-events/lifecycle) should state the
  precedence rule: when a schema check and the lifecycle judge both refuse a
  lifecycle scalar, the lifecycle classification wins, and routes reach it
  through `reject_incompatible_calls`.
- **The implementation prompt under `prompts/`** should require a coverage
  claim in the log ("every route reports X") to cite the test for each route.

### 2. Source positions were widened between the producer and the report

This caused finding (b).

**What happened.** There were two separate loss points:

- `resolve_shell_call` (`darkmatter`) used the whole operand as the span even
  when it knew where the read was. Its test only asserted that the span
  *contained* the read.
- Claudine's recovering sequence walk (`sequence/preflight/check.rs`) stored
  failures before the step that adds location information. Its tests checked
  the error before it was stored, not in the report a user sees.

**What worked.**

- An exact `line:column` assertion through the public report path.
- A placement matrix covering root, inline, and referenced sequences, groups,
  group catalogs, tasks, and Markdown sequences. Each placement has a
  late-read case and an extra-operand case.
- A single `finish` step that locates every recovered failure.

**Prevention.**

- **The `rust-testing` skill** should require diagnostic-location tests to
  assert the exact position at the shipped report boundary, never containment
  and never before an intermediate store.
- **Planning.** For each authored-location requirement, the plan should
  require one exact-position test per placement kind.
- **The existing `located_diagnostic_guard`** catches a line reported without
  a captured site, but not a site that has been widened. That remaining gap is
  worth noting in the guard's documentation.

## Follow-up work

None of these blocks closing the fix. Each was accepted as out of scope or
left unchanged.

1. **Make `md schema validate` recover after a refused call** (`darkmatter`).
   Later invalid calls in the same event should get their lifecycle code
   instead of `parameters/*`.
2. **Decide on code parity for mappings and bare verbs** (`claudine`). Decide
   whether a mapping or bare-verb mistake should also report the lifecycle
   code. This is an author decision because it changes codes that existing
   handlers match.
3. **Improve DMLS precision** (`darkmatter-lsp`):
    - Extend `ScalarProjection` use in `diagnostics/frontmatter/action_calls.rs`
      to give interior carets in block, folded, and tagged values.
    - Add each host's late-approval roots (`seq.index`) and guard facts to the
      host profile so the editor can flag them.
4. **Fix pre-existing defects that were left untouched** (`claudine` unless
   noted):
    - A dry run lists a refused action twice (the lifecycle row plus a schema
      row), and the JSON location has no line.
    - Claudine checks a nested call's type error only after `initialize` has
      run.
    - `set_frontmatter` (`darkmatter`) drops the body's trailing newline.
5. **Speed up Claudine dry-run tests.** 248 Linux tests take 5 s or longer,
   mostly in `dry_run_task_turn_writes`. A sampling attempt traced the cost to
   simplified-schema's `DefaultPlan::compile`, but no change was made.
6. **Fix load-sensitive tests** seen only in cross-OS package runs:
    - Windows: Claudine's
      `branch_admission::a_capped_group_keeps_at_most_cap_branches_alive_and_builds_one_per_leg`
    - WSL2: DMLS's
      `affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_{edit,close}`
7. **Grammar extensions the spec deferred.** The spec chose not to include
   these, but none would break existing documents:
    - a call as the whole `then:`/`else:` value
    - named call arguments
    - a structured `shell({program, args})` call for shape approval
