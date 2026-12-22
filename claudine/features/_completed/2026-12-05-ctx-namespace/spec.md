---
kind: feature
created: 2026-12-05
status: finalized-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-06
review-iterations: 2
implemented: true
implemented-by: claude/opus
depends-on:
    - 2026-12-05-built-in-schema-registration
related:
    - 2026-07-08-single-sourcing-schema
    - 2026-11-22-current-pid
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
open-rulings: []
ready: true
human-review: false
---

# Derive `ctx` categories from its namespace schema

## Why this exists

Markdown authors use `ctx` to read facts about a composition request, such as
the current Git branch. `claudine context` lists these variables from
Darkmatter's context schema. A separate Rust table assigns each variable a
category and subsection for display.
[`CONTEXT_VARIABLE_GROUPING`](darkmatter/lib/src/markdown/compose/context/catalog.rs)

The CLI starts a new table whenever either label changes. For example, **File
Changes — Conflicts** falls between two **File Changes** tables. Adding or
moving a variable also requires editing the Rust table. Simplified Schema
already supports `category(Name)` as a property annotation and an ordered
`categories:` list for documentation. Reuse both for the context report so an
edit to a variable's category takes effect from its schema declaration.

Darkmatter's built-in globals are being moved to individual namespace
declarations by `2026-12-05-built-in-schema-registration`. That work establishes
`darkmatter/registration/ctx.yaml` as the declaration of the built-in `ctx`
namespace. This feature completes that declaration with categories and makes
`claudine context` a presentation of the prepared namespace.

## Outcome

The built-in `ctx` namespace declares the headings and their display order.

```yaml
# darkmatter/registration/ctx.yaml
kind: namespace-schema
namespace: ctx
description: Context captured for a composition request.
categories:
    - Invocation
    - Document
    - Date and Time
    - Repository
    - File Changes
    - Languages
    - Documents
    - Operating System
    - Hardware
    - Network
    - Agent
$schema:
    $extends: context@./partials/context-variables.yaml
```

The shared context type assigns each property to one of those headings.

```yaml
# darkmatter/registration/partials/context-variables.yaml
kind: schema
types:
    context:
        cwd: "string(generated; category(Invocation)) -> Absolute launch directory captured when the composition request began, or null when ambient capture failed."
        today: "date(generated; required; category(Date and Time)) -> Local date in ISO-8601 format."
        branch: "string(generated; category(Repository)) -> Current local Git branch name, or null outside a repository or at detached HEAD."
        merge_conflicts: "string[](generated; required; category(File Changes)) -> Repository-relative paths currently in an unresolved Git index state."
```

`claudine context` and `claudine context --values` then show one **File Changes**
table containing `merge_conflicts` beside the other file-change properties.

## Rulings

Decided by the author on 2026-12-05.

1. **The `ctx` namespace is the source of truth for presentation grouping.**
   Its ordered `categories:` list supplies the categories, and each resolved
   property supplies its own `category(...)`. Remove the Rust grouping table.
2. **Each category gets one table.** Remove the six existing subsection labels.
3. **Category order and property order are declarative.** Categories use
   `categories:` order. Properties retain their resolved declaration order
   within a category, including when they were declared apart.
4. **`ctx` remains a Darkmatter built-in.** Its declaration in
   `darkmatter/registration/ctx.yaml` supplies Claudine's report.
5. **`ctx` and `current` continue to share their base member declarations.**
   The categorized properties stay in the shared context type library rather
   than being copied into two namespace files.

## Ownership and dependency

Claudine, `md`, and the Darkmatter Language Server (DMLS) consume Darkmatter's
built-in `ctx` declaration. Host registration continues to reserve `ctx` for
Darkmatter, for both ordinary declarations and extensions.

Implement this feature after the namespace relocation and catalog preparation
in `2026-12-05-built-in-schema-registration` land. Implement and verify it on
that layout, where `ctx.yaml` and the shared type library are both embedded in
Darkmatter from `darkmatter/registration/`. The example illustrates the new
annotations. Carry forward the dependency's namespace description and the
existing property declarations when applying them.

Both `ctx` and the base `current` namespace import the shared `context` type.
The library owns each member's `category(...)` annotation, so the two roots
resolve the same members. The ordered `categories:` list belongs to the `ctx`
namespace alone. It is separate from the member shape used to check that the
two roots agree. Keep namespace declarations as catalog inputs and the shared
library as the named-type import source.

**Reader's note.** This feature intentionally replaces the Rust grouping
decision in `2026-07-08-single-sourcing-schema`. Moving those labels changes how
reports present context variables. Keep their types, values, and declaration
order, and migrate the report renderers and their generated reference together
so the documentation changes with the commands.

