---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/features/2026-11-26-list-documents/spec.md
plan: darkmatter/features/2026-11-26-list-documents/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
    - darkmatter/dmls/tests/l1/claudine_host.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/current_members.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/bundle.rs
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/mod.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/tests/host_fixtures/mod.rs
    - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
    - darkmatter/lib/tests/l1/host_registration_snapshot.rs
    - darkmatter/lib/tests/l1/list_error_catalog.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/registered_list_kinds.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/schemas/darkmatter-host.yaml
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/tests/l1/list_rendering_envelope.rs
    - simplified-schema/lib/tests/l1/main.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/tests/l1/host_publication.rs
docs_updated_during_phase_1:
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/loading-data.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/lifecycle.md
    - .claude/skills/simplified-schema/schema-documents.md
source_files_during_phase_2:
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/sequence/normalize.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/mod.rs
    - darkmatter/lib/src/markdown/schemas/embedded.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - simplified-schema/lib/src/resolve/buffers.rs
    - simplified-schema/lib/src/resolve/select.rs
    - simplified-schema/lib/src/yaml_documents/mod.rs
    - simplified-schema/lib/src/yaml_documents/registry.rs
    - simplified-schema/lib/tests/l1/schema_file_selection.rs
    - darkmatter/lib/src/markdown/lists/authority.rs
    - darkmatter/lib/src/markdown/lists/declaration.rs
    - darkmatter/lib/src/markdown/lists/ids.rs
    - darkmatter/lib/src/markdown/lists/policy.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/lists/tests.rs
    - darkmatter/lib/tests/l1/list_rendering.rs
    - darkmatter/schemas/list.yaml
docs_updated_during_phase_2:
    - darkmatter/docs/topics/schemas/schema-discovery.md
    - darkmatter/docs/topics/schemas/authoring-schemas.md
    - darkmatter/docs/topics/schemas/definition.md
    - simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/simplified-schema/schema-documents.md
packages:
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - simplified-schema
    - claudine
    - claudine-cli
    - biscuit-tui
    - biscuit-terminal
