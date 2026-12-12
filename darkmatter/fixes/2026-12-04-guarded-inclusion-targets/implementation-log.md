---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-04-guarded-inclusion-targets/spec.md"
plan: "darkmatter/fixes/2026-12-04-guarded-inclusion-targets/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
decisions-for-review:
    - |-
        Path templates such as `"{{ dir }}/log.md"` still render in the
        ordinary body pass during this phase; only whole-value targets (one
        `{{ … }}` filling the token, quoted or not) go through the new early
        target evaluator and come back as one quoted data token. The plan's
        Rule 4 can be read as asking for every early-evaluated target,
        templates included, to be written back as one token now. The
        evaluator already renders templates (and is tested doing so); routing
        unguarded templates through the early pass now would also move their
        undeclared-property advisories and warning order, because that pass
        drops missing-root observations. Until a later phase routes them, an
        unquoted template whose value has a space still splits as before
        (a quoted template is safe). If the reviewer wants templates moved
        now, `rewrite_directive_targets` drops its `whole_value_span` filter
        and the early pass must start reporting the templates' missing roots.
    - |-
        A concrete target value is written back bare when the bare-token
        grammar reads it back unchanged (no whitespace, does not start with a
        quote or bracket, not empty), and double-quoted with escapes
        otherwise. The plan says "write concrete values as one double-quoted
        token" and "keep ordinary literal tokens byte-identical". Always
        quoting would be simpler to state but changes the bytes of every
        evaluated path (and doubles every Windows backslash) in output that
        keeps a directive line, such as a dry-run preview. Switching to
        always-quote is a one-line change in `encode_target_token` plus any
        expectations that read a rewritten directive line.
    - |-
        A target a dry run cannot evaluate is reported as
        `EvaluatedDirectiveTarget::Deferred(reason)` and its token is kept as
        written but marked as data, exactly as the old code did by writing
        the raw text back. The plan says the target "stays authored". Leaving
        it authored would make the body pass evaluate the same `{{ … }}`
        again and record a second dry-run deferral for it. If the next phase
        records the reached deferral as a `Transclusion` deferral itself, it
        may prefer to leave the bytes authored and stop the body pass some
        other way.
    - |-
        The authored inclusion index lives inside `AuthoredBody` (computed on
        first use and shared by every version of the body) instead of as a
        new field beside it in `BodyProvenance`/`BodySites`. Every reader
        that needs it already carries `AuthoredBody`, so no new plumbing was
        needed. The index records page and collection regions whatever
        operations are enabled, and each query takes the operation set
        (`ComposeOptions::inclusion_operations()`), rather than building one
        index per operation set. Moving it to a separate field would mean
        threading it through the inline pipeline, the discovery walker, and
        the reference graph.
source_files_during_phase_1:
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/transclusion/parser.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/tests/l1/directive_targets_compose.rs
    - darkmatter/lib/tests/l1/main.rs
docs_updated_during_phase_1:
    - darkmatter/docs/inline/interpolation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/compose.md
packages:
    - darkmatter
