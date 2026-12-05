---
kind: fix
created: 2026-12-05
status: human-in-the-loop
area: darkmatter
owner: Ken Snyder <ken@ken.net>
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-05"
review-iterations: 0
implemented: false
needs-rulings: true
required-rulings:
    - Choose how composed Markdown frontmatter preserves file references when saved and read again.
    - Choose what spelling a document's own lazy file value shows.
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

# Repository-relative spelling for resolved file values

## Problem

A prompt should be able to ask whether its input file has uncommitted
changes:

```yaml
$schema:
    spec: file(required;eager)
dirty: "{{ contains(ctx.dirty_files, spec) }}"
```

Today a caller can supply `spec=darkmatter/docs/x.md` and get `false` even
when that file is dirty. The Git list contains `darkmatter/docs/x.md`.
The resolved caller value is `/home/me/rusty-biscuit/darkmatter/docs/x.md`.

The draft recorded these observations from the installed `md` in a
throwaway Linux repository on 2026-12-05. `claudine compose --dry-run`
agreed on the first row.

| Source of the value | Written as | Observed value |
| --- | --- | --- |
| Caller at the repository root | `spec=sub/mod.md` | Absolute path |
| Caller in `sub/` | `spec=mod.md` | Absolute path |
| Document in `docs/`, eager file | `./target.md` | `docs/target.md` |
| Document, eager file | `sub/mod.md` | `sub/mod.md` |
| Document, lazy file with a missing target | `out/new.md` | `out/new.md` |
| Git change list | | Repository-relative path |

The document rows describe those examples. Darkmatter's
[`normalize_frontmatter`](darkmatter/lib/src/markdown/schemas/mod.rs) API,
which rewrites eligible document-authored values, also documents a
document-relative result. Under this specification, composition shows the
same repository-relative spelling for resolved values from either source.

## Decision

The author chose this design on 2026-12-05. A resolved local `file` value
has a **spelling** for text and an **identity** for file access. Its identity
includes the selected absolute path and the context that selected it. For
example, a caller in `/work/repo/sub` who supplies `spec=mod.md` sees
`sub/mod.md`. A receiving prompt in `docs/` still opens
`/work/repo/sub/mod.md` when `docs/sub/mod.md` also exists.

| Consumer | Behavior |
| --- | --- |
| Body prose, effective frontmatter, lifecycle messages, comparisons, and string functions | Use the spelling. The example's `contains` compares two instances of `sub/mod.md`. |
| File operands of `absolute()`, `relative()`, `file_exists()`, `frontmatter()`, `load_data()`, `link()`, and `code_link()` | Use the identity and keep each function's existing return and error contracts. |
| File operands of lifecycle actions, flow-control directives, and transclusions such as `::file {{ spec }}` and `::code {{ spec }}` | Use the identity and apply the same checks as for a file selected at that site. Reference checks and execution must select the same file. |
| A direct copy, including a nested member or list item, a lifecycle `set`, and a whole-value `with:` expression | Carry the identity with the spelling. |
| A string operation that builds new text, such as concatenation | Use the resulting text. A later file operand resolves it through ordinary lookup from the site that supplied it. |

Track identity for each value occurrence. Two equal strings can have
different origins, and a plain string equal to a file's spelling still uses
ordinary lookup. Replacing or deleting a value also replaces or removes its
identity. Keep this invariant when a list is reordered, a mapping is
merged, or an interpolation copies part of either.

### Which repository supplies the spelling

Use the launch checkout captured for the composition request, which also
supplies `ctx.repo_root` and the Git file lists. A linked worktree uses its
own root. A document in a different checkout keeps its own resolution
context and still shares the launch checkout's Git view.

For a selected path in the launch checkout, show the Git-style
repository-relative spelling with `/` separators. Keep the selected checkout
entry's name. For example, a tracked file symlink inside the checkout is a
Git entry at the link's path, even when the real target has a different name.
The spelling describes the selected path and grants no permission to follow
it. File access still checks where the path leads, including through symlinks
and Windows junctions, under the existing boundary and permission rules.

A selected file outside the launch checkout, or in another checkout such
as a nested repository or submodule identified by the request, keeps an
absolute spelling. Without a launch checkout, local spellings are absolute.
For an unprobed lazy candidate, use its planned path and the checkout
information already available to the request. A later probe applies the
usual boundary checks. Use forward slashes wherever they preserve the
filename, including drive-letter paths on Windows. Keep a faithful native
spelling for a filename that would change under conversion.

The four Git file lists use the same separator convention. Their entries
keep the names and case Git reports. Comparison remains a case-sensitive text
comparison, so two different names that reach the same file do not match each
other. Remote values keep their existing URL handling. `ctx.cwd`,
`ctx.repo_root`, the other `ctx.*_root` values, `absolute()` results, and the
local destinations produced by `link()` and `code_link()` keep their
absolute-path contracts.

### When a file gets an identity

