---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-12-05-ctx-namespace/spec.md
plan: claudine/features/2026-12-05-ctx-namespace/plan.md
implemented-by: claude/opus
started-phase: 1
decisions-for-review: []
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages: []
message-to-agent: |-
    Phase 1 only recorded the baseline; no source changed. Three things to know.
    (1) The worktree holds about 180 uncommitted edits from the prerequisite
    2026-12-05-built-in-schema-registration's second review cycle (Darkmatter
    user-event templates, docs, skills, some Darkmatter/Claudine source, and a
    comment-only header edit to darkmatter/registration/partials/context-variables.yaml).
    They are not this feature's work: preserve them, and do not treat
    `git status` as "this phase's changes" when running scripts/ci/affected_scope.py;
    pass your own changed files instead.
    (2) `just test-slice` does not work in simplified-schema/ (and `just test -E '...'`
    breaks on the filter's parentheses). Use
    `cargo nextest run -p simplified-schema --features work-counters,terminal -E '<filter>'`,
    which is the build its `just test` uses.
    (3) The 100 members of types.context match the spec's table name-for-name and
    in order; the full inventory (type, flags, description, planned category) is
    in this log under Phase 1 for the Phase 4 equality check.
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
