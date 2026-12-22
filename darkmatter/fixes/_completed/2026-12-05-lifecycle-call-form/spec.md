---
kind: fix
created: 2026-12-05
status: finalized-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
packages:
    - darkmatter
    - dmls
    - claudine
    - claudine-cli
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-05
review-iterations: 2
implemented: true
depends-on:
    - 2026-12-05-event-templates-own-their-messages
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
implemented-by: claude/opus
ready: true
human-review: false
---

# Accept the call form for lifecycle actions

## The defect

`claudine context --side-effects` prints signatures such as
`set_frontmatter(file, prop, value)`. An author following that notation
might write this:

```yaml
spec: ./review.md
initialize:
    - set_frontmatter(spec, 'open-rulings', [])
```

Today the parser reports that call syntax was removed. Its suggested
rewrite, `set-frontmatter: ["spec", "open-rulings", "[]"]`, also has three
problems. The verb is spelled `set_frontmatter`, the string `"spec"`
supplies a file reference with that literal spelling, and the string
`"[]"` supplies text where the author wanted an empty array. The working
positional mapping is
`set_frontmatter: ["{{ spec }}", "open-rulings", "{{ [] }}"]`.

### Why bring back calls

The June 2026 change (`9c585fc27`, with a migration in `a08a7814f`)
removed the old call parser and its separate rules for splitting and
quoting arguments. The shared expression parser already handles quoting,
arrays, objects, operators, and nested calls. Reusing it makes lifecycle
calls work like expressions authors already write in `when:` and
`{{ … }}`. Old spellings that relied on implicit text, such as
`say(All done)`, require quotes around the argument, as in
`say('All done')`. The old `action:` wrapper stays outside the grammar.

## Expected behavior

A lifecycle action can be written as a call. Positional and key/value
mappings keep their existing meaning, as the author decided on
2026-12-05.

```yaml
spec: ./review.md
initialize:
    - set_frontmatter(spec, 'open-rulings', [])
    - set_frontmatter: ["{{ spec }}", "status", "draft"]
    - info:
        text: "Updated {{ spec }}"
```

- The YAML value decodes to one scalar containing one complete call with a
  lifecycle verb as its outer name. Leading and trailing whitespace are
  allowed. Arithmetic, a property lookup, and another expression after
  the call are outside the action grammar. For example,
  `set_frontmatter(a, b, c) + 1` cannot stand for an action.
- The outer name chooses the lifecycle action. Its operands are ordinary
  expressions, evaluated once to typed values. In the example, `spec`
  reads the document property, `'open-rulings'` supplies a string, and
  `[]` supplies an array. Nested calls use the ordinary expression
  function rules. A lifecycle-only verb or side effect cannot be invoked
  inside an argument, and a computed string cannot turn into a second
  action, interpolation, or command. Apply the existing lifecycle check
  for an authored interpolation span inside a quoted expression literal.
- Bind operands to the available signatures of the chosen verb. For
  catalog verbs, use the same overloads, optional parameters, variadic
  rules, and type constraints as the positional mapping. For verbs such
  as `info` and `edit`, use the positional operands the lifecycle parser
  already defines. Named options stay in the mapping form, and `shell` and
  `set` follow the rulings below.
- Ordinary operands resolve when their action runs. They see the current
  document state, the event's available globals, and the same expression
  services as the equivalent mapping. Passive checking uses the same
  declarations and facts learned from enclosing `when:` guards. Check
  both branches for provable errors and defer values known only when the
  event runs. An action that writes state invalidates the same guard facts
  as its mapping equivalent.
- Calls follow the host's event restrictions and directive ordering. For
  example, `stop()` has the placement rules of `stop`, and an action that
  can follow `prep(…)` still runs when `prep` returns. Claudine rejects
  unknown action names. The `md` host keeps the existing behavior of
  skipping unknown or unprovided actions and warning when it reaches
  them. Once the outer name and call shape are recognized, an ignored
  action's operands receive no semantic checking or evaluation.
- A scalar call is one action. Write several calls as list items. Keep
  the mapping form for flags such as `no_error` and for an action written
  directly beside `when:`. In a conditional, a call can be a list item
  under `then:` or `else:`, but not the entire branch value. A call can
  also be the entire value of a stack root.
- Use the document's existing file reference context and the same
  permission and mutation boundaries as the mapping form. A call to
  `proxy` or `prep` uses the existing child-document state rule, including
  the schema's `isolated` constraint. Spelling a call must have the same
  result whether the lifecycle is written inline or in a referenced
  sequence or group. Claudine's separate sequence `side_effect:` task
  keeps its one-verb mapping syntax in this fix.

