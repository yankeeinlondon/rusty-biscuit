---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-lifecycle-call-form/spec.md"
plan: "darkmatter/fixes/2026-12-05-lifecycle-call-form/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
decisions-for-review:
- |-
    Until Phase 2 registers `lifecycle/invalid-value/call-shape` and
    `lifecycle/invalid-value/set-destination`, a call that is not one call is
    reported as `lifecycle/invalid-type` (reason `stack_invalid_shape`, rule
    `item_type`, actual_type `expression`), and a computed `set` destination as
    `lifecycle/invalid-value` (reason `set_dynamic_key`). The plan registers the
    new codes in Phase 2. The alternative was emitting the unregistered codes
    now, which the catalog checks refuse. Phase 2 only has to change
    `LifecycleCallFailure::code`/`facts` in `darkmatter/lib/src/lifecycle/error.rs`
    and the one producer-contract entry `darkmatter.lifecycle_call`.
- |-
    `mapping_options` is derived as "every long-form key minus the positional
    ones", as the plan's rule says. That gives `resume` the options
    `max_attempts`, `delay`, and `backoff`; the plan's own list named only
    `max_attempts` for `resume`, but `resume`'s long form takes all three. The
    alternative is a hand-written list per verb, which could drift from the
    long-form builder. Reversing it means editing the `long_form` arrays in
    `parser_verb_shape` (`action_shape.rs`).
- |-
    A literal call operand whose type a parser-owned verb never takes is
    refused at parse time as `expression/arguments/invalid-type`, located at the
    operand: `shell` and `prep` and `break` take a string, `retry` a number,
    and `edit` a string (a number or boolean still names a file, as in the
    mapping). For calls this check runs before the mapping builder, so
    `break(5)` reports `invalid-type` where the mapping `break: 5` keeps its
    older `expression/arguments/invalid-value` (`invalid_args`). The
    alternative was to keep the mapping codes for calls too, which would give
    calls two codes for one kind of type fault once Phase 2 adds catalog type
    checks. Reversing it means removing `call_operand_types` in
    `action_shape.rs` and the matching test.
- |-
    An empty or interpolated literal destination in a call (`set('', 1)`) keeps
    the existing `LifecycleSetInvalidKey` error, as the plan says, with its
    property built as `<call path>` plus `set`, so it renders as
    `start[0].set` although no `set` key was written. The alternatives were a
    call failure (which would need a new reason) or a path without the suffix
    (which the shared `{property}.{path}` rendering cannot express). Phase 2's
    located delivery can correct the rendering if the reviewer wants it.
- |-
    An ignored call (an unknown verb under `md`, or a verb the host does not
    provide) keeps no `call` payload, so nothing downstream can read or
    evaluate its operands. Its action path is the scalar's own path. The
    alternative was to keep the payload for editor features. Reversing it means
    passing the call into `ignored_action` in `parse.rs`.
- |-
    A dotted outer name such as `ctx.foo('x')` is treated as an outer verb
    name, so Claudine reports it as an unknown verb and `md` keeps it as an
    ignored action, instead of reporting a call-shape error. A bare dotted list
    item (`- foo.bar`) is no longer a bare verb and is refused as a call shape.
    Reversing either means adjusting `parse_call_scalar` or `is_bare_verb_text`
    in `parse.rs`.
