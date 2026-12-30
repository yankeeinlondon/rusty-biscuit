# Authoring Darkmatter documents

A Darkmatter document is CommonMark + GFM Markdown with YAML frontmatter.
Composition (`md compose`, or `compose_with` in the library) evaluates the
document's DSL, which has two parts:

- `{{{ expressions }}}`, inline;
- `::directives`, each on a line of its own.

Plain Markdown with no DSL still gets two passes: cleanup, and heading
normalization.

To check a construct before relying on it, write a small document and run
`md compose` on it. The error output names the expected signature or type.

## Pipeline order (why a feature sees what it sees)

1. A passive call check runs first. A call proven wrong anywhere, such as
   `min(flag, 5)` where `flag` is declared `boolean`, rejects the document
   before anything runs.
2. Frontmatter interpolation (pass 1), then schema validation and coercion,
   then frontmatter `$(…)` shell expansion, then interpolation pass 2.
3. `replace:` text replacement.
4. `::block when=` page blocks and the `::map`/`::filter` regions.
5. Body `{{{ }}}` interpolation.
6. `::shell` and `::shell-block`.
7. Link resolution, then transclusion (`::file`, `::code`, `::toc-linking`,
   `::file-links`). Transclusion is concurrent and recursive: each child goes
   through this same pipeline.
8. Cleanup and reflow, then link normalization on the root only.

## Frontmatter

```yaml
---
$schema:                       # optional SimplifiedSchema (or a file: $schema: ./schemas/post.yaml)
  title: string(required)
  audience: enum(internal, general public)
  people: "{ name: string, active: boolean }[]"
title: Guide
audience: general public
people:
  - { name: ann, active: true }
  - { name: bob, active: false }
replace:                       # find/replace on the body, literal and case-sensitive
  ACME: Acme Corp
version: "$(git describe --tags)"   # top-level $(…) shell expansion (needs approval)
---
```

- Duplicate keys at any depth are a parse error. Key order is preserved.
- Schema problems show the YAML line that is wrong, with the bad text marked.
  Check them with `md schema validate doc.md`; `--output json` adds the line and
  column.
- With no `$schema`, the built-in baseline schema applies. It types `style`,
  `content_policy`, and the other keys Darkmatter knows. Schema triggers in
  the repository's schema roots can attach a schema by path or by `kind`.
  `md schema triggers doc.md` shows which apply.
- `md schema about` prints the full SimplifiedSchema vocabulary. It covers
  `string`, `number`, `boolean`, `file`, `enum(…)`, `literal(…)`, objects,
  `T[]`, tuples, unions `a | b`, `unknown`/`any`, `null`, `alphanumeric`,
  `yaml`/`json`/`expression`/`shell`, modifiers like `required`, `min(0)`, and
  `suggest(…)`, and descriptions written as `-> text`.
- Bare `enum(…)` members and `suggest(…)` candidates keep interior spaces.
  Quote a value to keep leading or trailing spaces or include a comma.
- A namespace file (`kind: namespace-schema`) can list display categories
  (`categories:`, entries `Name` or `Name -> description`). Every
  `category(...)` annotation its members use, including one in a library it
  imports, must name a listed entry, matched exactly (`category(pass)` does
  not match `Pass`). `md schema validate ns.yaml` reports a miss as
  `schema/unknown` with `detail.reason: undeclared_category`; fix the list or
  the annotation. A repeated entry is `schema/conflict`
  (`duplicate_category`), a blank one `schema/malformed`.

  ```yaml
  kind: namespace-schema
  namespace: run
  categories:
      - Pass -> checks that passed
  $schema:
      count: number(category(Pass))
  ```

### Required, `null`, and defaults

A missing key and `n: null` are the same value, `null`. `required` means
only "the key must be written"; the value then has to satisfy the type. A
`default(...)` fills a missing **or** `null` value, on optional and required
properties alike, before the value is judged.

| Declaration | Key missing | `n: null` |
|---|---|---|
| `n: number` | valid, `null` | valid, `null` |
| `n: number(default(3))` | valid, `3` | valid, `3` |
| `n: number(required)` | error: missing | error: not a number |
| `n: number(required; default(3))` | valid, `3` | valid, `3` |
| `n: unknown(required)` | error: missing | valid |

