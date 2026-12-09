---
kind: fix
created: 2026-12-06
status: finalized-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
needs-rulings: false
required-rulings: []
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-06
review-iterations: 4
implemented: true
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

# One rule for the state a parent passes to a child

## The defect

Claudine and Darkmatter currently pass state to local child documents in
different ways.

| How the child is reached | What happens today |
| --- | --- |
| Darkmatter transclusion, such as `::file` or `prologue` | The child keeps its own values and fills gaps from the parent. The parent's schema controls isolation. |
| Claudine sequence call | The parent's live values replace the child's authored values. Both schemas can block inheritance. |
| Claudine `proxy` or `prep` | The target gets the directive's explicit `with:` values. Ordinary live frontmatter stays with the source. |

The repository's parent-to-child design principle and the author's rulings below
set the goal. Use the same precedence and parent-side isolation for local
document calls, including when a sequence's list is moved into its own file.

### Reproduction

Save this as `router.md`.

```markdown
---
agent: codex
model: gpt-6.2-sol
topic: auth
initialize:
    - proxy: "./target.md"
---
```

Save this as `target.md` in the same directory.

```markdown
Review {{ topic }}.
```

Run `claudine compose ./router.md` from that directory. Today the target
receives none of the router's three values. With no other provider selection
available, an interactive run asks for an agent and a headless run fails.
After the fix, the target runs on Codex with `gpt-6.2-sol` and reads
`Review auth.` To reproduce the same input loss with `prep`, give the router
a prompt body and replace `proxy` with `prep`. After the fix the target runs
with those inputs and then returns to the router.

The review router uses this handoff pattern. In the current checkout, its
feature review target declares its own `agent`, `model`, and `yolo`. The
two-file reproduction above tests inheritance independently of those
declarations. [Review router](prompts/review.md) · [Feature review target](prompts/_reviews/feature-review.md)

## The rule

A child starts with its own frontmatter. Apply these inputs from highest to
lowest precedence.

1. **Invocation setters.** Command-line `key=value` and `--set` values
   apply to every document in the invocation, including `prep` targets.
   Provider and model flags that already become invocation setters follow the
   same rule. Flags redirected to sequence defaults remain fallbacks.
2. **Explicit inputs for this call.** Claudine uses the immediate directive's
   or task's `with:` values. Darkmatter continues to use its inclusion
   options, including `set=` and `set.NAME=`.
3. **The child's authored frontmatter.**
4. **The parent's live document state** at the point of the call. This includes
   values the parent authored or inherited, its retained `with:` inputs,
   and runtime `set` writes. The fallback rules below preserve the priority
   of Claudine's `default-values` entries.

If these inputs leave a key unset, apply `default-values` and then schema
defaults. A schema still validates the receiving document under its own rules.
A value inherited from another document can satisfy a required property or
fail its type check.

- **Isolation is decided by the sender.** A top-level key is isolated if any
  schema governing the parent marks it `isolated`. This includes the
  parent's effective document schema layers and Darkmatter's baseline.
  Isolation filters inherited state and inherited fallback entries. An
  invocation setter or an immediate `with:` may supply an isolated key.
  A child's own marker controls what it sends to its children.
- **Merge matching mappings recursively.** Keep the child's authored key
  order at each depth and append inherited-only keys in the parent's order.
  A scalar or list in the child replaces the parent's value. A child-authored
  `null` yields to the parent's value, including within a mapping.
- **Keep explicit input syntax.** A Claudine `with:` entry replaces the
  complete value at its top-level key. Invocation setters retain their
  property-path behavior. Darkmatter's inclusion setters keep their own
  mapping merge and explicit null semantics.
- **Explicit null clears the defined value in Claudine.** For example,
  `with: {agent: null}` masks both an authored and an inherited agent.
  With no higher setter, the normal fallback lookup may then select
  `default-values.agent` or a schema default. The parent value must never
  reappear through the ordinary merge. This preserves sequence fallback
  behavior and the clearing behavior of a lifecycle overlay.
- **Inherited values are resolved data.** The child must never reevaluate
  interpolation or shell command text carried in a value. The existing
  admission rules for lifecycle controls explicitly supplied in `with:`
  still apply. For example, a literal string containing `$( … )` stays
  literal when it arrives in a non-control property.

