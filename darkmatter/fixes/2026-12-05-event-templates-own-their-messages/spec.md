---
kind: fix
created: 2026-12-05
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
related:
    - 2026-11-30-log-entries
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


# Event templates own their messages

## Why this exists

`2026-11-30-log-entries` moved every error and warning to a Markdown template
under `darkmatter/user-events/`. The purpose was that a message is written in
Markdown, reads clearly, and can be adjusted by editing Markdown.

The implementation delivered the files but not the purpose. Measured on
2026-12-05 across the 154 templates:

| Measure | Count |
| --- | --- |
| Templates whose body prints a string built in Rust (`detail.reason`, `detail.explanation`, `detail.hint`, or `detail.notes`) | 152 |
| Templates whose body *opens* with `detail.reason` | 75 |
| Templates with three or fewer lines of body | 148 |
| Templates declaring 30 or more `detail` fields | 150 |
| Median `detail` fields declared per template | 46 |
| Median `detail` fields a template's title and body actually use | 5 |
| Distinct closing sentences shared by groups of templates | 8 cover 62 templates |

Four defects follow from those numbers.

1. **The message is still written in Rust.** The template prints a string the
   producer assembled. Rewording it means editing Rust.
2. **The template's own text is filler.** A typical body is the Rust string
   plus one generic sentence shared with ten other templates, such as "Correct
   the indicated input or its declaration; check which source supplied the
   value."
3. **`detail` is a dumping ground.** Nearly every template declares the same
   list of every fact any producer might send. `parameters/removed` declares
   `host`, `chain`, `signatures`, and `would_become`. The declaration tells an
   author nothing, and DMLS offers fields on `err.detail` that the event never
   carries.
4. **The source excerpt is outside the template.** The renderer adds it, the
   template cannot place it, and it is one line with no surrounding context.
   Some producers supply no line at all.

### What an author sees today

The whole body of `parameters/removed`:

```md
{{ detail.reason }}

Correct the indicated input or its declaration; check which source supplied the value.
```

Its output for a document that still uses the removed `pre_checks` key:

```text
■ Error: Removed Parameter (parameters/removed)
┃ removed validation/handler key `pre_checks` in /tmp/…/doc.md: use the
┃ `initialize` or `start` lifecycle stack instead
┃
┃ Correct the indicated input or its declaration; check which source supplied the value.
┃
┃ doc.md:2
┃ 2 │ pre_checks:
```

## Decisions

### 1. The template writes the message

A template's body states what happened and what to do, in its own words, from
the event's facts. A producer supplies facts (a name, a count, a type, a
location), never sentences.

- `detail.reason`, `detail.explanation`, `detail.hint`, `detail.notes`, and
  `detail.context` are removed as fields. No field carries prose a producer
  composed.
- One exception: text that originates outside this repository, such as an
  operating-system error string or a provider's message, is a fact. It is
  declared under a name that says what it is (`os_error`, `provider_message`)
  and is shown as quoted evidence, not as the message.
- When two producers of one code need different sentences, that is evidence
  the code is two codes. Split it; do not branch on a free-text field.

### 2. A template declares only the facts it reads

`$schema.detail` lists the fields the title or body uses, and stays closed.

- A verifier fails the build when a template declares a field neither its
  title nor its body reads, or reads one it does not declare.
- A producer that sends a field the template does not declare fails the
  existing closed-schema check. Fix the producer or the template; never widen
  the schema to make it pass.
- The record's own members (`code`, `at`, `location`, `cause`, `trail`,
  `related`) are available to a template without being declared in `detail`.

### 3. The excerpt belongs to the template

A template places the source excerpt with a restricted form of the `::code`
directive. The renderer no longer appends one.

```md
The `{{ detail.name }}` key was removed. Use the `initialize` or `start`
lifecycle event instead.

::code {{ location }} context=2
```

- `::code` in a template accepts only the event's own locations: `location`,
  an entry of `related`, or `cause.location`. Any other target is a template
  error caught by the verifier.
- It renders from the source text captured with the occurrence. It never
  opens a file, so template evaluation stays free of file, network, and
  environment access. Every other directive remains rejected.
- When the occurrence has no captured text for that location, the directive
  renders nothing and the entry still shows the location link.
- `context=N` asks for up to N lines above and below the offending line; the
  default is 2. Blank lines are trimmed from the start and end of the block,
  so a block never opens or closes on a blank line. The block never extends
  past the frontmatter fence or the file.
- The offending line is marked, and the caret row is kept when the column is
  known.
- A producer that knows the offending line must capture it. The
  `inline-compose` sequence mismatch, which shows no excerpt today, points at
  the `sequence` key.

Expected output for the removed-key case:

```text
■ Error: Removed Parameter: pre_checks (parameters/removed)
┃ The `pre_checks` key was removed. Use the `initialize` or `start`
┃ lifecycle event instead.
┃
┃ doc.md:2
┃   1 │ ---
┃ ▶ 2 │ pre_checks:
┃   3 │   - command: test
┃   4 │ ---
```

