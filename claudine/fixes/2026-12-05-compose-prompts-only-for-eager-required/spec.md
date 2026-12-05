---
kind: fix
created: 2026-12-05
status: human-in-the-loop
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
- claudine
- claudine-cli
needs-rulings: true
required-rulings:
- Decide how sequence and group documents without a prompt enforce non-eager requirements.
- Decide how md schema validate exposes Claudine's completion analysis.
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-05"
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

# Claudine prompt launch collects only required eager properties

## The defect

`claudine compose` asks the caller for a missing `required` property even
when the schema omits `eager`. In a non-interactive run it fails with
`MissingProperties`. The same declaration under `claudine inline-compose`
allows the run to start and requires the property at completion. Both modes
already have a completion check.

`required` governs presence at completion. `eager` makes a required property
due at launch and controls early resolution for types such as `file`. Both
modes still validate the type of a value supplied at launch. This fix brings
`compose` into line with that distinction and migrates shipped prompts that
depend on collecting inputs up front.
[Claudine composition contract](claudine/docs/topics/composition.md#interactive-mode)

### Reproduction

Save a Markdown document as `prompt.md` with the following frontmatter and a
non-empty body. Use a configured provider.

```yaml
$schema:
    revision: string(required)
start:
    - set:
          revision: "ready"
```

```sh
claudine compose --dry-run ./prompt.md
claudine compose ./prompt.md
```

Today the dry run reports `revision` as a missing input. A real run tries to
collect it or refuses with `MissingProperties`. After the fix, the dry run
finds a writer before completion, and the real run can pass once `start`
has supplied the value.

The original example was `prompts/open-rulings.md`. Its `open-rulings`
property now stays optional. The prompt observes that value in `success`,
which runs after the completion check.

### Where the routes diverge today

In the `claudine` library, [`launch_phase_for_mode`](claudine/lib/src/composition/schema/mod.rs)
selects the schema view for launch. Only inline composition uses the launch
view, which defers the presence of non-eager requirements. Preparation and
error translation repeat that distinction. In `claudine-cli`,
[`prompt_inputs`](claudine/cli/src/commands/document_check/inputs.rs) reports
missing inputs for the dry run using the selected mode. Give these paths
one source of launch timing so that reading, collecting, and reporting a
prompt's inputs agree.

## Launch and completion

The author settled the behavior for agent prompts on 2026-12-05. A property
that is both required and eager can be collected when it is absent and the
caller can be asked. If collection is unavailable, the existing
missing-input error applies. The existing exemptions for generated
properties and defaults still apply.

| Declaration | Launch in either prompt mode | Completion in either prompt mode |
|---|---|---|
| `eager`, optional | Validate and resolve a supplied value. Allow absence. | Validate the property if present. |
| `required; eager` | Validate a supplied value. Collect an absent value from the caller, or report the existing missing-input error. | Require a value of the declared type. |
| `required`, non-eager | Validate a supplied value. Defer absence without collection. The early check below can refuse a proven failure in `compose`. | Require a value of the declared type. |
| `generated; required` | Keep the existing launch exemption. | Require a value of the declared type. |
| `default(...)` | Apply the declared default under the existing rules. | Judge the resulting property using its declared constraints. |

Use the existing SimplifiedSchema launch projection and retain the full
completion contract. Preserve union alternatives, nested property
validation, and requirements inherited only from a baseline or trigger.
A missing nested field within a supplied object is governed by the
launch schema for that field. Interactive collection still operates on
top-level properties. Raw JSON Schema keeps its existing launch checks.

### A document can leave a placeholder for a later value

A top-level required property whose winning value comes from the
document's own frontmatter can use `null` as a launch placeholder when
its type requires a non-null value. This includes a literal `null` and
a document-authored expression that resolves to it.

```yaml
$schema:
    owner: string(required)
owner: "{{ spec ? frontmatter(spec, 'owner') : null }}"
```

Apply normal defaults first. In the launch view, treat a remaining
placeholder as absent, so an eager property can be collected and a
non-eager property can be deferred. The completion check still requires
a string. The classification must follow the winning value's recorded
origin. A caller's `null` from a setter, inherited state, or an explicit
`with` retains normal type checking. A schema that accepts `null`, such as
`unknown(required)`, already has a valid value. Keep that value. For root
unions, respect every still-possible alternative and preserve a null that
can satisfy an applicable arm.

> **Reader's note.** Launch placeholders intentionally change Claudine's
> handling of explicit document-authored `null` for a required non-null
> type. The distinction lets authors express a value that lifecycle code
> may fill while still catching a caller who supplied an invalid value.
> The general SimplifiedSchema contract continues to treat a written
> `null` as a supplied value. The launch exception uses structured value
> origins and validation results so diagnostic wording can change safely.
> [SimplifiedSchema presence and null rules](simplified-schema/docs/topics/validation.md#missing-keys-null-and-required)

### When the property is needed

The completion check runs on a successful provider result before
`success` fires. A property that fails this check routes to `failure` with
`output/invalid-value` and enters the existing recovery flow.

```mermaid
flowchart LR
    Init["initialize and stabilized read"] --> Launch["Validate launch inputs"]
    Launch --> Prompt["Compose prompt"]
    Prompt --> Start["start"]
    Start --> Agent["Run agent"]
    Agent -->|compose| Verdict["Check completion"]
    Agent -->|inline-compose| Closure["Accept and merge agent edits"]
    Closure --> Verdict
    Verdict -->|pass| Success["success"]
    Verdict -->|fail| Failure["failure"]
```

- For `compose`, the check sees live effective frontmatter. A `set` in
  `start`, or a supported frontmatter action that updates the active
  document's live state, can satisfy it. An agent's disk edit alone becomes
  available only at a later read.
- For `inline-compose`, the check also sees the agent's accepted edits to the
  document, under the existing inline ownership and closure rules.
- A value the current prompt body needs must exist when the body is composed.
  For example, use a fallback in the body if `start` will set `ticket`.
  Mark a required caller input `eager` or supply it in `initialize` if the
  prompt needs the actual value. Shell placeholders and other consumers
  with their own input checks continue to enforce their existing timing.

  ```markdown
  Ticket: {{ ticket || '(pending)' }}
  ```
- A write from `success` or `finalize` arrives after the current check. A
  write from `blocked` cannot repair the blocked attempt. A later retry or
  resume can use values available at its fresh read under the existing
  recovery rules.

[Completion and lifecycle behavior](claudine/docs/topics/composition.md#completion-verdict)
[Retry and resume behavior](claudine/docs/topics/flow-control/flow-control-reference.md#what-survives-a-retry-or-resume)

## Early detection of completion failures

### What counts as proof

Analyze only top-level, non-eager, required properties of an agent prompt.
Account for values supplied by a known runtime producer, such as an inline
closure stamp. Preserve the existing launch exemption for `generated`
properties when the analysis has no information about their producer.
Reuse the effective schema, parsed lifecycle actions, and known inputs from
the current preparation. A diagnostic about a property in a union must be
supported by every still-viable alternative. When a branch, value, or target
is unresolved, carry that uncertainty forward. The analysis consumes facts
already available to the caller. It runs no actions, expressions, commands,
or extra reads to prove a failure. Merge summaries of possible writes where
branches join so nested conditions do not multiply the number of paths to
check.

| What the available facts establish | Result for `compose` |
|---|---|
| A valid value or applied default will reach completion, with no possible later removal or invalid replacement. | Continue. |
| A reachable write can supply a valid value before completion on every path that reaches the check. No later write can invalidate it. | Continue. |
| A write, a conditional branch, a pending input, or an unevaluated expression could change the answer. | Warn when the property may still be missing or invalid at completion. |
| The property is absent, no reachable write could supply it, and there is enough information about the invocation and control flow to rule out a successful outcome. | Report an error and refuse before the provider starts. |

Count `set` and the supported mutations of the active document's frontmatter,
including merge, append, prepend, increment, and decrement. A delete or an
overwrite can invalidate a value that was valid earlier. Follow action order
and branches. Use known targets and keys, including overlap between a nested
`set` path and its top-level property. When a dynamic target or key could
write the property, keep the result uncertain. Reuse Darkmatter's existing
inventory of lifecycle file writes where it supplies these facts.
[Darkmatter lifecycle write inventory](darkmatter/lib/src/lifecycle/created_files.rs)

Run the decisive live check after the initial `initialize` settles and after
applicable caller inputs are folded in. Respect `skip`, `proxy`, and any
other control action that can bypass this document's completion. In
particular, a reachable `start` handoff or a recovery path that could supply
the property or replace the document prevents early refusal. For example,
a `failure` action can persist the missing property and then request a
`retry`, which rereads it. A `prep` target can affect a file that the caller
will read later, but its in-memory values do not flow back to its caller.
Honor a route's actual read order. A write only counts if the check can
observe it. On re-entry use the effective values and remaining recovery
options for that attempt.
[Claudine flow-control behavior](claudine/docs/topics/flow-control/flow-control.md)

### Inline prompt warnings

An inline agent can edit its document. Missing completion properties alone
never trigger an early refusal in that mode. For a property that could still
be missing or invalid, emit a warning unless the authored `prompt` text
contains the exact property name as a token. The token includes the whole
name, including hyphens and underscores. For example, mentioning
`release-id` does not mention `id`, and `provide` does not mention `id`.
This is a hint based on what the author asked the agent to do. It has no
effect on completion. Unavailable prompt text cannot establish a mention.

```yaml
$schema:
    summary: string(required)
    score: number(required)
prompt: "Review the page and set `summary` in its frontmatter."
```

This emits a warning for `score`. The completion check still requires both
values.

### Where to apply the check

- Apply common prompt launch rules to direct composition, sequence prompt
  tasks including explicit inline tasks, sequence steps that send the root
  body, and the independently launched prompt targets of `proxy` and
  `prep`. Use the target's actual mode and effective lifecycle. For a
  sequence body step, the container's hooks run at container scope. Use
  values carried into the step and exclude the hooks that are masked for the
  body run.
- Keep the sequence-wide check before the first task. Refuse there only if
  a prompt will run and the available facts prove its failure even after
  allowing for earlier steps and enclosing hooks. For example, an earlier
  task may publish a value, or a task guard may skip the step. Recheck at the
  task's existing admission point with actual inputs, after its guard selects
  it. Apply the same rule to parallel groups without attributing possible
  writes from one parallel leg to another. Follow the existing blocked and
  task-failure routing for the point at which the check refuses.
- Use the same analysis in `claudine … --dry-run`. A finding about eventual
  completion is the only schema presence report for a deferred property.
  The dry run can also report an earlier use that needs the value, such as a
  shell placeholder or a task selector. Follow the existing dry-run exit
  codes of 0 for clean, 1 for warnings, and 2 for errors. Continue checking
  the rest of the document.
- The Darkmatter language server (DMLS) applies the same analysis to Markdown
  identified by the registered Claudine host as a runnable prompt. An editor
  opening a prompt without an invocation cannot assume that caller values
  will be absent. A requirement that a caller could supply is therefore
  advisory in that view. Use the selected host's schema and lifecycle
  metadata with a shared passive analysis in the Darkmatter library.
  Claudine supplies the invocation facts. Omit the generic schema finding
  for a deferred absence, including when the analysis finds the property
  can be satisfied and emits no diagnostic. Ordinary Markdown, YAML data,
  and other registered hosts use their existing validation paths. The
  command-line Darkmatter validation view is an open question below.
- Preserve the shared parent-to-child state rules, precedence, and
  `isolated` behavior. Inline and referenced sequences receive the same
  effective input layers. A referenced container and a transcluded fragment
  do not acquire a provider completion check just because they share a
  preparation function with a prompt.

### Diagnostic contract

Register `output/required-property` for the early completion check. Use
typed detail for `property`, `problem` (`missing` or `invalid`), and
`certainty` (`certain` or `possible`). Point to the authored declaration
using the existing location conventions. Use the registered
classification and message template in the CLI report and DMLS. A live
refusal uses the same code and detail in the lifecycle handler that owns that
refusal. For example, a document's `blocked` stack can match
`err.code == 'output/required-property'` and name
`err.detail.property`. A failed provider completion check continues to
report `output/invalid-value` in `failure`. Include both examples in the
docs and test code completion and detail validation in DMLS.

## Migrate shipped prompts with the launch change

Keep the following migration in the same change as the launch rule. The
inventory is based on reading the files. Rescan `prompts/`,
`claudine/prompts/`, and `darkmatter/prompts/` for affected Claudine entry
points and check the declarations against their actual uses.

| File under `prompts/` | Inputs to mark `eager` |
|---|---|
| `_add/add-context-variables.md`, `_add/add-expressions.md` | `requirements` |
| `_pr/dirty.md` | `uncommitted`, `base`, `report` |
| `_pr/open.md` | `base`, `branch`, `report` |
| `_pr/push.md`, `_pr/diagnose.md`, `_pr/fix.md`, `_pr/triage.md` | `base`, `report` |
| `_reviews/human-rulings.md` | `review`, `spec` |
| `_implement/implement-suggestions.md` | `spec` |
| `clarify.md` | `design`, within the design-file arm of the schema |

`_pr/dirty.md` must obtain an explicit `commit` or `abort` answer before
`start` can stage changes and hand off to the commit prompt. Test both
answers and an unattended invocation with no answer using a frozen local
fixture and a record of attempted actions.

`_pr/_facts.md` is a fragment included by the PR prompts. Its enclosing
stage supplies `base`. Keep the fragment's declaration and check that
its include still sees the supplied value. For the PR report inputs, keep
each existing type and verify that any `file` marked `eager` already exists
at that stage. The PR router creates the report before handing off.

Keep the current declarations for values the prompt already supplies.
These include `commit.md` (`agent`), `_docs.md` (`docs-root` and `spec`),
`plan.md` (`plan`, which names an output that may not exist yet),
`_implement/implement-plan.md` (`phase` and `total-phases`),
`_implement/implement-review-findings-plan.md` (`iteration` and `phase`),
`_implement/review-findings-plan.md` (`iteration`), and
`_implement/implement-suggestions.md` (`iteration`). Check these against
the real value and file timing as part of the migration.

> **Reader's note.** Adding `eager` to a `file` can require an existing
> target at launch. Change a declaration only after checking both where the
> path comes from and when the file exists. Preserve the existing read-time
> contract for partials such as `_pr/_facts.md`.

Shipped prompt tests are opt-in. Use frozen fixtures for runtime behavior
that CI needs to cover.

## Open Questions

### When are required properties due for a sequence or group with no prompt?

Referenced sequence and group documents can use required frontmatter to
render their task lists or pass values to children. They currently validate
it when preparing the container and have no provider completion check of
their own. Some checks share preparation with prompt documents. For example,
a `kind: sequence` document may declare `target: string(required)` for
its task list while a sequence body step may declare the same property
for a provider run. The implementation needs an explicit rule for the
container's own check.

1. **Recommended — keep the container's current input contract.** A
   container that uses `target` to build its task list still requires it
   during container preparation. A body step that invokes a provider uses
   the phased prompt contract. Apply the rule by use, so the same container
   behaves identically inline and when referenced. This preserves the
   validation boundary for lists and child inputs. It requires the shared
   preparation path to distinguish a container input from a provider prompt.
2. **Extend phased requirements to containers.** A container can defer
   `target` and let a child supply it before the container finishes. This
   gives requirements the same completion timing for both kinds of run.
   It requires a new container completion check and decisions about which
   child writes reach it, how parallel groups contribute, and which inputs
   must still be available when building the task list.

### How should `md schema validate` expose Claudine's completion analysis?

The command currently checks the supplied frontmatter as it stands. For a
Claudine prompt whose `start` sets `ticket: string(required)`, the
ordinary schema check can fail on an absent `ticket` even though the
prompt will satisfy it during the run. Swapping the command's default
view would change what existing scripts learn from its result.
This question concerns `md schema validate`. `md compose` uses its own
rendering contract.

1. **Recommended — offer an explicit Claudine run view.** Keep
   `md schema validate ./prompt.md` as an authored-state check. Add an
   opt-in view for a recognized Claudine prompt that uses the shared
   analysis and reports `ticket` as satisfiable in the example. This
   makes the checker useful for planning a run and keeps current script
   results stable. It adds an option and requires documenting which facts
   this view can know. `claudine compose --dry-run` remains the command
   that has the full Claudine invocation context.
2. **Use the host's run view by default for Claudine prompts.** The
   existing command would pass the example after selecting the Claudine
   host. This makes the editor and CLI agree more often with a run. Scripts
   relying on strict authored presence would see different results for
   those files and would need a documented way to request the current
   view.

## Documentation and verification

Update Claudine's README overview, composition topic, sequence and dry-run
references, repo skill, and caller skill. Publish the caller skill using
`just publish-skills` in `claudine/`. Update the affected Darkmatter CLI
and DMLS validation docs with the settled command-line view. Explain input
timing, the launch placeholder, diagnostics and handling examples, and
where a container's contract applies. Correct comments in the shared launch
validation paths that currently say only inline composition defers presence.

Add regression coverage at the shared analysis and its entry points.

- In both modes, verify eager input handling, a deferred value supplied by
  `start` where that stack runs, and the completion failure for a conditional
  writer that did not run. Exercise a real prompt session with a fake
  provider and no terminal focus changes.
- Verify that a proven missing value stops `compose` before the provider,
  with its registered code and detail. Cover both a missing producer and
  possible recovery, and show that a pre-launch skip or handoff still works.
  Cover a valid value overwritten or deleted, a reachable same-document
  mutation, and an unresolved destination.
- Verify that a prompt built before `start` renders its fallback and
  completion sees the value set later. Cover literal and expression-produced
  document placeholders, caller-supplied null, nullable required types,
  defaults, generated properties, schema unions, and raw JSON Schema.
- Cover a later sequence task whose input arrives from an earlier step,
  a skipped task, a prompt failure provable before the first step, root
  body steps, and `proxy` and `prep` prompt targets. Check parity for
  inline and referenced sequences after the container rule is settled.
- Verify inline warnings for a name omitted from the prompt and a name that
  occurs only within a different token. Verify that an exact mention
  suppresses the warning and that a missing result still fails completion.
- Exercise each report surface with representative findings and source
  positions, including a caller-supplied value and a report with no generic
  missing-input duplicate. Cover the remaining proof cases in shared tests
  instead of repeating the full matrix through every command.