Apply the spelling after the effective schema selects a file and existing
lookup selects its target. A caller setter resolves from the launch
directory, a document value or default from its source context, and a
`with:` value from the document that wrote it. Retain the caller's raw text
and captured origin for preparation against a fresh schema. A child that
receives an already selected file uses that identity during any checks its
own schema requires.

Eager files still require an existing regular file. Make a resolved eager
value available to frontmatter expressions that consume it, including the
`dirty` example, while preserving the existing rules for values awaiting
interpolation or shell output. Caller and `with:` values already eligible
for lazy binding still select the first planned candidate without an
existence check, and still reject recursive references that need a search
to select a file. Document-owned lazy values keep their current literal
text and resolve when a consumer uses them. For example, a document
declaring `out: file` can keep `out: ./out/new.md` before the file exists.
This preserves authoring-relative lookup and the use of recursive lazy
references at an operation that can actually search.

Apply the rule at each selected file leaf, including lists, mappings,
defaults, and selected union arms. Ordinary strings, absent or null values,
and ambiguous file-or-string values keep their existing behavior.
Schema selection, `match(...)`, completion, and diagnostics keep the
original origin and use the selected path where needed. Passive checks gain
no new probes or effects. Use the captured request context and the
[biscuit-file reference resolver](biscuit-file/docs/topics/file-references.md)
for path planning and containment. Reuse work already done to resolve the
value or observe the checkout.

### How a child receives the file

A child starts with its own frontmatter. Apply the existing precedence and
the single `isolated` rule for parent state. A property that passes to the
child carries its identity, and an explicit input that replaces it carries
its own origin or identity. Apply this to `proxy`, `prep`, sequence and group
tasks, and transclusion. Inline and referenced sequences carry an already
selected file the same way. A relative input authored inside a referenced
file still follows that file's declared authoring context.

Keep the identity through retry, resume, and loop reuse while the binding
remains live. Fresh preparation continues to evaluate new document inputs
and validate against the active schema. A document can change or override a
binding through the usual state rules.

## Author rulings from 2026-12-05

### Shell commands receive the spelling

A shell placeholder passes the spelling. Its working directory and approval
rules are the usual ones for that command. Use `absolute(spec)` for a command
that may run below the launch root or elsewhere. For example, in a Claudine
`start` event:

```yaml
start:
    - shell: 'wc -l -- "{{ absolute(spec) }}"'
```

A command known to run at the launch root can use `{{ spec }}`. Review
shipped prompts and lifecycle, frontmatter, body, and sequence shell sites
that use resolved file values. Update commands when their working directory
cannot resolve the new spelling. Commands approved by exact text can require
a new approval when their rendered arguments change.

### Mutations store a reference that selects the same file

When an action stores a resolved file as structured data, use the context
from which a later read of the destination would resolve it. For example,
`set_frontmatter(other, "spec", spec)` writes a reference to the file bound to
`spec`. The table assumes the destination is `docs/other.md` in the launch
checkout and that the bound file is `/work/repo/sub/mod.md`.

| What a read from the destination would select | Stored value |
| --- | --- |
| `sub/mod.md` selects the bound file | `sub/mod.md` |
| `sub/mod.md` selects another file or would plan a different location for a missing lazy file | `&/sub/mod.md`, verified against the destination's repository |
| The destination belongs to a different repository, or neither relative form can name the bound file | A faithful absolute reference, verified from the destination |

Use the same rule for each resolved file leaf in frontmatter and other
structured mutation data, including lists and mappings. The check must
cover both eager lookup and planning a missing file where applicable. File
operands still go through the existing mutation-root checks. For example,
the absolute fallback can preserve a value written to a file in a nested
checkout within the mutation root. An action targeting a sibling checkout
outside that root still fails before writing. Free text written by an
action uses ordinary text interpolation. If no faithful reference can be
written, fail before making the edit. Use a registered
file-reference error with structured detail identifying the destination
and the value's location. If a new error code is needed, add the editor
completion and validation and an example using `err.code` in a failure event.

In the same launch checkout, reading either stored relative form through
a file schema gives the same repository-relative spelling after resolution.
Raw text consumers see the stored spelling, including `&/` when used.
The guarantee is checked at write time. If a new file later makes a plain
relative reference point somewhere else, use an explicitly repository-rooted
reference for the durable name.

## Open Questions

### What should composed Markdown export for a resolved file?

`md compose --frontmatter` prints the effective frontmatter as Markdown,
including when that Markdown is carried inside a JSON or YAML report.
Library callers can also serialize a composed document. If the prompt in
`docs/` received `/work/repo/sub/mod.md` and has a neighbor at
`docs/sub/mod.md`, saving an export with `spec: sub/mod.md` in `docs/`
and composing it again can select the neighbor. The in-memory identity
is gone at that point, and stdout can be saved anywhere.

1. **Recommended: export a self-contained file reference.** Emit
   `spec: /work/repo/sub/mod.md` in serialized frontmatter whose destination is
   unknown. In-memory values and composed body text still show `sub/mod.md`.
   **Pros:** a saved document can be read again from a different directory in
   the same checkout and still name the same file. The existing flag suffices.
   **Cons:** the exported property can differ from the in-memory value, and
   the export includes a machine-specific path. Prefer this because the
   current contract describes composing an already composed value again as
   stable, and callers can already save this output as Markdown.
