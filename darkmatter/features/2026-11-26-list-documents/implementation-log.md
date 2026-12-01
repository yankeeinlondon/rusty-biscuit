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
        Rows fail in stages. First every row is checked for shape, name and template defaults; then IDs are given out; then every row is checked against `$state`. A strict render reports the first failure in that order, so a shape error in row 5 is reported ahead of a `$state` error in row 1. Alternative: finish each row (shape, defaults, ID, state) before starting the next. That cannot work as is, because a row's ID depends on the names of every row. If reversed: allocate IDs first and check `$state` inside the per-row loop.
    - |-
        When the list declares the missing requirement key inline in `$schema`, the error points at `/$schema/<key>`; when the requirement comes from a referenced file, it points at `/$schema`. If reversed: always point at `/$schema`.
    - |-
        A `$state` or `$schema` reference is resolved relative to the list file, and a bare name is not searched in the schema roots. This matches what Claudine does for its sequences today. Alternative: also search the schema roots, which would let a list name a shared schema with a bare name. If reversed: add `with_schema_root_lookup()` to the schema preparation in `render.rs`.
    - |-
        Slot templates (`{{ … }}`) inside `$state` are filled only when a slot session is already running on the thread. In ordinary composition they fail as an unresolved slot, reported as `dm.list.invalid_declaration`. Connecting the request's slot session is left to the phase that wires `load_data`. If reversed now: pass the request's `SlotSession` through `ListCaller`.
    - |-
        The list's derived context only changes the base directory to the list's own folder. It does not go through source admission again, because the list is already a file that the caller's `load_data` admitted under the same grants. If reversed: derive the context with `FileResolutionContext::for_source`, which can also pick up a different repository for a list that lives in another checkout.
    - |-
        The spec's example `{{ dasherize(name) }}` names a function that does not exist; the existing one is `kebab_case`, and the tests use it. Alternative: register `dasherize` as an alias. Decide before the docs page for lists is written.
    - |-
        The built-in `list` kind definition (`darkmatter/schemas/list.yaml`) declares `list` as an array of anything; rows are checked by the renderer, not by the definition. It types `template` and `metadata` as plain objects, and `$state` and `$schema` as plain `schema`, so the definition cannot express that `$schema` must not be a union or null; the renderer checks that. It is kept out of the shipped schema namespace, so no `Name@darkmatter:list` exists, and the preparation revision was not bumped. If reversed: tighten the definition when Simplified Schema can say "not a union", or add the file to `SHIPPED`.
    - |-
        `ListError` now stores its fields in a box, so that results carrying it stay small (a clippy rule). As a side effect, some of its builder methods and getters are no longer `const`. This is internal and changes no behavior.
    - |-
        Cycle and depth errors do not yet fill `key` (the template field whose `load_data` call opened the list); that field is filled when `load_data` starts entering lists. Each list costs one iteration visit when it is prepared and one per row.
    - |-
        Fixed in passing: the probe guard broke the `--no-default-features` build of simplified-schema, because the `buffers` import in `select.rs` was gated on the `file` feature. The import is now unconditional; `buffers` itself was never gated.
    - |-
        In `load_data`, the template's outer values come from the evaluator's own lookup, which is passed only to `load_data` through a new `call_function_with_caller` dispatch path; every other function keeps the plain path. The alternative was a thread-local holding the current lookup, which would need `unsafe` or a materialized copy of every caller value. If reversed: replace `call_function_with_caller`/`load_data_with_caller` with that mechanism; the list code is unaffected.
    - |-
        The calling document's isolated keys are worked out lazily (`IsolatedKeys`, created right after schema preparation and computed when the first list is read), from the frontmatter as it stood at that moment. A list read during frontmatter interpolation therefore sees the set from the authored `$schema`, before interpolation. The alternative was to compute the set eagerly. That would resolve the document schema again for every document, even one that never reads a list, and would freeze the set before interpolation for transclusion as well. If reversed: set `options.list_isolated_keys` from `isolated_keys_for` at the body stage, and accept the baseline set for frontmatter-time reads.
    - |-
        When a registered list kind is looked up during a schema-slot or editor read, only the shipped definitions and the registered ones are considered. The schema roots are not searched, because that gate never granted reading them. So a schema-root definition cannot shadow a host list kind on those paths, unless the request supplied its own kind registry. Elsewhere, a registry is built once for each schema-root scope and shared by the request's contexts. These registry reads are not recorded in the read set. The alternative is to route the discovery through the gate and record its reads, which means threading the gate into the registry builder in `simplified-schema`. If reversed: change `recognized_list` in `data/load.rs`.
    - |-
        If kind selection fails for a registered candidate kind (two claims, or an unreadable schema root), the read fails as `dm.list.invalid_root` at `/kind`, carrying the selection error as its cause. It does not fall back to returning the data as written. The alternative was to treat the file as ordinary data, which would hide a registration conflict. If reversed: return `Ok(None)` from the `select_with_registered` error branch in `recognized_list`.
    - |-
        A list failure's diagnostic record gets its line and column by parsing the list text again with the YAML position map. This happens only when a diagnostic is projected, never on success. A failure inside a referenced declaration file, or in a list nested deeper, has a pointer but no line or column, because the call never held that file's text. The row number goes into a `notes` entry (`row N of the list`), since `Diagnostic` has no detail field; `err.detail.row` carries it for lifecycle handlers. If reversed: carry positions in `ListError` itself.
    - |-
        When a template's nested list read fails with a cycle or depth error, the error is passed on whole rather than wrapped in `dm.list.template_expression`. The innermost list whose template made the read sets `source` to itself, `property` to `/template/<key>`, and `key`; the trail still ends at the file that was attempted. The alternative was to keep `source` as the attempted file. If reversed: drop the `with_source`/`at` stamping in `render.rs::stage`.
    - |-
        In a dry run, a template expression that defers makes the whole `load_data` call defer (`ExpressionError::Unavailable`, which `try` does not recover). Before, the row kept the template text as its value. The session now records two deferrals: the template expression and the outer call. The alternative is to suppress the inner one. If reversed: change `PreparedList::evaluate`.
    - |-
        `md schema validate` and DMLS report list structural findings in a new `YamlValidation::list_findings` field. Any finding makes the report invalid. A generic schema problem is dropped only when every pointer it covers also has a list finding. In the CLI JSON output, findings are added to the existing `problems` array with new `code` and `detail` fields, and `kind` maps missing to `missing`, null or wrong type to `type`, and anything else to `invalid`. The alternative was a separate `list_problems` array, which older readers of `problems` would not see. If reversed: change `cli/src/commands/schema/validate.rs` and `cli/schemas/output/schema-validate.yaml`.
    - |-
        The editor's YAML diagnostics place a list finding at the key for an unknown or reserved key, at the mapping that lacks a missing value, and at the value otherwise (an empty `$state: []` is located at the value). This matches how schema problems are located.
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
message-to-agent: |-
    Phase 3 contracts for Phase 4 onward:
    - `load_data` renders lists itself (`data/load.rs::recognized_list`/`render_list`). Claudine should call the renderer directly (`ListDeclaration::from_parts`, `PreparedList::prepare`/`render`/`render_recovering`) with a `ListCaller` over its prepared values, not go through `load_data`.
    - A `ListFailure::List` reached through an expression is `ExpressionError::List(Box<ListLoadError { error, text }>)`. `ExpressionError::list_failure()` returns it, and `ListError::find_in` looks through it, so lifecycle `err.code`/`err.detail` work. `try` recovers it only when `ListError::is_recoverable()`.
    - `ListAuthority` now also carries the caller's isolated keys (`with_isolated_keys(Option<IsolatedKeys>)`, filled from `ComposeOptions.list_isolated_keys` after schema preparation) and a per-scope `KindRegistry` cache (`kind_registry_for`). A Claudine `ListCaller` should apply the same isolated set it uses for child inheritance (`ListCaller::with_isolated`).
    - `YamlValidation::list_findings` (with `list_finding_range`/`list_finding_position`) holds structural findings for `kind: list` and selected registered list kinds; DMLS and `md schema validate` already project them. Editor facts (Phase 5) are not wired.
    - Not done here: the caller skills (`use-darkmatter`, `use-dmls`) do not mention lists yet, and `just publish-skills` was not run. Phase 6 owns that. The spec's `dasherize` still does not exist (`kebab_case` does). An inline `as` object must allow the generated fields; this is documented in `loading-data.md`.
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
  - A list's context is the caller's, cloned, with `cwd` set to the list's directory. It keeps the same slot gate, data runtime and iteration budget.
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
