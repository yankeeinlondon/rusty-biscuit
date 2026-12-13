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
        (surrounding quotes preserve spaces, but a matching quote followed by
        whitespace in a value can still end the token during discovery;
        see the dated Review 3 correction below). If the reviewer wants templates moved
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
    - |-
        A guarded target is read late only when its token ends at whitespace or
        the end of the line. The directive scanner reads an unquoted
        `::file {{a}}/{{b}}.md` as the target `{{a}}` plus a stray option, so
        that form keeps the old early timing (it is evaluated with the body even
        under a false guard). The plan does not mention the case. Alternatives:
        fix the scanner so an unquoted token starting with `{` continues after
        the closing braces (a grammar change that touches every directive), or
        reject the form with an error. Redo if chosen: the bounded-token check in
        `directive_targets::inclusion_reach`.
    - |-
        Reference preparation still evaluates guarded targets with the body; this
        phase only makes it tolerate one that fails (see the next item). Rule 5
        says reference preparation preserves guarded tokens for its own walker;
        the walker that would read them is Phase 3's task, and preserving them
        now would leave the reference check unable to see any guarded child. As
        a result, `md compose` with a guard decided only at run time (for
        example `draft: $(echo false)`) still reports a missing file under that
        guard through the reference check. Phase 3 should switch the mode.
    - |-
        In the approval walk and reference preparation, a guarded target whose
        evaluation fails (for example `load_data` of a file that does not exist
        yet, behind `when="file_exists(...)"`) is left as written, and the walk
        skips that inclusion; previously the whole run failed. The plan's Rule 7
        names only the typed "no match" exception, but Rule 5 says discovery uses
        "the collector's existing lenient or pending-value policy" for guarded
        targets, and without this a guard written to protect a target expression
        could never protect it. Implemented as a retry of the target and body
        passes with the failing span excluded (only for spans inside guarded
        target tokens), and `guarded_miss` in `collect.rs` also accepting a
        guarded target that still holds `{{`. Alternatives: never evaluate
        guarded targets in the walks (loses up-front approval for their children's
        commands), or make evaluation failures of every target lenient there
        (hides real errors in unguarded targets).
    - |-
        Call advisories for guarded targets are still produced up front by the
        passive call precheck. Rule 5 asks to retain them by authored span and
        deliver them when the target is reached. Not done in this phase; a
        false-guarded target's call advisory can therefore still appear. Redo:
        `call_precheck::check_body` plus delivery from `evaluate_late_target`.
    - |-
        An absent (null or empty) late target becomes an empty fixed replacement
        and still emits the existing skipped-target warning at the authored
        token; it does not count as an applied interpolation. The plan says to
        reuse the existing fixed replacement; whether the counter should include
        it was not specified.
    - |-
        In a dry run, inclusions inside a `::block` whose condition the run
        cannot decide are now kept exactly as written and record no deferral of
        their own (the block's `BlockCondition` deferral covers them). Before,
        the preview transcluded existing children inside such a block. This is
        what Rule 6 asks for, but it is a visible change to `--dry-run` previews
        that a reviewer may want to confirm.
    - |-
        A reached template target that a dry run cannot evaluate records two
        deferrals: the existing `Interpolation` one for its `{{ … }}` span and the
        `Transclusion` one for the directive. The plan says "Record a reached
        deferred target through the existing Transclusion deferral"; suppressing
        the span record would require a session-scoped filter around the late
        evaluation. The old early path also recorded both.
    - |-
        The `md compose` combined report now treats a stop finding with no
        inclusion trail as the same finding as a listed reference finding with
        the same cause, document, and slot. The approval walk records a nested
        child's stop without the "included from" trail, while the reference
        listing has one, so the same missing file printed twice once nested
        children became the way to reach that stop. Alternative: give the walk's
        stop records the inclusion trail (a larger change in the walker's error
        construction). Redo: `after_inclusion_stop` in
        `darkmatter/cli/src/commands/compose/combined.rs`.
    - |-
        The CLI combined-report tests and the two docs pages used a missing file
        directly inside a false block as their example. That no longer stops the
        run, so they now include an existing child (`changes.md`) from the false
        block, and the child names the missing file. A new test pins the direct
        case (composes with only the empty-body warning, exit 0).
    - |-
        Remote reads (done by a delegated sub-task): only repeated (`::map`)
        copies of an unread remote Markdown URL are recorded as
        `UnreadRemoteMarkdown` targets; an unrepeated one resolves normally in
        composition. `map_options` refreshes the attached fetch runtime by
        comparing remote settings (this needed `PartialEq` on `RemoteReadConfig`)
        rather than building a candidate runtime. `with_passive_session` now
        registers an attached runtime's store-less view with the session, and
        the slot runtime in `schemas/slots/grants/gate.rs` takes the grants'
        network permission instead of a fixed `Deny`; both were needed so one
        request shares fetches. `RemoteFetchRuntime::with_store` became
        test-only. One Claudine test changed contract: discovery of a remote
        child on a denied host now succeeds with nothing to approve (still zero
        requests) instead of failing.
    - |-
        `a && b` counts as an operator when deciding whether a condition is
        constant. The expression parser turns `a && b` into the call `and(a, b)`,
        and the plan says any function call disqualifies a condition. Taken
        literally, `when="false && true"` would never warn. The classifier treats a
        two-argument `and` as the operator and checks both sides, so `false && true`
        warns while `false && file_exists('x')` does not. Side effect: a literal
        `and(false, true)` also warns. Alternative: treat every call as
        non-constant (one line in `conditions.rs::is_constant`), which silences
        every `&&` condition.
    - |-
        The exact code `condition/always-false` is listed in the `md compose`
        deny-code catalog (`COMPOSE_DIAGNOSTIC_CODES`) as the plan asks, but every
        other entry there is a legacy `dm.*` code with a migration crosswalk row.
        Two tests that required that shape now also accept a code that is itself an
        active classification (`policy.rs::the_catalog_lists_each_code_once`,
        `user_event_migration::live_compose_render_finding_and_list_codes_have_exact_replacements`).
        Alternative: invent a legacy `dm.condition.always_false` code plus a
        crosswalk row, which adds a name nobody else uses.
    - |-
        The event's closed detail schema declares `certain` (optional boolean)
        beside the one required `directive` field. The spec names only `directive`,
        but the shared placement path adds `certain: true` to every attached event,
        and a closed schema would otherwise reject it. The producer still sends only
        `directive`. Alternative: exempt this event from the `certain` stamp in
        `user_events/document.rs::attach`.
    - |-
        A condition counts as authored only when the authored `when=` text equals
        the evaluated text exactly and holds no `{{`. A quoted condition written
        with backslash escapes therefore never warns (a false negative), and a
        document with no loaded file text warns at its body line. The plan asks to
        project with the quoted-value offset map; an exact-equality check was
        simpler and cannot misplace the warning. Redo: `conditions.rs::AuthoredGuards::constant_guard`.
    - |-
        The policy stop (`stop`/`watch.check`) is now asked after every false
        gate in the page, collection, and inclusion walkers, not only after a
        warning is added. A blocking finding raised while deciding a false
        condition (for example a denied member read) now stops at that gate
        instead of at the next one; the error itself is unchanged.
    - |-
        The reference check that runs before `md compose` is not a dry run, so it
        reads a pending frontmatter command output as its literal text
        (`draft: $(echo false)` reads as the non-empty string, which is true).
        Skipping undecided dry-run ranges alone did not keep such inclusions out of
        that check, so the reference walker also skips a directive whose own or
        enclosing `when=` reads a pending output (authored guard index plus the
        existing `reads_pending_target`). A `::filter` predicate or
        `filter=`/`while=`/`until=` that reads a pending output is not covered,
        because the guard index stores only that a region selects, not its
        predicate. Alternative: make the non-dry-run check treat pending values as
        unavailable in `pipeline/mod.rs`, which would replace this check but affects
        every consumer of that check. As a result `md compose` on such a document
        now stops at the shell approval for `$(echo false)` instead of reporting
        the missing file first (`compose_combined_report::a_deferred_condition_leaves_its_inclusion_to_composition`).
    - |-
        The reference walker evaluates a reached guarded target into a throwaway
        report, so the null/empty `transclude/missing` warning for such a target is
        not repeated by reference checks; composition still reports it once.
    - |-
        Claudine's dry run now checks inclusions through their guards, like
        `md validate refs`, instead of ignoring conditions. Before, its
        reference check turned off `::block` handling on purpose so that a
        broken inclusion inside `::block when="false"` was still an error,
        "as the real run's pre-flight refuses it". After this fix the real
        run composes that case (spec row 7), so the dry run would have
        reported an error the real run never hits. The spec's Requirement 1
        asks the dry run to match `claudine compose`. Alternative: keep the
        dry run condition-blind as a stricter lint; that contradicts the
        spec's table. Undoing it means restoring
        `.disable(ComposeOperation::PageBlocks)` in
        `claudine/lib/src/composition/prepare.rs::unresolved_inclusions` and
        the old expectations in `dry_run_independent_references.rs`
        (`an_inclusion_in_an_excluded_block_follows_the_real_run`) and
        `dry_run_group_scope.rs`.
    - |-
        A missing file behind a guard that reads a group value (known only
        at launch) is now `not checked` in a Claudine dry run instead of
        a `transclude/missing-file` refusal
        (`dry_run_group_scope::a_missing_static_inclusion_guarded_by_group_is_not_checked`).
        The real run still fails before launch when the guard holds. This
        follows the spec's rule that a dry run preserves the authored
        directive and its not-checked reason when it cannot decide the
        guard. Alternative: have the dry run still flag a literal missing
        path under any undecided guard; that would mean a second,
        guard-blind reference pass just for that case.
    - |-
        The editor (DMLS) still warns about a nullable target guarded only
        by the inclusion's own `when=` (for example
        `::file "{{ focus }}" when="focus && file_exists(focus)"`, now used in
        `prompts/_reviews/feature-review.md`), because its passive check
        reads only enclosing regions. The spec's non-goals rule out editor
        diagnostics for guarded missing targets but do not mention this
        nullable-target hint. I left the editor unchanged and documented the
        limit in `darkmatter/docs/topics/darkmatter-expressions.md`.
        Alternative: teach DMLS's nullable-target check to read a directive's
        own `when=` (a contained change in its directive-target analysis).
    - |-
        A test row assumed a path template under a false guard is harmless on
        every OS: `::file "{{ dir }}/log.md" when="dir"` with `dir: null`.
        It composes silently on Linux and macOS but fails on Windows, where
        the rendered `/log.md` is an absolute path of another operating system
        (`transclude/malformed-path`). Approval discovery evaluates a target
        even under a false guard and excuses only a lookup miss, and the spec
        says other resolution failures keep their current handling; the
        pre-fix `md` fails the same way. I changed the test row to
        `"logs/{{ dir }}.md"` (a relative miss on every OS) and left the
        product unchanged. Alternative: excuse every resolution failure of a
        guarded target whose authored token holds an expression, so the
        common template idiom behaves the same on Windows; that departs from
        the spec's wording, touches `guarded_miss` in
        `darkmatter/lib/src/markdown/compose/preflight/collect.rs`, and would
        need a Windows-shaped regression test (a `C:` template on Unix).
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
source_files_during_phase_2:
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/inline/collection_blocks.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/inline/page_blocks.rs
    - darkmatter/lib/src/markdown/compose/interpolation/rewrite.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/pipeline/phases.rs
    - darkmatter/lib/src/markdown/compose/preflight/collect.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/lib/src/markdown/compose/preflight/mod.rs
    - darkmatter/lib/src/markdown/compose/remote.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/tests/l1/collection_discovery.rs
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/network_approval.rs
    - darkmatter/lib/tests/l1/semantic_results_never_persist.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/fixtures/findings/changes.md
    - darkmatter/cli/tests/fixtures/findings/notes.md
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - claudine/lib/tests/l1/network_transclusion.rs
docs_updated_during_phase_2:
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/inline/preflight-checks.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/darkmatter/compose.md
source_files_during_phase_3:
    - darkmatter/lib/src/markdown/compose/conditions.rs
    - darkmatter/lib/src/markdown/compose/directive_targets.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/inline/page_blocks.rs
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/inline/collection_blocks.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/compose/pipeline/phases.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/markdown/compose/inline/interpolation.rs
    - darkmatter/lib/src/markdown/compose/body_origin.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/user-events/condition/always-false/event.md
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/generated/shipped.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_migration.rs
    - darkmatter/lib/tests/l1/network_approval.rs
    - darkmatter/lib/tests/l1/reference_inclusion_targets.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/darkmatter/compose.md