decisions-for-review:
    - |-
        Format 4 `list-rendering` is validated in the shared member admission (`simplified_schema::member_envelope`, format-aware `admit_member_in`/`admit_member_text_in`) and the member is prepared with a set-aside admission (`parse_standalone_schema_document_setting_aside`) instead of adding `list-rendering` to `simplified-schema/schemas/yaml-schema.yaml`. Alternative: declare the key in the `yaml-schema` definition, which would let an ordinary schema-root YAML kind carry list metadata too (the spec reserves it to registrations) and would need a format gate inside the definition. If reversed: add the key to the definition, drop `Admission::SettingAside` and `admit_recognized_setting_aside`, and keep the format check in `admit_kind`.
    - |-
        The format-less `admit_member`/`admit_member_text` keep format 3 behavior (refusing `list-rendering`), so Claudine's `build.rs` (which `#[path]`-includes the module) is unchanged. Alternative: require every caller to pass a format. If reversed: delete the format-less entry points and pass the manifest format from Claudine's build.
    - |-
        `HOST_MANIFEST_FORMAT_VERSION` is now 4 (the newest) and the new `HOST_MANIFEST_FORMAT_VERSIONS = [3, 4]` is the admitted set; `ManifestV3` became `ManifestCurrent` with a real `format_version` field. Claudine still publishes format 3 (a literal in its publisher); moving it to 4 is Phase 4's embedded-bundle work. If reversed (keep the constant at 3): readers already use the set, so only documentation and the constant change.
    - |-
        The bundle revision includes the admitted format, so republishing the same members as format 4 changes the revision (and every cache keyed on it). Alternative: leave the revision format-blind, which would let a format 3 and a format 4 snapshot of identical bytes share cached list metadata that only one of them admits. If reversed: drop the format from the revision input in `bundle.rs`.
    - |-
        The rows-property list check runs on the lowered JSON Schema (`properties`, `allOf`/`anyOf`/`oneOf`, local `#/$defs/` refs): a union with any array arm counts as a list declaration. Alternative: inspect the SimplifiedSchema AST, which would need a second walker over spreads and named types. If reversed: replace `property_schemas`/`admits_array`/`local_target` in `registration.rs` with an AST check.
    - |-
        A refusal of `list-rendering` or a field below it is located at the value, as every member field refusal already is (missing fields at the mapping that lacks them, via `MemberRefusal.below` + `absent`). Alternative: locate at the key. If reversed: change `member_kind`'s use of `locate::field` and the expectations in `registered_list_kinds.rs`.
    - |-
        `RegisteredHosts` exposes `list_kind(&RegisteredSource)` and `list_kind_names()`; a caller pairs it with `YamlContract::registered()`, so a higher-tier (schema-root) definition of the same kind shadows the registered list. No `list_kind_of(kind)` lookup by name exists, because a name alone ignores shadowing. If reversed: add a by-name lookup and document that it ignores tiers.
    - |-
        `dm.list.*` detail fields per code: root, declaration, and template-shell codes carry `source, property, key, reason`; row codes (`invalid_row`, `invalid_name`, `reserved_field`, `state`, `template_expression`) add `row, id`; `requirement` carries `document` instead of row fields; `cycle` carries `key, trail`, and `depth` adds `limit`. `reason` uses one closed vocabulary (`missing`, `null`, `wrong_type`, `blank`, `unknown_key`, `reserved`, `generated`, `execution_only`, `unresolved`, `invalid`). Every declared field is always present in `err.detail`, `null` when unknown, `trail` `[]` when empty. Phases 2–5 may need to add a field; doing so is additive (add it to `ListErrorCode::detail` and `ListError::detail`, and update `list_error_catalog.rs` and the `loading-data.md` table).
    - |-
        Every list code has category `dm.list`, disposition `correctable`, origin `author`, severity `error`; `is_recoverable()` (for Claudine's row skipping later) is true for `invalid_row`, `invalid_name`, `state`, and `reserved_field` only when a row is known. All 11 codes are in `COMPOSE_DIAGNOSTIC_CODES` described as "(always an error)" so `--deny` accepts them but cannot change them. If reversed (make some list codes warnings): change their policy entries and severity together.
    - |-
        `MdDiagnostics::snapshot_for_code` for a list code returns every detail field `null`, `property` included (the typed `ListError` defaults `property` to `""`, the document root, but a bare code has no pointer). If reversed: project `""` there and update `list_error_catalog.rs`.
    - |-
        Fixed in passing (pre-existing on HEAD, not caused by this phase): commit `999864b65` taught the parser `$description`, so `claudine/docs/schemas/action.yaml` now parses and `shipped_schema_artifacts_parse_passively` failed. Added `Class::Unresolved { error }` to `shipped_schema_corpus.rs` (the header is rejected, bodies parse, and the inline `$schema` names an undeclared type) and the `EnvelopeRejected` assertion now accepts jsonschema's plural "were unexpected". Alternative: fix the Claudine draft (it lists its types under `library:`), which is a Claudine design question. If the draft is fixed: the test says "now resolves; reclassify it", and the exception can be removed.
    - |-
        Host functions are allowed in list templates because a host function is pure by contract. Only Darkmatter's own effectful built-ins (the ones a schema slot also refuses) are rejected, and they are rejected before their arguments are evaluated. Alternative: refuse every host function in a template. If reversed: extend `admit_list_call` in `compose/expression/mod.rs` to refuse host calls while a list is rendering.
    - |-
        A template default whose expression does not parse is reported as `dm.list.invalid_declaration` (reason `invalid`) at `/template/<key>`, not as `dm.list.template_expression`. The template is wrong as written and no row is involved. `template_expression` is kept for an expression that parses but fails while a particular row is being rendered. If reversed: map parse failures in `PreparedList::prepare` to `TemplateExpression`.
    - |-
        Rows fail in stages. First every row is checked for shape, name and template defaults; then IDs are given out; then every row is checked against `$state`. A strict render reports the first failure in that order, so a shape error in row 5 is reported ahead of a `$state` error in row 1. An ID depends on earlier allocated IDs, while `count` and `is_last` require the complete staged row count. The renderer allocates metadata after staging, then checks `$state` per row.
    - |-
        When the list declares the missing requirement key inline in `$schema`, the error points at `/$schema/<key>`; when the requirement comes from a referenced file, it points at `/$schema`. If reversed: always point at `/$schema`.
    - |-
        A `$state` or `$schema` reference is resolved relative to the list file, and a bare name is not searched in the schema roots. This matches what Claudine does for its sequences today. Alternative: also search the schema roots, which would let a list name a shared schema with a bare name. If reversed: add `with_schema_root_lookup()` to the schema preparation in `render.rs`.
    - |-
        Slot templates (`{{ … }}`) inside `$state` and list requirements resolve through the active enclosing slot session, otherwise the request's session, otherwise a non-asking session for the caller's context. Pure slots resolve in ordinary composition; ungranted reads retain their slot refusal, and a dry run defers them. Review 1's repair connected the request session through Darkmatter and Claudine; this is no longer deferred work.
    - |-
        The list's derived context uses the request's source-admission memo. References written by a list in another checkout resolve in that checkout; explicit relative references resolve beside the list, and the launch scope and caller's read authority are preserved. Review 1's repair replaced the directory-only derivation.
    - |-
        Phase 6 added `dasherize` as a pure expression function using the shared list ID token rule. It is not an alias for `kebab_case`: `dasherize('iTerm2')` returns `iterm2`, while `kebab_case('iTerm2')` returns `i-term2`. The roster and fleet retain their authored `dasherize` calls.
    - |-
        The built-in `list` kind definition (`darkmatter/schemas/list.yaml`) declares `list` as an array of anything; rows are checked by the renderer, not by the definition. It types `template` and `metadata` as plain objects, and `$state` and `$schema` as plain `schema`, so the definition cannot express that `$schema` must not be a union or null; the renderer checks that. It is kept out of the shipped schema namespace, so no `Name@darkmatter:list` exists, and the preparation revision was not bumped. If reversed: tighten the definition when Simplified Schema can say "not a union", or add the file to `SHIPPED`.
    - |-
        `ListError` now stores its fields in a box, so that results carrying it stay small (a clippy rule). As a side effect, some of its builder methods and getters are no longer `const`. This is internal and changes no behavior.
    - |-
        Cycle and depth errors fill `key` with the innermost template field whose `load_data` call attempted the recursive render. They retain the resolved source trail and point to that template. Each list costs one iteration visit when it is prepared and one per row.
    - |-
        Fixed in passing: the probe guard broke the `--no-default-features` build of simplified-schema, because the `buffers` import in `select.rs` was gated on the `file` feature. The import is now unconditional; `buffers` itself was never gated.
    - |-
        In `load_data`, the template's outer values come from the evaluator's own lookup, which is passed only to `load_data` through a new `call_function_with_caller` dispatch path; every other function keeps the plain path. The alternative was a thread-local holding the current lookup, which would need `unsafe` or a materialized copy of every caller value. If reversed: replace `call_function_with_caller`/`load_data_with_caller` with that mechanism; the list code is unaffected.
    - |-
        The calling document's isolated keys are worked out lazily (`IsolatedKeys`, created right after schema preparation and computed when the first list is read), from the frontmatter as it stood at that moment. A list read during frontmatter interpolation therefore sees the set from the authored `$schema`, before interpolation. The alternative was to compute the set eagerly. That would resolve the document schema again for every document, even one that never reads a list, and would freeze the set before interpolation for transclusion as well. If reversed: set `options.list_isolated_keys` from `isolated_keys_for` at the body stage, and accept the baseline set for frontmatter-time reads.
    - |-
        Registered list-kind lookup uses the same precedence for ordinary, schema-slot, and editor reads. Schema-root discovery passes through the caller's gate, and the roots, definitions, and import probes consulted are recorded in the read set and editor observations. An ungranted definition refuses a slot read or leaves editor observation pending instead of selecting from incomplete definitions. Review 1's repair replaced the restricted lookup and missing observation accounting.
    - |-
        If kind selection fails for a registered candidate kind (two claims, or an unreadable schema root), the read fails as `dm.list.invalid_root` at `/kind`, carrying the selection error as its cause. It does not fall back to returning the data as written. The alternative was to treat the file as ordinary data, which would hide a registration conflict. If reversed: return `Ok(None)` from the `select_with_registered` error branch in `recognized_list`.
    - |-
        A list failure's diagnostic record uses the authored YAML position map when the source text proves a position. An invalid declaration inside a referenced schema is located in that schema at its provable field and position; the list's authored reference is a related location. A missing schema target stays located at the list's reference. Review 1's repair added positions and reference provenance to `ListError`; no unproven line or column is invented. The row number goes into a `notes` entry (`row N of the list`), and `err.detail.row` carries it for lifecycle handlers.
    - |-
        When a template's nested list read fails with a cycle or depth error, the error is passed on whole rather than wrapped in `dm.list.template_expression`. The innermost list whose template made the read sets `source` to itself, `property` to `/template/<key>`, and `key`; the trail still ends at the file that was attempted. The alternative was to keep `source` as the attempted file. If reversed: drop the `with_source`/`at` stamping in `render.rs::stage`.
    - |-
        In a dry run, a template expression that defers makes the whole `load_data` call defer (`ExpressionError::Unavailable`, which `try` does not recover). Before, the row kept the template text as its value. The session now records two deferrals: the template expression and the outer call. The alternative is to suppress the inner one. If reversed: change `PreparedList::evaluate`.
    - |-
        `md schema validate` and DMLS report list structural findings in a new `YamlValidation::list_findings` field. Any finding makes the report invalid. A generic schema problem is dropped only when every pointer it covers also has a list finding. In the CLI JSON output, findings are added to the existing `problems` array with new `code` and `detail` fields, and `kind` maps missing to `missing`, null or wrong type to `type`, and anything else to `invalid`. The alternative was a separate `list_problems` array, which older readers of `problems` would not see. If reversed: change `cli/src/commands/schema/validate.rs` and `cli/schemas/output/schema-validate.yaml`.
    - |-
        The editor's YAML diagnostics place a list finding at the key for an unknown or reserved key, at the mapping that lacks a missing value, and at the value otherwise (an empty `$state: []` is located at the value). This matches how schema problems are located.
    - |-
        Claudine publishes two registration formats. `claudine registrations publish` explicitly installs format 4 with list metadata. Setup and automatic repair retain an admitted installed format, or use format 3 for a fresh or repairable older installation. They refuse an unsupported newer-format Claudine manifest and preserve its manifest and members; setup also leaves configuration unwritten. Doctor reports that refusal as requiring manual action. Review 1's repair removed automatic replacement of future-format registrations. In-process selection uses format 4.
    - |-
        The generated reserved template keys for Claudine's `sequence` list kind are `group, loop, $state, template, default-values, $schema`: the plan's declaration keys plus `$schema`, and also `group` and `loop`, because Claudine already refused those two as template keys. Alternative: the plan's list only, which would let a template inject a `group:` or `loop:` default. If reversed: edit `published.rs::sequence_list_rendering()` and its unit test.
    - |-
        Darkmatter whole-YAML validation now keeps a schema `RemovedKey` problem (with its replacement hint) over a list `Reserved` finding for the same key, because Claudine's registered `sequence` kind reserves its retired task keys (`setup`, `teardown`, ...) and the reserved finding was hiding the removal advice in `md schema validate`, DMLS, and Claudine's dry run. Every other list finding still replaces the schema problem at its pointer. Alternative: drop retired keys from the registered `reserved-keys`, which the plan's Rule 11 requires. If reversed: remove the precedence branch in `yaml_documents/mod.rs` and the test `a_removed_key_the_list_kind_also_reserves_keeps_its_removal`.
    - |-
        Running a `kind: list` file directly (`claudine sequence roster.yaml`) is not a route: it reports the list's structural findings, and a valid list gets the existing 'does not define a `sequence`' error (the dry run agrees, through `sequence/mod.rs::direct_list_findings`). Alternative: run the rows as steps. The follow-up feature `2026-11-26-markdown-sequence-states` owns `composition.list_not_runnable`, which would replace the generic hint.
    - |-
        A list failure inside Claudine is one new variant, `CompositionError::SequenceList`, whose `code()` is the list's own `dm.list.*` code, located at the list file and the property from its pointer; lifecycle snapshots select the list error ahead of a generic wrapper, and `ClaudineDiagnostics::snapshot_for_code` answers `dm.list.*`. No `composition.*` wrapper code was added. Alternative: a wrapper code such as `composition.sequence_list` with the list error as its cause. If reversed: add the code to Claudine's catalog and change `error/mod.rs` and `diagnostics/snapshot.rs`.
    - |-
        Claudine-authored formal lists use mixed codes. Claudine's own checks of each authored row (null or wrong-type row, wrong-type or missing name, reserved and retired keys, reserved template keys) keep their Claudine codes and run over the whole list before any template; what only the shared renderer judges uses `dm.list.*`: a finished-row `$state` failure (`composition.failed` before, now `dm.list.state`), an unresolvable `$state` (`dm.list.invalid_declaration`), a template expression failure (`dm.list.template_expression`), a blank name (accepted before when no template, now `dm.list.invalid_name`), and `$( ... )` in a template (`dm.list.template_shell`). Alternative: map every row failure to `dm.list.*`, which would drop Claudine's retired-key remedies that the plan says to preserve. If reversed: change `formal.rs::authored_row_refusal` and the affected tests.
    - |-
        On every Claudine route the keys hidden from a list template are the ones the declaring document's own schema isolates (the same rule a `kind: list` file follows, so moving a list into a file changes nothing). Alternative: hide isolated keys only from caller inputs. If reversed: edit `formal.rs::isolated_keys` and the isolated-key test in `formal/tests.rs`.
    - |-
        In Claudine's dry run (recovering render), a row that fails `$state` still counts toward the kept rows' `index`/`count`, while structurally invalid rows do not (kept rows show as 1, 3, 4 of 4), following the plan's 'compact numbering of structurally valid rows before pruning state failures'. Alternative: renumber after pruning. If reversed: change `render_recovering` numbering in Darkmatter `lists/render.rs` and the recovery tests.
    - |-
        An effectful function call in a formal `template:` is now refused as an error in Claudine's dry run (it reported 'not checked' before), because list templates refuse effectful built-ins before their arguments run. If reversed: special-case the dry run, which would let a template that the run refuses pass the check.
    - |-
        Claudine's `$state` for a formal list is prepared again on every render instead of being cached in the bounded unchanged-owner preflight cache the plan mentions. Alternative: cache prepared contracts keyed in `NestedSources` with dependency checks. If reversed: add that cache key; behavior is unchanged, only work.
    - |-
        The caller's file origins (what a caller typed for a `file(...)` value) reach list templates through a new Darkmatter `ComposeReport::caller_file_origins` field, carried by Claudine's `OwnerValues` and a default `DocumentFrontmatter::caller_file_origins()` method, and installed with `ResolutionContext::with_caller_file_origins`. Reads already resolved to the caller's file; the origins fix error messages to name the value as written. Alternative: recompute the origins in Claudine from `CallerInputLayers`, duplicating Darkmatter's caller-file resolution. If reversed: drop the report field and recompute in `formal.rs`/`source.rs`.
    - |-
        The plan asked to exercise `dm.list.requirement` in a lifecycle `failure` handler. A list renders during launch preflight, before any task starts, so its failure reaches `blocked` (and `finalize`), never `failure`. The CLI test asserts the code and detail in the root `blocked` handler, and the Claudine docs and caller skill examples now use `blocked:`. Alternative: render lists after launch so `failure` sees them, which would lose the pre-launch check. If reversed: move list rendering after launch and update the docs and `sequence_list_parity.rs`.
    - |-
        `biscuit-tui/docs/style-guide/style-guide.yaml` listed its `agent` default before a `model` default that reads `agent`; under ordered defaults rows without an agent rendered `model: ''`. The two defaults were swapped so the file renders what it did before. Alternative: leave it and accept the changed result. If reversed: swap them back.
    - |-
        In the editor, a `load_data` read of a recognized list stops pending (new `PendingReason::ListRows`) right after its declaration is read and parsed, so the whole property holding the call shows no value and gets no schema verdict, and the call is typed only by the declaration. The plan asked to suppress observed-value typing for such calls and their direct result properties; it did not say whether the rest of the property's expression should still be evaluated. Alternative: return a placeholder value (for example an empty array) and keep evaluating, which would let other parts of the property be observed but would publish a value the list never produced. If reversed: replace the pending return in `data/load.rs` with a placeholder and drop `ListRows` handling.
    - |-
        Declaration typing is conservative: every field an inline `$state` declares is `unknown` and may be absent, even a field declared `string`, because `$state` validates a coerced copy and a row may write `"3"` for a number. Only `name` and the five generated fields get fixed types. Alternative: give a `$state` field its declared type when no conversion could change the raw type (for example `string` or a literal), which types more but needs the conversion engine's rules in the projection. If reversed: extend `lists/shape.rs::state_arms` to carry each field's definition and map it through the coercion facts.
    - |-
        A row type is closed only when its `$state` arm is an inline mapping with `$constraints: { closed: true }` and no pattern key or `$extends`/spread. A template key or execution key not declared in that closed state is still offered as a member (so it never gets a false undeclared-member warning, although such a row would fail `$state` at render). Alternative: treat a closed state as authoritative and drop template keys it does not declare. If reversed: filter `base` fields by the arm's declared keys in `row_shape`.
    - |-
        DMLS knows Darkmatter's shared `dm.list.*` codes in every lifecycle stack. On a host with an open code set (`md`, or a registered host that publishes no codes) only an unknown literal starting with `dm.list.` is flagged; other codes stay open text. Where no guard proves a code, `err.detail.` completion offers the union of the shared list detail fields on every host, Claudine included. For a code both the host artifact and the shared catalog define, the shared (typed) definition wins. Alternatives: offer nothing without a proof (the previous behavior), or let the host's entry win. If reversed: `dmls/src/overlay/error_codes.rs::KnownCodes` (`for_host`, `shared_fields`) and `providers/frontmatter.rs::detail_field_completions`.
    - |-
        DMLS's slot worker session now carries the document's registered hosts (`SlotSession::with_registered_hosts`), so a registered list kind is recognized not only by the property observation but also by a schema-slot template that reads it, matching what composition does. Alternative: give the registered hosts only to the observation. If reversed: pass the hosts to the observation request instead of the session in `dmls/src/slot_jobs.rs::run_job`.
    - |-
        Added a `dasherize(text)` expression function (the list ID rule without the collision suffix, backed by `markdown::lists::dasherize`). The plan said to leave the roster `biscuit-terminal/docs/terminal-apps.yaml` unchanged and assumed its `slug: "{{dasherize(name)}}"` template renders, but no such function existed, so the unchanged roster could not render and the ConEmu document could not compose with it (and the terminal fleet failed the same way). Alternatives: change the roster to `kebab_case(name)` (breaks Rule 18, and `kebab_case` splits `iTerm2` into `i-term2`, so file names would differ from the IDs); or leave the roster broken and test with a substituted template (the ConEmu document would still fail). If reversed: remove the binding in `expression/functions/strings.rs`, its unit test, and the `functions.yaml` entry, rerun `just shipped-schemas` and `just regen-expr-doc`, and edit the roster.
    - |-
        Claudine compositions now render list kinds through a new, narrow `ComposeOptions::with_list_hosts` (list kinds only), set in `claudine::composition::compose_options_with_context` from Claudine's compiled format 4 registration. Before this, a Claudine run read a `kind: sequence` file through `load_data` as its raw mapping, so the ConEmu document failed under Claudine itself. Alternative: attach `with_registered_hosts` instead, which also selects a host and layers its schema for Claudine options that carry no host globals (the pre-spawn sequence pass, the wrap overlay, and the system prompt), a wider behavior change. Another alternative: use the installed registration instead of the compiled one, which would make Claudine's own runs depend on what `claudine registrations publish` installed. If reversed: drop `list_hosts` from `ComposeOptions` (field, setter, `list_authority`, and two identity encodings) and the one line in `compose_options_with_context`.
    - |-
        The ConEmu `apps` declaration keeps `name`, `url`, and `os` typed and adds a `<string>: unknown` catch-all. SimplifiedSchema inline objects are closed, and rendered roster rows also carry the template keys (`intro`, `slug`, `file`) and the generated keys (`id`, `index`, `count`, `is_first`, `is_last`), which a closed type rejects (verified). Alternatives: declare every rendered key explicitly (it drifts whenever the roster's template changes); or use plain `object[]` (loses the field types). If reversed: edit the one `$schema` line in the ConEmu document.
source_files_during_phase_3:
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/expression/data/error.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/data/locate.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/trace.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/lists/authority.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/mod.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/tests/l1/list_data.rs
    - darkmatter/lib/tests/l1/list_yaml_validation.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/tests/l1/yaml_document_editor.rs
    - schemas/kind.yaml
docs_updated_during_phase_3:
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - docs/kind-documents.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/SKILL.md
source_files_during_phase_4:
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/tests/schema.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/lists/tests.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/tests/l1/list_yaml_validation.rs
    - claudine/cli/src/commands/registrations.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_source_effects.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/render/sequence.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/registration.rs
    - claudine/lib/src/composition/registration/formats.rs
    - claudine/lib/src/composition/registration/published.rs
    - claudine/lib/src/composition/registration/repair.rs
    - claudine/lib/src/composition/registration/repair_tests.rs
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/declarations.rs
    - claudine/lib/src/composition/sequence/declarations/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/formal/tests.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/normalize.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/config/setup.rs
    - claudine/lib/src/diagnostics/snapshot.rs
    - claudine/lib/src/doctor/registration.rs
    - claudine/lib/src/doctor/registration_tests.rs
    - claudine/lib/src/test_support.rs
    - claudine/lib/tests/l1/claudine_trigger_selection_parity.rs
    - claudine/lib/tests/l1/list_sequence_routes.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/registration_formats.rs
    - claudine/lib/tests/l1/sequence_list_parity.rs
    - claudine/registration/composition.yaml
    - claudine/registration/inline-composition.yaml
    - claudine/registration/sequence-document.yaml
docs_updated_during_phase_4:
    - claudine/README.md
    - claudine/docs/cli/doctor.md
    - claudine/docs/cli/registrations.md
    - claudine/docs/cli/setup.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/config.md
    - claudine/docs/use-skills/use-claudine/library.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/loading-data.md
    - biscuit-tui/docs/style-guide/style-guide.yaml
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/architecture.md
    - .claude/skills/claudine/module-map.md
    - .claude/skills/darkmatter/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/config.md
    - claudine/docs/use-skills/use-claudine/library.md
    - claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_5:
    - darkmatter/lib/src/markdown/lists/shape.rs
    - darkmatter/lib/src/markdown/lists/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/iterable.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/markdown/schemas/slots/observe.rs
    - darkmatter/lib/src/markdown/schemas/slots/observe_tests.rs
    - darkmatter/lib/tests/l1/list_row_shapes.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/tests/l1/typed_list_editor.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/yaml_document_editor.rs
docs_updated_during_phase_5:
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/use-skills/use-dmls/features.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/dmls.md
    - darkmatter/docs/use-skills/use-dmls/features.md
source_files_during_phase_6:
    - biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md
    - claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/tests/l1/conemu_roster.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/registration_formats.rs
    - claudine/registration/action.yaml
    - claudine/registration/lifecycle-events.yaml
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/strings.rs
    - darkmatter/lib/src/markdown/lists/authority.rs
    - darkmatter/lib/src/markdown/lists/mod.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/l1/function_binding_registry.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/registered_list_kinds.rs
    - darkmatter/schemas/partials/functions.yaml
    - darkmatter/schemas/partials/lifecycle.yaml
    - darkmatter/schemas/partials/md-lifecycle.yaml
docs_updated_during_phase_6:
    - claudine/README.md
    - claudine/docs/cli/registrations.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/README.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/functions/load-data.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/dmls.md
    - darkmatter/docs/topics/frontmatter-recursion.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/use-skills/use-darkmatter/SKILL.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-dmls/SKILL.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - simplified-schema/docs/topics/language/types.md
docs_created_during_phase_6:
    - darkmatter/docs/topics/list-documents.md
skills_files_updated_during_phase_6:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/simplified-schema/SKILL.md
source-code:
    - biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md
    - claudine/cli/src/commands/registrations.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - claudine/cli/tests/l1/dry_run_source_effects.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/registrations_command.rs
    - claudine/cli/tests/l1/sequence_frozen_graph.rs
    - claudine/cli/tests/l1/sequence_list_parity.rs
    - claudine/cli/tests/l1/sequence_sources_cli.rs
    - claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/coordinator/tests.rs
    - claudine/lib/src/composition/error/mod.rs
    - claudine/lib/src/composition/error/render/mod.rs
    - claudine/lib/src/composition/error/render/sequence.rs
    - claudine/lib/src/composition/mod.rs
    - claudine/lib/src/composition/prepare.rs
    - claudine/lib/src/composition/registration.rs
    - claudine/lib/src/composition/registration/formats.rs
    - claudine/lib/src/composition/registration/published.rs
    - claudine/lib/src/composition/registration/repair.rs
    - claudine/lib/src/composition/registration/repair_tests.rs
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/src/composition/schema/mod.rs
    - claudine/lib/src/composition/select/tests.rs
    - claudine/lib/src/composition/sequence/declarations.rs
    - claudine/lib/src/composition/sequence/declarations/tests.rs
    - claudine/lib/src/composition/sequence/document.rs
    - claudine/lib/src/composition/sequence/document/tests.rs
    - claudine/lib/src/composition/sequence/expr.rs
    - claudine/lib/src/composition/sequence/formal.rs
    - claudine/lib/src/composition/sequence/formal/tests.rs
    - claudine/lib/src/composition/sequence/mod.rs
    - claudine/lib/src/composition/sequence/normalize.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/inputs.rs
    - claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scoped_graph.rs
    - claudine/lib/src/composition/sequence/source.rs
    - claudine/lib/src/composition/sequence/tests.rs
    - claudine/lib/src/composition/types.rs
    - claudine/lib/src/config/setup.rs
    - claudine/lib/src/diagnostics/snapshot.rs
    - claudine/lib/src/doctor/registration.rs
    - claudine/lib/src/doctor/registration_tests.rs
    - claudine/lib/src/test_support.rs
    - claudine/lib/tests/l1/claudine_trigger_selection_parity.rs
    - claudine/lib/tests/l1/conemu_roster.rs
    - claudine/lib/tests/l1/host_publication.rs
    - claudine/lib/tests/l1/list_sequence_routes.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/lib/tests/l1/registration_formats.rs
    - claudine/lib/tests/l1/sequence_list_parity.rs
    - claudine/registration/action.yaml
    - claudine/registration/composition.yaml
    - claudine/registration/inline-composition.yaml
    - claudine/registration/lifecycle-events.yaml
    - claudine/registration/sequence-document.yaml
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/src/commands/compose/lifecycle.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
    - darkmatter/cli/tests/l1/list_data.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/diagnostics/call_check.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/src/overlay/error_codes.rs
    - darkmatter/dmls/src/overlay/event_views.rs
    - darkmatter/dmls/src/providers/dsl.rs
    - darkmatter/dmls/src/providers/frontmatter.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
    - darkmatter/dmls/tests/l1/claudine_host.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/dmls/tests/l1/current_members.rs
    - darkmatter/dmls/tests/l1/lifecycle_list_errors.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/typed_list_editor.rs
    - darkmatter/dmls/tests/l1/yaml_document_editor.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/bundle.rs
    - darkmatter/lib/src/config/registration/manifest.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/lifecycle/md_host.rs
    - darkmatter/lib/src/markdown/compose/call_precheck.rs
    - darkmatter/lib/src/markdown/compose/context/options.rs
    - darkmatter/lib/src/markdown/compose/context/report.rs
    - darkmatter/lib/src/markdown/compose/expression/call_check.rs
    - darkmatter/lib/src/markdown/compose/expression/data/error.rs
    - darkmatter/lib/src/markdown/compose/expression/data/load.rs
    - darkmatter/lib/src/markdown/compose/expression/data/locate.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/strings.rs
    - darkmatter/lib/src/markdown/compose/expression/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/iterable.rs
    - darkmatter/lib/src/markdown/compose/expression/scope/projection.rs
    - darkmatter/lib/src/markdown/compose/expression/trace.rs
    - darkmatter/lib/src/markdown/compose/pipeline/mod.rs
    - darkmatter/lib/src/markdown/compose/policy.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics.rs
    - darkmatter/lib/src/markdown/compose/schema_validation.rs
    - darkmatter/lib/src/markdown/compose/tests/lookup_parity.rs
    - darkmatter/lib/src/markdown/compose/tests/schema.rs
    - darkmatter/lib/src/markdown/lists/authority.rs
    - darkmatter/lib/src/markdown/lists/declaration.rs
    - darkmatter/lib/src/markdown/lists/error.rs
    - darkmatter/lib/src/markdown/lists/ids.rs
    - darkmatter/lib/src/markdown/lists/mod.rs
    - darkmatter/lib/src/markdown/lists/policy.rs
    - darkmatter/lib/src/markdown/lists/render.rs
    - darkmatter/lib/src/markdown/lists/shape.rs
    - darkmatter/lib/src/markdown/lists/tests.rs
    - darkmatter/lib/src/markdown/mod.rs
    - darkmatter/lib/src/markdown/schemas/embedded.rs
    - darkmatter/lib/src/markdown/schemas/shipped.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/observe.rs
    - darkmatter/lib/src/markdown/schemas/slots/observe_tests.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/host_fixtures/mod.rs
    - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
    - darkmatter/lib/tests/l1/function_binding_registry.rs
    - darkmatter/lib/tests/l1/host_registration_snapshot.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/list_data.rs
    - darkmatter/lib/tests/l1/list_error_catalog.rs
    - darkmatter/lib/tests/l1/list_rendering.rs
    - darkmatter/lib/tests/l1/list_row_shapes.rs
    - darkmatter/lib/tests/l1/list_yaml_validation.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/registered_list_kinds.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - darkmatter/schemas/darkmatter-host.yaml
    - darkmatter/schemas/list.yaml
    - darkmatter/schemas/partials/functions.yaml
    - darkmatter/schemas/partials/lifecycle.yaml
    - darkmatter/schemas/partials/md-lifecycle.yaml
    - schemas/kind.yaml
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve/buffers.rs
    - simplified-schema/lib/src/resolve/select.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/yaml_documents/mod.rs
    - simplified-schema/lib/src/yaml_documents/registry.rs
    - simplified-schema/lib/tests/l1/list_rendering_envelope.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/schema_file_selection.rs
documentation:
    - biscuit-tui/docs/style-guide/style-guide.yaml
    - claudine/README.md
    - claudine/docs/cli/doctor.md
    - claudine/docs/cli/registrations.md
    - claudine/docs/cli/setup.md
    - claudine/docs/topics/composition.md
    - claudine/docs/topics/configuration.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - claudine/docs/use-skills/use-claudine/composition.md
    - claudine/docs/use-skills/use-claudine/config.md
    - claudine/docs/use-skills/use-claudine/library.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - darkmatter/README.md
    - darkmatter/dmls/docs/diagnostics.md
    - darkmatter/docs/cli/compose.md
    - darkmatter/docs/cli/data-contracts.md
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/functions/load-data.md
    - darkmatter/docs/lsp/features.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/dmls.md
    - darkmatter/docs/topics/frontmatter-recursion.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/lifecycle/error-handling.md
    - darkmatter/docs/topics/lifecycle/host-artifact.md
    - darkmatter/docs/topics/list-documents.md
    - darkmatter/docs/topics/loading-data.md
    - darkmatter/docs/topics/schemas/authoring-schemas.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/dmls-schema-support.md
    - darkmatter/docs/topics/schemas/schema-discovery.md
    - darkmatter/docs/use-skills/use-darkmatter/SKILL.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-darkmatter/cli.md
    - darkmatter/docs/use-skills/use-dmls/SKILL.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
    - docs/kind-documents.md
    - simplified-schema/docs/topics/language/schema-documents.md
    - simplified-schema/docs/topics/language/types.md
completed-phase: 6
implemented: true
---

# Implementation Log for 2026-11-26-list-documents (6 phases)

## Phase 1

### Scope

Wave 1 ("Version registrations", "Register list codes") and the foundation
checkpoint ("Verify foundations"). Both Wave 1 tasks were done in this session
directly (not by subagents) so the two would not race on one Cargo target.

### What was built

- **Format 3 and 4 registrations.** `manifest::read`, `bundle::attempt`
  (shared by installed, embedded, and `verify_read`), `admit_manifest`, and
  `admit_installed_manifest` admit 3 and 4; 2 stays cleanup-only; 1 and 5+ are
  `unsupported`. `VerifiedSnapshot::format_version()` carries the admitted
  format into member admission and the revision. The shipped manifest schema
  (`darkmatter/schemas/darkmatter-host.yaml`) accepts `literal(3) | literal(4)`.
- **`list-rendering` (Rule 10).** Shape, unknown fields, nonblank unique key
  lists, execution-only ⊆ reserved, execution ∩ reserved = ∅, format gate,
  and yaml-schema-only are judged by the shared member envelope
  (`simplified-schema`). The checks that need the prepared schema (exactly one
  claimed kind; `rows-property` declared with a list arm) run in
  `config::registration::member_kind`. Loaded lists are indexed on the profile
  and in `RegisteredHosts`.
- **`dm.list.*` catalog.** `markdown/lists/error.rs` (11 codes, typed detail,
  `ListError`), projected by `MdDiagnostics` into the lifecycle `err`
  envelope; the CLI's failure event keeps the whole error chain; the codes are
  in `COMPOSE_DIAGNOSTIC_CODES`.
- **Docs.** `host-registration.md` gains "Format 4: list kinds" and the 3/4
  wording throughout; `loading-data.md` gains "List errors" (code/detail table
  and a `failed:` handler example). Both mark the not-yet-built readers as
  **Planned**.

### Requirement → test mapping

| Requirement | Tests |
| --- | --- |
| formats 3 and 4 load the same members, each recording its format | `host_registration_snapshot::formats_3_and_4_load_the_same_members_and_record_their_own_format` |
| 1, 2, 5 unsupported; wrong-typed versions refused; admission parity | `host_registration_snapshot` (unsupported loop `[1,2,5]`, `"3"`/`3.0`/`4.0`/`null`/`"4"`, `admission_refuses_what_the_verifying_reader_refuses`) |
| v2 stays cleanup-only | existing `admit_manifest` cleanup tests (unchanged, pass) |
| `list-rendering` field matrix (null, wrong type, blank, unknown, missing, duplicates, `[]`, subset/disjoint rules) | `simplified-schema` `list_rendering_envelope.rs` (8 tests) |
| format 3 refuses metadata; other member kinds refuse it | `list_rendering_envelope::list_rendering_needs_format_4_and_a_yaml_schema_member`, `registered_list_kinds::format_3_refuses_list_rendering_at_its_value`, `list_rendering_on_another_member_kind_is_refused_at_its_value` |
| refusal located in the member file below `list-rendering` | `registered_list_kinds::a_metadata_refusal_is_located_at_the_field_below_list_rendering` |
| rows property declared with a list arm; exactly one kind | `registered_list_kinds::the_rows_property_must_be_declared_with_a_list_arm`, `a_list_definition_claims_exactly_one_kind` |
| profile + request index; ordinary kinds carry no list | `registered_list_kinds::a_format_4_list_kind_loads_into_the_profile_and_the_request_index`, `an_ordinary_kind_in_format_4_and_every_kind_in_format_3_declare_no_list` |
| kind precedence (schema-root shadows registered list) | `registered_list_kinds::kind_selection_decides_whether_a_document_is_a_registered_list` |
| embedded parity | `registered_list_kinds::an_embedded_format_4_bundle_carries_the_same_list_kind` |
| every code's detail names and types; absent optional values are null | `list_error_catalog.rs` (7 tests) + `error.rs` unit tests |
| typed error reaches the lifecycle failure event | `list_error_catalog` (wrapped error projects full `err`), CLI `fail` via `from_error_or_action_with` |
| codes registered for composition/denial | `policy::the_catalog_names_every_list_code`, `list_error_catalog` composition case |

### Gates and results

- `just shipped-schemas` (root): regenerated `darkmatter/lib/generated/shipped.json`
  and `claudine/lib/generated/shipped.json`; a second run reported "every
  shipped artifact is current".
- `simplified-schema`: `just test` (2696 + 2271 pass, no slow tests), `just lint` pass.
- `darkmatter`: `just test` 18910 passed, 10 skipped, none at or above 5.0 s;
  `just lint` pass (including the zed-dmls wasm check).
- Dependents, serial and targeted (Claudine has more than 200 tests):
  - `claudine` l1 filtered to registration, inventory, shipped artifacts,
    schema parity, host publication and catalog, identification, trigger
    selection: 634 passed.
  - `claudine` lib unit tests matching `registration`: 117 passed.
  - `claudine-cli` l1 `doctor|setup_command`: 28 passed.
- Failures found and fixed:
  - `claudine host_publication_a_previous_manifest_that_fails_admission_retires_nothing`
    used `format_version: 4` as its inadmissible case. Format 4 is now
    admissible, so the case uses 5.
  - `darkmatter shipped_schema_artifacts_parse_passively` was already failing
    on HEAD from `999864b65`; see decisions-for-review.
- Cross-OS check: not run. No path, process, or `cfg(windows)` code changed;
  the work is in-memory parsing and indexing, and the CI pull-request legs
  cover Linux and macOS.

### Affected scope

`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
was run after the author's commit `be4df94ee`, so it saw only the remaining
uncommitted files. Result:
- `packages`: `claudine`, `darkmatter`, `test-toolkit`, `darkmatter-cli`
- `change_class`: `package`
- `full_scope`: false
- `job_estimate`: 17

`simplified-schema` is absent only because its files were already committed.
Run alone, `simplified-schema/lib/src/member_envelope.rs` scopes
`simplified-schema` and `test-toolkit`.

### Notes

- The author committed the staged Phase 1 work as `be4df94ee` while this
  session was running. The later fixes (corpus reclassification, the Claudine
  publication test, the docs example verb, and the skill updates) are
  uncommitted.

## Phase 2

**Scope:** render authored rows. This phase adds list declarations and the shipped `list` kind, keeps the caller's read authority, and renders formal rows with generated metadata. All three plan tasks are checked off.

### What was built

- **Declarations** (`darkmatter/lib/src/markdown/lists/{declaration,policy}.rs`)
  - `ListSource`, `ListKind::{Builtin, Registered}`, `ListDeclaration::{from_document, from_parts}`.
  - `RowKeyPolicy` is built from the built-in kind or a format 4 `ListRendering`.
  - One structural checker serves two callers. `structural_findings` collects every finding in source order; the live path stops at the first one.
  - Live order: root, then declarations (template, `$state`, `$schema`), then caller requirements, then rows.
- **Shipped kind** (`darkmatter/schemas/list.yaml`)
  - Embedded through a separate `KIND_DEFINITIONS` table, kept out of `SHIPPED`, so it has no reserved-namespace name.
  - Prepared with `prepare_shipped_definitions_from`; both `generated/shipped.json` files were regenerated.
- **Read authority** (`authority.rs`, `resolve_ctx.rs`, `options.rs`, `slots/{session,evaluator}.rs`, `expression/mod.rs`, `data/runtime.rs`)
  - `ResolutionContext.lists` carries a `ListAuthority`: the registered hosts, an optional kind registry, and the active trail. Cycle is checked before depth; the limit is 8.
  - A list's context derives from its declaring source, admitting that source's checkout when it differs from the caller's. It keeps the caller's launch scope, slot gate, data runtime, and iteration budget. Review 1's repair replaced the original directory-only derivation.
  - `admit_list_call` refuses effectful (`SlotClass::Rejected`) functions before their arguments are evaluated.
  - `$state`/`$schema` preparation runs inside `DataRuntime::observe_schema_preparation`, so schema reads and imports go through the grant gate and the read set.
  - Simplified Schema's `select()` now asks a running `buffers::guarded` guard before each candidate is probed. A refused candidate is never probed or opened.
- **Rendering** (`render.rs`, `ids.rs`)
  - `PreparedList::{prepare, render, render_recovering}`.
  - Rows go through four stages: string shorthand, then template defaults in order (a later key reads as unset), then generated fields, then `$state` checked on a working copy.
  - Origins come from `RenderedList::origin_pointer`.
  - One iteration visit is reserved per list and one per row.
  - The ID algorithm moved out of Claudine's `normalize.rs` into `darkmatter::markdown::lists::{allocate_ids, allocate_row_metadata}`, and Claudine now calls it.

Subagents wrote the shipped kind, the L1 and in-crate tests, and the probe-guard tests. Each verified only its own slice.

### Requirement → test

| Requirement | Test(s) |
| --- | --- |
| Empty list with a malformed declaration fails | `list_rendering::a_malformed_declaration_fails_on_an_empty_list` |
| A requirement fails on an empty list | `list_rendering::requirements_are_checked_before_any_row_even_on_an_empty_list` |
| Reserved template key | `list_rendering::a_bad_row_fails_at_render_with_its_row_and_pointer` (`/template/id`, `/template/is_last`) and `a_registered_kind_reads_its_own_rows_property_and_ignores_schema_as_requirements` |
| Valid empty template and state | `list_rendering::an_empty_template_and_state_render_an_empty_list` |
| Structural findings in source order | `list_rendering::structural_findings_collects_every_failure_in_source_order`, `a_missing_null_or_wrong_rows_property_is_an_invalid_root` |
| Denied candidate neither probed nor opened | `schema_file_selection::a_guard_refusing_a_missing_root_candidate_stops_the_search_before_probing_it`, `a_guard_refusing_a_relative_reference_fails_without_recording_it`; `lists::tests::a_refused_state_schema_is_never_read` |
| Missing candidate ahead of the winner | `schema_file_selection::a_guard_refusing_a_missing_root_candidate_stops_the_search_before_probing_it` |
| Denied import | `lists::tests::a_refused_state_import_is_never_read` |
| Memo hit | `lists::tests::a_refused_template_read_happens_before_the_read_and_ignores_the_memo`, `a_template_read_resolves_beside_the_list_and_is_recorded_when_a_later_row_fails` |
| Derived context keeps caller authority | `lists::tests::the_derived_context_keeps_the_callers_authority`, `list_rendering::an_inline_list_and_the_same_list_in_another_file_render_the_same_rows` |
| Ordered template defaults | `list_rendering::the_roster_fills_defaults_in_template_order`, `a_default_naming_a_later_default_reads_it_unset_not_the_callers_value`, `an_authored_field_overrides_its_default_and_explicit_null_is_kept` |
| Native types / literal copy / shell refusal | `whole_expressions_keep_native_types_and_literals_are_copied_verbatim`, `shell_looking_text_inside_a_longer_string_stays_text`, `shell_expansion_in_a_template_default_is_refused_even_on_an_empty_list` |
| IDs and generated metadata | `ids_take_the_first_free_suffix_and_fall_back_for_punctuation`, `generated_fields_are_typed_and_appended_after_authored_keys`, `ids::tests::{collisions_take_the_first_free_suffix, punctuation_only_falls_back_and_unicode_lowercases}` |
| `$state` on a working copy | `state_judges_a_working_copy_and_never_writes_back`, `an_open_state_admits_extra_keys_and_a_closed_one_refuses_them`, `validation_fields_reach_state_but_never_the_row`, `lists::tests::validation_fields_never_reach_a_template` |
| Lookup precedence / isolation | `a_row_field_shadows_the_callers_field_whole`, `a_bare_fm_read_sees_the_row_over_the_callers_values`, `an_isolated_caller_key_reads_unset_in_a_template`, `lookup_parity::every_production_lookup_keeps_bare_names_out_of_ctx` (`RowLookup` probe) |
| Effects refused | `an_effectful_function_in_a_template_is_refused`, `lists::tests::an_effectful_template_call_never_reaches_its_effect` |
| Iteration budget | `lists::tests::an_exhausted_iteration_budget_keeps_its_own_channel` |
| Recovery entry | `a_recovering_render_sets_aside_bad_rows_and_numbers_the_rest`, `a_template_failure_fails_a_recovering_render_whole` |
| Cycle / depth | `entering_an_active_list_is_a_cycle_naming_the_whole_trail`, `the_ninth_distinct_list_is_too_deep` |
| Origins | `origins_name_the_authored_value_behind_each_field` |
| Shipped kind | `yaml_kind_registry::{the_shipped_registry_claims_every_shipped_envelope_kind_and_list, a_list_document_validates_against_the_built_in_list_definition, a_list_document_reports_an_unknown_root_key_and_a_missing_list}`, `embedded::tests::the_kind_definition_table_holds_the_list_definition_outside_the_reserved_namespace` |

### Gates

- `affected_scope.py` reported `packages`: claudine, darkmatter, simplified-schema, test-toolkit, claudine-cli, darkmatter-cli, with `change_class: package`. Both gates were run.
- `darkmatter/`
  - `just test`: 18952 passed, 10 skipped, none at or above 5 s. This run covers darkmatter, darkmatter-cli and darkmatter-lsp.
  - The first run failed on `lookup_parity::the_inventory_lists_every_lookup_implementation`. The two new lookups were not in the inventory. Fix: `RowLookup` is now listed as `Probed`, through a `#[cfg(test)]` `with_row_lookup_for_tests` helper; the row authors `env` and `local`, and neither shadows the reserved root. `NoValues` is listed under a new `Coverage::Empty`.
  - `just lint`: clean. An earlier clippy `result_large_err` was fixed by boxing `ListError`'s fields.
- `simplified-schema/`
  - `just test`: 2271 passed.
  - The first run failed to compile under `--no-default-features`. `select.rs` imported `buffers` only under the `file` feature, but the new guard in `select()` uses it unconditionally. The import is now unconditional; `buffers` is always compiled.
  - `just lint`: clean.
- `claudine`: scoped nextest (`sequence|normalize|shipped|generate_id|ids`): 1107 passed. `cargo clippy -p claudine --all-targets`: clean.
- `claudine-cli`: scoped nextest (`sequence`): 948 passed.
- `test-toolkit`: `cargo check --all-targets` clean; no source change reaches it.
- **Cross-OS:** low risk, so no cross-check was run. The only new path logic is setting `cwd` to the list's parent directory (`Path::parent`), and the cycle trail compares resolved `PathBuf`s supplied by the caller.

## Phase 3

### Wire data loading (orchestrator)

- `expression/data/load.rs`: `load_data_fn` is now `load_data_with_caller(call, ctx, caller)`. After the raw and parse memos answer, `recognized_list` checks: a local source, the effective format is YAML (a `format: yaml` override counts), the root is a mapping, and `kind` is the string `list`, or a name in `RegisteredHosts::list_kind_names()` that `select_with_registered` gives to a registered definition with list metadata (a shipped or schema-root claim shadows it). `render_list` then runs `ListDeclaration::from_document` → `PreparedList::prepare` → `render` for this call and returns the rows. They are converted with `as` when given; a mismatch is `DataError::ContractMismatch { list: Some(rendered) }`. A list never enters the bind memo. Remote YAML never renders.
- Caller values: `functions::call_function_with_caller` passes the evaluator's `EvaluationLookup` to `load_data` only. `call_function` and every other handler are unchanged. A standalone call renders with no document values (`ListCaller::standalone`).
- Isolated keys: `ComposeOptions.list_isolated_keys` is set right after schema preparation (`PreparedSchemas::list_isolated_keys`). It is a lazily computed `lists::IsolatedKeys`, so a document that never reads a list never resolves its schema for this. `ListAuthority::with_isolated_keys` carries it to every expression context.
- Registry for registered candidates: `ListAuthority::kind_registry_for` builds one `KindRegistry` per schema-root scope, shared by the authority's clones. Under a slot gate or editor read it uses the shipped registry instead (decision recorded).
- Errors: new `ExpressionError::List(Box<ListLoadError { error, text }>)`. It is authoring-fatal. `try` recovers it only when `ListError::is_recoverable()`. `list_failure()` gives the typed failure. `ListError::find_in` now looks through an `ExpressionError` (also boxed), so lifecycle `err.*` sees it. `report_diagnostics::with_expression_cause` projects it as the `dm.list.*` code with a `data_location` (file, pointer, and line/column through the YAML position map when the call held that file's text) and a `row N of the list` note.
- Origins: `LoadOrigin` and `DataError::ContractMismatch` carry `list: Option<Arc<RenderedList>>`. `locate::rendered_source_path` maps a returned-array path to the authored source path: an authored field descends, while a template default, a generated field, or an unheld member stops at its declaration or row. `contract_records` and `ExpressionProjector` use it via `located_path`, with pointers in source terms and a `rendered from row N` note.
- Nested recursion: in `render.rs::stage`, a cycle or depth failure raised by a template's nested read is passed on whole. The innermost list whose template made the read stamps itself as `source`, its template field as `property`, and the template key as `key`. This fills Phase 2's open gap.
- Editor: a rendered list resets `note_read_mode(false)`, so a nested headerless read does not mark the outer call as headerless.

### Wire YAML validation (subagent)

- `YamlContract::validate` runs `lists::structural_findings` on the original values, for the built-in `kind: list` (detected by the shipped definition path) and for a registered list definition that kind selection actually chose. Results go in `YamlValidation::list_findings`, with `list_finding_range`/`list_finding_position`. A generic schema problem whose pointers are all covered by findings is dropped. Any finding makes the report invalid. Nothing is read or evaluated.
- CLI `md schema validate` adds the findings to `problems`, with `code` and `detail`; `cli/schemas/output/schema-validate.yaml` gained both fields. DMLS (`diagnostics/yaml_document.rs`) publishes one `dm.list.*` diagnostic per finding. `overlay/yaml_contract.rs` already passed the registered hosts, so it needed no change.
- `list` was added to `schemas/kind.yaml` and `docs/kind-documents.md`.
- `yaml_kind_registry::a_list_document_reports_an_unknown_root_key_and_a_missing_list` now asserts the list findings rather than the generic problems they replace.

### Bug found by the new tests

- In a dry run, a template whose read deferred left its template text in the row, so `load_data` returned a partial list. `PreparedList::evaluate` now opens the passive session's `recording_scope`, and any deferral fails the template with `ExpressionError::Unavailable`. The whole call then defers, and `try` cannot swallow it. Test: `list_data::a_deferred_template_read_is_not_a_fallback`.

### Requirement → test mapping

| Requirement | Tests |
| --- | --- |
| Roster renders through compose; shorthand; `format: yaml` override; non-list kinds stay data | `list_data::{the_roster_returns_its_rendered_rows, a_string_row_is_shorthand_for_its_name, a_yaml_format_override_renders_a_list_whatever_its_extension, a_mapping_without_the_list_kind_is_literal_data}` (absent, null, number, and unknown `kind`) |
| One parse, two outer contexts; row shadows caller | `one_parse_serves_callers_with_different_values` (reads and parses `(1, 1)`), `a_row_field_shadows_the_callers_value` |
| Typed failures with pointers, `document`, empty-list declaration | `an_invalid_row_is_reported_at_its_place_in_the_list` (`/list/1` line 4 col 7, the note, and `ListError::find_in` detail), `an_unmet_requirement_names_the_property_and_the_calling_document`, `a_malformed_declaration_fails_an_empty_list` |
| `as` conversion and origin mapping; destination schema mapping | `an_explicit_as_converts_the_rendered_rows`, `an_as_mismatch_points_at_the_authored_row_field` (`/list/0/rank`), `a_destination_failure_points_at_the_template_default` (`/template/slug`) |
| `try` recovery policy | `try_recovers_row_failures_only` (row and state recover; requirement and declaration do not) |
| Remote YAML stays data | `remote_yaml_with_the_list_kind_is_literal_data` (wiremock on loopback) |
| Pure templates, including callbacks; shell refused | `a_template_may_not_call_an_effectful_function`, `..._in_a_callback`, `a_shell_template_is_refused_without_running` |
| Guarded reads and read set after failure | `a_slot_list_template_cannot_read_beyond_its_grant`, `a_failed_template_read_keeps_the_read_set`, `the_read_set_names_the_list` |
| Deferral without fallback | `a_deferred_template_read_is_not_a_fallback` |
| Cycle / 8 ok / 9 depth / shared budget | `a_two_file_cycle_names_its_trail_and_template_field`, `eight_nested_lists_render`, `a_ninth_nested_list_exceeds_the_depth_limit` (`limit` 8), `nested_lists_share_the_iteration_budget` |
| CLI wiring of `load_data` | `cli l1 list_data::{a_list_composes_to_its_rendered_rows, an_invalid_row_reports_its_code_and_list_position, an_unmet_requirement_is_reported_on_stderr}` |
| Structural validation matrix (library) | `list_yaml_validation` (10 tests: valid control; unknown root key; rows absent, null, or wrong type; bad rows among good; blank or non-string name; missing name with and without a template `name`; reserved key in a row and in the template, including explicit null; malformed `template`/`$state`/`$schema` on an empty list; no duplicated generic problem; registered `crew` kind; nothing read or evaluated) |
| CLI / DMLS validation wiring | `schema_validate_yaml` (3 tests: valid control, bad row in JSON with code, line, column, and detail, unknown key in plain output), `yaml_document_editor` (codes and ranges) |
| Recoverability classification | `expression::error` recoverability inventory (new `List(...)` rows) |

### Gates

- `just shipped-schemas` (root): "every shipped artifact is current".
- `affected_scope.py` (working tree, which still includes the uncommitted Phase 2 files): `packages` = claudine, darkmatter, darkmatter-cli, darkmatter-lsp, simplified-schema, test-toolkit, claudine-cli; `change_class` = package. Both gates were run.
- `darkmatter/`
  - `just lint`: clean. The subagents saw two clippy `type_complexity` errors in `data/load.rs` and `lists/authority.rs`; I fixed them with type aliases (`RecognizedList`, `RegistryScopeKey`).
  - `just test`: 18994 passed, 10 skipped, none at or above 5 s.
  - `just check-tier-coverage darkmatter`: no stranded tests.
- Dependents:
  - `cargo check -p claudine -p claudine-cli --all-targets`: clean.
  - Scoped `cargo nextest run -p claudine -p claudine-cli -E 'test(load_data) | test(/list/) | test(normalize) | test(sequence::) | test(shipped)'`: 1412 passed.
- Cross-OS: low risk, so no cross-check was run. The new path logic only compares resolved paths that come from the resolver (`ListError::source_file() == path`) and converts pointers to forward-slash text through `biscuit_file::to_forward_slash_string`.
- Ordinary data validation and its diagnostics are unchanged: the full `load_data_*` suites pass unmodified, and only the bind of a recognized list skips the memo.

## Phase 4

Started 2026-12-01. Wave 4 runs as two parallel subagents ("Encode Claudine
metadata", "Classify list routes"), followed by "Assemble sequence plans" and
"Verify sequence parity".

### Wave 4 — Encode Claudine metadata

- `published.rs` now builds two inventories: format 3 (the YAML sources as
  written) and format 4, whose `kind: sequence` member
  (`formal-sequence-file.yaml`) carries a `list-rendering` block generated by
  `sequence_list_rendering()` from `reserved.rs`/`removed.rs` (rows property
  `sequence`; execution keys = executables ∪ task options − `name`; reserved =
  generated + overlay + retired task keys; execution-only = generated − the five
  shared fields; reserved template keys = `group, loop, $state, template,
  default-values, $schema`). The manifest writes the inventory's format.
- `claudine_hosts` (in-process selection) always uses format 4;
  `claudine registrations` lists/prints/publishes format 4; `setup` and
  `doctor --fix` keep an admitted installed format (3 or 4, member repair
  included) and write format 3 for a fresh home, a cleanup-only format 2 bundle,
  or a manifest with no admitted version. Doctor compares against the inventory
  it would write.
- The first subagent stopped while waiting on its own background job; a second
  foreground agent reviewed and finished it.
- Regression found and fixed in Darkmatter: with `kind: sequence` registered as
  a list kind, a retired task key (`setup`) produced a list `Reserved` finding
  that suppressed the schema's `RemovedKey` problem (and its replacement hint),
  breaking `claudine-cli` `dry_run_schema_key_occurrences::explicit_null_removal_in_formal_yaml`.
  `YamlContract::validate` now keeps a `RemovedKey` problem over a `Reserved`
  list finding for the same key. New test
  `list_yaml_validation::a_removed_key_the_list_kind_also_reserves_keeps_its_removal`
  (fails without the fix).
- Tests: new `claudine/lib/tests/l1/registration_formats.rs` (fresh home → 3,
  retained 3, explicit publish → 4 with the list kind loaded, setup/doctor keep 4
  incl. member repair, future version refused, unrelated files preserved),
  `registrations_command.rs`, `repair_tests.rs`, `registration_tests.rs`.
  Scoped runs: claudine registration/publication/repair/setup/doctor/bundle/
  shipped/list filters 842 passed; claudine-cli registrations/setup/doctor/
  dry_run_ 2402 passed; darkmatter + darkmatter-lsp list/yaml 1102 passed.

### Wave 4 — Classify list routes

- A whole local YAML `kind: list` referenced from a Markdown sequence
  (`sequence: ./roster.yaml`, no offset/operator) is checked structurally, then
  rendered by the shared renderer with a `ListCaller` over the invoking
  document's prepared values less its isolated keys
  (`schema::document_isolated_keys`). The plan comes from
  `normalize.rs::plan_rendered_rows`, which strips generated keys, runs the
  existing `parse_item` grammar, and keeps the renderer's IDs. Offsets and
  operators stay foreign data for every kind; `kind: sequence` and unkinded
  wrappers are unchanged; retired-key diagnostics unchanged.
- `kind: list` is excluded in the negative match groups of
  `composition.yaml`, `inline-composition.yaml`, `sequence-document.yaml`; DMLS
  dispatch is trigger-driven, so no DMLS edit was needed. `just shipped-schemas`
  regenerated `claudine/lib/generated/shipped.json`.
- List failures are `CompositionError::SequenceList`, whose `code()` is the
  list's own `dm.list.*` code (no new `composition.*` code); located at the list
  file and the pointer's property. `ClaudineDiagnostics` selects a list cause
  ahead of a generic wrapper and answers `dm.list.*` in `snapshot_for_code`.
- Tests: new `claudine/lib/tests/l1/list_sequence_routes.rs` (7), a trigger test
  in `claudine_trigger_selection_parity.rs`, unit `list_rows_recovering`.
  Scoped runs: claudine sequence/diagnostic/snapshot/error/shipped/trigger/list/
  conformance/preflight/check/dry_run 2332 passed; claudine-cli sequence/dry_run/
  list/diagnostic/conformance 3924 passed (the one excluded test was fixed above).

Note: the author's concurrent commit job committed part of this phase while it
ran (`4260db9ad` Darkmatter removed-key fix, `307c5e0e4` Claudine routes and
format 4, `d72d1e6bd` planning). Phase 4's file lists are computed from the
diff against `b0646b74d` plus the working tree.

### Sequence assembly — Assemble sequence plans

- Every formal route (direct document, referenced whole document, inline root,
  strict and recovering inline containers, preflight root check) renders through
  `formal.rs::render_formal_plan`: Claudine's authored-row checks first (null,
  wrong type, name, reserved/retired keys keep their Claudine codes and run
  before any template), then Darkmatter's `PreparedList` with the registered
  `sequence` policy (`sequence_policy()`), then `plan_rendered_rows` for the
  task grammar and `SequencePlan`. `sequence_id` is allocated first and laid
  over the `$state` view only (`RenderOptions::with_validation_fields`).
- Removed duplicates: `apply_template`, `expand_scalar_shorthand`,
  `normalize_formal_plan_prepared`/`_recovering`, `prepare_state_schema`,
  `PreparedSequenceSchema::validate_states`/`validate_step`, and
  `CompositionError::SequenceStateSchemaViolation`. `PreparedSequenceSchema`
  remains only for the inline container's `$schema` check (timing unchanged).
- New Darkmatter `PreparedList::fill_default` (one key's default against the
  row plus earlier defaults); preflight input discovery uses it through
  `formal::fill_template_default`, leaving an unavailable input deferred.
- User-visible changes: `$state` failure `composition.failed` → `dm.list.state`;
  unresolvable `$state` → `dm.list.invalid_declaration`; template expression
  failure → `dm.list.template_expression`; blank name (accepted before when no
  template) → `dm.list.invalid_name`; `$( … )` in a template → `dm.list.template_shell`;
  an effectful call in a template is refused (dry run reported "not checked").
  Defaults fill in authored order and a default reading its own or a later key
  sees it unset; isolated keys are hidden from templates.
- `biscuit-tui/docs/style-guide/style-guide.yaml`: its template listed `agent`
  before `model`, and `model` read `agent`; under ordered defaults rows with no
  agent rendered `model: ''`. The two defaults were reordered so the file keeps
  its old result.
- Tests: new `claudine/lib/src/composition/sequence/formal/tests.rs` (8),
  nested-container test in `preflight/tests/scoped_graph.rs`, updated
  `check_tree.rs`, `dry_run_body_mode.rs`, `dry_run_source_effects.rs`,
  `sequence_sources_cli.rs`, `darkmatter/lib/src/markdown/lists/tests.rs`
  (`fill_default`). Scoped runs: claudine lib 2438 passed; claudine-cli 5348
  passed; darkmatter `test(list)` 524 passed; lints clean.

### Sequence assembly — caller file records

- Template reads of a caller's `file(…)` value already resolved to the caller's
  file (Darkmatter absolutizes it while preparing the document); what was
  missing was the origins map used for diagnostics. Darkmatter now records it
  on `ComposeReport::caller_file_origins` (filled in `pipeline/mod.rs` after
  caller values resolve) with public `CallerFileOrigins` and
  `ResolutionContext::with_caller_file_origins`. Claudine carries it through
  `PreparedComposition`, `sequence/document.rs::OwnerValues` (values + origins),
  `DocumentFrontmatter::caller_file_origins()`, and installs it on the render's
  context in `formal.rs` and `source.rs::plan_list_document`. A failed template
  read now names the value as the caller wrote it.
- Dry-run gap fixed: the check read a root `kind: list` reference against the
  root's authored frontmatter instead of its prepared values (so
  `data=nope.json` passed the dry run and failed the run). It now uses the
  prepared values, falling back to authored values when they cannot be prepared.
- CLI runtime needed no change: the root plan is built once after `initialize`
  (`prepare_root_plan`) and kept in `RootRun::plan` for retries; nested lists
  are frozen in the preflight graph.
- Tests: `document/tests.rs::caller_file_values_read_by_a_template` (all three
  routes, fails with the change disabled); two CLI tests in
  `sequence_sources_cli.rs` (a run reads the caller's file; a dry run refuses a
  missing caller file); `sequence_frozen_graph.rs::a_root_retry_that_changes_an_input_keeps_the_planned_template_state`.
  Scoped: claudine lib 1365 passed; claudine-cli 2067 passed (three
  `tts_prewarm` tests failed under load and passed alone, 26/26 — load-sensitive,
  unrelated); darkmatter list/provenance/caller_file 838 passed.

### Verify sequence parity

- New `claudine/lib/tests/l1/sequence_list_parity.rs` (17 tests) and
  `claudine/cli/tests/l1/sequence_list_parity.rs` (2 tests): full row equality
  across inline Markdown, a moved whole `kind: list`, `load_data` of the list,
  and `load_data` of a registered `kind: sequence` (control: unregistered is
  plain data); moved path origins; reserved/retired/template-reserved keys
  refused before any template runs; legacy `sequence_id` passes on the run and
  is `dm.list.state`/`execution_only` on a data read; executables dispatch in the
  plan and stay row values in `load_data`; named whole-file compatibility;
  offsets and expression sources stay lenient foreign data; passive recovery
  keeps authored locations with numbering 1, 3, 4 of 4; CLI setter and
  `initialize` writes read by a whole-list template.
- Departure from the plan: the plan asked to exercise `dm.list.requirement` in a
  `failure` handler. A list renders during launch preflight, before any task
  starts, so its failure reaches `blocked` (and `finalize`), never `failure`.
  The CLI test asserts code and detail in the root `blocked` handler, and the
  docs examples (`claudine/docs/topics/flow-control/sequences.md`,
  `use-claudine/sequences.md`) that showed `failure:` were corrected.
- Observed and kept: `load_data` renders row by row, so a reserved key on row 2
  is reported after row 1's template ran (Claudine's executable routes refuse
  reserved keys across the list first). A template default that reads its own
  key gets nothing (the not-yet-filled template key outranks the caller value).
- `just shipped-schemas`: every artifact current. Scoped: claudine lib 2166
  passed; claudine-cli 2856 passed; new tests under 1.7 s each.

### Phase gates

- Darkmatter `just test`: 18996 passed, 10 skipped, none at or above 5 s
  (2 min 15 s). Darkmatter `just lint`: clean.
- Claudine `just test`, first full run: 1 failure,
  `test_placement::repository_test_placement` —
  `claudine/lib/src/composition/registration.rs` reached 828 production lines
  (limit 800) after the format 4 work. Moved `installed_format` and
  `Inventories` into the new submodule `registration/formats.rs` (re-exported,
  no behavior change); the placement test and the 451 registration/repair/
  doctor/setup tests pass. (An earlier attempt under a 10-minute shell timeout
  was cut off by the timeout, not by test failures.)
- Claudine `just test`, rerun after the split: 16050 passed, 16 skipped, none
  at or above 5 s. Claudine `just lint`: clean.
- Dependents of Darkmatter's changed public surface (`ComposeReport` gained a
  field; it is `#[non_exhaustive]`): `cargo check --all-targets` of research,
  messenger, messenger-cli, biscuit-icon-cli, playa-cli, biscuit-terminal-cli,
  biscuit-speaks-cli, sniff-detection-cli: clean. Claudine (the main dependent)
  ran its full suite above.