### 4. The title is the template's

A template's `title` already interpolates facts, and that stays. The rule
added here: a title names the thing involved whenever the event knows it
("Removed Parameter: pre_checks"), and is checked like the body for the
fields it reads.

### 5. Two lifecycle refusals get their own kinds

Both are raised as `lifecycle/not-allowed` today, with the remedy "Move the
action to a supported event or position", which is wrong for the first.

| Refusal | New code | Facts | What the body says |
| --- | --- | --- | --- |
| A run asks to resume a live session after a refresh changed what the session was launched with | `lifecycle/not-allowed/resume` | `changed`: which of model, provider, permission mode, interactivity, or MCP servers; the old and new value | Resume is refused because the refreshed document no longer matches the running session; use `retry` to start a new one |
| A `shell` action reaches `initialize` through a proxy overlay | `lifecycle/not-allowed/shell` | the event and action position | Initialization runs before shell approval, so it cannot run shell; move the action to `start` |

A handler on `lifecycle/not-allowed` still matches both. These two templates
are written first and are the worked examples for the rest.

## Requirements

1. No template reads a producer-composed prose field, and none is declared.
2. Every template's `detail` equals the set of fields its title and body
   read. The verifier enforces both directions.
3. Every template body says what happened and gives a remedy specific to that
   code. A closing sentence shared verbatim by unrelated codes is a defect.
4. Excerpts come only from `::code` in a template, follow the context rule in
   decision 3, and render the same in `md`, Claudine, and DMLS hover.
5. Each producer passes typed facts. Where a producer cannot supply the facts
   a clear message needs, it is changed to capture them.
6. The two codes in decision 5 exist, are raisable, complete in DMLS, and
   are documented with a `when: "err.code == '…'"` example.
7. `darkmatter/docs/errors/user-events.md` and `message-standard.md` describe
   the template rules, the `::code` form, and the context rule.
   `use-darkmatter`, `use-claudine`, and the `darkmatter` skill are updated.
8. `err.detail.*` names change for nearly every code. That is accepted; there
   are no users to migrate.

## How to do the work

This touches most templates and their producers. Do it by classification
type, one type per phase (`parameters`, `schema`, `lifecycle`, …), so each
phase is a reviewable set of templates with their producers and tests.

- Phase 1 builds the mechanism: the restricted `::code`, the context rule,
  the two-direction verifier (reporting, not yet failing), and the two
  lifecycle templates.
- The middle phases rewrite templates type by type. A phase is done when its
  templates pass the verifier and each has a rendered example reviewed for
  wording.
- The last phase turns the verifier into a failure and removes the renderer's
  own excerpt path.
- Before the first rewrite phase, run each area's full L1 suite once to
  completion and take the whole failure list. Message text will change in
  hundreds of assertions; migrate from the list, not in batches of 20.

## Tests

- The verifier has a failing fixture for each direction: declared and unread,
  read and undeclared.
- Excerpt layout: offending line first in the file, last in the file, blank
  lines on either side, a one-line frontmatter block, no captured text, and
  `context=0`.
- `::code` naming anything but an event location is refused by the verifier.
- Template evaluation performs no file read (assert with the existing
  read-set check).
- The ten Claudine L2 tests that prompted this pass with assertions on the
  new text: six `level2_lifecycle_resume_refuses_when_refresh_changes_*`, two
  `level2_lifecycle_overlay_*initialize_shell*`,
  `level2_tmux_removed_key_renders_styled_diagnostic_with_yaml`, and
  `level2_tmux_mismatch_renders_styled_diagnostic_with_yaml`.
- One rendered-example golden per template, so a wording change is a visible
  diff.

## Rulings

Decided by the author on 2026-12-05.

1. **Names of the two kinds: nested.** The codes are
   `lifecycle/not-allowed/resume` and `lifecycle/not-allowed/shell`, so a
   handler on `lifecycle/not-allowed` still matches both. Flat leaves such as
   `lifecycle/resume-incompatible` were rejected because existing parent
   handlers would silently stop matching.
2. **Shared wording: inheritance only.** A child code may use its parent's
   template through the existing longest-prefix selection, and nothing else
   is shared. Shared partials were rejected: they would bring back the shared
   generic sentence this fix removes and reopen file reads (`::file`) during
   template evaluation.
3. **Root name for facts: `detail.*`.** Templates read `detail.*` and the
   record members (`location`, `code`, …) at the root. A handler reads the
   same facts under `err.`. Exposing `err.*` inside templates was rejected
   because every template and the verifier, docs, and DMLS completion would
   need the extra level for no gain to template authors.

## Non-goals

- Changing the classification tree beyond decision 5 and any split that
  decision 1 forces.
- Changing severities, `--deny` selectors, or the machine report's shape
  other than the `detail` fields.
- Routine notices, which the log-entries inventory excludes.
