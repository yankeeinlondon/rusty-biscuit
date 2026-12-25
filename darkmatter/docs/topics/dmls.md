# DMLS: File References in the Editor

DMLS, the Darkmatter language server, resolves a file reference the same way
`md compose` does when you run it from the repository root. A reference that
composes is a working link in your editor; one that fails to compose is
flagged. That holds for every reference form Darkmatter accepts (`./`, bare,
`&`, `^`, `@`, `~`, `{{VAR}}`, and absolute; see
[Local File Referencing](./file-referencing.md)), wherever the reference
appears:

- Markdown links (`[setup](^setup.md)`), including `#anchor` completion and
  missing-anchor checks against the target document
- `::file`, `::code`, and `::toc-linking` targets
- `$schema` and `file(...)`-typed frontmatter values, and `prologue` and
  `epilogue` paths

```markdown
<!-- repo/area/pkg/docs/guide.md -->
[setup](./setup.md)          <!-- beside this document -->
::file &README.md            <!-- the repository root's README.md -->
::toc-linking ^CHANGELOG.md  <!-- the package's, else the area's, else the root's -->
::code {{NOTES}}/snippet.rs  <!-- NOTES as the editor's environment defines it -->
```

Links and directive targets get a clickable link and go-to-definition when
the target exists, and a broken-path diagnostic when it does not. The one
exception is a directive target containing `{{ … }}`, such as the `::code`
line above: DMLS links it when it resolves but never flags it as broken,
because a `{{ … }}` target may be an expression only composition can
evaluate.

A `::toc-linking` target can be a fallback chain, and DMLS reads it the way
composition does: the first alternative that exists is the target, and a
chain ending in `false` that matches nothing is intentional, not broken.

```markdown
::toc-linking "&missing.md | &CHANGELOG.md"   <!-- links to CHANGELOG.md -->
::toc-linking "&NOTES.md | false"             <!-- no NOTES.md: renders nothing, no warning -->
::toc-linking "&a.md | &b.md"                 <!-- neither exists: one warning over the chain -->
```

The link and go-to-definition point at the selected alternative, hover names
it (or says the chain renders nothing), and a broken chain's diagnostic
carries the first alternative's failure class, as `md compose` reports it.

A directive target has no `#anchor` syntax. `::file guide.md#setup` names a
file called `guide.md#setup`, in the editor as in composition, so it is a
broken target unless that file exists. (A Markdown link's `#anchor` is still
an anchor.)

## One context per repository

To resolve a reference, DMLS needs a **file-resolution context**: the
repository root, its packages (for `^`), the `@` search roots, `HOME` (for
`~`), and the environment (for `{{VAR}}`). DMLS builds it with Darkmatter's
`build_resolution_context`, the same builder `md` uses (see
[Compose Requests](./compose-requests.md)).

| Where the document lives | Request directory (where `@` searches start) | Contexts built |
|---|---|---|
| Inside a Git repository | The repository root, even when your editor's workspace folder is above it or is a subfolder of it | One for the whole repository |
| Outside any repository | The document's own folder | One per folder |

Every document then derives its own current directory from the shared
context, so `./setup.md` in `docs/guide.md` still means `docs/setup.md`.

```text
repo/README.md          ┐
repo/docs/guide.md      ├─ one context, request directory repo/
repo/pkg/notes/todo.md  ┘
~/scratch/idea.md       ── its own context, request directory ~/scratch/
```

Outside a repository, `&` and `^` have nothing to anchor to and fail with
the `MissingContext` class; `./`, bare, `@`, `~`, and `{{VAR}}` references
still work.

## `HOME` and the environment are the editor's

DMLS reads `HOME` and the environment once, when the server starts, from the
process the editor launched it in. They stay fixed for the server's lifetime.
**Restart the server to pick up a change.**

This affects `{{VAR}}` references, `~`, and the `HOME` tier of `@`. A GUI
editor on macOS launched from the Dock or Finder does not run your shell
profile, so a variable you export in `~/.zshrc` may be missing:

```text
::file {{NOTES}}/inbox.md
  terminal: md compose      → resolves ($NOTES is set by ~/.zshrc)
  editor launched from Dock → broken (DMLS never saw $NOTES)
```

Launch the editor from a terminal, or set the variable where the editor's
launcher reads it.

## When the context is rebuilt

A context is cached until something that can change its answer happens.
Then it is dropped and rebuilt the next time a document needs it.

| You do this | DMLS drops |
|---|---|
| Create, change, or delete a file inside a repository, including a package manifest (`Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`) or `.git/config` | The contexts for that repository |
| Change DMLS's configuration | Every context |

Adding a manifest is enough to make a new package visible to `^`:

```text
repo/pkg/doc.md:   ::file ^pkg-only.md
repo/pkg/pkg-only.md exists, but pkg/ is not a package yet → broken
add repo/pkg/Cargo.toml as a member of the repository's workspace → resolves
```

Editors without a reliable file watcher (Neovim on Linux, for example) get
the same result when you save: DMLS lists the workspace again, re-reads the
documents it has already parsed, and treats each changed document or package
manifest it finds as a watched change. The same save marks every trigger
registry stale, so a schema file changed outside the editor is picked up. The
rescan does not read `.git/config`. [DMLS Indexing](../lsp/indexing.md)
describes the file list and the registries.

## When the context cannot be built

If the builder fails, for example because `.git/config` is corrupt and
repository discovery errors, the document gets **one error diagnostic at its
top** (`dm.context.build_failure`) naming the failure and the directory.
Nothing in the document is resolved: no document links, no go-to-definition,
no link or transclusion diagnostics, and no schema validation. DMLS never
guesses a path instead.