- `affected_scope.py` over this phase's working-tree files reports packages
  `claudine, claudine-cli, darkmatter, test-toolkit, darkmatter-cli`, so both
  gates were required and ran.
- Cross-OS: `just cross-check claudine --os windows` passed (7584 run, 7584
  passed, 6 skipped; the remote tree was a patched tree, so no CI observation
  was published).

Phase 4 is implementation complete. All four Phase 4 tasks are checked off.

## Phase 5

- Started 2026-12-01. Design: the editor never renders a recognized list.
  Under an editor observation `load_data` of a recognized list stops pending
  (`PendingReason::ListRows`) after reading and parsing the declaration, and
  notes a declaration-only row shape for that call node; the property is
  pending (no observed-value shape, no verdict) and the call is typed by the
  declaration facts. Facts are carried as `ListFacts` (erased call → `Shape`)
  on `DeclaredTypes::with_list_facts` and `ComposeOptions::with_list_facts`.
- Infer row shapes (lib): `lists/shape.rs` (`rows_shape`, `row_shape`,
  `ListFacts`), `Shape::object_with` (open/closed object helper shared with
  `object_of_entries`), `DeclaredTypes::with_list_facts` + `list_fact`,
  `call_check.rs::expression_type` (fact only for an uncontracted call, before
  the observed-value shape), `ComposeOptions::with_list_facts` threaded into
  `call_precheck::check_document` (not an identity input). Tests
  `lib/tests/l1/list_row_shapes.rs` (10): passive cases build declarations at
  a nonexistent path and type calls naming a nonexistent file; the compose
  case proves the facts are the only difference for the misspelling warning.
  Note: `upper()` accepts numbers by conversion, so field types are asserted
  as exact type text rather than through a rejected call.