The shared type also supplies the `ctx` property in the built-in frontmatter
schema. JSON Schema derived from that property, from `current`, or from other
imports of the shared type can therefore carry the new documentation
annotations. Preserve the frontmatter property's `isolated` constraint and
the validation rules for the shared type. Only the built-in `ctx` namespace
supplies report categories in display order.

## Simplified Schema contract

### Categories on namespace documents

Allow optional `categories:` in the closed `namespace-schema` definition,
standalone parser, and host-bundle admission. Keep the entries in authored order
on the parsed and prepared namespace. Reuse Simplified Schema's rules for
parsing an entry as `Name` or `Name -> description`. Trim the name and
description and reject a blank name, a blank description after `->`, and a
duplicate name after trimming. An omitted or `null` list leaves category names
unrestricted. A present list must be nonempty and contain only written YAML
strings. Reject `- 5` at its entry and accept `- "5"` as the name `5`. Check
the written values before any schema coercion so checking a file directly
agrees with registering the same file in a bundle. Existing rules for other
document kinds stay in place.

When the list is present, compare names exactly and case-sensitively. Check
annotations written in local `types`, including unused declarations, and in
the effective `$schema` after resolving imports and `$extends`. Include nested
properties, patterns, list elements, union alternatives, and named definitions
reached by those members. Visit a recursive definition without following it
indefinitely. Check the annotations that survive composition in the namespace's
effective schema. An unrelated declaration in an imported library, or an
imported annotation replaced by a local member, adds no requirement to the
namespace's list. For example, a shared type's effective
`category(Repository)` is accepted under `- Repository` and refused under
`- repository`.

Put these checks in Simplified Schema's shared namespace preparation path so
`md schema validate`, DMLS, installed and embedded host registration, and
Darkmatter's built-in preparation agree. A host's `extend: true` declaration
checks its added members against its own list, independently of the built-in
namespace. Categories stay optional for host namespaces and for the base
`current`. The rules for requiring a category on each direct built-in `ctx`
member belong to Darkmatter's built-in catalog admission.

Category constraints use the existing `x-darkmatter-category` JSON Schema
annotation. They do not change property presence, null handling, coercion,
defaults, or runtime values.

### Prepared catalogs and artifacts

Darkmatter normally loads a generated copy of the prepared catalog that ships
with the binary. Store each namespace's categories beside its resolved members
and retain their source locations. Persist the category field explicitly,
using `null` for a namespace that omits the list. Both the artifact reader and
the embedded-source preparation enforce the built-in `ctx` rules and yield
the same category names, descriptions, order, annotations, and locations.
On a stale or invalid catalog section, use the existing embedded-source
fallback. Generation prepares from the embedded sources even when the candidate
artifact is stale. Keep the revision, declared inputs, and freshness checks in
step with the revised record. Use the existing artifact dependency chain for
Simplified Schema, Darkmatter, and Claudine.

Prepare the metadata once at the existing catalog scope. Reading it requires
no checkout, host discovery, network access, or live values. Preserve the
existing checks that count preparation and capture work where they cover
these boundaries. Grouping the existing members requires no performance spike.

## Context descriptor contract

Darkmatter describes each context property for the reports and editor. Derive
the descriptor's category from the resolved property and remove its public
`subsection` field and the Rust grouping table. Migrate callers and assertions
that read `subsection` to use or check `category`. Continue to project names,
types, descriptions, constraints, and defaults from the resolved member
declarations. [ContextVariableDescriptor](darkmatter/lib/src/markdown/compose/context/catalog.rs)

Keep Darkmatter's descriptor list in declaration order for callers that
enumerate properties. Expose an ordered group view from the same catalog for
the reports. Each nonempty group follows the namespace list, and its
properties follow declaration order. Keep the existing check that descriptor
names and captured runtime keys match in both directions.
[context_variable_descriptors()](darkmatter/lib/src/markdown/compose/context/catalog.rs)

Require the built-in `ctx` declaration to supply a category list and exactly
one listed category on each direct member. For a list property such as
`merge_conflicts`, count its property-level annotation regardless of how the
schema stores constraints before and after the array suffix. A category on a
nested property cannot satisfy this requirement for its parent. Enforce the
rule before publishing a prepared catalog so report consumers receive a
complete grouping.

The initial assignments preserve the existing top-level categories. This
table records the intended migration from the Rust grouping table.

