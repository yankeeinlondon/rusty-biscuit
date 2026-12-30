---
kind: canonical-documentation
---

# `md validate refs`

`md validate refs` checks every reference in a document (links, images, media,
frames, transclusions, CSS and script imports) and tells you which ones are broken and
shows each one where you wrote it. It reads the document and any documents it
transcludes, and runs nothing.

```sh
md validate refs notes.md               # the report
md validate refs notes.md --output json # the same result as data, for CI
md validate refs notes.md --fragments   # also check #heading links
```

```text
$ md validate refs broken.md
Broken references in broken.md

broken.md

  ■ Error: Missing File for Link: ./missing.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing.md`. Create the file, or correct the link.
  ┃
  ┃ broken.md
  ┃
  ┃   # T
  ┃
  ┃ ▶ See [missing](./missing.md).
  ┃       ^^^^^^^^^^^^^^^^^^^^^^^
  ┃
  ┃   ::file ./child.md

child.md (transcluded at broken.md)

  ■ Error: Missing File for Image: ./nope.png (image/missing-file)
  ┃
  ┃ No file exists at the image source `./nope.png`. Add the image file, or correct the source.
  ┃
  ┃ child.md
  ┃
  ┃   # C
  ┃ ▶ ![diagram](./nope.png)
  ┃   ^^^^^^^^^^^^^^^^^^^^^^

Checked 4 references across 2 documents: 2 ok, 2 broken
```

Each broken reference is one entry (see [The reference report](#the-reference-report)).
Its message names the reference, the form that holds it (a hyperlink, an
image, `::file`, `prologue:`), and the edit to make. The code in the entry's
header is the diagnostic's `code`. In `--output json` the same facts are typed
fields of the diagnostic's `detail`: `reason` is a token for the problem (such
as `missing_local_target`), `reference` the reference as written, `construct`
the form that holds it, and `failure` the resolver's
[class of failure](../errors/file-reference-failures.md#what-each-class-means):

```json
{"code": "link/missing-file", "detail": {"reason": "missing_local_target", "reference": "./missing.md", "construct": "hyperlink", "failure": "no-match", "base": "/work", "resolved": "/work/missing.md", "certain": true}}
```

It exits with status 0 when nothing is broken and 1 when something is. Scripts
should read the status, not the report's text.

A malformed inclusion that `md compose` would reject also exits 1, with the
same error composition reports, because a document that cannot be read
completely cannot be called clean. That covers a body `::file`, `::code`, or
`::url` with no target, a `::toc-linking` level outside `h1`–`h6`, a
`::file-links --depth` that is not a number, and a `prologue` or `epilogue`
that is not a string or a list of strings (for example `prologue:` left blank;
the error names the line of the `prologue:` key). Omitting the field, or
writing `prologue: []`, includes nothing and is not an error.

`md validate refs` checks the value's raw shape, before any schema coerces
it. It refuses a blank or `null` value, a map, and a number or boolean
(`prologue: 3`, or `prologue: [./intro.md, 3]`). `md compose`, under its
default schema, converts a number or boolean scalar to text first, including
a list's sole entry, so `prologue: 3` composes and publishes `3`. A `null`
value or a map fails in both. A `prologue` or `epilogue` that composition inserts as
text (prose, a Markdown link, a multiline block, or an empty string; see
[Frontmatter Transclusion](../transclusion/fm-transclusion.md#text-or-file))
is not a file: only the links inside it are checked, as hyperlinks, so
`prologue: "[Setup](./setup.md)"` passes when `setup.md` exists and reports
`./setup.md` missing when it does not.

An inclusion target is checked as the file composition opens, never as a
link. A `#` in a `::file`, `::code`, `prologue`, or `epilogue` target is part
of the filename, so `::file ./setup.md#install` is reported missing (`file
not found`) unless a file named `setup.md#install` exists, even when
`setup.md` has an `# Install` heading. Only an `http://` or `https://` target
of those inclusions is a remote URL. Every alternative of a `::toc-linking`
chain is a file: a chain is checked by the alternative composition selects.
When composition finds none, a chain that ends in `false` is left out, as
composition leaves it out, and is not reported, not even under `--fragments`
or `--remote`. Without the final `false`, its first alternative is reported
missing, whatever it looks like:

