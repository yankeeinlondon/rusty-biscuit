---
kind: fix
created: 2026-12-04
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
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
---

# Guarded inclusion targets: a false condition means the target is never needed

## Why this exists

An author who wants to include a file only when it exists writes the obvious
thing:

```md
::file "{{focus}}" when="focus && file_exists(focus)"
```

When `focus` is `null`, `md compose` fails:

```text
⤫ TransclusionError: directive parse failed
┃ Error: Directive target cannot be empty
```

The same happens with a literal path that does not exist, whatever the
condition says:

```md
::file ./absent.md when="false"
```

```text
⤫ TransclusionError: I/O failure
┃ File not found: ./absent.md
```

A directive whose condition is false contributes nothing to the document, so
its target is never needed. Refusing the document because that target is
missing, or because it interpolates to nothing, makes "include this if it is
there" impossible to write in the natural form.

This surfaced while adding an optional `review-focus.md` to
`prompts/_reviews/feature-review.md`. That prompt works today only because it
uses the one form that happens to pass (see [The usage that
exposed this](#the-usage-that-exposed-this)).

## What happens today

Measured with the installed `md` (built 2026-11-21) and with the
`feat/fix-sequence` build of 2026-12-04; both give the same outcomes. In every
row the frontmatter holds `focus: null` and no file named `absent.*` exists.

| # | Body | `md compose` today | Decided |
|---|---|---|---|
| 1 | `::file {{focus}}` inside `::block when="focus"` | composes, no warning | unchanged |
| 2 | `::file {{focus}} when="focus && file_exists(focus)"` | composes, warns `nullable target focus for ::file evaluated to null; directive skipped` | composes, **no warning** |
| 3 | `::file "{{focus}}" when="file_exists(focus)"` | **fails**: `Directive target cannot be empty` | composes, no warning |
| 4 | `::file "{{focus}}"` inside `::block when="file_exists(focus)"` | **fails**: `Directive target cannot be empty` | composes, no warning |
| 5 | `::file ./absent.md when="false"` | **fails**: `File not found: ./absent.md` | composes, see [Dead conditions](#dead-conditions) |
| 6 | `::file ./absent.md when="file_exists('./absent.md')"` | **fails**: `File not found` | composes, no warning |
| 7 | `::file ./absent.md` inside `::block when="false"` | **fails**: `File not found` | composes, see [Dead conditions](#dead-conditions) |
| 8 | `::code ./absent.rs when="false"` | **fails**: `File not found` | composes, see [Dead conditions](#dead-conditions) |
| 9 | a missing link and a missing image inside `::block when="false"` | composes | unchanged |
| 10 | `::file "{{focus}}"` with no guard | **fails**: `Directive target cannot be empty` | composes, with the nullable-target warning row 2 shows today |
| 11 | `::file ./absent.md` with no guard | fails: missing target | unchanged |

Two more observations bound the defect:

- `md validate refs` on row 5 reports `Checked 0 references across 1
  document: all ok`. The reference check already honors the condition.
- `md compose --allow missing-transclusions` composes row 5. So the refusal
  comes from a walk that resolves the target without consulting the
  condition, and treats the miss as a required target.

The likely site is the pre-flight discovery walk in
`darkmatter/lib/src/markdown/compose/preflight/collect.rs`, which is
condition-blind on purpose: it must find every command a child could run so
all of them are approved before anything runs. It resolves each inclusion
target and returns any failure that `transclusion::skips_unresolved` does not
excuse. The implementation confirms the site, and every other walk that
resolves an inclusion ahead of composition, before changing anything.

## Decisions

### 1. A false guard means the target is never needed

A `::file`, `::code`, or `::url` directive is **guarded** when it carries a
`when=` option, or sits inside a `::block`, `::map`, or `::filter` region that
has one. When any guard on a directive evaluates to false:

- the directive is removed from the output;
- its target is not resolved, read, or fetched;
- a target that is missing, empty, `null`, or otherwise unresolvable is not an
  error and not a warning.

A guard that evaluates to true changes nothing: the target is then required
exactly as an unguarded one is, with today's errors, recoveries, and codes.

A guard that cannot be evaluated (it fails, or it waits on a value a dry run
defers) keeps today's behavior for that case. This fix does not turn an
evaluation failure into a skip.

### 2. Discovery stays condition-blind for what exists

The approval rule is unchanged: a command in a child that exists is discovered
and must be approved even when its guard is false at discovery time. What
changes is the miss. When a condition-blind walk cannot resolve the target of
a guarded directive, it records nothing for that site and continues. There is
nothing to approve in a file that is not there.

If the guard later evaluates to true during composition and the target still
does not resolve, composition reports the missing target as it does today.
Nothing is approved late: a target that appears between discovery and
composition is refused by the existing `NotPreApproved` check.

An unguarded directive is untouched by this decision (row 11).

### 3. Quoting does not change what a nullable target means

`::file "{{x}}"` and `::file {{x}}` behave the same in every case. Quotes are
how an author writes a path with spaces; they carry no other meaning. When the
whole target is one interpolation that evaluates to `null` or to an empty
string:

- under a false guard, the directive is skipped silently (decision 1);
- with no guard, or under a true guard, it is skipped with the existing
  nullable-target warning, as the unquoted form is today.

A target that is empty as written (`::file ""`) remains `directive/malformed`.
That is an authoring mistake, not a value.

### 4. A false guard silences the nullable-target warning

Row 2 warns today even though the author guarded the directive. Under
decision 1 the target is never needed, so the warning goes. The block-guarded
form (row 1) already behaves this way.

### Dead conditions

A guard that is false for every input (the literal `false`, or a constant
expression such as `1 > 2`) makes its directive dead code. That is worth
telling the author about, and it is a different finding from a missing file.

The classification tree already reserves `condition/always-false` ("a
condition that can never be true"); it has no producer and no template today.
This fix activates it for inclusion guards only:

- raise `condition/always-false`, severity `warn`, when a `when=` on a
  `::file`, `::code`, or `::url` directive, or on a `::block` that contains
  one, is a constant that evaluates to false;
- the event's location is the guard, and its detail names the directive kind;
- raise it once per guard, whether or not the target exists;
- a guard that reads any document value, function, or global is not constant
  and never raises it.

Conditions elsewhere (lifecycle `when:`, loop conditions, a `::block` with no
inclusion inside) stay out of scope, as does `condition/always-true`.

Because the code is new to the active surface, the work includes its template
under `darkmatter/user-events/condition/always-false/event.md`, its entry in
the compose diagnostic codes so `--deny` can select it, DMLS completion for
it, and a `docs/` example.

## Requirements

1. Rows 2 through 8 and row 10 of the table produce the decided outcome from
   `md compose`, from `claudine compose`, and from a Claudine dry run.
2. Rows 1, 9, and 11 are unchanged.
3. For every failing row, the same directive with a guard that evaluates to
   true still fails as it does today, with the same code and location.
4. `::file`, `::code`, and `::url` are all covered, in the document body, in a
   transcluded child, and inside a `::map` or `::filter` body.
5. A child that exists under a false guard is still walked for approval: a
   `::shell` command inside it is refused without approval, as today.
6. A guard that fails to evaluate, or that a dry run defers, is reported as it
   is today.
7. Every reader agrees. `md validate refs`, `md graph`, the pre-flight walk,
   the engine, and a dry run give the same verdict for a guarded missing
   target. Add the rows to the entry-point parity matrix.
8. `condition/always-false` is raised as "Dead conditions" describes, appears
   in machine output with its location, is selectable with `--deny`, and does
   not change the exit status unless denied.
9. `darkmatter/docs/topics/transclusion.md` and the conditions section of
   `darkmatter/docs/topics/darkmatter-expressions.md` state the rule with a
   short example of "include this file only if it exists". The `darkmatter`
   repo skill and the `use-darkmatter` caller skill are updated where they
   describe guarded inclusions.

## Tests

- A crate-level table test over rows 1 through 11, asserting the composed
  text, the warnings by code, and that no read of the missing target was
  attempted (through the read set).
- The same rows with each guard flipped to true, asserting today's failure.
- One spawned-CLI test per directive kind for wiring, including the JSON
  envelope for a `condition/always-false` warning.
- A pre-flight test for requirement 5, beside the existing condition-blind
  approval tests in `collect.rs`.
- A Claudine dry-run test for rows 3 and 5.

The review prompt itself gets no test. Prompts are not part of the test
suites; the dry runs in the next section are its verification.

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

It uses the unquoted target inside a block because that is the only form that
composes when the brief is absent (row 1). After the fix lands, the last step
of this work returns to that prompt and writes the inclusion in the direct
form:

```md
::file "{{focus}}" when="focus && file_exists(focus)"
```

The heading and the two introductory sentences stay in a `::block
when="focus"` above the directive. Verify both cases with a dry run of
`claudine compose prompts/_reviews/feature-review.md`: a spec with no
`review-focus.md` (the section is absent and nothing warns) and
`2026-11-30-log-entries` (the brief is inlined).

Search `prompts/`, `darkmatter/prompts/`, `claudine/prompts/`, and the caller
skills under `docs/use-skills/` for other inclusions that were written around
this defect, and report what was found. Change one only when it used a
workaround for a missing or nullable target.

## Non-goals

- Changing whether an unguarded missing target fails or warns. That default
  belongs to `2026-11-16-warn-or-error`.
- Editor diagnostics for a guarded missing target. DMLS does not evaluate a
  document's guards, and its current behavior for these directives stays.
- `condition/always-true`, and `condition/always-false` outside inclusion
  guards.
- Links and images under a false block, which already compose (row 9).
