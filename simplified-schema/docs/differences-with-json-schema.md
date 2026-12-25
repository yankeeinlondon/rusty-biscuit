---
kind: canonical-documentation
---
# Differences With JSON Schema

Use this page to decide which language to write a schema in, to translate a
JSON Schema rule into Simplified Schema, or to find out what a JSON Schema
tool will miss when you give it an exported Simplified Schema. It covers
both directions: what Simplified Schema adds, what JSON Schema says that
Simplified Schema says differently or only in part, and what is missing.

You do not need to know either language to follow it. Each rule comes with a
short example.

## The Two Languages

A **schema** is a description of the shape data should have: which keys
(property names) must be present, what kind of value each one holds, and which
values are allowed. **Validation** is checking a piece of data against a
schema and reporting where it does not fit.

**JSON Schema** is the widely used standard for writing schemas. A JSON Schema
is itself a JSON document built from **keywords**: fixed property names such
as `type`, `required`, `minimum`, or `enum`, each with a defined meaning.
JSON Schema has several versions, called drafts or **dialects**; this page
compares against **Draft 2020-12**, the current one.

**Simplified Schema** describes the same kind of data in YAML, with one short
**type string** per property: `{type}({constraints}) -> {description}`. It
was built to check the frontmatter of Markdown documents and YAML files, so
it also knows about files, dates, and values typed by hand.

### Terms

- **YAML**: a text format for data, written as indented `key: value` lines.
  Every JSON value can be written in YAML.
- **Frontmatter**: the YAML block between two `---` lines at the top of a
  Markdown file.
- **`null`**: the value meaning "no value". YAML writes it `null` or `~`.
- **Annotation**: a keyword that carries information for tools (a
  description, an example) but has no effect on whether data is valid.
- **`$defs` and `$ref`**: JSON Schema's way to define a schema once under a
  name (`$defs`) and point to it elsewhere (`$ref`).
- **Union**: a property that accepts a value matching any one of several
  types. JSON Schema writes it with the `anyOf` keyword. A **discriminated
  union** is one whose options each have a fixed tag value, such as
  `kind: created`.
- **Root**: the top level of the data, as opposed to a nested object. A
  **root union** is a list of whole-document schemas; the document must match
  at least one. Errors against a root union start with `arm[N]:`, the number
  of the closest option, counted from 0.
- **Soft and strict validation**: see
  [Almost-right values are converted](#almost-right-values-are-converted).
- **Darkmatter and `md`**: Darkmatter is the Markdown tool built on
  Simplified Schema; its `md schema validate <file.md>` command checks a
  file's frontmatter. `md` adds a built-in **baseline schema** for common
  frontmatter keys, which is why its messages sometimes mention keys you did
  not write.

### The same schema in both

Each example on this page is the frontmatter of one Markdown file: a
`$schema` key holding the schema, and beside it the data checked against it.

```markdown
---
$schema:
    title: string(required) -> The page title
    tags: string[]
    status: enum(draft, published)
    priority: number(integer; min(1); max(5))
status: final
priority: 9
---
```

The same rules in JSON Schema:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "properties": {
    "title": { "type": "string", "description": "The page title" },
    "tags": { "type": "array", "items": { "type": "string" } },
    "status": { "enum": ["draft", "published"] },
    "priority": { "type": "integer", "minimum": 1, "maximum": 5 }
  },
  "required": ["title"]
}
```

Both reject the data for the same three reasons:

```text
- title is a required property
    The page title