```markdown
# Here

::toc-linking "#here"                          <!-- file not found: #here -->
::toc-linking "https://example.com/guide.md"   <!-- file not found; never requested -->
::toc-linking "https://example.com/guide.md | ./guide.md | false"  <!-- checks ./guide.md -->
::toc-linking "https://example.com/guide.md | false"               <!-- nothing to check -->
```

An inclusion whose target composition cannot use at all, such as a bare
`::file @` or `prologue: "@"`, also exits 1 with composition's error
(the typed cause classification), reported at the directive or `prologue`/`epilogue`
value that wrote the target, in the file that wrote it. For a transcluded
child that is the child's file and line, not the document you named.

Each inclusion is also held to the rule of its own directive, the rule
composition applies before it reads anything. A target the rule refuses
exits 1 with composition's error, at the directive or key that wrote it, and
the check never opens it as a document or sends a request for it:

| Directive | Accepts | Refused example | Error |
| --- | --- | --- | --- |
| `::file`, `prologue`, `epilogue` | an existing Markdown file (`.md`, `.markdown`) | `::file ./notes.txt` | the typed cause classification (unsupported file type) |
| `::code` | any existing file | `::code ./src` (a directory: reported as `file not found`) | |
| `::url` | an absolute URL | `::url ./guide.md`, `::url "#intro"`, `::url //cdn.example.com/a.md` | the typed cause classification (URL does not parse) |
| `::url` | | `::url mailto:team@example.com` | the typed cause classification |

```text
$ md validate refs doc.md --output plain     # line 7 of doc.md is `::file ./notes.txt`

■ Error: Invalid Option for Transclusion: /work/notes.txt (transclude/invalid-option)
┃
┃ `/work/notes.txt` is not a file type that can be transcluded as Markdown. Include it with `::code` instead, or point the directive at a Markdown file.
┃
┃ doc.md
┃
┃   b
┃
┃ ▶ ::file ./notes.txt
┃   ^
```

An admissible `::url` is accepted without a request, and `--remote` checks
it with one `HEAD` request as before. `md compose`'s own reference check
leaves a refused target to composition, which reports the same error.