### YAML and expression quoting

Quote the **whole YAML value** when it contains YAML punctuation such as
`: ` or ` #`. The quotes around an expression argument still belong to
the expression. A block scalar also works for a multiline call.

```yaml
initialize:
    - "merge_frontmatter(spec, {status: 'ready', labels: ['review']})"
    - |-
        info('Review: ' + spec)
```

In the call form, an object literal passes a typed object directly.
With a positional mapping, write
`merge_frontmatter: ["{{ spec }}", "{{ {status: 'ready'} }}"]`.
The existing rule for nested YAML maps used as arguments still applies
to the mapping forms.

### Errors and source locations

Use the same registered diagnostics in Darkmatter, Claudine, and the
Darkmatter language server (DMLS). Preserve the event, the action's
position in the document, and the underlying typed detail when the host
reports the error.

| Problem | Registered code | Location and detail |
| --- | --- | --- |
| The expression fails to parse | `expression/malformed` | The parser's token or insertion point and the lifecycle property |
| A valid expression fills the action slot without being one call | `lifecycle/invalid-value/call-shape` (new) | The action scalar and its lifecycle property |
| The host rejects an unknown outer verb | `lifecycle/unknown` | The verb name, the action name in detail, and the lifecycle property |
| Required arguments are missing | `expression/arguments/missing` | The closing parenthesis or call name, with the supplied count and applicable signatures |
| Too many arguments are present | `expression/arguments/too-many` | The first extra argument when identifiable, otherwise the call; for a lifecycle verb with mapping-only options, `mapping_options` lists their names |
| An argument has the wrong type | `expression/arguments/invalid-type` | The offending argument when identifiable, with its name or index and expected and actual types where known |
| Multiple overloads remain valid when values are known | `expression/arguments/ambiguous` | The call and the competing signatures |
| A `set` call's destination is not a string literal | `lifecycle/invalid-value/set-destination` (new) | The action's property, with a caret on the first operand when proven; `property`, `event`, `action` |
| A `shell` call's command reads a value unavailable at approval | `lifecycle/not-allowed/shell-call` (new) | The action's property, with a caret on the read when proven; the parent's `reason` (new token `late_bound_shell_call`), `property`, `action`, `event`, `certain`, plus `name` (the value read); the existing unavailable-read error is kept as `cause` |

The new and extended codes follow
`2026-12-05-event-templates-own-their-messages`, which is being implemented
first:

- Producers supply typed facts only. No producer sends a hint, remedy, or
  explanation; each code's template writes what happened and what to do.
  The pointer to the mapping form is the template's wording, built from
  facts such as `err.detail.name`, with the authored call quoted through
  `template_value(err.location)` and shown by the `::code` excerpt.
- The location is an anchor: the file that authored the action plus its
  property path, such as `composed[0]`. A caret inside the scalar (an
  operand, a read, an insertion point) is shown only when its position in
  the captured text is proven, including through quoted and block scalars.
- `lifecycle/not-allowed/shell-call` is an optional child of the raisable
  `lifecycle/not-allowed` and keeps its whole detail contract. Add
  `late_bound_shell_call` to the parent's `reason` values, as
  `initialize_shell` was for `lifecycle/not-allowed/shell`. Its `cause` is
  the classified unavailable-read event and carries no cause of its own.
- `lifecycle/invalid-value/call-shape` and
  `lifecycle/invalid-value/set-destination` are children of
  `lifecycle/invalid-value`. That parent's fact contract must be migrated
  before or together with them, since a child keeps every parent field.
- `mapping_options` is an optional `string[]` fact on
  `expression/arguments/too-many`, supplied only for a lifecycle call. The
  template names the options and the mapping form under
  `::block when="err.detail.mapping_options"`; other expression calls
  render as before.
- Each new code is documented with a `when: "err.code == '…'"` handling
  example, completes in DMLS, and has a gallery example.

Nested expressions keep their own error codes. Existing action placement
and execution failures retain their classifications and recovery routes.
Argument evaluation errors follow the existing rules for expression
failures. When a run routes a call error to an error-handling event,
`err.code` and `err.detail` expose its classification and typed detail.
A document rejected before its lifecycle can run receives the diagnostic
through validation or preparation.

Map positions back to the original YAML text, including quoted scalars,
escapes, and block scalars. A missing argument has no authored range.
DMLS should offer lifecycle verbs and signatures at the outer call and
ordinary expression completion inside the arguments, including while
the author is still typing the call. Completion and validation must run
no action.

