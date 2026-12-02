---
kind: plan
total-phases: 2
created: 2026-12-02
status: planned
phase: 1
agent: codex/gpt-6.2-sol
yolo: true
---

# Implementation plan for whitespace in schema list values

## Summary and Definition of Done

The branch already contains the shared list grammar change from `ed934faf9`.
Complete the fix by covering the remaining outcomes in [the specification](./spec.md)
and documenting the exact syntax in the language reference.

- Simplified Schema preserves interior whitespace in bare `enum` members and
  `suggest` candidates after YAML decoding. Tests distinguish literal and
  folded YAML blocks, verify quoted values and candidate ranges, and locate
  malformed list elements. Pattern and example-file argument checks continue
  to use their existing grammar.
- Darkmatter accepts `color: purple` with an advisory suggestion list and
  accepts `finish: matte blue` with the required enum. `finish: satin green`
  produces a constraint violation at `/finish`. The schema with
  `number(suggest(1 2, 3))` prepares and accepts the number `2`.
- DMLS warns at the exact `1 2` candidate and offers only `3` for an empty
  numeric value. The existing license fixture produces no schema diagnostic
  and offers exactly one `GPL v3` completion whose edit inserts `"GPL v3"`
  over the authored value.
- Claudine's existing direct preparation regression renders
  `Review in review under GPL v3.` without invoking a provider. The targeted
  host checks and package verification pass, and the implementation log gives
  the commands, results, and environments for review.

## Phase 1 — Close the acceptance gaps

### Necessary Rules

1. **Keep the shared grammar.** Land test and reference changes for the
   behavior implemented by `Parser::next_list_element` in
   `simplified-schema/lib/src/simplified/grammar.rs`. Its only callers are
   `parse_enum_members` and `parse_arglist_with(ArgumentList::ListElements)`,
   which `parse_one_constraint` selects for `suggest`. `Lexer::skip_ws` and
   `trim_ascii_end` already trim the five specified ASCII whitespace bytes.
   `Lexer::bare_word_end(true)` preserves interior bytes and stops at quotes,
   comma, semicolon, parentheses, or the description arrow. The enum
   tail starts at `;`. In a suggestion list that separator is a grammar
   error. `parse_example` uses `parse_arglist` with `Words`, and `pattern`
   uses `WholeArgumentSlot`, which retains the ordinary argument tokenizer.
   Named-type file suffixes still use `file_reference_end` through
   `read_fileref`.

2. **Keep interpretation and ranges.** `parse_enum_members` formats `Tok::Number`
   through `format_number`, so `003` becomes `3` while `12 year` stays text.
   `interpret_suggestion_parts` retains the decoded string and its authored
   range and classifies `1 2` as invalid decimal metadata for a numeric target.
   `parse_one_constraint` rejects a repeated interpreted value at the later
   literal. `read_slot` and `read_element_slot` admit active expressions at
   element boundaries, and `slots/substitute.rs::dynamic_list` keeps the
   first occurrence in a resolved list. The existing
   `dynamic_slots::result_shapes` tests cover ordered deduplication for enums
   and numeric suggestions. Keep `SchemaError::Grammar` and its byte ranges.
   `parse_enum_members` reports `enum(red -> blue)` at the single `-` byte.

3. **Keep host entry points and diagnostics.**
   `darkmatter/lib/src/markdown/schemas/mod.rs::DarkmatterSchemas::validate`
   prepares through `resolve_authored_schema_with_roots`, which delegates to
   `simplified-schema/lib/src/resolve.rs`. DMLS's
   `overlay/suggestions.rs::inline_schema` uses `parse_yaml_schema_with_source`,
   and `simplified/source.rs::project_atom_suggestions` places candidate spans
   in the document. `diagnostics/frontmatter.rs::suggestion_warning` publishes
   `dm.schema.invalid_suggestion`. `providers/frontmatter.rs::suggestion_completions`
   uses `simplified/query.rs::suggestions_for_def` for filtered candidates and
   YAML insertion text. Claudine's
   `composition/schema/mod.rs::prepare_direct_with_schema` uses the same
   Darkmatter schema preparation through `prepare_effective_schema`.
   These callers already consume the shared behavior. Reuse the license and
   direct-prompt tests as written. Keep the public APIs, diagnostic codes,
   shipped schema artifacts, and preparation revisions as they are.

