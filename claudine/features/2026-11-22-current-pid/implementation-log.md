---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-11-22-current-pid/spec.md
plan: claudine/features/2026-11-22-current-pid/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - simplified-schema/schemas/namespace-schema.yaml
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/tests/l1/kind_envelopes.rs
    - simplified-schema/lib/tests/l1/object_composition.rs
    - simplified-schema/lib/tests/l1/quote_the_slot.rs
    - darkmatter/lib/src/markdown/schemas/catalog.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/host_namespaces.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/base_schema_end_to_end.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - claudine/registration/current.yaml
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/tests/l1/host_catalog.rs
    - claudine/lib/tests/l1/shipped_artifacts.rs
    - claudine/lib/tests/l1/registration_inventory.rs
    - claudine/lib/tests/l1/claudine_schemas.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/claudine/SKILL.md
packages:
    - simplified-schema
    - darkmatter
    - darkmatter-cli
    - darkmatter-lsp
    - claudine
decisions-for-review:
    - |-
        A host with two or more extensions of `current` refuses every one of them at its `namespace` line. Each member written by more than one extension is also refused at its key, in every file that writes it. The plan said only "refuse each declaration in a duplicate extension". Alternatives: refuse only the later file in bundle-path order, which gives fewer messages but an arbitrary winner; or refuse only at the members, which says nothing when the extensions are disjoint. Changing this touches only `namespaces.rs::duplicate_extensions` and the expected locations in `host_namespaces.rs::a_second_extension_is_refused_on_every_extension_and_each_repeated_member`.
    - |-
        `GlobalCatalog::current_members()` / `current_member()` on a host catalog take the built-in members from Darkmatter's compiled catalog (`GlobalCatalog::darkmatter()`), then add the host's extension. On Darkmatter's own catalog they use its own `current`. The plan asked for a base-first accessor, but not where a host catalog finds its base. The alternative is to copy the base declaration into every host catalog record, which makes records larger and duplicates the base; a record would then need re-checking whenever Darkmatter's context type changes. Reversing this means adding the base to `GlobalCatalogRecord` and regenerating Claudine's artifact.