source_files_during_phase_1:
- darkmatter/lib/src/lifecycle/actions.rs
- darkmatter/lib/src/lifecycle/actions/tests.rs
- darkmatter/lib/src/lifecycle/action_shape.rs
- darkmatter/lib/src/lifecycle/parse.rs
- darkmatter/lib/src/lifecycle/error.rs
- darkmatter/lib/src/lifecycle/mod.rs
- darkmatter/lib/src/lifecycle/tests.rs
- darkmatter/lib/src/lifecycle/tests/lifecycle_call_form.rs
- darkmatter/lib/src/lifecycle/md_host/tests.rs
- darkmatter/lib/src/user_events/execution.rs
- darkmatter/lib/src/user_events/producer_contracts.rs
- darkmatter/lib/tests/l1/user_event_orchestration_producers.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/lifecycle_authoring.rs
- claudine/lib/src/composition/error/user_events.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/lifecycle.rs
- claudine/lib/src/composition/report_diagnostics/failure.rs
- claudine/lib/src/composition/lifecycle/tests/action_shape_control.rs
- claudine/lib/src/composition/lifecycle/tests/grammar.rs
- claudine/lib/src/composition/lifecycle/executor/tests/runtime_set.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/cli/tests/l1/lifecycle_root_preparation.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- darkmatter
- claudine
- claudine-cli
message-to-agent: |-
    Phase 1 parses calls into `LifecycleAction.call` and builds the same
    action kinds, but nothing downstream treats calls specially yet. Until
    Phase 3, the executor still evaluates a call's erased operands through the
    mapping path, so a string literal operand that contains `{{ … }}` would be
    interpolated, and a `shell(...)` call's literal command goes through the
    mapping shell preflight (which treats a `{{` literal as a template).
    Phase 2 must reject authored `{{ … }}` in call literals and Phase 3 must
    switch execution to direct evaluation when `action.call` is `Some`.
    Interim codes: `LifecycleCallFailure::code()`/`facts()` in
    `darkmatter/lib/src/lifecycle/error.rs` report call-shape as
    `lifecycle/invalid-type` (`stack_invalid_shape`) and a computed `set`
    destination as `lifecycle/invalid-value` (`set_dynamic_key`); swap these to
    the new registered codes in Phase 2 and update the `darkmatter.lifecycle_call`
    producer contract in `producer_contracts.rs` plus the
    `the_lifecycle_parser_classifies_each_call_refusal` test. The parser no
    longer produces `LifecycleShortFormRemoved`, but the variant, its Claudine
    twin, templates, and tests still exist for Phase 2 to remove. Schema
    admission of string roots is not done yet: Claudine's registered schema
    may refuse `finalize: info('done')` before the parser sees it.
    `parse_call_scalar` (`lifecycle/parse.rs`) and `parser_verb_shape`
    (`lifecycle/action_shape.rs`) are public, doc-hidden, and meant to be shared
    with preflight and DMLS.
---

# Implementation Log for 2026-12-05-lifecycle-call-form (5 phases)

## Phase 1

### What changed

The working tree already held uncommitted changes from
`2026-12-04-guarded-inclusion-targets` (compose, reference graph, and their
tests) when this phase started. They were left untouched; the gates below ran
over the tree as it stands, so they include those changes.

**Darkmatter (`darkmatter/lib/src/lifecycle/`)**

- `actions.rs`: new `LifecycleCall` (verb, decoded scalar, whole/name spans,
  closing-parenthesis offset, `SpannedExpr` operands) held as
  `LifecycleAction.call: Option<Box<LifecycleCall>>`. Mappings, bare verbs, and
  ignored actions carry `None`. `RuntimeSet::from_call(destination, value)`
  shares `check_destination` with `new_with_order`. `rewrite_to_positional`,
  `split_short_form_args`, `yaml_like_arg`, and `unwrap_matching_quotes` are
  removed with their tests.
- `parse.rs`: `parse_call_scalar` (public, `#[doc(hidden)]`, shared with
  preflight and DMLS later) parses the scalar with `parse_spanned`, then uses
  `lex_spanned` to require `identifier (` whose matching `)` is the last
  token, so `a(x) && b(y)` (lowered to `and(...)`), `info('x').text`,
  `(info('x'))`, and `f(a) + 1` are call-shape refusals. A whole-operand
  callback is refused at the callback's span. `StackParser::parse_call` applies
  `UnknownVerbPolicy` before binding, then binds, then runs
  `check_placement`/`check_effect`; the existing list-order, initialize-shell,
  and undeclared-action-type checks apply unchanged. `parse_stack` sends every
  string root to `parse_call`; `parse_item` keeps `parse_bare_verb` for empty
  text and one lexer identifier without a dot, and sends other strings to
  `parse_call`. `is_set_call` and the `LifecycleShortFormRemoved` production
  are gone; bare `set` and `set: [k, v]` keep their diagnostics.