```mermaid
flowchart LR
    A["authored values"] --> B["apply defaults<br/>(missing or null)"]
    B --> C["convert to the<br/>declared types"]
    C --> D["validate the<br/>completed value"]
    D -->|valid| E["composed output<br/>(holds the defaults)"]
    A -.->|"kept as written"| K["source file, md set,<br/>lifecycle stacks"]
```

- `md compose` writes defaults into the **composed** frontmatter only. The
  source file never changes, and `md set` never writes a default into it.
- `md schema validate` judges the document as if the defaults were written
  and lists them in each record's `defaults` array.
- A declared but unwritten property with no default stays unbound: no `null`
  key appears in `--frontmatter` output, `{{{ note }}}` renders empty without
  an "undeclared" warning, and a transcluded child's `required` sees it as
  missing.
- A property with a non-null literal default, such as
  `retries: number(default(3))`, is typed `number` in expressions, so it needs
  no null guard. A default written as a `{{{ … }}}` template does not count.
- `not-empty` refuses empty or blank text, an empty list, or an empty
  mapping. The old `non-null` marker is a schema error now; for an optional
  value that must not be blank, write `string(not-empty)`.

### `file` values: what you see and what is read

A property typed `file` that resolves to a local file reads as the file's
path in the Git checkout you launched in, relative to its root with `/`
separators, exactly as Git lists it. Run from `sub/` with `spec=mod.md`,
`{{{ spec }}}` is `sub/mod.md`. A file outside that checkout, in a nested
checkout, or in a run with no checkout reads as an absolute path. A
document's own lazy `file` value keeps the text it was written with.

```yaml
$schema:
    spec: file(required; eager)
dirty: "{{ contains(ctx.dirty_files, spec) }}"   # true when Git lists sub/mod.md as changed
```

- Prose, comparisons, string functions, and shell placeholders get that text.
- The file operand of `absolute`, `relative`, `file_exists`, `frontmatter`,
  `load_data`, `link`, `code_link`, a file action, and `::file {{{ spec }}}` /
  `::code {{{ spec }}}` use the file that was selected, so a document with its
  own `sub/mod.md` beside it still reads the caller's file. A plain string
  with the same text follows ordinary lookup.
- A copy (`set`, a directive's `set.copy='{{{ spec }}}'`, `with:`, a nested
  member, a `prologue`/`epilogue` entry, a `::map` item or a mapper that
  returns it unchanged, a child that inherits the value) keeps the selected
  file. Text you build is new: write
  `{{{ dirname(absolute(spec)) + '/log.md' }}}`, not
  `{{{ dirname(spec) + '/log.md' }}}`, to stay beside the selected file.
- A shell command that may run below the checkout root takes
  `"{{{ absolute(spec) }}}"`.
- A file action storing the value in frontmatter or JSON Lines writes
  `sub/mod.md`, or `&/sub/mod.md` when a same-named file beside the
  destination would win, or an absolute path. If nothing can name the file,
  it fails before writing with `system/file/unrepresentable-reference`
  (`err.detail.destination`, `property`, `reference`).
- `md compose --fm` prints `spec: sub/mod.md`. A copy saved elsewhere reads
  that beside itself first; write `&/sub/mod.md` to keep naming the root file.

Details: `docs/inline/schema-validation.md`, section "Schema-selected `file`
value materialization", and `docs/topics/side-effects.md`.

## Expressions: `{{{ … }}}`

```md
# {{ title }}
{{ upper(title) }}  {{ audience == 'public' ? "public!" : "secret" }}
{{ color || "unknown" }}            <!-- fallback; also marks the absence as intended -->
{{ map(people, p => p.name) }}      <!-- ["ann","bob"] -->
{{ filter(people, p -> p.active) }}
{{ items[0] }}  {{ releases[-1].published }}  {{ fm.title }}  {{ env.HOME }}  {{ ctx.os }}
{{ ctx.today }}                     <!-- 2026-11-08 -->
{{ date(ctx.today, "long") }}       <!-- Sun, November 8th, 2026; date(iso, fmt), fmt is a named format -->
{{ ctx.branch || "detached" }}
```