source_files_during_phase_4:
    - claudine/lib/src/composition/prepare.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/tests/l1/dry_run_group_scope.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_shared_observations.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/graph.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/load_data_runtime.rs
    - prompts/_reviews/feature-review.md
docs_updated_during_phase_4:
    - darkmatter/README.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/filter.md
    - darkmatter/docs/inline/map.md
    - darkmatter/docs/inline/preflight-checks.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/transclusion/block-transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - claudine/docs/cli/sequence.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/darkmatter/compose.md
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
    - claudine-cli
source_files_during_phase_5:
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/directive_targets_compose.rs
    - darkmatter/lib/tests/l1/reference_inclusion_targets.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
docs_updated_during_phase_5: []
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/os/windows-paths.md
source-code:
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
    - darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/inline/collection_blocks.rs
    - darkmatter/lib/src/markdown/compose/inline/page_blocks.rs
    - darkmatter/lib/src/markdown/compose/page_blocks/engine.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/pipeline/phases.rs
    - darkmatter/lib/src/markdown/compose/preflight/lifecycle.rs
    - darkmatter/lib/src/markdown/compose/preflight/mod.rs
    - darkmatter/lib/src/markdown/compose/remote.rs
    - darkmatter/lib/src/markdown/compose/remote_fetch.rs
    - darkmatter/lib/src/markdown/compose/transclusion/engine.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/tests/l1/collection_discovery.rs
    - darkmatter/lib/tests/l1/guarded_inclusion.rs
    - darkmatter/lib/tests/l1/network_approval.rs
    - darkmatter/lib/tests/l1/semantic_results_never_persist.rs
    - darkmatter/cli/src/commands/compose/combined.rs
    - darkmatter/cli/tests/l1/compose_combined_report.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/fixtures/findings/changes.md
    - darkmatter/cli/tests/fixtures/findings/notes.md
    - darkmatter/cli/tests/fixtures/findings/notes_json.json
    - darkmatter/cli/tests/fixtures/findings/notes_plain.txt
    - claudine/lib/tests/l1/network_transclusion.rs
    - darkmatter/lib/src/markdown/compose/conditions.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/user-events/condition/always-false/event.md
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/generated/shipped.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - darkmatter/lib/tests/l1/user_event_catalog.rs
    - darkmatter/lib/tests/l1/user_event_migration.rs
    - darkmatter/lib/tests/l1/reference_inclusion_targets.rs
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - claudine/cli/tests/l1/dry_run_independent_references.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/cli/src/commands/document_check/preview.rs
    - claudine/cli/tests/l1/dry_run_group_scope.rs
    - claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
    - claudine/cli/tests/l1/dry_run_shared_observations.rs
    - claudine/cli/tests/l1/entry_point_parity.rs
    - darkmatter/cli/tests/l1/graph.rs
    - darkmatter/cli/tests/l1/validate_refs.rs
    - darkmatter/lib/tests/l1/load_data_runtime.rs
    - prompts/_reviews/feature-review.md
