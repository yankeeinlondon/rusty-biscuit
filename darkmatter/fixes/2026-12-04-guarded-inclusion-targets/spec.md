---
kind: fix
created: 2026-12-04
status: human-in-the-loop
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: true
required-rulings:
    - Decide when approval discovery may fetch remote Markdown behind a guard that is always false.
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-06"
review-iterations: 0
implemented: false
related:
    - 2026-11-16-warn-or-error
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
open-rulings:
    - "Should approval discovery fetch remote Markdown (`::url`, or a remote `::file` child) behind a provably constant-false guard such as `when=\"false\"`? Option 1 (recommended): keep inspecting permitted remote children in every branch. Option 2: skip remote discovery only for a provably constant-false guard."
---

# Guarded inclusion targets

## Why this exists

An author can use `when=` to ask Darkmatter to include a file only if it
exists.

```md
::file "{{focus}}" when="focus && file_exists(focus)"
```

When `focus` is `null`, `md compose` currently fails with an empty-target error.

```text
⤫ TransclusionError: directive parse failed
┃ Error: Directive target cannot be empty
```

A literal path that does not exist can also fail even when its condition is
false.

```md
::file ./absent.md when="false"
```

```text
⤫ TransclusionError: I/O failure
┃ File not found: ./absent.md
```

A false condition should omit the inclusion without making a missing file or
a null value an error. The command approval pass still needs to inspect
available child documents before any command can run.

