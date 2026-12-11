---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-12-05-ctx-namespace/spec.md
plan: claudine/features/2026-12-05-ctx-namespace/plan.md
implemented-by: claude/opus
started-phase: 1
decisions-for-review:
    - |-
        Where category origins come from when a namespace schema is read from
        disk. The plan asks that each category annotation keep the file and
        place it was written in through import expansion. Rather than rewrite
        the disk path to resolve already-parsed shapes, preparation still
        resolves from YAML and, only while a namespace document with a
        `categories` list is being prepared, stamps each annotation with its
        source as the import engine expands it (a scoped, thread-local switch;
        all other resolution is untouched). The alternative, carrying parsed
        shapes through the import engine, is a larger refactor of the resolver
        with no observable difference for authors. If the reviewer prefers it,
        `resolve/namespace_categories.rs` stamping and its two hooks in
        `resolve.rs` would be replaced; the error types and tests stay.
    - |-
        How an undeclared or malformed category reaches callers of namespace
        preparation. The spec names the error (`SchemaError::NamespaceCategory`)
        but not the wrapper. It is carried inside the existing
        `NamespaceDocumentError::Invalid` rather than a new
        `NamespaceDocumentError` variant, so existing callers that already
        report `Invalid` show it without changes. A new variant would make the
        case matchable without looking inside, at the cost of touching every
        caller's match. Switching later is a small, mechanical change.
    - |-
        Which extra location an undeclared-category error points at. For an
        annotation inherited from an imported library type, the error's main
        site is the annotation in the library and its `related` site is the
        namespace's own `categories:` list; for an annotation written in the
        namespace itself only the annotation's site is given (the list is in
        the same file a few lines away). Where the source map has no entry for
        a deeply nested position (a union inside a list), the annotation is
        located by searching the enclosing type's text for `category(Name)`.
        Alternatives: always add the list site, or give a less precise site
        for nested unions. Changing either is local to `undeclared()` and
        `annotation_span()` in `resolve/namespace_categories.rs`.
    - |-
        How a related location of a category failure is labeled. The host
        warning, `md schema validate`, and the editor all need a short label
        for the second place ("the namespace's `categories:` list", or "the
        first declaration, `categories[0]`" for a repeated entry). The label
        is produced once, by `CategorySite::related_note()` in Simplified
        Schema, next to the error it describes (as the callable-catalog
        error's related sites already carry a `message`). Alternatives: a
        typed role on the site (`List` / `FirstEntry`) that each surface words
        itself, or wording in Darkmatter only. Changing it touches that one
        method and the label assertions in the host, CLI, and DMLS tests.
    - |-
        What the host warning's compatibility reason says for a category
        failure. The plan asks for the typed error to be kept; the warning's
        published event is the `schema/*` event of that error. The older
        `integration/malformed` facts it replaces still exist on
        `RegistrationReason::NamespaceInvalid`, which now also holds the typed
        error (`category`) and reports `failure: envelope` with `cause` set to
        the category reason (`undeclared_category`, …). A new `failure` token
        (`categories`) was not added, because no event carries these facts
        any more and the `integration/malformed` template enumerates the
        tokens. If a reviewer wants the token, it is one line in
        `namespaces.rs` plus the template's enum.
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - simplified-schema
    - darkmatter
    - claudine
    - darkmatter-cli
    - darkmatter-lsp
source_files_during_phase_2:
    - simplified-schema/lib/src/envelope.rs
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve.rs
    - simplified-schema/lib/src/resolve/namespace_categories.rs
    - simplified-schema/lib/src/shipped/registry.rs
    - simplified-schema/lib/src/simplified/convert.rs
    - simplified-schema/lib/src/simplified/grammar.rs
    - simplified-schema/lib/src/simplified/mod.rs
    - simplified-schema/lib/src/simplified/standalone.rs
    - simplified-schema/lib/src/simplified/types.rs
    - simplified-schema/lib/src/triggers/finding.rs
    - simplified-schema/lib/src/yaml_documents/load.rs
    - simplified-schema/lib/src/yaml_documents/mod.rs
    - simplified-schema/schemas/namespace-schema.yaml
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/namespace_categories.rs
    - darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/user-events/schema/conflict/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - darkmatter/user-events/schema/unknown/event.md
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - claudine/lib/generated/shipped.json
    - claudine/lib/generated/globals.lifecycle.json
docs_updated_during_phase_2:
    - simplified-schema/docs/topics/language/schema-documents.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/validation.rs
    - simplified-schema/lib/src/yaml_documents/semantic.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/locate.rs
    - darkmatter/lib/src/config/registration/namespaces.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/l1/embedded_registration.rs
    - darkmatter/lib/tests/l1/host_namespaces.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - darkmatter/lib/tests/l1/yaml_kind_registry.rs
    - darkmatter/cli/src/commands/schema/validate.rs
    - darkmatter/cli/schemas/output/schema-validate.yaml
    - darkmatter/cli/tests/l1/schema_validate_yaml.rs
    - darkmatter/dmls/src/diagnostics/frontmatter.rs
    - darkmatter/dmls/src/diagnostics/yaml_document.rs
    - darkmatter/dmls/tests/l1/located_diagnostic_guard.rs
    - darkmatter/dmls/tests/l1/registered_error_codes.rs
    - darkmatter/dmls/tests/l1/registered_host_views.rs
    - darkmatter/dmls/tests/l1/yaml_document_session.rs
docs_updated_during_phase_3:
    - darkmatter/docs/cli/schema.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/dmls/docs/diagnostics.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
message-to-agent: |-
    Phase 3 carried namespace category failures to every surface. What
    Phase 4 may need: (1) `RegistrationReason::NamespaceInvalid` has a new
    `category: Option<Box<NamespaceCategoryError>>` field; host refusals of a
    category failure carry its `schema/*` event and related sites through
    `Refusal::with_error`, which now copies a refusal's `related` into the
    event record. (2) `SitePosition::character_column()` and
    `CategorySite::related_note()` (Simplified Schema) are the one column rule
    and related-site label; use them rather than recounting. (3) Whole-file
    namespace category problems are `KindCheck` with
    `ValidationEvidence::NamespaceCategory`; `validation_detail` projects them
    as the schema event. (4) Nothing shipped changed: `just shipped-schemas`
    reported every artifact current, and the Darkmatter and Claudine
    PREPARATION_REVISION bumps are still Phase 4's. (5) In simplified-schema,
    `just test` works (5,217 tests); `just test-slice` there still does not.
---

# Implementation Log for 2026-12-05-ctx-namespace (6 phases)

## Phase 1

Phase 1 records the implementation baseline. It changes no source, docs, or
skills; the only files written are this log and the plan's checkboxes and
frontmatter.

### Prerequisite is in the baseline

`2026-12-05-built-in-schema-registration` (in `darkmatter/fixes/`) has all six
phases checked and `completed-phase: 6` on its log. Its last commits are
`13ac538c3` (embedded namespace preparation), `24c0a5b83` (built-in globals
from embedded namespaces), and `68ecd435d`. Its second review cycle
(`review-iterations: 2`) left about 180 **uncommitted** edits in this
worktree (Darkmatter user-event templates, docs, skills, Claudine and
Darkmatter source). They are not this feature's work and were left untouched;
the only one in this plan's area is a comment-only change to the header of
`darkmatter/registration/partials/context-variables.yaml`. Because of them,
the uncommitted tree is **not** exactly this phase's changes.

The seams rule 1 names are present:

| Seam | Where |
| --- | --- |
| `ctx` namespace declaration | `darkmatter/registration/ctx.yaml` (`description: context captured once at the start of the document's lifecycle`, `$extends: context@./partials/context-variables.yaml`, no `categories`) |
| base `current` declaration | `darkmatter/registration/current.yaml` (same `$extends`) |
| shared type library | `darkmatter/registration/partials/context-variables.yaml` (`types.context`, 100 members, plus `recent-commits`) |
| `fm` isolation | `darkmatter/registration/partials/fm.yaml:38` `ctx: "context(isolated)@./context-variables.yaml"` |
| Claudine extension | `claudine/registration/current.yaml` (`extend: true`; `claudine_pid`, `agent_pid`) |
| built-in assembly | `darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs` |
| catalog from sources | `catalog.rs:401` `GlobalCatalog::from_namespace_sources` |
| embedded preparation | `simplified-schema/lib/src/resolve.rs:525` `prepare_embedded_namespace_document` |
| declaration/member provenance | `catalog.rs:208` `GlobalProvenance`, `GlobalDeclaration::provenance()` |
| old layout gone | `darkmatter/schemas/darkmatter.yaml` and `CURRENT_BASE_PATH` no longer exist |
| still to remove (Phase 5) | `CONTEXT_VARIABLE_GROUPING` and `ContextVariableDescriptor::subsection` in `darkmatter/lib/src/markdown/compose/context/catalog.rs` |
| not yet admitted (Phase 2) | `categories` is absent from `simplified-schema/schemas/namespace-schema.yaml` |

### Original member inventory

Parsed from `types.context` in the shared type. The ordered names equal the
spec's assignment table exactly (100 names, same order, compared by script);
the category column is the spec's planned assignment, not yet in the source.
No member declares a `default(...)`. Flag combinations: `generated, required`
on 69 members, `generated` alone on 30, and `integer` additionally on
`timestamp`, `timestamp_ms` (required) and `cpu_cores` (not required).
Imported `recent-commits` is the type of `recent_commits`; `depends_on` and
`used_by` are `object[]`. The two `current` extension members
`claudine_pid` (`number(integer; min(1); required)`) and `agent_pid`
(`number(integer; min(1)) | null`) are the controls that must stay out of
`ctx` and `claudine context`.

| # | Member | Type | Flags | Default | Planned category | Description |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `cwd` | `string` | `generated` | — | Invocation | Absolute launch directory captured when the composition request began, or null when ambient capture failed. |
| 2 | `self` | `string` | `generated` | — | Document | Absolute canonical native path of the root document, or null for URL and in-memory roots. |
| 3 | `last_updated` | `datetime` | `generated` | — | Document | Filesystem modification time of the root document, or null when unavailable or for URL and in-memory roots. |
| 4 | `hash` | `string` | `generated` | — | Document | The root document's '<frontmatter>-<body>' xxHash of its source as loaded, matching `md hash`, or null for URL and in-memory roots. |
| 5 | `id` | `string` | `generated`, `required` | — | Document | xxHash identifying this execution of the root document: its source, ctx.timestamp_ms, host name, repository name, and a per-execution random nonce. |
| 6 | `sid` | `string` | `generated`, `required` | — | Document | Full hexadecimal BLAKE3 digest of the same inputs as ctx.id. A cryptographic digest, not a secret. |
| 7 | `now` | `datetime` | `generated`, `required` | — | Date and Time | Local date and time in ISO-8601 format. |
| 8 | `now_utc` | `datetime` | `generated`, `required` | — | Date and Time | UTC date and time in ISO-8601 format. |
| 9 | `today` | `date` | `generated`, `required` | — | Date and Time | Local date in ISO-8601 format. |
| 10 | `today_utc` | `date` | `generated`, `required` | — | Date and Time | UTC date in ISO-8601 format. |
| 11 | `yesterday` | `date` | `generated`, `required` | — | Date and Time | Local date for yesterday in ISO-8601 format. |
| 12 | `yesterday_utc` | `date` | `generated`, `required` | — | Date and Time | UTC date for yesterday in ISO-8601 format. |
| 13 | `tomorrow` | `date` | `generated`, `required` | — | Date and Time | Local date for tomorrow in ISO-8601 format. |
| 14 | `tomorrow_utc` | `date` | `generated`, `required` | — | Date and Time | UTC date for tomorrow in ISO-8601 format. |
| 15 | `day` | `string` | `generated`, `required` | — | Date and Time | Full day of week name, local time. |
| 16 | `day_utc` | `string` | `generated`, `required` | — | Date and Time | Full day of week name, UTC. |
| 17 | `day_abbr` | `string` | `generated`, `required` | — | Date and Time | Abbreviated day of week name, local time. |
| 18 | `day_abbr_utc` | `string` | `generated`, `required` | — | Date and Time | Abbreviated day of week name, UTC. |
| 19 | `year` | `string` | `generated`, `required` | — | Date and Time | Current year, local time. |
| 20 | `year_utc` | `string` | `generated`, `required` | — | Date and Time | Current year, UTC. |
| 21 | `month` | `string` | `generated`, `required` | — | Date and Time | Current month as a zero-padded number, local time. |
| 22 | `month_name` | `string` | `generated`, `required` | — | Date and Time | Current month name, local time. |
| 23 | `month_name_abbr` | `string` | `generated`, `required` | — | Date and Time | Abbreviated current month name, local time. |
| 24 | `day_of_month` | `string` | `generated`, `required` | — | Date and Time | Current day of month. |
| 25 | `day_of_month_suffixed` | `string` | `generated`, `required` | — | Date and Time | Current day of month with ordinal suffix. |
| 26 | `time` | `string` | `generated`, `required` | — | Date and Time | Local time in 12-hour format with AM/PM. |
| 27 | `time_military` | `string` | `generated`, `required` | — | Date and Time | Local time in 24-hour format. |
| 28 | `time_utc` | `string` | `generated`, `required` | — | Date and Time | UTC time in 12-hour format with AM/PM. |
| 29 | `time_military_utc` | `string` | `generated`, `required` | — | Date and Time | UTC time in 24-hour format. |
| 30 | `timezone` | `string` | `generated` | — | Date and Time | Local timezone abbreviation, or null when unavailable. |
| 31 | `timezone_offset` | `string` | `generated`, `required` | — | Date and Time | Local UTC offset. |
| 32 | `timezone_iana` | `string` | `generated` | — | Date and Time | Local IANA timezone name, or null when unavailable. |
| 33 | `start_of_week_sun` | `date` | `generated`, `required` | — | Date and Time | Start of the current Sunday-based week, local time. |
| 34 | `end_of_week_sun` | `date` | `generated`, `required` | — | Date and Time | End of the current Sunday-based week, local time. |
| 35 | `start_of_week_mon` | `date` | `generated`, `required` | — | Date and Time | Start of the current Monday-based week, local time. |
| 36 | `end_of_week_mon` | `date` | `generated`, `required` | — | Date and Time | End of the current Monday-based week, local time. |
| 37 | `start_of_week_sun_utc` | `date` | `generated`, `required` | — | Date and Time | Start of the current Sunday-based week, UTC. |
| 38 | `end_of_week_sun_utc` | `date` | `generated`, `required` | — | Date and Time | End of the current Sunday-based week, UTC. |
| 39 | `start_of_week_mon_utc` | `date` | `generated`, `required` | — | Date and Time | Start of the current Monday-based week, UTC. |
| 40 | `end_of_week_mon_utc` | `date` | `generated`, `required` | — | Date and Time | End of the current Monday-based week, UTC. |
| 41 | `season` | `string` | `generated`, `required` | — | Date and Time | Current meteorological season. |
| 42 | `timestamp` | `number` | `integer`, `generated`, `required` | — | Date and Time | Current Unix timestamp in seconds. |
| 43 | `timestamp_ms` | `number` | `integer`, `generated`, `required` | — | Date and Time | Current Unix timestamp in milliseconds. |
| 44 | `utc` | `datetime` | `generated`, `required` | — | Date and Time | Alias for now_utc. |
| 45 | `dow` | `string` | `generated`, `required` | — | Date and Time | Alias for day. |
| 46 | `dow_abbr` | `string` | `generated`, `required` | — | Date and Time | Alias for day_abbr. |
| 47 | `repo` | `string` | `generated` | — | Repository | Repository name from the preferred remote URL, or null when unavailable. |
| 48 | `repo_root` | `string` | `generated` | — | Repository | Absolute repository root path, or null when unavailable. |
| 49 | `branch` | `string` | `generated` | — | Repository | Current local Git branch name, or null outside a repository or at detached HEAD. |
| 50 | `worktree` | `string` | `generated` | — | Repository | Current linked Git worktree name, or null in the main worktree or outside a repository. |
| 51 | `recent_commits` | `recent-commits` | `generated`, `required` | — | Repository | Recent commits of the captured repository, newest first. Each element is one commit rendered exactly as `sniff repo recent-commits --plain` renders it (a multi-line block). `ctx.recent_commits` holds the last 10, captured at the start of execution; `recent_commits(count)` returns the newest `count`, evaluated at call time. Empty outside a repository. |
| 52 | `is_monorepo` | `boolean` | `generated`, `required` | — | Repository | Whether the current repository is a monorepo. |
| 53 | `package_root` | `string` | `generated` | — | Repository | Absolute current package root path, or null when unavailable. |
| 54 | `package_area_root` | `string` | `generated` | — | Repository | Absolute current package area root path, or null when unavailable. |
| 55 | `packages` | `string[]` | `generated` | — | Repository | Package names, or null when unavailable. |
| 56 | `package_areas` | `string[]` | `generated` | — | Repository | Package area names, or null when unavailable. |
| 57 | `current_package` | `string` | `generated` | — | Repository | Current package name, or null when unavailable. |
| 58 | `current_package_area` | `string` | `generated` | — | Repository | Current package area, or null when unavailable. |
| 59 | `area` | `string` | `generated`, `required` | — | Repository | Scoped area name. |
| 60 | `area_description` | `string` | `generated`, `required` | — | Repository | Human-readable scoped area description. |
| 61 | `area_root` | `string` | `generated`, `required` | — | Repository | Absolute scoped area root path. |
| 62 | `current_packages` | `string[]` | `generated`, `required` | — | Repository | Packages under the current directory. |
| 63 | `depends_on` | `object[]` | `generated`, `required` | — | Repository | Workspace-internal package dependencies. Each item is an object with a `package` (string) field and a `dependencies` (string[]) field listing the packages it depends on. |
| 64 | `used_by` | `object[]` | `generated`, `required` | — | Repository | Workspace-internal package reverse dependencies. Each item is an object with a `package` (string) field and a `users` (string[]) field listing the packages that depend on it. |
| 65 | `dirty_files` | `string[]` | `generated`, `required` | — | File Changes | Dirty file paths. |
| 66 | `merge_conflicts` | `string[]` | `generated`, `required` | — | File Changes | Repository-relative paths currently in an unresolved Git index state. |
| 67 | `dirty_source_code_files` | `string[]` | `generated`, `required` | — | File Changes | Dirty source-code file paths. |
| 68 | `staged_files` | `string[]` | `generated`, `required` | — | File Changes | Staged file paths. |
| 69 | `untracked_files` | `string[]` | `generated`, `required` | — | File Changes | Untracked file paths. |
| 70 | `dirty_packages` | `string[]` | `generated`, `required` | — | File Changes | Dirty package names. |
| 71 | `dirty_package_areas` | `string[]` | `generated`, `required` | — | File Changes | Dirty package area names. |
| 72 | `staged_packages` | `string[]` | `generated`, `required` | — | File Changes | Staged package names. |
| 73 | `staged_package_areas` | `string[]` | `generated`, `required` | — | File Changes | Staged package area names. |
| 74 | `current_package_has_staged_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package has staged files. |
| 75 | `current_package_area_has_staged_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package area has staged files. |
| 76 | `current_package_has_dirty_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package has dirty files. |
| 77 | `current_package_area_has_dirty_files` | `boolean` | `generated`, `required` | — | File Changes | Whether the current package area has dirty files. |
| 78 | `programming_languages_in_repo` | `string[]` | `generated` | — | Languages | Programming languages in the repository, or null when unavailable. |
| 79 | `programming_language` | `string` | `generated` | — | Languages | Context-sensitive primary programming language, or null when unavailable. |
| 80 | `package_manager` | `string` | `generated` | — | Languages | Context-sensitive package manager, or null when unavailable. |
| 81 | `docs_readme` | `string[]` | `generated`, `required` | — | Documents | README paths, scope-filtered. |
| 82 | `docs_blast_radius` | `string[]` | `generated`, `required` | — | Documents | Docs with blast_radius frontmatter, scope-filtered. |
| 83 | `docs_drift` | `string[]` | `generated`, `required` | — | Documents | Docs at risk of drift from source changes. |
| 84 | `docs_skill` | `string` | `generated` | — | Documents | Repo-relative path to the best matching skill file, or null when unavailable. |
| 85 | `os` | `string` | `generated` | — | Operating System | Operating system name, or null when unavailable. |
| 86 | `hostname` | `string` | `generated` | — | Operating System | Host name reported by the operating system, or null when unavailable. |
| 87 | `os_distro` | `string` | `generated`, `required` | — | Operating System | Linux distribution name, empty on macOS and Windows. |
| 88 | `os_package_manager` | `string` | `generated` | — | Operating System | Primary system package manager, or null when unavailable. |
| 89 | `os_version` | `string` | `generated`, `required` | — | Operating System | Operating system version. |
| 90 | `memory_total` | `string` | `generated` | — | Hardware | Total system memory in bytes, or null when unavailable. |
| 91 | `memory_used` | `string` | `generated` | — | Hardware | Percentage of memory currently used, or null when unavailable. |
| 92 | `memory_avail` | `string` | `generated` | — | Hardware | Available system memory in bytes, or null when unavailable. |
| 93 | `cpu_cores` | `number` | `integer`, `generated` | — | Hardware | Number of logical CPU cores, or null when unavailable. |
| 94 | `cpu_arch` | `string` | `generated` | — | Hardware | CPU architecture, or null when unavailable. |
| 95 | `gpu` | `string` | `generated` | — | Hardware | GPU device names, or null when unavailable. |
| 96 | `tailnet` | `boolean` | `generated`, `required` | — | Network | Whether any host interface has an address in the CGNAT range 100.64.0.0/10 (Tailscale). Other VPNs and CGNAT ISPs using that range also report true. |
| 97 | `gateway` | `string` | `generated` | — | Network | Primary IPv4 gateway address, or null without a default route or when the default route has no gateway address. |
| 98 | `gateway_v6` | `string` | `generated` | — | Network | Primary IPv6 gateway address, with a %scope suffix for link-local gateways, or null without a default route or when the default route has no gateway address. |
| 99 | `agent` | `string` | `generated`, `required` | — | Agent | The agentic CLI provider being used in the current session. |
| 100 | `model` | `string` | `generated`, `required` | — | Agent | Active model identifier. A composing host can set its resolved model on `ComposeContext`. Otherwise the value comes from the trimmed `MODEL` environment variable, with `default` as the fallback. |

### Baseline test results

All named tests exist and pass on Linux before any change. The new tests are
L1 and exercise CLI output or protocol messages without a visible terminal,
a browser window, or live services.

`just test-slice` refuses to run in `simplified-schema/` (its `just test` does
not go through `_test_local_all`, and quoting a filter through `just test -E`
breaks the recipe's shell). As the prerequisite's phases did, its slice ran as
`cargo nextest run -p simplified-schema --features work-counters,terminal`,
the feature set its `just test` builds.

| Area | Filter | Result |
| --- | --- | --- |
| simplified-schema | `test(/^yaml_schema_envelope::\|^object_composition::\|^shipped_artifacts::/)` | 206 passed |
| darkmatter | `test(/^shipped_artifacts::\|^global_catalog::\|^embedded_registration::/)` | 167 passed |
| darkmatter | `test(/^git_context_integration::\|^fm_namespace_contract::\|^markdown::compose::context::catalog::\|…branch_capture_does_no_history_or_network_work$/)` (includes `projected_descriptors_match_base_schema`, `every_descriptor_has_a_captured_runtime_key`, `capture_shape_matches_projected_type`, `grouping_map_is_total`) | 40 passed |
| darkmatter | `test(/catalog_access_performs_no_capture$/)` (effects, schema about, context catalog) | 3 passed |
| darkmatter | `test(/^host_namespaces::\|^user_event_schema_producers::/)` | 60 passed |
| darkmatter | `test(/^schema_validate_yaml::\|^schema_about::/) \| test(/context_variables_doc_matches_generated_catalog$/)` | 69 passed |
| darkmatter | `test(/^output_commands::/)` | 184 passed |
| darkmatter | `test(/^yaml_document_session::\|^registered_error_codes::\|^current_member_sites::/)` | 85 passed |
| darkmatter | `test(/^lsp_session::/)` | 112 passed |
| claudine | `test(/^context_command::\|^current_boundaries::\|^shipped_artifacts::/)` | 147 passed |
| all three | `just shipped-schemas --check` | fresh (exit 0) |

No test in these slices was marked slow.

`namespace_categories` (Simplified Schema) does not exist yet; Phase 2
creates it.

### Gates

The scope calculator ran on this phase's own files (the plan and this log),
not on `git status`, because the tree also holds the prerequisite's
uncommitted review edits:

```sh
python3 scripts/ci/affected_scope.py \
  claudine/features/2026-12-05-ctx-namespace/plan.md \
  claudine/features/2026-12-05-ctx-namespace/implementation-log.md
```

It returned `packages: ["darkmatter"]`, `change_class: package`
(`changed test input read by package(s) darkmatter`: a Darkmatter test reads
feature documents). The gates were therefore run, for Darkmatter:

- `just test` in `darkmatter/`: 20664 passed, 10 skipped; `L1 run recorded:
  20664 test(s), none at or above 5.0s`
- `just lint` in `darkmatter/`: passed (including the `zed-dmls` wasm check)

Test scope: no source changed, so brackets 1 and 3 are empty (no changed
symbols, no seam change). Bracket 2 is the Darkmatter suite above. No
cross-OS check applies: the phase adds no OS-specific code and changes no
path handling, file-system access, or process spawning; other OSes are left
to the final phase.

Requirement-to-test mapping: this phase changes no behavior, so it adds no
tests. The baseline table above names the existing tests later phases extend
or replace (`grouping_map_is_total` is replaced in Phase 4).

## Phase 2

Phase 2 admits a `categories:` list on `kind: namespace-schema` documents,
checks every `category(...)` a namespace carries against it, and registers
the typed failure with Darkmatter's user events.

### What changed

**Written list (rules 3–4).**

- `simplified-schema/schemas/namespace-schema.yaml` declares optional
  `categories: string[](not-empty)`. `StandaloneSchemaEnvelope` admits
  `categories` on every envelope, and `allowed_keys` and
  `MemberKind::keys` list it for namespaces.
- `member_envelope.rs` now exposes the one raw shape check,
  `written_category_list` (`CategoryListFault`: not a list, empty, or an
  entry that is not a written YAML string). Bundle admission uses it for
  every kind; a namespace's bad entry is refused at its index (`below`).
- `yaml_documents::namespace_category_list_problem` turns that verdict into
  the existing envelope problem kinds (type mismatch at `/categories` or
  `/categories/N`, constraint violation for `[]`). It runs before soft
  conversion in `envelope.rs::admit_with` and in Darkmatter's
  `YamlContract::validate` namespace branch, so `- 5` is refused on every
  path and `- "5"` is the name `5`.
- `NamespaceSchemaDocument.categories: Option<Vec<NamespaceCategory>>`
  (`name`, `description`, one-based `line`, byte `column`), parsed by the
  existing `DocumentChecks::categories`. For a namespace, its blank-name,
  blank-description, and duplicate faults become typed
  `SchemaError::NamespaceCategory` errors (duplicate relates to the first
  entry), and the generic `named_types` category check is skipped (the
  namespace's full preparation owns membership).

**Effective members (rules 5–7).**

- `Constraint::Category` now holds `CategoryAnnotation`: a name plus a
  transient boxed `SchemaConstraintOrigin`. Serde stays the bare string
  (`#[serde(transparent)]`, origin skipped) and equality compares names.
- Stamping: while a namespace with a list is prepared, a thread-local scope
  (`resolve/namespace_categories.rs::stamping`) makes `expand_imports`
  stamp the namespace's own `$schema` and `types` annotations (including the
  no-import path) and makes `ImportEngine::expand_atom` stamp every
  expanded atom with the file that wrote it, before a use-site postfix
  merges. The origin rides on the annotation itself, so it survives
  aliasing, `$extends`, arrays, unions, and stored definitions.
- `namespace_categories::verdict` checks the unexpanded local `types` first,
  then the effective shape and every reachable stored definition (visited
  once), and reports the first undeclared name in traversal order. Both
  `resolve_namespace_document` (hence `prepare_namespace_document`) and
  `prepare_embedded_namespace_document` call the one
  `finish_namespace_categories`.
- Sites are positioned from text resolution already read: the disk path
  wraps resolution in `buffers::recording` (so unsaved `SourceBuffers` are
  what is located), and the embedded path reads the supplied documents and
  shipped sources. An inherited annotation relates to the namespace's
  `categories:` list. An atom nested inside a type string with no spans of
  its own (a union arm inside a list) is located by searching its nearest
  enclosing declaration for the same `category(Name)`.

**Typed error and registration (rule 8, Phase 2 part).**

- `SchemaError::NamespaceCategory(Box<NamespaceCategoryError>)` with
  `NamespaceCategoryReason::{BlankName, BlankDescription, DuplicateName,
  Undeclared}`, a primary `CategorySite` and related sites (each with file,
  authored path, and an optional `SitePosition`: byte span, line, byte
  column, line prefix). Kept apart from `CallableCatalog`.
- Darkmatter `schema_classification` / `schema_detail`:
  `schema/malformed` (`blank_category_name`, `blank_category_description`),
  `schema/conflict` (`duplicate_category`, `name`), `schema/unknown`
  (`undeclared_category`, `category`, `property`, `namespace_file`). The
  three templates register the reasons and fields, and the
  `darkmatter.schema_error` producer contract claims `category` and
  `namespace_file`. Event placement and host/whole-file attachment stay in
  Phase 3.
- `PREPARATION_REVISION` 7 → 8 in `simplified-schema/lib/src/shipped/registry.rs`;
  `just shipped-schemas` regenerated the Simplified Schema, Darkmatter, and
  Claudine artifacts; `just user-event-catalog --write` verified 158
  templates and 172 classifications (no file changed).
- `simplified-schema/docs/topics/language/schema-documents.md` lists the new
  key and gains a short "Namespace categories" section, so the reference does
  not describe the old closed key set. The fuller reference work (diagnostics
  page, host-registration guide, worked fix) remains Phase 6's.

### Requirement-to-test mapping

All new tests are L1 (F1, in-process at the public API) in
`simplified-schema/lib/tests/l1/namespace_categories.rs` (registered in
`tests/l1/main.rs`), plus two Darkmatter L1 tests.

| Requirement | Tests |
| --- | --- |
| Written list kept in order with name, description, line, column; flow list | `namespace_categories::` list-order / flow-list tests |
| Absent, `null`, `~`, bare key → unrestricted (no check) | omitted/null/bare-key tests; `a_namespace_without_a_list_is_not_checked` |
| Invalid shapes (scalar, mapping, `[]`, mixed, every element wrong, null entry, mapping entry) → located admission error, no preparation | invalid-shape tests (pointer `/categories` or `/categories/N`, admission code, nothing prepared) |
| Bundle member refusal names the entry index | member-envelope `below` index test |
| Blank name / blank description | blank-name and blank-description tests |
| Duplicate after trimming, with related site of first entry | `a_trimmed_duplicate_is_refused_with_a_link_to_the_first_entry` |
| Loader document shapes (duplicate key, trailing content, second document, not a mapping) | YAML loader tests |
| `Constraint::Category` serde unchanged | serde round-trip test |
| Exact (case-sensitive) matching of inherited annotations; unreached library type ignored; local override admits | inherited/case/unreached/override tests |
| Direct annotation before and after `[]`; unused local type; nested inline, pattern, list, union, union-in-list; recursive definition | location tests asserting authored path and source text |
| BOM / CRLF / non-ASCII supplied bytes on the embedded entry | supplied-bytes test (column = byte prefix + 1) |
| Disk entry: site in the library that wrote it + related namespace list | `files::an_inherited_annotation_is_located_in_the_file_that_wrote_it` |
| Unsaved `SourceBuffers` are judged and located | `files::an_unsaved_library_buffer_is_judged_and_located` |
| Locating a refusal opens no further source | `files::an_inherited_refusal_opens_no_further_source` (work-counters) |
| Darkmatter kind validation judges the list as written | `yaml_kind_registry::a_namespace_category_list_is_judged_as_written` |
| Darkmatter event classification and fields | `user_event_schema_producers::a_namespace_category_failure_sends_its_reason_and_fields` |

### Gates and test scope

- Bracket 1: `hug blast-radius` was not used; the changed symbols were
  covered by targeted slices instead (`namespace_categories::`,
  `yaml_schema_envelope::`, `object_composition::`, `kind_envelopes::`,
  `member_envelope::`, `embedded_namespaces::`, `callable_catalog_envelopes::`,
  `envelope_admission::`, `shipped_artifacts::`, `envelope_null_carriers::`,
  `input_robustness::`: 334 passed) and the two Darkmatter tests.
- Bracket 2: simplified-schema `just test --no-fail-fast`: 2849 + 2368
  (minimal features) passed, none slow (rerun after the final edits).
- Bracket 3 (the seam changed: new `SchemaError` variant, `Constraint::Category`
  payload type, regenerated shipped artifacts, Darkmatter events): Darkmatter
  `just test --no-fail-fast` 20666 passed, none slow; Claudine
  `just test --no-fail-fast` 17851 passed, none slow.
- Claudine's first full run reported 60 failures and 3 timeouts in CLI tests
  (`tts_prewarm`, `dry_run_*`, `registrations_command`, …; panics such as
  `NotFound` on spawned files). It overlapped my `just lint` runs, which
  rebuilt the binaries those tests spawn. All 63 passed when rerun alone, with
  no code change, and a clean full rerun passed. Recorded as load/rebuild
  interference, not a defect.
- `just lint` passes in simplified-schema, darkmatter, and claudine. Clippy
  first flagged `result_large_err` on a test helper; it now returns
  `Box<NamespaceCategoryError>`.
- Scope calculator over the phase's files: packages claudine, darkmatter,
  simplified-schema, test-toolkit, claudine-cli, darkmatter-cli,
  darkmatter-lsp; change_class `package`, so the gates were required (all run;
  darkmatter-cli/-lsp ran within Darkmatter's `just test`, claudine-cli
  within Claudine's).
- Slow tests: none in any area.
- Cross-OS: this phase adds no `#[cfg]` code and changes no path handling,
  file-system access, or process spawning (it reads texts already recorded
  during resolution), so the cross-OS check is left to the final phase.

## Phase 3

### Preserve Namespace Refusals (done)

- Simplified Schema: `ValidationEvidence::NamespaceCategory(Box<NamespaceCategoryError>)`
  (`validation.rs`). `yaml_documents/semantic.rs::namespace_checks` no longer
  drops the typed cause: a category failure becomes a `KindCheck` problem whose
  evidence keeps both sites, placed at the file's own site (entry or
  annotation) or, for an annotation an imported file wrote, at this file's
  related `categories:` list site. The span is relative to the body, and
  `into_problem` adds the loaded offset (BOM), as for other findings.
- Darkmatter: `validation_detail` projects that evidence as the same
  `schema/*` event the schema error itself selects (new producer contract
  `darkmatter.validation_detail.namespace_category`).
- Host registration: `RegistrationReason::NamespaceInvalid` gained
  `category: Option<Box<NamespaceCategoryError>>`; `locate.rs` places
  `SchemaError::NamespaceCategory` at its own site (`category_site` converts
  the byte column to the character column and drops a BOM from the prefix).
  The `prepare_catalog` refusal adapter in `config/registration.rs` adds the
  related sites (`category_related_label`) and calls the existing
  `Refusal::with_error`, which now carries the refusal's related sites into
  the event record. A namespace refused for an undeclared category keeps its
  read identity, so it still takes part in the duplicate name/extension
  checks. `darkmatter.registration_schema` now lists `schema/conflict` and
  `schema/unknown` (its `into_diagnostic` adds `reference`/`name` to them).
- `located_diagnostic_guard.rs`: `Refusal::with_error` count 1 → 2 (the
  related site construction).
- Tests: `host_namespaces.rs` (positive list, duplicate linked to the first
  entry, inherited refusal from the verified library member with the list as
  related site and the typed event, duplicate-name participation, `current`
  extension against its own list, `ctx` still reserved),
  `embedded_registration.rs` (control + inherited refusal under `<acme>/…`),
  `yaml_kind_registry.rs` (whole-file local and inherited kind checks with
  evidence and their event). The Phase 2 test in
  `user_event_schema_producers.rs` already covers the typed error's event for
  all four reasons; the new whole-file and registration event tests sit beside
  the surfaces they exercise.

### Wave 1 (two parallel subagents, CLI and DMLS; merged and reviewed)

- **Render Validation Findings** (`darkmatter/cli`): `md schema validate`
  adds `at:` and `related:` lines under a category problem's bullet, and the
  structured row gains `code` and `detail` (read from the library's own event
  projection, `document_schema::validation_problem`, so the row and the event
  cannot drift), `location`, and `related` (`{message, file, line, column,
  span}`). The row's `line`/`column` stay in the validated document, and other
  problems keep their envelope unchanged (the 49 existing
  `schema_validate_yaml` tests pass unedited). Output schema
  `cli/schemas/output/schema-validate.yaml` declares `location: source` and
  `related: related-location[]`. It is compiled in with `include_str!` and is
  not a shipped artifact. Tests (one `md` spawn each, the inherited case two):
  `control_a_namespace_whose_annotations_use_its_categories_validates`,
  `a_namespace_category_entry_that_is_not_a_string_exits_1_at_the_entry`,
  `an_inherited_undeclared_category_exits_1_with_its_event_and_both_sites`
  (exit 1; row at `/categories` 4:5; `schema/unknown` detail; location
  `library.yaml` 4:23; related list 4:5; plain output shows both; inputs
  unchanged; the JSON report passes the output contract's `validate_strict`).
  Parity with the host path uses the same literal values as
  `host_namespaces::an_inherited_undeclared_category_is_refused_in_the_library_that_wrote_it`,
  because CLI tests have no cheap in-process host load.
- **Project Editor Findings** (`darkmatter/dmls`): `yaml_document.rs`
  partitions category kind checks out to `category_diagnostic`. It ranges the
  token this file wrote, or (inherited) the importing `categories:` list, with
  `relatedInformation` to the annotation in the library (position from
  `line_prefix` in the client's encoding). `data.user_event` is the `schema/*`
  event located at the annotation in both views. `reported_problems` keeps an
  `Undeclared` kind check even when a standalone envelope error is reported,
  because the envelope never judges annotations. The internal code stays
  `dm.schema.kind_check`, and `diagnostics::user_events::publish` already
  publishes every diagnostic under `data.user_event.code`, so the client sees
  `schema/unknown`. `registration_diagnostic` needed no change. Field
  completion of `category`/`property`/`namespace_file` works from the event
  template alone. Tests:
  `yaml_document_session::an_undeclared_category_is_ranged_in_the_namespace_and_linked_to_the_annotation_that_wrote_it`
  (inherited range + related link + event; unsaved library buffer edit clears
  it; local annotation ranged directly; duplicate entry `schema/conflict`
  linked to the first),
  `registered_host_views::an_inherited_undeclared_category_is_refused_at_the_annotation_and_linked_to_the_list`,
  `registered_error_codes::an_undeclared_category_guard_completes_and_checks_its_detail_fields`,
  and a new `undeclared_category` row in
  `registered_error_codes::record_types::listed_values_complete_and_a_value_outside_the_list_is_flagged`.
  The DMLS `located_diagnostic_guard.rs` lists `category_source` (NoSite: the
  site may be in an imported file whose text DMLS does not hold).
- After the merge, the column rule and related-site label that the library,
  CLI, and DMLS had each written were moved onto Simplified Schema's
  types (`SitePosition::character_column`, `CategorySite::related_note`), so
  all three surfaces count and label the same way.
- Docs: `darkmatter/docs/cli/schema.md` (new "Namespace categories"
  section), `darkmatter/docs/topics/schemas/definition.md` (kind-check table,
  event code exception, JSON output fields; two links the subagent wrote as
  `../../cli/…` rewritten as root paths), `darkmatter/dmls/docs/diagnostics.md`,
  and `darkmatter/docs/topics/host-registration.md` (the `categories` key in
  the closed `namespace-schema` envelope row, which was missing since Phase 2,
  and how a category refusal is reported and fixed).

### Check Diagnostic Parity

The same inherited fixture gives the same facts on every surface: reason
`undeclared_category`, property = the annotation's authored path in the
library, annotation source `library.yaml` 4:23, list source `run.yaml` 4:5
(host warning + event, embedded `<acme>/…` paths, `md schema validate` row,
DMLS range/related/event). Slices run from `darkmatter/`:
`test(/^schema_validate_yaml::|^host_namespaces::|^embedded_registration::|^user_event_schema_producers::/)`
140 passed;
`test(/^yaml_document_session::|^registered_error_codes::|^registered_host_views::|^located_diagnostic_guard::/)`
117 passed; `test(=yaml_kind_registry::a_namespace_category_failure_is_a_located_kind_check_with_both_sites)`
passed. `just user-event-catalog --check`: "Verified 158 embedded user-event
templates and 172 active classifications." `just shipped-schemas` from the
root: "every shipped artifact is current" (no generated file changed).

### Gates and test brackets

- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`):
  `packages` = claudine, darkmatter, darkmatter-cli, darkmatter-lsp,
  simplified-schema, test-toolkit, claudine-cli; `change_class` = package.
  Gates were run.
- Bracket 1: not narrowed with `hug blast-radius`; the targeted slices
  listed above (the modules whose tests exercise each changed seam) served
  as the inner loop instead.
- Bracket 2: `simplified-schema` `just test --no-fail-fast`: 2849 + 2368
  passed. `darkmatter` `just test --no-fail-fast`: 20680 passed, 10 skipped,
  no test at or above 5 s. `just lint` passes in both areas. The edit to
  `darkmatter/docs/topics/schemas/definition.md` landed during the full run,
  so its reader `trigger_spelling_guard::` was rerun: 2 passed.
- Bracket 3 (Claudine, which matches on `ValidationEvidence` and calls
  `prepare_catalog`): `cargo check -p claudine -p claudine-cli --all-targets`
  clean; `just test-slice 'test(/^host_catalog::/)'` 12 passed;
  `test(/^composition::schema::tests::/)` 164 passed;
  `test(/^composition::error::user_events::/)` 46 passed.

### Cross-OS check

Needed: this phase added path comparisons (whole-file "is the site in this
document" checks in `semantic.rs` and DMLS). `just cross-check <pkg> --os
<os>` ran per OS concurrently.

| OS | simplified-schema | darkmatter | darkmatter-cli | darkmatter-lsp | claudine |
| --- | --- | --- | --- | --- | --- |
| Windows (build-win) | 2848 passed | 14514 passed | 3360 passed | 2688 passed | 8133 passed |
| WSL (build-wsl) | 2849 passed | 14581 passed (rerun) | 3382 passed | 2694 passed | 8232 passed |
| macOS (bolt) | 2849 passed | 14582 passed | 3384 passed | 2695 passed (rerun) | 8232 passed |

- macOS, first run: 2 DMLS tests failed
  (`yaml_document_session::an_undeclared_category_is_ranged_in_the_namespace_and_linked_to_the_annotation_that_wrote_it`,
  `registered_host_views::an_inherited_undeclared_category_is_refused_at_the_annotation_and_linked_to_the_list`).
  The expected related URI was built from the `/var/…` temp path, while the
  resolver names an imported file, and registration names the installed
  bundle, by canonical path (`/private/var/…`), as for every other cross-file
  site. Fixed in the tests with `canonicalize_simplified`; macOS rerun
  2695/2695. This is a known trap (`os` skill, `macos.md`), so no skill update.
- WSL `darkmatter` first run never reached its tests
  (`mv: cannot overwrite 'target.hold/target'`), after the first set of
  cross-check loops was stopped (their output filter cut the pipe).
  Rerun: 14581 passed.
- Slow tests (≥ 5 s), all in modules this phase did not touch; no attempt
  made in this phase. None on Linux or macOS. In the per-package cross-check
  runs: Windows `darkmatter-lsp` 25 (Claudine editor parity, schema
  discovery, task guards, `edit_action_editor`, `entry_point_parity`,
  `lifecycle_host_profile::resume_pacing`, 5.0–6.3 s); Windows `darkmatter` 4
  (`error_contract_handlers::every_fact_kept_for_handlers_has_a_type` 5.3 s,
  `host_trigger_merge::a_stored_union_coalesces_with_the_same_written_alternatives`
  5.8 s, `host_trigger_merge::list_item_types_narrow_inside_each_covering_list`
  6.1 s, `schema_enhancements_matrix::raw_schema::raw_json_schema_keyword_matrix`
  7.1 s); WSL `darkmatter-lsp` 9 (`affected_refresh`, Claudine editor parity,
  schema discovery, task guards, resume pacing, `registered_error_codes::container_events::reads::catalog_document`,
  5.1–6.1 s).