documentation:
    - darkmatter/docs/inline/interpolation.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - .claude/skills/darkmatter/compose.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/errors/composition-problems.md
    - darkmatter/docs/inline/preflight-checks.md
    - .claude/skills/darkmatter/user-events.md
    - darkmatter/README.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/inline/filter.md
    - darkmatter/docs/inline/map.md
    - darkmatter/docs/topics/transclusion.md
    - darkmatter/docs/transclusion/block-transclusion.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - claudine/docs/cli/sequence.md
    - .claude/skills/os/windows-paths.md
completed-phase: 5
implemented: true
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

## Phase 2

- Started 2026-12-11 from Phase 1's commit; the tree was clean at the start.
- **Sequence guarded reads.** Composition classifies each body inclusion with
  `directive_targets::inclusion_reach`: a guarded one (own `when=`, enclosing
  `::block when=`, or a selecting `::filter`/`::map`) is `Late`; one inside a
  block a dry run could not decide is `Unchecked` (ranges carried by the new
  `BodyProvenance::unchecked`, produced by the page and collection walkers).
  Both interpolation passes leave those tokens as written;
  `prepare_block_transclusions` evaluates a late token after its own `when=`
  holds (`evaluate_late_target`, budget and placement shared with body
  interpolation), keeps an unchecked inclusion as written, and records a
  reached dry-run deferral as one `Transclusion` deferral. The empty-graph
  bypass in `scoped_resolution` is gone. Discovery skips a guarded local
  `NoMatch` and the `raw_target.trim().is_empty()` shortcut is removed.
- Found while testing: a guarded target expression that cannot be evaluated
  yet (`load_data` of a file a guard checks for) failed both walks before
  composition. The walks now leave such a target as written and skip it
  (decision item). The reference-preparation failure path was the one hit by
  `md compose`, so the same tolerance applies there until Phase 3.
- The CLI combined report printed a nested child's missing file twice (stop
  record without trail vs. reference listing with trail); fixed in
  `after_inclusion_stop` (decision item). The findings fixtures and two docs
  pages moved to the nested-child example; the direct case got its own test.
- **Separate remote reads** was delegated to a sub-task (report summarized in
  the decision items): nonfatal remote body discovery behind `check_allowed`,
  `UnreadRemoteMarkdown` targets with `parameters`, the shared
  `remote::eager_remote_urls` prefetch filter, and a fetch runtime attached in
  `ComposeRequest::assemble_with`. It changed one Claudine test's contract
  (denied-host discovery now succeeds with nothing to approve) and made
  `RemoteFetchRuntime::with_store` test-only, which made the persistence-guard
  allowlist count in `semantic_results_never_persist.rs` stale (9 to 8; fixed).
- Clippy found a 5-tuple return and an 8-argument function in this phase's
  code: `ExpansionWriter::finish` now returns `WrittenExpansion`, and the
  tolerated spans moved into `BodyRewrite`. `ScanMode` derives `Copy`.
- `compose/tests/transclusion.rs` was not extended: the late-read, zero-edge,
  and approval behaviors cross the preflight/compose boundary and are covered
  at L1 (below) instead.

### Requirement-to-test mapping

