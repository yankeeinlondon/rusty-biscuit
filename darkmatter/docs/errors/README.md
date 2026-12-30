# Error Rendering Conventions

Darkmatter shows a problem with a document in one of two forms:

- **A log entry**, for every classified user event (a slash-separated code) that
  `md` shows on a terminal or in plain text: a failed `md compose`, a warning
  from `md render`, a broken reference in `md validate refs`. This is what an
  author sees almost every time; see [Log entries](#log-entries).
- **A typed error block**, built by the `BlockError` trait in
  `biscuit-terminal`, for output that does not come from a coded record: a
  library caller printing a typed error, the per-file rows of
  `md schema validate` that could not be checked, and library-only typed errors. Claudine draws classified provider and
  document failures and warnings
  as log entries in live runs, previews, and preflight reports. Its rules start at [Body Contract](#body-contract-vecprose).

## Log entries

An entry is one finding drawn as a header and a body. The header gives the
severity, prepared title and code; the body sits beside a thick bar and holds everything
else, in a fixed order. For a document `doc.md` that holds the unfinished
expression `title +`:

```text
■ Error: Malformed Expression (expression/malformed)
┃
┃ The expression `title +` is not valid expression syntax, so it cannot be evaluated.
┃
┃ The expression ends early, where the parser expected expression. Complete it: an
┃ operator needs a value after it, and every opening bracket needs its closing one.
┃
┃ doc.md
┃
┃ ▶ {{ title + }}
┃   ^^^^^^^^^^^^^
```

The explanation, the remedy, and the quoted parser message all come from the
code's message template (`darkmatter/user-events/expression/malformed/event.md`);
the code that found the problem supplied only the expression, the parser's
words, and the location. An entry never prints a line or column number: the marked
lines show you the place, and a program reads the numbers from the
[JSON record](#where-entries-appear). From top to bottom, an entry shows:

1. **The header**, `■ <Severity>: <Title> (<code>)`. The severity is `Error`,
   `Warning`, or `Info`, as recorded. On a color terminal the square and the
   bar share the severity's color: red for an error, orange for a warning,
   blue for info. The severity and title are bold and the code is italic. An
   empty row (a bare `┃`) separates the header from the body. A pipe,
   `--output plain`, or `NO_COLOR` draws the same layout with no color.
2. **The prepared Markdown message**, written by the code's template in the
   embedded catalog: what happened, the remedy, any text quoted from outside
   (a parser, the operating system, a provider), and each source excerpt the
   template places, under its own location (see
   [Excerpts an event message places](#excerpts-an-event-message-places)).
3. **Evidence** the template does not write, one line each, when the finding
   has it: the place inside a data file (`data: rows.yaml (/1/age)`),
   authored descriptions for schema problems, the iteration that reached
   the problem, and a line a host adds for its own context (Claudine names
   the provider and its exit code). For a reference problem outside the `transclude`, `link`,
   and `image` families, whose templates list these themselves, the entry
   also shows the reference as written, where it resolved, and the failure
   class (`failure: no-match`, see
   [File reference failures](./file-reference-failures.md)). A local file
   miss in an expression may scan nearby names when preparing terminal
   output. JSON output and editor diagnostics skip that scan.
4. **The location**, the file's path relative to the launch directory. On a
   terminal that supports OSC 8 links, it is a link to the file. A location the message already linked
   above a placed excerpt is not repeated here. No source line is added
   here: source text appears only where the template placed it.
5. **Related locations**, such as `other.md: first declared here`.
6. **Inclusion context**: for a problem inside a transcluded document, the
   chain that reached it, outermost first (`included from guide.md →
   part.md`).

A classified entry has no `hint:` line, and a Darkmatter finding's hint and
notes are not shown on it: the remedy is part of the message. Only a record with no classified event, drawn
by `DiagnosticEntry` (see [From the library](#from-the-library)), keeps its
`hint: …` line and its notes.

Blank lines separate the message, the evidence, and the location. Every word of
the body that came from a document (a path, a value, a line of source) is
shown as literal text: it never becomes styling, a link, or a terminal
control.

Claudine shows local occurrence time in the header. `md --timestamps` opts
into that time for human entries. Machine and lifecycle records always retain
the original UTC `at`. See [the shared user-event contract](./user-events.md)
for template authoring, detail and cause fields.

A warning made blocking by [`--deny`](../cli/policy.md) keeps its `Warning`
header; the command still exits 1.

### Source excerpts

An excerpt is text of the file as you wrote it. A classified entry shows one
only where its message template places it (see
[Excerpts an event message places](#excerpts-an-event-message-places)), and
only when the authored text of that site was captured as the problem was
found, so it never points at the wrong line:

| What is known | What the entry shows |
| --- | --- |
| the authored text of the site, and a template that places it | the location, then the site's lines with the context the template asks for |
| a line, with no captured text or no placement | the path alone (the line is in the JSON record) |
| the file, but no proven position | the path alone |
| a value supplied from outside the document (`--set`, a setter, a host such as Claudine), an inserted construct, or a position proven only in rewritten text | the location, with no excerpt |

For example, `md compose doc.md --set '{"count":"abc"}'` against a schema
that declares `count: number` reports a value that is not text of the
document, so the template's `::code {{ err.location }}` shows nothing and the
entry ends with the file alone:

```text
■ Error: Wrong Type for Parameter: /count (parameters/invalid-type)
┃
┃ …
┃
┃ doc.md
```

A value the document did not write names the file alone, and the message
says where the value came from (see the
[message standard](./message-standard.md#origins-are-honest)).

#### How an excerpt looks

Every excerpt is a code block in the language of the source: YAML for
frontmatter, otherwise the language of the file's extension. It has no line
numbers and no language label. `▶` marks each line of the problem, and long lines
wrap at spaces, up to 120 columns or the width of the entry.

| Where you read it | How the problem text is marked |
| --- | --- |
| a color terminal | a rose background, bold and underlined, inside the highlighted code |
| `plain`, a pipe, or `NO_COLOR` | `^^^` under the text, repeated under every row it wraps onto |
| `--output markdown` | not marked: a fenced code block with the source lines as written, so you can copy it |
| `--output html` | a `<mark class="excerpt-highlight">` element inside the code block, which carries its own dark panel colors so it is readable on any page |

For example, at `--width 30` the problem text wraps to its own row and its marks
go with it:

```text
┃ d.md
┃
┃   # T
┃
┃ ▶ See
┃   [missing](./missing.md)
┃   ^^^^^^^^^^^^^^^^^^^^^^^
┃   for more.
```

A single word wider than the excerpt, such as a long link, breaks after a `/` or
`#`, or at the edge when it has neither. No hyphen is added.

#### The excerpt of an unclassified record

A record with no classified event, drawn by `DiagnosticEntry`, shows its line the
same way when its source text was captured. A proven column marks the character
there.

Library hosts that retain the source used to prove such a record's location
can attach its line with `FindingReport::filling_excerpts`. The callback
returns a `DiagnosticExcerpt` from that retained text; it does not reopen
files. Excerpts remain display-only and do not change report data or
equality. The marks stay under the right characters: a tab advances to the next
four-cell stop, and a control character is shown as an escape (`\e`, `\x07`).

#### Excerpts an event message places

A classified event's message template can place an excerpt itself with
`::code {{ err.location }}` (or `err.related[N]`, `err.cause.location`). The
entry then shows it where the template wrote it, cut from the source captured
when the problem was found:

```text
■ Error: Removed Parameter: pre_checks (parameters/removed)
┃
┃ `pre_checks` has been removed. Run checks in the initialize or start lifecycle event
┃ instead.
┃
┃ doc.md
┃
┃   ---
┃ ▶ pre_checks:
┃   ^^^^^^^^^^^
┃ ▶   - command: test
┃   ^^^^^^^^^^^^^^^^^
┃   ---
```

A problem in the body shows the lines the author wrote around it. For
`doc.md` holding a `title` in its frontmatter and this body:

```markdown
Before one.
Before two.
{{ missing }}
After one.
After two.
```

`md compose doc.md` reports:

```text
■ Warning: Undefined Variable: missing (interpolate/undefined-untyped)
┃
┃ …
┃
┃ doc.md
┃
┃   Before one.
┃   Before two.
┃ ▶ {{ missing }}
┃   ^^^^^^^^^^^^^
┃   After one.
┃   After two.
```

The same holds for a failed expression, a directive that cannot be parsed, a
`::file` or `::code` whose target is missing, a broken link or image, and a
block that left the body empty.

- `▶` marks every line of the site, and the file's name stands above the lines.
  Neither shows a line or column number.
- `context=N` on the directive sets how many lines show above and below the
  site; it defaults to 2. The lines stay inside the authored region: a
  frontmatter site shows the `---` fences, as above, a body site never shows
  frontmatter, and blank lines at either edge are dropped.
- A placed excerpt is the only source text a classified entry shows, and
  its location is not repeated in the evidence below. A related row whose
  site is placed keeps only its note.
- A problem in a transcluded file shows that file's lines, never the lines
  of the document that included it. A child's failure that the including
  document tolerates is reported at the `::file` line, so it shows the
  including document's lines around that directive.
- When nothing was captured for the site (a value supplied from outside the
  document, a cause or related index that does not exist), the template's
  placement shows nothing and the entry keeps its normal location.
- The excerpt is display only. The JSON record and the lifecycle
  `err.message` hold the template's prose without it, and the terminal,
  HTML, Markdown, and plain views show the same prose and lines in the same
  order. Nothing is read again from disk, so an entry renders the same after
  its file changes or is removed.

How a template places an excerpt, and which targets and options it accepts,
is in [the user-event contract](./user-events.md#write-the-body).

### Report context

A report that groups findings keeps its own context around the entries:

- a **subject heading**, the document (or, in Claudine, the task) the entries
  below it are about, with each entry indented two cells under it and one
  blank line before each entry;
- **`ℹ not checked: …` rows**, one per reason, naming the checks that could
  not run; each is still its own `dm.check.not_checked` record in a data
  output;
- the **inclusion heading** of a reference report
  (`child.md (transcluded at broken.md)`), its title
  (`Broken references in …`), and its summary
  (`Checked 5 references across 2 documents: 3 ok, 2 broken`);
- a closing **tally** (`Checked notes.md: 1 error, 1 warning`).

For example, `md compose` on a document with two broken links and an
expression that cannot be evaluated:

```text
$ md compose doc.md

doc.md

  ■ Error: Missing File for Link: ./missing-one.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing-one.md`. Create the file, or
  ┃ correct the link.
  ┃ …

  ■ Error: Missing File for Link: ./missing-two.md (link/missing-file)
  ┃
  ┃ No file exists at the hyperlink destination `./missing-two.md`. Create the file, or
  ┃ correct the link.
  ┃ …

  ℹ not checked: empty body (the document did not compose: …)

Checked doc.md: 2 errors, 0 warnings, 1 check not run
```

Each `…` stands for the rest of that entry or row, left out here.

### Where entries appear

| Command | Entries |
| --- | --- |
| every command | a failure reading or parsing a document file or stdin, or a file argument that resolves to nothing, on stderr |
| `md compose` | on stderr: unreadable or malformed baseline schemas, warnings after a successful run, the reference report, the combined report, and a failure a lifecycle `failure` handler caught (printed once, before that handler's output); the composed document stays on stdout |
| `md render` | style and other warnings on stderr |
| `md validate refs`, `md graph --validate` | each problem in the [reference report](../cli/validate.md#the-reference-report), on stdout |
| `md schema validate` | a baseline that cannot be loaded, on stderr; a file's schema slot problems, under its row |
| `md clean` | a file that cannot be loaded or parsed, and skipped schema triggers, on stderr |
| `claudine … --dry-run`, a Claudine sequence's preflight report | each finding, under its task heading |

A data output (`--output json`, `json5`, `yaml`, `toml`) never shows an
entry: it writes one value to stdout, with each finding as a record in its
`diagnostics`, and leaves stderr empty. The record's `location` keeps the line and column (see
[Data contracts](../cli/data-contracts.md#diagnostics)). An entry never prints them, not
even inside a parser's quoted words: the record's `message` says
`did not find expected key at line 3 column 1`, and the entry says
`did not find expected key`. `--output markdown`,
`markdown-plus`, and `html` keep the reference report as a table.

Each stream is judged on its own: entries on stderr follow stderr's width,
color, and link support, whatever stdout is. A piped stream is not wrapped.
Entries on stderr start with one blank line, so they stand apart from what was
printed before them.

### From the library

A library caller draws a classified occurrence with
`darkmatter::user_events::presentation::LogEntry::new(&occurrence, launch_dir)`
(see [Render an entry for each reader](./user-events.md#render-an-entry-for-each-reader)),
and a record with no classified event with
`darkmatter::findings::DiagnosticEntry::new(&diagnostic, launch_dir)`. Both
are `TerminalRenderable`, so they render with `render(&terminal)` like any
other component. Paths under `launch_dir` are shown relative to it.

The excerpt and any extra evidence lines ride on the record as display
metadata (`Diagnostic::display`): they are for the terminal only, are never
serialized, and do not take part in a record's equality, so two records of
one problem still merge. `Diagnostic::excerpt()` returns the captured line
only while the record's location is still the one it was captured for, so
moving a record (`set_location`) can never leave a stale excerpt behind. The
frame itself is biscuit-terminal's `StatusBlock` with its rectangle marker
(see biscuit-terminal's
[status documentation](biscuit-terminal/docs/components/status.md#rectangle-marker)).

## Typed error blocks

The rest of this page covers the `BlockError` trait in `biscuit-terminal`,
which builds the typed error blocks described above. The structural rules
below are enforced for every variant so that those errors are consistently
rich, actionable, and visually reviewable.

## Body Contract: `Vec<Prose>`

`StatusBlock::body` accepts a `Vec<Prose>` (or anything that implements
`IntoProseVec`). Each item is rendered through Prose individually and
stacked vertically with one blank line between items. This guarantees that
markup tags like `<dim>`, `<cyan>`, and `<inverse>` are always parsed —
never leaked as literal text.

Two ergonomic shortcuts exist:

- `StatusBlock::body_line(prose)` — convenience for a single Prose
  paragraph.
- `From<&str>` / `From<String>` for `Prose`, combined with
  `From<Prose> for Vec<Prose>`, lets `body("plain text")` keep working.

Anything user-supplied that may contain `_`, `*`, or other markdown
sentinels must be escaped (e.g. `value.replace('_', "\\_")`) before being
embedded in a Prose string, otherwise it will be reinterpreted as
formatting markup.

## `SourceContext` for File-Origin Errors

Every error variant whose origin is a markdown file carries a
`biscuit_terminal::errors::SourceContext`. The type holds:

- `absolute: PathBuf` — used for OSC 8 hyperlinks.
- `display: PathBuf` — visible label (typically relative to the cwd).
- `content: Arc<str>` — the full source, shared cheaply across clones.
- `frontmatter: Option<Range<usize>>` — auto-detected on construction.

Three helper methods produce ready-to-use `Prose` segments:

- `linked_path_prose()` — `<blue><a href=ABS>DISPLAY</a></blue>` for the
  header.
- `frontmatter_prose()` — fenced ```yaml block for the body, or `None` if
  the source has no frontmatter.
- `excerpt_prose(line, context, lang)` — fenced code block with line
  numbers and a `>` gutter on the offending line.

Threading: build `SourceContext` at the parse boundary where the path and
content are already in hand. Pass it into the parser entry point and
attach it to error variants as they are constructed.

## Standard Structural Layout

Errors with a file origin follow this layout (rendered from top to
bottom):

1. **Header** — `<error-type>: <one-sentence summary>` with the linked
   path embedded when relevant.
2. **Frontmatter snapshot** (optional) — preceded by the line
   `The Frontmatter of this document was:`.
3. **Source excerpt** — preceded by a phrase such as
   `The opening page block was found here:`.
4. **Hint** — single sentence suggesting the corrective action.
   Directive tokens are highlighted with `<inverse>`.

The reference implementation is `PageBlockError::UnterminatedBlock` in
`darkmatter/lib/src/markdown/compose/page_blocks/types.rs`.

## Snapshot Tests

Every `BlockError` variant is exercised by an integration test under
`darkmatter/lib/tests/l1/error_snapshots/`. The tests:

1. Construct the variant with a representative payload.
2. Render it via `BlockError::report_block_error_optimistic(Some(80))`.
3. Strip ANSI with `biscuit_terminal::utils::escape_codes::strip_escape_codes`.
4. Assert the result against a checked-in `insta` snapshot when the
   variant has structural body content.
5. Use `assert_contains_all` for invariant tokens (error type, key
   identifiers, hint cues).

To accept new snapshots locally:

```bash
cd darkmatter
INSTA_UPDATE=always cargo nextest run -p darkmatter --test l1 error_snapshots::
```

CI runs `cargo test` without `INSTA_UPDATE`, so any drift in rendered
output fails the build.

## Adding a New Error Variant

1. Add a `ctx: SourceContext` field to the variant when the error
   originates from a file. The conventional field name is `ctx`.
2. Implement `BlockError::status_block` for the variant. Build the body
   as a `Vec<Prose>`. Use the `SourceContext` helpers for the linked
   header, frontmatter snapshot, and source excerpt.
3. Escape any user-supplied strings (`replace('_', "\\_")` etc.) before
   embedding them in Prose markup.
4. Add a snapshot test under `darkmatter/lib/tests/l1/error_snapshots/`.
5. Confirm the rendered output passes `just test` and `just lint` in the
   `darkmatter` package area.

## See Also

- [The error-message standard](./message-standard.md): what a message says
  (what failed, where, why, and how to fix it); this page covers how it is
  laid out
- [Composition problems](./composition-problems.md): what stops a run, and how
  a problem is located
- [File reference failures](./file-reference-failures.md): the class every
  failed file reference carries
- [biscuit-terminal/lib/src/errors/source_context.rs](../../../biscuit-terminal/lib/src/errors/source_context.rs)
- [biscuit-terminal/lib/src/components/status_block.rs](../../../biscuit-terminal/lib/src/components/status_block.rs)