message-to-agent: |-
    Phase 1 built the pieces and changed no timing. What Phase 2 starts from:
    - The authored inclusion index: `AuthoredBody::inclusion_sites()` and
      `AuthoredBody::inclusion_at(current, keyword_span)` (in
      `compose/body_origin.rs`), and `InclusionSites::{is_guarded, guards_of,
      has_inclusion_in, at_keyword}` (in `compose/directive_targets.rs`,
      inner module `inclusion_sites`). Query with
      `request.inclusion_operations()`. Nothing outside tests reads them yet,
      so the module, the two `AuthoredBody` methods, and the `pub(crate) use
      inclusion_sites::…` line carry dead-code/unused-import attributes; the
      `expect(dead_code)` ones turn into build errors once you use the
      items, so delete them then.
    - `evaluate_inclusion_target(&InclusionTarget{kind, token, line},
      evaluator, policy, before_eval, site)` handles whole values (typed,
      either quoting form), templates (rendered as text), literals (returns
      `None`), and dry-run-unavailable values (`Deferred(reason)`). It
      charges the budget and builds the absent-target warning (at its
      directive line; `rewrite_targets_guarded` places it at the token). For
      a late target, pass the concrete string to `BlockDirective::raw_target`
      directly; for an early rewrite, use `encode_target_token`.
    - `rewrite_directive_targets` still evaluates only whole values; path
      templates stay in the body pass (see decisions-for-review).
    - Scanner surprise: `directives_api::read_target` reads an UNQUOTED token
      that starts with `{` as one balanced `{…}` value, so
      `::file {{a}}/{{b}}.md` scans as target `{{a}}` plus a stray option
      `/{{b}}.md`. Quoted templates and templates that start with path text
      (`./{{a}}.md`) scan correctly. Keep this in mind when the index or the
      late reader takes the target span from the scanner.
    - `ComposeOptions::body_inclusion_mode` is set to `Discovery{operations}`
      in `preflight/collect.rs::collect_document`'s inline options and to
      `References{operations}` in `reference/graph.rs::prepare_content`; the
      default is `Compose`. Nothing branches on it yet.
    - The worktree also holds uncommitted edits from the
      `2026-12-05-ctx-namespace` workstream (DMLS, simplified-schema,
      claudine docs, several skills); they are not part of this fix.
---

# Implementation Log for 2026-12-04-guarded-inclusion-targets (5 phases)

## Phase 1

- Started 2026-12-11. The worktree already held uncommitted edits from the
  `2026-12-05-ctx-namespace` workstream (skills, claudine docs, DMLS,
  simplified-schema). They are not part of this phase; the phase's files are
  listed in the frontmatter.

### What landed

