---
kind: feature
created: 2026-11-26
status: planned
area: claudine
needs-rulings: false
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-11-30"
review-iterations: 0
depends-on:
    - 2026-11-26-list-documents
related:
    - 2026-11-26-list-documents
    - 2026-11-18-ergonomic-sequences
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
implemented: true
implemented-by: "codex/gpt-6.2-sol"
---

# Markdown sequences are state lists

## The model

There are two kinds of sequence, and they differ in **where the action
lives**:

| | Markdown sequence | YAML sequence (`kind: sequence`) |
| --- | --- | --- |
| The action | The document supplies the compose or inline-compose prompt | Rows can declare `prompt`, `shell`, `side_effect`, `group`, `task`, or `sequence`. Explicit `compose` and `inline-compose` arrive with `2026-11-18-ergonomic-sequences`. |
| What a row supplies | State for one run of the document | State and any action and options for that task |
| Entry points | `claudine sequence fleet.md` or a YAML task that calls the Markdown sequence under the sequence dispatch rules | `claudine sequence run.yaml` or a YAML task that calls another sequence |

A Markdown sequence runs the document once per row. Its `sequence:` provides
state for those runs, and its rows cannot dispatch tasks. Document composition
and lifecycle directives keep their existing behavior, including transclusion
and lifecycle calls. When a YAML task calls a Markdown sequence, the Markdown
document starts with its own frontmatter and receives caller values through the
same schema-driven `isolated` rule as any other called document.
This feature leaves executable YAML row grammar as it is, including current
handling of YAML roots that supply a prompt through their own declarations.

Where a Markdown document gets its states:

- **inline**: `sequence: [ … ]` in its frontmatter
- **data file or selection**: an array at the root, a selection reached with
  `-> offset` or `::operator`, or a supported line-delimited file
- **computed source**: a typed `{{ … }}` expression or an approved `$( … )`
  shell source
- **formal file**: a `kind: list` document, with `template:`, `$state`,
  and `$schema`, defined and rendered by Darkmatter (`2026-11-26-list-documents`)
