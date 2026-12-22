---
kind: fix
created: 2026-12-05
status: finalized-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.1-sol
reviewed-on: 2026-12-05
review-iterations: 5
implemented: true
implemented-by: claude/opus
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
ready: true
human-review: false
---


# Event templates own their messages

## Review note

This review preserves the author's three rulings below: nested lifecycle
codes and inheritance without shared partials. The author later reversed the
third (templates read `err.*`, ruling 3) and added rulings 6 to 9. It clarifies the boundary between message wording and captured
evidence, preserves exact-code matching, and keeps excerpts out of machine
records. It raised two further choices, facts needed by handlers but not by
the message and rendering collections of arbitrary length; the author decided
both as rulings 4 and 5.

Here, a **producer** is the code that detects a problem; an **occurrence** is
that captured problem shared with its readers. **Passive** checks inspect
syntax and data without executing the document. DMLS is the Markdown language
server that provides editor diagnostics, completion, and hover.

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

- Producer-written explanations, remedies, and supporting sentences are
  removed from `detail`, including prose currently carried by `reason`,
  `explanation`, `hint`, `notes`, and `context`. This is a semantic rule,
  not a blacklist of names: a typed reason token such as `wrong_rows_key`
  remains a fact, and renaming a sentence to `failure` does not make it one.
- One exception: text quoted from an external system or authored input, such
  as an operating-system error string, a provider's message, or a schema
  description, is a fact. It is declared under a name that says what it is
  (`os_error`, `provider_message`, `schema_description`) and is shown as
  quoted evidence, after the template's own explanation. Existing redaction
  remains in force; capturing more facts must not expose credentials or raw
  launch environments.
- A template may choose wording from typed facts using the existing pure
  conditional expressions. Split a code when authors need to distinguish
  failures with different meanings or recovery actions, not merely to
  accommodate singular/plural wording, severity, or a different supplier.
  Never classify a failure by matching a sentence.
- Removing a prose field must preserve the information it carried. For
  example, a list failure keeps its typed reason, schema reference, property,
  and constraint values so its template can explain the applicable cause.
  Collected validation failures keep their order and per-problem facts; the
  first selected failure still determines the lifecycle classification.

Supporting context is part of this migration. In the Darkmatter package,
[`Diagnostic::with_note` and `with_display_note`](darkmatter/lib/src/markdown/compose/expression/diagnostics.rs)
currently add published prose to `err.detail.notes` and human-only prose,
respectively. Inventory these callers in Darkmatter and Claudine:
move generated explanations to template wording backed by typed facts;
retain authored or external text as literal evidence. Do not bypass this
rule by moving generated messages to display-only notes. Preserve trail,
related locations, and their meaning. Neutral relationship labels such as
"previous declaration" remain context in the existing `related[].note`
string field; diagnostic explanations and remedies cannot be hidden there.
Ordinary native error `Display` implementations and the last-resort
preparation-failure fallback are not a second source of successful catalog
messages.

### 2. Detail declarations are specific to the event

`$schema.detail` stays closed and describes facts the selected event actually
supplies. It is not a copy of the union of all producer payloads. A declared
fact that the title and body do not read is allowed only with a
`detail-usage` entry naming who consumes it (ruling 4), and only when a real
producer of that code supplies it.

- The verifier rejects a read of an undeclared field. It also rejects an
  unread declaration without a `detail-usage` entry, and a `detail-usage`
  entry that names an undeclared field, a field the template reads, an
  unknown consumer, or a field no active producer of the code supplies. The
  last check is what stops today's 46-field list surviving with a consumer
  written beside every entry.
- Find reads by walking the parsed expressions in the title and body,
  including both branches of conditionals and constant string indexes.
  Fenced examples and escaped expression literals do not count. Check
  nested object members as well as top-level keys; reading one member must
  not justify an unrelated collection of sibling declarations. A whole
  collection read must not hide undeclared or irrelevant member fields.
