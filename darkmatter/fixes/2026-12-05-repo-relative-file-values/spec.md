---
kind: fix
created: 2026-12-05
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
reviewed: false
implemented: false
needs-rulings: false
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

# File values inside the repository are repository-relative

## The rule

A path to a file inside the repository is reported as a repository-relative
path with `/` separators. This applies to a `file` property as much as to
`ctx.dirty_files` and its siblings.

## Problem

A prompt cannot ask whether the file it was given has uncommitted changes:

```yaml
$schema:
    spec: file(required;eager)
dirty: "{{ contains(ctx.dirty_files, spec) }}"
```

`dirty` is always `false` when `spec` is supplied by the caller. The Git lists
hold `darkmatter/docs/x.md`; `spec` holds
`/home/me/rusty-biscuit/darkmatter/docs/x.md`.

## Observed behavior

Measured on Linux on 2026-12-05 with the installed `md`, in a throwaway
repository. `claudine compose --dry-run` agreed on the first row.

| Source of the value | Written as | Effective value |
| --- | --- | --- |
| caller (`key=value`), launched at the root | `sub/mod.md` | absolute path |
| caller, launched from `sub/` | `mod.md` | absolute path |
| document frontmatter, document in `docs/`, `file(eager)` | `./target.md` | `docs/target.md` |
| document frontmatter, `file(eager)` | `sub/mod.md` | `sub/mod.md` |
| document frontmatter, lazy `file`, missing target | `out/new.md` | `out/new.md` |
| any entry of `ctx.dirty_files` | | repository-relative |

So caller-supplied values break the rule, and document-written eager values
already follow it.

`darkmatter/docs/inline/schema-validation.md` ("Schema-selected `file` value
materialization") says the stored effective value is an absolute native path,
for document defaults too, while one of its own examples shows a relative
result. `simplified-schema/docs/topics/language/types.md` ("Files") says the
same about absolute paths. Both pages change with this fix.

The caller projection is `CallerProjection` and `resolve_caller_file_value` in
`darkmatter/lib/src/markdown/compose/schema_validation.rs`. Its separate
"portable presentation" value only converts separators; it is still absolute.

## Decision

The author chose this design on 2026-12-05: **show the repository-relative
path, and remember the exact file.**

A materialized local `file` value has two parts:

- **spelling**: what an author sees
- **identity**: the absolute location the value was resolved to

| Reader | Receives |
| --- | --- |
| body and frontmatter interpolation | spelling |
| expression comparisons and string functions, including `contains` | spelling |
| lifecycle messages and `when:` guards | spelling |
| file functions (`frontmatter`, `file_exists`, `relative`, `link`, ...) | identity |
| side effects that read or write the file | identity |
| `::file` and `::code` targets built from the value | identity |
| `proxy`, `prep`, sequence tasks, retries, loops | both, passed together |

Identity is what stops a handoff from reaching a different file. A plain
`sub/mod.md` is looked up beside the receiving document first and at the
repository root second, so a same-named file beside that document would
otherwise win.

### Which repository

The spelling is relative to the root of the caller's launch repository, the one
`ctx.repo_root` and the Git file lists describe. In a linked worktree that is
the worktree's own root.

These keep an absolute spelling:

- a file outside that repository, including one in another checkout
- a run with no repository

Remote URLs are unchanged.

### Values that stay absolute

`ctx.repo_root`, `ctx.cwd`, the other `ctx.*_root` properties, `absolute()`,
and link destinations that `link()` and `code_link()` produce today.

### Handwritten values

Document-written `file` values follow the same table, so they gain an identity
too. Their spelling does not change from what the table above records.

`string` properties are never rewritten, as today.

## Rulings

Both were decided by the author on 2026-12-05.

### 1. A shell command receives the spelling

`{{ spec }}` in a shell command is the repository-relative spelling, like every
other string, wherever the command runs. A command that runs outside the
repository root writes `{{ absolute(spec) }}`:

```yaml
start:
    - shell: "wc -l {{ spec }}"              # run at the repository root
    - shell: "cd docs && wc -l {{ absolute(spec) }}"
```

The implementation finds shipped prompts whose shell commands receive a `file`
value away from the root and updates them.

### 2. A mutation never writes a path that names a different file

`set_frontmatter(other, "spec", spec)` stores text. It writes the plain
repository-relative path, except when that path would resolve to a different
file from the destination document. It then writes the repository-root form,
which starts with `&/`:

| Beside `docs/other.md` | Stored value |
| --- | --- |
| no `docs/sub/mod.md` | `sub/mod.md` |
| a `docs/sub/mod.md` exists | `&/sub/mod.md` |

Read back through a `file` property, either value has the spelling
`sub/mod.md`. Read as plain text, the `&/` form does not match a Git list
entry. The rule covers every mutation that stores a `file` value, including
values inside lists and mappings.

## Documentation

- `darkmatter/docs/inline/schema-validation.md`,
  `darkmatter/docs/inline/fm-interpolation.md`, and
  `simplified-schema/docs/topics/language/types.md`: replace the absolute-value
  contract.
- `darkmatter/docs/topics/state-management/context-variables.md`: say that the
  dirty, staged, untracked, and dirty source-code lists are
  repository-relative. The source is
  `darkmatter/schemas/partials/context-variables.yaml`; regenerate with
  `just shipped-schemas`.
- `claudine/docs/topics/composition.md` ("Caller File Provenance and
  Materialization") and `claudine/docs/topics/flow-control/flow-control-reference.md`.
- The affected repository and caller skills.

## Acceptance criteria

1. In the problem example, `dirty` is `true` for a changed file however the
   caller spelled it: implicit relative, explicit relative, or absolute, from
   the root or a subdirectory.
2. The same holds for `ctx.staged_files` and `ctx.untracked_files`.
3. A proxy target receives the same file when a same-named file sits beside it.
4. File functions and side effects act on the identity from any document
   location.
5. A file outside the launch repository, and any file when there is no
   repository, keeps an absolute spelling.
6. Spellings use `/` on every OS, and Windows tests cover a drive-letter caller
   value.
7. Behavior matches between `md compose` and `claudine compose`.
8. A shell command receives the spelling, and no shipped prompt passes a `file`
   value to a command that runs where that spelling does not resolve.
9. A mutation stores `&/sub/mod.md` when the plain path is shadowed beside the
   destination and `sub/mod.md` otherwise, and both read back as the same file.

## Out of scope

- The content of the Git file lists, which matched `git status` for every state
  checked.
- Package attribution by string prefix in `ctx.dirty_packages` and its
  siblings, fixed separately in
  `darkmatter/lib/src/markdown/compose/context/capture/changes.rs`.
