---
kind: canonical-documentation
---

# List Documents

A **list document** is a YAML file of rows that Darkmatter turns into
records for you. You write each row once, as a name or a small mapping;
a `template` fills in the fields every row shares, Darkmatter adds an ID and
the row's position, and an optional `$state` schema checks each finished
row. A document reads the result with
[`load_data`](./loading-data.md#lists), the same way it reads any other
data file.

With a list document you can:

- keep a roster (terminals, agents, providers) in one file and give every
  row derived fields, such as a slug and a file name, without repeating
  them;
- state what each row must hold, and what a calling document must supply,
  and have both checked before anything uses the rows;
- read the same list from several documents, each with its own values;
- check the list without running anything, in `md schema validate` and in
  the editor.

A host such as Claudine can register its own list kind. Claudine's
`kind: sequence` file renders the same way, with its rows under `sequence:`
(see [Host list kinds](#host-list-kinds)).

## A minimal list

```yaml
# terminal-roster.yaml
kind: list
$state:
    name: string(required) -> name of the app
    url: url -> primary URL for the app
    os: enum(linux, macos, windows)[](required)
template:
    slug: "{{ dasherize(name) }}"
    file: "{{ slug }}.md"
list:
    - name: WezTerm
      url: https://wezterm.org/
      os: [linux, macos, windows]
    - name: Ghostty
      os: [linux, macos]
```

A document reads it:

```md
{{ map(load_data('./terminal-roster.yaml'), app => app.file) }}
```

`load_data('./terminal-roster.yaml')` returns the rendered rows:

```json5
[
    { name: "WezTerm", url: "https://wezterm.org/", os: ["linux", "macos", "windows"],
      slug: "wezterm", file: "wezterm.md",
      id: "wezterm", index: 1, count: 2, is_first: true, is_last: false },
    { name: "Ghostty", os: ["linux", "macos"],
      slug: "ghostty", file: "ghostty.md",
      id: "ghostty", index: 2, count: 2, is_first: false, is_last: true },
]
```

The smallest valid list is `kind: list` and `list: []`.

## The root

The root is closed: only these keys are allowed.

| Key | Required | What it holds |
| --- | --- | --- |
| `kind` | yes | the string `list` |
| `list` | yes | the rows, an array; `[]` is a list with no rows |
| `template` | no | a mapping of defaults every row starts from |
| `$state` | no | the schema each finished row must satisfy |
| `$schema` | no | what a calling document must supply (its requirements) |
| `title`, `description`, `tags`, `metadata` | no | descriptive data about the list; never read as rows or inputs |

A list has no input values and no execution controls of its own. Any other
key, such as a typo, a lifecycle event (`failed:`), or `loop:`, is
`list/invalid-type`, `list/missing`, `list/unknown` at that key. A missing or `null` `list`, or one that
is not an array, is `list/invalid-type`, `list/missing`, `list/unknown` too. An empty `template: {}` or
`$state: {}` is valid and declares nothing; `template: null` or
`$state: null` is `list/malformed` (remove the key instead).

Each row is one of:

- a **string**, which is shorthand for a row with that `name`:
  `- Ghostty` is `{ name: Ghostty }`;
- a **mapping**, which must end up with a nonblank string `name`, written
  in the row or supplied by a `template` default.

Any other row (a number, a list, `null`) is `list/invalid-type`, and a
missing, blank, or non-string name is `list/empty`, `list/invalid-type`, `list/missing`.

`$state` is an inline schema mapping, a reference to a schema file
(`$state: ./row.yaml`), or a root union of those (a YAML list of
alternatives). `$schema` is an inline mapping or a schema file reference
that describes one object. A root union is refused however it is written:
`$schema` written as a YAML list, or a reference whose file resolves to a
root union (a SimplifiedSchema `$schema` list, or a JSON Schema whose root
is `anyOf` or `oneOf`), or to a JSON Schema whose root `type` is not
`object`. For a JSON Schema the check also follows the root's `allOf` arms
and any `$ref` into the same file (`#/$defs/...`), so a union named
indirectly is refused too. The list is refused as `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown` at its
`/$schema` reference before any caller value is checked:

```yaml
# union.yaml
kind: schema
$schema:
    - topic: string(required)
    - subject: string(required)
```

```yaml
# roster.yaml: refused when rendered, whatever the caller supplies
kind: list
$schema: ./union.yaml
list: []
```

Validating the list file itself does not follow the reference, so this
refusal comes only when the list is rendered. A reference is resolved from
the list file's folder, so `./row.yaml` is a sibling of the list. A list in another Git
checkout than the calling document resolves its references in its own
checkout: `^state.yaml` is that checkout's file, not the caller's, and its
own folder is readable even though it lies outside the caller's tree.

### Schema slots in `$state` and `$schema`

`$state` and `$schema` may use [schema slots](./schemas/schema-slots.md)
(`{{ … }}` inside a schema), as a document's own `$schema` can. A slot runs
when a calling request renders the list, with that request's file-read
grants and approvals, before any row or caller value is checked:

```yaml
kind: list
$state:
    name: "enum({{ load_data('./names.json') }})"
$schema:
    app: "enum({{ ['WezTerm', 'Ghostty'] }})"
list:
    - WezTerm
```

- A slot that reads nothing, such as `{{ ['WezTerm', 'Ghostty'] }}`,
  always runs.
- A slot whose read the request has not granted fails the call with the
  slot's own code, such as `schema/not-approved/non-interactive` (with its
  `grants_needed`), never as `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown`; the file is
  not opened. Granting the list file grants nothing the slot reads.
- A dry run runs what it may and defers a slot read that would need
  approval: the call stays unchecked instead of failing.
- A list read from inside a document's own schema slot resolves the list's
  slots through that slot's session, under the same grants.
- Validating the list file itself (`md schema validate`, the editor) never
  runs a slot; it checks only how the slot is written.

## How a list is rendered

Rendering happens once per `load_data` call that reaches the list, because
every call can bring different values. The list file is still read and
parsed only once per command.

```mermaid
flowchart TD
    A["load_data reads a local YAML file<br/>whose kind is a list kind"] --> B["prepare the declarations:<br/>enter the list (cycle and depth check),<br/>parse template strings,<br/>resolve $state and $schema through the caller's read gates"]
    B --> C{"caller's values satisfy<br/>the list's $schema?"}
    C -- no --> F1["parameters/missing"]
    C -- yes --> D["for each row, in authored order:<br/>check its type and keys,<br/>expand string shorthand,<br/>fill missing template keys in template order,<br/>check its name"]
    D --> E["add id, index, count,<br/>is_first, is_last"]
    E --> G["check each row's $state view<br/>on a working copy"]
    G -- fails --> F2["list/invalid-value"]
    G -- passes --> H["return the rows<br/>(converted by as, when given)"]
```

The declarations are checked first, so a broken `template` or `$state`
fails even an empty list. The caller's requirements are checked next,
before any template runs. Then each row goes through these steps:

1. **Shorthand.** A string row becomes `{ name: <string> }`.
2. **Template defaults.** A `template` key fills only a row that does not
   write it. A written `null` is a value, so it stays. Defaults are filled
   in the order the template lists them, and each one sees the row as it
   is so far: its own fields plus the defaults filled before it. In the
   roster above, `file` reads the `slug` filled just before it, so a row
   that writes its own `slug: term` gets `file: term.md`. A default that
   reads a key filled *later* in the template reads it as unset.

   A top-level string default is interpolated: a whole `{{ … }}`
   expression keeps its type (`"{{ os }}"` returns the list), and a longer
   string returns text (`"rank={{ rank }}"`). Any other default, and any
   string nested inside a list or mapping default, is copied as written.
3. **Generated fields.** Every row gets `id`, the one-based `index`,
   `count`, `is_first`, and `is_last`, after its own keys. The ID is the
   name lowercased, with each run of characters that are not letters or
   digits replaced by one `-` and dropped at either end
   (`WezTerm (Beta)` is `wezterm-beta`); a name
   with no letters or digits gets `state`. A later row whose ID is taken
   gets the first free suffix: names `[a, a-2, a]` get IDs
   `[a, a-2, a-3]`. The `dasherize` expression function applies the same
   rule without the suffix, so a template such as
   `file: "{{ dasherize(name) }}.md"` matches a unique row's `id`
   (`kebab_case` differs: it splits `iTerm2` into `i-term2`). No row or template may write a generated field, not
   even as `null` (`list/not-allowed`).
4. **Row validation.** `$state` checks a working copy of the finished row.
   A conversion or a schema default can help the copy pass, but the
   returned row keeps its own values and keys: `rank: "3"` passes
   `rank: number` and is still returned as the string `"3"`, and a
   `default(...)` in `$state` never adds a field. Use `template` when you
   want a field filled in the returned row.

A call fails with the first problem in this order: the declarations, the
caller's requirements, then each row's type, keys, name, and template
defaults in authored order, then each finished row's `$state` in authored
order.

## What a template reads

A template default reads the row being rendered over the values of the
document that called `load_data`:

1. Reserved namespaces (`ctx`, `env`, …), host globals, and callback
   locals keep their usual meaning.
2. A row's own field, or a template key, comes next. A row field replaces
   the caller's field of the same name whole, through `fm.` too: a row with
   `config: { color: blue }` never sees the caller's `config.theme`.
3. Anything else is the caller's value.

Given `labels.yaml`:

```yaml
kind: list
template:
    label: "{{ owner }}/{{ name }}"
list:
    - a
    - name: b
      owner: row
```

a document with `owner: ada` that calls `map(load_data('./labels.yaml'),
row => row.label)` gets `["ada/a", "row/b"]`, and one with `owner: grace`
gets `["grace/a", "row/b"]`, from the same parsed file.

### Isolated keys stay with the caller

A key the calling document's schema marks
[`isolated`](./frontmatter-recursion.md#keys-a-child-never-inherits) never
reaches the list, the same rule a transcluded child follows. A template
reads it as unset, and it cannot satisfy the list's `$schema`. The
baseline's own isolated keys (`$schema`, `prologue`, the lifecycle events,
and the rest) are always kept back.

```yaml
# caller.md frontmatter
$schema:
    secret: string(isolated)
secret: s3cret
open: visible
```

```yaml
# reader.yaml
kind: list
template:
    secret_copy: "{{ secret }}"
    open_copy: "{{ open }}"
list: [a]
```

`load_data('./reader.yaml')` from `caller.md` returns a row with
`secret_copy: null` and `open_copy: visible`. A list never adds a separate
way to pass values in; if a template needs a value, the caller supplies it
as an ordinary, non-isolated property, or the row or template writes it.

### What a list requires from its caller

A list's `$schema` states what the calling document must supply. It uses
the ordinary schema grammar, including file references and imports, and
checks a copy of the caller's values (less its isolated keys) before any
row renders, even when the list is empty:

```yaml
# research.yaml
kind: list
$schema:
    research_prompt: file(required) -> the prompt each row researches
template:
    prompt: "{{ research_prompt }}"
list: [claude, codex]
```

A caller without `research_prompt` fails with `list/invalid-type`, `list/invalid-value`, whose
`key` is `research_prompt`, whose `property` is `/$schema/research_prompt`,
and whose `document` is the calling file. A conversion or default the
requirement applies never changes the caller's values.

### What a template may do

Rendering a list is passive. A template:

- can interpolate expressions and call pure functions;
- can read only what the call itself may read. The list runs with the
  calling request's file-read grants, network policy, editor restrictions,
  and [schema-slot](./schemas/schema-slots.md) restrictions, and every
  nested read and schema import passes those gates before anything is
  opened or taken from a cache. Opening a list never grants wider access.
  Every read a template makes is in the [read set](./loading-data.md#the-read-set),
  also when rendering fails;
- resolves a relative path from the list file's folder, not the caller's,
  and `^`, `&`, and the schema roots from the list's own Git checkout. For
  example, a template `"{{ load_data('^values.yaml').home }}"` in
  `/work/b/roster.yaml` reads `/work/b/values.yaml` even when a document in
  the checkout `/work/a` reads the list; `@` still searches the caller's
  launch scope;
- cannot run an effect. A function with an effect (`as_markdown`, a shell
  probe, a provider call, a network probe) is refused before its arguments
  are evaluated, inside callbacks too, and fails as
  `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`. A string default that is shell expansion
  (`"$(git --version)"`) is refused as `list/not-allowed` without
  being offered for approval; shell-looking text inside a longer string,
  such as `"a $(echo hi)"`, is just text.

### Lists that read lists

A template may read another list. Each list on the current path is
tracked by its resolved file:

- a list that reads itself, directly or through other lists
  (`a.yaml → b.yaml → a.yaml`), fails with `list/cycle`;
- a chain of more than eight lists rendering inside one another fails with
  `list/runaway` before the ninth renders (its file has already been read, so it appears in the read set).

Both errors keep the outer `load_data` call in `location`.
`detail.data_location.file` names the list whose template made the read,
`detail.property` and `detail.key` identify the template field (such as
`/template/back`), and `detail.trail` records the nested list files through
the attempted read. Each list and each row also counts against the
expression iteration budget, so a wide fan of nested lists stops too.

## Handling a list failure

A list that cannot be rendered fails the `load_data` call with one of the
typed list, expression, or schema classifications. The full table is
in [List errors](./loading-data.md#list-errors).

| Code | Typical cause |
| --- | --- |
| `list/invalid-type`, `list/missing`, `list/unknown` | an unknown root key, or a missing, `null`, or non-array rows property |
| `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown` | a malformed `template`, `$state`, or `$schema`, or a schema reference that does not resolve |
| `list/invalid-type` | a row that is neither a name nor a mapping |
| `list/empty`, `list/invalid-type`, `list/missing` | a missing, blank, or non-string `name` |
| `list/not-allowed` | a generated or host-reserved key written in a row or `template` |
| `list/invalid-type`, `list/invalid-value` | the caller does not satisfy the list's `$schema` |
| `list/invalid-type`, `list/invalid-value` | a finished row does not satisfy `$state` |
| `list/not-allowed` | a template string that is shell expansion |
| `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown` | a template default whose expression failed (its typed cause is kept) |
| `list/cycle` | a list that reads itself |
| `list/runaway` | lists nested more than eight deep |

### In a lifecycle handler

A document's `failed` event (Claudine uses `failure`) can branch on a
classification and read its typed detail. Unknown optional facts are omitted.
`detail.reason` is a token naming what failed (`missing`, `null`,
`wrong_type`, `blank`, `unknown_key`, `reserved`, `generated`,
`execution_only`, `unresolved`, `wrong_rows_key`, `requirement`, `state`, …;
the editor completes the tokens each code accepts). On `list/unknown`,
`detail.suggestion` names the rows key a misnamed one most likely meant,
and an unmet requirement or `$state` quotes the validator's own words in
`detail.validator_message`. The message is written from these facts, so
show `err.message` for the sentence and match the tokens to decide:

```yaml
failed:
    - when: "err.code == 'list/unknown' && err.detail.reason == 'wrong_rows_key'"
      then:
          - warn: "rename the rows key to `{{ err.detail.suggestion }}`"
    - when: "err.type == 'list' && err.detail.position == 'requirements'"
      then:
          - warn: "{{ err.message }}"
    - when: "err.type == 'list' && err.detail.position == 'state'"
      then:
          - warn: "row {{ err.detail.row }} breaks `$state` at {{ err.detail.property }}"
    - when: "err.code == 'list/cycle' || err.code == 'list/runaway'"
      then:
          - warn: "{{ err.message }}"
```

List events use `err.type == 'list'`, correctable disposition, and author
origin. A list's schema or expression failure retains that construct's own
classification. Other document failures also have codes; see
[The `err` global](./lifecycle/error-handling.md#the-err-global). The editor
completes active codes and narrows their fields after a classification guard.

### With `try`

`try(load_data('./roster.yaml'), [])` recovers a list failure only when a
row is at fault:

| Recovered by `try` | Always stops the composition |
| --- | --- |
| `list/invalid-type`, `list/empty`, `list/invalid-type`, `list/missing`, `list/invalid-type`, `list/invalid-value`, and `list/not-allowed` in a row | `list/invalid-type`, `list/missing`, `list/unknown`, `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown`, `list/not-allowed` in `template`, `list/invalid-type`, `list/invalid-value`, `list/not-allowed`, `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`, `list/cycle`, `list/runaway` |

The call is atomic: `try` returns its fallback, never a partial list. A
read that a dry run or the editor has to defer, a schema slot's read that
needs approval, and an exhausted iteration budget keep their own outcome
and never become the fallback or `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`. That holds
inside a callback too: a template default
`"{{ map([name], n => load_data('./secret.yaml')) }}"` whose read needs
approval fails with the slot's `schema/not-approved/non-interactive`, as the
bare `load_data('./secret.yaml')` does, and with `try(…, '')` around it as
well.

## Where a failure points

A list failure points at two places:

- `location` is the `load_data` call in the calling document, as for any
  expression failure;
- `detail.data_location` is the list file and the
  [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901) of the authored
  value at fault, with a `line` and `column` when the pointer names a value
  written in that file. A row failure also gives the one-based
  `detail.row`, and the row's `detail.id` when it has one.

| Problem | `detail.data_location.pointer` |
| --- | --- |
| a bad row | the row, `/list/1` |
| a bad written field | the field, `/list/1/name` |
| a value a template default produced | the default, `/template/slug` |
| a generated field, or a missing `$state` field | the row, `/list/1` |
| an unmet requirement | the requirement, `/$schema/topic` |
| a malformed field of an inline `$state` or `$schema` | the field, `/$state/name` (in a union arm, `/$state/1/name`) |
| a bad `$state` union arm | the arm, `/$state/1` |
| a schema reference that does not resolve | the reference, `/$state` |
| a `$schema` reference that resolves to a union or a non-object | the reference, `/$schema` |

A failure inside a schema file the list's `$state` or `$schema` names is in
that file, not the list: `detail.data_location` is the schema file, the pointer of
the declaration it refused (`/$schema/name`), and its `line` and `column` in
the text that was read. The list's reference is kept as a `related`
location, so you can see which declaration named the file:

```yaml
# roster.yaml
kind: list
$state: ./state.yaml
list: [ada]
```

```yaml
# state.yaml
$schema:
    name: "number(min("
```

```json
{
  "code": "schema/malformed",
  "related": [
    {
      "file": "roster.yaml",
      "line": 2,
      "column": 9,
      "note": "the list names the schema file at `/$state`"
    }
  ],
  "detail": {
    "reason": "grammar",
    "parser_message": "…",
    "data_location": {
      "file": "state.yaml",
      "pointer": "/$schema/name",
      "line": 2,
      "column": 11
    }
  }
}
```

In a lifecycle handler, `err.detail.data_location.file` and
`err.detail.data_location.pointer` name the same schema file and pointer.

The same rule places an `as` mismatch and a destination schema failure on
a value `load_data` returned from a list: a field the row wrote points into
the row (`/list/0/url`), a template value at its default, and a generated
value at its row. See
[Where a destination failure points](./loading-data.md#where-a-destination-failure-points).

```json
{
  "code": "list/invalid-type",
  "severity": "error",
  "location": {
    "file": "doc.md",
    "line": 1,
    "column": 1
  },
  "detail": {
    "reason": "wrong_type",
    "property": "/list/1",
    "row": 2,
    "data_location": {
      "file": "rows.yaml",
      "pointer": "/list/1",
      "line": 4,
      "column": 7
    }
  }
}
```

(The record is shortened; every field is described on
[Data Contracts](../cli/data-contracts.md#data-location).)

## Checking a list without rendering it

`md schema validate roster.yaml` and the editor (DMLS) check a list's
structure without rendering it: they read no file a declaration names and
run no template. Each problem is reported under the same classification
and pointer a call would fail with, at the line and column of the token it
is about (the key of an unknown or reserved key, the mapping that lacks a
missing value, otherwise the value):

```text
- ✗ the document roster.yaml failed schema validation:
    - list/1 [list/invalid-type] row 2 must be a name or a mapping, got a number (at line 4, column 7)
```

The check covers the root keys, the rows property, each row's type, its
reserved keys and `name` (a missing `name` only when `template` supplies
none), and the shape of `template`, `$state`, and `$schema`, even for an
empty list. An inline `$state` or `$schema` mapping is parsed as written,
and a field that does not parse is one `list/malformed`, `schema/cycle`, `schema/malformed`, `schema/missing-file`, `schema/unknown` at that
field; each bad union arm is one problem at that arm. Neither is repeated
as a general problem on `$state` or `$schema`. A `{{ … }}` slot is judged
as written and never evaluated. What only a call can judge (a `$schema` requirement, a row
against `$state`, a template expression's result, what a referenced schema
file holds) is left to the call. A registered host's list kind gets the same
checks for its rows and declarations, beside its own definition's verdict.
Where both judge the same value, the list problem is the one reported, with
one exception: a key the definition declares `removed(…)` is reported as
removed, with its replacement, even when the list kind also reserves it.
For example, Claudine's `kind: sequence` reserves the retired task key
`setup`, and a row writing `setup:` reads "key `setup` has been removed"
rather than a reserved-key error.

In `--output json`, a list problem carries its `code` and `detail` (see
[`md schema validate`](../cli/schema.md#md-schema-validate)).

## Host list kinds

A host can declare that documents of one of its YAML kinds are lists, in
a [format 4 registration](./host-registration.md#format-4-list-kinds).
The declaration names the rows property and classifies row keys:

- **execution keys** a row may write and the host runs, such as a
  Claudine task's `prompt`. They stay in the rendered row and are left out
  of the view `$state` checks;
- **reserved keys** no row or template may write
  (`list/not-allowed`, reason `reserved`), and **reserved template
  keys** only a template may not write;
- **execution-only keys**, reserved keys only the host's runner supplies.
  A `$state` that requires one fails a data read with `list/invalid-type`, `list/invalid-value`,
  reason `execution_only`, because `load_data` is not a run.

Claudine registers `kind: sequence`, whose rows live under `sequence:`:

```yaml
# agents.yaml
kind: sequence
sequence:
    - name: claude
      prompt: ./prompts/review.md
    - name: codex
      prompt: ./prompts/review.md
```

`load_data('./agents.yaml')` returns two rows with `name`, `prompt`, and the
generated fields (`id: claude`, `index: 1`, …). The rows are data: `prompt` is a value, and nothing runs.
How Claudine runs the same file is in
[Claudine's sequences](claudine/docs/topics/flow-control/sequences.md).

A registered list read follows the same rules as `kind: list`, with these
differences:

- The rows come from the host's rows property, and the root's other keys
  belong to the host's own definition, which `md schema validate` and the
  editor check. The root `$schema` is the document's schema for the host's
  runs, never caller requirements, and `load_data` does not read it.
- Templates read the calling document's values, as for any list. The
  file's own root values, `$schema` defaults, and lifecycle writes belong
  to the host's runs and are not read.
- The file is a list only when [whole-YAML kind selection](./host-registration.md#whole-yaml-documents)
  gives its `kind` to the registered definition. A built-in kind or a
  schema-root definition of the same kind shadows the host's, and the
  file is then ordinary data. Every read decides this the same way,
  including one inside a schema slot or the editor. Deciding it lists the
  list file's schema roots and reads their definitions, so a slot or the
  editor must be allowed to read those definitions too: a slot without the
  permission fails with `schema/not-approved/non-interactive`, and the editor
  leaves the read pending, rather than either guessing that the file is a
  list. Two registered definitions claiming one kind fail the call with
  `list/invalid-type`, `list/missing`, `list/unknown` at `/kind`, naming both.
- Rows written under the built-in `list:` key, with the host's rows
  property absent, are refused at `list:` with `list/invalid-type`, `list/missing`, `list/unknown`,
  reason `wrong_rows_key`. The message offers both fixes: rename the key
  to the host's rows property, or set `kind: list` when the file is a data
  list whose root a `kind: list` admits. `md schema validate`, the editor,
  and `load_data` report this one problem in place of the definition's
  missing rows property. Claudine's old `kind: sequence` + `list:` form is
  this case:

  ```yaml
  # agents.yaml: refused at `list:`; rename it to `sequence:`
  kind: sequence
  list: [claude]
  ```
- The [read set](./loading-data.md#the-read-set) names what decided the
  kind: every schema root listed (an absent one too, so creating it is a
  change) and every definition read. The editor watches them, so adding,
  editing, or removing a shadowing definition refreshes the read's typing.
  A file whose `kind` is `list`, or names no host list kind, decides
  nothing and adds nothing.

For example, with a host registering `crew` as a list kind and the
repository holding `schemas/crew.yaml` that claims `crew` without
`list-rendering`:

```yaml
# team.yaml
kind: crew
members: [ada]
```

`{{ load_data('./team.yaml') }}` returns the mapping `{kind, members}`, and
the read set lists `team.yaml`, `schemas/crew.yaml`, and the `schemas`
folders searched. A schema slot reading the same file needs
`./schemas/crew.yaml` in `permissions.file-read` as well as `./team.yaml`.

Every request knows the installed registrations, whatever host the calling
document belongs to, so `md compose` of a plain document renders a
registered list too. A host whose installed registration is still format 3
declares no list kinds; its files are read as ordinary data until the host
republishes in format 4 (see
[Rolling out format 4](./host-registration.md#format-4-list-kinds)).

## What is never a list

`load_data` renders only a **local** file parsed as YAML (any extension
with a `format: "yaml"` option) whose root mapping has a string `kind`
that is `list` or a registered list kind. Everything else is data as
written:

- a YAML file with no `kind`, a `null` or non-string `kind`, or another
  kind;
- JSON, TOML, and the other formats, even with `kind: list`;
- any URL. An allowed host grants its bytes, never a template run.

## In the editor

DMLS checks a list document as you write it (see
[Checking a list without rendering it](#checking-a-list-without-rendering-it))
and completes its root keys from the built-in definition. In a document
that reads a list, it types an uncontracted
`load_data('./terminal-roster.yaml')` from the list's declaration, without
rendering it, so a callback over the rows completes `slug` and `file`. The
rules, and when a misspelled member is reported, are in
[Typing a list read in the editor](./loading-data.md#typing-a-list-read-in-the-editor).

## See also

- [Loading Data](./loading-data.md#lists): `load_data`, `as`, the
  [List errors](./loading-data.md#list-errors) table, and the read set
- [Frontmatter and Recursion](./frontmatter-recursion.md#keys-a-child-never-inherits):
  the `isolated` rule lists share with transclusion
- [Host Registration](./host-registration.md#format-4-list-kinds): how a
  host declares a list kind, and the upgrade order
- [Lifecycle Error Handling](./lifecycle/error-handling.md#the-err-global):
  the `err` global