- A producer that sends a field the template does not declare fails the
  existing closed-schema check. Fix the producer or the template; never widen
  the schema merely to make it pass. Optional fields are omitted when unknown;
  explicit null is accepted only when the declaration allows it.
- The record's own members, including `code`, `at`, `severity`, `origin`,
  `disposition`, `retry_at`, `location`, `cause`, `trail`, and `related`, are
  available under `err` with their existing schemas, exactly as a lifecycle
  handler reads them. They are not declared again in `detail`. A cause remains optional and cannot contain another cause.
- Preserve the existing inheritance contract: an overriding child template
  keeps every parent detail field's type, constraints, and required/optional
  status. Longest-prefix selection chooses one complete template, not a
  composition of parent and child bodies. Verify an inherited template against
  each active descendant's payload as well as its own example. Do not weaken
  inheritance checks to conceal an unused field; justify it with
  `detail-usage`.

Semantic checks belong in the shared passive template preparation used by
the catalog command, schema validation, and the language server. The required
catalog check and existing L1 tests (unit and isolated integration tests) must
fail on violations once migration
is complete. Keep the existing Cargo build-time inventory check; do not add
a second semantic template engine to the build script. A short command still
prepares only selected templates and ancestors, never the full catalog.

### 3. The excerpt belongs to the template

A template places the source excerpt with a restricted form of the `::code`
directive. This is a passive template construct, not an invocation of
ordinary document composition. The user-event renderer no longer appends an
excerpt independently of that placement.

```md
The `{{ err.detail.name }}` key was removed. Use the `initialize` or `start`
lifecycle event instead.

::code {{ err.location }} context=2
```

**A location is an anchor, not a line number (ruling 6).** In a system with
transclusion a line number names nothing stable: the composed document has
lines no one wrote, and an authored file can change after the event. A
location therefore identifies its site by what it is:

| Site | Anchor |
| --- | --- |
| A frontmatter property | the file that authored the property, plus the property path, such as `sequence[2].prompt` |
| Body text | the authoring file, plus the offending source text as written (the directive or expression) |

- The file is the one the author wrote the text in. A property that arrived
  from a parent or a transcluded document points at that document.
- The excerpt is cut from the authored source when the occurrence is
  captured, and is held with it. Nothing looks a line up again later.
- A line number survives in one place: the clickable location link
  (`doc.md:2`), so a terminal or editor can jump to the site. It is derived
  from the anchor at capture and used for nothing else. The excerpt has no
  line-number gutter, and no template reads a line number.

Rules for the directive:

- The target expression must be exactly `err.location`, `err.related[N]` for
  a nonnegative literal integer N, or `err.cause.location`. Arbitrary paths,
  calls, computed indexes, concatenation, and a detail field containing a
  path are refused even in a branch that would not execute. The construct is
  admitted only as a standalone body directive, never in a title. A fenced
  example remains literal.
- `context` is the only option. Its value is a literal nonnegative integer;
  omitted means 2. Duplicate or unknown options, negative, fractional, and
  overflowing values are located template errors. A missing cause, an absent
  related index, or a location with no captured excerpt emits no code block
  and is not itself an error.
- It renders from the source text captured with the occurrence. It never
  opens a file, so template evaluation stays free of file, network, and
  environment access. Inserted values and captured source are literal data,
  never parsed again as template expressions or active directives.
- When the occurrence has no captured text for that location, the directive
  renders nothing and the entry still shows the location link. A captured
  one-line excerpt remains usable when surrounding lines are unavailable;
  missing context never triggers a read.
- `context=N` asks for up to N lines above and below the anchored text; the
  available capture and authored region bound the result. For a frontmatter
  finding that region includes its opening and closing fences, as shown
  below. A body finding does not pull frontmatter into its context. A plain
  YAML or other data file has no Markdown fence boundary. Trim blank context
  lines from the edges, so a block never starts or ends on a blank line, but
  never trim the anchored line itself.
- The anchored line is marked. A property whose value spans several lines
  marks them all. Preserve existing byte-to-display-column handling for tabs
  and Unicode; emit a caret only when its byte position in that captured
  line is proven.
