---
kind: fix
created: 2026-12-05
status: human-in-the-loop
area: darkmatter
owner: Ken Snyder <ken@ken.net>
packages:
- darkmatter
- dmls
- claudine
- claudine-cli
needs-rulings: true
required-rulings:
- Choose where a single call can stand for a lifecycle stack or branch.
- Choose whether shell calls are accepted and how command approval applies.
- Choose whether calls accept named options or leave them to mappings.
- Choose whether set calls are accepted and how their destination is written.
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-05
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
open-rulings:
- Where can a call stand for a whole stack or branch? (list items and whole stack roots, list items only, or list items, stack roots, and branch values)
- Should shell(…) be accepted in call form, and how is it approved? (byte approval only, mapping form only, or both byte and shape approval)
- Should calls accept named options? (existing positions with mappings for options, or new named arguments)
- Should set(key, value) be a lifecycle action? (one literal destination, mapping-only, or a computed destination)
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
  already defines. The open questions cover named options and the special
  handling of `shell` and `set`.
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
  under `then:` or `else:`. The placement ruling determines whether the
  entire branch value can also be a call.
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
| Too many arguments are present | `expression/arguments/too-many` | The first extra argument when identifiable, otherwise the call |
| An argument has the wrong type | `expression/arguments/invalid-type` | The offending argument when identifiable, with its name or index and expected and actual types where known |
| Multiple overloads remain valid when values are known | `expression/arguments/ambiguous` | The call and the competing signatures |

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

## Open Questions

### Where can a call stand for a whole stack or branch?

Today a list item can be a bare verb, as in `- stop`. Event stacks and
conditional bodies have their own shape rules. Before the June 2026
removal, calls were written under a stack item's `action:` key. A call
as the whole event value is new syntax. In every option, `when:`
remains the condition and the old `action:` key remains removed.

- **List items and whole stack roots (recommended).** Allow
  `initialize: set_frontmatter(spec, 'ready', true)` and
  `gate: info('Checked')` inside `loop:`. Inside a condition, write
  `then: ["info('Ready')"]` or use an indented list.
  - Advantage. A single action reads the same as a one-item list at any
    stack root, including the corresponding sequence and group stacks.
  - Trade-off. The schema must distinguish stack roots from branch bodies
    wherever it currently shares their types.
- **List items only.** Write `initialize: ["info('Ready')"]`, and use
  the same list syntax inside `then:`.
  - Advantage. Root and branch schemas keep their current shapes.
  - Trade-off. Even a single call needs a list at the event root.
- **List items, stack roots, and branch values.** Also allow
  `then: info('Ready')` and `else: info('Waiting')`.
  - Advantage. Anywhere a list can stand for a series of actions, a call
    can stand for one.
  - Trade-off. This also extends the branch grammar and editor behavior,
    which the reported defect does not require.

The recommended option gives every stack root the same single-action
shorthand while keeping the current conditional body forms. In all
options, a bare name such as `stop` remains valid only where the
current grammar accepts a bare name.

### Should `shell(…)` be accepted, and how is it approved?

A lifecycle shell has two approval modes today. Byte approval runs the
command text resolved before execution. Shape approval keeps a typed
command template and supplies each placeholder as one argument at
execution. For example, some sequence commands can take `seq` or
`group` values only through typed templates. A concatenated string does
not itself identify those argument boundaries.

- **Allow call-form shells with byte approval (recommended).**
  `shell('echo ' + ctx.current_package_area)` uses the byte-approval
  path. A command that needs late-bound placeholders can use
  `shell: "echo {{ seq.index }}"` in a sequence under template approval.
  - Advantage. Calls work for commands the existing approval scope can
    resolve. The existing mapping form covers shape approval.
  - Trade-off. Moving a shape-approved mapping to a call can require a
    different approval. The diagnostic and documentation must point
    authors to the mapping syntax for typed placeholders.
- **Keep shells in mapping form.** Use `shell: "echo {{ ctx.current_package_area }}"`.
  Give `shell(…)` a registered refusal that points to the mapping.
  - Advantage. There is one command-authoring syntax and no new
    preflight path to prove.
  - Trade-off. Authors must remember a special case when writing a stack
    in call form.
- **Allow both approval modes in calls.** A proposed shape spelling such
  as `"shell({program: 'echo', args: [seq.index]})"` would identify the
  program and each typed argument before approval. A string built by
  concatenation would still use byte approval.
  - Advantage. Authors could eventually use late values with a call.
  - Trade-off. This needs a separate design for command shape, argument
    boundaries, and how editor and runtime check them.