`ctx` keys include `today`, `now`, `year`, `month_name`, `time`,
`timezone`, `repo_root`, `branch`, `recent_commits`, `packages`,
`current_package`, `dirty_files`, `os`, `hostname`, `cpu_cores`, and `agent`.
The full list is in `darkmatter/registration/partials/context-variables.yaml`. An
unknown `ctx.*` key gives a warning with a "did you mean" suggestion.

### Namespaces

| Namespace | Value |
|---|---|
| a bare name, `fm.*` | the current document's frontmatter plus caller state |
| `ctx.*` | runtime context (date/time, repo/package, OS, hardware, git, documents…), captured once per request |
| `current.*` | the same keys as `ctx.*`, read live at the moment of evaluation, plus any members the document's registered host adds |
| `env.*` | the document's captured environment |
| `local.*` | the nearest `::map`/`::filter` binding |

- Truthiness, `&&`, `||`, `!`, `== != < <= > >=`, arithmetic, and the ternary
  `?:` work as in JavaScript, with null propagation.
- An undeclared name evaluates to `""`/`null` and adds the
  `interpolate/undefined-untyped` or `condition/undefined-untyped` warning.
- Function names are case-insensitive. The categories are: strings (`upper`,
  `lower`, `trim`, `replace`, `title_case`, `kebab_case`, …), collections
  (`map`, `filter`, `keys`, `values`, `length`, `contains`, `first`, `last`,
  `has_key`), type predicates (`is_number`, `is_empty`, …), math (`min`,
  `max`, `abs`, `round`), dates (`date(iso, fmt)`, `is_today`, `older_than`,
  `date_delta`, …), list formatting (`as_csv`, `as_unordered_list`,
  `as_json`, …), files (`file_exists`, `find_files(glob)`, `frontmatter(file)`,
  `load_data(file, type?)`, `relative`, `absolute`, `link`, …), git
  (`recent_commits`, `predict_conflicts(branch)`, …), repository (`package`, `package_area`), blast radius
  (`blast_radius(options?)` for the change report of the document's checkout,
  `get_symbols(query)`, `find_symbol(query)`, `get_public_symbols()`), shell probes
  (`has_command`, `can_execute`), network (`ping`, which needs an
  `--allow host=IP`), and `as_markdown(text)`. `as_markdown` composes the
  Markdown text it is given, so write `as_markdown("::file ./x.md")` to get
  a file's composed body. A bare path just returns the path. The content
  inherits the caller's values exactly as a `::file` child does.
- The full catalog, with signatures and examples, is
  `docs/topics/darkmatter-expressions.md#functions`.
- A guard narrows a value's type for the code inside it. For example, inside
  `::block when="is_number(count)"`, `count` is known to be a number.
- A registered host (configured via `register:` in `.darkmatter.yaml`) can
  provide additional expression functions declared in a `kind: expression-schema`
  catalog with a derived `.facts.json` companion. Those functions are available
  for passive call checking and completion only on documents matched by that
  host's triggers; evaluating one in `md compose` fails with
  `host function <name>() requires the host runtime` because only the host
  process runs its handlers. Callable catalogs (`expression-schema` and
  `mutation-schema`) disallow `when`, are never `$schema` targets or import
  sources, and hosts cannot register `mutation-schema` actions.
