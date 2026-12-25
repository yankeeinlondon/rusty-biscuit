---
kind: canonical-documentation
---

# DMLS Autocomplete

Autocomplete (the LSP `textDocument/completion` capability) offers context-aware
suggestions as you type: link paths, heading anchors, fenced-code languages,
wiki targets, frontmatter schema keys and values, directives, and `{{ }}`
interpolation variables and functions.

## Eager by design

DMLS completion is **eager and self-contained**:

- Every item carries an explicit **`textEdit`** that replaces the exact token
  under the cursor — nothing is left to the client to compute.
- The server advertises **`resolveProvider: false`**: it never defers `detail`,
  `documentation`, or `textEdit` to a `completionItem/resolve` round-trip. All
  fields are present on the first response.
- Insertion is **plain text, not snippets** — no tab stops, and functions are
  inserted as a bare name with no synthesized parentheses.

This is deliberately **Zed-safe**: Zed does not resolve `completionItem.textEdit`
for performance, so a server that relies on resolve would silently misbehave
there. Eager `textEdit` works identically across VS Code, Zed, Neovim, and Helix.

## Trigger characters

Completion is offered on manual invocation and automatically after these
characters:

| Character | Triggers |
|-----------|----------|
| `/` | link and wiki path segments |
| `#` | heading anchors (`[...](doc.md#…)`, `[[target#…]]`) |
| `(` | directive options / expression function arguments |
| `.` | `ctx.` and `fm.` members inside an open `{{ }}` interpolation |

Each provider re-checks context, so a trigger character in ordinary prose
produces nothing. In particular, a `.` outside an open interpolation yields no
DSL completion items.

## What answers a completion

Completion is a provider-chain capability. Each provider contributes items for
the contexts it owns, and the registry **merges them (union, de-duplicated)** —
unlike hover, which stops at the first non-empty result. Providers run in
registration order (substrate → wiki → frontmatter → DSL).

| Provider | Context | Offers |
|----------|---------|--------|
| substrate (Markdown) | inside a link path / after `#` | document paths; `#`-anchor names for the target; fenced-code language tokens |
| wiki | inside `[[ … ]]` | wiki targets (path style configurable) and `#heading` names; never inserts a `.md` extension |
| frontmatter | inside the frontmatter block | schema keys (required-marked), enum values, boolish scaffolds, `file(...)` paths, `style.*` keys, `suggest(...)` value candidates, and `ctx.*` variables |
| DSL | on a `::` line, inside `{{ }}`, or after a frontmatter `$( … )` | directive names, per-family option keys/enum values, interpolation variables/functions, and `$()` suffixes |

### `suggest(...)` value candidates

A property whose effective schema carries a `suggest(...)` constraint offers its
candidates as **advisory** value completions — they aid discovery but never
validate (any value the type allows remains legal). Candidates are
prefix-filtered against the partial value, offered both for scalar values and
for block-sequence items (`- value`), and a suggest-bearing union arm wins over
the enum / boolish / file families for the same position. The candidates come
from the schema itself (via the library's `suggestions_for_path`), so DMLS
holds no parallel suggestion table.

### Items of an array of one scalar type

When an array's items are one scalar type (`enum(fit, fill)[]`, or `os[]`
where `os: enum(macOS, Linux, Windows)` is a named type), each item is
completed as a scalar value of that type: an `enum`'s members, a
`literal(...)` value, `boolish` spellings, or `file(...)` paths. This holds
on a `- ` line and inside a flow list. A `suggest(...)` on the array wins,
as it does for a scalar.

```yaml
$schema: ./sandboxing.yaml   # os_support: os[](required)
os_support:
  - macOS
  - Li        # offers `Linux`, replacing `Li`
```

```yaml
os_support: [macOS, ]        # the cursor after `, ` offers every member
```

An unclosed `[` (`os_support: [`) leaves the frontmatter unparseable, so
completion offers nothing until the bracket is closed; editors that close
brackets as you type never reach that state.

### Items of an array of a union

When an array's items are a union (`policy[](min(1))@./content-policy.yaml`,
or a property union of several array types), completion inside an item
comes from the library's `alternatives_for_def`:

- On a new `- ` line, every object alternative's keys (`rule: `, marked
  `(required)` when every alternative offering it requires it) and every
  scalar alternative's values (`enum` members, `literal(...)` values, and
  `suggest(...)` candidates) are offered together.
