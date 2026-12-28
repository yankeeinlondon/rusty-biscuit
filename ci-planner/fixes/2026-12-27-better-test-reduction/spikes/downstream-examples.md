# Spike 5 supplement — A downstream failure with an unchanged interface

Two real consumers of `biscuit-file` check the output of
[`apply_edit_set`](../../../../biscuit-file/lib/src/yaml/analyze/edit_set.rs#L73).
Changing one line of its body preserved compilation but broke **both**
extracted assertions. Adding a required parameter broke both builds.

| Provider variant | Darkmatter | Content Policy |
|---|---|---|
| Original implementation | Passed | Passed |
| Return the original text instead of the patched text | Compiled, assertion failed | Compiled, assertion failed |
| Add a third required parameter | Compilation error E0061 | Compilation error E0061 |

## Two routes to the same function

- [Darkmatter](../../../../darkmatter/lib/src/markdown/schemas/tests/clean_quoting.rs#L197)
  imports the crate-root reexport. Its test
  `test_trailing_comment_is_preserved_outside_repair` expects the text
  `"1.20" # pinned` after a quoting repair.
- [Content Policy](../../../../content-policy/lib/src/reader.rs#L409) imports
  `biscuit_file::yaml::apply_edit_set`. Its test
  `tab_indentation_is_repaired_in_memory` checks that no tabs remain.
  The production path also runs through `read_frontmatter` and
  [`repair_tabs`](../../../../content-policy/lib/src/reader.rs#L275).
  The probe exercises only the direct call in the test.

For CI analysis, distinguish whether a call still compiles from whether its
result is still correct. Both public paths should lead to the same changed
declaration for either kind of edit. The existing
[shared interface decision](../../../../darkmatter/docs/topics/blast-radius-report.md#the-seam-decision)
can classify a body edit as unchanged. That signal alone cannot rule out
downstream failures. Include both routes when validating symbol resolution.

## Reproduce

From `ci-planner/`, run the [probe](downstream_mutation.py) with Python 3
and Rust 2024 support. The observed run used Rust 1.98.1.

```sh
python3 fixes/2026-12-27-better-test-reduction/spikes/downstream_mutation.py
```

The probe reads commit `1c537b5e7f` with `git show` and compiles one
temporary library and two standalone consumers per variant. It extracts the
actual function, repair types, input literals and assertion fragments. It
removes serialization metadata, expands the span alias, recreates both
public paths, and supplies repairs directly instead of invoking the full YAML
analysis. The body mutation replaces `source: patched` with
`source: source.to_string()`. The signature mutation adds `_strict: bool`.

These are reduced executable examples. They establish observable downstream
effects for two assertions. They do not measure the full suites, the
planner's selection, or Tree Hugger's recall.