| Requirement | Test(s) |
| --- | --- |
| A false guard never reads a missing target (own `when=`, block, `::filter`, `::map filter=`, `::code`, `1 > 2`) | `guarded_inclusion::guarded_inclusion_a_guard_that_does_not_hold_never_reads_a_missing_target` |
| Guarded null/empty target composes without a warning | `guarded_inclusion::guarded_inclusion_a_guarded_null_or_empty_target_composes_without_a_warning` |
| Target evaluated only once guards hold; reached failure at the authored token; whole and template forms | `guarded_inclusion::guarded_inclusion_a_target_is_evaluated_only_once_its_guards_hold` |
| Reached missing target keeps failure and recovery | `guarded_inclusion::guarded_inclusion_a_reached_missing_target_keeps_its_failure_and_recovery` |
| Dry run: undecided guard keeps inclusions unread; reached deferred target is one `Transclusion` deferral | `guarded_inclusion::guarded_inclusion_a_dry_run_keeps_an_undecided_guard_and_reads_no_target` |
| Discovery skips only a guarded local miss | `preflight::collect::tests::guarded_inclusion_discovery_skips_a_guarded_local_miss_only` |
| Zero-edge graph refusal at site and item | `collection_discovery::late_repeated_target::a_zero_edge_graph_refuses_a_repeated_target_created_after_discovery` |
| Ordinary late child composes | `collection_discovery::late_repeated_target::an_ordinary_late_child_without_commands_composes` |
| Late child's unauthorized command never runs; approved control writes the sentinel | `collection_discovery::late_repeated_target::an_ordinary_late_child_never_runs_a_command_it_was_not_approved_for` |
| True guard on still-missing repeated target: normal failure and recovery | `collection_discovery::late_repeated_target::a_true_guard_on_a_still_missing_repeated_target_fails_and_recovers_as_usual` |
| Guarded absent target beside an existing child under a false guard: command offered, rejection runs nothing | `preflight::lifecycle::lifecycle_tests::guarded_inclusion_an_absent_guarded_target_still_offers_its_sibling_child_command` |
| CLI: direct guarded miss composes with only the empty-body warning | `compose_combined_report::a_false_condition_never_reads_the_missing_file_it_guards` |
| CLI: nested stop reported once with its trail | `compose_combined_report::notes_md_*` goldens and the other updated combined-report tests |
| Remote reads (Rules 9–10) | six new `network_approval_*` tests in `lib/tests/l1/network_approval.rs`, `remote::` unit test for `eager_remote_urls` |

### Gates and brackets

- Bracket 1/2 (darkmatter area, this host, Linux): `just test --no-fail-fast`
  first run 20754 tests, 16 failures, all from the intended change (CLI
  combined-report fixtures and one user-event test); second run after the
  fixes 20773 tests, 1 failure (stale persistence-guard allowlist count, fixed
  and verified alone); final run **20773 passed, 10 skipped, none at or above
  5.0 s**. `just lint` passes. `just check-tier-coverage darkmatter`: 0
  stranded.
- Bracket 3 (claudine, narrowed to tests that read transclusion failures,
  dry runs, and remote children): `error_contract_domains` +
  `lifecycle_refusal_reports` + `dry_run_initialized_files` (183 passed),
  `dry_run_recovered_warnings` + `dry_run_body_mode` (150), `dry_run_check`
  (154), `dry_run_task_turn_writes` in three parts (101, 101, 38), plus the
  sub-task's network and dry-run slices (150, 78, 154). All passed.
  `command_routing` was excluded: its only `missing-file` use is
  `parameters/missing-file`.
- Cross-OS: this phase changed no `#[cfg]`, OS-specific code, path handling,
  file-system access, or process spawning, so the check is left to the final
  phase.
- No slow tests; no pre-existing failures.

## Phase 3

- 2026-12-11: started. Phase 2's work is still uncommitted in the worktree, so
  the working tree holds Phases 2 and 3 together. Wave 1 runs as two parallel
  subagents with disjoint files: (a) the `condition/always-false` event
  (conditions, page/collection/transclusion guard sites, report dedup and
  cache replay, event template and catalog), (b) the reference walker
  (`reference/graph.rs`, the reference-preparation mode in
  `inline/interpolation.rs`, `lib/tests/l1/reference_inclusion_targets.rs`).