- Capture text where the producer already holds the authored source, together
  with the provenance that proves its anchor. Share the retained source
  across occurrences instead of copying the whole document per finding.
  Inserted or rewritten text and caller-supplied values without an authored
  site cannot acquire an excerpt. Moving a finding invalidates an excerpt
  that no longer proves its site. A related or cause site uses its own
  captured evidence, never the primary site's text.
- A producer that proves an offending site in text it already holds must
  retain it and the available context. The `inline-compose` sequence
  mismatch, which shows no excerpt today, points at the `sequence` key only
  when that key was authored; a supplied overlay is attributed to its proven
  supplier instead. **Amended 2026-12-08 by the author's ruling on review 4,
  item 2:** the located-diagnostic guard and its named exception list define
  this requirement, which is met when every place that builds a located
  diagnostic in Darkmatter and Claudine either retains its captured site or
  is on that list with its reason; a listed site is accepted behavior.

**What else a template may use (rulings 7 to 9).** A template is written in
the same language as any Darkmatter document, limited to constructs that
cannot read a file, the network, the environment, or the clock:

- `::block when="…" … ::end-block` for conditional paragraphs and list items
  (ruling 7). The verifier checks both outcomes; reads inside the block count
  as reads.
- The restricted `::map` of ruling 5.
- Pure built-in functions. Host functions and any function that performs a
  read are refused, including in a branch that would not run.
- `template_value(err.location)` (ruling 8): the authored, unevaluated text
  of the anchored frontmatter property's value, from the captured source, for
  quoting inside a sentence. It yields nothing when no text was captured.
- `err.app` (ruling 9): the tool reporting the event, so a hint can be
  specific to it.

Every other directive, executable fences, structural substitutions, and
arbitrary HTML remain forbidden.

```md
`{{ err.detail.function }}` is not a function {{ err.app }} knows. You wrote
`{{ template_value(err.location) }}`.

::code {{ err.location }}

::block when="err.app == 'claudine'"
- Run `claudine context --expressions` for the full list.
::end-block
```

**Reader's note:** the existing record deliberately excludes source excerpts.
Keep that contract. Compile excerpt placements into a presentation plan next
to the prepared message. The serialized `message` and lifecycle `err.message`
contain the template's prose, without source text or an unevaluated `::code`
line. Human terminal, HTML, and editor views fill the placements from captured
evidence through the same render tree. The location link appears once for
each placed excerpt; absent placements still leave the normal location links.
This needs the Darkmatter package's
[`LogEntry`](darkmatter/lib/src/user_events/presentation.rs), which builds
human entries, to retain the plan rather than reconstruct it from
`event.message()` alone. Removing automatic excerpts applies to classified
user entries, not to unrelated legacy diagnostic rendering.

An excerpt is display evidence. Adding it must preserve the occurrence's
observation time, facts, cause, terminal delivery claim, and shared finished
message, including when that message was prepared before evidence arrived.
DMLS must retain that evidence with the
published document snapshot; hover never reopens the file or borrows text
from a later document version. Keep protocol ranges, severity, and code-action
data unchanged. Shared content and ordering are required across renderers;
terminal glyphs, wrapping, and links follow each target's existing conventions.

```mermaid
flowchart LR
    F[Captured typed facts] --> M[Prepared title and prose]
    T[Embedded template] --> M
    T --> P[Excerpt placements]
    M --> R[Machine record and lifecycle message]
    M --> V[Shared human render tree]
    P --> V
    S[Captured authored source] --> V
    V --> H[Terminal, HTML, and editor hover]
```

Expected output for the removed-key case:

```text
■ Error: Removed Parameter: pre_checks (parameters/removed)
┃ The `pre_checks` key was removed. Use the `initialize` or `start`
┃ lifecycle event instead.
┃
┃ doc.md:2
┃   ---
┃ ▶ pre_checks:
┃     - command: test
┃   ---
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
| A run asks to resume a live session after a refresh changed what the session was launched with | `lifecycle/not-allowed/resume` | Typed changes from the existing session-compatibility comparison, described below | Resume is refused because the refreshed document no longer matches the running session; use `retry` to start a new one |
| A `shell` action reaches `initialize` through a proxy overlay | `lifecycle/not-allowed/shell` | the event and action position | Initialization runs before shell approval, so it cannot run shell; move the action to `start` |

A prefix selector on `lifecycle/not-allowed` still matches both. Ordinary
`err.code == 'lifecycle/not-allowed'` remains exact and does **not** match a
child. To handle the parent and its children in a lifecycle stack, use
`err.type == 'lifecycle' && err.subtype == 'not-allowed'`. The parent remains
raisable, meaning it can still be emitted, for the other existing refusals;
converting it into a grouping-only
node would break those producers. Register the two new kinds as optional
children of the raisable parent. These two templates are written first and
are the worked examples for the rest.

In the Claudine package,
[`CompositionError::LifecycleResumeIncompatible`](claudine/lib/src/composition/error/mod.rs)
currently retains only names of changed launch properties. Extend that typed
capture where the old and refreshed session keys are compared. `err.detail.changed`
is an ordered nonempty list of objects with `property`, and optional `before`
and `after` safe values. Its property tokens come from the existing comparison,
not a second five-property allowlist: the comparison also covers such facts as
provider binary, resume protocol, structured output, and overlay configuration.
The Claudine package's
[`SessionCompatibilityKey::incompatibilities`](claudine/lib/src/composition/coordinator/active.rs),
which compares those launch properties, must capture typed property identities
instead of human labels; retain its existing compatibility decisions and
deterministic order. Do not publish raw session keys, environment
patches, credentials, or system-prompt content; omit values that cannot be
safely disclosed, while retaining which property changed. Templates own the
human labels for those tokens and lists the changes with the restricted
`::map` of ruling 5.

The shell kind applies whenever the typed refusal proves `action: shell` at
`event: initialize`, whether authored directly or supplied through a proxy.
Other action-placement errors keep their existing code unless a distinct
author-facing recovery requires a further split. Preserve the proven action
property and supplier; do not blame a target document for an overlay it did
not write. This changes classification and wording, not shell approval order,
retry/resume semantics, provider launch behavior, or cleanup events.

Document and exercise both exact and family handling, for example in
Claudine (`failed` is the equivalent Darkmatter event):

```yaml
failure:
    - when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"
      warn: "An action was refused where it was written."
    - when: "err.code == 'lifecycle/not-allowed/resume'"
      warn: "The refreshed launch settings require a new session; use retry."
    - when: "err.code == 'lifecycle/not-allowed/shell'"
      warn: "Move the shell action from initialize to start."