```text
error dm.context.build_failure (darkmatter.context)
file references are not resolved in this document (MissingContext):
repository discovery failed at `/work/repo/docs`: …
```

Repair the file. The watched change to `.git/config` drops the cached
failure, and the diagnostic clears. Without a file watcher, change a DMLS
setting or restart the server.

## Untitled buffers

A new, unsaved buffer has no folder. It borrows a repository's context when
your editor's workspace folders all lie in exactly **one** repository, and
it resolves as if it sat at that repository's root. With folders in two
repositories, or in none, the buffer gets the `dm.context.build_failure`
diagnostic and resolves nothing.

## Links resolve as composition does

A Markdown link resolves to the same file `md compose` would read, whether
or not that file is inside the folder you opened. Opening only `repo/docs/`
does not break `[t](../target.md)`, `[t](&target.md)`, or `[t](~/notes.md)`:
the link, go-to-definition, and hover all reach the existing file. A link to
a document you have open but not yet saved also resolves, unless a place
searched before it could not be checked (for example a symlink loop); that
link is reported broken with the `Io` failure class, as `md compose` would fail.

DMLS checks a link's `#fragment` only in workspace documents: Markdown files
in the workspace file list, and open buffers. It reads an unopened target the
first time a link to it needs checking, and reports no missing anchor until
the file list is ready. A fragment on a file outside the opened folder (or on
a non-Markdown file) is not checked, so it is never reported as a missing
anchor. Transclusion targets
and frontmatter file values are checked on disk, the way composition reads
them.

Hovering a link to a Markdown document shows its title, path, and heading,
followed by the target's **summary**: the first of its top-level frontmatter
properties `excerpt`, `summary`, `description`, and `about` that holds a
nonempty string. Nulls, numbers, lists, blank strings, and pending
`{{ … }}` or `$(…)` values are skipped, never shown as text. Links to other
files, and `[[wiki]]` links, show no summary.

```text
docs/setup.md frontmatter:  summary: Install the toolchain and run the first build.
hover over [setup](./setup.md) in another document:
  **Setup**
  → `/work/repo/docs/setup.md`
  Install the toolchain and run the first build.
```

## `$schema` and `file` values

A `$schema` string is looked up in the schema roots, not beside the document:
a bare name searches the folder `SCHEMAS_DIR` names, then the package's,
package area's, and file tree root's `schemas/` folders, then `~/schemas/`,
and the first one holding the file wins. An explicit `./` or `../` path
resolves from the document's folder only. The document link,
go-to-definition, hover, and validation always select the same file (see
[Schema roots](./schemas/definition.md#schema-roots)).

When the file does not exist, validation still reports it, but the link
opens the path the file would be created at (the first existing schema root
for a bare name, else beside the document). DMLS creates nothing. A
malformed reference, a missing anchor, an unreadable location, and a remote
URL get no link at all.

Hovering a value, rather than its key, explains the reference:

```yaml
$schema: review.yaml   # the target's description, the first 10 lines of its
                       # definition, and "Resolves to schemas/review.yaml";
                       # or the searched roots and the Missing: creation path
source: ./draft.md     # file(eager): "Resolves to …", or that the file does not
                       # exist yet and must exist at run time
```

A well-formed `file(...)` value whose file is missing is **not** an editor
diagnostic, even when the property is `eager`: you may not have written the
file yet. The hover says whether `md` will require it, and `md compose`
still fails on a missing `eager` file. A malformed reference, a missing
context, and an I/O failure remain diagnostics.

## Map and filter in the editor

DMLS analyzes `::map` and `::filter` regions without running them: it
highlights the callback and options, reports malformed headers, untyped or
unsuitable sources, pattern mismatches, and unsupported sort keys, and
completes and hovers locals using the same scope the composer uses. See
[DMLS diagnostics](../../dmls/docs/diagnostics.md) and
[features](../../dmls/docs/features.md).

## List documents in the editor

DMLS knows [list documents](./list-documents.md) (`kind: list`, and a
registered host's list kind such as Claudine's `kind: sequence`) from both
sides, without rendering one:

- **In the list file**, root keys complete from the built-in definition,
  and each structural problem (an unknown root key, a bad row or `name`, a
  reserved key, a malformed `template`, `$state`, or `$schema`) is an error
  with its active classification, such as `list/invalid-type`, ranged on the
  token or mapping at fault. The occurrence is available as `data.user_event`. Nothing a declaration names is read and no template
  runs; see
  [Checking a list without rendering it](./list-documents.md#checking-a-list-without-rendering-it).
- **In a document that reads it**, an uncontracted
  `load_data('./roster.yaml')` is typed from the list's declaration, so a
  callback over the rows completes the template keys and generated fields;
  see [Typing a list read in the editor](./loading-data.md#typing-a-list-read-in-the-editor).
- **In a lifecycle handler**, `err.code == '…'` completes the selected host's active codes, including list classifications.
  `err.detail.` completes the matching detail fields; see
  [Error codes in a handler](./lifecycle/host-artifact.md#error-codes-in-a-handler).

## Learn more

- [How DMLS resolves file references](../../dmls/docs/file-references.md):
  the editor-facing contract, including `$schema` lookup, the creation-path
  link, and failure classes on diagnostics
- [DMLS hover effects](../../dmls/docs/hover.md): every `$schema` and `file`
  value hover outcome, and the link summary
- [LSP architecture](../lsp/architecture.md#file-resolution-contexts): the
  context cache, its keys, and invalidation
- [DMLS diagnostics](../../dmls/docs/diagnostics.md#file-resolution-context-source-darkmattercontext):
  `dm.context.build_failure` and the `resolution_failure` payload
- [Compose Requests](./compose-requests.md): the library side, the
  `RequestSnapshot` and `build_resolution_context`