4. **Treat this as declaration grammar.** The YAML loader already decodes the
   scalar before the schema parser reads it. `SimplifiedSchema::try_from` is
   the public path for proving the result across that boundary. The Input
   Robustness Matrix is out of scope because the fix changes a text grammar
   inside a decoded scalar. The spec calls for semantic and diagnostic checks,
   which the existing entry points expose directly. No spike or performance
   measurement is needed.

5. **Use existing test routes.** Keep the grammar checks in the existing
   `grammar.rs` test module and public schema checks in the registered `l1`
   binaries. DMLS's existing `LspFixture` runs the editor requests headlessly.
   Use the ordinary package gates on the implementation host and the existing
   CI platform matrix. The fixtures use explicit LF and no host-specific
   paths, services, or UI. `just/devops.just::test-slice` requires an area's
   `test` recipe to use `_test_local_all` or `_test_all` and takes a host-wide
   lock. Darkmatter qualifies. Simplified Schema's `just test` runs `_test`
   plus `test-minimal`, so run that full recipe once. Claudine's
   `test-library` already selects the library and avoids the area's `_ensure-md`
   dependency. The direct preparation test uses no `md` subprocess.

### Wave 1

The four tasks own disjoint files. Run them concurrently in the starting
worktree. State in every delegated brief that the entire session tree is
non-interactive. The coordinator runs the verification commands in Phase 2.

- [ ] Cover list grammar
  - In `simplified-schema/lib/src/simplified/grammar.rs`, retain
    `parses_enum_members` and extend `parses_enum_with_quoted_members` to
    verify the decoded text of `enum(' red -> blue ', "a,b")` as well as
    the existing semicolon and parenthesis coverage. Verify that
    `enum('it\'s', 'say "yes"')` yields `it's` and `say "yes"`. Extend
    `suggestion_list_preserves_each_value_and_its_source_span` with a bare
    candidate spelled `\t\n\r\x0C  red\t\n\r\x0C wine \x0C\r\n\t` in a
    Rust string. Assert both the decoded value and source slice equal
    `red\t\n\r\x0C wine` byte for byte, retaining the `GPL v3` and
    `' padded '` cases.
  - Add `list_slots_are_whole_elements` in that test module. Assert that
    `enum(in review, {{ states }}; required)` has an authored member,
    one slot with expression `states`, and `Constraint::Required`. Assert
    that `enum(red {{ word }})` and `string(suggest(red {{ word }}))` retain
    the braces in static values. Reuse the dynamic resolution tests in
    `simplified-schema/lib/tests/l1/dynamic_slots.rs` for first-occurrence
    deduplication and the Darkmatter duplicate regression for static lists.
  - Extend `list_elements_still_require_delimiters_after_quotes_and_slots`
    to assert `SchemaError::Grammar` and the highlighted source slice. Use
    `,` for the second comma in a missing-element case, `s` for trailing
    `second` after a quote, and `{{ first }} s` after an active slot in
    both list forms. Add `enum(red -> blue)` at `-`,
    `string(suggest(red; blue))` at `;`,
    `string(pattern(first second))` at `s`, and
    `string(example(./first second.yaml))` at `s`. In
    `parses_example_constraint_multiple_files`, extend the existing control
    with `'./first second.yaml'` and assert the decoded reference in
    `Constraint::Example`.
  - In `simplified-schema/lib/tests/l1/schema_object.rs::content`, add
    `bare_list_whitespace_follows_yaml_decoding`. Use the local `schema`
    helper to pass a standalone `$schema` through `SimplifiedSchema::try_from`.
    Name the four properties `literal-enum`, `folded-enum`, `literal-suggest`,
    and `folded-suggest`. Use `|-` for the literal properties and `>-` for the
    folded ones. Split `enum(red` from `wine; required)` on adjacent equally
    indented lines, and split `string(suggest(red` from `wine); required)` the
    same way. Use `to_json_schema` to assert exact one-element `enum` and
    `x-darkmatter-suggest` arrays under the respective properties. Expect
    `red\nwine` for the literal declarations and `red wine` for the folded ones.