- Editor branch (lib): `data/load.rs` stops a recognized list under
  `ctx.editor` with `PendingReason::ListRows` after `note_list_rows`;
  `expression/mod.rs::declaration_typed_call` records the rows type only for a
  literal file with no or `null` contract; observation uses the session's
  list authority. Test
  `slots/observe_tests.rs::a_list_read_is_typed_by_its_declaration_and_never_rendered`
  (template calls an undefined function, never reached; contract and dynamic
  file untyped; denied read pending with no facts; plain YAML still observed).
- Type lifecycle errors (DMLS, subagent): `overlay/error_codes.rs::KnownCodes`
  (shared list codes with typed detail in every stack; closed vs open code
  sets), wired through `event_views.rs`, `providers/frontmatter.rs`,
  `diagnostics/frontmatter.rs`. I then made the shared catalog's definition
  win over a host's own entry for a `dm.list.*` code (Claudine publishes none
  today). Tests: `dmls/tests/l1/lifecycle_list_errors.rs` (5),
  `registered_error_codes::the_shared_list_codes_are_known_beside_the_hosts_own`,
  unit `overlay::error_codes::tests::every_host_knows_the_list_codes_and_only_a_closed_set_checks_any_code`.
  The plan's invalid-list case is
  `yaml_document_editor::an_invalid_list_carrying_sequence_gets_list_diagnostics_not_sequence_actions`
  (`sequence:` in a `kind: list` is `dm.list.invalid_root`; no task action is
  offered under it).
