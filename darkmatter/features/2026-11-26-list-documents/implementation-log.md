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
message-to-agent: |-
    Phase 1 contracts for Phase 2 onward:
    - errors: `darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason, LIST_DIAGNOSTIC_CODES}`. Build with `ListError::new(code, message).with_source(..).at(pointer).with_row(..)...`, then wrap it in any error chain; `MdDiagnostics` finds it with `ListError::find_in`. Every new failure site must use one of the 11 codes; add a detail field only through `ListErrorCode::detail` + `ListError::detail` together.
    - list metadata: `simplified_schema::member_envelope::ListRendering` (rows_property, execution_keys, reserved_keys, execution_only_keys, reserved_template_keys). Registered lists: `RegisteredHostProfile::list_kinds()` -> `RegisteredList { source, kind, rendering: Arc<ListRendering> }`; per request `RegisteredHosts::list_kind(&RegisteredSource)` after `YamlContract::registered()` (shadowing respected) and `list_kind_names()` as a cheap candidate set.
    - test fixtures: `host_fixtures::Bundle::with_format(4)`; registration refusals are located at the value.
    - Claudine still publishes format 3; Phase 4 moves its embedded bundle to 4.
    - The docs sections "Format 4: list kinds" (host-registration.md) and "List errors" (loading-data.md) carry **Planned** notes for the readers and producers not built yet; remove them as those land.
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