- A registered host can also add members to `current` (a namespace file
  with `namespace: current` and `extend: true`), such as Claudine's
  `current.claudine_pid` and `current.agent_pid`. They exist only in
  documents matched by that host: elsewhere `{{{ current.claudine_pid }}}`
  is an unknown `current` member and fails. Only the host process supplies
  the value, so under `md compose` the read is `null` with a
  `PartialRuntimeCapture` warning. Bare `{{{ current }}}` lists every
  admitted member name (built-in, then the host's) with `null` values. See
  `docs/topics/state-management/context-variables.md#host-members-of-current`.

### Predicting merge conflicts

`predict_conflicts(branch)` lists the files that would conflict if you merged
the named local branch into the current one:

```markdown
{{ is_truthy(predict_conflicts("feature/api")) ? "Conflicts need resolution" : "Merge is clean" }}
```

- It answers for the repository you launched in, not the document's, and
  only from commits: uncommitted changes do not count.
- `[]` always means the merge is clean. When that cannot be known, composition
  fails instead: a missing branch, unrelated histories, or a merge driver or
  filter configured for a changed file.
- It runs the `git` on your `PATH` and nothing else. No hook, merge driver, or
  filter of the repository is started, nothing is downloaded, and the
  repository is not changed. Without Git 2.38 or newer it still works, but can
  take many seconds on branches that diverged long ago.

### Blast radius and symbol queries

Four functions answer for the Git checkout that contains the document
itself (a note transcluded from another checkout answers for that one):

```markdown
---
report: "{{ blast_radius({base: 'main', document_roots: []}) }}"
---

{{ length(report.changes) }} files changed since `main`.
`main` is in {{ find_symbol('src/**#main').path }}.
```

- `blast_radius(options?)` returns the version 1 change report: changed
  files and declarations, test brackets, documents that may need an edit,
  and coverage. `options` takes only `base` (`default`, `head`,
  `upstream`, or a local ref), `depth` (a whole number of at least 1), and
  `document_roots` (a list; `[]` scans none). It runs only when a document is
  really composed: a dry run leaves it unevaluated, validation and the
  editor never run it, and a schema slot may not call it.
- `get_symbols(query)` returns matching declarations (`name`,
  `qualified_name`, `kind`, `path`, `span`), `[]` when none;
  `find_symbol(query)` returns the first or `null`. A query is a
  case-sensitive glob: `"*Event"` searches the document's package (else its
  package area), `"src/**#*Event"` the files the path glob selects, and
  `{name: "*Event"}` is the same as the plain string.
- `get_public_symbols()` lists the exported names of the document's package,
  as a `suggest(...)` list in a schema slot uses them:
  `string(no-coerce; suggest({{{ try(get_public_symbols(), []) }}}))`. A
  command may answer from an index up to an hour old, so use
  `get_symbols(query)` when the answer must include the latest saved edit.
  In the editor all three symbol calls answer from the last index, so they
  are empty until the package is first indexed.
- A failure stops composition with a registered code a `failure` handler
  matches on `err.code`: `blast-radius/invalid-base` (with
  `err.detail.requested` and `err.detail.reason`), `blast-radius/no-checkout`,
  `blast-radius/invalid-symbol-query`, or
  `blast-radius/symbol-index-unavailable` (recoverable, so `try(…, [])`
  gives `[]`).
- The report's fields are in `docs/topics/blast-radius-report.md`; the
  `claudine blast-radius` command prints the same report.

### Loading data

```md
{{ load_data("hosts.csv", "{ name: string, port: number }[]") }}
{{ load_data("export.csv", null, {header: ['label', 'years']}) }}
```

```yaml
$schema:
    hosts: "{ name: string, port: number }[]"
hosts: "{{ load_data('hosts.csv') }}"   # no contract: the property's schema judges it
```

`load_data` reads YAML, JSON, JSON Lines, CSV, TSV, TOML, or JSON5.

- The second argument, `as`, is an optional SimplifiedSchema container type.
  With it, the call converts the data and fails if it does not fit. Without
  it (or `null`), the data comes back unconverted (CSV cells stay text), and
  a whole-value frontmatter `{{{ … }}}` is judged and converted by the
  property's declared type at frontmatter validation. Give `as` when a
  callback needs converted values.
- The result is always a container: a scalar root becomes a one-element
  array, and `null` or an empty YAML file becomes `[]`.
- CSV/TSV `header` is `true` (default: the first record names the columns,
  converted to camelCase, so `First Name` is `firstName`), `false` (rows of
  cells), or a list of names used verbatim, with every record as data.
- A failure points at the line and column inside the data file; a
  destination schema failure points at the `{{{ … }}}` expression and, for a
  direct load, at the data too.

The full rules are in `docs/topics/loading-data.md`.

### List documents (`kind: list`)

A local YAML file with `kind: list` is a list document: `load_data` returns
its **rendered rows**, not the mapping as written.