- Publish editor facts (DMLS, subagent): `slot_jobs.rs` (session gets the
  registered hosts; `PropertyView::list_facts`; list calls get no
  observed-value shape; a property that is exactly one fact-typed call gets the
  rows shape), `providers/dsl.rs`, `diagnostics/call_check.rs`. A registration
  replacement already changes the document's key, so no new invalidation
  code. Tests `dmls/tests/l1/typed_list_editor.rs` (13, slowest 0.167 s),
  including a real format 4 registration replacement; with the wiring removed
  10 of 13 fail.
- Requirement → test map: shapes/open/closed/union/nonlocal/imported/coercible/
  defaults/execution keys/explicit `as` → `list_row_shapes::*`; supplied facts
  in compose → `list_row_shapes::composition_reports_a_misspelled_member_only_with_supplied_facts`;
  no template in editor, denied → observe unit test and
  `typed_list_editor::a_closed_list_types_its_rows_and_proves_a_misspelling`,
  `an_unrenderable_list_types_in_the_editor_and_fails_to_compose`;
  missing/denied/edited/stale/buffer/created/registration →
  `typed_list_editor::*`; `err.code`/`err.detail` → `lifecycle_list_errors::*`.

### Phase gates

- Darkmatter `just test`: 19027 passed, 10 skipped, none at or above 5 s.
  `just lint`: clean. `just check-tier-coverage darkmatter`: nothing stranded.
