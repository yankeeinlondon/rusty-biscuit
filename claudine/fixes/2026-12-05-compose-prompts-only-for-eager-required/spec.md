---
kind: fix
created: 2026-12-05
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
  open-rulings: string[] -> the rulings the author must close before this spec can be planned
  reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
  reviewed-by: string -> the agent and model used in the spec review
  reviewed-on: date -> the date the spec was reviewed
  review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented-by: string -> the agent who implemented the plan
open-rulings: []
---

# Only `required; eager` properties are collected at launch

## The defect

A `$schema` property declared `required` but not `eager` is collected from
the caller when a document runs under `claudine compose`. If the terminal
cannot prompt, the launch fails with `MissingProperties`. `inline-compose`
does not do this: it leaves the property absent and lets the completion
verdict enforce it.

The two constraints have separate meanings
(`claudine/docs/topics/composition.md`, "`eager` controls validation timing
and `required` controls presence"):

- `eager`: validate at launch when present.
- `required`: the value must be present by the time the composition
  completes.

Only a property that is both `required` and `eager` is one the caller must
supply before the run starts. Collecting a `required` property that is not
`eager` asks the caller for a value the author said would be produced during
the run. That is a contradiction in intent, and `compose` should not do it.

### Reproduction

When this spec was drafted, `prompts/open-rulings.md` declared as required a
value that its own `success` stack sets. The file now declares it optional
(`open-rulings: string[]`), and it stays that way: the completion verdict runs
before `success`, so `success` can never satisfy a `required` property (see
R1). The declaration that reproduces the defect is:

```yaml
$schema:
    spec: file(required;eager;match(**/*spec*.md))
    open-rulings: string[](required)
```

```sh
claudine compose --dry-run prompts/open-rulings.md spec=<a spec.md>
```

```text
⤫ CompositionError: missing properties
┃ Required property is missing in …/prompts/open-rulings.md.
┃ Missing:
┃ - `open-rulings`: string[]
┃ Pass key=value, use --set, or set prompt_for_missing to true in an
┃ interactive terminal.
```

A real run asks for `open-rulings` interactively, or fails the same way when
it cannot ask.

## What causes it

The launch verdict is phased only for `inline-compose`. Direct compose judges
the unphased authoring contract, in which `required` means "must be present
now":

- `claudine/lib/src/composition/schema/mod.rs::launch_phase_for_mode` returns
  `Some(SchemaPhase::Launch)` for `InlineFrontmatterPrompt` and `None` for
  `ChainedDocument`. Its doc comment records the reason: "Direct compose has
  no later producing actor for frontmatter".
- The same split is repeated in
  `claudine/lib/src/composition/prepare.rs::schema_phase_for` and the
  `match`es near `prepare.rs:1674`, `:1725`, and `:2299`, and in
  `claudine/lib/src/composition/schema/translate.rs` (`mode.is_inline().then_some(SchemaPhase::Launch)`
  at `:176` and `:284`).
- `claudine/lib/src/composition/schema/classify.rs` reports
  `PropertyState::Deferred` only when the report was judged at
  `SchemaPhase::Launch`, so direct compose reports the property as
  `Missing` and it enters interactive collection.

The documented table in `claudine/docs/topics/composition.md` (under
"Interactive Mode", the `Declaration | compose at launch | …` table)
describes the current behavior, so the doc row for "`required`, not eager"
changes with the code.

## Expected behavior

| Declaration | `compose` at launch | `inline-compose` at launch | Both at completion |
|---|---|---|---|
| `eager`, not required | validate when present; absence continues | unchanged | valid if present |
| `required; eager` | prompt when allowed, otherwise `MissingProperties` | unchanged | must be present and valid |
| `required`, not eager | **absent, or `null` in the document's own frontmatter: never prompted; deferred, unless nothing can supply it (then refused, see R1); any other value, a caller's `null` included: type-checked** | **the document's own `null` is treated as absent; otherwise unchanged (never refused early: the agent can supply the value; warnings as under "Early detection during validation")** | must be present and valid |
| `generated; required` | exempt from launch collection | unchanged | must be present and valid |
| `default(...)` | never collected | unchanged | must be present and valid |

The rule in one sentence: **interactive collection, and the
`MissingProperties` launch refusal that stands in for it when the caller
cannot be asked, apply only to `required; eager` properties.** A run that is
certain to fail its completion verdict is also refused early, with its own
error (R1).

A present value other than the document's own `null` is still type-checked at
launch, whatever its constraints.

A document's own expression may produce a value or nothing:

```yaml
$schema:
    owner: string(required)
owner: "{{ spec ? frontmatter(spec, 'owner') : null }}"
```

The value is effectively `string | null` at launch. A `null` means "no value
yet", so a non-`eager` property starts the run without it, in both modes, and
the completion verdict requires a string.

## Rulings

All rulings were closed by the author on 2026-12-05.

### R1: an absent property is deferred, unless the run is certain to fail

`compose` defers an absent `required`, non-`eager` property as
`inline-compose` does. The launch reports it as *deferred*, the run proceeds,
and the completion verdict fails with `output/invalid-value` if nothing
supplied it. The exception: when the analysis under "Early detection during
validation" finds an **error** (the run is certain to fail), a real run refuses
before launching an agent. A **warning** (the run might fail) never refuses.

```
initialize → launch validation → start → provider → verdict → success | failure → finalize
```

Under `compose` the verdict judges the live effective frontmatter and does not
re-read the source, so the agent's edits cannot satisfy the property. A caller
value or a lifecycle write that lands before the verdict (a `set` in
`initialize` or `start`) can. A `success` write is too late.

```yaml
$schema:
    ticket: string(required)
start:
    - set:
          ticket: "ABC-123"
```

This document runs and passes. Without the `start` block nothing can supply
`ticket`, so the run is refused before an agent launches. With a conditional
`set` the agent runs, and the verdict fails if the condition did not hold.

The prompt body is composed before `start` runs, so a body that mentions the
property does not see a value `start` supplies. A value the prompt needs must
be `eager` or set in `initialize`. The docs say so, and a test confirms what
the body renders in that case.

Rejected: refusing every absent value at launch without prompting (`required`
would then mean something different in each mode), and moving the verdict after `success`
(`success` would fire for runs that then fail).

### R2: the shipped prompts are updated in this fix

Each caller-supplied input that relies on launch collection gains `eager`:

| File under `prompts/` | Inputs |
|---|---|
| `_add/add-context-variables.md`, `_add/add-expressions.md` | `requirements` |
| `_pr/dirty.md` | `uncommitted`, `base`, `report` |
| `_pr/open.md` | `base`, `branch`, `report` |
| `_pr/push.md`, `_pr/diagnose.md`, `_pr/fix.md`, `_pr/triage.md` | `base`, `report` |
| `_pr/_facts.md` | `base` |
| `_reviews/human-rulings.md` | `review`, `spec` |
| `_implement/implement-suggestions.md` | `spec` |
| `clarify.md` | `design` |

`_pr/dirty.md` matters most: its `start` stack stages and commits unless
`uncommitted == 'abort'`, so launching without the answer would commit without
consent.

These keep their declarations, because the document supplies the value itself:
`commit.md` (`agent`), `_docs.md` (`docs-root`, `spec`), `plan.md` (`plan`,
which names a file the run creates, so `eager` would break it),
`_implement/implement-plan.md` (`phase`, `total-phases`),
`_implement/implement-review-findings-plan.md` (`iteration`, `phase`),
`_implement/review-findings-plan.md` (`iteration`), and
`_implement/implement-suggestions.md` (`iteration`).

The list was read from the files, not run. The plan searches all shipped
prompts again before editing, since CI does not test them.

Values a sequence or `proxy.with` always passes satisfy `required` at launch
whatever the constraints.

### R3: one rule for every composing route

Top-level `compose`, sequence `prompt:` tasks (whose barrier,
`claudine/cli/src/commands/wrap/sequence/task_run.rs::validate`, is strict
today), root body steps including the Phase 1c probe, `proxy` and `prep`
targets, and the dry run all read the same launch phase for the document's
mode.

The dry run (`claudine/cli/src/commands/document_check/tasks.rs::prompt_inputs`
and `missing_input_severity`) reports an absent `required`, non-`eager`
property as an error, a warning, or nothing according to "Early detection
during validation", instead of `parameters/missing`.

In a sequence, a later step that is certain to fail is refused by the barrier
before the first step runs. One that only might fail surfaces at that step's
completion verdict, after earlier steps have run.

### Early detection during validation

The runtime verdict stays immediately before `success`/`failure`; a failed one
sends an otherwise successful agent run to `failure`. Validation (DMLS, `md`
validation, and `claudine … --dry-run`) predicts that verdict for a
`required`, non-`eager` property of a `compose` document. A real run applies
the same analysis before launching an agent: it refuses on an error and
proceeds on a warning.

An `inline-compose` document warns less often than a `compose` document. Its
agent is directed to edit the file that holds the `prompt`, so a `required`,
non-`eager` property is often set by the agent and by nothing deterministic in
the document. It is therefore never refused and never gets the error.

Dropping every warning would lose the advance notice when the author never
asked the agent to set the property. Instead, a loose ("fuzzy") reading of the
author's intent decides, for each property the table would mark **error** or
**warning**:

- the text of the `prompt` property names the property anywhere: **nothing**;
  the explicit reference is taken to mean the author wants the agent to set it
- the `prompt` does not name it: **warning**; the run will quite likely fail

```yaml
$schema:
    summary: string(required)
    score: number(required)
prompt: "Review the page and set `summary` in its frontmatter."
```

This warns about `score` only. The name matches as a whole name, so a property
`id` is not matched by the word "provide". The mention rule does not apply to
`compose`, whose agent cannot supply the value.

| What the document shows | Validation result |
|---|---|
| its frontmatter value is sure to match the type | nothing; lifecycle actions are not examined |
| it declares `default(...)` | nothing; lifecycle actions are not examined |
| no `default(...)`, no value in the frontmatter or from the caller, and no `set` in `initialize` or `start` | **error**: the run will fail |
| set only conditionally | **warning**: the run may fail |
| set unconditionally, but the value is not sure to match the type | **warning** |
| set unconditionally to a value sure to match the type | nothing |

The events that can supply a value are `initialize` and `start` (R4). A value
the caller supplies to a run or a dry run satisfies the property. A frontmatter expression whose result cannot be
determined without running it (`{{ frontmatter(spec, 'owner') }}`), with no
lifecycle write, is a warning rather than an error, because it may succeed.

### R4: a `blocked` write does not count

A `set` in `blocked` is ignored by the analysis, so a property only `blocked`
sets is an error. `blocked` runs only for a run that has already failed before
the agent launched, and it cannot retry or hand off.

## Scope

- Make `ChainedDocument` launch at `SchemaPhase::Launch` (R1) in
  `launch_phase_for_mode`, `schema_phase_for`, the other mode matches in
  `prepare.rs`, and `translate.rs`. Keep a single function deciding the
  phase per mode rather than repeating the `match`.
- Apply that rule on every route listed under R3.
- Add the validation errors and warnings under "Early detection during
  validation" to DMLS, `md` validation, and the Claudine dry run, from one
  shared analysis, with a specific registered code. A real run uses the same
  analysis to refuse a certain failure before launching an agent. This extends the work
  beyond the `claudine` packages. The plan lists every action that can write a
  property, since a missed one would report a false error, and checks whether
  a `failure` write followed by `retry` can satisfy a later attempt.
- A `required` property that is `null` in the document's own frontmatter is
  missing, not wrongly typed (today
  `classify.rs::promote_null_required_to_missing` does this for an unphased
  direct compose verdict only). A `required; eager` one is still collected; a
  non-`eager` one is deferred, in both modes.
- Update the prompts listed under R2.
- Keep the `generated` exemption and the `default(...)` rule unchanged.
- Raw JSON Schema (`required` arrays with no phase vocabulary) is unchanged:
  it is enforced before either mode starts.
- Darkmatter's `md compose` is out of scope. It renders once with no
  producing actor, so "present by completion" and "present now" are the
  same thing there.

## Documentation

- `claudine/docs/topics/composition.md`: the "Declaration" table, the
  inline-compose launch step, and the "Completion Verdict" section, so the
  `compose` row states the new behavior. That section's claim that launch
  collection guarantees every required property at provider start no longer
  holds. State that `start` can supply a value, `success` cannot, and the
  prompt body does not see a `start` value.
- `claudine/docs/cli/sequence.md`: the dry run's rows.
- The Darkmatter and DMLS validation pages: the new errors and warnings, with
  an example of each.
- The doc comments on `launch_phase_for_mode`, `pre_validate_schema_for_mode`,
  and `PropertyState::Deferred`, which name `inline-compose` as the only mode
  that defers.
- `claudine/docs/use-skills/use-claudine/` where it describes `required` and
  `eager`, then `just publish-skills` in `claudine/`.
- The `claudine` repo skill (`.claude/skills/claudine/SKILL.md`) mentions
  that only inline defers ("Launch keeps the declared type").

## Tests

- L1, `compose`: a document with `x: string(required)` and no caller value is
  never prompted, under a terminal that could prompt
  (`CLAUDINE_TEST_DRY_RUN_TERMINAL` for the dry run, a PTY-free fake provider
  for the real run). With a conditional write the provider launches and the run
  fails at the verdict with `output/invalid-value`. With no possible write the
  run is refused with the new code and no provider launches.
- L1, `compose`: `x: string(required)` supplied by a `start` `set` passes
  the completion verdict.
- L1, `compose`: a body that mentions that property composes without the
  `start` value.
- L1, each validation surface: one case for every row of the "Early detection
  during validation" table.
- L1, `inline-compose`: a property nothing sets and the `prompt` does not name
  is warned about and never refused.
- L1, `inline-compose`: the same property named in the `prompt` produces no
  warning, including when its only lifecycle `set` is conditional. A name that
  appears only inside a longer word still warns.
- L1, `compose`: `x: string(required)` with `x: null` from the caller is
  refused at launch by type, as `inline-compose` already does
  (`defaults_tests.rs::launch::a_supplied_null_or_wrong_type_is_judged_by_type_at_launch`).
- L1, both modes: a non-`eager` `required` property whose own expression
  resolves to `null` launches without a prompt or a type error, and the verdict
  requires a value of the declared type.
- L1, `compose`: `x: string(required; eager)` absent is still collected, or
  refused with `MissingProperties` when the caller cannot be asked.
- L1, each route listed under R3: the same document gives the same verdict as
  direct `compose`.
- Existing tests that assert direct compose collects a required, non-eager
  property change to the new expectation. Inline tests change only where the
  document's own `null` is now treated as absent.