```yaml
# roster.yaml
kind: list
$state:                      # optional: each finished row must satisfy it
    name: string(required)
    url: url
$schema:                     # optional: what the calling document must supply
    owner: string(required)
template:                    # optional: defaults, filled in this order
    slug: "{{ dasherize(name) }}"
    file: "{{ slug }}.md"    # reads the slug filled just before it
list:
    - Ghostty                # shorthand for { name: Ghostty }
    - name: WezTerm
      url: https://wezterm.org/
```

```md
{{ map(load_data('./roster.yaml'), app => app.file) }}
```

- The root is closed: `kind`, `list` (required, an array), `template`,
  `$state`, `$schema`, and the descriptive `title`, `description`, `tags`,
  `metadata`. Anything else is `list/invalid-type`, `list/missing`, `list/unknown`.
- Each row gets the generated `id` (the name dasherized, `-2`, `-3`, … on a
  clash), `index` (1-based), `count`, `is_first`, `is_last`. No row or
  template may write them.
- A template key fills only a row that does not write it (a written `null`
  stays). A whole `{{{ expr }}}` keeps its type; non-string defaults are
  copied as written.
- `$state` judges a **copy**: conversions and schema defaults never change
  the returned row.
- Templates read the row, then the calling document's values; a key the
  caller's schema marks `isolated` is never visible. Relative paths resolve
  from the list file. Templates run no shell (`"$(…)"` is
  `list/not-allowed`) and no effectful function, and read only what
  the call may read.
- Only a local YAML file is rendered; a URL, or another format, is data.
  A registered host kind (Claudine's `kind: sequence`, rows under
  `sequence:`) renders the same way when its host's registration is
  installed in format 4.
- Failures carry the classification of the problem, such as
  `list/invalid-type`, `list/not-allowed`, or `list/cycle`. `location` points
  to the call and `detail.data_location` holds the list file and pointer.
  `try` can recover a bad row, an invalid row name, a row state failure,
  or a reserved key in a row. `detail.reason` is a token (`wrong_type`,
  `unknown_key`, `wrong_rows_key`, `execution_only`, …), never a sentence;
  `detail.row` is a failing row's number, and an unmet requirement or
  `$state` quotes the validator in `detail.validator_message`. A `failed`
  handler can match the code and token and check that the detail it needs
  is present:

  ```yaml
  failed:
      - when: "(err.code == 'list/invalid-type' || err.code == 'list/invalid-value') && err.detail.key != null"
        then:
            - warn: "the list needs `{{ err.detail.key }}`"
      - when: "err.code == 'list/unknown' && err.detail.reason == 'wrong_rows_key'"
        then:
            - warn: "rename the rows key to `{{ err.detail.suggestion }}`"
  ```

- `md schema validate roster.yaml` checks the structure without rendering.

The full rules are in `docs/topics/list-documents.md`.

## Directives

### Conditional blocks

```md
::block when="audience == 'internal'"
Internal-only text. Blocks nest.
::end-block
```

### Transclusion: `::file`, `::code`

```md
::file ./child.md
::file ./kid.md when="audience == 'public'" set.who="Zed" exclude="## Skip"
::file child.md set='{name: "Bob", age: 42}'
::file &docs/shared/intro.md disclosure="Click to expand"
::file {{ maybe_path }}                  <!-- null/"" target: skipped, with a warning -->
::file "{{ focus }}" when="focus && file_exists(focus)"   <!-- optional file: skipped silently -->
::code ./snippet.rs                      <!-- fenced code block; language from the extension -->
::code ./demo.rs disclosure=true
::file https://example.com/x.md          <!-- needs --allow host=example.com -->
::file ../../topics/guide.md interpolate=false  <!-- child prose kept as written -->
```

- A child starts with its own frontmatter and receives eligible parent
  values as defaults. `set=` or `set.key=` supplies an explicit value
  for that inclusion.