- status "final" is not one of "draft" or "published"
- priority 9 is greater than the maximum of 5
```

They are not exact equivalents: the Simplified Schema version also accepts
`priority: null` (see
[An optional property accepts `null`](#an-optional-property-accepts-null)).

### How the two relate

The simplified-schema package **converts** every Simplified Schema into Draft
2020-12 JSON Schema before anything is checked. What happens next depends on
who validates:

- **simplified-schema itself** (through `md`, or `validate_soft` /
  `validate_strict` in Rust) checks every standard keyword plus its own
  additions: applied defaults, converted values, custom formats and keywords
  named `darkmatter-*` and `x-darkmatter-*`
  ([Custom Vocabulary](./topics/custom-vocabulary.md)), and hints.
- **Another JSON Schema validator**, given the exported schema
  (`SimplifiedSchema::to_json_schema` in Rust), checks every standard keyword
  except `format`, which Draft 2020-12 treats as an annotation unless the
  validator is asked to assert formats. It knows none of the additions. See
  [What is lost when you export](#what-is-lost-when-you-export).

simplified-schema can also validate against a raw JSON Schema `.json` file
you wrote by hand, which is how you reach a JSON Schema feature that
Simplified Schema lacks.

```mermaid
flowchart LR
    S["Simplified Schema"] --> P["simplified-schema"]
    R["raw .json schema"] --> P
    S -->|"to_json_schema"| J["JSON Schema"]
    J --> V["other validator"]
    P --> PR["defaults, conversion,<br/>custom checks, hints"]
    V --> VR["standard keywords only"]