| Category, in display order | Members |
| --- | --- |
| Invocation | `cwd` |
| Document | `self`, `last_updated`, `hash`, `id`, `sid` |
| Date and Time | `now`, `now_utc`, `today`, `today_utc`, `yesterday`, `yesterday_utc`, `tomorrow`, `tomorrow_utc`, `day`, `day_utc`, `day_abbr`, `day_abbr_utc`, `year`, `year_utc`, `month`, `month_name`, `month_name_abbr`, `day_of_month`, `day_of_month_suffixed`, `time`, `time_military`, `time_utc`, `time_military_utc`, `timezone`, `timezone_offset`, `timezone_iana`, `start_of_week_sun`, `end_of_week_sun`, `start_of_week_mon`, `end_of_week_mon`, `start_of_week_sun_utc`, `end_of_week_sun_utc`, `start_of_week_mon_utc`, `end_of_week_mon_utc`, `season`, `timestamp`, `timestamp_ms`, `utc`, `dow`, `dow_abbr` |
| Repository | `repo`, `repo_root`, `branch`, `worktree`, `recent_commits`, `is_monorepo`, `package_root`, `package_area_root`, `packages`, `package_areas`, `current_package`, `current_package_area`, `area`, `area_description`, `area_root`, `current_packages`, `depends_on`, `used_by` |
| File Changes | `dirty_files`, `merge_conflicts`, `dirty_source_code_files`, `staged_files`, `untracked_files`, `dirty_packages`, `dirty_package_areas`, `staged_packages`, `staged_package_areas`, `current_package_has_staged_files`, `current_package_area_has_staged_files`, `current_package_has_dirty_files`, `current_package_area_has_dirty_files` |
| Languages | `programming_languages_in_repo`, `programming_language`, `package_manager` |
| Documents | `docs_readme`, `docs_blast_radius`, `docs_drift`, `docs_skill` |
| Operating System | `os`, `hostname`, `os_distro`, `os_package_manager`, `os_version` |
| Hardware | `memory_total`, `memory_used`, `memory_avail`, `cpu_cores`, `cpu_arch`, `gpu` |
| Network | `tailnet`, `gateway`, `gateway_v6` |
| Agent | `agent`, `model` |

Remove the subsection labels **Aliases**, **Git**, **Packages**, **Scope**,
**Conflicts**, and **Flags**. Keep their members in place in the shared type.

## `claudine context` presentation

The default report and `--values` use the same ordered group view. Render
one table per nonempty group under the category name, using the existing
terminal components, shared column widths, formatting, and footers. The
default report shows **Property**, **Type**, and **Description**. The values
report shows **Property**, **Type**, and **Value** from one live capture. For
example, `dirty_files`, `merge_conflicts`, and `dirty_source_code_files` appear
in that order in the same **File Changes** table. Category descriptions are
available in the catalog for documentation consumers.

## Other consumers

- `md schema about -v` renders one heading per nonempty context category in the
  terminal, Markdown, and HTML outputs. The command
  `md schema about -v --output markdown` includes one **Repository** heading
  with a flat list of its properties. Use the same grouping as Claudine and
  regenerate the marked context reference in Darkmatter's docs from that
  renderer. Formatted output still shows the context section only with `-v`.
- Structured `md schema about` output always includes the context section. Its
  `context_variables` entries stay flat with the existing `category` detail.
  Their order follows the report's category order and then member declaration
  order. Document the order explicitly for scripts. They can continue to read
  the same fields and use property names to find individual entries.
- DMLS completion, hover, expression checking, and source navigation continue
  to use the resolved `ctx` members in declaration order. In a checkout with
  the shipped sources, navigation to `ctx.branch` reaches its declaration in
  the moved shared type library. Report categories do not participate in
  expression checking or completion for `ctx` members.
- Base `current` and `ctx` still have equal resolved member shapes. Claudine's
  `current.yaml` continues to add only `claudine_pid` and `agent_pid`; neither
  PID appears in `claudine context`.
- Keep the existing demand-driven capture rules. For example, `ctx.branch`
  and `ctx.recent_commits` share a display heading, but reading only the branch
  still skips collecting commit history.

## Failure behavior

Use the existing schema and registration diagnostic paths. Preserve each
category failure's typed reason and site through whole-file validation and
host registration so `md` and DMLS can report the same problem. Use the
existing envelope errors for a wrong list or entry type and an empty list.
Report a blank name or description at its entry. For a duplicate category
name, report the second entry with a link to the first.