- To keep a parent value local, declare it in the parent's schema, for
  example `$schema: {audience: string(isolated)}`. Darkmatter's baseline
  already isolates controls such as `prologue`, `ctx` and `ignore_invalid`
  while allowing partials to inherit `title`, `tags` and `replace`.
  See [frontmatter transclusion](darkmatter/docs/transclusion/fm-transclusion.md#which-values-an-included-document-inherits).
- The child's headings are re-leveled to fit under the heading that holds the
  directive. In the examples, a child's `##` became `###` under a `##`.
- The other options are `exclude="## Heading"` (repeatable; it drops that
  section of the child, matched at the child's authored level),
  `quotation=true|"caption"` (wraps the child in a blockquote),
  `disclosure=true|"summary"` (wraps it in a disclosure block), and
  `replace=true|false|{…}`. Every option needs `=value`: a bare
  `quotation` is a parse error.
- `interpolate=false` (on `::file` and `::url`) keeps the child's prose as
  written: its `{{{ … }}}` examples are not evaluated, warn about nothing, and
  stay as typed, triple braces included, even if a name matches your
  frontmatter. Use it to transclude a docs page that shows expressions. The
  child's frontmatter and directive inputs (`when=`, targets, option values,
  `::shell`) still evaluate, and every document it includes inherits the
  setting. A value other than a boolean word or unquoted `null` is an error.
- A target may use any file-reference form: `./`, bare, `&`, `^`, `@`, `~`,
  `{{{VAR}}}`, an absolute path, or `https://`.
- Guards are decided before the target: every enclosing `::block`, `::map`,
  or `::filter` `when=`, a collection's selection (`::filter` predicate,
  `filter=`, `while=`, `until=`), then the directive's own `when=`. A guard
  that does not hold removes the inclusion before its target is evaluated,
  so an unset value or a missing file there gives no error and no warning.
  A reached target that is one `{{{ … }}}` expression (quoted or not) and
  yields `null` or `""` is skipped with one `transclude/missing` warning;
  `"{{{ dir }}}/log.md"` is a path template. Quote a target that holds an
  expression.
- To include only the paths that exist, declare `paths: string[](required)`
  in `$schema` and select them: `::filter paths "path => file_exists(path)"`,
  then `::file "{{{path}}}"`, then `::end-filter`.
- Shell approval ignores guards: before anything runs, `md compose` reads
  every existing child, and every allowed remote Markdown child, even behind
  `when="false"`, and offers its commands for approval. A guarded target that
  names no file is skipped there without an error.
