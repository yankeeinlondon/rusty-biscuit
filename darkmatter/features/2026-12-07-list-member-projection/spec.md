---
kind: feature
created: 2026-12-07
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
reviewed: false
clarified: false
implemented: false
review-iterations: 0
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
related:
    - 2026-11-01-map-and-filter-expression
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        )
    reviewed: boolean
    clarified: boolean
    implemented: boolean
    review-iterations: number(integer)
---

# Project List Members with Dot Access

Let `bar.name` collect the values from list items that have a `name` key.
Today authors use `map()` for member extraction and need a separate check to
skip items that lack the key. The short form should work on any list-valued
expression, including the result of a data read, a frontmatter property, or a
Claudine binding.

Given a `bar` property with these rows in a YAML file or in Markdown frontmatter,
all three expressions below should produce the list `["Ada", "Grace"]`.

```yaml
bar:
    - { name: Ada, role: author }
    - { role: editor }
    - { name: Grace, role: reviewer }
```

```markdown
{{ load_data('./people.yaml').bar.name }}
{{ frontmatter('./people.md').bar.name }}
{{ frontmatter('./people.md', 'bar').name }}
```

## Proposed behavior

Evaluate the base expression once. When its value is a list, a `.name` segment
collects the value from each immediate object item that contains the `name`
key. Keep those values in source order. Skip objects without the key and items
that are not objects. A present key contributes its value even when that value
is `null`, `false`, `0`, or an empty string. If no items match, return `[]`.

Apply each dot segment in turn. `bar.owner.name` collects names from rows with
an `owner` object that contains `name`. If a selected property contains a list,
keep that list as an item of the result. Each projection visits one list level,
so authors can use an explicit `map()` when they need nested iteration or one
output position per input row.

| `bar` value | Expression | Result |
| --- | --- | --- |
| `{name: "Ada"}` | `bar.name` | `"Ada"` |
| `[{name: "Ada"}, {}, null, 42, {name: "Grace"}]` | `bar.name` | `["Ada", "Grace"]` |
| `[{name: null}, {}, {name: false}, {name: 0}, {name: ""}]` | `bar.name` | `[null, false, 0, ""]` |
| `[{}, {role: "editor"}]` | `bar.name` | `[]` |
| `[]` | `bar.name` | `[]` |
| `null` or `42` | `bar.name` | `null` |
| `[{owner: {name: "Ada"}}, {}, {owner: {}}, {owner: null}, {owner: {name: null}}]` | `bar.owner.name` | `["Ada", null]` |
| `[{tags: ["docs", "rust"]}, {tags: []}]` | `bar.tags` | `[["docs", "rust"], []]` |
| `[[{name: "Ada"}]]` | `bar.name` | `[]` |
| `[{}, {name: "Ada"}]` | `bar[0].name` | `null` |
| `[{}, {name: "Ada"}]` | `bar.name[0]` | `"Ada"` |
| `[{name: "Ada"}]` | `bar['name']` | `null` |

Use the existing dot grammar and precedence. Use bracket access to select a
single key or index. For a per-item key with spaces, use
`map(bar, item => item['full name'])`. Projection belongs to the shared
read-only expression evaluator used by interpolation and conditions.

### Compatibility

Dot access on a list currently yields `null`. For example, `bar.name == null`
will become false when `bar` is an empty list or when all its items lack `name`.
Both cases produce `[]`. An index after projection counts matching rows, so
`bar.name[0]` selects the first present `name` in source order.

## Type checking and DMLS

- Infer the result's element type from the values of keys that can be present.
  For example, an optional `name` of type `string` still yields a list of
  strings because rows without `name` are skipped. A present nullable `name`
  contributes `null` to the element type. A possibly absent base adds `null`
  to the whole result, separately from nullable elements.
- Offer member completion after `bar.` from known element types and show the
  projected list type in hover. If the existing undeclared-member rules can
  establish that `nmae` is missing from the element type, report the existing
  interpolation or condition advisory at that selector once.
- Use the same static projection for dotted variable paths and postfix reads.
  Completion and diagnostics use declared types and remain passive. An
  untyped `load_data()` or `frontmatter()` call needs no extra file read to
  infer its element members.

## Acceptance criteria

- Verify the behavior table through the shared expression evaluator. Dotted
  paths (`bar.name`, `fm.bar.name`), postfix access (`(bar).name`,
  `load_data(...).bar.name`), and local bindings agree when their bases hold
  the same value.
- Compose the YAML and Markdown examples and assign a projection to
  frontmatter as a typed list. Exercise the same evaluator through a Claudine
  expression to verify host parity. Preserve existing file-read permissions,
  failure propagation, and passive discovery behavior.
- Charge one visit per input item and projection step against the existing
  iteration budget, including skipped items. If the budget is exhausted, use
  the existing typed limit error and return no partial list.
- Verify DMLS completion, hover, and advisory spans for declared lists and
  typed `load_data()` results, including optional fields and misspellings.
  Verify that unknown element types produce no speculative member warnings.
- When implemented, add examples to the [expression reference](^darkmatter/docs/topics/darkmatter-expressions.md#dot-access)
  and [loading data guide](^darkmatter/docs/topics/loading-data.md), and update
  the expression summaries in the Darkmatter skills.
