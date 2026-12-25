---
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
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
status: finalized-spec
clarified: true
reviewed: true
needs-rulings: false
clarified-by: codex/gpt-6.2-sol
review-note: the clarification process served as a review
---

# Preserve whitespace within schema list values

The following Markdown frontmatter produced a schema diagnostic at the `v`
in `GPL v3`. The same list also contains another unquoted multiword value,
`OSI Approved`.

```yaml
$schema:
  license: string(suggest(MIT, BSD, "Apache 2.0", "GPL v2", GPL v3, MPL, OSI Approved, AGPL))
```

Simplified Schema owns the list grammar. Darkmatter uses that grammar to
validate Markdown frontmatter and offer editor completions. Claudine uses it
when preparing a prompt with a `$schema` written directly in its frontmatter.
The whitespace rule applies only to `suggest(...)` candidates and `enum(...)`
members. Patterns and file references use their own argument grammar.

## List values

- A bare value keeps each interior whitespace character and trims ASCII
  space, tab, line feed, carriage return, and form feed at either edge.
  For example, `enum(  red  wine  , blue)` has the members `red  wine` and
  `blue`. This rule applies to the declaration text after YAML decoding.
  A YAML literal block can retain an interior line feed,
  and a folded block can turn that line feed into a space.
- A comma separates elements and `)` closes the list. In `enum(...)`, a
  semicolon after the last member starts the constraints, as in
  `enum(in review, published; required)`. Use either quote style to preserve
  edge whitespace or include a comma, semicolon, parenthesis, or `->` in the
  value. Use the other quote style or escape a quote to include it in a
  value. For example, `enum(' red -> blue ', "a,b")` has the member
  `red -> blue` with one space at each edge and the member `a,b`.
- An active `{{ … }}` expression occupies a whole list element, as in
  `enum(in review, {{ states }}; required)`. Braces within a bare value are
  literal in `enum(red {{ word }})`. Missing elements and extra text after a
  quoted value or active expression are grammar errors, as in
  `enum(red, , blue)`, `enum('red' wine)`, and `enum({{ word }} wine)`.

## Interpretation and diagnostics

- Suggestions offer candidates for completion. Enum membership constrains
  validation. `enum(12 year, 003)` has the string members `12 year` and `3`.
  In `number(suggest(1 2, 3))`, `1 2` is invalid suggestion metadata. Schema
  preparation and validation can still succeed, and `3` is a usable candidate.
- A duplicate in a static suggestion list is a grammar error at the later
  candidate after interpretation. For example, the quoted candidate in
  `string(suggest(red wine, 'red wine'))` is a duplicate. A list with a
  template expression keeps the first occurrence of each value when resolved.
- Each authored literal suggestion candidate carries its decoded text and exact
  source range in the declaration. A bare candidate's range excludes the
  trimmed edges. A quoted candidate's range includes its quotes. Accepted enum
  members are verified by their decoded values. Grammar errors carry a source
  location. In `enum(red -> blue)`, it identifies the `-`.

## Acceptance checks

Use targeted automated checks for the outcomes below. Reuse existing
regressions for outcomes they assert and add focused assertions where an
outcome lacks coverage. The links identify checked-in tests.

| Surface | Required outcome | Existing evidence |
| --- | --- | --- |
| Simplified Schema grammar | Decode both lists with exact interior whitespace. Check trimming and quoted punctuation, enum constraints, and whole-element expressions. Verify that `suggest(  GPL v3  , ' padded ')` selects `GPL v3` and `' padded '` in the source. Reject malformed lists with a source location, including `enum(red -> blue)` at `-`. Reject `string(pattern(first second))` under the existing pattern grammar. | [Library grammar tests](simplified-schema/lib/src/simplified/grammar.rs) |
| Numeric suggestion behavior | For `number(suggest(1 2, 3))`, report `1 2` as invalid suggestion metadata, prepare the schema successfully, accept an ordinary numeric value such as `2`, and offer only `3` from the list in completion. | [Schema conversion coverage](darkmatter/lib/tests/l1/suggest_constraint_phase1.rs) |
| Darkmatter Markdown validation | A document declaring `color: string(suggest(red, blue gray))` and `finish: enum(glossy, matte blue; required)` accepts `color: purple` and `finish: matte blue`. Changing the finish to `satin green` fails enum validation. | [Markdown validation tests](darkmatter/lib/tests/l1/suggest_constraint_phase1.rs) |
| Darkmatter editor completion | The license example produces no schema diagnostic. Completing the frontmatter value `GPL v3` offers one item labeled `GPL v3` and replaces exactly that value with `"GPL v3"` as YAML text. | [Editor regression test](darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs) |
| Claudine direct prompt preparation | With `license: string(suggest(GPL v3, Apache 2.0))` and `status: enum(draft, in review; required)` in the inline schema, the prepared prompt for `GPL v3` and `in review` includes `Review in review under GPL v3.` | [Prompt preparation test](claudine/lib/src/composition/schema/tests.rs) |

## Compatibility and verification environment

Standard package verification on supported platforms and the targeted
functional checks above are sufficient for acceptance. Use ordinary package
releases and existing schema diagnostics. Authors who share documents with
older consumers can quote multiword items, as in `enum('in review', published)`.
The checks use local fixtures, and the Claudine check stops at prompt
preparation before provider invocation.