- A constant-false guard on an inclusion (`when="false"`, `when="1 > 2"`)
  warns `condition/always-false` at the condition;
  `--deny condition/always-false` makes it fail. See
  [Conditional Transclusion](darkmatter/docs/transclusion/block-transclusion.md#conditional-transclusion).

The other transclusion directives:

- `::toc-linking ./other.md level=h2,h3 cleanup=emoji` links to the headings
  of another file.
- `::file-links "docs/**/*.md"` (also `^docs/*.md`, `&fixes/**/spec.md`, …)
  lists the matching files as a linked file tree.

### Iteration: `::map`, `::filter`

```md
::map tags
- {{ i }}                          <!-- default item name: i -->
::end-map

::map people "p => title_case(p.name)"
- {{ p }}                          <!-- the callback's parameter name holds the RESULT -->
::end-map

::filter people "p => p.active" sort="p -> p.name" sort-order="desc"
- {{ p.name }}                     <!-- filter exposes the original item -->
::end-filter

::map data "{key, value} => {key, value}"    <!-- objects iterate as {key, value} -->
- {{ key }}: {{ value }}
::end-map
```

- The source is written bare (`people`, `ctx.packages`), never inside
  `{{{ }}}`.
- The source **must have a declared iterable type**. Declare it in `$schema`,
  for example `people: "{ name: string, active: boolean }[]"`. Without a
  declaration, composition fails with `collection/untyped-source` or
  `collection/untyped-source`. This applies even to an array of
  objects written in the frontmatter, and to any value supplied only at
  runtime. `--allow untyped-map-variables` or
  `--allow untyped-filter-variables` turns the failure into a warning.

### Shell

```md
::shell git branch --show-current

::shell-block when_error="(failed)"
git rev-parse --short HEAD
git log -1 --format=%cs
::end-block
```

- Output (stdout and stderr together) replaces the directive as live
  Markdown, at the directive's indentation.
- `{{{ }}}` values can supply **arguments only**. A value cannot choose the
  program or add `&&`, `;`, or redirections.
- Every command needs approval. See "Shell commands" in
  [cli.md](cli.md#shell-commands).

## Lifecycle events (root document, `md compose` only)

```yaml
---
initialize:
  - info: "starting {{ title }}"
composed:
  - stdout: "Generated by md compose; do not edit."
  - shell: "git rev-parse --short HEAD"
failed:
  - warn: "compose failed"
finalize:
  - success: "done"
---
```

- The order is: `initialize`, then composition, then `composed` (or `failed`
  if composition fails), then the document is written, then `finalize`.
- In Markdown mode, all lifecycle output goes to **stderr**, so stdout holds
  only the document.
- `skip` in `initialize` writes nothing and exits 0. Ctrl-C runs `cancelled`
  and `finalize`, then exits 130.
- Transcluded documents never fire their own lifecycle events.
- **An action can be a call** instead of a mapping, in the notation of a
  signature:

  ```yaml
  spec: ./review.md
  initialize:
    - set_frontmatter(spec, 'open-rulings', [])            # writes a real empty array
    - "merge_frontmatter(spec, {status: 'ready'})"          # `: ` inside, so quote the YAML value
  composed:
    - set('count', count + 1)                              # each set call is its own write
    - shell('echo ' + ctx.current_package_area)            # bytes fixed at preflight
  finalize: info('done')                                   # one call can be a whole event
  ```

  - Arguments are expressions: `spec` reads the property, `'x'` is a string,
    `[]`/`{…}` are typed. Each is evaluated once when the action runs and
    never interpolated (`info('$(date)')` prints the text). Quote string
    arguments (`say('All done')`; `say(All done)` is `expression/malformed`).
  - A call is a list item (inside `then:`/`else:` lists too) or a whole
    event; never a whole `then:`/`else:` value, never beside `when:`. At a
    root a bare name is refused: write `stop()` or `[stop]`. `- stop` in a
    list is still fine.
  - Positional arguments only: `no_error`, `shell`'s `on_error`, and `edit`'s
    `create_new`/`gui` need the mapping. An extra argument is
    `expression/arguments/too-many`, with `err.detail.mapping_options`.
  - `set('ready', true)` needs a quoted name (`set(key, 1)` is
    `lifecycle/invalid-value/set-destination`). Two `set` calls see each
    other's writes; one `set:` mapping computes every value from the state
    before it.
  - A `shell` call needs its exact bytes approved; a `template` rule never
    covers it. A value with none at approval (`err`, or a value only a `when:`
    proves present) is `lifecycle/not-allowed/shell-call`; use
    `shell: "echo {{{ x }}}"`, approved by shape.
  - Parse-time call errors (including `lifecycle/invalid-value/call-shape`
    for `info('a') + 1`) stop the document before any event; `failed`
    never sees them. `md` skips a call to a verb it does not run, with a
    warning. Full rules: `docs/topics/lifecycle/index.md#writing-an-action-as-a-call`
    and `docs/topics/lifecycle/error-handling.md#errors-in-actions-written-as-calls`.
- `edit: "notes/{{{ slug }}}.md"` (or `{file, create_new, gui}`) opens the file
  in your editor, waits for it to close, then runs the next action. A missing
  file is created first; `create_new: true` refuses an existing one; `gui`
  picks a graphical (`true`) or terminal (`false`) editor. A known editor gets its
  wait flag (`code --wait`); one that cannot wait is never chosen. A terminal editor needs stdin,
  stdout, and stderr on a terminal, so it fails with `--output json`, a
  redirected stdout, or a document read from stdin.
- On Linux and macOS a terminal editor holds the terminal while it is open: a
  Ctrl-C you type goes to the editor, not to `md`. Quit the editor to go on
  (`:cq` fails the action), or signal `md` itself to cancel the run, which
  stops the editor (`SIGTERM`, then `SIGKILL` after 2 s). `md` takes the
  terminal and its settings back when the editor exits; if it cannot lend or
  restore the terminal, the edit fails (`prepare the terminal` or
  `restore the terminal`).
- The target is mandatory: `edit: null`, `edit: []`, a blank path, or a long
  form without `file` is an error. A number or boolean names a file by its
  text, whether written (`edit: 5` opens `5`) or produced by a template
  (`edit: "{{{ issue }}}"` with `issue: 5` opens `5`); a template result that
  is `null`, a list, or blank fails when the action runs.
- Flags (`no_error`, `create_new`, `gui`) are literals, never evaluated.
  `true`/`false` and boolean-like text (`"yes"`, `"off"`) work; omitted or
  `null` takes the default (`false`; for `gui`, either editor); a native
  number or a `{{{ … }}}` template is an error.
- Write `no_error` once per action. Setting it both inside the long form and
  beside it fails `md compose` before any event fires, even when the values
  agree (`md schema validate` does not catch this). The `no_error: false`
  that schema validation fills in never counts as a second placement.
- Every file action (`edit`, the `*_frontmatter` writers, `ensure_file`,
  `ensure_dir`, `append_line`, `append_jsonl`) writes only inside the working
  tree you launched `md` in: the repository or worktree top level, or the
  launch directory outside a repository. A relative path resolves like a
  read from the document: an existing file is the one a read finds (for
  `notes.md`, the document's folder, then the repository root), a missing one
  is created beside the document. Write `./notes.md` to pin the document's
  folder, or `{{{ ctx.cwd }}}/notes.md` for the launch directory. A prompt
  stored outside your project cannot write beside itself; a target outside
  the boundary, through a symlink too, is refused before anything is created.
- `initialize` runs before schema validation, so its effects stay done when
  the frontmatter is then refused (the run goes on to `failed`, `finalize`).
  Put effects that must not happen for an invalid document in `composed`.
- `err` in `failed`/`finalize` is the classified record: `err.code`,
  `err.type`/`err.subtype`, `err.app` (`md` here), `err.message`, typed
  `err.detail.*`. `err.message` is the prepared explanation and remedy as
  prose; it never holds lines of the document. `err.detail` holds typed
  facts only: where a code has `err.detail.reason` it is a snake_case token
  to compare (`when: "err.code == 'frontmatter/malformed' &&
  err.detail.reason == 'yaml_syntax'"`), and no code has `err.detail.hint`
  or `err.detail.notes`. Text quoted from outside has its own name, such as
  `err.detail.parser_message` or `err.detail.os_error`; what Darkmatter's
  own parsers refuse arrives as a token to compare, such as
  `err.detail.syntax == 'unexpected_end'` on `expression/malformed`,
  `err.detail.failure == 'missing_target'` on `directive/malformed`,
  `err.detail.syntax == 'pipe'` on `shell/malformed`,
  `err.detail.fault == 'division_by_zero'` on
  `expression/arguments/invalid-value`, or
  `err.detail.rule == 'stack_type'` on `lifecycle/invalid-type`. Exact equality never
  matches a child code: a refused action
  is `lifecycle/not-allowed` (with a `detail.reason` token such as
  `before_preflight`) or its child `lifecycle/not-allowed/shell` (a shell in
  `initialize`, refused before any event runs). Match the family with
  `when: "err.type == 'lifecycle' && err.subtype == 'not-allowed'"`.
- **Guard `err.detail` on its code.** An `err.code == '…'` guard gives that
  code's detail fields their types; a call that misuses one is refused before
  the document's first action. A `shell` action's failure is the run error's
  cause, which needs a guard of its own:

  ```yaml
  failed:
    - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
      then:
        - warn: "The command exited with {{ err.cause.detail.exit_code }}."
  ```

  A family guard (`err.type == 'system'`) proves only the fields every
  matching code has; `!=`, `||`, and `else:` prove nothing.

## Style (rendering)

`style:` frontmatter controls rendering, for example `style.page.theme`,
`style.page.max-width`, `style.page.code.theme`, and `style.markdown.*`
(formatting rules for `md clean`). Per-run setters override it:
`md doc.md style.page.theme=github`. To see the keys, press Tab after
`md doc.md style.`, or run `md list-themes` for the theme names.
