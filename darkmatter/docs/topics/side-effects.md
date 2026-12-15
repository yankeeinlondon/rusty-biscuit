---
kind: canonical-documentation
---
# Side Effects

> **Status: v1 catalog implemented.** The frontmatter, file/directory, and
> host-policy-gated network verbs ship as `darkmatter::effects::EffectEngine`.

Side Effects are the counterpart to the read-only [Expression Engine](./darkmatter-expressions.md).
Where expression functions only *report* on state, side effects **mutate**
external state — but only through a small, deliberately safe catalog governed
by hard boundaries.

## Relationship to the Expression Engine

| | Expression functions | Side effects |
|---|---|---|
| Purpose | read / report | mutate |
| Runs during `md compose`? | yes | only from a [lifecycle event](./lifecycle/index.md) action |
| Invoked by | the compose pipeline | a lifecycle host (`md compose`, Claudine) |
| Module | `compose::expression` | `effects` (separate) |

Evaluating an expression does not call the effects engine. Its operations
run only as actions of a [lifecycle event](./lifecycle/index.md), which a host fires at well-defined
moments. `md compose` is such a host, so an `ensure_file` in `initialize` can
create the file the body then includes:

```yaml
initialize:
    - ensure_file: ["notes.md", "# Notes"]   # creates notes.md only if it is missing
```

`md render`, `md schema validate`, DMLS, and the library compose API without
a lifecycle host do not dispatch these operations. Darkmatter owns the
engine; the host drives it.