- **Publish condition event** (done). New template
  `darkmatter/user-events/condition/always-false/event.md` (severity `warn`,
  closed detail, required `directive` enum, the plan's message). Code added to
  `ACTIVE_CLASSIFICATIONS`, `COMPOSE_DIAGNOSTIC_CODES`, and a producer
  contract `darkmatter.constant_false_condition`. `conditions.rs::evaluate_at`
  now returns the parsed `Expr` with its verdict; `ConditionSite::evaluate_gate`
  classifies a constant false condition (`is_constant`: no variable, call, or
  callback in any branch; `and(a, b)` from `&&` treated as the operator) and,
  through `AuthoredGuards` (Compose mode only), reports one warning per
  authored condition at the condition expression's authored line/column. A
  wrapper warns only when its authored body holds an inclusion
  (`InclusionSites::has_inclusion_in`, no longer dead code). Wired at both
  page-block branches, `collection_blocks/engine.rs::{page,expand_collection}`
  (off in discovery), and the own `when=` in `prepare_block_transclusions`.
  Dedup is a private span set on `ComposeReport` that `merge` never copies;
  a child cache hit reissues the cached warnings with a fresh delivery claim
  and observation time before the merge (`EventOccurrence::replayed`).
  Generated: `just user-event-catalog --write` (embedded templates,
  `registration/partials/classification.yaml`, event gallery) and
  `just shipped-schemas` (Darkmatter and Claudine `shipped.json`, Claudine
  `globals.lifecycle.json`); each diff holds only the new entry. The
  registration baseline `err.json` was re-blessed (four added lines).
- **Align reference walker** (done). `BodyInclusionMode::References` now leaves
  guarded targets as written (the retry-on-failure path stays for discovery
  only); `reference/graph.rs::build_node` skips inclusions in undecided dry-run
  ranges (`BodySites::unchecked`, no longer dead code), skips a directive whose
  own or enclosing `when=` reads a pending command output, evaluates the own
  `when=`, then runs the pending-target check, then reads a Late target with
  the shared `evaluate_late_target` and the copy's scopes; absent or deferred
  targets record nothing, a failure is skipped under
  `defer_expression_failures` and otherwise stays the located error.
  `network_approval` now proves the reference check makes zero requests for an
  inactive target expression. `compose_combined_report::a_deferred_condition_leaves_the_empty_body_unchecked`
  became `a_deferred_condition_leaves_its_inclusion_to_composition`: the
  advisory check no longer reports `./missing.md`, and the run stops at
  composition's shell approval for `$(echo false)`. Note: the subagent
  accidentally overwrote the existing `lib/tests/l1/reference_inclusion_targets.rs`
  and restored it from HEAD before appending its `guarded_targets` module; no
  content was lost.

### Requirement-to-test mapping

| Behavior | Tests |
| --- | --- |
| Rows 5/7/8 and `::url`, `1 > 2`, `'0'`, `''`, `false && true`, map, filter warn once at the authored condition | `guarded_inclusion::constant_false_guard_warns_once_at_the_authored_condition` |
| Reads, `null`, `env.*`, short-circuited call, ternary with a call, `{{ }}` condition do not warn | `guarded_inclusion::constant_false_guard_ignores_reads_calls_and_interpolation`, `conditions::tests::is_constant_rejects_any_read_or_call_in_any_branch` |
| Constant forms accepted | `conditions::tests::is_constant_accepts_expressions_that_read_nothing` |
| Reached condition error keeps its diagnostic | `guarded_inclusion::constant_false_guard_keeps_a_reached_condition_error` |
| Wrapper without inclusion, fenced sample, selection predicate alone: no warning | `guarded_inclusion::constant_false_guard_needs_an_authored_inclusion` |
| Repeated own condition warns once; nested guard under false outer never warns | `guarded_inclusion::constant_false_guard_warns_once_per_authored_condition_and_only_when_reached` |
| Cached child included twice: two distinct observations | `guarded_inclusion::constant_false_guard_reissues_a_cached_child_per_inclusion` |
| Exact deny blocks and stays `warn`; preview reports it | `guarded_inclusion::constant_false_guard_is_denied_by_its_code_and_previewed` |
| False-guard HTTP 500: exactly one `condition/always-false`, nothing else | `network_approval` false-guard HTTP 500 test (extended) |
| Only this condition classification newly active; template renders and rejects bad detail | `user_event_catalog::condition_always_false_is_the_only_newly_active_condition_detector`, `user_event_catalog::execution_coverage_keeps_future_detectors_inactive` |
| Graph/validation keep active sibling, omit inactive URL and local targets (top level, block, map, filter) | `reference_inclusion_targets::guarded_targets::keep_the_active_sibling_and_omit_inactive_targets` |
| Quoted null target records nothing under either guard | `reference_inclusion_targets::guarded_targets::a_null_target_records_nothing_under_either_guard` |
| Located guard/target failure on explicit validation | `reference_inclusion_targets::guarded_targets::keep_a_located_guard_or_target_failure` |
| Execution-dependent guard/target left out of the advisory check | `reference_inclusion_targets::guarded_targets::leave_an_execution_dependent_inclusion_to_composition`, `compose_combined_report::a_deferred_condition_leaves_its_inclusion_to_composition` |
| No fetch for an inactive target expression (counted loopback) | `reference_inclusion_targets::guarded_targets::never_read_a_url_for_an_inactive_target`, `network_approval_an_inactive_remote_code_or_target_expression_is_never_fetched` |

### Gates and brackets

- Bracket 1/2: subagents ran narrow slices (listed in their reports: guarded
  inclusion, conditions, page/collection blocks, preflight collect, network,
  reference graph/validate, user-event catalog/templates/migration, registration
  baseline, located diagnostic guard, CLI combined report/occurrences/graph/
  validate_refs, DMLS graph). Then `just test --no-fail-fast` in `darkmatter/`:
  first run 20785 passed, 3 failed, all one cause (tests used
  `condition/always-false` as their sample "planned" code, or required every
  compose code to start with `dm.`): `policy::tests::the_catalog_lists_each_code_once`,
  `classification::tests::generated_schema_is_shipped_and_valid`,
  `registered_error_codes::a_record_property_completes_no_planned_classification`.
  Fixed (samples moved to `condition/always-true` / `never-runs`; the policy
  test accepts an active classification). Second full run: 20788 passed,
  10 skipped, 0 failed, no slow tests.
- `just lint` (darkmatter): pass. `just check-tier-coverage darkmatter`: no
  stranded tests. `just user-event-catalog --check`: 159 templates, 173 active
  classifications verified. `just shipped-schemas`: every shipped artifact is
  current.
- Bracket 3 (seam changed: new warning in compose/preview output and new
  lifecycle metadata): Claudine slices `wrap_compose_preflight`,
  `compose_initialize_acceptance`, `dry_run_independent_references`,
  `registration_inventory`, `shipped_artifacts`, `host_publication`,
  `host_catalog`, `network_transclusion` (197) and
  `composition::lifecycle::bindings::rename`, `harness::audit`,
  `dry_run_independent*`, `entry_point_parity`, `guarded_shell_values` (123):
  all pass after one fix — `dry_run_independent_references::an_inclusion_in_an_excluded_block_keeps_the_real_runs_rule`
  now also expects the preview's `condition/always-false` (and exit 1, the
  dry run's documented "warnings only" code, once the missing file exists).
  Chosen by searching Claudine tests and sources for literal-false guards and
  for readers of the generated lifecycle metadata.
- Scope calculator (`affected_scope.py` over the working tree):
  `packages: [claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, test-toolkit, simplified-schema]`, `change_class: package`,
  so the gates ran (the tree also holds Phase 2's uncommitted changes).
- Cross-OS: no `#[cfg]`, OS-specific code, path handling, file-system access,
  or process spawning changed in this phase; left to the final phase.
- No slow tests; no pre-existing failures.
- Docs: none updated in this phase (author guidance and the denial example are
  Phase 4's "Update author guidance"); the repo skill
  `.claude/skills/darkmatter/user-events.md` gained the producer index entry,
  and `.claude/skills/darkmatter/compose.md` now describes the reference
  walker's late targets and the constant-false emitter.

## Phase 4

- Started 2026-12-11. Work split across five parallel subagents by file
  ownership: Darkmatter library tests, `md` CLI tests, Claudine (CLI tests and
  the dry-run reference walk), DMLS tests, and documentation/skills/prompt.
- Decision (from Phase 3's handoff): Claudine's `--dry-run` independent
  reference walk (`claudine/lib/src/composition/prepare.rs::unresolved_inclusions`)
  disabled `PageBlocks` to stay condition-blind "as the real run's pre-flight".
  The real run's pre-flight now tolerates a guarded local miss, so the dry
  run follows the reference walker's guards instead (spec row 7, Requirement 1).

### Cover composition matrix (library)

Requirement-to-test mapping, `darkmatter/lib/tests/l1/guarded_inclusion.rs`:

- Rows 1–4 (guarded null/empty, all three directives, both quotings):
  `guarded_inclusion_a_guarded_null_or_empty_target_composes_without_a_warning`
  (now includes row 1's `::block when="focus"` form).
- Rows 5–8 and collection forms:
  `guarded_inclusion_a_guard_that_does_not_hold_never_reads_a_missing_target`.
- Row 9: `guarded_inclusion_a_missing_link_and_image_in_a_false_block_compose_unchanged`.
- Row 10 (unguarded and true-guarded null/empty, unquoted, `"…"`, `'…'`,
  one `transclude/missing` at the target token with identical detail):
  `guarded_inclusion_an_unguarded_null_or_empty_target_warns_as_under_a_true_guard`.
- Row 11 and true-guard missing controls, with and without
  `missing-transclusions` recovery, at authored file/line/column:
  `guarded_inclusion_a_reached_missing_target_keeps_its_failure_and_recovery`.
- Quoted path with spaces, mixed template, empty quoted literal stays
  `directive/malformed`: `guarded_inclusion_authored_target_forms_keep_their_rules`.
- Transcluded child: `guarded_inclusion_a_transcluded_child_keeps_its_guards_and_locations`.
- Selected vs excluded item with an observable target read (`load_data` of a
  missing file), own `when=`, `::block`, positional `::filter`, `::map filter=`,
  and an unrestricted `::map`:
  `guarded_inclusion_a_collection_reads_only_the_targets_of_items_it_reaches`,
  `guarded_inclusion_an_unrestricted_map_missing_a_file_fails_where_a_selection_skips_it`.
- Dry run with a typed late guard and a loopback-counted target (0 requests,
  authored text kept, exact `Transclusion`/`BlockCondition` deferrals, positive
  control fetches): `guarded_inclusion_a_dry_run_requests_no_target_behind_an_undecided_guard`.
- `load_data_runtime.rs`: `guarded_inclusion_target_after_a_command_sees_its_write`
  (whole, mixed, and block-guarded targets after an approved
  `git config --file d.toml a.b 2`, with initial-value control) and
  `guarded_inclusion_of_a_file_an_earlier_command_creates` (`::code ./created.toml
  when="file_exists('./created.toml')"`).
- Observed: a reached missing file is located at column 1 (the directive),
  guarded or not; value failures and the nullable warning are at the target
  token. Tests pin the existing locations.

### Verify command surfaces

- `md` CLI (`darkmatter/cli/tests/l1/`):
  `validate_refs::guarded_inclusion_targets_are_omitted_while_active_references_are_checked`,
  `graph::graph_follow_validate_omits_guarded_inclusion_targets`,
  `user_event_occurrences::constant_false_guard_is_a_located_warning_that_its_exact_denial_shares_with_failed`
  (JSON code/severity/`detail.directive`/file:line:column; `--deny
  condition/always-false` blocks and the `failed` record equals the diagnostic
  including `at`), `user_event_occurrences::constant_false_guard_warns_once_per_reached_authored_guard`
  (`::map` × 3 → one; false outer block → only the outer),
  `user_event_occurrences::guarded_inclusion_with_a_nonconstant_false_guard_passes_deny_all`.
- Claudine dry run: removed the `PageBlocks` disable in
  `claudine/lib/src/composition/prepare.rs::unresolved_inclusions` (see
  decisions-for-review); fixed drifted comments in `document_check/preview.rs`,
  the module docs of `dry_run_independent_references.rs`,
  `dry_run_group_scope.rs`, `dry_run_shared_observations.rs`,
  `dry_run_one_row_per_cause.rs`, and `claudine/docs/cli/sequence.md`.
  Tests: `dry_run_independent_references::an_inclusion_in_an_excluded_block_follows_the_real_run`
  (renamed; only `condition/always-false`, exit 1; active control still
  `transclude/missing-file`), `…::an_inclusion_in_an_undecided_block_is_not_checked`,
  and `dry_run_group_scope::a_missing_static_inclusion_guarded_by_group_is_not_checked`
  (was `…_is_still_reported`; the dry run cannot decide a `group` guard, so it
  is `not checked`; the real run still fails before launch).
- Claudine parity and live compose (`entry_point_parity.rs`, dry run via
  `check`, live via fake goose `launch-1.txt`):
  `guarded_inclusion_an_unguarded_quoted_null_target_warns_nullable`,
  `guarded_inclusion_a_guarded_quoted_null_target_is_silent`,
  `guarded_inclusion_missing_targets_behind_false_guards_compose`,
  `guarded_inclusion_an_active_missing_target_fails`,
  `guarded_inclusion_a_preview_defers_an_undecided_guard`,
  `constant_false_guard_repeated_in_a_map_body_warns_once`. The scheduled-row
  invariant is untouched.

### Verify editor contract

`darkmatter/dmls/tests/l1/registered_error_codes.rs` module
`constant_false_guard` (both `md` `failed` and Claudine `failure` contexts,
no runtime): code and `err.detail.directive` completion with its six enum
values; a valid handler is accepted; misspelled code, unknown detail member,
and unlisted value are each flagged once at their range; the template's
`directive` is the required enum (hover shows no `null`). No production change.

### Update author guidance

Docs listed in `docs_updated_during_phase_4`; Mermaid flow added to
`darkmatter/docs/inline/preflight-checks.md` (`#guarded-inclusions`);
user-events guide has the denial and `failed` handler example and the stale
"planned `condition/always-false`" example became `condition/always-true`.
Repo skills: `compose.md` updated; `testing.md`, `dmls.md`, `user-events.md`
already accurate. `just publish-skills` is Phase 5's step.

Rule 14 prompt audit: `prompts/_reviews/feature-review.md` changed to the
spec's form. Kept (no workaround): `prompts/slow.md` (`has-summary` gates
heading and metadata reads), `prompts/_reviews/suggestion-review.md`
(required eager `review`), `prompts/commit.md` (tracked default),
`prompts/_add/add-context-variables.md` and `add-expressions.md` (required
root paths), `prompts/_interactive-prompting.md` (option value, not a
target), `prompts/_implement/implement-plan.md` and
`implement-suggestions.md` (fixed partials, content guards),
`claudine/docs/use-skills/use-claudine/composition.md` (literal conditional
include), `use-darkmatter/authoring.md` (doc example, guarded form added).
`darkmatter/prompts/` and `claudine/prompts/` had no candidates.

### Noted, not changed

- `md graph --output json` reports a transclusion `line` counted after false
  `::block` regions are removed; the installed pre-fix `md` does the same.
- DMLS keeps the passive `transclude/missing-file` for `::file ./absent.md
  when="false"` (spec non-goal) and the nullable-target hint under an own
  `when=` (decisions-for-review).
- Live Claudine output prints a `::block` constant-false warning before an
  earlier `::file` one (not source order); tests count only.

### Gates (Linux)

- Bracket 1: per-subagent slices — library `guarded_inclusion|constant_false_guard`
  (32) and `load_data_runtime::` (53); CLI `validate_refs|graph|user_event_occurrences`
  (82); DMLS `registered_error_codes::` (63); Claudine `dry_run_independent_references`,
  `entry_point_parity` (81), `dry_run_group_scope`, `dry_run_one_row_per_cause`
  (98), plus `composition::prepare`/`document_check` (169), `guarded_shell_values`
  etc. (51) and every `dry_run_*` module in ≤200 slices. All pass.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/`: 20805 passed, 10
  skipped, none slow. In `claudine/`: 17860 passed, 16 skipped, none slow.
  `just lint` passes in both (after fixing two `needless_borrow` in
  `entry_point_parity.rs`; the parity module was re-run, 81/81). `just
  check-tier-coverage` darkmatter and claudine: 0 stranded. `git diff --check`
  clean.
- Bracket 3: the only production change is in `claudine` (lib), whose sole
  dependent in scope is `claudine-cli`, covered by the full Claudine run.
  Darkmatter changed only tests and docs this phase.
- Scope calculator: `packages: [claudine, claudine-cli, darkmatter,
  darkmatter-cli, darkmatter-lsp, test-toolkit]`, `change_class: package`;
  gates ran.
- Cross-OS: no `#[cfg]`, path handling, file-system access, or process
  spawning changed in production code; left to the final phase.

## Phase 5

- Started 2026-12-11 on Linux (this host). Phase 4's edits were still
  uncommitted in the worktree; they are kept as-is. This phase changes no
  production code.

### Catalog, schemas, and live prompts (Linux)

- `just user-event-catalog --check` (darkmatter): 159 embedded templates and
  173 active classifications verified. `just shipped-schemas --check` in
  `darkmatter/` and `claudine/`: both exit 0.
- Built `claudine` with `cargo build --color=never -p claudine-cli --bin
  claudine` (target dir from `cargo metadata`: `<repo>/target`).
- Live prompt 1 (`spec=…/2026-12-04-guarded-inclusion-targets/spec.md
  --dry-run`): exit 0, no `Review focus for this spec` heading, no
  `condition/always-false` or `transclude/missing` warning; "0 errors and 0
  warnings".
- Live prompt 2 (`spec="$(git ls-files 'darkmatter/features/*2026-11-30-log-entries/spec.md')"`,
  which resolves to the `_completed` copy): exit 0, the heading at output
  line 129 and the included brief with `Run the suites once, first` at line
  149; "0 errors and 0 warnings".
- `just publish-skills` (darkmatter): published `use-darkmatter` and
  `use-dmls`. The installed `authoring.md` shows the guarded example
  `::file "{{ focus }}" when="focus && file_exists(focus)"` literally inside
  its fence, and the prose examples (`{{ … }}`, `"{{ dir }}/log.md"`,
  `"{{path}}"`) publish as double braces. Observation, not changed: the
  repo-root link to `darkmatter/docs/transclusion/block-transclusion.md` is
  published as `./darkmatter/docs/…`, relative to the installed skill, so it
  does not resolve there. The existing `fm-transclusion.md` link a few lines
  above publishes the same way; it is the publisher's handling of
  repo-root links, not something this fix introduced.

### Package gates (Linux, first pass)

- `just test --no-fail-fast` in `darkmatter/`: 20805 passed, 10 skipped, no
  slow tests. `just lint`: pass.
- `just test --no-fail-fast` in `claudine/`: 17860 passed, 16 skipped, no
  slow tests. `just lint`: pass.
- `just check-tier-coverage darkmatter` and `claudine`: 0 stranded.
- `git diff --check`: clean. Scope calculator over the working tree:
  `packages: [claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, test-toolkit]`, `change_class: package`; gates required.

### Cross-OS check

Required: across all phases the plan changed file-system access (target
reads, approval discovery), diagnostics that carry paths, and five packages
(`darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`,
`claudine-cli`). Ran `just cross-check <pkg> --os <os>` for each package,
one process per OS, concurrently.

Round 1 failures, grouped by cause:

1. **macOS `/var` vs `/private/var` (8 tests).** The root document keeps the
   spelling it was opened with (`/var/folders/…`); the tests compared it with
   `canonicalize_simplified` (`/private/var/…`). darkmatter:
   `guarded_inclusion::{guarded_inclusion_a_target_is_evaluated_only_once_its_guards_hold,
   guarded_inclusion_a_reached_missing_target_keeps_its_failure_and_recovery,
   guarded_inclusion_authored_target_forms_keep_their_rules,
   guarded_inclusion_a_collection_reads_only_the_targets_of_items_it_reaches,
   guarded_inclusion_an_unrestricted_map_missing_a_file_fails_where_a_selection_skips_it}`,
   `directive_targets_compose::a_null_or_empty_whole_target_is_skipped_in_every_quoting_form`,
   `reference_inclusion_targets::guarded_targets::keep_a_located_guard_or_target_failure`;
   darkmatter-cli: `user_event_occurrences::constant_false_guard_warns_once_per_reached_authored_guard`.
   Fix: canonicalize both sides (helpers `canonical` / `reported` in the test
   files). Verified on Linux with the `os` skill's `TMPDIR` symlink
   reproduction (`TMPDIR=/tmp/p5link`, 30 + 2 tests).
2. **Windows JSON path separators (2 darkmatter-cli tests).**
   `user_event_occurrences::constant_false_guard_is_a_located_warning_that_its_exact_denial_shares_with_failed`
   and `…warns_once_per_reached_authored_guard`: JSON `location.file` is
   `C:/Users/…`, the expectation `C:\Users\…`. The same canonicalize-both-sides
   change in `constant_false_warnings` fixes it.
3. **Windows foreign-absolute template (1 darkmatter test).**
   `guarded_inclusion_authored_target_forms_keep_their_rules`: the row
   `dir: null` + `::file "{{ dir }}/log.md" when="dir"` renders `/log.md`,
   which Windows file references reject as an absolute path of another OS
   (`transclude/malformed-path`). Approval discovery evaluates targets even
   under a false guard and excuses only a lookup miss (spec: "Other
   resolution failures … retain their current handling"), so the row
   depended on Unix rooting. Reproduced on Linux with `"C:{{ dir }}/log.md"`;
   the pre-fix installed `md` fails the same way. The row now uses
   `"logs/{{ dir }}.md"` (and a `dir: log` positive control), a relative miss
   on every OS. Recorded in decisions-for-review and in the `os` skill
   (`windows-paths.md` item 21).
4. **Windows `echo` (1 claudine-cli test).**
   `entry_point_parity::guarded_inclusion_a_preview_defers_an_undecided_guard`
   used `branch: $(echo main)`; frontmatter commands run the program
   directly and Windows has no `echo` executable (`shell/failed`). It now
   reads `host: $(hostname)` with `when="host != ''"`, keeping a guard that
   depends on a command's output.
5. **Infrastructure.** WSL claudine-cli never reached its tests: the rig was
   out of disk (4 GiB free; its scheduled sweep fails because its runner
   path is missing). Ran `just sweep build-wsl` (incremental caches, 34 GiB
   free after) and reran. The macOS darkmatter round-2 leg lost SSH to
   `bolt` mid-run (`Connection reset by peer`) and was rerun.

Round 2 (after the fixes), full package runs unless noted:

| OS | darkmatter | darkmatter-cli | darkmatter-lsp | claudine | claudine-cli |
| --- | --- | --- | --- | --- | --- |
| macOS (`bolt`) | 14677/14677 (round 3; round 2 lost SSH) | 3409/3409 | 2700/2700 (round 1) | 8232/8232 (round 1) | 9306/9306 (round 1); edited test alone: pass, 1.7 s |
| Windows (`build-win`) | 14609/14609 | 3385/3385 | 2693/2693 (round 1) | 8133/8133 (round 1) | 7905/7905 |
| WSL (`build-wsl`) | 14676/14676 (round 1) | 3407/3407 (round 1) | 2699/2699 (round 1) | 8232/8232 (round 1) | 9306/9307; the failure below passes alone; edited test alone: pass, 3.3 s |

- WSL and macOS legs marked "round 1" ran before the test-only edits; on
  those OSes the edits either do not change what is compared (WSL has no
  `/var` symlink and uses `/` separators) or were rerun (macOS darkmatter,
  darkmatter-cli, and the edited claudine-cli test).
- Load-sensitive, not related to this fix:
  `claudine-cli::l1 sequence_containers::sibling_failure_terminates_an_opted_prompt_and_refuses_its_finalize_retry`
  failed once on WSL in the 38-minute full run (exit `None`, expected 1,
  5.2 s) and passed alone on WSL (3.2 s).

### Package gates (Linux, final tree)

- After the test edits: `just test --no-fail-fast` in `darkmatter/`: 20805
  passed, 10 skipped, no slow tests; `just lint`: pass. In `claudine/`:
  17860 passed, 16 skipped, no slow tests; `just lint`: pass.
- Focused: `TMPDIR=/tmp/p5link just test-slice 'test(/^guarded_inclusion::/) |
  test(/^directive_targets_compose::/) |
  test(/^reference_inclusion_targets::guarded_targets::/)'` (30 pass),
  `test(/^user_event_occurrences::constant_false/)` (2 pass),
  `test(/^entry_point_parity::guarded_inclusion/)` in claudine (5 pass).
- Brackets: 1 = the focused slices above; 2 = the full darkmatter and
  claudine areas (both packages-of-change, all green); 3 = no further
  dependents needed: this phase changed only test files, no exported
  signature, type, diagnostic, or output.

### Slow tests

- Linux (this host): none, in either area, in either pass.
- macOS: 1 of 9306 in claudine-cli; none elsewhere.
- Windows and WSL: many, mostly in modules this plan did not touch, and the
  counts swing with rig load (Windows claudine-cli 506 then 157 of 7905;
  WSL claudine-cli 1254 of 9307 right after the cache sweep; Windows
  darkmatter 1 then 32 of 14609). The WSL darkmatter-lsp group
  (`claudine_editor_parity`, `affected_refresh`, `claudine_task_guards`,
  `claudine_schema_discovery`) is slow even in a 119-test run (16 at or
  above 5 s, up to 16 s), so it is slow on WSL in itself; it is not slow on
  Linux or macOS. This plan's own tests appear only in the Windows/WSL lists
  (for example `entry_point_parity::guarded_inclusion_*` ≈6.2 s,
  `validate_refs::compose_and_reference_commands_report_inclusion_failures_alike`
  5.6 s, several `dry_run_group_scope::*` 5–12 s on WSL), alongside hundreds
  of untouched tests with the same per-spawn cost. No speed attempts were
  made in this phase; these are reported for the review.

### Outcome

- All three plan tasks are done. Implementation complete, ready for review.
- `os-failing` is not set: every package passes on macOS, Windows, and WSL.

## Review 3 record correction — 2026-12-12

The Phase 1 decision above said that “a quoted template is safe.” That was
too broad before the Review 3 repair: surrounding quotes preserved a space
in an interpolated path, but during approval discovery a matching quote
followed by whitespace in the value could close the target token. With `name: authors' notes` and an
existing `notes/authors' notes.md`, the target
`'./notes/{{ name }}.md'` failed with `directive/malformed`; its unquoted and
whole-expression controls succeeded. Direct reached composition and reference
validation preserved the value; discovery's ordinary body rewrite did not.

Verified using the public `Markdown::compose_preflight` result over the
existing guarded-inclusion temporary-file fixtures and direct shipped
`md compose --output json` runs on Linux. The file and code commands exited
1 for the quoted mixed template and 0 for both controls. The statement is
qualified in place; the implementation defect and its complete sibling
sweep are recorded in [Review 3](./review-3.md), finding R3-F1.

## Review 4 record correction — 2026-12-12

The preceding correction described the quoted-template failure in the
present tense after its repair had landed. It now describes the behavior
before that repair. Quoted mixed targets now pass through the complete-target
encoder: `name: authors' notes` with `'./notes/{{ name }}.md'` successfully
includes the existing file, directly and through a wrapper child.

Verified on Linux with the shipped CLI process test
`compose_transclusion::compose_a_quoted_template_whose_value_holds_its_quote`
(exit 0 and the expected child text in both documents), all 42
`guarded_inclusion::quoted_name_*` discovery cases, and the quoted-target
composition and reference tests. The omitted-prefix malformed-data CLI test
also exits 1 with `data/malformed`, directly and through a wrapper; both
Review 3 findings are verified fixed in [Review 4](./review-4.md).