- `action_shape.rs`: `ParserVerbShape`/`PositionalParameter`/`parser_verb_shape`
  is the one positional table for parser-owned verbs (directives,
  communication, `shell`, `edit`); `validate_positional_arity_and_build` and
  `positional_operand_field` now read it. `CallArity` gives per-signature
  counts for parser verbs and catalog overloads; its `refuse` reports missing
  operands at the closing parenthesis and too many at the first surplus
  operand, choosing too-many against the nearest shorter signature across an
  overload gap. `build_call_action` checks the count, the `set` literal
  destination, and literal operand types the verb never takes, then hands
  erased operands to the existing builder so its `prep`/`edit`/`break` checks
  still apply.
- `error.rs`: `LifecycleError::Call(Box<LifecycleCallFailure>)` with
  `LifecycleCallFailureKind::{Malformed, Shape, Arity, ArgumentType,
  SetDestination}`, the event name, the decoded scalar, and an optional span
  into it. `code()`/`facts()` produce the event; `user_events/execution.rs`
  attaches it, and `producer_contracts.rs` registers the producer
  `darkmatter.lifecycle_call`.

**Claudine**: `CompositionError::LifecycleCall` is the transparent twin; its
event comes from Darkmatter's projection (`user_events.rs`), its code from
`failure.code()`, and it joins the lifecycle render, highlight, and failure
families. Two test constructors gained `call: None`.

### Tests (requirement → test)

| Requirement | Test |
| --- | --- |
| Motivating initializer gives typed operands (`spec` variable, string, `[]` array) and proven spans | `lifecycle::tests::lifecycle_call_form::the_motivating_initializer_writes_typed_operands` |
| Call = mapping for fixed effect, both `ensure_file` overloads, variadic `and`, communication, directives, `edit`, `shell` | `…::a_call_builds_the_same_action_as_its_positional_mapping`; Claudine `action_shape_control::a_call_builds_the_same_action_as_its_positional_mapping` |
| Root and `loop.gate` scalar; branch item yes, whole branch no | `…::a_call_can_stand_for_a_whole_stack_root_and_a_loop_gate`, `…::a_call_is_a_branch_item_but_not_a_whole_branch`; Claudine `claudine_accepts_a_call_at_roots_items_and_branch_items`, `claudine_refuses_misplaced_calls_with_the_mapping_diagnostics` |
| Whitespace and nested parentheses | `…::surrounding_whitespace_is_allowed_and_spans_index_the_decoded_scalar` |
| Non-call expressions (`&&`, suffix, wrapped, operators, bare root name) | `…::a_valid_expression_that_is_not_one_call_is_refused_as_a_call_shape` |
| Callback operand | `…::a_callback_operand_is_refused_at_the_callback` |
| Malformed text at the token / insertion point | `…::text_that_does_not_parse_is_malformed_at_the_offending_token`; Claudine `rejects_missing_closing_paren`, `a_say_call_takes_its_quoted_text_as_a_typed_operand` |
| Unknown verb under Reject, Ignore, IgnoreUnprovided (operands unread) | `…::an_unknown_outer_name_follows_the_host_policy_before_operands_are_read` |
| Arity, `mapping_options`, overload signatures, gap rule | `…::surplus_operands_point_at_the_first_extra_and_name_mapping_options`, `…::missing_operands_point_at_the_closing_parenthesis`, `…::an_arity_gap_between_overloads_reports_too_many_for_the_nearest_shorter`; Claudine `claudine_reports_a_surplus_call_operand_with_its_mapping_options` |
| Literal operand types; existing builder checks | `…::a_literal_operand_of_a_type_the_verb_never_takes_is_refused_at_the_operand`, `…::the_mapping_builders_operand_checks_apply_to_calls` |
| Placement, directive order, returning `prep`, initialize shell ban, effect catalog | `…::placement_order_and_the_initialize_shell_ban_apply_to_calls`, `…::a_literal_effect_name_is_checked_against_the_catalog` |
| `set` call = one-key mapping, write set, `$( … )` text is data, computed destination, empty key, arity | `…::a_set_call_writes_one_literal_destination_with_a_typed_value`, `…::a_computed_set_destination_is_refused_at_the_first_operand`; Claudine `a_set_call_is_the_one_key_mapping_and_refuses_a_computed_destination` |
| Bare `set` and positional `set` unchanged | `…::bare_set_and_a_positional_set_keep_their_diagnostics` |
| `side_effect:` stays a one-verb mapping | `…::a_side_effect_task_keeps_its_one_verb_mapping` |
| Classification through the public record and producer contract | `…::a_call_failure_classifies_under_its_registered_code_with_typed_facts`; `darkmatter::l1 user_event_orchestration_producers::the_lifecycle_parser_classifies_each_call_refusal` (replaces the `short_form_removed` row) |