message-to-agent: |-
    Phase 1 is in place, but nothing reads the new members at runtime yet.
    - Use `GlobalCatalog::current_extension()`, `current_members()` (base first) and `current_member(name)` from `darkmatter/lib/src/markdown/schemas/catalog.rs`. A `CurrentMember` carries its own declaration's `definitions` table and a `CurrentMemberOrigin` (`Base` or `Extension`). Claudine's compiled catalog (`claudine_globals()`) carries the extension. `GlobalCatalog::darkmatter()` and other hosts have none.
    - Installed provenance: `RegisteredHostProfile::namespace("current")` returns a `NamespaceMember` with `extend: true` and `members: Vec<(String, Option<SourcePosition>)>` (1-based key positions in `location`).
    - Not done in Phase 1, needed by DMLS in Phase 2: definition locations for the built-in `current` members (the compiled base's path, `darkmatter/schemas/partials/context-variables.yaml`, and its key positions). Derive them from that partial passively.
    - The `just test` run for `claudine` reports `claudine-cli::l1 doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_both_formats_and_is_left_without_fix` at about 5.0–5.1 s under load. It is 4.39 s alone, and it was already in the slow-test record on HEAD before this phase.
    - Docs and caller skills are untouched; Phase 4 owns them. `darkmatter/docs/topics/host-registration.md` still says `current` cannot be declared, which is now true only without `extend: true`.
---

# Implementation Log for 2026-11-22-current-pid (4 phases)

## Phase 1

Phase 1 prepares the host extension of `current`: the Simplified Schema
`extend` marker, Darkmatter's admission of one extension of `current` per host
and its separate catalog slot, Claudine's `registration/current.yaml`, and the
regenerated artifacts. Nothing reads the new members at runtime yet (Phase 2).

### What changed

- **Simplified Schema**
    - `schemas/namespace-schema.yaml` declares `extend: boolean`.
    - `StandaloneSchemaEnvelope::admits_top_level_key`/`allowed_keys` admit
      `extend` for `namespace-schema` only.
    - `NamespaceSchemaDocument::extend: bool`; the parser reads the authored
      value after soft admission. Only a written YAML boolean is accepted:
      `null`, `~`, a bare `extend:`, `"true"`, numbers, `""`, and collections
      are each refused at the `extend` value.
    - `member_envelope.rs` (the structural admission Claudine's `build.rs`
      shares) admits `extend` and refuses a non-boolean.
    - `recognize_standalone` keeps the loader's position for text that is not
      YAML: a duplicate key, the parser's mark, or a second document's `---`.
      It uses the logic factored out of `yaml_documents/load.rs`
      (`load_error_start`, `duplicate_marks`). `envelope.rs` no longer drops
      that span when it maps the failure to `SchemaError::SchemaDocument`.
- **Darkmatter**
    - `GlobalCatalog` has a separate `current_extension` with
      `current_extension()`, `current_members()` (base first), and
      `current_member(name)`. Each `CurrentMember` carries its own
      declaration's definition table and a `CurrentMemberOrigin`.
    - `GlobalCatalogRecord.current_extension` must be present in the record
      and is `null` when there is no extension.
    - `from_record` refuses an extension before it looks at any base shape.
      The new `from_host_record` checks the extension through
      `check_current_extension`: the root must be `current`, the value one
      object, with no pattern keys and no built-in member.
    - `namespaces.rs::prepare_catalog`
        - accepts `extend: true` only for `current`
        - refuses at its key: a root spread or `$extends`, a pattern or
          catch-all key, and a member that collides with a built-in
        - refuses every extension when there are two, plus each member that
          more than one of them declares, at its key
        - refuses plain `current` at its name, with a hint to write
          `extend: true`
    - `NamespaceMember` records `extend` and each `$schema` member's
      key position (`members`).
    - The digest format is unchanged; the extension file and its imports are
      hashed like any namespace file.
- **Claudine**
    - New `registration/current.yaml` as specified.
    - `shipped.rs::accept_globals` and `prepare_payload` use
      `from_host_record`. They also require the extension to declare exactly
      `CURRENT_EXTENSION_MEMBERS` (`claudine_pid`, `agent_pid`).
    - The fallback `globals_from_sources` picks up the extension through
      `prepare_namespace_catalog` unchanged.
- **Artifacts**
    - Root `just shipped-schemas` regenerated the Simplified Schema,
      Darkmatter, and Claudine `shipped.json` and Claudine's
      `globals.lifecycle.json`. Only the `catalog_hash` changed there, because
      the new namespace file is now hashed.
    - Darkmatter's record has `"current_extension":null`.

### Requirement → test mapping

| Requirement | Tests |
| --- | --- |
| `extend` parser: control, omission and `false`, every invalid shape located | `simplified-schema/lib/tests/l1/kind_envelopes.rs::namespace_extend_mode_reads_written_booleans_only` |
| `extend` is closed on other envelopes | `kind_envelopes.rs::extend_belongs_to_the_namespace_envelope_alone` |
| Payload shapes under extension mode: empty `{}`, import, absent, null, wrong type, bad definition | `kind_envelopes.rs::an_extension_payload_is_judged_as_any_namespace_payload` |
| Document shapes at standalone recognition and member admission: flow/comment control, duplicate key, trailing content, second document | `kind_envelopes.rs::a_malformed_namespace_document_keeps_the_loaders_position` |
| Installed admission: control, selection versus other host and default catalog, import digest, key positions | `darkmatter/lib/tests/l1/host_namespaces.rs::an_admitted_extension_adds_members_to_current_and_declares_no_global` |
| Empty extension | `host_namespaces.rs::an_empty_extension_is_valid_and_adds_nothing` |
| Plain `current` refused | `host_namespaces.rs::current_declared_without_the_extension_form_is_refused_at_its_name` |
| Extension of another root refused | `host_namespaces.rs::extension_mode_on_any_other_root_is_refused_at_extend` |
| Built-in collision refused | `host_namespaces.rs::an_extension_member_colliding_with_a_built_in_is_refused_at_its_key` |
| Pattern key and `$extends` refused | `host_namespaces.rs::an_extension_must_name_every_member` |
| Second extension, disjoint or with a repeated member | `host_namespaces.rs::a_second_extension_is_refused_on_every_extension_and_each_repeated_member` |
| Installed-member YAML ingress keeps the loader's line for a duplicate key, trailing content, and a second document; a quoted boolean is refused | `host_namespaces.rs::an_installed_extension_with_malformed_yaml_keeps_the_loaders_position` |
| Record write/read/write/read round trip; built-in record writes `null` and refuses an extension; the entry is required | `host_namespaces.rs::an_extension_record_round_trips_and_a_built_in_record_refuses_one` |
| Record mismatches: another root, a built-in member, not an object | `host_namespaces.rs::an_extension_record_breaking_the_rules_is_refused_at_its_entry` |
| Claudine's compiled catalog: the two members, their types, base-first order; `ctx` and the default catalog unchanged | `claudine/lib/tests/l1/host_catalog.rs::current_is_extended_with_the_two_pid_members` (plus the updated namespace/digest lists) |
| Artifact freshness and agreement between compiled and installed | existing `shipped_artifacts.rs`, `host_catalog.rs::lifecycle_artifact::*`, `registration_inventory.rs`, `host_publication.rs` (all pass with the new member) |

### Test drift fixed

Existing tests that enumerate registration members or pinned old behavior were
updated:

- `registration_inventory.rs`, `claudine_schemas.rs`,
  `darkmatter/lib/tests/l1/base_schema_end_to_end.rs`,
  `darkmatter/dmls/tests/l1/claudine_schema_discovery.rs` (array length 20 to
  21), and `darkmatter/cli/tests/l1/claudine_schema_bundle.rs` list
  `current.yaml` beside `seq.yaml`.
- `shipped_schema_corpus.rs` classifies `current.yaml` as a global catalog
  that uses `null`.
- `simplified-schema/lib/tests/l1/object_composition.rs` and
  `quote_the_slot.rs` asserted that a second document or an unrelated decode
  failure had no span. The plan now requires a position there, so they assert
  the loader's mark instead: a second document is located at its `---`, and
  a decode failure is a zero-width mark rather than a slot.

### Gates

- Simplified Schema: `just test` passed (2680 L1 + 2255 minimal, none ≥ 5 s);
  `just lint` is clean.
- Darkmatter area: `just test` passed (18794 tests, none ≥ 5 s); `just lint`
  is clean after factoring a test's fn-pointer type alias.
- Darkmatter CLI and DMLS: the targeted tests that read Claudine's
  registration passed (167).
- Claudine area:
    - `just test` passed: 15786 tests, 16 skipped.
    - One test was marked slow: `claudine-cli::l1 doctor::a_changed_bundle_darkmatter_refuses_is_an_error_in_both_formats_and_is_left_without_fix`
      at 5.092 s in the package run. The host load average was 17.9–19.6 on
      16 cores. Alone it measured 4.389 s (load 7.8), so it is cleared under
      the loaded-host rule.
    - This slowness is pre-existing: the slow-test record lists it on earlier
      commits, including HEAD `060055e49` before this phase. This phase does
      not touch the doctor's code path. Its cost is two doctor spawns that
      each judge the whole published bundle.
    - `just lint` is clean, and `just check-tier-coverage claudine` reports
      0 stranded.
- Dependents:
    - `cargo check --workspace --all-targets` is clean.
    - No package outside Simplified Schema, Darkmatter, and Claudine calls the
      changed functions or types (checked with `rg`). The Darkmatter area's
      `just test` already ran the CLI (2725) and DMLS (1213) suites.
- The gates were not skipped: `affected_scope.py` is not needed to decide
  that, because the phase changed compiled source in three packages.

### Notes

- The plan put the installed-admission tests in
  `host_registration{,_snapshot}.rs`. They live in `host_namespaces.rs`
  instead, beside the existing namespace admission matrix, in the same `l1`
  binary.
- The plan's `member_kind` concern (the location of a YAML load error) was
  already handled: `member_kind` maps `load_yaml_document`'s span through
  `locate::schema_error`.
  `an_installed_extension_with_malformed_yaml_keeps_the_loaders_position`
  pins the line for a duplicate key, trailing content, and a second document.
- Member key positions are located through the loaded YAML
  (`locating_problem(["$schema", key])`, adjusted to the key's start), rather
  than through the payload's `SchemaSourceMap`. The result is the same
  position, and the code is the one the file already uses for `namespace`.
- The `claudine` repo skill now has a short note about `current.yaml` and the
  extension accessors.