- [ ] Verify Markdown validation
  - In `darkmatter/lib/tests/l1/suggest_constraint_phase1.rs`, extend
    `suggest_phase1_metadata_does_not_restrict_document_values` using its
    existing fixture and `DarkmatterSchemas::validate`. Replace only
    `finish: matte blue` in a copy of the fixture with `finish: satin green`.
    Require a successfully prepared report with `valid == false` and a
    `/finish` problem with `ValidationProblemCode::ConstraintViolation`
    whose `schema_path` ends in `enum`.
  - Extend `suggest_phase1_invalid_decimal_syntax_is_metadata` with the exact
    Markdown schema `count: number(suggest(1 2, 3))` and `count: 2`. Assert
    `DarkmatterSchemas::validate` returns a valid report. Keep the existing
    annotation assertion for the broader decimal cases. Reuse
    `suggest_phase1_duplicates_are_rejected_at_the_later_argument` for the
    equivalent bare and quoted multiword duplicate.

- [ ] Verify editor warning
  - In `darkmatter/dmls/tests/l1/suggest_constraint_phase1.rs`, add
    `multiword_numeric_suggestion_warns_and_offers_valid_sibling`. Open a
    temp Markdown fixture with `$schema` and the line
    `  count: number(suggest(  1 2  , 3))` above an empty `count: ` value.
    Reuse `LspWorkspace`, `LspFixture`, and the existing helper functions.
    Require exactly one schema diagnostic and use `assert_invalid_suggestion`
    for its warning code, severity, and range over `1 2`. The zero-based
    range on line 2 is `[26, 29)`. Check that the warning names
    `1 2` and its invalid simple-decimal syntax.
  - Request completion at line 3, column 7. Require the only label and
    `textEdit.newText` both to equal the string `"3"`. Reuse
    `unquoted_multiword_suggestion_completes_as_one_value` unchanged for
    the license diagnostic and exact edit range.

- [ ] Document list syntax
  - In `simplified-schema/docs/topics/language/types.md`, make `Argument
    Grammar` under `Advisory Suggestions` the shared explanation for both
    lists, and link to it from `Enumerations`. List the five ASCII edge
    characters, give the `red  wine` example, and show a literal and a folded
    YAML block with the same interior line break. Explain quote and escape
    rules, including a quoted `->`, and whole-element expressions versus
    literal braces inside a bare element. Keep the enum `;` constraint
    example beside the enumeration section and document `enum(12 year, 003)`
    as the members `12 year` and `3`.
  - In `Uniqueness`, distinguish static duplicate errors at the later
    argument from first-occurrence retention in resolved template lists.
    Use `1 2` as the invalid numeric example. Attribute `lint_suggestions`
    to Simplified Schema, where `simplified/lint.rs` implements it. In
    `Completion Query` name `suggestions_for_def` as the DMLS provider's
    call and retain `suggestions_for_path` as the public query by path.
    The README already illustrates multiword lists and links to both sections.
    Host docs and caller skills continue to describe the same host behavior.

## Phase 2 — Verify the implementation

- [ ] Run library gates
  - From `simplified-schema/`, run `just build`, `just test`, and `just lint`
    serially. Confirm the nextest output includes the new grammar and YAML
    decoding tests and the existing `dynamic_slots::result_shapes` tests.
    `just test` covers both its standard feature set and the minimal build.

- [ ] Run host checks
  - From `darkmatter/`, run `just test-slice 'package(darkmatter) & (test(/^suggest_constraint_phase1::/) | test(/^schema_language_ownership_guard::/) | test(/^effective_schema_layering::/))'`.
    Confirm the Markdown acceptance and rejection, numeric metadata, and
    ownership and layering checks ran.
  - From `darkmatter/`, run `just test-slice 'package(darkmatter-lsp) & (test(/::unquoted_multiword_suggestion_completes_as_one_value$/) | test(/::multiword_numeric_suggestion_warns_and_offers_valid_sibling$/))'`.
    Confirm both headless diagnostics and completion cases ran. Use
    `just _lint darkmatter` and `just _lint darkmatter-lsp` to lint the two
    touched packages on their ordinary Clippy targets.
  - From `claudine/`, run `BISCUIT_TEST_NARROW='test(=composition::schema::tests::prepares_prompt_with_bare_multiword_schema_values)' just test-library`.
    The test uses a local document and ends at `PreparedComposition`.

- [ ] Record verification results
  - Run `git diff --check`. Record the acceptance evidence and the actual
    package builds, test results, lint results, and verification environment
    in `./implementation-log.md`. Identify preexisting failures separately
    from failures caused by this fix and preserve the worktree's unrelated
    changes. Check off the plan tasks after their results are available and
    leave the fix active and ready for review after Phase 2.