**Index authored sites** (Rules 2 and 4's span contract)

- `directive_targets.rs` gains a crate-private `InclusionSites` index (in an
  inner `inclusion_sites` module): every authored `::file` / `::code` /
  `::url` keyword with its target token span (quotes included), its own
  winning (last) `when=` value span without delimiters, and the enclosing
  guard regions outermost first. A region is a guard when it has a `when=`,
  or (a collection) an explicit selection: a `::filter` positional
  predicate, `filter=`, `while=`, or `until=`. A `::map` transform, `sort=`,
  and a `::block` without `when=` are not guards. Facts come from the
  existing parsers: `parse_page_blocks` (page regions),
  `scan_collection_regions_lenient` (collection headers, via
  `QuotedExpression::authored_range`), and `scan_darkmatter_directives`
  (token and option spans), so fenced examples are never sites.
- Regions are recorded whatever operations are enabled; the query
  (`guards_of`, `is_guarded`) takes the operation set, so a disabled
  `::map`/`::block` stage contributes nothing. `has_inclusion_in(body)`
  answers Rule 11's "wrapper with a descendant inclusion" question.
- `AuthoredBody` holds the index lazily (`Arc<OnceLock<…>>`, scanned once per
  authored text and shared by every advanced or spliced version), with
  `inclusion_at(current, keyword_span)` projecting a copied keyword back to
  its authored site; a directive inserted as data has no site. Because
  `BodyProvenance` and `BodySites` already carry `AuthoredBody`, body
  interpolation, discovery, reference preparation, and the root pipeline's
  prefetch all reach the same index with no new plumbing.
- Nothing reads the index outside tests yet (Phase 2 activates guarded
  reads), so the module and the two `AuthoredBody` methods carry
  `#[cfg_attr(not(test), expect(dead_code, …))]`; the expectation fails the
  build once Phase 2 uses them, forcing its removal.

**Unify target values** (Rules 3–4, Rule 5's handoff)

- `evaluate_inclusion_target` is the one evaluator for a target slot. It
  reads the quote-decoded token, so a single `{{ … }}` filling the token is a
  typed whole value in both quoting forms (spec row 10: `::file "{{focus}}"`
  with `focus: null` now composes with the nullable-target warning instead of
  failing). `null`/`""` stay `Absent` with the existing `transclude/missing`
  facts (`reason: absent_target`, `name`, `directive`, `failure:
  null_target|empty_target`). A path template is rendered with
  `interpolate_text_deferring` in plain mode (`{{{ … }}}` literals become
  text); a template that renders empty stays a concrete `""` so the parser's
  empty-target failure applies. A literal target returns `None` and is never
  rewritten. Failures carry the full token span, except a policy stop.
- `EvaluatedDirectiveTarget::Deferred(DeferralReason)` is new. Both
  `interpolate_value_deferring` and `interpolate_text_deferring` (new inner
  forms of the existing `interpolate_value_traced` / `interpolate_text_selected`,
  which delegate with no callback) report each unavailable value to an
  optional per-evaluation `OnUnavailable` callback at their existing
  unavailable branches; the passive-session record is unchanged. A template
  with one unavailable hole defers as a whole.
- `rewrite_directive_targets` now uses the evaluator. A concrete value is
  written back as one token (`encode_target_token`: unchanged bytes when the
  bare grammar reads it back identically, otherwise double-quoted with `\\`,
  `\"`, `\n`, `\r`, `\t` escapes), marked `TextEdit::data`. The strict
  parser (`transclusion/parser.rs::parse_directives_deferring`) now takes the
  options' start from the cursor's real target end instead of searching the
  line for the decoded target text.
- The absent-target warning is placed at the authored target token (line and
  column, quotes included) by `rewrite_targets_guarded` through
  `ComposeWarning::at_authored`, the path the `located_diagnostic_guard`
  already accepts; `DirectiveTargetRewrite::absent_targets` carries the
  spans.
- `ComposeOptions::body_inclusion_mode` (`BodyInclusionMode::{Compose,
  References{operations}, Discovery{operations}}`) is set by
  `preflight/collect.rs::collect_document`'s inline options and by
  `reference/graph.rs::prepare_content`, each keeping the composing request's
  operation set; `inclusion_operations()` returns it. It is part of the
  options fingerprint. Nothing changes behavior on it yet.
- Timing is unchanged: whole values are still evaluated in the early target
  pass and templates still in the body pass; late reads still defer through
  the existing pending-read queue.
- Docs: `docs/inline/interpolation.md` and
  `docs/topics/darkmatter-expressions.md` now say the whole-value rule holds
  with or without quotes, and that an evaluated value is exactly one target.

### Requirement-to-test map

| Behavior | Test |
| --- | --- |
| Token, own `when`, last-`when` and escaped-condition spans | `directive_targets::tests::index_records_the_target_token_and_own_when_value`, `index_keeps_an_escaped_condition_as_authored_and_the_last_when` |
| Spans from tokens, not text search | `index_spans_come_from_tokens_not_text_search` |
| Mixed nesting, outermost first; unguarded `::block` | `index_lists_mixed_nested_guards_outermost_first` |
| Code fences excluded; descendant-inclusion query | `index_skips_inclusions_in_code_regions` |
| Disabled page/collection stages | `index_honors_disabled_region_stages` |
| `sort=` / map transform unrestricted; filter/while/until/predicate select | `index_treats_only_selection_as_a_collection_guard` |
| CRLF and multibyte columns | `index_spans_locate_with_crlf_and_multibyte_columns` |
| Copied keyword → authored site; data → none; one shared scan | `a_copied_keyword_finds_its_authored_site_and_data_finds_none` |
| Whole value typed in both quote forms (null, `""`, concrete) | `a_whole_value_is_typed_in_either_quoting_form` |
| Templates, literal braces, empty template stays a path | `a_template_renders_text_and_keeps_literal_braces` |
| Literal target untouched | `a_literal_target_is_not_evaluated` |
| Failure located at the whole token; policy per form | `a_failure_is_located_at_the_whole_token` |
| Deferred with the original reason (whole, quoted, template) | `an_unavailable_value_defers_the_whole_target_with_its_reason` |
| Encoded token reads back exactly, option text survives | `an_encoded_target_reads_back_as_one_token` |
| Row 10 through `compose_with` for `::file`/`::code`/`::url`, unquoted/`"`/`'`, null/`""`, warning facts and authored line:column | `directive_targets_compose::a_null_or_empty_whole_target_is_skipped_in_every_quoting_form` |
| Discovery accepts a quoted null | `directive_targets_compose::a_quoted_null_target_passes_approval_discovery` |
| Authored `""` / `''` stays `directive/malformed` | `directive_targets_compose::an_authored_empty_target_stays_malformed` |
| Quoted concrete path with spaces; quoted template | `directive_targets_compose::a_whole_or_template_value_with_spaces_is_one_target` |
| Real `when=` survives an option-like value | `directive_targets_compose::an_evaluated_target_keeps_the_directive_options_it_was_written_with` |
| Quotes and line breaks add no option or directive | `directive_targets_compose::an_evaluated_target_with_quotes_or_line_breaks_adds_no_option_or_directive` |

Fidelity: the index and evaluator are crate-private, so they are tested as
F1 unit tests in `directive_targets.rs`; the observable behavior crosses the
filesystem and the library's public compose/preflight API, so it is tested
at L1 through `Markdown::compose_with` / `compose_preflight` on temp-dir
fixtures (`lib/tests/l1/directive_targets_compose.rs`, declared in
`tests/l1/main.rs`). No CLI spawn: the CLI path is unchanged and Phase 4
owns the process fixtures. The input robustness matrix does not apply (no
configuration or file-format reader changed).

### Verification (Linux, this host)

- Plan slice `just test-slice 'test(directive_targets) | test(directive_target_analysis) | test(whole_value)'`
  in `darkmatter/`: 75 passed (54 before the new tests).
- Bracket 1 skipped: `hug blast-radius --base HEAD` in `darkmatter/lib`
  reported 119 changes and 541 dependents, most of them from the other
  workstream's uncommitted edits in the same tree, so it could not narrow
  the bracket. Went straight to bracket 2.
- Bracket 2, `just test --no-fail-fast` in `darkmatter/`: the first run had
  20,753 of 20,754 passing. The one failure,
  `markdown::compose::tests::lookup_parity::the_inventory_lists_every_lookup_implementation`,
  came from the new test-only `LateLookup` fixture, which the inventory had
  to list. After adding it to `INVENTORY` as a fixture, the module's slice
  passed (3/3) and the full rerun passed 20,754/20,754. No test reached
  5 s in either run.
- `just lint` in `darkmatter/`: passed (clippy, rustdoc, and the Zed wasm
  check). `just check-tier-coverage darkmatter` (from the repository root):
  0 stranded tests.
- Bracket 3: the seam changed. `EvaluatedDirectiveTarget` gained a
  `Deferred` variant (no dependent names it; grep of the workspace), the
  skipped-target warning now carries a column, and a quoted whole-value
  target is now typed. No dependent test names the type or the warning
  (grep for `nullable target`, `absent_target`, `null_target`), and no
  claudine fixture writes a quoted whole-value target. Claudine fixtures
  that write unquoted whole-value targets go through the changed rewrite
  path, so these claudine modules ran in two slices: `container_proxy_state`,
  `container_prep_state`, `sequence_supplier_origin`,
  `task_input_precedence` (157 passed), and
  `sequence_child_inputs_agreement`, `initialize_state_matrix`,
  `compose_caller_file_provenance`, `shipped_prompts` (173 passed).
- Gate skip: not taken. The calculator was not needed because the gates
  ran, and `packages` is non-empty.
- Cross-OS: not required in this phase. No `#[cfg]` or OS-specific code
  changed, and nothing touches path resolution, the file system, or process
  spawning. The target-token encoder only moves a path string through the
  directive grammar, and its round-trip unit test covers backslashes,
  quotes, and line breaks. The final phase covers the other operating
  systems.
