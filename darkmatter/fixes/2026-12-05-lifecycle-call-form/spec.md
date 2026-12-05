---
kind: fix
created: 2026-12-05
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
packages:
    - darkmatter
    - dmls
    - claudine
    - claudine-cli
needs-rulings: true
open-rulings:
    - "R1: where in a lifecycle stack is the call form accepted: a list item only, or also the whole value of an event (`initialize: set_frontmatter(…)`) and the value beside `when:`?"
    - "R2: may `shell(…)` be written in the call form, given that its command is approved before the run from early-bound values only?"
    - "R3: how does the call form reach a verb's named options (`proxy`'s `with`, `retry`'s `delay`): not at all (use the long form), or with named arguments?"
    - "R4: should `set(key, value)`, which `claudine context --side-effects` lists, be accepted beside the `set: { key: value }` mapping?"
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

# Accept the call form for lifecycle actions

## The defect

`claudine context --side-effects` is the reference an author reads to learn
which lifecycle actions exist and how to write them. It shows each one as a
call:

```text
Frontmatter Mutations
 Capability                    Description
 set_frontmatter(file, prop,   Sets a frontmatter property. Returns the
 value)                        prior value (or null).
```

Writing an action that way is refused:

```yaml
initialize:
    - set_frontmatter(spec, 'open-rulings', [])
```

```text
⤫ CompositionError: short-form action removed
┃ Short-form lifecycle action `set_frontmatter(spec,'open-rulings',[])` in
┃ `initialize[0]` … has been removed.
┃ Rewrite to positional form: `set-frontmatter: ["spec", "open-rulings", "[]"]`
┃ Use short form (`verb: value`) or long form (`verb: { param: value }`).
┃ `verb(args)` is no longer accepted.
```

The documented syntax is the intended one. The parser is wrong to refuse
it, and the refusal's suggested rewrite is wrong too:

- it names the verb `set-frontmatter`; the verb is `set_frontmatter`
- `"spec"` is literal text there, so the rewrite edits a file named `spec`
  instead of the file the `spec` property holds
- `"[]"` is a two-character string, not an empty array

The positional form that does what the author meant is
`set_frontmatter: ["{{ spec }}", "open-rulings", "{{ [] }}"]`. For an action
whose arguments are values rather than prose, it is harder to write and
harder to read than the call.

### History