This surfaced while adding an optional `review-focus.md` to
`prompts/_reviews/feature-review.md`. The prompt uses an enclosing block and
an unquoted target to avoid the failure. See [The usage that exposed
this](#the-usage-that-exposed-this).

## What happens today

Measured with the installed `md` (built 2026-11-21) and with the
`feat/fix-sequence` build of 2026-12-04; both give the same outcomes. In every
row the frontmatter holds `focus: null` and no file named `absent.*` exists.

| Case | Body | `md compose` today | Expected after the fix |
|---|---|---|---|
| 1 | `::file {{focus}}` inside `::block when="focus"` | composes, no warning | unchanged |
| 2 | `::file {{focus}} when="focus && file_exists(focus)"` | composes, warns `nullable target focus for ::file evaluated to null; directive skipped` | composes, **no warning** |
| 3 | `::file "{{focus}}" when="file_exists(focus)"` | **fails**: `Directive target cannot be empty` | composes, no warning |
| 4 | `::file "{{focus}}"` inside `::block when="file_exists(focus)"` | **fails**: `Directive target cannot be empty` | composes, no warning |
| 5 | `::file ./absent.md when="false"` | **fails**: `File not found: ./absent.md` | composes with a [constant-false warning](#constant-false-conditions) |
| 6 | `::file ./absent.md when="file_exists('./absent.md')"` | **fails**: `File not found` | composes, no warning |
| 7 | `::file ./absent.md` inside `::block when="false"` | **fails**: `File not found` | composes with a [constant-false warning](#constant-false-conditions) |
| 8 | `::code ./absent.rs when="false"` | **fails**: `File not found` | composes with a [constant-false warning](#constant-false-conditions) |
| 9 | a missing link and a missing image inside `::block when="false"` | composes | unchanged |
| 10 | `::file "{{focus}}"` with no guard | **fails**: `Directive target cannot be empty` | composes, with the nullable-target warning row 2 shows today |
| 11 | `::file ./absent.md` with no guard | fails: missing target | unchanged |

`md validate refs` already omits the reference in the literal-false example.
`md compose --allow missing-transclusions` also lets that example compose.
The [Darkmatter library's approval discovery
pass](darkmatter/lib/src/markdown/compose/preflight/collect.rs) explains the
difference. It deliberately visits guarded inclusions, and it can fail the
run on a missing path before composition evaluates the condition. The
[target interpolation pass](darkmatter/lib/src/markdown/compose/directive_targets.rs)
explains the other failure. It handles an unquoted whole expression as a
typed value, but a quoted null reaches the directive parser as `""`.

## Decisions

### Evaluate the guard before the target

A body inclusion (`::file`, `::code`, or `::url`) is guarded by its own
`when=` and by every enclosing `::block`, `::map`, or `::filter` with a
`when=`. Keep the existing outside-in order. A region's `when=` uses the
enclosing scope. An inclusion inside a repeated body evaluates its own
`when=` in that copy's item scope. A collection's explicit selection
conditions (a `::filter` predicate or `filter=`, `while=`, or `until=`)
can also omit a copy before its inclusions are reached. With `paths`
declared as `string[](required)` in `$schema`, the existence check below
decides which paths reach the inclusion.

```md
::filter paths "path => file_exists(path)"
::file "{{path}}"
::end-filter
```

In composition and reference analysis, a false result removes the inclusion
from the output or reference graph before either reader evaluates the target
expression, resolves the path, opens a file, or requests its URL. This also
applies to URL prefetch, including URL-reading expressions inside the
target. A condition such as `file_exists(focus)` may itself check a file.
That check belongs to the condition. The inclusion emits no target warning,
including under `--deny`; a diagnostic from the condition itself still
applies.

Keep the existing state, scope, and point in the pipeline at which each
guard is decided. For example, a directive's own `when=` can see a file an
earlier approved body command has created. Moving that guard to the
pre-flight pass would change the result. Evaluate it once per reached
occurrence in each reader, then let a true result proceed through the
ordinary target rules and existing recovery settings. A failed condition
keeps its own code and authored location. If a dry run cannot decide the
condition, preserve the authored directive or region and its existing
not-checked reason. Its target contributes no separate error or warning
from the preview or reference check.

A guarded target now reads values when its inclusion becomes active. If an
earlier command changes a file used to compute the target, the guard and
target both see the current state. The approval checks below still apply to
any newly reached child or command. Unguarded interpolation keeps its
existing timing.

Existing checks of authored syntax and types still apply. For example,
`::file "" when="false"` has an empty target as written and remains
`directive/malformed` wherever that directive is checked. An enclosing false
block can still prune its body before the runtime sees it, while the
approval pass still checks the authored directives it scans.

### Keep discovery of commands ahead of execution

Approval discovery still checks every branch it can inspect, including the
candidate copies of a collection body. It may evaluate target expressions,
probe paths, and read available Markdown children under the request's
permissions. Their commands still go through approval, even when a guard
would omit the child from the rendered document. The remote fetch policy
for this pass is an [open question](#open-questions).

When a guarded target yields no value or its local file lookup reports no
match, discovery continues without a child or target warning for that site.
Apply the same rule to a copy subject to an explicit collection selection
condition. Discovery can then approve the existing files in the example
above, including files the predicate might exclude for another reason.
An unrestricted `::map` has no such condition merely because it repeats
its body.

Use the resolver's typed failure and the authored guard structure for each
site and copy. A missing target in one copy must leave valid siblings
available for approval. Other resolution failures, errors opening or
processing an existing child, and errors that make discovery unable to
establish a target or command shape retain their current handling. Keep the
ordinary missing-target behavior for unguarded directives.

If a reached target is still missing during composition, apply the ordinary
missing-target policy at the authored inclusion. With `--allow
missing-transclusions`, for example, the same miss is recovered as it is
for an unguarded directive. If the target becomes available only after
discovery, keep the existing approval checks at the relevant boundary.
Repeated copies with a frozen approval graph must still match the
discovered target and inputs, even if discovery found zero edges. Any
command encountered during composition still needs authorization under the
existing shell rules. An ordinary inclusion is subject to those command
checks; the file's appearance alone is not a shell approval failure.

**Reader's note.** Approval discovery and the reference graph answer
different questions. Approval discovery collects commands that might run.
`md validate refs`, the reference check before `md compose`, and
`md graph --follow --validate` describe the references reached using the
state available to those checks. They omit a known-false inclusion.
Reference checks that cannot know a condition yet keep their current
defer-or-report behavior. Neither graph creates an approval for a skipped
target. See the [approval contract](darkmatter/docs/inline/preflight-checks.md#approval-vs-execution).

### Preserve whole-expression target values inside quotes

For all three directives, recognize a single interpolation that occupies
the whole target, with or without its surrounding quotes. If a reached
expression yields `null` or `""`, omit the inclusion and emit the existing
`transclude/missing` warning once at the authored target, preserving the
distinct null and empty-string reasons. This applies with a true guard or
without a guard. A concrete result follows the existing reference and
quoting rules, including a quoted path with spaces.

Mixed targets such as `"{{dir}}/log.md"` remain path templates. Keep the
authored source span through rewriting and collection expansion. An
interpolated result stays data, so a path containing quotes, spaces, or
directive-like text cannot introduce a new option or directive.

### Constant-false conditions

Activate the reserved `condition/always-false` classification for a
`when=` that guards an inclusion. This covers an inclusion's own condition
and a `::block`, `::map`, or `::filter` with a body containing an authored
inclusion. Use the ordinary condition truthiness rules. For example,
`false` and `1 > 2` qualify. A read of a property or a global, a function
call anywhere in the expression, or a condition assembled by interpolation
does not qualify. Use the parsed authored expression and the result of its
ordinary evaluation. A parse or evaluation failure keeps its existing
diagnostic.

Emit the warning when composition or the dry-run preview reaches the
constant-false guard. A nested guard inside a pruned region is never reached.
Emit once for the authored guard within one composition of its document,
including when collection expansion repeats its body. Keep separate
occurrences when separate inclusions compose the same child. Discovery and
reference inspection leave delivery to composition or the preview.

The typed event has severity `warn`, the authored condition expression as
its location, and one required enum field, `err.detail.directive`. The
field names the guard's owning directive as `file`, `code`, `url`,
`block`, `map`, or `filter`. Its template at
`darkmatter/user-events/condition/always-false/event.md` owns the message.
Register the exact code for `md compose --deny`. The warning
preserves a successful exit unless denied. The denied run and its lifecycle
handler receive the same classified warning and location. Update the
generated event catalog and the Darkmatter Markdown language server
(DMLS) so lifecycle authoring completes and validates the active code and
its typed detail. Add a [user-event
guide](darkmatter/docs/errors/user-events.md) example that denies the
warning and handles it by checking `err.code == 'condition/always-false'`.

## Requirements

1. The table describes composition through the Darkmatter library,
   `md compose`, `claudine compose`, and `claudine compose --dry-run` when
   each has the same inputs and can decide the guard. `md validate refs`
   and `md graph --follow --validate` omit known-false targets and retain
   concrete active references. The approval pass keeps its independent
   command coverage.
2. Exercise all three directives across top-level and transcluded documents,
   including repeated `::map` and `::filter` bodies. A missing, concrete
   target under a true guard keeps the current code, recovery, and
   authored location. A whole-expression target yielding null or an empty
   string has the same warning in quoted and unquoted forms. A malformed
   author-written target and an error in a reached condition keep their
   respective diagnostics.
3. Preserve the dry run's not-checked result when a condition depends on a
   value unavailable until execution. Preserve upfront approval for a
   command in an available child below a false guard, the refusal of an
   unauthorized late command, and the matching checks for repeated targets.
4. Show `condition/always-false` with its authored location and typed detail
   in machine output. Verify that the exact `--deny` code blocks the run and
   that the language server completes and checks that code and detail in
   lifecycle handlers.
5. Document the two passes with a working optional-file example. Update
   the [transclusion overview](darkmatter/docs/topics/transclusion.md), the
   [directive guide](darkmatter/docs/transclusion/block-transclusion.md),
   the [expression guide](darkmatter/docs/topics/darkmatter-expressions.md),
   and the [approval guide](darkmatter/docs/inline/preflight-checks.md)
   wherever they describe this behavior. Include the collection example in
   the [map](darkmatter/docs/inline/map.md) and
   [filter](darkmatter/docs/inline/filter.md) guidance where relevant.
   Refresh the Darkmatter README overview and the repo and caller skills,
   then publish the caller skill with the package's `just publish-skills`
   recipe.

## Tests

- Cover the table in the shared composition tests. Assert text, codes, and
  authored locations, with matching true-guard cases for missing paths and
  both nullable values. Include a concrete quoted path with spaces, an
  empty quoted literal, and a mixed path template. Keep text outside the
  tested directive so an empty Claudine prompt cannot obscure the result.
- Test the guard and target order with an observable target expression or
  resolver at the composition boundary. A read set records file reads and
  cannot prove a path was never probed. In a collection, use one inactive
  item and one active item, and check that target evaluation and approval
  stay with the right authored site and item. Cover item exclusion with
  a selection predicate and without an inclusion's own `when=`. Cover a
  guard that fails, a dry-run guard that depends on an execution-time
  value, and an earlier approved command whose output changes the result of
  an inclusion's existence check.
- Extend the [approval discovery
  tests](darkmatter/lib/src/markdown/compose/preflight/collect.rs) with a
  guarded absent target beside an existing guarded child containing a
  command. Check that the child still contributes its command, that
  refusing approval runs nothing, and that a late repeated target cannot
  bypass the check when the approval graph has no edges.
- Use the existing [entry-point parity
  suite](claudine/cli/tests/l1/entry_point_parity.rs) and the Darkmatter
  CLI process fixtures for representative quoted-null and missing-target
  cases. Check the validation and graph surfaces, the dry-run preview, and
  the JSON warning and denial on `md compose`. Exercise one reached constant
  guard repeated in a collection and one behind a false outer guard to
  verify warning counts. Use a loopback fixture for remote behavior once
  the policy below is settled.

Verify the live review prompt with the two dry runs in the next section.
Behavior tests use fixtures so the internal prompt stays outside CI.

## The usage that exposed this

`prompts/_reviews/feature-review.md` includes an optional brief that sits
beside the spec. Today it reads:

```md
::block when="focus"
### Review focus for this spec

The author wrote this brief for the review of this spec. Cover everything in
it as well as the general review above; it does not narrow the review.

::file {{focus}}
::end-block
```

After the fix lands, use the same condition for the heading, introduction,
and inclusion so a supplied path whose file has disappeared cannot leave an
empty section.

```md
::block when="focus && file_exists(focus)"
### Review focus for this spec

The author wrote this brief for the review of this spec. Cover everything in
it as well as the general review above; it does not narrow the review.
::end-block

::file "{{focus}}" when="focus && file_exists(focus)"
```

Verify both cases with `claudine compose prompts/_reviews/feature-review.md
spec=<path-to-spec> --dry-run`. With a spec that has no `review-focus.md`,
expect no section and no target warning. With `2026-11-30-log-entries`,
expect the heading and the included brief.

Search `prompts/`, `darkmatter/prompts/`, `claudine/prompts/`, and the caller
skills under `docs/use-skills/` for other inclusions that were written around
this defect, and report what was found. Change one only when it used a
workaround for a missing or nullable target.

## Non-goals

- Changing whether an unguarded missing target fails or warns. That default
  belongs to `2026-11-16-warn-or-error`.
- Editor diagnostics for a guarded missing target. DMLS does not evaluate a
  document's guards.
- `condition/always-true`, schema-based proofs that a guard can never hold,
  or `condition/always-false` outside the inclusion guards defined above.
- Frontmatter `prologue` and `epilogue`, lifecycle guards, `::file-links`,
  `::toc-linking`, hyperlinks, and images.

## Open Questions

### Should approval discovery fetch remote Markdown when the guard is always false?

Consider `::url https://docs.example.test/notes.md when="false"` with the
host explicitly allowed. Today the approval pass can fetch the document to
inspect it for shell commands, and a failed fetch can stop the run. The
same question applies to a remote Markdown child included with `::file`.
Composition and reference analysis will omit the inclusion either way.
The choice is whether the approval pass can still contact the host and
require approval for the commands it finds.

Both options keep the request's captured network permissions, never fetch
from a denied or unapproved host, and leave a remote `::code` target's
content unread until an active inclusion needs it. An approval-discovery
failure to obtain remote bytes should be left for the consuming phase to
report when the inclusion is reached, with the existing typed network
diagnostic or dry-run reason. A successfully fetched child's own discovery
errors keep their current treatment. Keep using the request's shared
fetch runtime so approval and composition can reuse an admitted response.

1. **Keep inspecting permitted remote children in every branch
   (recommended).** An allowed `notes.md` can contribute commands to the
   approval pass even under `when="false"`. If the request fails, the
   constant-false inclusion still produces only the condition warning.
   - **Pros.** Preserves the existing approval rule for local and remote
     children and for guards whose inputs can change. Keeps approval
     discovery independent of condition evaluation.
   - **Cons.** A false guard can still cause a request to an allowed host,
     take time, or bring commands from unused content into the approval
     prompt. The author documentation needs to say so.
2. **Skip remote discovery only for a provably constant-false guard.**
   The example makes zero requests. A data-dependent guard such as
   `when="show_notes"` still allows discovery to inspect an allowed remote
   child.
   - **Pros.** Avoids a network request and approval entries for remote
     content that cannot be selected by that guard.
   - **Cons.** Adds a remote-specific exception to the approval rule and
     requires discovery to prove the authored guard stays false on the
     actual composition surface. If rewriting or interpolation makes
     that proof unavailable, discovery must still inspect the child.

Keep the existing condition-blind approval rule unless the author chooses
the remote exception. A guard whose value is false only for the inputs
observed during discovery cannot justify skipping approval.