## Rulings

The author closed these on 2026-12-06.

### A call can stand for a whole stack root, not a branch value

A call is accepted as a list item anywhere a list item is accepted, and as
the whole value of a stack root: every lifecycle event, a `loop:` stack
such as `gate:`, and the corresponding sequence and group stacks.

```yaml
finalize: info('done')
initialize:
    - set_frontmatter(spec, 'status', 'ready')
    - when: "ready"
      then: ["info('Ready')"]
```

`then:` and `else:` keep their current body forms, so `then: info('Ready')`
is rejected; write the call as a list item. Where the schema shares one
type between stack roots and branch bodies, split it so only the roots
admit a scalar call. `when:` remains the condition, the old `action:` key
remains removed, and a bare name such as `stop` stays valid only where the
current grammar accepts it.

Why: an event that does one thing reads the same as a one-item list, at
every stack root. Branch values are not needed for the reported defect and
can be admitted later without breaking a document.

### Calls take positional operands only

Calls bind the existing positional operands of each verb. Options that
already have a mapping-only spelling, such as `proxy`'s `with`, `retry`'s
`delay`, and `edit`'s `create_new`, stay in the mapping form:

```yaml
composed:
    - proxy('./next.md')
    - proxy:
          target: ./next.md
          with: { spec: "{{ spec }}" }
```

The shared expression grammar gains no named arguments. When a call
supplies more operands than the verb's positions accept and the verb has
named options, the `expression/arguments/too-many` event carries their
names in `mapping_options`, and its template points the author to the
mapping form.

Why: positional calls are enough to make every displayed signature in the
capability report work. Named arguments would add rules for mixing,
duplicates, overloads, and literal-only options to the grammar shared with
`when:` and `{{ … }}`.

### `set` accepts a call with one literal destination

`set('ready', true)` performs the same single write as
`set: {ready: true}`. The first operand must be a string literal; a
computed destination such as `set(key, true)` is refused before the stack
runs with `lifecycle/invalid-value/set-destination`.

Route the call through the same lifecycle state-write operation as the
one-key mapping, with the same destination restrictions, schema checks,
pre-write snapshot, and `no_error` refusal. Two consecutive calls see two
successive snapshots; document that a single mapping is the way to compute
several values from the same pre-write state. An expression that produces
text resembling `$( … )` stores text. The authored command-reading form
remains available in `set:` mappings where the event permits it.

Why: the literal destination keeps every existing check that tracks state
changes during validation and dry runs, and the capability report can show
a call example that works.

### `shell` accepts a call under byte approval

`shell('echo ' + ctx.current_package_area)` is accepted and uses the
byte-approval path. The preflight walk resolves call commands in both
branches using the host's existing byte-approval scope, and execution runs
the approved bytes through the existing shell runner, even if state changes
between approval and execution. A command whose text depends on a value
available only at execution, such as `seq.index`, cannot be resolved; it is
refused during preparation with `lifecycle/not-allowed/shell-call`
(`reason: late_bound_shell_call`), whose template points the author to the
shape-approved mapping:

```yaml
composed:
    - shell('echo ' + ctx.current_package_area)
    - shell: "echo {{ seq.index }}"
```

Preserve each loop and sequence's existing approval checks and the ban on
shells in `initialize`. A structured call for shape approval, such as
`shell({program: …, args: […]})`, is not part of this fix.

Why: byte approval runs only what the user saw and approved. A concatenated
string carries no argument boundaries, and inferring them could change
what the user approved. The mapping keeps typed templates for late-bound
values.

## Implementation boundaries

- Darkmatter's [lifecycle parser](darkmatter/lib/src/lifecycle/parse.rs)
  owns call placement and action construction. Use the shared
  Simplified Schema [expression parser](simplified-schema/lib/src/expression/parser.rs)
  to retain the spans of the outer name and each argument. Route the
  resulting operands into the same action kinds and execution paths as
  their mapping equivalents. Preserve the distinction between a parsed
  expression and an interpolated mapping operand through checking and
  evaluation. Converting calls back into synthetic YAML or template text
  would lose source positions and can change how quoted data is treated.
- Darkmatter's [verb signatures](darkmatter/lib/src/lifecycle/signatures.rs)
  describe the catalog overloads. Its
  [action shapes](darkmatter/lib/src/lifecycle/action_shape.rs) also define
  positional operands for actions such as `retry` and `edit`. Share
  those definitions with the parser, validation, and editor. The existing
  YAML operand checks alone cannot type-check an action call.
