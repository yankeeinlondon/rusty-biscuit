---
kind: fix
created: 2026-12-05
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
needs-rulings: true
open-rulings:
    - "R1: under `compose`, a required-but-not-eager property that is absent at launch can be supplied only by a lifecycle write before the completion verdict; should the launch defer it (as `inline-compose` does) or refuse it without prompting?"
    - "R2: should the existing prompts that rely on launch collection of a required-but-not-eager property be changed to `required; eager` in this fix?"
    - "R3: does the same rule apply to every route that composes a document (sequence `prompt:` tasks, root body steps, `proxy`/`prep` targets, and the dry run), or only to top-level `compose`?"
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

`prompts/open-rulings.md` declares a value that its own `success` stack is
meant to produce:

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
| `required`, not eager | **absent: never prompted (see R1 for whether it is a launch error); present, `null` included: type-checked** | unchanged | must be present and valid |
| `generated; required` | exempt from launch collection | unchanged | must be present and valid |
| `default(...)` | never collected | unchanged | must be present and valid |

The rule in one sentence: **interactive collection, and the
`MissingProperties` launch refusal that stands in for it when the caller
cannot be asked, apply only to `required; eager` properties.**

A present value is still type-checked at launch, whatever its constraints,
as `inline-compose` already does.

## Open rulings

### R1: what happens at a `compose` launch when the property is absent

Under `compose` nothing writes this document's frontmatter during the run.
The completion verdict judges the "live effective frontmatter, unchanged"
(`claudine/docs/topics/composition.md`, "Completion Verdict"), and it runs
**before** `success`:

```
initialize → launch validation → start → provider → verdict → success | failure → finalize
```

So an absent required, non-eager property can be satisfied only by a
lifecycle write that lands before the verdict, such as a `set` in
`initialize` or `start`. `inline-compose` differs because its agent edits
the document and the verdict reads that edit.

- **Option A (recommended): defer, exactly as `inline-compose` does.** The
  launch reports the property as *deferred*, the run proceeds, and the
  completion verdict fails with `output/invalid-value` if nothing supplied
  it.
    - Example: `open-rulings: string[](required)` with no caller value
      launches the agent; if no lifecycle write supplies it, the run ends in
      `failure` with `err.code == 'output/invalid-value'`.
    - Cost: a document whose author forgot `eager` spends an agent session
      before failing. The dry run can warn about it (see R3) so the mistake
      shows up before a real run.
    - Why: one meaning of `required` in every mode, and a `start` write can
      legitimately supply the value.
- **Option B: refuse at launch, but never prompt.** The property stays
  `Missing`, interactive collection skips it, and the launch fails with
  `MissingProperties` unless a caller value is present.
    - Cost: a value supplied by a `start` `set` is refused before `start`
      runs, so the two modes disagree on what `required` means.
    - Benefit: no wasted agent session.

### R2: migrating the prompts that rely on launch collection

These prompts declare a caller-supplied input as `required` without `eager`
and today depend on `compose` asking for it or refusing the launch. After
this fix they would launch without the value (Option A) or refuse without
asking (Option B):

- `prompts/commit.md`: `agent`
- `prompts/_docs.md`: `docs-root`, `spec`
- `prompts/plan.md`: `plan` (`file(required;match(**/*plan*.md))`; `match`
  completion only runs for eager files)
- `prompts/_pr/{open,diagnose,push,dirty,fix,triage,_facts}.md`: `base`,
  `branch`, `report`, `uncommitted`
- `prompts/_add/{add-context-variables,add-expressions}.md`: `requirements`
- `prompts/_reviews/human-rulings.md`: `review`, `spec`
- `prompts/_implement/{review-findings-plan,implement-plan,implement-review-findings-plan,implement-suggestions}.md`:
  `iteration`, `total-phases`, `phase`, `spec`

- **Option A (recommended): add `eager` to each caller-supplied input in
  this fix.** A property the caller must provide is, by this rule,
  `required; eager`. The change is mechanical, and the inputs keep today's
  behavior.
- **Option B: leave them and fix each one as it breaks.** Less work now, but
  the pull-request and implementation flows would start running agents
  without their inputs.

Values a sequence or `proxy.with` always passes are unaffected either way:
caller values satisfy `required` at launch whatever the constraints.

### R3: which routes the rule covers

Each route below composes a document and decides missing inputs on its own
path today:

- top-level `compose` (the defect above)
- sequence `prompt:` tasks, whose barrier
  (`claudine/cli/src/commands/wrap/sequence/task_run.rs::validate`) is
  strict today
- root body steps, including the Phase 1c probe
- `proxy` and `prep` targets
- the dry run's `parameters/missing` rows
  (`claudine/cli/src/commands/document_check/tasks.rs::prompt_inputs` and
  `missing_input_severity`)

- **Option A (recommended): one rule for every route.** Every route reads the
  same launch phase for the document's mode. The dry run reports an absent
  required, non-eager property as a `not checked`/informational row rather
  than `parameters/missing`. If R1 picks Option A, it should also warn when
  no lifecycle write in the document can supply it.
- **Option B: top-level `compose` only.** A smaller change, but the same
  document behaves differently when it is run directly and when a sequence
  runs it.

## Scope

- Make the launch phase of `ChainedDocument` follow the ruling on R1 in
  `launch_phase_for_mode`, `schema_phase_for`, the other mode matches in
  `prepare.rs`, and `translate.rs`. Keep a single function deciding the
  phase per mode rather than repeating the `match`.
- Keep the `generated` exemption and the `default(...)` rule unchanged.
- Raw JSON Schema (`required` arrays with no phase vocabulary) is unchanged:
  it is enforced before either mode starts.
- Darkmatter's `md compose` is out of scope. It renders once with no
  producing actor, so "present by completion" and "present now" are the
  same thing there.

## Documentation

- `claudine/docs/topics/composition.md`: the "Declaration" table, the
  inline-compose launch step, and the "Completion Verdict" section, so the
  `compose` row states the new behavior.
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
  for the real run). It then behaves as R1 decides.
- L1, `compose`: `x: string(required)` supplied by a `start` `set` passes
  the completion verdict (Option A of R1).
- L1, `compose`: `x: string(required)` with `x: null` from the caller is
  refused at launch by type, as `inline-compose` already does
  (`defaults_tests.rs::launch::a_supplied_null_or_wrong_type_is_judged_by_type_at_launch`).
- L1, `compose`: `x: string(required; eager)` absent is still collected, or
  refused with `MissingProperties` when the caller cannot be asked.
- L1, each route in R3 that the ruling includes: the same document gives
  the same verdict as direct `compose`.
- Existing tests that assert direct compose collects a required, non-eager
  property change to the new expectation. Inline tests are unchanged.