The call form was removed on 2026-06-25 (`9c585fc27`, "validate lifecycle
action verbs and remove short-form grammar"; migration in `a08a7814f`) by
`2026-06-26-positional-and-key-value`. That feature's reason was that
multi-argument calls needed a separate, hand-written comma-separated argument
grammar (`split_action_args`, `parse_action_arg`) with its own quoting rules.

That reason does not apply when the call is parsed by the expression engine.
Its parser already handles function calls, quoting, arrays, objects,
operators and nested calls. Authors already know its rules from
`{{ … }}`, `when:`, and `::block`. No new argument grammar is needed.

## Expected behavior

A lifecycle action may be written as an expression-engine call naming a
lifecycle verb. The positional and key/value forms stay exactly as they are
(the author's decision, 2026-12-05).

```yaml
initialize:
    - delete_frontmatter(spec, 'open-rulings')     # call form
    - set_frontmatter: ["{{ spec }}", "status", "draft"]   # positional, unchanged
success:
    - say('Done with ' + parent_dir(spec))
    - message: "Finished {{ parent_dir(spec) }}"   # positional, unchanged
```

The rules:

- **The text is parsed by the expression parser** as a single function
  call. The callee must be a lifecycle verb. Anything else is a typed error:
  an unknown verb, more than one expression, or a call that is not the whole
  value (for example `set_frontmatter(a, b, c) + 1`).
- **Arguments are expressions**, as everywhere else the engine reads them:
  `spec` reads the property, `'open-rulings'` is a string, `[]` is an empty
  array. This is the difference from the positional form, whose values are
  literal text plus `{{ … }}`. Docs and DMLS state the two rules side by side.
- **Arguments bind by position to the verb's typed signature**, the same
  signature the positional form uses (Darkmatter's per-verb `operands`, the
  catalog behind `claudine context --side-effects`). Arity and type problems
  are reported with the existing `expression/arguments/*` codes
  (`expression/arguments/missing`, `expression/arguments/too-many`,
  `expression/arguments/invalid-type`), located at the argument.
- **Arguments are evaluated when the action runs**, exactly as positional
  operands are. A call whose arguments are proven wrong before the run is
  rejected by the existing design-time call check, dead branches included.
- **Placement, flags, and conditions are unchanged.** `no_error`,
  `when`/`then`/`else`, the last-item rule for directives, and per-event
  limits apply to an action whatever form wrote it.
- **The context report is valid syntax.** Every signature
  `claudine context --side-effects` prints parses as a call-form action, and a
  test keeps it that way.

## Open rulings

### R1: where the call form is accepted

Before 2026-06-25, a call was accepted as a list item and as the whole scalar
value of an event.

- **Option A (recommended): list items and the whole value of an event.**
  `- set_frontmatter(spec, 'k', 1)` and `initialize: set_frontmatter(spec,
  'k', 1)` both work, as before. A dictionary of verbs keeps its `verb: value`
  entries, and a guarded item uses `then:` lists.
    - Cost: one more branch where today's parser reads a bare string, which
      is already the zero-argument verb (`- stop`).
- **Option B: list items only.**
    - Cost: `initialize: set_frontmatter(…)` stays an error, though it reads
      the same as the list form.

### R2: `shell(…)`

A `shell` command is approved before the run starts, so it may read only
early-bound values (`fm.*`, `ctx.*`, `env.*`, document properties). It is
approved either as its exact bytes or as a template shape.

- **Option A (recommended): allow it, with the same early-binding rule.**
  `shell('just test ' + ctx.current_package_area)` is approved from its
  resolved bytes. A read of a late value (`err`, `current`, `seq`, …) is
  refused at prepare time, as it is today in `shell: "…{{ err.code }}"`.
    - Cost: the approval walk must take a command from an expression instead
      of a template string. Shape approval of a call-form command needs its
      own test matrix.
- **Option B: refuse `shell` in the call form** with a typed error that
  points to `shell: "…"`.
    - Cost: one verb that the report lists in call form cannot be written in
      that form.

### R3: named options

Some verbs take options that have no position: `proxy`'s `with`, `retry`'s
`delay`/`backoff`/`with`, `edit`'s `create_new`.

- **Option A (recommended): positional arguments only.** A call binds the
  verb's positional parameters in order, for example `proxy('./next.md')` and
  `retry(3)`. Named options need the long form. The error for a call that
  cannot express an option names the long form.
    - Cost: `proxy` with `with:` cannot be a call.
- **Option B: named arguments**, such as `proxy('./next.md', with: {spec:
  spec})`.
    - Cost: the expression engine has no named-argument syntax today. This
      would be a new grammar feature for every function, not just lifecycle
      verbs.

### R4: `set(key, value)`

The report lists `set(key, value)` under "State Mutation". Today the
lifecycle accepts only the mapping `set: { key: value }`. It refuses
`set(…)` with `LifecycleSetNotMapping`, a separate error from
`LifecycleShortFormRemoved`.

- **Option A (recommended): accept `set('key', value)`** as one write, with
  the key a string expression. The mapping form stays for writing several
  keys against one snapshot.
    - Cost: two spellings of `set`. A call writes one key, and two `set(…)`
      items are two snapshots, not one.
- **Option B: keep `set` mapping-only** and change the report to show
  `set: { key: value }`.
    - Cost: the report then shows two notations.

## Where the change lands

- `darkmatter/lib/src/lifecycle/parse.rs`: `parse_bare_verb` (reached from
  `parse_item` for a string list item) refuses any string containing `(`
  with `LifecycleShortFormRemoved`, or `LifecycleSetNotMapping` for
  `is_set_call`. Instead, parse it with the expression parser and bind it to
  the verb's signature (`darkmatter/lib/src/lifecycle/operands.rs`).
- Remove `LifecycleShortFormRemoved`, `rewrite_to_positional`, and their
  Claudine twin and renderer
  (`claudine/lib/src/composition/error/mod.rs`, `…/render/lifecycle.rs`), and
  the user-event classification in
  `darkmatter/lib/src/user_events/execution.rs`. New refusals (not a verb, not
  a single call) get their own registered codes, a DMLS guardrail, and a
  `docs/` example of handling them.
- Schemas: Darkmatter's generated per-verb types
  (`darkmatter/schemas/partials/lifecycle.yaml`, the `# BEGIN/END GENERATED`
  regions, regenerated with `just -f darkmatter/justfile
  regen-lifecycle-schema`) and Claudine's `registration/action.yaml` admit the
  call string where R1 places it. Run the root `just shipped-schemas`
  afterwards.
- DMLS: completion, hover, and argument diagnostics inside a call-form
  action, from the same signature catalog.
- `claudine context --side-effects` (`claudine/cli/src/commands/context/effects.rs`):
  add a test that parses every signature it prints as a lifecycle action.

## Documentation

- `darkmatter/docs/topics/lifecycle/index.md` and
  `claudine/docs/topics/flow-control/lifecycle.md`: the action forms section
  gains the call form, with an example of each form and the two
  argument-evaluation rules side by side.
- `darkmatter/docs/use-skills/` and `claudine/docs/use-skills/use-claudine/`
  where they list the action forms, then `just publish-skills` in each area.
- The `darkmatter` and `claudine` repo skills, which say `verb(args)` is a
  removed spelling.

## Tests

- L1 parser: each verb in the catalog parses in the call form at every
  position R1 allows, and produces the same `LifecycleAction` as its
  positional equivalent, given equivalent argument values.
- L1 parser: an unknown verb, a non-call expression, a call that is not the
  whole value, and wrong arity or type each give their registered code at
  the argument's location.
- L1 runtime: `set_frontmatter(spec, 'k', [])` writes an empty array to the
  file `spec` names, not to a file named `spec` with the text `"[]"`.
- L1 report: every signature printed by `claudine context --side-effects`
  parses.
- DMLS: completion and argument diagnostics inside a call.
- Whatever R2, R3, and R4 decide, with one case per option the ruling keeps.