```

## Requirements

1. No template reads a producer-composed prose field, and none is declared.
   Typed reason tokens and clearly named external or authored quotations
   follow the distinction in **The template writes the message**.
2. Detail declarations contain only proven event facts. The verifier checks
   reads and declarations in both directions under ruling 4, including
   nested members, `::map` item reads, and inherited contracts.
3. Every template body says what happened and gives a remedy specific to that
   code. A closing sentence shared verbatim by unrelated codes is a defect.
4. Classified-entry excerpts come only from the restricted `::code` placement,
   follow the context and provenance rules above, and share content and order
   in `md`, Claudine, HTML, and DMLS hover. Machine and lifecycle messages
   remain free of source excerpts.
5. Each producer passes typed facts. Where a producer cannot supply the facts
   a clear message needs, it is changed to capture them.
6. The two codes in decision 5 exist, are raisable, complete in DMLS, and
   are documented with a `when: "err.code == '…'"` example.
7. Update `darkmatter/docs/errors/user-events.md`,
   `darkmatter/docs/errors/message-standard.md`, the rendering and machine
   record contracts under `darkmatter/docs/`, and
   `claudine/docs/topics/error-architecture.md` for the changed behavior.
   Remove outdated advice to write hint/notes prose or expect one-line
   excerpts. Both package READMEs remain overviews; add a short pointer if
   needed. Update the `darkmatter` and `claudine` repo skills and the canonical
   `use-darkmatter` and `use-claudine` sources under each area's
   `docs/use-skills/`, then run `just publish-skills` in those areas. Do not
   edit installed caller skills.
8. `err.detail.*` names change for nearly every code. That is accepted; there
   are no users to migrate. Repository consumers, lifecycle examples,
   fixtures, DMLS completion/hover, and generated host artifacts still must
   move together. Maintain an implementation inventory from each removed
   prose field to its replacement facts and affected readers; do not add
   compatibility aliases. The two new exact codes likewise change existing
   exact-code conditions, without changing prefix matching semantics.
9. A successful render never falls back because a migrated producer sends
   stale fields. All active producers and cause payloads validate against
   their selected templates. Preparation failures preserve the existing
   literal fallback, producer severity, classification, and original result;
   they never recursively try to render an event about a template failure.
10. The new verifier failures have specific registered classifications and
    structured paths/reasons, with located DMLS diagnostics and completion
    for the admitted syntax. Reuse the applicable existing expression,
    directive, or schema code; register a distinct code when none describes
    the failure. Do not report every new refusal through a generic composition
    failure or make an author inspect prose to distinguish it. Documentation includes
    a lifecycle handling example for any new author-facing code.

## How to do the work

This touches most templates and their producers. Migrate by classification family (`parameters`, `schema`, `lifecycle`,
and so on), keeping each family reviewable with its producers and tests.

- Phase 1 builds the mechanism: anchored locations (ruling 6), the
  restricted `::code`, `::block`, `template_value()`, `err.app`, the context rule,
  the declaration verifier with `detail-usage` (ruling 4), the restricted
  `::map` (ruling 5), and the two lifecycle templates. Extend the shared
  passive authoring path and captured evidence, and prove them through the
  two real producer paths. New syntax and migrated templates fail their
  checks immediately; unread declarations on unmigrated templates may be
  reported temporarily while migration is in progress. Do not disable
  existing closed-schema, safety, or inheritance failures.
- The middle phases rewrite templates type by type. A phase is done when its
  templates pass the verifier and each has a rendered example reviewed for
  wording. A child and any ancestor whose fact contract changes migrate
  together, even when this crosses the chosen family boundary. Keep an
  explicit temporary migration list so no template silently escapes checks.
- The last phase turns the verifier into a failure and removes the renderer's
  automatic classified-entry excerpt path and the temporary migration list.
  While both excerpt mechanisms exist, a placed excerpt suppresses the old
  append for that entry, so intermediate builds do not show duplicates.
- Before behavior changes, run `just test --no-fail-fast` in Darkmatter and
  Claudine once each to completion and retain the baseline failures. After the first broad
  rewrite, collect the complete failure list rather than stopping at the
  first failures. Migrate assertions without discarding the behavior they
  prove, especially refusal before launch and cleanup ordering.
- Regenerate the catalog inventory, classification schema, and existing
  gallery with `just user-event-catalog --write` in Darkmatter. Run
  `just shipped-schemas` at the root after partials change, then regenerate
  affected Claudine lifecycle/registration artifacts through their existing
  recipes. Preserve lazy startup preparation; do not leave a stale artifact
  that forces preparation from source at runtime.
- Use `just test-slice '<filterset>'` while iterating. Final implementation
  validation is each affected area's `just test` and `just lint`, plus the
  relevant real-terminal cases through `just test-l2`. Use the existing test
  toolkit and background harnesses; no terminal or browser may gain focus.
  No new CI job or performance spike is required for this migration.

## Tests

- Extend the existing passive shipped-template corpus and gallery tests,
  rather than launching one CLI process per template. Cover undeclared reads,
  unread declarations without a `detail-usage` entry, stale or unknown
  `detail-usage` entries, nested members, `::map` item reads,
  constant indexes, optional branches, escaped examples, inheritance, and
  selected descendants. A reason token stays machine-readable while its
  explanation is written in Markdown.
- Excerpt layout: offending line first in the file, last in the file, blank
  lines on either side, a one-line frontmatter block, no captured text, and
  `context=0`. Include a blank offending line, YAML without fences, body
  boundaries, CRLF, Unicode/tabs, unavailable context, and a proven site with
  no proven caret. Assert that neighboring text comes from the correct
  capture, never a later edit or the primary location of a different site.
- `::map` accepts only a declared collection, renders items in captured
  order, emits nothing for an empty list, and refuses a callback argument,
  nesting, an undeclared source, and an item member the collection's
  declaration does not have, including in inactive branches.
- An anchored location: a frontmatter property reached through a parent and
  through a transcluded document points at the document that authored it; a
  multi-line value is marked whole; the excerpt has no line numbers; the
  link's line number matches the anchor at capture; no template can read a
  line number.
- `::block when=` renders each outcome and refuses a forbidden read in the
  branch that does not run. `template_value()` returns the authored text
  unevaluated, including an expression written in the value, and nothing
  when no source was captured. `err.app` selects a host-specific hint under
  `md` and under `claudine`.
- A `detail-usage` field that no active producer supplies is refused.
- `::code` accepts the three specified target forms and refuses other targets
  and invalid options during passive preparation, including inactive branches.
  Missing cause/related sites emit no excerpt. Quoted source containing
  fences, expressions, HTML, or directives stays literal in every output.
- Template preparation and presentation perform no file read or other
  effect, using the existing effect instrumentation and read-set assertions.
  No read-set change alone is sufficient proof if a direct file read could
  bypass that recorder. A retained occurrence renders after its source file
  is changed or removed, and after its message has already been prepared.
- Keep ordinary JSON and lifecycle `err` free of excerpt text and placement
  markers. Verify equal prose, facts, classification, and time across those
  readers, and equal excerpt content in terminal, HTML, Markdown hover, and
  plain hover. Preserve the existing fallback and single-delivery behavior.
- Exercise DMLS through its ordinary validation, completion, and hover
  requests for the new syntax and detail fields; preserve protocol severity,
  ranges, and code-action identity. An old snapshot must not acquire new
  source text during hover.
- At L1, reach the real resume and initialize-shell refusals, assert their new
  codes and typed detail, the safe capture of before/after values, and the
  continued raisability of their parent. Test exact equality separately from
  parent prefix selection and lifecycle type/subtype conditions. Keep the
  existing no-launch and cleanup assertions.
- Update the ten existing Claudine L2 regressions (real-terminal tests): the six
  `level2_lifecycle_resume_refuses_when_refresh_changes_*` cases,
  `level2_lifecycle_overlay_installed_initialize_shell_is_denied_by_target_policy`,
  `level2_lifecycle_overlay_initialization_shell_cannot_be_whitelisted`,
  `level2_tmux_removed_key_renders_styled_diagnostic_with_yaml`, and
  `level2_tmux_mismatch_renders_styled_diagnostic_with_yaml`. These live in
  `claudine/cli/tests/level2/`; the first eight are in
  `level2_lifecycle_control.rs`. Preserve the original failing inputs and
  behavioral assertions while changing the expected wording.
- Keep a rendered example per template in the existing deterministic gallery
  golden, with additional focused examples for different remedies, absent
  optional facts, and `::map` over empty, one-item, and many-item lists. Do not create another
  snapshot store. At least one real `md` invocation and the Claudine refusal
  paths must prove the shipped templates are selected, so a passing synthetic
  payload cannot conceal an unmigrated producer.

## Rulings

Decided by the author on 2026-12-05; rulings 4 and 5 after review, and
rulings 6 to 9, with the reversal of ruling 3, after that.

1. **Names of the two kinds: nested.** The codes are
   `lifecycle/not-allowed/resume` and `lifecycle/not-allowed/shell`, so a
   prefix selector on `lifecycle/not-allowed` still matches both. Flat leaves
   such as `lifecycle/resume-incompatible` were rejected because parent prefix
   selectors would stop matching. This does not change exact `err.code`
   equality; use the type/subtype condition described above for family handling.
2. **Shared wording: inheritance only.** A child code may use its parent's
   template through the existing longest-prefix selection, and nothing else
   is shared. Shared partials were rejected: they would bring back the shared
   generic sentence this fix removes and reopen file reads (`::file`) during
   template evaluation.
3. **Root name for facts: `err.*`.** A template reads the record exactly as
   a lifecycle handler does: `err.detail.name`, `err.location`, `err.code`.
   One spelling serves both places, so an expression copied from a template
   works in a `when:` condition and DMLS completes the same names in each.
   Root-level `detail.*` was first chosen and then reversed: it saved four
   characters and gave an author two spellings for one fact.
4. **Facts not printed by the message: allowed when justified.** Each
   template keeps one closed `detail` schema. A declared field that the title
   and body do not read must appear in the template's `detail-usage` map,
   which names its consumer, for example
   `detail-usage: {certain: lifecycle, validation_problems: lifecycle}`.
   Consumers are a fixed, checked set (handler access through `lifecycle`
   and the machine report through `report`); the plan registers them. A
   justified field must also be supplied by at least one active producer of
   the code, so the map cannot be used to keep an unused field. The
   rule applies to nested paths and inherited fields. Separate event and
   display schemas were rejected as two declarations to keep in step; requiring
   every fact to be printed was rejected because it either clutters messages
   or removes facts handlers and reports rely on.
5. **Lists of varying length: a restricted `::map`.** A template may loop
   over a list with the `::map … ::end-map` block that Darkmatter documents
   already use, with the item bound to `i`:

   ```md
   ::map err.detail.changed
   - `{{ i.property }}` changed from `{{ i.before }}` to `{{ i.after }}`.
   ::end-map
   ```

   The source must be a declared `err.detail` collection or the
   `err.related` list. Items render in captured order and an empty list renders
   nothing. A callback argument, a nested `::map`, and any read beyond the
   same passive expressions allowed elsewhere in a template are refused.
   Reads of `i.*` count as reads of the collection's member fields. The
   template writes every word; inserted values stay literal. A new `::each`
   spelling was rejected in favor of the existing one; raw data blocks were
   rejected as unreadable, and fixed per-item lines were rejected because
   they duplicate Claudine's comparison and hide secondary problems.

6. **Locations are anchors, not line numbers.** A site is identified by its
   authoring file plus a frontmatter property path, or plus the offending
   source text. The excerpt is cut at capture and has no line-number gutter.
   A line number appears only inside the clickable location link. Line-based
   location was rejected because transclusion makes composed line numbers
   meaningless and authored ones go stale.
7. **`::block when=` is allowed in a template.** Conditional paragraphs and
   list items use the block authors already know. Inline conditional
   expressions alone were rejected as unreadable for anything longer than a
   phrase.
8. **`template_value()` quotes authored text.** It returns the unevaluated
   text of the anchored frontmatter value from captured source. Rebuilding a
   YAML excerpt by hand from it was rejected for lists, objects, and
   multi-line values; `::code` shows those.
9. **`err.app` names the reporting tool.** Its values are the tool names
   (`md`, `claudine`, `dmls`). It is a record member, so a handler can read it
   too.

## Non-goals

- Changing the classification tree beyond decision 5 and any split that
  decision 1 forces.
- Changing severities, policy matching semantics, or the machine report's
  outer shape. `detail` contracts, title/message wording, and the new exact
  classification values change as described above. A parent prefix still
  selects both new children.
- Routine notices, which the log-entries inventory excludes.
- Adding file-backed partials to templates, or allowing any construct that
  reads or acts. The admitted constructs are listed under decision 3.
- New performance benchmarks or multi-host measurement campaigns. Preserve
  lazy preparation and source sharing with existing work/effect counters.