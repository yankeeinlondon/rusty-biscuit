---
kind: feature
created: 2026-11-26
status: human-in-the-loop
area: claudine
needs-rulings: true
required-rulings:
    - >-
      What should `sequence: ./checks.yaml` do when `checks.yaml` is a runnable
      `kind: sequence` file? Project its state before rendering and report
      discarded controls (recommended), render all declarations before stripping
      controls, or require an explicit state source?
    - >-
      Should `_fleet.yaml` preserve flat per-row results through direct prompt
      tasks checked against the canonical rosters (recommended), or use a shared
      nested program and return one nested result array?
    - >-
      Which row property should the Darkmatter list-document prerequisite expose
      for the migrated rosters, `list:` (recommended) or `sequence:`?
    - >-
      Should the Darkmatter list-document prerequisite expose
      `load_data(file, null, { raw: true })` to read the original mapping
      (recommended), or expose only rendered rows through `load_data`?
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
- **whole `kind: sequence` file**: compatibility behavior is pending the
  [ruling on runnable YAML files used as state](#what-should-a-markdown-sequence-read-from-a-runnable-yaml-sequence)

For a Markdown state source, a mapping with only an unkinded `sequence:`
wrapper must declare its intent. Use `sequence: ./roster.yaml -> sequence`
to select its raw rows, or convert the file to `kind: list` to keep list
declarations. If a whole-file reference reaches such a mapping, the
existing typed source-shape diagnostic shows both forms. This keeps a
missing `kind` from silently selecting the runnable-sequence compatibility
route.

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
  say which role a file is meant for.
- **Rosters and executable sequences need different ownership.** Today a
  whole referenced sequence supplies its own frontmatter. The research
  coordinators use `initialize: [{ set: { research_prompt: … } }]` so the
  shared executable roster can resolve the per-topic prompt. A state roster
  should read the prepared state of the Markdown document that uses it.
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
# _fleet.md
agent: claude
research_prompt: "@claudine/docs/research/hooks/_research.md"
sequence: ./providers.yaml      # kind: list
---
Research {{ seq.name }} ({{ seq.binary }}) using {{ research_prompt }}.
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
  `providers.yaml -> list::name(slug)` selects and reshapes the authored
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

A whole-file reference from Markdown cannot start the YAML program. The
author still needs to choose how much of the runnable file to read as data.
See [the compatibility question](#what-should-a-markdown-sequence-read-from-a-runnable-yaml-sequence).

If the chosen design projects state from a runnable file, keep every row in
order and remove its action keys and task options while retaining `name`.
Neither the discarded actions nor the YAML program's lifecycle can run.
Emit one `composition.sequence_actions_ignored` warning per Markdown owner
and reference when controls are discarded. Include the keys and their
authored sources in typed detail. For example:

```text
warning[composition.sequence_actions_ignored]: fleet.md reads states from
provider-tasks.yaml and drops the prompt action supplied by its template.
Use kind: list for a state-only roster.
```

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
sequence: ./providers.yaml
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
keep their existing typed errors. A structural refusal stops before reading
a referenced YAML file, so it does not produce a warning about controls in
that file.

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
| `composition.sequence_actions_ignored` (if the compatibility projection ships) | `document` and `source` paths and `ignored` records with `property` string, `origin` enum (`row`, `template`, `root`), and `rows` array of one-based positions, empty for root controls |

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

The compatibility warning appears in diagnostic output without changing
the result or replacing the failure that `err` describes. Its structured
detail belongs to the diagnostic report.

## Required corrections to `2026-11-18-ergonomic-sequences`

The ergonomic sequence plan already holds work on sequence planning and
execution. Keep the hold until both list and Markdown-state features land
and the author approves the matching updates to that spec and plan.

- In the document classification and caller-value rules, a Markdown root's
  `sequence: <file-ref>` supplies states. An executable task in a YAML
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

- Land `2026-11-26-list-documents` first or in the same change. Use the row
  property and raw-data option that its author approves. The examples here
  assume its recommended `list:` and `raw: true` spellings. Coordinate the
  registered `kind: sequence` rendering contract with the ruling below.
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
- Migrate the six state rosters listed above to `kind: list`. In the same
  change, update readers that expect the old top-level `sequence:` key,
  including the Claudine catalog generator, corpus fixtures, and roster
  parity tests. Raw roster readers that need every entry should continue
  reading authored rows, including entries marked `skip_research`. Treat
  the envelope change as distinct from row filtering. Migrate the unkinded
  roster `biscuit-tui/components.yaml` and verify the component build
  document still sees its rows. Check data offsets and callers that read
  the old `load_data(...).sequence` envelope.
- Migrate the research coordinators that use `_provider-tasks.yaml` and
  `_local-runner-tasks.yaml` using the author's ruling below. Preserve the
  topic document's per-row freshness check, provider and model choice,
  output validation, and error handling. Update the research authoring
  template and every command or document that refers to a moved entrypoint.
- Move real Markdown sequences with row actions to YAML sequences, including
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
  behavior, including when selecting an unkinded `sequence:` wrapper.
- Check code, typed detail, and authored locations across the live run,
  dry run, and DMLS where the same facts are available. A compatibility
  warning alone leaves the run and passive check successful. Exercise the
  selected YAML compatibility behavior with the example below.
- Exercise the migrated research fleets with both a fresh and a stale
  entry. The fresh entry skips, the stale entry reaches the intended
  provider with the same row inputs, and claimed success without the
  required result still fails. Check the dry-run plan and the result shape
  chosen for the migrated entrypoints.

## Open Questions

### What should a Markdown sequence read from a runnable YAML sequence?

The draft rendered the entire YAML file as a list with the Markdown
document's values, then discarded task controls. A runnable YAML file's
`$schema` currently describes its own frontmatter. A template for a
discarded action can also depend on an input used only when the YAML program
runs. For example, `fleet.md` reads this file and provides neither
`deployment` nor `check_file`:

```yaml
# checks.yaml
kind: sequence
$schema:
    deployment: string(required)
template:
    prompt: "{{ check_file }}"
    label: "Check {{ name }}"
sequence:
    - lint
```

1. **Project row state before rendering action defaults (recommended).**
   `fleet.md` gets the `lint` row with `label: Check lint` and a warning for
   the discarded controls. Project the authored rows, state template
   fields, and `$state` into the shared renderer. Keep the program's root
   `$schema`, values, and lifecycle with its executable route. An author
   who wants a required state input uses a `kind: list` file with its own
   passive `$schema`. Any remaining state expression must be valid with
   the Markdown document's values and the row fields.

   **Pros.** The same YAML program can supply states without asking for
   execution-only inputs or reading an action's file dependencies. It keeps
   the program's existing root schema meaning. Once projected, rows still
   use Darkmatter's shared rendering rules.

   **Cons.** This is a distinct read mode. An unqualified
   `load_data('checks.yaml')` follows the prerequisite's registered-list
   contract and can return action fields or fail on their inputs. Document
   that difference in both specs and verify it with a shared example.
2. **Render the whole file, then strip its controls.** As in the draft,
   apply the whole file's `$schema` as a passive requirement on the
   Markdown document's state and render even a template value that will be
   discarded. The example fails because `deployment` is missing. With
   `deployment` supplied but `check_file` missing, its action template
   can still fail to resolve.

   **Pros.** `load_data` and Markdown sequence preparation can agree on
   the same rendering and findings for the same outer values before
   Claudine removes the controls.

   **Cons.** A required program input or unused action can break a
   state-only run. The same root schema has different meanings when the
   program is run directly and when a Markdown document reads it. Document
   those requirements and guide authors to extract a `kind: list` if the
   action dependencies cause a failure.
3. **Require an explicit state source.** Refuse `sequence: ./checks.yaml`
   when the target is `kind: sequence`, with a dedicated typed error and
   a message that shows how to use `kind: list`. An explicit offset can
   select authored data, subject to the same Markdown row checks.

   **Pros.** Every whole file has one author-facing role and runnable
   files keep a single root schema contract.

   **Cons.** Removes the draft's convenience route. Authors who need
   templates or use both roles must maintain a state list and a runnable
   program, or make an explicit raw selection and supply any missing
   state in the Markdown owner.

The first option keeps the draft's compatibility route without letting an
unused action's inputs block a state-only run.

### How should the research fleets preserve their per-row lifecycle?

Today a command such as `claudine sequence _fleet.md` runs the separate
`_research.md` action for each roster row. That action's own lifecycle
can skip a current result during `initialize` or reject an incomplete
result during `success`. A body-only row uses the outer Markdown
sequence's lifecycle. Copying the research prose into its body would
therefore change behavior.

1. **Use a direct YAML sequence with one explicit prompt task per roster
   entry (recommended).** For example, run `claudine sequence _fleet.yaml`
   with `sequence: [{ name: Claude Code, prompt: ./_research.md, slug: claude }, …]`.
   Generate or check the expanded row lists against the shared roster
   sources so identity fields, ordering, and defaults keep a single
   source.

   **Pros.** Preserves per-row lifecycle, top-level row positions, and
   the flat result array. It uses executable YAML features that can
   ship before the ergonomic sequence plan resumes.

   **Cons.** Renames the runnable entrypoints and adds generated or
   checked row lists. Update callers and document how to refresh the
   entries when the roster changes.
2. **Use a YAML coordinator with one nested program task.** For example,
   `_fleet.yaml` declares `sequence: [{ name: research, sequence: ./provider-tasks.yaml }]`
   and supplies the topic's `research_prompt` to the child program. The
   shared program still has one prompt task per roster row. Verify that
   the supported value-passing and defaults preserve provider selection
   before removing the old coordinator.

   **Pros.** Each coordinator keeps a small declaration and each roster
   is authored once. Topic documents retain their per-row lifecycle.

   **Cons.** Adds a container and its lifecycle boundary. A result array
   such as `[output1, output2]` becomes `[[output1, output2]]` and callers
   need to handle the different result and step paths. The implementation
   must use a value-passing path that works before the ergonomic sequence
   phases resume.

The first option preserves what callers receive and keeps the lifecycle
at the level where it already runs.
