---
kind: canonical-documentation
---
# File Reference Failures

When a file reference cannot be resolved, `md` says **why** with one stable
class. A link, an image, or a transclusion (`::file`, `::code`, `prologue:`,
a read-side function such as `frontmatter()`, …) carries the class in its
event's `detail.failure` field, which a lifecycle `failure` handler and a
[data output](../cli/data-contracts.md) can read; its message states the
problem in words instead. Other surfaces, such as an `md` file argument,
still print a `failure: <class>` line. Read the class, not the message, when
you script against `md`: the message's wording may change; the class does not.

```text
$ md compose esc.md

■ Error: Malformed Path for Transclusion: ../../outside.md (transclude/malformed-path)
┃
┃ The reference `../../outside.md` cannot name a file.
┃
┃ It leaves the file tree it is allowed to read. Name a file inside the repository or the document's folder.
┃
┃ esc.md
┃
┃   # T
┃
┃ ▶ ::file ../../outside.md
┃   ^
```

The same failure as data:

```json
{"reason": "relative_tree_escape", "reference": "../../outside.md", "failure": "invalid-reference", "certain": true}
```

`reason` is a token naming the specific cause (here, a `../` that climbs out
of the file tree), and `failure` is its class from the table below. A handler
can match either:

```yaml
failure:
    - when: "err.code == 'transclude/malformed-path' && err.detail.failure == 'invalid-reference'"
      warn: "{{ err.detail.reference }} cannot be used as written."
```

## What each class means

| Row | Meaning | What to do |
|---|---|---|
| `failure: no-match` | The reference was valid, but no candidate is a file. | Check the spelling, or that the file exists where the reference starts (`./` beside the document, `&` at the repository root, `@` along the magic search order). |
| `failure: invalid-reference` | The reference cannot be used as written: it is not valid reference syntax (a bare `@`, `&`, or `^`, or the removed `!` sigil, even when a file of that literal name exists), `../` leaves the document's file tree (or, for an `md` argument, the repository you ran `md` in), or `{{VAR}}` expands to a relative path where an absolute one is required. | Rewrite the reference: spell a literal file named `@` as `./@`, use `&` or `@` instead of climbing out with `../` (an `md` argument may also be an absolute path), or fix the variable's value. |
| `failure: missing-context` | The reference needs an anchor this request does not have: `&` or `^` outside a repository, `~` with no home directory, `{{VAR}}` with `VAR` unset, or a request whose context could not be built. | Run from inside the repository, set the variable, or open the document so its anchor exists. |
| `failure: io` | A candidate exists but could not be read, usually a permission error or a file that is not UTF-8 text. A read-side expression function (`frontmatter`, `load_data`, …) also reports it, with reason `unreachable`, when it fetches a URL whose host is allowed and the request fails or the response is not UTF-8 text. | Fix the file's permissions or encoding; for a URL, check that the address answers with text. |
| `failure: unsupported-remote` | A remote URL was used where only local files are allowed, or a read-side expression function (`frontmatter`, `load_data`, …) could not read it: the run has no remote reads, or its host is not allowed. | Use a local path, or allow the host (`--allow host=HOST`) for a construct that supports remote reads (`::file`, `::code`, read-side functions). |

The rows are the kebab-case names of biscuit-file's `ResolutionFailure`
classes (`NoMatch`, `InvalidReference`, `MissingContext`, `Io`,
`UnsupportedRemote`).

## Where the class appears