The lifecycle [`edit`](./lifecycle/index.md#editing-a-file-edit) action is not
one of these verbs, but it can also create a file: it creates a missing target
(and its parent directories) before opening it in the user's editor, under the
same rules for choosing and checking its target.

This boundary concerns the effects engine. Composition can also execute
shell directives when enabled; see [the compose command](../cli/compose.md)
for that separate behavior. Schema validation and editor requests never
execute either kind of operation.

## The Read/Write Seam

A side-effect call such as `set_frontmatter(@spec.md, "status", upper(env.AGENT))`
reuses the **same lexer/parser** as expression functions. The split is enforced
at evaluation, not syntax:

- side-effect **arguments** are evaluated by the read-only expression evaluator
  (so `upper(...)`, `frontmatter(...)`, and `{{ }}` interpolation work inside
  arguments)
- the evaluated arguments then **bind** to the verb's typed signature, by the
  same rule as an expression-function call, before anything is written. A
  value that fits no signature stops the action with the expression layer's
  call-binding error, naming the argument; the engine is never called, and
  `no_error` does not hide it. The engine receives the bound values, so a
  number given for a text parameter arrives as its text, and the selected
  signature picks the `ensure_file` form:

  ```yaml
  composed:
      - ensure_file: ["count.txt", 3]                # writes the text 3
      - merge_frontmatter: ["doc.md", "{{ 5 }}"]     # fails before writing: obj must be an object
  ```

- only the outer **dispatch** mutates

## Safety Boundaries

Both enforced inside Darkmatter, both configured by the host:

1. **Mutation root** — filesystem writes outside the configured root are
   hard-refused (`EffectError::OutsideMutationRoot`). Containment compares
   where paths lead on disk: the deepest existing ancestor of a target is
   canonicalized, so a symlink inside the root that points outside it is
   refused, and a sibling such as `/work/repo-old` is not inside `/work/repo`.
2. **Host allowlist** — network effects are refused unless the target host is
   allowed; the allowlist defaults to **deny-all** (`EffectError::HostNotAllowed`).

### Lifecycle targets versus the engine's own paths

The engine and a lifecycle host use paths differently:

| Caller | How a relative path is read | Who checks the root |
|---|---|---|
| A lifecycle action (`md compose`, Claudine) | as a [file reference](./file-referencing.md) from the document that wrote the action: an existing file is the one a read would find, a missing one is created where that read looks first (beside the document for `notes.md`) | the lifecycle executor, before anything is opened or created, and the engine again when it writes |
| A direct caller of `EffectEngine` | joined to the engine's mutation root | the engine |

A lifecycle host builds its engine with the working tree the command was
launched in as the mutation root: the top level of the Git repository or
worktree containing the launch directory, or that directory outside a
repository. The executor hands the engine an absolute, already checked
target, so the root is only a boundary and never the base of a relative
path. The full rules, with examples, are in
[Where file actions write](./lifecycle/index.md#where-file-actions-write).
A program that drives `EffectEngine` itself keeps the root-relative API:
`ensure_file("notes.md")` writes `<root>/notes.md`.

## Resolved `file` values in actions

A property whose schema selects a file has a repository-relative
**spelling** (`sub/mod.md`) and the **identity** of the file it selected (see
[File values in expressions](./darkmatter-expressions.md#file-values-in-expressions)).
An action uses each where it fits, so a receiving document can act on a
caller's file even when it has a same-named neighbor of its own.

**As the file an action works on,** a bound value uses its identity.
`set_frontmatter(spec, 'status', 'ready')` writes the file the caller
selected, never `docs/sub/mod.md` beside the receiver. The mutation root still
applies: a bound file outside the working tree, such as one in a sibling
checkout, is refused before anything is written.

**As a value written into structured data,** the action stores a reference
that selects the same file when it is later read from the destination. With
the bound file `/work/repo/sub/mod.md` and the action
`set_frontmatter(other, 'spec', spec)`:

| When a read from the destination would… | Stored value |
|---|---|
| select the bound file through `sub/mod.md` | `sub/mod.md` |
| select another file through `sub/mod.md` (for example `docs/other.md` beside its own `docs/sub/mod.md`), or plan a different location for a file that does not exist yet | `&/sub/mod.md`, rooted at the destination's repository |
| not reach the file by either form (the destination is in another repository) | the file's absolute path |

The same rule applies to every file leaf of the written value, including list
items and nested mappings, and to the frontmatter writers (`set_frontmatter`, `merge_frontmatter`,
`append_frontmatter`, `prepend_frontmatter`) and `append_jsonl`.
The check runs when the value is written; a file created later can still make
a plain relative reference select something else, so write `&/sub/mod.md`
yourself when a stored reference must keep naming the root file. When no
reference can name the file, the action fails before writing with
`system/file/unrepresentable-reference` (see
[Errors in actions written as calls](./lifecycle/error-handling.md#errors-in-actions-written-as-calls)).
Free text that an action writes, such as an `append_line` message, is ordinary
interpolation and shows the spelling.

**In a shell command,** a placeholder passes the spelling. That is right for a
command that runs at the launch checkout's root. For a command that may run
below the root, or anywhere else, pass the absolute path:

```yaml
composed:
    - shell: 'wc -l -- "{{ absolute(spec) }}"'
```

Approval sees the same arguments the command runs with. A command approved by
its exact text needs approving again when the rendered arguments change.

## v1 Catalog (summary)

- **Frontmatter (shipped):** `set_frontmatter`, `merge_frontmatter`,
  `delete_frontmatter`, `increment_frontmatter` / `decrement_frontmatter`,
  `append_frontmatter` / `prepend_frontmatter`
- **File & directory (shipped):** `ensure_file` (with an
  `ensure_file_with_content` two-arg form), `ensure_dir`, `append_line`,
  `append_jsonl`. Whole-file writes replace the file atomically; the two
  append verbs write through an append-mode handle instead, so concurrent
  appenders (parallel sequence members, separate processes) never lose a line.
- **Network:** `http_post(url, body)` posts a body and returns an object with
  `status` and `body`. It is host-allowlist gated and deny-all by default.

The frontmatter verbs rewrite the document's whole frontmatter block, so
comments and authored layout in it are not kept. Nested values are indented
with the preference Sniff resolves for the target file (its `.editorconfig`
and repository conventions; `sniff repo indent` shows it), or four spaces,
with a warning, when that cannot be resolved. A call that changes no value
does not write the file at all, so its authored bytes stay as they are: setting
`title` to the value it already holds, merging values that already hold, or
deleting a property the document does not have. Such a call resolves no
indentation preference and re-hashes nothing, and it returns what it would
have returned after a write.

Markdown frontmatter writers re-hash a `hash:` property automatically by
default. Full-file overwrite and deletion are expressly out of scope for v1.

`http_post` uses the same `biscuit-file` fetch policy as compose remote reads,
so denied hosts are rejected before any network request is attempted.

## See Also

- [Darkmatter Expressions](./darkmatter-expressions.md)
- [Context Variables](state-management/context-variables.md)
- [Lifecycle Events](./lifecycle/index.md)