- Darkmatter's [lifecycle source map](darkmatter/lib/src/lifecycle/source_map.rs)
  and [validation walk](darkmatter/lib/src/lifecycle/validate.rs) must see
  the same call sites that DMLS sees. Retire the removed-call error and
  string-based rewrite in both host surfaces, including their renderers,
  fixtures, and error classification. Register new codes and typed detail
  in the shared error catalog and publish them through Claudine's host
  profile so DMLS can complete and validate error handling.
- Update the stack and item schema unions at the admitted sites. These
  include Darkmatter's [`md` lifecycle profile](darkmatter/schemas/partials/md-lifecycle.yaml)
  and Claudine's [event stacks](claudine/registration/lifecycle-events.yaml)
  and [sequence schemas](claudine/registration/sequence.yaml) where they
  own the shape. The shared lifecycle parser decides which call an event
  accepts. Keep existing dictionary branches and their checks. Run
  `just -f darkmatter/justfile regen-lifecycle-schema` if generated
  per-verb definitions change, then run root `just shipped-schemas` to
  refresh the published schema and lifecycle profile.
- Carry call-form file writes and state writes through the existing
  passive write accounting. For example, a dry run must recognize a
  literal `ensure_file('./generated.md')` in `initialize` the same way as
  the matching mapping. A computed target follows the same passive
  inference and deferral rules as an equivalent whole-value expression.
  Pass the parsed action to the existing write accounting without running
  it. Where a check currently looks only for a YAML `set:` key, teach it
  to recognize the parsed destination of a literal-key `set` call.
- In the [Claudine capability report](claudine/cli/src/commands/context/effects.rs),
  distinguish signatures with placeholder parameter names from runnable
  author examples. Check every displayed overload for a supported
  lifecycle spelling and parse and type-check a concrete example for
  that overload with the Claudine profile, including `set('ready', true)`
  and a byte-approved `shell(…)` example.
  The report describes capabilities. Permission and event placement still
  determine whether a specific invocation can run.

## Documentation

Update the [Darkmatter lifecycle guide](darkmatter/docs/topics/lifecycle/index.md)
and [Claudine lifecycle guide](claudine/docs/topics/flow-control/lifecycle.md)
with the permitted call sites, examples of each action form, and the
evaluation and quoting rules. Cover the literal destination of `set` calls,
the snapshot difference from a multi-key mapping, and the byte approval of
`shell` calls with the pointer to the mapping for late-bound values. Include a code-based error-handling example for an
execution error and show how a malformed document is diagnosed before
launch. Update the affected README overviews, repository skills, and
caller skills. Publish caller skills with `just publish-skills` in each
area.

## Verification

- Use focused L1 cases to compare call actions with their mapping
  equivalents. Cover a fixed signature, an overload, a variadic
  expression function, a communication action, and a directive. Compare
  dispatch and results while checking authored locations separately.
  Check the Claudine report against every displayed overload without
  running any effect from the report.
- Exercise the accepted scalar sites and the nearest rejected ones through
  schema validation, DMLS, and lifecycle preparation. Cover a nested
  conditional, a loop gate, and a sequence or group stack. Include
  directive order, the host's event restrictions, `md`'s ignored actions,
  and the unchanged positional and key/value mappings.
- Run the motivating example against a temporary spec file and verify
  that `open-rulings` becomes an empty array. Also cover a typed object
  argument, a prior action's write visible to the next call, and a file
  reference resolved from a called document under the existing mutation
  boundary. Include passive verification for an initializer write made
  with call syntax.
- Check malformed syntax, a valid non-call expression, an unknown verb,
  arity, type mismatch, and an invalid nested call in an unreachable
  branch. Check argument ranges for plain, quoted, and multiline YAML
  values. Verify passive completion and error-detail validation, plus
  the registered code visible in `err` when the existing lifecycle
  routing exposes the failure.
- Add focused cases for the author rulings. For `shell` calls, prove that
  a change after approval cannot alter the command, that unavailable reads
  in an unselected branch are refused before execution, and that a
  late-bound value is refused with a pointer to the mapping. For `set`
  calls, compare a one-key mapping with a call, refuse a computed
  destination, and show the snapshot difference between consecutive calls
  and a multi-key mapping. For placement, accept a call at an event root
  and a `loop:` gate and reject one as a whole `then:` value. For options,
  check that an extra operand on `proxy` points to the mapping form.