Every surface that reports a failed file reference carries the class. A
link, image, or transclusion event holds it in `detail.failure` and states the
problem in its message, as the [reference report](#the-reference-report)
shows; the other surfaces below print it as a `failure:` line on a terminal
and a `failure` field in a data output.

A **`md` argument** that resolves to nothing is one error entry, coded
by the typed cause classification (`parameters/missing-file` for no match,
`parameters/malformed-path` for a reference that is not valid):

```text
$ md compose '&/nothing.md'

■ Error: Missing File for Parameter: &/nothing.md (parameters/missing-file)
┃
┃ No file exists at `&/nothing.md`. Pass the path of an existing file.
┃
┃ Check the path, or the sigil it starts with: `@` is a magic path, `&` is the repository root, and `^` is repository-scoped.
┃
┃ The value comes from the caller.
┃
┃ failure: no-match
```

Commands that read a file argument report it this way (see
[Every file argument uses this grammar](../cli/index.md#every-file-argument-uses-this-grammar)),
including a malformed one:

```text
$ md toc '@'

■ Error: Malformed Path for Parameter: @ (parameters/malformed-path)
┃
┃ The argument `@` cannot be resolved: it is not a valid file reference. Pass the path of a local file.
┃
┃ A relative path stays inside the repository, and a file whose name starts with `@`, `&`, `^`, or `!` is spelled with `./` (`./@`).
┃
┃ The value comes from the caller.
┃
┃ failure: invalid-reference
```

`md schema validate` prints the same facts under the file's
`could not be opened` line, as an older error block that ends with the same
`failure:` row, and its `--output json` record carries
`"error": "file_reference"` and `"failure": "<class>"`. `md schema triggers`
on a document outside every repository prints `failure: missing-context`.

`md schema detect`'s formatted output is the exception: it prints
`Error: Failed to load file: "@"` with no row. In a data output, every other command
reports such an argument as a typed failure diagnostic whose `failure` field
is the class and whose `reference` field is the argument as written.

A **schema `file` value**, both in `md compose`'s entry and in
`md schema validate`, here for a `docs/schema.md` that holds `target: ./nope.md`
under `$schema: { target: file(eager) }`:

```text
$ md compose docs/schema.md

■ Error: Missing File for Parameter: /target (parameters/missing-file)
┃
┃ `/target` names `./nope.md`, and no file exists there (resolved from /work/repo/docs). Create the file, or correct the path.
┃
┃ The value comes from the document's frontmatter.
┃
┃ docs/schema.md
┃
┃   $schema:
┃     target: file(eager)
┃ ▶ target: ./nope.md
┃   ^^^^^^^^^^^^^^^^^
┃   ---
┃
┃ property: target
┃ failure: no-match
┃
┃ a union type of: enum | string
```

```text
$ md schema validate docs/schema.md
- ✗ the document docs/schema.md failed schema validation:
    - target no existing file matched reference `./nope.md` while resolving from `/work/repo/docs`
        a union type of: enum | string
        failure: no-match
      ▶ target: ./nope.md
        ^^^^^^^^^^^^^^^^^
```

A **tolerated failure**, where composition replaced the content with a
notice and carried on, reports the same event as a warning on stderr, with the
class in its `detail.failure`. A library
caller that composes without the reference check gets the row at the end of the
typed error's block (`TocLinkingError::Unresolved`, a transclusion error).

A **glob reference** reports the class its pattern's prefix would give a
single file reference. A `find_files()` expression's error prints the
`failure:` line in its entry, and so does the warning of a
`::file-links <glob>`, here in `fl.md`:

```text
$ md compose fl.md

■ Warning: Directive Not Allowed Here: ../../**/*.md (directive/not-allowed)
┃
┃ The glob reference `../../**/*.md` climbs out of the file tree it is resolved in, /work/repo. A relative glob stays below its starting directory: point it at files inside that tree, or start it from the repository root with `&`.
┃
┃ fl.md
┃
┃   # T
┃
┃ ▶ ::file-links ../../**/*.md
┃   ^
┃
┃ failure: invalid-reference
```

A `::toc-linking` chain reports the class of its first (authored) target.
A failure inside a nested transclusion reports the class of the reference
that actually failed, however deep it is.

`claudine compose`, `inline-compose`, and `sequence` report the same
events: a failed or tolerated transclusion with its class in
`detail.failure`, and a schema `file` value with a `failure:` row (one row per
failing value, below the problem list).

### The reference report

`md compose` checks the references in a document and everything it transcludes
before composing, and prints every broken one together. `md validate refs` and
`md graph --validate` print the same report. Problems are grouped by the document
that holds them, and each problem is an entry that names the reference as
written, the construct that wrote it, and what to do, with the authored line:

```text
$ md compose guide.md

Broken references in guide.md

guide.md

  ■ Error: Missing File for Link: ./missing.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing.md`. Create the file, or correct the link.
  ┃
  ┃ guide.md
  ┃
  ┃   # G
  ┃
  ┃ ▶ See [missing](./missing.md).
  ┃       ^^^^^^^^^^^^^^^^^^^^^^^
  ┃
  ┃   [a](./shared/intro.md)

shared/intro.md (transcluded at guide.md)

  ■ Error: Missing File for Transclusion: ./examples/basic.rs (transclude/missing-file)
  ┃
  ┃ No file exists at `./examples/basic.rs`, which `::code` names. Create the file, or correct the reference.
  ┃
  ┃ shared/intro.md
  ┃
  ┃   c
  ┃
  ┃ ▶ ::code ./examples/basic.rs
  ┃   ^^^^^^^^^^^^^^^^^^^^^^^^^^

Checked 5 references across 2 documents: 3 ok, 2 broken
```

When the resolver found files with a similar name, the entry lists them.
To script against the report, ask for a data output and read each
diagnostic's `detail`: `failure` holds the class in the table above,
`reference` the reference as written, and `construct` the construct that wrote
it. A missing file's `detail` also holds `base`, the directory the reference
was resolved from, and `resolved`, the path it resolved to; the message leaves
both out, because they are absolute paths:

```text
$ md compose guide.md --output json | jq -r '.diagnostics[] | "\(.detail.failure) \(.detail.reference)"'
no-match ./missing.md
no-match ./examples/basic.rs
```

A diagnostic's `line` and `column` are
[authored positions](./composition-problems.md#how-a-problem-is-located).
References are collected before anything stops; see
[What stops a run](./composition-problems.md#what-stops-a-run).

## A miss that looks like a glob

A single file reference never reads glob syntax, so `docs/*.md` names one
file called `*.md`. When such a reference matches nothing, every surface that
reports the `no-match` explains the literal reading and points at a form that
accepts a glob reference. A link, image, or transclusion says so in its
message:

```text
$ md compose g.md

Broken references in g.md

g.md

  ■ Error: Missing File for Transclusion: docs/*.md (transclude/missing-file)
  ┃
  ┃ No file exists at `docs/*.md`, which `::file` names. Create the file, or correct the reference.
  ┃
  ┃ A file reference reads `*`, `?`, and `[` literally. To include a set of files, use `::file-links`, which accepts a glob.
  ┃
  ┃ g.md
  ┃
  ┃   # T
  ┃
  ┃ ▶ ::file docs/*.md
  ┃   ^^^^^^^^^^^^^^^^

Checked 1 reference across 1 document: 0 ok, 1 broken
```

An `md` file argument says so in its message too:

```text
$ md compose 'docs/*.md'

■ Error: Missing File for Parameter: docs/*.md (parameters/missing-file)
┃
┃ No file exists at `docs/*.md`. Pass the path of an existing file.
┃
┃ A file reference reads `*`, `?`, and `[` literally. To match a set of files, use a form that accepts a glob reference, such as `::file-links`.
┃
┃ The value comes from the caller.
┃
┃ failure: no-match
```

The same explanation follows a `::file`, `::code`, or `::toc-linking` target, a
read-side function argument such as `markdown_title('docs/*.md')`, a schema
`file` value, a `$schema` reference, a broken link or transclusion
diagnostic in the language server, and `claudine compose`'s operation file.
A plain missing name (`docs/missing.md`) and every class other than
`no-match` carry no hint. To list or transclude a set of files, use
`::file-links <glob>` or `find_files()`.

On `link/missing-file`, `image/missing-file`, and `transclude/missing-file`,
on `parameters/missing-file` (an `md` file argument, `claudine compose`'s
document), and on `schema/missing-file` (a `$schema` reference or a type
import), the explanation is also a typed fact: `detail.literal_glob` is `true`, so a
lifecycle `failure` handler can react to it without reading the message:

```yaml
failure:
    - when: "err.code == 'schema/missing-file' && err.detail.literal_glob"
      warn: "{{ err.detail.reference }} is read as one file name, not a glob."
```

## From the library

Library callers read the same class without parsing text:
`MarkdownError::resolution_failure()`, `ComposeWarning::resolution_failure`,
and `ContextBuildError::resolution_failure()`. See
[compose requests](../topics/compose-requests.md#reading-a-failures-class).
The language server attaches the class to its file-reference diagnostics as
`data: {"resolution_failure": "<Class>"}`.