```

## Summary

Status legend:

- **Simplified only**: JSON Schema has nothing comparable.
- **Same meaning**: both can say it; the syntax differs.
- **Different rules**: both have the idea, but it behaves differently.
- **Partial substitute**: Simplified Schema covers the common case.
- **JSON Schema only**: no substitute; use a [raw JSON Schema file](#using-a-raw-json-schema-file).
- **Not supported**: neither Simplified Schema nor a raw file here.

| Topic | Simplified Schema | JSON Schema | Status | See |
| --- | --- | --- | --- | --- |
| Basic types, lists, unions, tuples | `string[]`, `"string \| number"`, `tuple([number, number])` | `type`, `items`, `anyOf`, `prefixItems` | Same meaning | [Direct equivalents](#keywords-with-direct-equivalents) |
| What `$schema` holds | the schema, or a path to one | the dialect URI | Different rules | [`$schema`](#schema-holds-the-schema-not-a-version) |
| An optional property set to `null` | accepted | rejected unless allowed | Different rules | [`null`](#an-optional-property-accepts-null) |
| Undeclared keys in a nested object | rejected | accepted | Different rules | [Closed objects](#nested-objects-are-closed-the-root-is-open) |
| `default` | applied | annotation only | Different rules | [Defaults](#defaults-are-applied) |
| Almost-right values (`"4"` for a number) | converted (soft validation) | rejected | Simplified only | [Conversion](#almost-right-values-are-converted) |
| `allOf` / object reuse | stacked constraints; `...name` replaces properties | `allOf` intersects | Partial substitute | [`allOf`](#allof-satisfy-every-schema) |
| `date`, `email`, `url` formats | always checked | checked only if asserted | Different rules | [Built-in types](#richer-built-in-types) |
| `datetime`, `file`, `yaml`, `json`, URL schemes | built-in types | none | Simplified only | [Built-in types](#richer-built-in-types) |
| Pattern keys | declared keys win over patterns | `patternProperties` applies to both | Different rules | [Keys](#keys-that-guide-the-author) |
| Key counts | `min-keys`, `max-keys`, `uncounted-keys` | `minProperties`, `maxProperties` | Same meaning, plus `uncounted-keys` | [Keys](#keys-that-guide-the-author) |
| Removed keys, did-you-mean hints | `removed(...)`, hints | none | Simplified only | [Keys](#keys-that-guide-the-author) |
| Named and imported types | `contact@./types.yaml` | `$defs` + `$ref` | Same meaning | [Named types](#named-types-and-imports) |
| `oneOf` | union with `null`-typed exclusions | `oneOf` | Partial substitute | [`oneOf`](#anyof-and-oneof-match-one-of-several) |
| `not` | `not-empty`, a key typed `null`, `removed(...)` | `not` | Partial substitute | [`not`](#not-anything-except) |
| `if` / `then` / `else` | discriminated unions | `if`/`then`/`else` | Partial substitute | [`if`](#if--then--else-conditional-rules) |
| `dependentRequired` | root union | `dependentRequired` | Partial substitute | [`dependentRequired`](#dependentrequired-if-one-key-is-present-require-another) |
| `propertyNames` | pattern key with no catch-all | `propertyNames` | Partial substitute | [`propertyNames`](#propertynames-rules-for-key-names) |
| `enum` of numbers or booleans | `literal(1) \| literal(2)` | `enum: [1, 2]` | Partial substitute | [`enum`](#enum-and-const-with-non-text-values) |
| Optional but never `null` | none | `type` alone | JSON Schema only | [Missing](#what-is-missing) |
| Exclusive bounds, `multipleOf`, `contains` | none | yes | JSON Schema only | [Missing](#what-is-missing) |
| `$id`, `$anchor`, `$dynamicRef` | none | yes | JSON Schema only | [Missing](#what-is-missing) |
| `title`, `readOnly`, `writeOnly`, `contentEncoding` | none | yes | JSON Schema only | [Missing](#what-is-missing) |
| `uuid`, `ipv4`, `hostname`, and other formats | none | `format` | JSON Schema only | [Missing](#what-is-missing) |
| Remote references (`https://…`) | none | `$ref` to a URL | Not supported | [Missing](#what-is-missing) |
| Lookaround and backreferences in regexes | none | ECMA-262 regex | Not supported | [Missing](#what-is-missing) |

## Surprises for JSON Schema Users

These differences catch people who already know JSON Schema. Each one looks
familiar and behaves differently.

### `$schema` holds the schema, not a version

In JSON Schema, `$schema` names the dialect. In Simplified Schema it holds the
schema itself, or a path to a file that holds it:

```yaml
$schema: ./schemas/page.yaml
title: Release notes
```

A raw JSON Schema file referenced this way still declares its own dialect
inside the file. See [Authoring a Schema](./topics/language/index.md).

### An optional property accepts `null`

In JSON Schema, `{ "type": "number" }` rejects `null`. In Simplified Schema,
every optional property accepts `null` as well as being left out:

```yaml
$schema:
    note: number
note: null      # valid
```

The converted JSON Schema says so explicitly:
`"anyOf": [{ "type": "null" }, { "type": "number" }]`.

`required` means "the key must be written". A required property rejects
`null` unless its type admits it:

```yaml
$schema:
    note: number(required)
note: null      # note null is not of type "number"
```

```yaml
$schema:
    note: unknown(required)
note: null      # valid: unknown admits null, and the key is written
```

There is no way to say "optional, but never `null`"
([What is missing](#what-is-missing)). To reject blank text or an empty list,
use [`not-empty`](#not-empty). Details:
[Null-admitting properties](./topics/language/types.md#null-admitting-properties).

### Nested objects are closed; the root is open

A JSON Schema object accepts keys it does not declare unless you add
`"additionalProperties": false`. In Simplified Schema every nested object
rejects undeclared keys, and offers a correction:

```yaml
$schema:
    author: "{ name: string(required), email: email }"
author:
    name: Ada
    emial: ada@example.com
```

```text
- author Additional properties are not allowed ('emial' was unexpected)
    hint: did you mean `email`?
```

The root is open, so frontmatter can carry keys the schema does not mention.
Close it with `$constraints`:

```yaml
$schema:
    $constraints: { closed: true }
    title: string
title: Notes
extra: 1        # root Additional properties are not allowed ('extra' was unexpected)
```

To open a nested object, add a `<string>: unknown` catch-all. Declared keys
stay typed:

```yaml
$schema:
    author: "{ name: string(required), <string>: unknown }"
author:
    name: Ada
    twitter: "@ada"     # valid
```

The catch-all may be typed too: `"{ <string>: number(min(0)) }"` matches
`additionalProperties: { "type": "number", "minimum": 0 }`. The `object` type
accepts any mapping without checking its contents. See
[Closed roots](./topics/language/objects-and-named-types.md#closed-roots-closed).

### Defaults are applied

In JSON Schema, `default` is an annotation and never fills anything. In
Simplified Schema a default fills a property that is missing or `null` before
the value is judged, in both soft and strict validation:

```yaml
$schema:
    retries: number(required; default(3))
# retries is not written: valid, and the result holds retries: 3
```

A default must satisfy its own property's type and constraints. See
[Applying defaults](./topics/validation.md#applying-defaults).

### Almost-right values are converted

YAML written by hand often has the right value in the wrong form: `"4"`
quoted where a number is expected, `yes` for a boolean. Simplified Schema
offers two kinds of validation:

- **Strict** validation applies defaults, then accepts a value only as
  written, as JSON Schema does. It is available from Rust
  (`validate_strict`).
- **Soft** validation applies defaults and converts almost-right values, then
  judges the result. It never changes your input; it returns a converted
  copy. `md schema validate` uses soft validation.

```yaml
$schema:
    count: number
    flag: boolean
    version: string
count: "4"      # becomes 4
flag: "yes"     # becomes true
version: 1.2    # becomes "1.2"
```

The rules are fixed and deliberately few. Soft validation never converts
`null`, never wraps a single value into a list, and never rounds:

```yaml
$schema:
    count: number(integer)
    tags: string[]
count: "2.5"    # converted to 2.5, which fails integer
tags: solo      # "solo" is not of type "array"
```

See [Conversion](./topics/conversion.md#conversion-rules) and
[Strict and Soft Validation](./topics/validation.md).

## What Simplified Schema Adds

### Short type strings

A property, its type, its constraints, and its description fit on one line,
and the description is printed under a failure (see
[The same schema in both](#the-same-schema-in-both)).
`md schema detect <file.md>` writes a first draft from existing frontmatter:

```yaml
$schema:
    title: string
    tags: string[]
    count: number(integer)
    when: date
```

### Richer built-in types

JSON Schema has a handful of value types and an optional `format` keyword.
Simplified Schema has built-in types that check more, and it always checks
them:

```yaml
$schema:
    when: datetime
    source: file(eager)
    homepage: url(scheme(https))
    notes: yaml
when: 2026-13-99T00:00:00      # is not an ISO-8601 datetime
source: ./missing.md           # no existing file matched reference `./missing.md` …
homepage: http://example.com   # does not use an allowed URL scheme (https)
notes: "a: ["                  # fails: the text is not valid YAML
```

| Type | Checks | Nearest JSON Schema |
| --- | --- | --- |
| `datetime`, `time` | ISO 8601; the time-zone offset is optional | `format: date-time` / `time`, which require an offset |
| `file` / `file(eager)` | a path / a path to a file that exists | none |
| `yaml`, `json` | the text parses | `contentMediaType`, an annotation |
| `url(scheme(https))` | an absolute URL with an allowed scheme | `format: uri`, no scheme rule |
| `numberlike` | number-shaped text kept as written (`"02134"`) | hand-written `pattern` |
| `alphanumeric(allow-dashes)` | letters, digits, and dashes | hand-written `pattern` |
| `literal(auto) \| number(min(1))` | a keyword or a number | `anyOf` of `const` and `type` |
| `enum(draft, blue gray)` | members need no quotes | `enum` |
| `suggest(...)` | completion candidates only; any value is accepted | `examples` |

Whole numbers must be exact: `"9007199254740993"` fails with "cannot be
represented exactly" instead of silently losing a digit. See
[Types and Constraints](./topics/language/types.md#types).

### `not-empty`

Rejects blank text and empty lists or objects, while still allowing the key
to be missing or `null`:

```yaml
$schema:
    summary: string(not-empty)
    tags: string[](not-empty)
summary: "   "   # does not match "\S"
tags: []         # has less than 1 item
```

It converts to standard keywords (`pattern`, `minItems`, `minProperties`), so
it survives export. See [Empty values](./topics/language/types.md#empty-values-not-empty).

### Keys that guide the author

- **Pattern keys** type dictionaries whose keys are data:
  `"{ <string>: string }"` (any key), `<starting::APP_>`, `<ending::_URL>`,
  `<pattern::RE>`. A declared key wins over a matching pattern; in JSON
  Schema `patternProperties` also applies to declared properties.
- **Key counts**: `min-keys` and `max-keys`, plus `uncounted-keys` (keys left
  out of the count), which JSON Schema can only say with `allOf` and
  `if`/`then`.
- **Removed keys** reject a key and say what to do instead:

  ```yaml
  $schema:
      fail_fast: "removed(set fail_fast on a group object)"
  fail_fast: true
  ```

  ```text
  - root key `fail_fast` has been removed
      hint: set fail_fast on a group object
  ```

- **Did-you-mean hints** on closed objects, as in the `emial` example above.

See [Pattern keys](./topics/language/objects-and-named-types.md#pattern--dictionary-keys).

### Named types and imports

Define a type once and use it by name, from the same file or another one.
A schema file with `kind: schema` is a standalone schema; its `types` table
holds named types. The imported type brings its constraints:

```yaml
# types.yaml
kind: schema
types:
    contact: "{ name: string(required), email: email }"
```

```yaml
$schema:
    reviewer: contact(required)@./types.yaml
reviewer: { name: Ada, email: not-an-email }   # reviewer/email "not-an-email" is not a "email"
```

Types may refer to themselves (a tree of `node`s). The conversion decides
which types become `$defs` and `$ref`s; you never write a `$ref` yourself.
See
[Cross-file named-type imports](./topics/language/objects-and-named-types.md#cross-file-named-type-imports-namefile).

### Discriminated unions

When each option of a union has a fixed tag value, the tag picks the option,
and errors are reported for that option only:

```yaml
$schema:
    event:
        - "{ kind: literal(created), path: string(required) }"
        - "{ kind: literal(deleted), reason: string }"
event:
    kind: created
    path: ./a.md
    reason: oops
```

```text
- event Additional properties are not allowed ('reason' was unexpected)
    hint: remove `reason`
```

JSON Schema has no notion of a tag, so a validator may report problems from
every option it tried. A root union reports against its closest option. See
[Discriminated unions](./topics/language/unions.md#discriminated-unions).

### Features for documents and hosts

Simplified Schema also has features with no JSON Schema keyword, aimed at
programs that host it: values computed when the schema is read
([Slots](./topics/language/slots.md)), checks timed to when a document's work
starts or finishes ([Global type constraints](./topics/global-type-constraints.md)),
and schemas chosen from the document itself
([Selecting schema files](./topics/selecting-schema-files.md)). Every problem
reports a line and column, rather than a JSON Pointer path alone, and every
schema error has a typed code ([Diagnostics](./topics/diagnostics.md)).

## Partial Substitutes for JSON Schema Keywords

Each section names a JSON Schema keyword, says what it means, and shows the
Simplified Schema substitute and how its rules differ. Where the substitute
is not enough, use a [raw JSON Schema file](#using-a-raw-json-schema-file).

### `allOf`: satisfy every schema

`allOf` lists schemas that must all match. Within one property, Simplified
Schema stacks constraints instead, and every one applies:

```json
{ "type": "string", "allOf": [{ "pattern": "^[A-Z]" }, { "pattern": "[0-9]$" }] }
```

```yaml
$schema:
    code: "string(pattern('^[A-Z]'); pattern('[0-9]$'))"
code: abc1      # "abc1" does not match "^[A-Z]"
```

For objects, the substitute is composition: `...name` (or `$extends`) copies
another object's properties, and a property written later **replaces** the
copied one entirely:

```yaml
# product.yaml
kind: schema
$schema:
    sale: "{ ...product, price: number(max(10)) }"
types:
    product: "{ id: string(required), price: number(min(0)) }"
```

Here `sale.price` is `number(max(10))` only: `price: -5` is valid and
`price: 50` fails. With `allOf`, both bounds would apply. The result is one
merged object, which avoids a well-known `allOf` problem: two closed objects
combined with `allOf` reject each other's properties. Only objects compose.
See [Object composition](./topics/language/objects-and-named-types.md#object-composition-name-and-extends).

### `anyOf` and `oneOf`: match one of several

`anyOf` accepts a value that matches **at least one** schema; Simplified
Schema unions mean the same. `oneOf` accepts a value that matches **exactly
one**. Simplified Schema has no exclusive union, but for objects you can
forbid each option's keys in the others by typing them `null`:

```json
{
  "oneOf": [
    { "properties": { "schema": { "type": "string" } }, "required": ["schema"] },
    { "properties": { "review": { "type": "string" } }, "required": ["review"] }
  ]
}
```

```yaml
$schema:
    - schema: string(required)
      review: null
    - review: string(required)
      schema: null
schema: ./page.yaml
review: ./review.md   # arm[0]: review "./review.md" is not of type "null"
```

A document with only `schema` or only `review` passes; both, or neither,
fails. This does not help when the options are not objects (for example,
"a number but not a whole number"), and the error names the excluded key
rather than saying "matches more than one". See
[Root-level unions](./topics/language/unions.md#root-level-unions).

### `not`: anything except

`not` accepts any value the inner schema rejects. Simplified Schema has no
general negation, only specific cases:

| You want | Write |
| --- | --- |
| text or a list that is not empty | [`not-empty`](#not-empty) |
| a key that must not appear in this union option | `path: null` |
| a key that must not appear at all, with advice | [`removed(...)`](#keys-that-guide-the-author) |
| anything except `null` | a union of the types you accept |

```yaml
$schema:
    - mode: literal(file)
      path: string(required)
    - mode: literal(inline)
      path: null
      body: string(required)
mode: inline
path: ./x.md      # arm[1]: path "./x.md" is not of type "null"
body: hello
```

### `if` / `then` / `else`: conditional rules

`if`/`then`/`else` applies one schema or another depending on whether the
value matches a condition. When the condition is "this key holds this fixed
value", a discriminated union says the same thing:

```json
{
  "properties": {
    "payment": {
      "type": "object",
      "properties": {
        "method": { "enum": ["card", "invoice"] },
        "number": { "type": "string" },
        "email": { "type": "string", "format": "email" }
      },
      "required": ["method"],
      "if": { "properties": { "method": { "const": "card" } } },
      "then": { "required": ["number"] },
      "else": { "required": ["email"] }
    }
  }
}
```

```yaml
$schema:
    payment:
        - "{ method: literal(card), number: string(required) }"
        - "{ method: literal(invoice), email: email(required) }"
```

With either schema, `payment: { method: card }` fails because `number` is
missing, and `payment: { method: invoice, email: a@example.com }` passes.
Conditions on anything else, such as "if `amount` is at least 1000, then
`approver` is required", have no substitute.

### `dependentRequired`: if one key is present, require another

`dependentRequired` says "when `card` is written, `billing` must be too".
The substitute is a root union with one option per case:

```json
{ "dependentRequired": { "card": ["billing"] } }
```

```yaml
$schema:
    - card: null
      billing: string
    - card: string(required)
      billing: string(required)
card: "4111"      # arm[0]: card "4111" is not of type "null"
```

`billing` alone passes. The error is indirect: it reports the closest option,
not "billing is required". Each extra dependency multiplies the options, so
this suits one or two rules at most.

### `propertyNames`: rules for key names

`propertyNames` checks every key name against a schema. A pattern key with no
`<string>` catch-all closes the object to keys that do not match:

```json
{ "propertyNames": { "pattern": "^[a-z]+$" } }
```

```yaml
$schema:
    labels: "{ <pattern::^[a-z]+$>: string }"
labels: { team: core, Owner: ada }   # Additional properties are not allowed ('Owner' was unexpected)
```

Only a regular expression can be applied to names; there is no length- or
format-style rule, so express length in the regex
(`<pattern::^[a-z]{1,8}$>`).

### `enum` and `const` with non-text values

In JSON Schema, `enum` members and `const` may be any JSON value. In
Simplified Schema, `enum(...)` members are always text, and `literal(...)`
holds one number, boolean, or text value. For a set of numbers, use a union
of literals:

```yaml
$schema:
    level: "literal(1) | literal(2) | literal(3)"
level: 4          # 4 is not valid under any of the schemas listed in the 'anyOf' keyword
```

`level: 1` against `enum(1, 2)` also passes soft validation, but only because
the number is converted to the text `"1"`. A fixed object or list value
(`const: { "a": 1 }`) has no substitute.

### Unusual property names

JSON Schema allows any text as a property name. Simplified Schema allows it in
the YAML mapping form (`"display name": string`), but not inside a one-line
`{ … }` object. A few `$` names are reserved (`$constraints`, `$extends`,
`$description`), and `$ref: string` declares an ordinary property named
`$ref`, not a reference.

## Keywords With Direct Equivalents

| JSON Schema | Simplified Schema |
| --- | --- |
| `type` | `string`, `number`, `boolean`, `string[]`, … |
| `anyOf` | `"string \| number"` |
| `minimum`, `maximum` | `number(min(0); max(10))` |
| `minLength`, `maxLength`, `pattern` | `string(min(3); max(40); pattern('^[a-z]'))` |
| `minItems`, `maxItems`, `uniqueItems` | `string[](min(1); max(5); unique)` |
| `prefixItems` (a list with a fixed type per position) | `tuple([number, number])` |
| `additionalProperties` with a schema | `"{ <string>: number }"` |
| `minProperties`, `maxProperties` | `$constraints: { min-keys: 1, max-keys: 3 }` |
| `description` | `-> text`, or `$description` on an object written as a YAML mapping |
| `$defs` + local `$ref` | `types:` and type names |
| `deprecated` | `removed(advice)`, which rejects rather than warns |
| `examples` | `suggest(...)` for completion, `example(./file)` for checked examples |
| `$comment` | a YAML `#` comment, not kept in the converted schema |

## What Is Missing

These JSON Schema features have no Simplified Schema form. A
[raw JSON Schema file](#using-a-raw-json-schema-file) supports them unless
the item says otherwise.

- **Optional but never `null`.** Every optional property accepts `null`.
- **Exclusive bounds** (`exclusiveMinimum`, `exclusiveMaximum`). `min` and
  `max` are inclusive. For whole numbers, "greater than 0" is
  `number(integer; min(1))`; for decimals there is no substitute.
- **`multipleOf`** ("divisible by").
- **`contains`, `minContains`, `maxContains`** ("the list holds at least one
  `core`"), and **`unevaluatedItems`**.
- **`$id`, `$anchor`, `$dynamicRef`**. References are by type name only.
  Recursion is fixed: extending a recursive type adds the new property at the
  top level only, and child nodes keep the original type.
- **Annotations** `title`, `readOnly`, and `writeOnly`. `string(title(Name))`
  is an "unknown constraint".
- **Most `format` values.** Simplified Schema covers `date`, `email`, and
  URLs; `uuid`, `ipv4`, `ipv6`, `hostname`, `duration`, `uri-reference`,
  `json-pointer`, and the international formats have no type. An approximate
  `pattern(...)` is the substitute.
- **`contentEncoding`** (for example base64). A raw file accepts the keyword
  but does not check it.
- **Fixed object or list values** (`const` or `enum` holding objects).
- **Custom dialects and vocabularies.** Only Draft 2020-12 is understood, and
  the extensions are fixed.
- **Inline objects nested more than 32 levels deep.** Use a recursive named
  type, or import the inner type from another file.
- **Remote references. Not supported, even in a raw file.** A `$schema` such
  as `https://example.com/schema.json` fails with "Remote schemas are not
  supported", and a remote `$ref` inside a raw file fails when the schema
  loads. Download the file and reference the local copy.
- **Lookaround and backreferences in regular expressions. Not supported,
  even in a raw file.** `pattern(...)` uses a fast engine without lookahead
  (`(?=…)`, `(?!…)`) or backreferences (`\1`); such a schema fails to load
  with `is not a "regex"`. A schema that also contains a pattern key such as
  `<starting::x->` beside a declared key switches to a slower engine that
  accepts them, and the `md` baseline schema contains such keys, so `md schema validate` accepts them;
  do not rely on it. Inside `pattern('…')` a backslash must be doubled, on
  top of any YAML escaping: write `\\d` to mean `\d`. See
  [String constraints](./topics/language/types.md#string-constraints-string).

## Using a Raw JSON Schema File

When you need something from the list above, write that schema as JSON
Schema in a `.json` file declaring Draft 2020-12, and reference it like any
schema file:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "properties": {
    "quantity": { "type": "integer", "multipleOf": 6 },
    "discount": { "type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1 },
    "tags": { "type": "array", "contains": { "const": "core" } },
    "id": { "type": "string", "format": "uuid" },
    "card": { "type": "string" },
    "billing": { "type": "string" }
  },
  "dependentRequired": { "card": ["billing"] }
}
```

```yaml
$schema: ./order.json
quantity: 7
discount: 0
tags: [docs]
id: not-a-uuid
card: "4111"
```

```text
- billing is a required property
- quantity 7 is not a multiple of 6
- discount 0 is less than or equal to the minimum of 0
- tags None of ["docs"] are valid under the given schema
- id "not-a-uuid" is not a "uuid"
```

simplified-schema checks every standard keyword, asserts standard formats
such as `uuid` and `ipv4`, and still uses soft validation (see
[Converting through raw JSON Schema](./topics/conversion.md#converting-through-raw-json-schema)).
A raw file can also be one option of a root union, beside Simplified Schema
options:

```yaml
$schema:
    - ./sizes.json
    - name: string(required)
```

The limits:

- **Whole schema or one root-union option only.** A raw file cannot type a
  single property; `q: ./sizes.json` is a grammar error.
- **No imports from it.** `Name@./order.json` fails; named types come only
  from YAML schema files.
- **Self-contained.** A `$ref` to a remote URL or to a sibling file
  (`"$ref": "order.json"`) fails when the schema loads.
- **Draft 2020-12 only.** A draft-07 file fails with "unsupported JSON Schema
  dialect".
- **No editor help.** `suggest(...)`, Simplified Schema completion, and
  type-aware hints do not apply to it.
- **No way back.** There is no converter from JSON Schema to Simplified
  Schema.

See [Raw JSON Schema](./topics/language/schema-documents.md#raw-json-schema).

## What Is Lost When You Export

`to_json_schema` produces valid Draft 2020-12 JSON Schema. Another validator
given it accepts some values simplified-schema rejects, and rejects a few it
accepts:

| Feature | In the exported schema | In another validator |
| --- | --- | --- |
| defaults | `default` annotation | not applied: a missing required key with a default is rejected, and `null` stays `null` |
| soft conversion | nothing | values judged as written |
| `date`, `email`, `url` | standard `format` | checked only if the validator asserts formats |
| `datetime`, `time`, `file`, `yaml`, `json`, `numberlike`, `boolish`, `expression`, `shell` | `darkmatter-*` formats | any text passes |
| URL schemes, `file(match(...))`, the whole-number cap | `x-darkmatter-*` keywords | not checked |
| `removed(...)` | a property that accepts nothing, plus an annotation | still rejected; the advice is lost |
| slot templates held for later | annotation | the template text is judged and usually rejected |
| `suggest`, `example`, `generated`, `isolated` | annotations | no effect |
| narrowed union errors and hints | nothing | the validator's own messages |

Everything else survives unchanged, including `required`, `null`-accepting
optional properties, `not-empty`, closed objects, bounds, `pattern`, tuples,
pattern keys, key counts, unions, named types, and composed objects. To make
data pass both, write values explicitly instead of relying on defaults. See
[Custom Vocabulary](./topics/custom-vocabulary.md).

## Related Pages

- [Authoring a Schema](./topics/language/index.md): the language overview and
  its limitations.
- [Choosing Schema Types](./topics/language/schema-types.md): worked examples
  for picking a type.
- [Types and Constraints](./topics/language/types.md): every type and how it
  converts to JSON Schema.
- [Strict and Soft Validation](./topics/validation.md) and
  [Conversion](./topics/conversion.md).