Two more cases exit 1 with composition's error:
an included file that exists but cannot be loaded (it cannot be read, code
the typed cause classification at the directive that included it, or its
frontmatter does not parse, code `frontmatter/malformed` naming that file;
a `::toc-linking` target that cannot be read, such as a file saved as UTF-16,
is the same read failure at the `::toc-linking` line, and the message names
the file it selected),
and a `when=` condition that fails to evaluate, such as `when="1 / 0"`
(code `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/not-allowed`, `expression/unknown`, at the directive's line). A
condition that is false, or reads a value that is unset or missing, just
leaves the directive out. A chain of inclusions deeper than the transclusion
depth limit also exits 1 with composition's depth error, while a cycle of
inclusions is checked once per document. The rule applies to every document the check
visits, so a malformed inclusion in a transcluded child fails the parent's
check:

```text
$ md validate refs doc.md --output plain     # line 3 of doc.md is a bare `::file`

■ Error: Malformed Directive (directive/malformed)
┃
┃ This directive cannot be read as written.
┃
┃ It names nothing to act on. Write the target after the directive keyword.
┃
┃ doc.md
┃
┃   # T
┃
┃ ▶ ::file
┃   ^
$ echo $?
1
```

A link is not an inclusion: a link to a file whose frontmatter does not parse
is checked only for the file's existence. With `--fragments`, a link that
also names a heading in such a file, such as `[setup](./broken.md#setup)`,
cannot be checked and is reported as an error with the reason
`unreadable target` (issue code `UnreadableTarget`).

A link or image whose target is not a valid file reference, such as
`[setup](@)` (the `@` sigil needs a path after it), is a broken reference of
its own, reported at the link (code `link/malformed`,
issue code `InvalidReference`). It is an error, so
the command exits 1, but the rest of the document is still checked:

```text
doc.md

  ■ Error: Malformed Link: @ (link/malformed)
  ┃
  ┃ The hyperlink destination `@` is not a file reference that can resolve. Write a relative path such as `./notes.md` or a repository path such as `/docs/notes.md`.
  ┃
  ┃ doc.md
  ┃
  ┃   # T
  ┃
  ┃ ▶ [setup](@)
  ┃   ^^^^^^^^^^
```

In `--output json` its diagnostic is the typed cause classification with
`"failure": "invalid-reference"` and the link's `source.line` and `column`. An
inclusion's invalid target (`::file @`) still stops the run, as `md compose`
stops on it.

Each document is prepared with its own `$schema`, never with trigger schemas.
A bare schema name such as `$schema: feature-review.yaml` is looked up in the
document's [schema roots](../topics/schemas/definition.md#schema-roots), as
`md compose` looks it up. A name no root holds stops preparation of that
document. Only a document inside a repository searches the roots, and it
searches its own repository's: an included note or link target in another
checkout, such as `::file ~/notes/review.md` from `~/app`, finds
`$schema: review.yaml` in `~/notes/schemas/`. A checkout nested in another
(a submodule, or any folder with its own `.git`) counts as another
checkout, so `::file ./vendor/review.md` from `~/app` searches
`~/app/vendor/schemas/` when `~/app/vendor` is one. One outside every
repository, such as `::file ~/review.md`, must name its schema by a `./` or
absolute path, whatever repository the document that reached it is in.

A document whose schema is a [template](../topics/schemas/schema-slots.md) is
prepared with the reads its slots are already approved: the files your
`permissions.file-read` pre-approves (see
[Permissions](../topics/permissions.md)). The command never asks:
a template a read nobody approved stops is left unchecked here, as the check leaves
any value only composition can judge, and `md compose` reports it.

## Options

| Option | What it does |
|---|---|
| `--fragments` | also check that a `#heading` fragment names a real heading; a link `::toc-linking` generated is checked against the source headings it was built from (see [Reference Validation](../inline/link-validation.md#scope)) |
| `--remote` | also check remote URLs over the network; without it, a remote URL is listed as not verified |
| `--timeout <SECONDS>` | how long a remote check may take (default: 10) |
| `--fail-fast` | stop at the first broken reference |
| `--show-all` | list every reference, not only the broken ones |
| `--graph <mermaid\|dot>` | print the transclusion graph instead of validating |
| `--output <TARGET>` | what to print; see [Output](#output) |
| `--width <WIDTH>` | see [Output and Width](./output-and-width.md#choosing-a-width) |

### `--fail-fast`

The report stops at the first broken reference, and its summary counts the rest of
what was scanned as ok. The exit status is still 1.

```text
$ md validate refs broken.md --fail-fast
Broken references in broken.md

broken.md

  ■ Error: Missing File for Link: ./missing.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing.md`. Create the file, or correct the link.
  ┃
  ┃ broken.md
  ┃
  ┃   # T
  ┃
  ┃ ▶ See [missing](./missing.md).
  ┃       ^^^^^^^^^^^^^^^^^^^^^^^
  ┃
  ┃   ::file ./child.md

Checked 4 references across 2 documents: 3 ok, 1 broken
```

### `--show-all`

A section lists every reference with the file that holds it, followed by any warnings and the
summary. In a data output the same list is the `references` field.

```text
$ md validate refs notes.md --show-all
All references
  in hyperlink  `https://example.com/docs`  notes.md
  in image      `./diagram.png`             notes.md

Remote URL not verified: https://example.com/docs

Checked 2 references across 1 document: all ok
```

### `--graph`

`--graph` prints a diagram of which documents transclude which, in Mermaid or DOT
notation. It is diagram-only: it skips validation, so a document with broken
references still exits 0, and `--show-all` and `--fail-fast` have no effect beside it.

```text
$ md validate refs broken.md --graph mermaid
flowchart TD
    _work_broken_md["broken.md<br/>3 refs"]
    _work_child_md["child.md<br/>1 refs"]
    _work_broken_md --> _work_child_md
```

`--graph` names the diagram's notation, and `--output` still chooses the output:
`markdown` wraps the diagram in a fenced code block, and a data output is
`{ "graph": { "format": "dot", "source": "digraph ..." } }` alone.

A file included more than once is one box when every inclusion prepares the same
references, and one box per distinct result otherwise: a second copy that, for
example, a different `set.word=` value gave other links is labeled `leaf.md (2)`,
and its inclusion's arrow points at that box.

## HTML and CSS references

Raw HTML in a document is checked along with its Markdown. These are the targets
that are read:

| Written as | Target checked |
|---|---|
| `<a>`, `<link>` | `href` |
| `<img>`, `<script>`, `<video>`, `<audio>`, `<source>`, `<iframe>` | `src` |
| `<style>` | `@import` and the `src` URLs of `@font-face`, including one inside `@media` or another group rule |

A `<meta>` tag is recorded as inline data, so its value is never a missing file.

How a tag is laid out makes no difference. An attribute or a CSS rule can be on any
line, a line can hold several tags, and tag and attribute names ignore case. Each
target gets its own row at its own position: where its tag's `<` is, or for CSS where
its `@import` or `url(` is.

```html
<video controls>
  <source
    src="./missing.mp4">  <!-- reported at the `<source`, line 2, column 3 -->
</video>

<style>
@import "./missing.css";  /* reported at line 7, column 1 */
</style>
```

Some text is not checked because it is not a tag or a live rule: anything in an HTML
comment, a fenced code block, or inline code; tag-like text and Markdown links or images
inside a raw-text element (`<script>`, `<style>`, `<textarea>`, `<title>`, `<xmp>`,
`<iframe>`, `<noembed>`, `<noframes>`); and rules inside a CSS comment.

A browser reads everything from a raw-text element's opening tag to its closing tag as
text, so this holds when the element opens after prose or spans paragraphs. Only a real
HTML closing tag ends it; one inside inline code or a fenced code block does not. An
element with no closing tag anywhere later covers only its own HTML, so what follows is
still checked:

```markdown
Note: <script>const label = '<a href="./draft.md">Draft</a>';</script>

Use <title> in the page head.

[This link is still checked](./guide.md)
```

The first line is one inline script and no link. The second never closes its element, so
the link after it counts. The element's own target is still a
reference, as `src` is in `<iframe src="./page.html">`, and real CSS rules in a `<style>`
are still read. A directive such as `::file` is not HTML and still runs inside a raw-text
element.

Only local files can be missing. An `http(s)` or `//` URL is checked only when remote
checks are on, a `data:` URI always passes, and an `about:`, `blob:`, or `javascript:`
target is noted as *unsupported scheme* without failing. An empty target such as
`<iframe src="">` loads nothing, so it is not a reference.

Other attributes are not read: `srcset`, `poster`, `<track>`, `<embed>`, `<object>`,
and `url()` outside `@font-face` are not checked.

## The reference report

This report is shared: `md validate refs` prints it to stdout, `md graph --validate`
prints it after the tree, and `md compose` prints it on stderr when references stop
it. It covers reference problems only. When another of `md compose`'s passive
checks also finds a problem in the document, `md compose` prints its
[combined report](compose.md#the-combined-report) instead, which lists the
reference problems with the others.

Problems are grouped under the document that contains them, because that is where
the fix goes: the named document first, then transcluded documents depth-first. A
transcluded document's heading says how it was reached, outermost first:
`(transcluded at types.md → intro.md)`.

On a terminal and in `plain`, each problem is an entry. Its header gives the
severity (`Error`, `Warning`, or `Info`) and the diagnostic code; on a color
terminal the header's square and the bar down the entry's left edge take the
severity's color. The body says, in order:

- the message, which names the reference as written and the construct that
  holds it, and says what to change; files with a similar name, when the
  resolver found any, follow it;
- the file, then the authored lines, with `▶` on the line and the reference itself
  marked (see [How an excerpt looks](../errors/README.md#how-an-excerpt-looks)).

The header's title names the problem and the reference
(`Missing File for Link: ./missing.md`). In `markdown`, `markdown-plus`, and
`html` each problem is the same header followed by a quoted block with the
message, a link to the file, and the authored lines as a code block.

The summary tallies the problems by reason. The reasons are:

| Reason | Meaning |
|---|---|
| `file not found` | a local target does not exist |
| `no target` | the target is empty, as in `[text]()`; the reference column quotes the link |
| `invalid file reference` | a link or image target is not a file reference that can resolve, as in `[text](@)`; the parser's reason goes on the detail line |
| `no matching heading` | a `#fragment` names no heading in its document |
| `malformed URL` | the URL does not parse |
| `unreachable` | a remote check failed |
| `unsupported scheme` | the URL's scheme cannot be checked |
| `no document context` | a relative reference has no document to resolve against |
| `remote check disabled` | the remote check is turned off |

The command's raw issue `reason` remains `unreachable` for a failed remote
check. Its classified diagnostic records the observed transport outcome:
`system/network/error-response` includes `detail.status_code`,
`system/network/slow` includes `detail.timeout_ms`,
`system/network/unreachable` identifies a refused connection, and
`system/network/failed` covers other transport failures. Timeouts and connection
failures have transient disposition; an HTTP response retains its actual status.


The construct says what wrote the reference: a hyperlink, an image,
`::file`, `::code`, `::url`, `::toc-linking`, `::file-links`, `prologue:`,
`epilogue:`, and the HTML forms such as `<video>`. In `--output json` it is the
diagnostic's `detail.construct`.

A summary closes the report: the scope and result, then a tally by reason when there
is more than one, then any warnings and notices.

```text
Checked 3 references across 1 document: 0 ok, 3 broken
  2 × file not found · 1 × no matching heading
```

When nothing is broken, the report is one line, never empty:

```text
Checked 3 references across 1 document: all ok
```

An entry wraps its prose to the width. A file name always stays whole on its
own line, since you may want to copy it. An authored line too long for the
width wraps at a space, and the marks stay under the reference. At
`--width 30`:

```text
d.md

  ■ Error: Missing File for
    Link: ./missing.md
    (link/missing-file)
  ┃
  ┃ No file exists at the
  ┃ hyperlink destination
  ┃ `./missing.md`. Create the
  ┃ file, or correct the link.
  ┃
  ┃ d.md
  ┃
  ┃   # T
  ┃
  ┃ ▶ See
  ┃   [missing](./missing.md)
  ┃   ^^^^^^^^^^^^^^^^^^^^^^^
  ┃   for more.
```

The header wraps too, with its continuation lines indented under the title.

### Locations

A location always names the source document holding the problem, never a position in
the composed output, so transclusion cannot shift it. A report you read names the
file, and shows the place as marked source text. Only a data output gives the line
and column:

| Output | A location becomes |
|---|---|
| `terminal` with OSC 8 links | `broken.md`, linked to the `file://` path of the file |
| `terminal` without them, and `plain` | the text `broken.md`; with `-v`, the report's title and each group heading also give the document's URI, as `broken.md <file:///work/broken.md>` |
| `markdown`, `markdown-plus` | `[broken.md](/work/broken.md#setup)`, where `#setup` is the heading above the problem |
| `html` | `<a href="/work/broken.md#setup">broken.md</a>` |
| a data output | the diagnostic's `location` fields: `file`, `line`, `column` |

Those lines and columns are one-based, and a column counts characters, not bytes. Displayed
relative paths use `/` on every OS.

## Output

`md validate refs` accepts both output families, and its report is the deliverable,
so a formatted output writes it to stdout.

| `--output` | stdout | stderr |
|---|---|---|
| `terminal` (default), `plain`, `markdown`, `markdown-plus`, `html` | the report | only an error that stops the run, such as a file that cannot be read |
| `json`, `json5`, `yaml`, `toml` | one value | nothing |

`terminal` falls back to the `plain` bytes on a pipe. A failed run prints the report
and nothing else: no separate error count follows it.

```json
{
  "valid": false,
  "references_scanned": 1,
  "references_valid": 0,
  "issues": [
    {
      "code": "MissingLocalTarget",
      "message": "Missing local target: ./nope.png",
      "severity": "error",
      "kind": "image",
      "reference": "./nope.png",
      "line": 2,
      "column": 1,
      "section": "child",
      "inserted": false,
      "source": "/work/child.md",
      "included_via": []
    }
  ],
  "warnings": [],
  "outcome": "failure",
  "diagnostics": [
    { "code": "image/missing-file", "severity": "error", "...": "..." }
  ]
}
```

A success has no `outcome` or `diagnostics`. A failure adds one
[diagnostic](./data-contracts.md#diagnostics) per problem. A file that cannot be read,
or a document with a malformed inclusion (code `directive/invalid-option`, `directive/malformed`, `directive/unclosed`, `directive/unopened` for
a body directive or frontmatter field), has no result to report, so it is
`{ "outcome": "failure", "diagnostics": [...], "value": null }`. See
[Data Contracts](./data-contracts.md#other-commands).

## Removed spellings

These are usage errors (exit status 2).

| Removed | Use instead |
|---|---|
| `--format` | `--output` |