The recommended option preserves what the user approved and makes the
timing exception explicit. If selected, the preflight walk resolves call
commands in both branches using the host's existing byte-approval scope.
An unavailable read is refused during preparation. Execution uses the
approved bytes through the existing shell runner, even if state changes
between approval and execution. Preserve each loop and sequence's existing
approval checks and the ban on shells in `initialize`.

> The draft originally proposed giving calls both approval modes. Typed
> templates preserve argument boundaries before substituting values.
> Inferring those boundaries from a concatenated command could change
> what the user approved. Byte approval gives the call form a defined
> meaning while the mapping retains typed templates.

### Should calls accept named options?

Some options already have a mapping-only spelling, including `proxy`'s
`with`, `retry`'s `delay`, and `edit`'s `create_new`.

- **Use the existing positions (recommended).** Write `proxy('./next.md')`
  or `retry(3)`. To pass state explicitly, write
  `proxy: {target: './next.md', with: {spec: '{{ spec }}'}}`.
  - Advantage. The shared expression grammar and existing parameter
    meanings are enough. An extra argument can point to the long form
    when the verb has additional named options.
  - Trade-off. An action using such an option needs a mapping.
- **Add named arguments.** For example,
  `"proxy('./next.md', with: {spec: spec})"` would pass the same overlay.
  - Advantage. One call could express both positional operands and
    named options.
  - Trade-off. The expression grammar has no named arguments today.
    This requires rules for mixing names and positions, duplicates,
    overloads, and options that require a literal value.

The recommended option restores the syntax needed by the capability
report and leaves the established mapping spelling for options.

### Should `set(key, value)` be a lifecycle action?

The capability report describes `set(key, value)` as an in-memory write.
Lifecycle `set: {key: value}` declares its destinations before execution,
evaluates every value against a single snapshot, and uses those
destinations to track state changes during checks and dry runs.

- **Accept a call with one literal destination (recommended).**
  `set('ready', true)` performs the same single write as
  `set: {ready: true}`.
  - Advantage. The destination remains available for the same checks
    that apply to a mapping. The report can keep a call example.
  - Trade-off. Authors must quote the destination. Two consecutive
    calls see two successive snapshots. Use a single mapping when
    several values must see the same pre-write state.
- **Keep `set` mapping-only.** Show `set: {ready: true}` as its lifecycle
  example in the report.
  - Advantage. The existing snapshot and destination rules need no
    extension.
  - Trade-off. The report uses a different lifecycle notation for this
    capability.
- **Accept a computed destination.** With `key: ready`, allow
  `set(key, true)`.
  - Advantage. An author can select the destination at runtime.
  - Trade-off. Validation and dry runs cannot always identify the write.
    The design would need to say when to discard facts about document
    properties and when to defer checks that depend on them.

The recommended option addresses the report mismatch without weakening
the existing checks. If selected, route the call through the same
lifecycle state-write operation as the one-key mapping. Apply the same
destination restrictions, schema checks, pre-write snapshot, and
`no_error` rule. An expression that produces text resembling `$( … )`
stores text. The authored command-reading form remains available in
`set:` mappings where the event permits it.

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
  to recognize the parsed destination if literal-key calls are approved.
- In the [Claudine capability report](claudine/cli/src/commands/context/effects.rs),
  distinguish signatures with placeholder parameter names from runnable
  author examples. Check every displayed overload for a supported
  lifecycle spelling and parse and type-check a concrete example for
  that overload with the Claudine profile. If the author chooses a
  mapping-only `set`, show and test the mapping as its lifecycle example.
  The report describes capabilities. Permission and event placement still
  determine whether a specific invocation can run.

## Documentation

Update the [Darkmatter lifecycle guide](darkmatter/docs/topics/lifecycle/index.md)
and [Claudine lifecycle guide](claudine/docs/topics/flow-control/lifecycle.md)
with the permitted call sites, examples of each action form, and the
evaluation and quoting rules. Cover any shell and state-write exceptions
selected above. Include a code-based error-handling example for an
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
- Add focused cases for the author rulings. If shell calls are accepted,
  prove that a change after approval cannot alter the command and that
  unavailable reads in an unselected branch are refused before execution.
  If `set` calls are accepted, compare a one-key mapping with a call and
  show the snapshot difference between consecutive calls and a
  multi-key mapping.