- Dependents: `cargo check -p claudine -p claudine-cli --all-targets` clean
  (Claudine reads only the unchanged `HostLifecycleProfile::error_codes`; no
  Claudine code matches `PendingReason` or builds `ObservedCall`).
- Cross-OS check not run: no path, process, or OS-specific code changed.
- Not done: `just publish-skills` for `use-dmls` (Phase 6 publishes).

Phase 5 is implementation complete. All three Phase 5 tasks are checked off.

## Phase 6

Started 2026-12-01. Work split into three parallel foreground subagents: roster
composition and registration regressions (Wave 6 task 1), Darkmatter and
Simplified Schema documentation, and Claudine documentation (Wave 6 task 2).
The orchestrator runs `just shipped-schemas`, `just publish-skills`, and the
phase gates after they join.

### Wave 6 — Prove roster composition

- ConEmu (`biscuit-terminal/docs/research/terminal-standards/osc/osc-9-conemu.md`):
  `apps` is now
  `{ name: string(required), url: url, os: enum(…)[](required), <string>: unknown }[]`.
  Inline objects are closed, and a rendered roster row also carries the template
  keys (`intro`, `slug`, `file`) and generated keys (`id`, `index`, `count`,
  `is_first`, `is_last`). Checked empirically: without the catch-all, composition
  failed schema validation; with it, composition succeeded. The map is now
  `::map apps` with `- {{i.name}}{{ i.url ? ' (' + i.url + ')' : '' }}`, and both
  guards read `seq.name`. `description`, `apps-supporting`, and the `load_data`
  call are unchanged. The roster and `_fleet.md` are untouched.