2. **Export the visible spelling.** Emit `spec: sub/mod.md` in the
   frontmatter and define the export as a snapshot of the values readers saw.
   **Pros:** the output matches interpolation and Git lists and avoids
   exposing an absolute path for in-checkout files. **Cons:** a saved
   snapshot can select a different file on reuse. Document that limitation
   and show how to export an explicit absolute reference when the next run
   needs a stable target.

### What does a document's own lazy `file` value show?

A lazy `file` value may name a file that does not exist yet. "When a file gets
an identity" above keeps a document's own lazy value exactly as written, which
is an exception to repository-relative spelling. In `docs/prompt.md`:

```yaml
$schema:
    out: file
out: ./notes.md
changed: "{{ contains(ctx.dirty_files, out) }}"
```

`changed` is `false` even when `docs/notes.md` has uncommitted changes.

1. **Recommended: respell values that start with `./` or `../`.** `out` shows
   `docs/notes.md` and keeps its identity. Other lazy values stay as written.
   **Pros:** the location of these two forms is known without searching, so
   the Git comparison works and no file needs to exist. **Cons:** lazy values
   follow two spelling rules.
2. **Keep every document-owned lazy value as written.** **Pros:** one simple
   rule for lazy values, and authored text never changes. **Cons:** the
   example stays `false`, and the author must compare
   `relative(out)` or write the repository-relative text by hand.
3. **Respell every document-owned lazy value to its first planned location.**
   **Pros:** one spelling rule for all local files. **Cons:** a value with
   nothing in front of it, such as `notes.md`, can no longer fall back to the
   repository root later, and recursive references still need an exception.

## Documentation to update with the implementation

- Darkmatter's schema validation, frontmatter interpolation, expressions,
  lifecycle file actions, transclusion, and CLI compose output references.
  Replace the old absolute effective-value promise and show both a direct
  typed operand and a shell example.
- Simplified Schema's file type reference. Describe parsing and validation
  there, and refer readers to Darkmatter for the spelling its composition
  produces.
- Darkmatter's context variable catalog. Describe the dirty, staged,
  untracked, and dirty source-code lists as repository-relative in
  `darkmatter/schemas/partials/context-variables.yaml`. Run `just shipped-schemas`
  to regenerate the shipped schemas and refresh the generated docs section
  from `md schema about`.
- Claudine's composition, flow-control, and sequence references. Show why a
  receiving document can safely use a passed file even with a same-named
  neighbor.
- The affected package overviews, repository skills, and caller skills,
  including the OS skill's current statement about native effective paths.
  Publish the changed caller skills with `just publish-skills`.

## Acceptance criteria

1. The dirty example returns `true` for a changed file supplied by an
   implicit relative, explicit relative, or absolute caller reference from
   the root or a subdirectory. A clean file returns `false`. Staged,
   untracked, and dirty source-code comparisons follow the same convention.
   Check both `md compose` and `claudine compose`.
2. Eager caller values, document values and defaults, and `with:` values
   resolving to the same in-checkout entry display the same spelling.
   Check a nested file leaf, a file-or-string ambiguity, and an ordinary
   string with the same text. When a root union enforces `match(...)`, it
   still judges the selected path. Caller lazy values still bind without a file.
   A document-owned lazy reference keeps its authored text and lookup rules.
3. In a receiving document that has a same-named neighbor, `absolute(spec)`,
   a transclusion, and a file action address the bound path. A plain string
   with identical text still follows ordinary lookup. For a missing lazy
   candidate, `file_exists(spec)` returns false even when the neighbor exists.
   Verify that a file action using identity cannot escape the mutation root.
4. Cover an inherited file in a proxy and a transclusion, inline and
   referenced sequence tasks, and a reused binding on retry or loop.
   Confirm that an isolated value stays with the parent unless explicitly
   supplied, and replacing the binding cannot reuse a stale identity.
5. A linked worktree uses its own root. An outside file, a file in a known
   separate checkout, and a file in a run without a repository display
   absolute paths. Cover a symbolic link or junction boundary, and use a
   drive-letter caller value on native Windows to check `/` separators and
   Git list membership.
6. A shell command at the launch root receives the spelling. A migrated
   command run below the root uses the absolute path. Preflight and
   execution agree on the arguments and apply the existing approval rules.
7. Persist and reread a structured file leaf from an unshadowed destination,
   a shadowed destination, a destination whose lookup would plan a
   different missing file, and a destination where `&/` means another
   checkout. Verify the stored strings and the file selected on the next
   read.
8. Verify the chosen export contract with an output saved beside a
   same-named neighbor, using Markdown and the same Markdown inside a data
   report.

## Out of scope

- Changes to which entries the Git file lists contain, or how changed paths
  are attributed to packages and package areas.
- Changes to the file reference grammar, shell working directories, or
  permissions.
