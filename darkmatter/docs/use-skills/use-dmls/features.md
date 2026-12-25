# What DMLS does in the editor

The features come in layers. Every Markdown file gets layer 0. The higher
layers add support for Darkmatter features on top of it.

## Layer 0: plain Markdown

- **Go to definition** jumps from a link or `#anchor` to the file or heading
  it targets.
- **Find references** lists every link to the heading or document under the
  cursor, across the whole workspace (backlinks).
- **Document symbols** give the heading outline. **Workspace symbols** search
  headings across the workspace by fuzzy match.
- **Document links** make every link and path clickable, including `&`, `^`,
  and `@` references. Each resolves to the file `md compose` would read, even
  when that file is outside the folder you opened.
- **Folding** covers frontmatter, sections, code fences, block quotes,
  lists, and tables.
- **Hover** on a link previews its target: the title, the resolved path, the
  heading, and a summary from the target's frontmatter. The summary is the
  first non-empty `excerpt`, `summary`, `description`, or `about` string.
- **Completion** offers link paths, `#anchors`, and code-fence languages.
- **Diagnostics** report broken links, missing anchors, duplicate headings,
  and unknown fence languages (with a suggested match).

## Layer 1: wiki links

`[[note]]`, `[[note#heading]]`, and `[[note|alias]]` get completion, go to
definition, references, hover, and diagnostics:

- unresolved, ambiguous, or empty links
- a missing heading
- unsupported syntax
- portability collisions (two files that a link could mean on another
  system)

Matching is case-sensitive. It accepts a basename, a path suffix, or a path
from the wiki root, and prefers a file in the same folder. Completion never
inserts `.md`. You can turn wiki links off, or change what completion inserts,
under `[wiki]`.

## Layer 2: frontmatter

Inside the `---` YAML block, DMLS works from the document's **effective
schema**. That schema is built from these layers, each later one overriding
the one before: the built-in baseline, `[schema.extensions]` entries whose
globs match the file, matching trigger files, and the document's own
`$schema`. See [schemas.md](schemas.md).

- **Completion** offers keys (required ones marked), `enum`/`literal`
  members, `suggest(...)` candidates, `file(...)` paths, `style.*` keys, and
  booleans. A `suggest(...)` list built from a symbol query
  (`get_public_symbols()`, as in the `blast-radius` list) offers the names
  of the edited document's own package. DMLS reads them from the last index
  in Tree Hugger's cache. The list is empty at first and fills in once the
  package is indexed in the background; after that, saving, creating, or
  deleting a source file updates it, and typing in the document costs
  nothing. An editor that cannot watch files gets the update at the next
  save in the checkout. A failed or
  refused lookup leaves the value an ordinary, valid string.
- **Hover** shows a key's type, constraints, default, and `-> description`.
  Hovering a `$schema` or `file` *value* says where it resolves, or where the
  file would be created.
- **Diagnostics** report YAML parse errors, wrong types, broken constraints,
  unknown keys (a warning; an error in strict mode), missing required keys
  (strict mode only), malformed references, and bad `style.*` keys. Each is
  ranged on the exact key or value, even deep in nested YAML. In a Claudine
  prompt, a missing `required; eager` input is a warning, strict mode or not, and
  a required property that is not `eager` is never "missing": when nothing
  supplies it before the run finishes, an `output/required-property` warning
  sits on its `$schema` declaration.
- **Navigation:** go to definition on `$schema` and `file(...)` values.
- **Lifecycle stacks** (`initialize`, `composed`, `failed`, `cancelled`,
  `finalize`) are typed. Their actions complete and validate, and
  expressions inside a stack are checked against that event's globals.
  After a `when:` guard such as
  `err.code == 'schema/unknown' && err.detail.reason == 'undeclared_category'`,
  `err.detail.*` completes that event's fields (`category`, `property`,
  `namespace_file`, …) and flags any it does not declare.
- **Actions written as calls** (`- set_frontmatter(spec, 'x', [])`,
  `finalize: info('done')`): the name completes the verbs the host runs in
  that event, with their signatures, and the operands complete like any
  expression of the event. Each call the host would refuse before running
  is one error with the host's own code, so a `failure` handler can match
  it: `expression/malformed` (at the bad token),
  `lifecycle/invalid-value/call-shape` (`info('a') + 1`, or a bare
  `finalize: stop`), `expression/arguments/missing` (an empty range where
  the operand goes), `…/too-many`, `…/invalid-type`,
  `lifecycle/invalid-value/set-destination`, `lifecycle/unknown` (an
  unknown verb under Claudine; `md` ignores one), and
  `lifecycle/not-allowed/shell-call` (a `shell(…)` command that reads
  `err` or `timing`, which have no value when commands are approved). The
  outer name is never reported as an unknown function. Nothing runs while
  the editor checks.