- **Blocker found and fixed: `dasherize` was not an expression function.** The
  roster's template `slug: "{{dasherize(name)}}"` failed on its first row
  (`Unknown function: dasherize`), so the unchanged roster could not render and
  the ConEmu document could not compose against it. Added a pure `dasherize`
  function (`expression/functions/strings.rs`) that delegates to
  `markdown::lists::dasherize`, the ID token rule. It is cataloged in
  `schemas/partials/functions.yaml` (String Mutations), with a unit test
  `functions::…::dasherize_is_the_list_id_token` and the null pass-through test.
  `just shipped-schemas` and `just regen-expr-doc` were rerun.
- **Gap found and fixed: Claudine compositions had no list authority.** Claudine
  attached its registration only to `DarkmatterSchemas` (for triggers), never to
  `ComposeOptions`, so `load_data` of a `kind: sequence` file inside a Claudine
  run returned the mapping. Attaching `with_registered_hosts` would also select a
  host and add a schema layer to options that carry no host globals (the
  pre-spawn sequence pass, the wrap overlay, and the system prompt). So Darkmatter
  gains `ComposeOptions::with_list_hosts`, which sets list kinds only: it takes
  precedence over the registered hosts in `list_authority()` and is encoded in
  both identities only when present. `claudine::composition::compose_options_with_context`
  sets it from `claudine_hosts()`.
- Tests (all headless L1):
  - `claudine/lib/tests/l1/conemu_roster.rs` (new) runs on the real ConEmu
    document and the real, unchanged roster, through `include_str!`, in a temp
    Git repository with an isolated home and the format 4 inventory published:
    - `the_apps_step_lists_rendered_roster_rows`: Wezterm's and ConEmu's URL and
      OS. Ordered defaults give `slug`/`file` `wezterm`/`wezterm.md`, and
      `iTerm2` gives `iterm2`.
    - `a_roster_row_without_a_url_is_listed_by_name`
    - `the_research_step_omits_the_roster_list`
    - `under_a_format_3_registration_apps_refuses_the_roster_mapping`
      (negative: problem at `/apps`)
    - `claudine_compositions_render_the_roster_from_the_compiled_registration`:
      Claudine's own options, with only format 3 installed.
  - `claudine/lib/tests/l1/registration_formats.rs::registration_formats_only_format_4_renders_a_sequence_file_in_load_data`:
    an installed format 3 bundle validates `kind: sequence` and `load_data`
    returns the mapping; after publishing format 4, it returns rows.
  - `darkmatter/lib/tests/l1/registered_list_kinds.rs`, through `load_data`:
    - `load_data_renders_a_registered_list_kind_into_rows`
    - `load_data_returns_the_mapping_of_a_kind_a_format_3_registration_declares`
    - `load_data_reads_a_kind_a_schema_root_shadows_as_data` (schema-root shadow)
    - `load_data_refuses_a_list_kind_two_registered_definitions_claim`
      (`dm.list.invalid_root` naming both definitions)
  - Already covered at the selection level:
    - `registered_list_kinds::kind_selection_decides_whether_a_document_is_a_registered_list`
    - `registered_yaml_kinds::distinct_definitions_of_one_kind_refuse_it_naming_each_within_and_across_hosts`
- Slice: `just test-slice 'test(/^conemu_roster::/) | test(/^registration_formats::/)'`
  in `claudine/`: 11/11 passed, the slowest 3.1 s.
- **Fleet dry run** (`target/debug/claudine sequence --dry-run biscuit-terminal/docs/research/terminals/_fleet.md`,
  isolated `HOME`, `PLAYA_DRY_RUN=1`, recorded and not asserted):
  - before any Phase 6 edit, and after the ConEmu edit alone, the stderr was
    identical and the run exited 2: `✗ Unknown function: dasherize`,
    `ℹ not checked: tasks (`sequence` could not be read)`, then
    `Dry run found 1 error and 0 warnings; 1 check not run. Previewed 0 of 0 tasks.`
  - after the `dasherize` and list-hosts fixes, the run exited 2 with all 32
    roster tasks previewed. Its only errors were 32 ×
    `✗ no provider for this task; a non-interactive run fails here`, expected
    because the isolated home configures no provider.

### Wave 6 — Document list behavior