Boundary: in-process parse of decoded frontmatter values (F1) through the
public `parse_lifecycle_config_with` and Claudine's `parse_lifecycle_config`;
the event projection goes through `md_host::parse_lifecycle` and
`error_diagnostics`. No CLI spawn is needed: Phase 2 owns schema admission and
delivery, and Phase 5 owns the process-level invocation paths. The input
robustness matrix does not apply (expression grammar inside already decoded
YAML; the stack-field shape matrix is Phase 2's schema task).

Focused runs: `just test-slice 'test(/lifecycle_call_form::/) |
test(/user_event_orchestration_producers::/)'` in `darkmatter/` (32 passed)
and `just test-slice 'test(/lifecycle::tests::action_shape_control::/)'` in
`claudine/` (100 passed).

Bracket 1 was skipped: the changed entry points (`parse_lifecycle_config_with`
and the action builder) feed nearly every lifecycle test in both areas, so a
dependents slice would exceed 200 tests. Bracket 2 runs the full areas.

### Gates

The scope calculator was not used to skip anything: source files changed in
both areas, so every gate ran.

- **Bracket 2, Darkmatter** (`just test --no-fail-fast` in `darkmatter/`). The first
  run had 21211 tests, 2 failed. Both asserted the old grammar this phase
  changes: `lifecycle::tests::ignore_still_rejects_a_malformed_known_verb`
  used `say("hi")` as its malformed example, and
  `lifecycle::md_host::tests::a_provided_verb_stays_strict_and_its_event_rules_hold`
  expected `composed: "not a stack"` to be a stack-type error. Their cases now
  use a surplus operand, an unclosed call, and a number root, plus a string
  root that reports the call's parse failure. The rerun passed all 21211
  tests, with 10 skipped.
- **Bracket 2/3, Claudine** (`just test --no-fail-fast` in `claudine/`; the
  only dependent area of the changed lifecycle surface). The first run had
  17868 tests, 4 failed, all for one cause: a string stack root used to be a
  wrong-type stack, and it is now one call (`grammar::a_stack_of_the_wrong_type_is_rejected_not_read_as_empty`,
  `grammar::cancelled_empty_stacks_and_invalid_shapes_are_distinct`,
  `sequence::task::tests::stages::a_stack_that_is_neither_a_list_nor_a_dictionary_is_rejected`,
  `claudine-cli::l1 lifecycle_root_preparation::a_malformed_stack_keeps_the_well_formed_cleanup_stacks_beside_it_from_running`).
  They keep their wrong-type coverage with number roots, and the grammar
  tests also assert that a bare-name string root fails as a call. The rerun
  passed all 17868 tests, with 16 skipped.
- **Slow tests:** none. Neither run printed a `🐌` line.
- **Lint:** `just lint` passes in `darkmatter/` and `claudine/`.
- **Tier coverage:** `just check-tier-coverage darkmatter` and `just check-tier-coverage claudine`
  both report 0 stranded tests. The new tests are L1 unit tests inside the
  `darkmatter` lib target and Claudine's lib and `l1` targets.
- **Cross-OS:** not required for this phase. It adds no `#[cfg]` code and does
  not touch path handling, file-system access, or process spawning, so the
  check is left to the final phase.
- **Skills and docs:** not updated in this phase. The plan gives guides and
  skills to Phase 4. Until then, the docs still describe `verb(args)` as
  removed.