Darkmatter already uses this precedence for local children. Its existing
inclusion behavior is the compatibility check. HTTP inclusions
continue to receive no ambient parent state, and explicit inclusion options
continue to work as documented. Extending automatic inheritance to HTTP
would expose local values to content fetched from another source. Darkmatter
also keeps its existing local inclusion options and its treatment of
`default-values` in transclusion. [Frontmatter and recursion](darkmatter/docs/topics/frontmatter-recursion.md) · [Inclusion options](darkmatter/docs/transclusion/block-transclusion.md)

### Where inherited file values resolve

An inherited value keeps the context of the file that supplied it, through
any number of calls. A parent in `router/` can set `inputs.spec: ./spec.md`
as an ordinary string. If a child in `tasks/` declares that property as a
file, it reads `router/spec.md`. If the child also authors
`inputs.notes: ./notes.md`, that leaf resolves to `tasks/notes.md`.
A forwarded value stays anchored to its original supplier. A value replaced
by a runtime `set` uses the context of the document that wrote it. A value
already resolved as a file keeps that identity.

Invocation setters keep the launch context. A new relative value written
directly in `with:` uses the file that holds the call. Preserve origins at
the property or leaf that supplied each winning value when a child and a
parent both contribute to a mapping. This also lets a missing inherited file
point back to the author who can fix it. [Existing file-input rules](claudine/docs/topics/flow-control/flow-control-reference.md#relative-files-resolve-from-the-file-that-wrote-them)

### Proxy and prep calls

The target gets a snapshot of the source's live state when the directive
fires. Both an omitted `with:` and `with: {}` use that state. A target that
authors `agent: codex` still wins over a source that authors `agent: claude`.
The source's model can now pass independently of its agent. For example,
a Claude router with `model: opus` can pass that model to a Codex target
that leaves `model` unset. A failover target should author a model for its
own provider, or the router can pass `with: {model: null}` to clear the
document inputs and allow normal model fallback. An invocation model
setter still applies to both providers. [Rate-limit failover](claudine/docs/topics/flow-control/lifecycle.md)

A router can make its values explicit for a particular call.

```yaml
initialize:
    - prep:
          target: "./get-ready.md"
          with:
              agent: "{{ agent }}"
              model: "{{ model }}"
```

The two values above replace the target's authored values unless an invocation
setter supplies the same key. Leaving out `with:` lets the target choose its
own values and inherit only where it leaves a gap.

On `proxy`, the target starts a fresh execution with its own attempt state,
session, prompt, lifecycle stacks, and loop frame. On `prep`, the target
runs to completion and the caller continues with its own state. The target's
runtime writes stay with the target. In both cases the captured inputs are
available to the target's initial read, any reread after `initialize`, and
its retries, resumes, and loop iterations. Passing inputs by itself writes
neither document to disk. Target lookup, cycle detection, hop limits, and
permission checks keep their current behavior. A target resolves its own
permissions and execution context as before.

On a prompt document, `retry.with` remains a one-attempt overlay above
retained inputs and below invocation setters. It goes away with the
attempt and supplies no inherited state. On a sequence or group,
`retry.with` continues to write the container's runtime state for the
retried attempt. Those writes and deliberate runtime `set` actions follow
the ordinary live-state rule. `resume` keeps its existing input rules.
[Retry behavior](claudine/docs/topics/flow-control/flow-control-reference.md#retry-and-resume-in-detail)

### Sequence calls and extracted lists

A called sequence or prompt now keeps an authored value when the caller
holds the same key. A sequence with `rank: 2` that calls
`sequence: ./inspect.yaml` sees `rank: 1` in that child if
`inspect.yaml` authors `rank: 1`. To force `2`, put
`with: {rank: 2}` beside the call. A runtime write by an earlier step updates
what later steps inherit, and a later child keeps its own authored value for
the same key.

If the child declares `$schema: {rank: number(isolated)}` and leaves
`rank` unset, it can read the caller's `rank`. Its own children will
receive no inherited `rank` from it. To protect the original sender's value,
mark `rank` isolated in that sender's schema. To supply a private value to
one call, use that call's `with:`.

Apply the rule to root sequence references, nested referenced or inline
sequences, and prompt calls, including a prompt task that selects a
sequence. An inline list with no document frontmatter and the same
list extracted to a file with no additional state or schema must get the
same inherited values and produce the same results. An inline container's
own schema applies to state it sends to its children. A whole referenced
document uses the schema that governs that document when it sends state.
A list document or selected data rows keep their existing interpretation.
Relative paths written directly in extracted rows follow the same
document-relative resolution rules used everywhere (Markdown and YAML alike):
an explicit relative path (`./`, `../`) resolves only from the directory of
the document that wrote it, while inherited values keep their original
supplier's directory. If an extracted sequence row should not be pinned to
its own file's directory, use an implicit relative path or a
repository-rooted prefix (`^` or `&`).

Step metadata, sequence declarations and the `seq`, `group`, and `loop`
bindings belong to the sequence plan or execution context, where they are
already modeled separately. Carry those bindings only where their existing
scope permits. Do not filter ordinary document properties by spelling.
For example, an ordinary Markdown property called `index` can pass unless
the sender's schema isolates it. Keep sequence task syntax and its reserved
input names. An actual document control, such as `loop:` or a formal
sequence's `sequence:` declaration, stays with its document through its
schema's isolation.

### Chains and run controls

`a.md` authors `topic: auth` and proxies to `b.md`, which proxies to
`c.md`. With no competing value, `c.md` reads `auth`. If either sender's
schema isolates `topic`, it does not cross that sender's call. If `b.md`
authors its own topic, that is what it sends.

A first-hop `with: {agent: codex}` is explicit for `b.md`. If `b.md`
calls `c.md` without a `with:`, then `c.md` receives `codex` as
inherited state and can choose its own agent. The same applies to
`with.model`. Only an invocation setter or a new call-site input can
give that value the highest applicable priority again.

Claudine's shared schema isolates `yolo`, `timeout`, `mode`, `verbosity`,
lifecycle events, and other run controls. A router that wants a target to
use `yolo: true` can name it explicitly in `with:`, or the target can
author it. An invocation-level option keeps its established scope,
including command-line approval policy. Audit routing prompts that assume
the source's frontmatter enables a target's permissions, and make any
intended target control explicit. [Isolated run controls](claudine/docs/topics/schemas.md#keys-a-child-never-inherits-isolated)

## Fallbacks and provider selection

A provider or model flag supplied to a data sequence, such as
`claudine sequence ./jobs.yaml --codex -m gpt-6.2-sol`, still updates that
sequence's `default-values`. It remains a fallback when the sequence calls
a prompt or hands off through `proxy` or `prep`. A flag already projected
by the invocation must never be projected again merely because a later
target has a different document type. A command-line setter such as
`model=gpt-6.2-sol` stays an invocation setter.

For Claudine calls, carry eligible fallback entries separately from live
state. Apply a call's own `default-values` where the call syntax allows
it, then the parent's nearest declared defaults before more distant
ones, then the target's document-local defaults, then schema defaults.
A null entry in a fallback declaration supplies no fallback. The
`default-values` declaration itself is isolated. Filter incoming
fallback entries by the parent schema for the entry's key. A target
that declares the same key as isolated can use the entry and then blocks
it on its own outbound call.

A value that the parent got only from `default-values` keeps fallback
priority when passed by Claudine. A matching value authored by the parent
or written later by `set` counts as live state. Keep track of the source
that actually won, since comparing two equal values cannot distinguish
those cases. A target's own defaults become its nearest declared defaults
for the children it calls.

> **Review note.** The previous sequence-container handoff preferred a
> target's local fallback over the source's fallback, while ordinary
> task preparation tried incoming defaults first. Use the documented task
> order for all Claudine calls. A handoff target that must keep a value can
> author the actual key, and a router can narrow the defaults it sends
> by scoping where it declares them. Existing behavior in Darkmatter
> transclusion keeps the value the parent took and does not pass along the
> fallback declaration. [Sequence task inputs](claudine/docs/topics/flow-control/sequences.md#task-inputs-with) · [Darkmatter fallback inputs](darkmatter/docs/topics/frontmatter-recursion.md#fallback-values-with_data_defaults)

Claudine's separate model selection still considers provider-specific and
generic environment values, and configured provider defaults, in their
existing order. When choosing the frontmatter inputs to that selection,
use the same priority as for every other property. An invocation model
setter outranks `with.model`, including `with: {model: null}`. An
immediate `with.model` without an invocation model remains explicit for
that target only. On the next call the forwarded value is ordinary
inherited state and competes at the effective document tier.

> **Review note.** The documented sequence behavior lets `with.model`
> override or clear a command-line model for a task. The new invocation
> precedence deliberately replaces that behavior. To keep different
> models on individual tasks, omit the invocation model setter and
> place the model on the owning document or the individual task. A data
> sequence's `--model` flag remains available when a fallback is wanted.
> [Current model resolution](claudine/docs/topics/composition.md#model-resolution)

## Implementation boundaries

Claudine needs one library entry point to build a child's inputs. Give
it the sender's snapshot and schema isolation, the call's explicit
inputs, any eligible fallbacks, and the original invocation inputs.
Return input layers that retain priority, the source of each value,
and its file-resolution context. Pass inherited state below the target's
frontmatter through the shared merge that Darkmatter already uses.
Let the regular child preparation apply and validate those layers so
the child keeps its own authored source for diagnostics.

Use the common input construction for the root and task sequence paths,
including inline containers, and for all lifecycle handoffs. In
Claudine, [`called_layers`](claudine/lib/src/composition/sequence/caller_values.rs)
builds sequence inputs today. The CLI's
[`CliPrepRunner::run`](claudine/cli/src/commands/prep_target.rs) launches
the returning call, and Claudine's
[`commit_proxy`](claudine/lib/src/composition/coordinator/commit.rs) resolves
and admits the handoff. Capture the source at directive dispatch and
carry the resulting inputs across the handoff. Keep target loading and
validation in the existing preparation path. The library's
[`PrepCall`](claudine/lib/src/composition/lifecycle/prep.rs) and
[`ProxyHandoff`](claudine/lib/src/composition/coordinator/handoff.rs) are
the handoff records that must carry these inputs. Cover composition
setup, provider execution, document loops, and sequence root and task
producers. Retain the existing redaction of explicit inputs and apply
it to inherited values and fallbacks in debug output.

Reuse the parent-side schema authority that already prepared or will
prepare the sender. Where a sequence scope has no prepared document, use
its own inline declaration and the applicable baseline. Preserve
isolation supplied by registered whole-YAML contracts as well as
Markdown schema layers. Avoid rediscovering a schema or capturing a new
invocation context at each call when those facts are already available.
Share snapshots across rereads where possible. No standalone performance
spike is required for this fix.

Preflight and passive sequence previews must construct the same effective
inputs as execution for values known at check time. Provider and model
predictions, required input collection, schema validation, shell approval,
and reference checks all read that view. When a runtime write or a late
`with:` expression is unknown, preserve the existing defer-and-recheck
behavior. A passive `--dry-run` still fires no lifecycle event and follows
no lifecycle handoff. A rejected call must keep its existing registered
error code, typed details, and diagnostic location. Existing error handlers
must still be able to match `err.code` without inspecting message text.

### Documentation and migration

- Update the Claudine [flow-control guide](claudine/docs/topics/flow-control/flow-control.md)
  and [reference](claudine/docs/topics/flow-control/flow-control-reference.md)
  with an inherited value, a child-authored override, an explicit input,
  and a chained handoff. Explain `retry.with` separately.
- Update the Claudine [sequence guide](claudine/docs/topics/flow-control/sequences.md),
  [CLI reference](claudine/docs/cli/sequence.md),
  [model resolution](claudine/docs/topics/composition.md),
  [schemas](claudine/docs/topics/schemas.md), and
  [frontmatter properties](claudine/docs/topics/frontmatter-properties.md)
  where they describe precedence, isolation, file origins, or defaults.
  Put the precedence diagram in the flow-control reference and link to it
  from the sequence guide.
- Update the Claudine overview, affected repo skills and published caller
  skills. Compose and install the caller skills with the area's
  `just publish-skills`. Link the shared local rule from
  [Darkmatter's recursion guide](darkmatter/docs/topics/frontmatter-recursion.md)
  so readers can find the Claudine examples. Keep the repository
  design principle in [CLAUDE.md](CLAUDE.md) consistent with the final ruling.
- Audit the shipped prompts and sequences for values that depended on
  inherited state winning, child-side isolation, an empty downstream
  handoff, or the old model or fallback precedence. Check provider
  failover targets for a model inherited from the old provider. Move
  isolation to the owning sender when appropriate, or use an explicit call input
  when one call needs a different value. Use named fixture copies for
  behavior tests under the repository's existing prompt-test rules.

## Acceptance criteria

1. The router example runs with the inherited provider, model, and topic.
   Exercise the initialization and terminal dispatch paths, document loops,
   sequence root and task handoffs, and returning `prep` calls. Check that
   an omitted and empty `with:` agree and that a `prep` target's changes
   stay inside the target.
2. At each call type, a child-authored value wins, a child-authored null
   falls through to the parent, and nested mappings merge in child-first
   order. Lists are replaced whole. An explicit `with:` replaces a whole
   top-level value and an invocation setter overrides it. An explicit
   null masks the parent's value while leaving fallback lookup available.
3. A parent marker from a baseline, registered schema, or document
   declaration blocks state and fallback entries. A child-only marker
   accepts incoming values and blocks them on the next call. Explicit
   inputs can still supply the key. Generated metadata stays in its
   execution scope and an ordinary same-named property inherits.
4. In a mixed three-document chain, earlier non-isolated state reaches the
   last target at inherited priority. An intervening runtime `set`
   supplies its new value and source context. A first-hop `with:`
   loses to the last document's own value unless the middle document
   explicitly passes the value again.
5. Use distinct files with the same name in each directory to verify the
   original file origin after one and two calls. In one merged mapping,
   verify both the inherited leaf and the child-authored leaf. Include
   an inherited string containing interpolation and shell syntax and
   verify it stays literal.
6. The target's initial and refreshed reads use the same captured
   inherited inputs through retries, resumes, and loop iterations, and
   input passing leaves file bytes untouched. A prompt's attempt-local
   `retry.with` does not supply the next document. A container's
   `retry.with` continues to supply ordinary runtime state.
7. A fallback survives a handoff without becoming a stronger input.
   Contrast a parent that took a fallback with a parent that authored
   or later set the same value. Check scoped fallback order, a data
   sequence's redirected agent and model flags, a cross-provider
   handoff that selects the target's authored model, an invocation setter
   that wins over `with.model`, and the selected provider and model at
   actual launch as well as in the sequence preview.
8. The same inline and extracted list uses the same effective state,
   provider decisions, and task results. Cover a root reference and a
   nested call. Verify that explicit relative paths (`./`, `../`) written
   directly in extracted rows resolve only from the extracted document's
   own directory, while inherited values keep their original supplier's
   directory.
9. The preview, preflight, and execution agree on known child inputs.
   Cover an inherited required value, a supplied value that fails
   validation, and competing branches that point to different files or
   commands. The chosen branch is checked with its own source locations,
   and values made available by a later runtime write are checked at
   execution. Passive dry runs continue to skip lifecycle transitions.
10. Run the relevant Claudine and Darkmatter test suites. Update existing
    assertions for intentionally changed behavior, including sequence
    precedence, child-side isolation, and downstream proxy inheritance.
    Existing Darkmatter transclusion fixtures continue to pass. Keep
    terminal-backed tests in the existing level-two suite and use the
    focus-safe harness. Verify the updated docs and migrated prompts
    against the final behavior.
11. One library entry point builds a child's inputs, and sequence
    calls, every `proxy` producer, and `prep` use it. Outside it, no
    call site merges inherited or `with:` values into a child, keeps a
    list of keys to exclude, reads the child's schema to decide
    isolation, or treats a named key specially. The provider and model
    handling in `CliPrepRunner::run` that clears inherited flags when
    `with:` names `agent` or `model` is replaced by the shared layers.
    The parent-under-child merge is Darkmatter's; Claudine holds no
    second implementation of it.

## Rulings

The author made these rulings on 2026-12-06.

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
5. Path resolution works the same everywhere, whether in Markdown or YAML.
   An explicit relative path (`./`, `../`) resolves from only one place —
   the directory of the document that wrote it (unlike an implicit relative
   path, it is not a multi-path resolver). Moving sequence rows into another
   directory does not change that rule; explicit relative paths written in
   the moved rows resolve from the new file's directory, while inherited
   values keep their original supplier's directory. To avoid pinning a
   reference to the extracted file's directory, use an implicit relative
   path or a repository-rooted prefix (`^` or `&`). [Existing sequence path rules](claudine/docs/topics/flow-control/sequences.md#source-grammar)