- Darkmatter: created `docs/topics/list-documents.md` and updated:
  - `topics/{loading-data,host-registration,dmls,frontmatter-recursion}.md`
  - `topics/lifecycle/error-handling.md`, which wrongly said `md` classifies no
    failures
  - `topics/schemas/{definition,dmls-schema-support}.md` (moved anchor)
  - `cli/{schema,data-contracts,compose}.md`
  - `README.md`
  - the regenerated `topics/darkmatter-expressions.md` and
    `functions/load-data.md`
  - the `use-darkmatter` and `use-dmls` caller skills
  - Simplified Schema `docs/topics/language/types.md`, where `isolated` lost its
    stale **Planned** marker
  - the `darkmatter` and `simplified-schema` repo skills
- Claudine:
  - `docs/topics/{schemas,composition,flow-control/sequences}.md`
  - `docs/cli/registrations.md`: the operator upgrade order, both mixed version
    states, and the exact `list-rendering` block from
    `published.rs::sequence_list_rendering`
  - `README.md`
  - the `use-claudine` caller skill (`sequences.md`, `composition.md`)
  - the `claudine` repo skill, updated for `with_list_hosts`
- Departures the docs record (code is the authority):
  - a list failure reaches the `failed` event under `md`, and `blocked` under
    Claudine; there is no `failure` event
  - IDs keep any Unicode letters or digits
  - the depth error comes from the innermost list
  - `load_data` does not judge a registered list's whole root, only its rows,
    `template`, and `$state`
  - after Review 1's repair, kind lookup under a slot or editor gate honors
    schema-root precedence too; a definition the gate refuses leaves the
    lookup refused or pending, rather than selecting from incomplete inputs

### Fixes made while verifying

- **Eager registration load slowed every `claudine` process.** The first version
  of the list-hosts fix built Claudine's compiled registration for every
  composition. That pushed
  `level1_provider_overlay_home::every_refused_provider_and_reason_fails_before_the_provider_is_spawned`
  to 5.3–5.4 s when run alone on a quiet host (load about 5 on 16 cores). With
  the line removed it took 2.7–2.8 s, which shows the cost (about 0.25 s per
  spawned process). Fixed by making the handle lazy:
  `darkmatter::markdown::lists::ListHosts` (`authority.rs`) holds an identity
  token and a `LazyLock`. `ListAuthority::registered_hosts()` forces it only
  in `load.rs::recognized_list`, for a YAML file whose `kind` is a string
  other than `list`. Only the token enters the composition identity (compose
  cache keys are run-local). Claudine passes
  `ListHosts::deferred("claudine:compiled-registration", …)`. After the fix
  the test ran in 2.8 s. Regression test:
  `registered_list_kinds::deferred_list_hosts_load_only_when_a_read_meets_a_host_list_kind`
  (a plain read and a built-in list load nothing; a host list kind loads once).
- The `dasherize` function also needed every derived verb inventory updated:
  - `just regen-lifecycle-schema` (`schemas/partials/lifecycle.yaml`)
  - `dasherize` added to the two verb patterns in
    `schemas/partials/md-lifecycle.yaml`
  - six `dasherize` entries in `claudine/registration/{action,lifecycle-events}.yaml`
  - `lifecycle_schema_generation` verb count 131 → 132
  - a `function_binding_registry` row
  - the recursive-schema goldens (`DARKMATTER_BLESS_RECURSIVE_GOLDEN=1`; only
    the verb lists changed)
  - the DMLS `a3_completions.json` contract (`DMLS_UPDATE_GOLDEN=1`; one added
    completion)
  - Claudine's `context_expressions_function_order_snapshot` (one added line)
- `use-darkmatter/SKILL.md` description: `` `kind: list` `` inside a plain YAML
  scalar broke the frontmatter (`mapping values are not allowed`), so it was
  reworded.
- `use-claudine/sequences.md:131` had a pre-existing bare `{{ slug }}` example,
  which `--deny all` publication refused (`dm.expression.undeclared_property`).
  It is now written `{{{ slug }}}`, per the caller-skill convention.

### Rollout checkpoint — gates

All gates ran after every edit was in, with no subagent running.

- Root `just shipped-schemas`: regenerated the Darkmatter and Claudine
  artifacts (Simplified Schema's was unchanged). A final run reported
  `every shipped artifact is current`.
- `darkmatter/`:
  - `just test`: 19035 passed, 10 skipped, `none at or above 5.0s`
  - `just lint`: exit 0
  - `just check-tier-coverage darkmatter`: stranded 0
- `claudine/`:
  - `just test`: 16056 passed, 16 skipped, `none at or above 5.0s`
  - `just lint`: exit 0
  - `just check-tier-coverage claudine`: stranded 0
  - An earlier full run, before the lazy fix and under load 17–19 on 16
    cores, recorded two slow tests:
    - `compose_initialize_staged_boot::the_reviewed_early_catch_shell_trigger_is_refused_on_every_entry_path`:
      5.38 s in the run, 4.87 s alone, so cleared as load-sensitive
    - `level1_provider_overlay_home::every_refused_provider_and_reason_fails_before_the_provider_is_spawned`:
      caused by this phase and fixed, as above
- `simplified-schema/`: `just test` 2698 passed, none slow; `just lint` exit 0.
- Dependents of Darkmatter outside these areas (`research`, `biscuit-icon-cli`,
  `playa-cli`, `biscuit-terminal-cli`, `biscuit-speaks-cli`): `cargo check
  --tests` passed. The changes are additive (a new function, `ListHosts`, and
  `with_list_hosts`), and none of these packages snapshots the function list.
- `just publish-skills` in `darkmatter/` and `claudine/` (repository-built `md`)
  published `use-darkmatter`, `use-dmls`, and `use-claudine`. Checked in the
  published text:
  - `{{ slug }}` and the list sections render as intended
  - `{{{ name }}}` in `use-claudine/lifecycle.md` is an existing fenced
    triple-brace example
- No live registration publication was run; the isolated-home fixtures cover
  it.
- Cross-OS check not run: no path, process, or OS-specific code changed.

### Requirement → test mapping (Phase 6)

| Requirement | Test |
| --- | --- |
| ConEmu composes with the rendered real roster; Wezterm and ConEmu URLs and OS | `conemu_roster::the_apps_step_lists_rendered_roster_rows` |
| optional URL rendered conditionally | `conemu_roster::a_roster_row_without_a_url_is_listed_by_name` |
| `seq.name` guards select the branch | `conemu_roster::the_research_step_omits_the_roster_list` |
| format 3 control: the mapping is refused at `/apps` | `conemu_roster::under_a_format_3_registration_apps_refuses_the_roster_mapping` |
| a Claudine composition renders via its compiled registration | `conemu_roster::claudine_compositions_render_the_roster_from_the_compiled_registration` |
| installed format 3 validates, format 4 renders in `load_data` | `registration_formats::registration_formats_only_format_4_renders_a_sequence_file_in_load_data`, `registered_list_kinds::load_data_returns_the_mapping_of_a_kind_a_format_3_registration_declares`, `registered_list_kinds::load_data_renders_a_registered_list_kind_into_rows` |
| schema-root shadow | `registered_list_kinds::load_data_reads_a_kind_a_schema_root_shadows_as_data` |
| two competing registered definitions | `registered_list_kinds::load_data_refuses_a_list_kind_two_registered_definitions_claim` |
| `dasherize` is the ID token rule; null passes through; type and conversion row | `functions::…::dasherize_is_the_list_id_token`, `transforms_pass_null_through`, `function_binding_registry::rows::dasherize` |
| list hosts load lazily, only for a candidate kind | `registered_list_kinds::deferred_list_hosts_load_only_when_a_read_meets_a_host_list_kind` |

### Definition of Done against public-path evidence

- A built-in list, a registered YAML sequence, and a Claudine reference give
  equal rows. Phases 2–4 cover this with the sequence parity tests. Phase 6
  adds rendering of a registered sequence through `md`'s installed format 4
  route and Claudine's compiled route (`conemu_roster`, `registered_list_kinds`).
- Typed, located errors, grants, limits, and the read set: covered by earlier
  phases. Phase 6 adds `dm.list.invalid_root` naming both competing
  definitions.
- Format 3 still loads; format 4 adds rendering; the embedded and installed
  paths both work: `registration_formats::*`, `conemu_roster::*`.
- The ConEmu document composes with the rendered roster:
  `conemu_roster::the_apps_step_lists_rendered_roster_rows`, on the unchanged
  real roster. The fleet was not edited. Its dry run before and after is
  recorded above, not asserted.
- Public docs, shipped artifacts, and canonical and published caller skills
  reflect the behavior: done above.

Phase 6 is implementation complete, ready for review. All plan tasks are checked
off.

### 2026-12-01 review verification note

The diagnostic choice above had said that an error inside a referenced schema
reported the external pointer with no line or column. Review 1 ran
`md compose <document> --output json` in a fixture home with a local
`kind: list`. The list's `$state`, and then its `$schema`, pointed to a
schema file with an invalid declaration. Both reports carried
`dm.list.invalid_declaration`. Their `data_location` pointed to the reference
in the list file, with the list file's line and column. The external schema
appeared in the message and read set. Claudine's dry run also placed the
diagnostic at the list reference. The decision entry now records the
observed behavior.

### 2026-12-01 second-review verification note

Several entries in `decisions-for-review` still described behavior from before
the first repair. Those entries have been corrected in place:

- Pure declaration slots now resolve in ordinary list reads; they no longer
  require an enclosing slot. Verified with `list_schema_slots`, Claudine's
  `sequence_list_parity` tests, and a direct isolated-home
  `md compose doc.md --output json` run.
- A list's context now admits its declaring checkout, rather than only changing
  its directory. Verified with all six `list_foreign_checkout` tests and the
  Claudine foreign-checkout parity cases.
- Guarded kind lookup now honors schema-root precedence and records its
  dependencies. Verified with `registered_list_kinds` and the headless
  `typed_list_editor` shadow-removal test.
- Malformed referenced schemas now report their own field and proven position,
  with the list reference as a related location. The earlier review note above
  describes the behavior before repair. A fresh direct CLI run reported
  `state.yaml`, `/$schema/name`, line 3, column 9, and related `roster.yaml`
  `/$state`; `list_declaration_sites` and Claudine parity tests also passed.
- Setup and automatic repair now preserve unsupported newer-format registrations
  and report refusal. Verified by the library registration-format and repair
  tests, plus the setup and doctor CLI tests that assert preserved files.
- `dasherize` is implemented, and recursion errors now identify their template
  key. Verified by the roster, generated-ID, cycle, and depth tests and a direct
  ordered-default CLI control. The renderer's metadata allocation also shows
  that IDs depend on earlier IDs, while the final count requires all staged rows;
  the contrary explanation was corrected.

These are corrections to the implementation record, not additional findings.
The phase sections retain their historical verification results.

### 2026-12-01 third-review verification note

Two phase summaries still described the original implementation after their
corresponding decision entries had been corrected. The Phase 2 context summary
said that only the list's directory changed; source admission now also selects
the declaring checkout. The Phase 6 summary said guarded kind lookup saw only
shipped and registered definitions; guarded reads now honor schema-root
precedence and retain refusal or pending outcomes when a required definition
cannot be read. Both summaries are corrected in place.

Verified against `ListAuthority::source_context`, `PreparedList::prepare`, and
`data/load.rs::recognized_list`, and by re-running `list_foreign_checkout`,
`registered_list_kinds`, and the headless `typed_list_editor` suite through
Darkmatter's canonical `just test-slice` recipe. All 133 tests in that review
slice passed; none reached five seconds. This note changes no historical test
result and records no new implementation requirement.