- **a whole `kind: sequence` file, or an unkinded file with a `sequence:`
  wrapper**: unchanged by this feature; see
  [A Markdown document that names a `kind: sequence` file](#a-markdown-document-that-names-a-kind-sequence-file)

## What is wrong today

- **Markdown rows can carry actions.** A row with `shell:`, `prompt:`,
  `group:`, a nested `sequence:`, … runs that action instead of the body.
  This makes a Markdown document a program with children, against the model,
  and it is documented and tested as supported
  (`claudine/docs/topics/flow-control/sequences.md` → "Steps and tasks").
- **A `kind: sequence` file used as state data is ambiguous.** The repository
  uses one kind for two roles. Some files are programs whose rows carry
  actions (`prompts/complete.yaml`;
  `claudine/docs/research/_provider-tasks.yaml`, whose `template:` gives every
  row `prompt: "{{ research_prompt }}"`). Others are state rosters for a
  Markdown fleet (`claudine/docs/providers.yaml`,
  `claudine/docs/local-runners.yaml`,
  `biscuit-terminal/docs/multiplexers.yaml`,
  `biscuit-terminal/docs/terminal-apps.yaml`,
  `biscuit-tui/docs/style-guide/style-guide.yaml`,
  `darkmatter/docs/research/parsing/parsing-crates.yaml`). A roster is valid
  when a fleet references it and invalid when run directly, and no schema can
  say which role a file is meant for. This feature leaves that ambiguity in
  place (see
  [A Markdown document that names a `kind: sequence` file](#a-markdown-document-that-names-a-kind-sequence-file));
  `kind: list` gives new rosters an unambiguous form.
- **The ergonomic sequence design routes Markdown file sources as calls.**
  `2026-11-18-ergonomic-sequences` treats a Markdown root
  `sequence: <file-ref>` as a child sequence call and allows actions on
  Markdown rows. Its implementation plan holds this work for the
  state-only design. See
  [Required corrections to `2026-11-18-ergonomic-sequences`](#required-corrections-to-2026-11-18-ergonomic-sequences).

## Behavior

### Markdown rows are states only

A Markdown sequence rejects action keys on state rows with
`composition.markdown_row_action`. For example, this document fails at
`shell:` on the second row:

```markdown
---
sequence:
    - name: draft
    - name: test
      shell: just test
---
Work on {{ seq.name }}.
```

```text
error[composition.markdown_row_action]: review.md has a shell action on
sequence row 2 (test). Put the shell action in a YAML sequence and use a
prompt task there to call the Markdown document.
```

Use the shared action-key catalog for `prompt`, `shell`, `side_effect`,
`group`, `task`, and `sequence`, and include `compose` and `inline-compose`
when those actions ship. Presence of an action key is enough to reject a row,
including `shell: null`. Reject action keys in a Markdown state template at
the declaration, including on an empty list. A malformed or disallowed
action value still gets the row-action error because the remedy is to move
the action out of the row.

Existing typed errors still cover task-only options such as `with`, `when`,
`timeout`, and `operation`, retired keys, sequence declarations in the wrong
place, and attempts to author generated fields or runtime roots. `name` is a
state field. Other permitted fields are available as `seq.<key>`. Root
`prompt`, lifecycle events, `loop`, and schema declarations keep their
document-level roles.

Enforce the same rule for inline rows, whole `kind: list` files, data
selections, expressions, and shell results. For a data selection, inspect
the effective row after the offset and operator have run. Keep today's
strictness by source: authored inline and formal lists require string names
or string shorthand, while foreign data retains its existing scalar coercion
and ordinal fallback for nameless objects. Empty lists remain valid and
produce no row executions.

Report all independently known offending keys. Check authored inline
structure before the owner's `initialize`. Check external rows when their
source is available. For an authored list, check keys before evaluating its
template so a forbidden template value cannot hide the row-action error.
Computed rows are checked as soon as they are available. These checks finish
before `start`, provider launch,
or approval of commands in the rows. An approved shell **source** may have
run to produce those rows. A passive check does not run it and defers its row
verdict, as it does for files and values established during execution.

### A Markdown document that uses a `kind: list`

`kind: list`, how a list is rendered into rows (shorthand, template as
default values, generated fields, the passive `$state` check), what its
templates read, and what its `$schema` means are defined by Darkmatter in
`2026-11-26-list-documents`. Claudine renders a list through that one
Darkmatter function, so a Markdown sequence over a list gets exactly the rows
`load_data` returns for it. This spec adds only what is Claudine's:

```yaml
---
# review.md
agent: claude
focus: error handling
sequence: ./tools.yaml          # kind: list
---
Review {{ seq.name }} ({{ seq.binary }}) with a focus on {{ focus }}.
```

- **The outer values** a list's templates and `$schema` read are the Markdown
  document's prepared values, then invocation setters, then its
  `initialize` writes. Row fields shadow those values in templates. The list
  holds no authored frontmatter values of its own and runs no lifecycle.
  This is a read in the Markdown document's scope. If a YAML task called the
  Markdown document, its already-prepared values include the caller inputs
  admitted by the normal `isolated` rule.
- **The list owns its declarations.** A whole `kind: list` file uses its own
  `$state`, `template`, and passive `$schema` requirements. The Markdown
  document's own `$schema` still prepares the document. Its `$state` and
  `template` can appear only beside an inline `sequence: [ … ]`. If you move
  an inline list to a file, move those two declarations with it. Relative
  paths authored inside the moved list resolve from the new declaring file.
- **A whole list file cannot run.** Once the target resolves to
  `kind: list`, attempted dispatch fails with `composition.list_not_runnable`.
  This covers a direct sequence invocation, a YAML root source where the
  grammar admits a reference, and YAML task or group-leg references
  (`sequence`, `prompt`, `task`, `group`, and explicit `compose` or
  `inline-compose` when available). Classify the resolved kind before
  emitting an operation mismatch or task-shape error. The remedy shows
  `sequence: ./list.yaml` inside a Markdown document.
- **Data selections keep their current grammar.** For example,
  `tools.yaml -> list::name(slug)` selects and reshapes the authored
  rows if the list document uses `list:`. It uses the foreign-data rules and
  skips the file's declarations. Use the offset to select a list from a
  mapping before applying an operator. To run a rendered list, name the
  whole file directly. A `sequence:` expression still accepts raw rows and
  reserves generated fields, which are already present in the rendered
  array returned by `load_data`.
- **Run values** such as `seq.run_id`, `seq.previous`, `seq.next`, and
  `seq.outputs` belong to Claudine. Add them after the list is rendered.
  Freeze the row order, identifiers, and template values at preflight as
  today and reuse them on retries and loop passes.

### A Markdown document that names a `kind: sequence` file

A whole-file reference from a Markdown sequence to a `kind: sequence` file,
or to an unkinded file whose rows sit under `sequence:`, keeps exactly
today's behavior. The referenced document supplies its own frontmatter, and
a row's action keys, including those its `template:` supplies, dispatch as
they do now. The state-only row rule and the prompt-source check below do
not apply to this route.

This is deliberate. The research fleets (`claudine/docs/research/**/_fleet.md`)
depend on it: `_provider-tasks.yaml` and `_local-runner-tasks.yaml` give
every row `prompt: "{{ research_prompt }}"`, and that prompt composes the
topic's `_research.md`, whose lifecycle skips fresh results and validates
new ones. The fleets and the rosters they read are being redesigned
separately, and this feature must leave them working as they do today. The
same applies to `biscuit-tui/docs/components/_build.md`, which reads the
unkinded `biscuit-tui/components.yaml`.

An explicit data selection such as `sequence: ./checks.yaml -> sequence` is
not this route. It reads the authored rows as foreign data, and those rows
go through the Markdown row checks.

### A Markdown sequence must have an action

A Markdown sequence must declare a prompt source:

- A non-null document-level `prompt` selects inline composition. Existing
  prompt validation handles empty or wrong-typed declarations. Once
  `2026-07-02-inline-sections` ships, its authored `sections` form can also
  select inline composition under that feature's validation rules.
- Otherwise, the Markdown body or a declared `prologue` or `epilogue` supplies
  the compose prompt. A prologue or epilogue can provide the entire prompt.

Without any of these sources, report
`composition.markdown_sequence_without_action` at the authored `sequence`
key. For example:

```markdown
---
agent: claude
sequence: ./tools.yaml          # kind: list
---
```

```text
error[composition.markdown_sequence_without_action]: fleet.md declares a
sequence with no prompt source. Add a body, prologue, epilogue, or an inline
prompt to run for each row.
```

Check the authored document before its `initialize` or any read of its row
source. Null markers count as absent. A body made of whitespace has no text.
This check also applies when a YAML task calls the Markdown document or the
source is an empty list. A declaration that later yields an empty compose
prompt still reports `dm.compose.empty_body`, and malformed prompt sources
keep their existing typed errors.

The check does not apply when the source is a whole `kind: sequence` file
or an unkinded `sequence:` wrapper, whose rows keep today's dispatch. A
whole-file reference therefore is not judged before `initialize`: Claudine
assumes the exception and confirms it when it reads the file at its usual
time. If the file turns out to be anything else (a `kind: list` or a plain
array), the check runs then and a missing prompt source reports
`composition.markdown_sequence_without_action` through the normal failure
route. Inline, selected, and computed sources are checked before
`initialize`.

### Diagnostic details and timing

Use the existing diagnostic catalog for the following codes. The row number
in human output and `err.detail.row` is one-based. The source location points
to the authored key when available, to its template declaration if supplied
there, or to the source expression or reference when the row has no authored
location. A referenced source error carries both the source and the
Markdown owner's reference so an author can find the value and its use.

| Code | Typed detail |
| --- | --- |
| `composition.markdown_row_action` | `document` and `source` paths, `property` string, `row` number when a row is known, `name` string when available |
| `composition.markdown_sequence_without_action` | `document` path, `property` string (`sequence`) |
| `composition.list_not_runnable` | `source` path of the list, `document` path of the referring document when present, `property` string for the dispatch key when present |

The live run, dry run, and Darkmatter's Markdown language server (DMLS)
use the same codes, detail, and locations for the facts they can observe.
DMLS offers state-field completion on Markdown rows and keeps action
completion on YAML tasks. It checks the new error codes and their typed
fields in lifecycle expressions. Dry run and the editor leave unavailable
values deferred, without simulating shell execution or firing lifecycle
events. Keep Darkmatter's `dm.list.*` failures at the list source and
retain their codes.

Errors proven before entering the root lifecycle fire no events. Row
failures discovered during preflight after `initialize` go through the
existing `blocked`, `failure`, and `finalize` handling. Called scopes keep
their existing failure routing. Document a handler for a reachable case,
such as an expression source that yields a forbidden row action:

```yaml
failure:
    - when: "err.code == 'composition.markdown_row_action'"
      then:
          - warn: "Move {{ err.detail.property }} to a YAML sequence task."
```

## Required corrections to `2026-11-18-ergonomic-sequences`

The ergonomic sequence plan already holds work on sequence planning and
execution. Keep the hold until both list and Markdown-state features land
and the author approves the matching updates to that spec and plan.

- In the document classification and caller-value rules, a Markdown root's
  `sequence: <file-ref>` supplies states, except that a whole
  `kind: sequence` file or unkinded `sequence:` wrapper keeps today's
  behavior. An executable task in a YAML
  sequence can still call a Markdown sequence. Use the ordinary child
  frontmatter and `isolated` rules on that call, including task inputs and
  inherited defaults where supported.
- The per-executable options table applies to YAML sequence tasks, group
  legs, and `kind: task` files. Markdown rows have their own state schema.
  Explicit `compose:` and `inline-compose:` keep their single-document
  restrictions. Generic `prompt:` or an executable `sequence:` can call a
  Markdown sequence where the dispatch rules allow it.
- Extend the classification rules with `kind: list` as a data source and its
  typed error at an executable site. Preserve the difference between a
  whole file and an explicit data selection.

## Scope of the work

- Land `2026-11-26-list-documents` first or in the same change. A list's
  rows sit under `list:`, and `load_data` has no raw-file option (both
  ruled there).
- Give Markdown rows a state-only schema and keep the YAML task grammar
  intact. Use Darkmatter's shared renderer for inline lists and formal
  files. On an executable YAML route, Claudine prepares that program's own
  frontmatter under the normal caller rules before passing its values to
  the row renderer. Keep sequence source selection, task dispatch, and run
  values in Claudine. Reuse parsed files and prepared declarations across
  checks, and regenerate the shipped schemas with
  `just shipped-schemas`.
- Route registered diagnostic details through the run and the passive
  document check. Update DMLS validation and completion using the same
  schema and registered diagnostics. Cover literal file targets using
  the editor's observed files. Computed targets retain the existing
  deferral rules.
- Leave the research fleets, `_provider-tasks.yaml`,
  `_local-runner-tasks.yaml`, the six rosters listed above, and
  `biscuit-tui/components.yaml` unchanged. Their redesign is separate work.
- Move other Markdown sequences with inline row actions to YAML sequences, including
  the executable container example at
  [sequence-containers.md](claudine/docs/examples/sequence-containers.md).
  Update executable fixtures and their tests, including the frozen
  `review-loop.md` prompt, and keep their existing coverage on the route
  that owns the behavior. The parsing research draft
  `darkmatter/docs/research/parsing/_fleet_future.md` sketches future
  syntax. Update its example if it claims the syntax already runs.
- Update the Claudine README, the Sequences and Lifecycle topic pages, the
  CLI reference where dispatch changes, and the Claudine repo and caller
  skills. Link to the Darkmatter list documentation for rendering rules and
  publish the updated caller skill.

## Success criteria

- With the same owner inputs and state declarations, inline and whole
  `kind: list` forms produce the same order, generated row state, provider
  selection, and outputs. Compare the rendered fields with `load_data`
  evaluated with the same inputs. Account for the per-invocation run ID,
  the run-only fields, and authored source positions. Test a YAML caller
  whose ordinary input reaches the Markdown sequence and whose isolated
  input does not, using both row sources.
- A forbidden key on an authored row is reported even when its value is
  null. Cover actions in a template, a referenced row, a selected row, and
  a computed row. Demonstrate that a bad row never starts an action, that a
  passive check defers an unavailable source, and that state-only keys
  still reach `seq`.
- An inline prompt or a prologue-only compose document can run as a
  Markdown sequence. A document with no action source fails before
  `initialize` or row loading for every row source, including an empty
  list. A declared body that renders empty keeps the existing composed
  body error.
- Whole-list dispatch fails with `composition.list_not_runnable` wherever
  the executable grammar admits the file reference. A Markdown document
  can consume that same file. An explicit data selection retains raw-row
  behavior, including when selecting a `sequence:` wrapper.
- Check code, typed detail, and authored locations across the live run,
  dry run, and DMLS where the same facts are available.
- Every research fleet, the style-guide and terminal fleets, and
  `biscuit-tui/docs/components/_build.md` produce the same dry-run plan
  before and after this feature (supply `research_prompt=` where the fleet
  sets it in `initialize`). The existing research parity tests pass
  unchanged.

## Decisions

### Decision 1: a whole `kind: sequence` file keeps today's behavior

Ruled 2026-11-30. A Markdown sequence whose `sequence:` names a whole
`kind: sequence` file, or an unkinded file with a `sequence:` wrapper, runs
exactly as it does today, row actions included. The research fleets depend
on this route, and they and their rosters are being redesigned separately;
until then they must keep working unchanged.

The review had proposed reading such a file as states only (projecting its
rows, or rendering it and stripping its actions, with a
`composition.sequence_actions_ignored` warning), or refusing it. Every one
of those would change what the fleets run, and the refusal would also have
required migrating them and their rosters in this feature. That migration,
and the ruling the review asked for on how to restructure the fleets, are
withdrawn from this feature.