- **Namespace categories:** in a namespace file (`kind: namespace-schema`)
  with a `categories:` list, a `category(...)` the list does not name
  (matched exactly, case included) is a `schema/unknown` error. When the
  annotation is in the file itself, it is ranged on the annotation. When it
  comes from an imported library, it is ranged on the file's `categories:`
  list, with the library's annotation as related information you can jump
  to. An annotation in a type Darkmatter ships
  (`context@darkmatter:context-variables`) links to that file only when
  your repository holds it with the same text (a Darkmatter checkout);
  otherwise the warning names its path, line, and column. Fix either the
  list or the annotation. A repeated entry is
  `schema/conflict`, a blank one `schema/malformed`.
- **Claudine documents** are checked against Claudine's schemas, globals,
  and lifecycle events once Claudine's setup has registered them in
  `~/.darkmatter.yaml`. See [schemas.md](schemas.md#claudine).

## Layer 3: the Darkmatter DSL

DMLS checks everything in this layer without running any of it.

- **Directives** (`::file`, `::code`, `::shell`, `::block`, `::map`,
  `::filter`, disclosures, and others):
  - `::` completes the directive name, and each directive's options and
    their values complete too;
  - hover explains the directive and the target it resolves to;
  - blocks fold;
  - diagnostics report an unknown directive, a malformed option, an unclosed
    block, or a malformed disclosure.
- **Transclusion** (`::file`, `::code`, `prologue`/`epilogue`):
  - targets are clickable and support go to definition;
  - "who transcludes this file?" works as find references;
  - broken targets are flagged, and **transclusion cycles** are detected and
    reported with the chain of files.
  - `interpolate=` on `::file`/`::url` completes `true`/`false`, hover
    explains it, and a literal value composition would reject is flagged at
    the option (an expression value is left to composition).
- **`::toc-linking`** targets get links and broken-path checks. A fallback
  chain `"a.md | b.md | false"` is read the way composition reads it.
- **`{{{ expressions }}}`:**
  - completion offers frontmatter keys, `fm.<key>`, `ctx.*`, and functions;
  - hover shows the value the expression would resolve to;
  - go to definition jumps to the frontmatter key, or, for a `current` or
    host-global member, to its key in the host's namespace file;
  - diagnostics report malformed expressions and unknown functions. An
    undeclared name gets the `interpolate/undefined-untyped` or `condition/undefined-untyped` advisory.
    A `current` member the document's host does not have is an error,
    `expression/unknown`: under Claudine,
    `current.claudine_pidd` (a typo) is flagged and `current.claudine_pid`
    is not; under `md`, both are flagged. Bare `current`, `(current).x`, and
    `current['x']` are never flagged.
- **Error codes in a handler.** Built-in hosts publish their active
  slash-separated codes and detail names. Completion and validation use the
  same classification registry and embedded template declarations as runtime
  reports. Exact `err.code` checks expose that event's detail fields; a
  `type` proof exposes fields common to reachable events, with `subtype`
  and `kind` narrowing further. Prove `err.cause.code` independently before
  reading cause-specific detail. Unknown or out-of-surface codes are flagged,
  as is any value compared with a member that cannot have it
  (`err.severity == 'fatal'`).
  External registered hosts retain their declared code-metadata fallback.
  Event hovers honor the client's first supported Markdown/plain preference
  and default to plain text when no format was advertised.
  - A child code completes and narrows on its own. Under
    `when: "err.code == 'lifecycle/not-allowed/resume'"`,
    `err.detail.changed[0].` offers `property`, `before`, and `after`; under
    `'lifecycle/not-allowed/shell'`, `err.detail.` offers `property`,
    `action`, and `event`. `err.code == 'lifecycle/not-allowed'` narrows to
    the parent alone; `err.type == 'lifecycle' && err.subtype ==
    'not-allowed'` offers the fields the parent and its children share, such
    as `reason`.
  - `system/file/unrepresentable-reference`, raised when a file action
    cannot store a `file` value in frontmatter or JSON Lines, completes and
    is validated like any code. Under
    `when: "err.code == 'system/file/unrepresentable-reference'"`,
    `err.detail.` offers `destination`, `property` (a JSON Pointer such as
    `/spec`), and `reference`; the code has no `reason`.
  - `err.detail.reason` is a token: where the code declares its tokens,
    completion offers them, and a sentence is never a valid value. No code
    has `err.detail.hint` or `err.detail.notes`; reading one under a code
    guard is flagged.
  - The handlers of a sequence or group nested in a Claudine document get the
    same help. A shell command that reads `err`, including a `set` value's
    `$( … )`, is an error.
  - Hovering a classified diagnostic shows the same entry `md` prints: the
    title, the message its code's template writes (explanation and remedy),
    and, where that template places one, the authored lines of the problem.
    Those lines come from the document version the diagnostic was published
    for; hover never reads the file again. The diagnostic's
    `data.user_event.message` is the prose alone, without those lines.
- **Message templates.** In a classified code's message template
  (`user-events/<code>/event.md` in the Darkmatter repository), the title
  and body read facts through `err`. DMLS completes `err`, `err.detail.`
  and the declared facts, `i.` inside a `::map`, the pure built-in
  functions, and `template_value`; the admitted directives (`::block`,
  `::end-block`, `::map`, `::end-map`, `::code`); `context=` after a
  `::code` target; and `lifecycle` or `report` under `detail-usage:`. A
  location's `line` and `column` are never offered. Each refusal is an error
  on the token it names, under a registered code with a `reason` token in
  its data: an undeclared read (`expression/unknown`), a line, host, or
  effectful read (`expression/not-allowed`), a bad `::code`, `::map`, or
  `::block` line (`directive/invalid-option`), another directive
  (`directive/not-allowed`), a declared fact nothing reads
  (`schema/not-allowed`), or a `detail-usage` entry for an undeclared fact
  (`schema/unknown`).
- **List reads.** `load_data('./roster.yaml')` of a list document
  (`kind: list`, or a registered list kind), written with a literal path
  and no `as`, is typed from the list's declaration in the background,
  without rendering it: `name` and `id` are strings, `index` and `count`
  numbers, `is_first` and `is_last` booleans, and template keys and inline
  `$state` fields are offered as possibly absent `unknown` members. A
  misspelled member is `interpolate/undefined-untyped` or `condition/undefined-untyped` only when the row
  is closed (an inline `$state` with `$constraints: { closed: true }`). An
  explicit `as` always wins. A list the editor may not read, cannot find,
  or has not read yet leaves the call untyped, with no warning.
- **Function-call checks** agree with `md compose`. A call that can never
  work is an error, for example `min(flag, 5)` with `flag` declared
  `boolean`. A call that might fail is a warning; set
  `[expressions] strict = true` to warn more.
- **`::map` / `::filter`** get source, option, and callback completion, hover
  on the local variables, and collection, directive, and expression classifications shared with
  `md compose`.
- **Triple-brace literals** (three braces on each side) are recognized as
  inert. Hover shows the text
  they compose to.
- **Shell:**
  - hovering `::shell`, `::shell-block`, or a `$(…)` value shows whether the
    command is approved, denied, or unknown;
  - a command Darkmatter's built-in blacklist refuses is a
    `shell/not-approved/rejected` error;
  - nothing is ever executed.

## Editing

- **Rename a heading** to update every `#slug` and `[[note#heading]]` link
  that points at it. If two headings have the same text, DMLS refuses rather
  than guess.
- **Rename a file** to update the links that point at it. If anything
  conflicts, nothing changes. This needs client support: it works everywhere
  except Neovim.
- **Code actions:**
  - create a missing file or wiki note;
  - add missing required keys;
  - migrate a deprecated `style:` key;
  - close an unclosed `::block`;
  - wrap a malformed `{{{ … }}}` in a triple-brace literal (three braces on
    each side);
  - turn `foo-bar`, which parses as a subtraction, into `fm['foo-bar']`.

  You can turn each category off under `[code_actions.categories]`.
- **Format Document** runs the same cleanup as `md clean` on the unsaved
  buffer: it repairs the frontmatter and applies the `style.markdown` rules.
  When formatting would change the document's meaning, for example around an
  unclosed `::block`, it declines and shows a warning saying where. There is
  no range or on-type formatting.

## When diagnostics update

- **While you type,** diagnostics appear when you pause, or after at most
  half a second if you don't. Hover and completion never wait for them and
  always see your latest edit.
- **In other open documents,** they update when your change affects them: you
  renamed a heading one links to, or edited a file one includes or a schema
  one uses.
- **After a change outside the editor,** they update when the editor reports
  it. An editor without file watching (Neovim on Linux) needs your next save.
- **With a registered host such as Claudine,** hover on one of its types can
  show the type's name for a moment after startup, then what the type holds.

## Semantic tokens

DMLS classifies Darkmatter syntax so your theme can mute it:

- `{{{ … }}}` spans carry the `interpolation` modifier;
- `::` keywords carry `directive`, and closers such as `::end-block` also
  carry `closer`;
- wiki-link brackets are `macro.wiki`, and their text is `string.wiki`;
- triple-brace literals also carry `inert`.

The editor recipes are in [install.md](install.md). VS Code and Neovim apply
semantic tokens automatically, Zed needs them turned on, and Helix doesn't
support them. `[semantic_tokens] enable = false` turns them off from the
server side.

## Editor differences

All four editors get the full feature set except for these:

| | VS Code | Zed | Neovim | Helix |
|---|:-:|:-:|:-:|:-:|
| File rename rewrites links | ✅ | ✅ | ❌ | ✅ |
| Semantic tokens | ✅ | opt-in | ✅ | ❌ |
| LSP folding | ✅ | ✅ | line-only | tree-sitter instead |
| Client file watching | ✅ | ✅ | limited on Linux (rescan on save) | ✅ |

Hover is plain Markdown text everywhere, with no images. VS Code renders it
with the most formatting.
