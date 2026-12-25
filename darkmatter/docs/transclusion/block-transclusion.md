# Block Transclusion

## Local Markdown Files

The most basic and most often used form of transclusion in Darkmatter is where you inject another local Markdown file into your Markdown document. For listing document files as a linked tree instead of inlining their content, see the [`::file-links`](../inline/file-links.md) directive.

```md
## My Section

::file ./some-reusable-content.md
```

This basic example will bring in another file's content but more specifically it will:

- load the foreign content into a `Markdown` struct of it's own and:
    - run through a full transform pipeline (including cleaning markdown, normalizing content, interpolation, and any downstream transclusion this file needs)
        - the fact that a foreign file may itself perform transclusion brings up an important point ... transclusion is an inherently recursive process
        - to implement a safe transclusion system we must ensure that we're able to detect "loops" in transclusion dependencies. A valid dependency tree for transclusion must be
- once the foreign document has been processed through it's own markdown pipeline, the foreign document is run through a "re-leveling" process to make sure that the headings structure of the foreign document _fits into_ the section it's being injected into
    - In our example above, the root document is at a H2 level when it calls for transclusion
    - this means that the top level heading in the foreign document must be made to be H3 (while maintaining it's structure)
    - this functionality exists already in the `Markdown` struct's `relevel()` function

### Frontmatter and Recursion

When we kickoff the [markdown pipeline](../darkmatter-compose-pipeline.md) we're allowed to pass in some initial "state". This "state" is a key/value structure and if it's provided then it will be provided to the base document as _default values_ for the base document's frontmatter. That means before any transforms are done the base document's frontmatter will be a merged dictionary of:

- a base of the key/value passed in as the initial state
- any frontmatter that was hardcoded on the page will be maintained (and override any conflicting value passed in)
- when both the initial state and the frontmatter have a shared property which is a key/value type:
    - we merge each property of the key/value rather than treating the object as a whole
    - this means that the resulting object will have a union of the keys specified between the two and the values of these keys will give precedence to the value in the frontmatter

This process is a form of state transfer is not confined to JUST the very start of a pipeline being started but rather happens once for every document in the document tree which is engaged with. As we've already pointed out Transclusion is a recursive process so that means that every parent document which transcludes a child document will go through the same merging of states (parent to child).

### Filepaths

We will _resolve_ file referencing by leveraging the `biscuit-file` library's [`FileReference` struct](^biscuit-file/lib/src/file_reference/mod.rs).

The example showed a relative path used to the foreign file and this is the recommended way to reference local files in most cases but it is not the only approach. Here's a summary of the allowed file referencing strategies:

- relative paths

    - the most popular and easily to reason about
    - an **explicit** relative path carries a leading `./` (or `../`) and looks for documents from the directory of the base document **only**
    - a **bare/implicit** relative path (no leading `./`, e.g. `some-content.md` or `sub/some-content.md`) is resolved **from the base document's directory first, then the repository root**

- absolute paths

    - absolute paths are allowed but they are brittle and should be avoided in 99% of cases.
    - absolute paths are identified by the leading `/` character in the filepath
        - for Windows users we're expecting use of the WSL/WSL2 shells

- ${HOME} based paths

    - we often like to refer to files _relative_ to the user's home directory
    - we support this with a leading character of `~` to indicate the home directory
    - transclusion operations which are based on either a single machine or at least the same user (with some assumed standards in how the home folder is organized)

- Repo based paths

    - When the root document is a part of a git repo it is often natural to refer to documents from the root of this directory
    - This approach is the safest approach to use when wanting to ensure that content references are always a part of the repo
    - a leading `&` character pins the reference to the repository root exactly
    - a leading `^` character is the monorepo-aware variant: it searches the enclosing package root, then the package-area root, then the repository root, and takes the most specific match
    - both forms require the document to be inside a repository and reject any target which escapes it

- Magic paths

    - a leading `@` character searches a prioritized list of roots: any roots the embedding application registered as prepends, then the package root, the package-area root, the repository root, and the user's home directory, then any registered appends
    - unlike `&` and `^`, a magic path *can* reach the user's home directory, so it is the right choice for "find it in the usual places" and the wrong choice when repository containment is the point

- ENV based paths

    - in the [Markdown Pipeline](../darkmatter-compose-pipeline.md) processing during the "prep" stages (aka, before we render transclusion) we have a Frontmatter interpolation stage which is run. This stage has access to environment variables and so it's possible to use these ENV variables to dereference your file paths.
    - for example, you could specify:

      ```md
      ::file {{ env.SOME_ENV_VAR }}
      ```

    - and by the time the _transclusion_ stage was reached this reference to an ENV variable would have been replaced with the value of that ENV variable.
    - this strategy of file referencing will typically result in an absolute path but with an abstraction layer that makes it potentially more portable then a static absolute path.

### File Trees

Every document has a **tree root** (`base_dir`): the directory its relative references (`./x.md`, `../x.md`, `x.md`) may move around in but not leave. A relative reference whose target lands outside the tree root is an error, not a missing file:

```text
repo/                    ← tree root of every document inside the repository
├── shared.md
└── docs/
    └── guide.md         ::file ../shared.md       → repo/shared.md        (inside: fine)
                         ::file ../../outside.md   → error: leaves repo/   (outside)
```

The tree root is chosen by the first rule that applies:

1. the **repository** the document is in;
2. a root the host supplied explicitly;
3. the deepest configured **vault** that contains the document;
4. the **anchor of the reference that opened the document**, when it is `~` (or a leading `{{VAR}}` file-reference anchor) and the anchor contains the document;
5. otherwise the document's own directory. This last one is only a fallback: nothing said where the tree is, so it rejects nothing.

Rule 4 is what gives a document outside any repository a boundary:

```md
<!-- work/parent.md (not in a repository) -->
::file ~/Downloads/a.md
```

```md
<!-- ~/Downloads/a.md: its tree root is ~ -->
::file ../b.md            → ~/b.md (inside the home tree)
::file ../../outside.md   → error: leaves ~
```

Opened as `::file /Users/me/Downloads/a.md` instead, the same `a.md` has no anchor, falls back to its own directory, and `../../outside.md` resolves. An anchor never replaces a tree that already contains the document: `~/repo/docs/a.md` inside the repository is still bounded by the repository.

For an environment anchor, remember that the interpolation stage evaluates `{{ … }}` before transclusion runs (see "ENV based paths" above): in `::file {{NOTES}}/inbox/a.md`, `{{NOTES}}` is evaluated as a Darkmatter expression (an unknown name, so the target becomes `/inbox/a.md`) and no anchor is left. Write the anchor with triple braces so the composed directive keeps a literal `{{NOTES}}` for the file reference to resolve:

```md
::file "{{{NOTES}}}/inbox/a.md"   → a.md's tree root is $NOTES
```

A tree-root error follows the rules in [When an Included File Fails](#when-an-included-file-fails): inside a nested document it becomes a `_Could not transclude …_` notice and a warning in lenient mode, and stops the composition with `fail_fast`. `&` and `^` keep their own repository-only rule.

### Options and Conditionals

The syntax we've covered so far for block file transclusion is just `::file <filename>` and that is how a block file transclusion MUST start but beyond that we offer a way to assign key/value pairs to modify the behavior of the transclusion. The full syntax looks something like: `::file <filename> <key>=<value> <key>=<value>` and the `keys` represent the various aspects you're allowed to modify. These include:

1. `replace`

    - In the [text replacement](./text-replacement.md) stage of the pipelining process we look for a `replace` property in the frontmatter and if it exists we use it to do a global search-and-replace of keys -> values.
    - The typical process of passing the frontmatter's `replace` dictionary from parent to child document follows the rules described above in [frontmatter and recursion](#frontmatter-and-recursion) but this replace property used as an "option" to the transclusion allows variation:
      - if this option is not used then the behavior of passing `replace` is unchanged
      - if this option is set to the value of `true` then there is an inversion of precedence:
          - instead of the child document's values being given precedence, the parent/calling document's values are given precedence
      - if this option is given a `JSON` or `JSON5` value then:
          - the key/values defined by the JSON/JSON5 will be serialized into a key/value and included in the "replace" property merge behavior
          - this modified merge process now becomes:
              - base merge: the base merging of the parent and child key/values is unchanged
              - one-off: the serialized JSON/JSON5 key/value is processed independently and _before_ the normal merge process
              - inheritance: if the child receiving this one-off change uses transclusion itself -- and thereby passes along it's own `replace` key/value to it's child then the key/value will consist of ONLY the base merge and not the one off key/value.
    - The option belongs to one inclusion, and every path that reads the child applies it. A remote child (`::file https://…` or `::url`) takes it like a local one. The reference check of `md compose` reads the child's links after the replacement, and the shell approval walk approves its commands after it. Including one file twice with different options gives each copy its own result. For example, with a child containing `[Link](./WORD.md)` and `::shell echo WORD`, `::file ./child.md replace='{"WORD":"one"}'` needs only `one.md` to exist and approves `echo one`; a second `::file ./child.md replace='{"WORD":"two"}'` composes `two` and approves `echo two`.

2. `quotation`

    - if you want the child document to be added into the document as a block quote then this property can be set to `true`.
    - if you want to add an attribution to this block quote then assign the `quotation` to the attribution text

3. `disclosure`

    If you want to add the child document as part of a progressive disclosure section of the document then assign `disclosure` to the summary text you want to show and the transcluded document will then be hidden by default but clicking on the summary text will make the transcluded content visible.

    ```md
    ::file ./long-section.md disclosure="License Agreement"
    ::file ./short-section.md disclosure=true
    ```

    - `disclosure="Summary text"` wraps the transcluded content in a `::disclosure` block with the given summary.
    - `disclosure=true` (or an empty summary) uses the default summary `"Details"`.
    - The transclusion stage emits the render-time DSL (`::disclosure`, `::details`, `::end-disclosure`), not inline HTML. The disclosure is expanded to the appropriate target during rendering. See [Disclosure Blocks](../rendering/disclosure.md) for target behavior and styling.

4. `exclude`

    Sometimes we want to transclude a document into a part of the parent document but we want to expressly **exclude** certain heading sections. This is what the **exclude** option is for:

    ```md
    ::file ./some_content.md exclude="## Bad Content for Bad People*"
    ```

    This will include the Markdown content from `./some_content.md` but before adding it it will look for a H2 section who's title _starts with_ (because of the `*` wildcard usage) and remove those sections.

    - The **exclude** command can be used more than once for a single transclusion but each exclusion needs to express the full `exclude={match-pattern}` key value pair.
    - The exclusion requires a valid _exclusion_ string; valid strings:
        - start with `## `, `### `, `#### `, `#### `, and `##### ` for the H2 to H6 headings
            - a match is achieved when
        - or equal `!prelude` - any content _before_ the first heading tag (of any level)

5. `set`

    The `set` option allows the parent document to override frontmatter properties on the transcluded child document. This is useful for parameterizing transcluded content — the child's interpolation, page blocks, replace rules, and shell directives all observe the overridden values.

    There are two forms:

    **Object form** — pass a JSON5 dictionary that deep-merges onto the child's frontmatter:

    ```md
    ::file child.md set='{name: "Bob", age: 42}'
    ```

    **Property form** — set individual properties using dot-free identifiers:

    ```md
    ::file child.md set.name="Bob" set.age=42
    ```

    Both forms can coexist on the same directive; property-form values take precedence over the object form when keys overlap.

    The merge uses a **three-layer precedence** model:

    1. **Base** — the child's own frontmatter
    2. **Middle** — the object-form `set=<dict>` payload (deep-merged onto the base)
    3. **Top** — each `set.NAME=<value>` property (overrides both layers above)

    Dict values deep-merge (union of keys, higher layer wins on leaf conflicts). Arrays and scalars (including `null`) hard-override. For example, `set.x=null` sets `x` to the literal null value — it does **not** delete the key.

    The overlay is applied **before** any of the child's pre-op pipeline stages run, so child interpolation (`{{ name }}`), page blocks (`::block when="role == 'admin'"`), replace rules, and shell directives all see the overridden values. The overlay does **not** propagate to grandchildren — only the direct child sees it.

    A remote child (`::file https://…` or `::url`) receives the overlay the same way. Everything that reads a child before composing it reads it with the overlay applied: the reference check of `md compose` validates the links of the branch the overlay selects, and the shell approval walk approves the commands with the overridden values. For example, `::file ./child.md set.word="supplied"` over a child that links `./supplied.md` only when `word == 'supplied'` needs only `supplied.md` to exist. Including one child twice with different `set` values approves each copy's commands and checks each copy's own links: when only the second copy selects a link to a missing file, the run fails on that link. A grandchild the child includes (through `::file`, `prologue:`, or `epilogue:`) does not get the overlay written over its own frontmatter, but it does inherit the child's resolved values, overridden ones included, as defaults its own frontmatter can override. The reference check prepares it the same way, and judges the child's `when=` conditions against the child's resolved frontmatter: with `::file ./parent.md set.word="supplied"` and a `parent.md` that includes `leaf.md`, a link that `leaf.md` keeps only when `word == 'supplied'` is checked, and its missing target fails the run.

    **Error handling:**

    - `set=42` (non-object JSON5) raises `InvalidFrontmatterAssignment`. Use `--allow invalid-frontmatter-assignment` to downgrade to a warning; sibling valid set clauses still apply.
    - `set.name="Bob" set.name="Mary"` raises `InvalidReassignedFrontmatterProperty`. Use `--allow reassigned-frontmatter-property` to downgrade to a warning; the rightmost assignment wins.

6. `interpolate`

    Use `interpolate=false` to bring a document's prose in **as written**: its `{{ … }}` expressions are kept as literal text instead of being evaluated. This is how you reuse a documentation page whose examples show expressions, for example in a caller skill that transcludes a passage of the package's `docs/`. `::file` and `::url` accept the option; `::code` content is already literal, so it does not.

    ```md
    ::file ../../topics/lifecycle/index.md interpolate=false
    ```

    Given this child, and a parent whose frontmatter has a `name` property:

    ```md
    Use `{{ name }}` to read a property.
    An unknown name looks like {{ undeclared }}.
    Write {{{ x }}} for an interpolation literal.
    ```

    all three lines come out exactly as they appear above. The first is not replaced by the parent's `name`, the second produces no undeclared-name warning (so it composes under `--deny all`), and the triple braces stay triple.

    **Values.** The value is a boolean, read with the usual boolean words, case-insensitive:

    | Written on the directive | Prose interpolation |
    |---|---|
    | option omitted, or `interpolate=null` | on (the default) |
    | `true`, `yes`, `on`, `1` | on |
    | `false`, `no`, `off`, `0` | off |
    | a quoted word, such as `interpolate="false"` | the same as unquoted |
    | `interpolate=` with no value, `"null"`, or any other text | error at the option |

    Repeating the option is allowed; the last value wins, but every occurrence must be valid. An invalid value stops the composition with an error that names the including file and the directive's line, for example `'interpolate=' requires a value: true or false`.

    The value may be an expression, such as `interpolate={{ flag }}` with `flag: false` in the including file's frontmatter. Like every option value it is evaluated first, and its result is then read with the words above, so a result such as `banana` is the same error at the directive's line. The editor cannot know the result, so it does not flag an expression-valued option.

    **What stays literal.** With `interpolate=false`, the child's body prose (paragraphs, headings, lists, table cells, inline code, link text and destinations) is not interpolated: its `{{ … }}` spans are never parsed or evaluated, so they read no properties or files and report no expression problems, even when malformed. Fenced and indented code stay literal even if the child sets `interpolate_code_blocks: true`; this option wins.

    **What still runs.** The option only covers prose:

    - The child's **frontmatter** is interpolated, validated, and shell-expanded exactly as before.
    - **Directive inputs** in the child keep evaluating: `when=` conditions, expressions in file targets and option values, `::map`/`::filter` sources, and `::shell` arguments and `::shell-block` bodies. Prose inside a selected or repeated block stays literal:

        ```md
        ::block when="show_example"
        Example: {{ name }}
        ::file {{ detail_file }} set.name="{{ name }}"
        ::end-block
        ```

        Here the condition, the nested target, and the `set.name` value evaluate; the line `Example: {{ name }}` is kept as written.
    - The including directive's own options (`set=`, `replace=`, `exclude=`, `when=`, `quotation=`, `disclosure=`) belong to the parent and evaluate as usual.
    - Text replacement, section exclusion, link resolution, heading adjustment, wrapping, and cleanup still apply, so a `replace` rule or a rewritten relative link can still change the included text. The option does not make a document safe to run: its directives and frontmatter can still perform approved effects.

    **Inheritance.** Once an inclusion turns prose interpolation off, every Markdown document it includes inherits that: nested `::file` and `::url` includes, frontmatter prologue/epilogue includes, and documents composed by an expression. A nested `interpolate=true` cannot turn it back on, and is accepted without a warning. The setting never reaches the parent or siblings, so the same file can be included once normally and once with `interpolate=false` and each copy keeps its own result.

    **Only for this composition.** The setting belongs to the inclusion, not to the file, and nothing is written into the output to remember it. If you save the composed result and compose that file again, its literal `{{ … }}` text is interpolated by the normal rules.

And then finally the maybe most powerful option/key is `when` which provides _conditional_ transclusion.

#### Conditional Transclusion

The `when` option allows you to express a condition which must evaluate to `true` for the transclusion to be included. When the condition is false, nothing is rendered and the directive is removed.

Transclusion uses Darkmatter's shared [Darkmatter Expressions](../topics/darkmatter-expressions.md) evaluator. That same evaluator is also used by page blocks, so `when=` behaves consistently across both features.

Conditions can read from:

- frontmatter and inherited compose state
- `ctx.*` runtime context variables
- `env.*` environment variables

Common patterns include:

- equality checks like `stage == 'draft'`
- env gates like `env.AGENT == 'claude'`
- truthy checks like `draft`
- negation like `!env.AGENT`
- compound conditions like `and(release.enabled, env.CI)`

Example:

```md
::file ./possibly-interesting.md when="or(env.OPENAI_API_KEY, env.ANTHROPIC_API_KEY)"
```

in this example:

- the two environment variables are evaluated to see if they are _truthy_
- if either one is then the condition result in a `true` outcome and the transclusion is executed

For the full grammar, truthiness rules, supported operators, functions, and edge cases, see [Darkmatter Expressions](../topics/darkmatter-expressions.md).

##### Including a file only when it exists

A guard is decided before the target is read. That lets you write an
optional inclusion in one line: with `focus` unset, or naming a file that
does not exist, the directive is removed without an error or a warning.

```md
::file "{{ focus }}" when="focus && file_exists(focus)"
```

An inclusion can be guarded by several conditions. Darkmatter checks them
from the outside in, and the first one that does not hold removes the
inclusion:

1. the `when=` of every enclosing `::block`, `::map`, or `::filter`;
2. a collection's item selection: a `::filter` predicate, or `filter=`,
   `while=`, or `until=` on a `::map` or `::filter`;
3. the directive's own `when=`, evaluated for each repeated copy with that
   copy's item in scope.

```mermaid
flowchart LR
    A["enclosing block, map,<br/>or filter when="] -->|holds| B["collection selection<br/>for this item"]
    B -->|keeps the item| C["directive's own when="]
    C -->|holds| D["evaluate the target,<br/>resolve and read it"]
    A -->|false| X["inclusion removed:<br/>target never evaluated"]
    B -->|item dropped| X
    C -->|false| X
```

Until every guard holds, nothing about the target happens: its expression
is not evaluated, its path is not resolved, no file is opened, and no URL is
requested. Once they all hold, the target follows the ordinary rules, so a
missing file there is the usual `transclude/missing-file` error, and
`--allow missing-transclusions` recovers it as it would an unguarded one.

A guarded target is evaluated when composition reaches the inclusion. An
earlier `::shell` command that writes a file is therefore visible to both
the guard and the target:

```md
::shell touch ./notes.md
::file ./notes.md when="file_exists('./notes.md')"
```

A target that is a single `{{ … }}` expression, quoted or not, and yields
`null` or `""` is skipped with one `transclude/missing` warning when it is
reached; a guard that already rules the value out avoids that warning. A
target that mixes text and an expression, such as `"{{ dir }}/log.md"`, is a
path template and is resolved as written. Unquoted, a target runs to the
next space outside any `{{ … }}`, wherever the expression sits, so
`{{ dir }}/log.md`, `./x-{{ load_data('a.json').path }}.md`, and
`{{ dir }}/{{ name }}.md` are each one template too:
a guard decides it as a whole, and its value stays one path even when it
contains spaces. Quoted or not, a template's value is one path even when it
holds the quote the template is written in: with `name: authors' notes`,
`::file './notes/{{ name }}.md'` includes `notes/authors' notes.md`. Quote a
target that holds an expression; the quotes keep the whole target together
whatever it starts with. See
[Nullable directive targets](../topics/darkmatter-expressions.md#nullable-directive-targets).

The authored target text itself is still checked: `::file "" when="false"`
is `directive/malformed`, because the empty target is what was written.

The same split applies to the calls in a guarded target. A call that can
never bind still rejects the document before anything runs, but a warning
about a call that only might be wrong waits until the target is reached.
With `year: "2026"` declared as `string`, `min(year, 2025)` warns
`expression/arguments/invalid-type` (text converts to a number only when it
holds one):

```md
::file "./reports/{{ min(year, 2025) }}.md" when="enabled"
```

With `enabled: false` the inclusion composes to nothing with no warning,
and `md compose --deny all` succeeds. With `enabled: true` the warning is
reported once, at the argument where it was written, just before the
target is read, so `--deny all` stops the document there. A guarded target
in a `::map` or `::filter` body warns once for the site, however many
copies reach it. See [Checking Function Calls](../inline/call-check.md#calls-in-a-guarded-inclusion-target).

##### Selecting existing files from a collection

A typed list of paths can be narrowed to the files that exist. Only the
paths the predicate keeps reach `::file`:

```md
---
$schema:
    paths: string[](required)
paths:
    - ./intro.md
    - ./maybe-missing.md
---
::filter paths "path => file_exists(path)"
::file "{{path}}"
::end-filter
```

A `::map` without a selection option repeats its body for every item, so a
missing path in it is an error, as it would be without the map. See
[Filter Directive](../inline/filter.md) and [Map Directive](../inline/map.md).

##### Guards do not hide commands from approval

Before anything runs, `md compose` walks every inclusion it can inspect,
whatever its condition, and collects the shell commands they hold for
approval. A child behind a false guard is still read if it exists, and its
commands still appear in the approval prompt; a guarded target that names
no file is skipped by that walk without an error. See
[Approval vs Execution](../inline/preflight-checks.md#approval-vs-execution).

The reference checks (`md validate refs`, the check `md compose` runs
before composing, and `md graph --follow --validate`) answer a different
question: which references are reached. They leave out an inclusion whose
guard is known to be false and check the ones that are active.

A dry run that cannot decide a guard yet, for example because it reads the
output of a command, keeps the directive or region as written and records
why it was not checked. Its target adds no warning of its own. See
[Dry runs](../inline/preflight-checks.md#dry-runs).

The check `md compose` runs before composing does not run frontmatter
commands either, so a value such as `flag: $(git config --file flag.toml
flags.value)` holds only the command's text there. When a guard around an
inclusion reads such a value, the check leaves the inclusion to composition,
which runs the command and decides: the check neither records nor reports
it. A guard here is the inclusion's own `when=`, an enclosing region's
`when=`, or a collection's selection (the `::filter` predicate, `filter=`,
`while=`, or `until=`). A `::map` or `::filter` whose source reads such a
value is left as written, since only the run knows its items.

```md
::filter names "n => flag != 'off'"
::file ./absent.md
::end-filter
```

Here the check does not report `./absent.md`; composition omits the copy
when the command prints `off`, and reports the missing file otherwise.

##### Conditions that are always false

A `when=` that can never be true usually means a guard was left behind by
mistake. When composition or a dry-run preview reaches such a guard on an
inclusion, or on a `::block`, `::map`, or `::filter` whose body holds an
inclusion, it reports the warning `condition/always-false` at the condition:

```md
::file ./draft-notes.md when="false"
::block when="1 > 2"
::code ./example.rs
::end-block
```

A condition counts as constant only when it reads no property or global,
calls no function, and is not built by interpolation. `false` and `1 > 2`
are constant; `draft`, `env.CI`, and `file_exists('./x.md')` are not. The
operator `false && true` is constant, but the call `and(false, true)` is a
function call and is not. A quoted condition is judged as it is read, with
its escapes decoded, so `when="\"a\" == \"b\""` is the constant comparison
`"a" == "b"` and warns at the condition as written. The
warning is reported once per authored condition in each composition of a
document, however many times a collection repeats it, and a guard inside a
region that is already removed is never reached. `err.detail.directive`
names the directive that owns the condition: `file`, `code`, `url`,
`block`, `map`, or `filter`.

The document still composes. To make the warning fail the run, use
`md compose doc.md --deny condition/always-false`; see
[Classified user-event records](../errors/user-events.md#read-document-diagnostic-occurrences)
for a lifecycle handler that reacts to it.

### When an Included File Fails

An included file is composed as part of the same composition, so what happens when it fails depends on why it failed.

- **A shell span fails the composition, exactly as it would inline.** A `::shell`, `::shell-block`, or frontmatter `$( … )` that fails without a handler (a non-zero exit with no `when_error`, a missing program, a timeout without `--allow shell-timeout`) stops the composition, and the error names the included file. A command the author gave a fallback renders that fallback, as it does inline.
- **Structural and context failures also stop it:** a cycle, the depth limit, a remote fetch that failed, a `ctx` value the composition never captured, and a command missing from the approved set.
- **Any other failure is tolerated in lenient mode (`fail_fast` off, the default).** The included file is replaced by a visible `_Could not transclude `name`_` notice, a warning is reported, and the parent composes on. With `fail_fast` on, it stops the composition.

```md
<!-- facts.md -->
::shell-block when_error="(unknown)"
git rev-list --count origin/main..HEAD
::end-block
::shell-block
just ci-local --plan
::end-block
```

Transcluding `facts.md` with `git` working but `just` missing stops the composition with an error that names `facts.md`. With `just` present and the `git` command exiting non-zero, the first block renders `(unknown)` and the composition continues.

## Non Markdown Local Files

Up to known we've focused on Markdown documents _transcluding_ other Markdown documents and that is overwhelming the most common use case, however, we do support a few other file types.

- `PDF` - we leverage the `biscuit-file` library in this monorepo to take advantage of it's ability to convert PDF's into Markdown.
- `TEXT` - any text document with a `.txt` or `.text` file extension is also allowed and just brought into the document "as is" with no expected formatting or structure.
- `CSV`, `TSV` - files with `.csv` or `.tsv` extensions can be brought in and will be converted to a Markdown table

We may add other formats over time -- Word and Excel docs and HTML are likely at some point -- but for now any other file type should result in an error.

## Remote Content

Beyond local content we support the transclusion of remote content too using the syntax:

```md
## My Section

::url https://site.com/content.md
```

The same options we used for local content can be used for remote content but remote content does introduce some additional challenges:

- Content type identification
- Network Outages
- Slow connections

For these reasons we will start by implementing only local documents.