- On a later line of an object item, the keys the item already has are left
  out. If a `literal(...)` tag in the item selects exactly one alternative
  (`kind: say`), only that alternative's keys are offered; a missing,
  unknown, or conflicting tag keeps every alternative's keys.

```yaml
$schema:
    step:
      - "{ kind: literal(say; required), text: string(required) }"
      - "{ kind: literal(shell; required), run: string(required) }"
    steps: step[]
steps:
  - kind: say
    # offers `text`, not `run`
```

### Recursive types and new list items

Below a recursive named type (`item: "{ value: string, children: item[] }"`),
completion offers the referenced definition's keys and values at every
depth. Each step of the cursor's path opens only the definition it stands
on, through the library's `resolved_alternatives`, so a type the path never
reaches is never read. On an empty `- ` line of a list of objects, recursive
or not, the object's keys are offered (marked `(required)` where they are),
as they are for an object that has no keys yet. See
[Recursive types](../../docs/topics/schemas/dmls-schema-support.md#recursive-types).

### Properties whose type is pending

While a schema slot that supplies a property's whole type (a *template
type*) is unresolved, key completion offers the property with the detail
`type pending` instead of `(required)`, and its value completion offers
nothing: no member, `true`/`false`, or file path is guessed. A static arm
of the same union (`"{{ … }} | boolean"`) and every static sibling property
still complete as usual. Once the slot resolves, the resolved type's keys
and values are offered. See
[Schema Slots: In the editor](../../docs/topics/schemas/schema-slots.md#in-the-editor).

### Members of a loaded value

A `load_data` call without a contract has no declared shape: until its data
is known, its result is a container of unknown members. When it sits in a
top-level frontmatter property whose whole value is that `{{ … }}`
expression, the slot worker loads the data in the background (see
[Observed properties](../../docs/topics/schemas/schema-slots.md#observed-properties)),
and completion then offers the members the loaded value actually holds:

```yaml
names: "{{ map(load_data('people.yaml'), i => i.|) }}"   # offers `i.name`, `i.age` once observed
```

The same applies to a reference to the observed property (`people.` when
`people: "{{ load_data('people.yaml') }}"`) and to the same call written
elsewhere in the document, matched by its text. The completion request
itself reads nothing; it uses the last installed observation. Before one is
installed, while the read is pending (not approved, a URL with no fresh
cached response, a function the editor does not run), and while a refresh is
running, nothing is inferred from the data: the call offers no members, and
a property's declared type answers as usual. A call that returned more than
eight distinct values across the document stays untyped, and a call that
ran as a CSV or TSV read with `header: false` and no contract stays
`unknown[][]` (its rows complete no members), however its options were
written: literally, as `"false"`, through a variable, or by a spread.

### Only the cursor's path is typed

Completion resolves the schema along the cursor's own path and reads the
document's stored schema shapes, so completing in one item of a long list
costs the same as in a short one. It never classifies the other entries;
that happens once, on the first diagnostics pass, and completion may read
its result when it exists. See
[Frontmatter typing and its reuse](./hover.md#frontmatter-typing-and-its-reuse).

### Lifecycle stacks

The items of md's lifecycle events (`initialize`, `composed`, `failed`,
`cancelled`, `finalize`) complete from the baseline's
[lifecycle typing](../../docs/topics/schemas/definition.md#lifecycle-event-typing),
so they offer md's verbs only (`info`, `stdout`, `shell`, `set`, `stop`, …).
A verb only another host provides, such as `say`, `retry`, `notify`, or
`proxy`, is accepted there but never offered, and `shell` is not offered in
`initialize`. A key only another host treats as an event, such as Claudine's
`start`, is untyped under the baseline and offers neither. `then` and `else`
are not offered inside these stacks, because md's conditionals type them with
one pattern key.

```yaml
composed:
  - |      # offers `info`, `warn`, `shell`, `set`, `stop`, ...; not `say`
```

#### Actions written as calls

An item or a stack root written as one call (`- info('done')`,
`finalize: info('done')`, a `loop:` block's `gate: say('again')`) completes
in two parts:

- **On the name**, the verbs the host runs in that event, each with its
  positional signatures as the detail (`set_frontmatter` shows
  `set_frontmatter(file, prop, value)`). The same policy as above applies:
  `md` does not offer `say` or `proxy`, and `shell` is not offered in
  `initialize`. A pure expression function (`length`, `snake_case`) is a
  valid action but changes nothing, so it is not offered. Accepting an item
  inserts the name only; type `(` yourself.
- **After `(`**, the operands complete like any expression of that event:
  document properties, namespaces, functions, and the event's globals
  (`err` in `failed`, not in `composed`).

```yaml
initialize:
  - set_fr|                     # offers set_frontmatter
  - set_frontmatter(sp|         # offers spec, a document property
finalize:
  - info(er|                    # offers err
```

A value still being typed completes the same way: a double-quoted value
whose closing quote is not there yet (`- "info('a' + len|`), and a literal
block (`- |-` followed by `info(sp|`). No verb is offered where a call cannot
stand: as a whole `then:` or `else:` value, as a key beside `when:`, in a
mapping item's key (`- wa|rn: …` completes the key), or in a sequence's
`side_effect:` task, which keeps its one-verb mapping. Hovering a call's
name shows the verb, the event, and its signatures.

Inside a `{{ … }}` span or a `when` condition in such a stack, the
interpolation candidates (described below) also include the globals that
event may read: `err` and its members in `failed`, but not in `composed`.
Under a host with a
[lifecycle artifact](../../docs/topics/lifecycle/host-artifact.md), the
host's events are stacks for this purpose too: under Claudine, `err` is
offered in `blocked` and `failure` and not in `start` or `success`.

Built-in `md` and Claudine complete the active classifications available on
that host. A string compared with `err.code` completes exact codes. Once a
condition proves a code, `err.detail.` offers the fields declared by its
embedded message template:

```yaml
failure:
  - when: "err.code == 'interpolate/undefined-untyped'"
    then:
      - append_line: [events.log, "{{ err.detail.name }}"]
```

While typing the code, `interpolate/und|` offers
`interpolate/undefined-untyped`; after `err.detail.|`, `name` is among the
available fields. Use `failed:` for the same handler in `md`.

A partial classification narrows to the fields shared by every reachable
code. In a Claudine handler, `err.type == 'agent'` offers the intersection of
all active agent templates. Adding `err.subtype == 'plan-capped'` narrows to
plan-limit events, including the five-hour and weekly windows. An exact
`err.code == 'agent/plan-capped/weekly'` can expose fields exclusive to that
child template. The editor also completes the values of `type`, `subtype`,
and `kind` on the selected host's surface.

The same rules apply in an action operand's ternary then branch and to
literal bracket selectors such as `err['code']`. A condition on
`err.cause.code` narrows `err.cause.detail` independently: proving the outer
error's code says nothing about the cause's fields. Inequality and an else
branch establish no positive classification proof.

Claudine also completes its retained routine context code
`composition.cancelled`. An exact guard exposes `group`, `leg`, and `cause` in
its detail. This routine context has no derived `type`, `subtype`, or `kind`.

Without a proof, built-in `err.detail` is open and offers no class-specific
fields. External hosts retain their published code/detail metadata, including
the open fallback for hosts that publish none. See
[Error codes in a handler](darkmatter/docs/topics/lifecycle/host-artifact.md#error-codes-in-a-handler).

### Schema definitions

Inside a schema definition (a standalone schema file, a frontmatter
`$schema`, or a `type-definition` value), completion reads what you are in
the middle of typing from the library's tolerant cursor parser:

- At a type position, including a union arm, it offers every built-in type
  keyword and its `[]` form, plus aliases labeled as such (`any`, detail
  ``Alias of `unknown` ``), and your named types.
- Inside `alphanumeric(`, before the first `;`, it offers the type options
  not yet written in that group, each with its effect as `detail`. While the
  group is still empty the constraints are offered too; once it holds an
  option, only options are; after `;`, only constraints are.

```yaml
types:
  slug: alphanumeric(allow-dashes, |   # offers the other eight options
  id: alphanumeric(allow-dashes; |     # offers `min`, `max`, `required`, ...
```

Options are not offered inside a reference to a named `alphanumeric` type:
a use site may only repeat its definition's options.

### Type definitions inside a function argument

A string argument whose catalog parameter is a `type-definition`, such as
the `as` of `load_data`, completes as a type definition rather than as an
expression. It works in the body and in frontmatter, in a `{{ … }}` span of
any string value and in an Expression-typed value:

```markdown
{{ load_data("hosts.yaml", "{ name: str|") }}    offers `string`, `string[]`, ...
{{ load_data("hosts.yaml", "string(m|") }}       offers `min`, `max`, ...
```

```yaml
hosts: '{{ load_data(''hosts.yaml'', ''{ name: str|'') }}'
```

- The candidates are the ones a `type-definition` value gets (built-in
  types, their `[]` forms, aliases, constraints and options, and the
  `{}`/`[]`/`Name@./types.yaml` scaffolds), except your named types: an
  expression has no schema document, so `Name@this` has no target there.
- The string may still be open (`{{ load_data("x.yaml", "str`): the server
  closes it at the cursor to read the call, and diagnostics still wait for
  an expression that parses.
- The edit replaces exactly what you typed, read through the string's
  escapes (`\"`, `\\`) and the YAML quoting around a frontmatter value, and
  the inserted text is escaped the same way.
- Which arguments qualify comes from the function catalog's parameter type,
  so the file argument of `load_data` is completed as an expression.

### Keys and values of an options object

An object written as an argument whose catalog parameter declares its keys,
such as the `options` of `load_data`, completes from that declaration:

```markdown
{{ load_data("rows.txt", "string[]", {|            offers `format`, `delimiter`, `header`
{{ load_data("rows.txt", "string[]", {format: "csv", |   offers `delimiter`, `header`
{{ load_data("rows.txt", "string[]", {format: |    offers `"yaml"`, `"yml"`, `"json"`, ... (all nine)
{{ load_data("rows.txt", "string[]", {format: "cs| offers `"csv"`
{{ load_data("rows.txt", "string[]", {header: |    offers `true`, `false`
```

- At a key position (after `{` or `,`), every declared key not already
  written is offered; choosing one inserts `key: `.
- At the start of an `enum` value, every declared member is offered,
  quoted; inside an open quote, the member replaces what you typed inside
  it. `format` offers all nine names, including the aliases `yml` and
  `ndjson`.
- At the start of a `boolean` value, `true` and `false` are offered.
- Any other value position, such as `delimiter:`, gets ordinary expression
  completion, so a variable or call can be written there.
- It works in the body and in frontmatter, and the inserted text is escaped
  for the YAML quoting around a frontmatter value.
- The keys and members come from the function catalog, never from a list in
  the editor. A parameter typed plain `object`, such as the filter of
  `pr_list`, declares no keys and gets ordinary completion.

## Shell suffix completion (`$( … )::`)

After the closing `)` of a frontmatter `$( … )` value, completion offers the
five suffixes: `::ok`, `::exit-code`, `::result`, `::timeout:<seconds>`, and
`::no-cache`, filtered by the `::…` you have typed. A suffix the value already
carries is not offered again, and neither is a second result suffix, so after
`$(git diff --quiet)::ok::` only `::timeout:<seconds>` and `::no-cache` remain.
Each item's `detail` says what the suffix does; `::timeout:` is inserted
without a number.

## Interpolation completion (`{{ … }}`)

Inside an interpolation, the DSL provider offers these candidate families:

1. **Frontmatter keys** — the document's own top-level keys, plus the
   top-level properties its own `$schema` declares but leaves unset. A key
   named `doc`, `hook`, or `current_env` is offered like any other key.
2. **The `fm` root and its members** — `fm` itself, documented with its
   description from Darkmatter's reserved-root catalog, and, once the partial
   starts with `fm.`, each frontmatter key as `fm.<key>`. A key the dotted
   form cannot reach as one path (for example `$schema`) is not offered after
   `fm.`.
3. **`ctx.*` context variables** — offered fully qualified (`ctx.today`,
   `ctx.packages`, …).
4. **Expression functions** — every function in the catalog, including the
   eight list-formatting functions (`as_csv`, `as_tsv`, `as_space_separated`,
   `as_line_separated`, `as_unordered_list`, `as_ordered_list`, `as_json`,
   `as_json5`).
5. **Host globals** — every global the document's host declares: a
   registered host that identifies the document, such as Claudine's `seq`,
   `loop`, and `group`. An `md`
   document (including one two registered hosts identify) gets none.
6. **Event globals** — inside a lifecycle stack only, the globals that
   event may read under the document's host: md's events, or a host's from
   its [lifecycle artifact](../../docs/topics/lifecycle/host-artifact.md),
   such as Claudine's `start` or `failure` (see
   [Lifecycle stacks](#lifecycle-stacks)).

Matching is **prefix-based and case-sensitive**. `{{ ctx.pa }}` offers matching
`ctx.*` variables; it does not offer the removed `*_list` aliases.

These candidates are names, not values: interpolation completion does not
offer a property's enum members, literals, or object members. An enclosing
guard such as `::block when="mode != 'release'"` therefore leaves the
candidate list unchanged; hover shows the narrowed type instead
([Hover](./hover.md#formatting-rule-narrowed-local-type)).

### `ctx.*` candidate discovery

A `ctx.*` variable is offered whenever its fully qualified name is a
case-sensitive prefix match of the current partial — including an empty partial.
`{{ ` (empty), `{{ ctx`, and `{{ ctx.pa` all offer matching `ctx.*` variables, so
`{{ ctx.pa }}` offers `ctx.packages`. This is the same prefix rule
(`starts_with(partial)`) the frontmatter-key and function families use in
`interpolation_candidates`.

The two namespaces never bleed into each other, but each can be offered
independently when its prefix matches: a bare `today` candidate is the
**frontmatter** key `today`, not an alias for `ctx.today`, while the qualified
`ctx.today` is a separate candidate offered whenever the `ctx.t…` prefix matches.

The explicit-`ctx.`-prefix requirement is a **hover classification** rule, not a
completion restriction: a bare `{{ today }}` must not receive `ctx.today` *hover*
metadata even when `today` is a known context-variable tail. See
[Hover](./hover.md) for that classification.

## Collection regions

Inside a `::map` / `::filter` body, `{{ … }}` completion also offers the
locals visible at the cursor, bare and as `local.<name>`, typed by the
library's scope: the body binding, destructured fields, the mapped result, and
outer captures. It never offers a sibling callback's parameter, a local of a
closed or later region, or a frontmatter key a local shadows (`fm.<key>` still
reaches it).

On an opener line:

- **Source** — reserved roots plus frontmatter keys, locals, and `ctx` / host
  globals whose declared type is iterable.
- **Options** — `when`, `filter`, `sort`, `sort-order`, `while`, `until`,
  without those already written; `while` and `until` exclude each other and
  `sort-order` is offered once `sort` is written. `sort-order=` completes
  `asc` / `desc`.
- **Callbacks and `when`** — the expression after `=>` / `->` completes with
  the callback's own parameters (a `when` sees the enclosing scope). After
  `person.`, the local's members complete as they do in a body (see
  [Inline collection callbacks](#inline-collection-callbacks)).

## Completion item metadata

Items populate the LSP fields intended for type and documentation so editors can
render rich completion popups without a resolve round-trip.

**`ctx.<name>` variable:**

| Field | Value |
|-------|-------|
| `label` / inserted text | the qualified `ctx.<name>` |
| `kind` | `VARIABLE` |
| `detail` | the descriptor's rendered type (e.g. `string[]`) |
| `documentation` | eager Markdown containing the descriptor's description |
| `textEdit` | eagerly replaces the current interpolation token |

**Expression function:**

| Field | Value |
|-------|-------|
| `label` | the untyped signature (e.g. `as_csv(list)`) |
| inserted text | the bare function name (no parentheses) |
| `detail` | the typed signature (e.g. `as_csv(list: any[]) -> string \| error`) |
| `documentation` | the descriptor description as eager Markdown |

The type and documentation come from the single-sourced Darkmatter catalogs via
one passive adapter — DMLS does not maintain a parallel table of variable types,
function signatures, or descriptions, so completion never drifts from the
library's semantics.

## Configuration

Via `.dmls.toml`, overridden by the editor's `workspace/didChangeConfiguration`
settings and reloadable without restart (see
[DMLS Configuration](../../docs/lsp/configuration.md)):

- **`wiki.path_style`** — `shortest` / `relative` / `root-relative`: how an
  inserted wiki target is spelled.
- **`wiki.heading_completion_style`** — how `#heading` completions are rendered.

Wiki completion never inserts a `.md` extension regardless of style.

## Passivity

Answering a completion is read-only: it reads open buffers and the in-memory
workspace graph (parsing an unopened link target the first time heading
completion needs its headings) and resolves local paths, but never executes a shell command,
evaluates an expression, fetches a remote URL, or mutates a file. Offering a
`ctx.*` variable or a function does **not** compute its value.

## Not included in v1

- LSP `textDocument/signatureHelp`, active-parameter tracking, and automatic
  insertion of parentheses or arguments.
- `completionItem/resolve` (everything is eager).
- Snippet insert text / tab stops.
- Compatibility completions for the removed `ctx.*_list` variables.

## See also

- [Hover](./hover.md) — the sibling capability; how `ctx.*`, functions, and
  directives are *explained*, and the Markdown-formatting limits DMLS works
  within.
- [Diagnostics](./diagnostics.md) — problem reporting and the stable code taxonomy.
- [Features](./features.md) — the full capability overview and per-editor matrix.


## Inline collection callbacks

Inside `map(people, person => person.name)`, completion in the body prefers
`person` and `local.person`, with projected types in their details, over
same-named document properties. `fm.person` offers the document property.
Array/tuple item and object-entry types come from the shared library projection.
Nested callbacks see their enclosing locals, with the nearest binding winning.
The iterable argument is completed before the new parameter exists, and the
binding is not offered after the callback ends. Incomplete callback bodies use
the same cursor scope without executing the expression.

After `person.`, completion offers the members of the local's object type,
`person.name` and so on, with each member's type as `detail`.

A local typed by a named schema type completes exactly as the same object
written inline: every member its definition declares, in declaration order,
even when the schema constrains the whole value at that use. The details read
as hover shows them: a type the schema uses at one place shows its fields, and
a type used at two or more places shows its name.

```yaml
# types.yaml
kind: schema
types:
  Contact: "{ zip: string(required), city: string, places: string[] }"
  Person: "{ name: string(required), home: Contact(min-keys(1); required) }"
```

```markdown
---
$schema:
  team: Person[](required)@./types.yaml
---

::map team "p => p"
{{ p.home.| }}    offers `p.home.zip`, `p.home.city`, `p.home.places`
{{ p| }}          detail spells out `Person`'s fields when the schema uses
                  `Person` once, and reads `local: Person` when it uses it twice
::end-map
```

When a local can be one of several objects, its members are listed once each,
in the order the objects would show if every type the schema uses only once
were written inline. Moving a type into a named definition therefore never
reorders the list. In this example both kinds of `team` member declare
`home`, `lead`, and `deputy`, but in different orders:

```yaml
# types.yaml
kind: schema
types:
  AlphaContact: "{ zip: string }"
  ZuluContact: "{ city: string }"
  First: "{ home: AlphaContact(required), lead: string[](required), deputy: string[](required) }"
  Second: "{ home: ZuluContact(required), deputy: string[](required), lead: string[](required) }"
  Member:
    - First
    - Second
```

With `team: Member[](required)@./types.yaml`, completing `p.` offers
`p.home`, `p.deputy`, `p.lead`, the same list and order as the same two
objects written inline in the document. The rule holds for every expression
completion: `{{ }}` bodies (with `local.` too), `::map` and `::filter`
headers and their callback options, a nested `::map p.` source (which offers
only the members it can iterate), and inline callbacks in the body,
frontmatter values, and lifecycle expressions. In `{{ }}` bodies and
frontmatter values each item's `sortText` follows that order, so an editor
that sorts by `sortText` keeps it.

A local typed by a literal `load_data` contract gets its members from the
contract:

```markdown
{{ map(load_data("hosts.yaml", "{ name: string, port: number }[]"), h => h.| }}
                                                   offers `h.name`, `h.port`
```

A named reference (`"Hosts@./types.yaml"`) types the local as unknown, so
nothing is offered after `h.`; the server never opens the schema file to
find out. A call with no contract, or a computed one
(`load_data("hosts.yaml", t)`), is unknown too until the slot worker has
observed it, after which its loaded members are offered (see
[Members of a loaded value](#members-of-a-loaded-value)); the completion
request itself never opens the data file.