Classify an unknown category as `schema/unknown` with
`detail.reason: undeclared_category` and string fields `detail.category`,
`detail.property`, and `detail.namespace_file` for the category name, the
authored member path, and the namespace file whose list was checked. Locate
the annotation in the file that wrote it. For an inherited annotation, relate
it to the importing namespace's `categories:` list. A diagnostic shown in
the importing editor buffer should also let the author navigate to that
annotation. Carry the locations from resolution using the sources it already
read. Give DMLS the registered detail contract.
Show how to fix this error using both locations, and how a lifecycle handler
receiving the event can match `err.code == 'schema/unknown'` and
`err.detail.reason == 'undeclared_category'`.

Built-in catalog preparation reports a missing `ctx` list at the namespace
file and a missing or repeated member annotation at the member declaration.
These are errors in shipped schema sources or their prepared data. An
artifact missing the required fields or failing the category checks follows
the existing catalog refusal and fallback path.

## Non-goals

- Adding, removing, renaming, retyping, or changing the value of any context
  variable.
- Changing when `ctx` or `current` is captured, refreshed, or memoized.
- Adding categories to every other built-in or Claudine namespace.
- Letting users supply presentation categories through configuration.
- Replacing subsections with another hierarchy, such as `group(...)`,
  dot-separated category names, or nested tables.
- Changing the `--expressions` or `--side-effects` reports.
- Adding examples, category-description prose, filters, or search to
  `claudine context`.

## Acceptance criteria

1. `darkmatter/registration/ctx.yaml` is the built-in `ctx` namespace
   declaration and declares the eleven categories in the order above. Every
   shared context property has exactly one listed `category(...)` and matches
   the initial assignment above.
2. Simplified Schema accepts a namespace with categories and preserves their
   names, descriptions, and order. Cover omitted and `null` lists, an empty
   list, a wrong list or entry type, a blank name or description, and a duplicate
   name. Use a schema with a direct annotation, a local type, and an imported
   type to check exact matching, the effective schema after an override, and
   the annotation's source location. Exercise a reachable recursive definition
   and an unrelated declaration in the imported library. Use the same invalid
   inherited category in whole-file and host-registration fixtures to verify
   that the CLI and DMLS report the registered reason and both locations.
3. The prepared artifact and embedded-source fallback expose identical
   descriptors, ordered categories, and declaration locations without a
   checkout. Refuse an outdated catalog section or one with invalid category
   data. Reject a missing built-in list and a missing or repeated member
   annotation during source preparation. Check that reading the catalog
   performs no runtime capture.
4. The Rust grouping table and public `subsection` field are removed. Check
   projected categories against the prepared schema and retain the existing
   checks for runtime keys, declaration order, types, and flags.
5. Both Claudine reports render every descriptor exactly once in one table per
   nonempty category. Use a fixture where two properties in one category have
   a property from a different category between them in the schema. Check that
   matching properties share a table and retain their relative order. Check
   that a declared empty category is omitted. The values report retains its
   existing value formatting and one-capture check.
6. `md schema about` renders the same order in the verbose terminal, Markdown,
   and HTML context references and in the flat structured context entries.
   Verify the headings and row order, the structured field layout, and the
   generated documentation block. DMLS still completes and checks the same
   `ctx` members and navigates to the shared member declarations.
7. Base `current` and `ctx` have equal resolved shapes. Claudine still adds
   `claudine_pid` and `agent_pid` under `current` alone. A host declaration or
   extension of `ctx` remains refused. Check that the built-in frontmatter's
   `ctx` property retains its isolation and validation behavior.

From the root, regenerate the shipped artifacts with `just shipped-schemas`.
Run `just shipped-schemas --check`, `just test`, and `just lint` in each of
`simplified-schema/`, `darkmatter/`, and `claudine/`. Use the repository's
normal CI scope and environment rules for cross-platform verification. Run
`just user-event-catalog --check` in `darkmatter/` after updating the registered
diagnostic contract.

## Documentation drift

Update the reference pages and skills with the implementation.

- In `claudine/docs/topics/state-management/context-variables.md`, show how to
  add `category(File Changes)` to a shared property and where to edit the list
  when adding a heading. Replace the Rust grouping-table instructions.
- In `darkmatter/docs/topics/state-management/context-variables.md`, regenerate
  the marked context reference and explain where the built-in `ctx` heading
  order and the shared member declarations live. In `darkmatter/docs/cli/schema.md`,
  document which output modes show the context section and their ordering.
- Update the Darkmatter schema and host-registration guides and the
  Simplified Schema schema-document, type, custom-vocabulary, and diagnostics
  references. Show a namespace importing a property with `category(...)`,
  where the namespace lists the name, and what to fix when they disagree.
- Update affected repository and caller skills and any area overview that
  describes the old grouping. Publish changed caller skills with
  `just publish-skills` in Claudine and Darkmatter and inspect examples for
  unintended interpolation.