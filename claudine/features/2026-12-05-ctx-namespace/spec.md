---
kind: feature
created: 2026-12-05
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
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
---

# Derive `ctx` categories from its namespace schema

> **This is a draft.** The source of truth and presentation rules are settled by
> the rulings below. Exact Rust API names are implementation choices.

## Why this exists

`claudine context` gets each variable's name, type, description, constraints,
and declaration order from Darkmatter's context schema, but its headings still
come from a second source: the Rust `CONTEXT_VARIABLE_GROUPING` table in
`darkmatter/lib/src/markdown/compose/context/catalog.rs`.

That table assigns both a `category` and a `subsection`. The CLI starts a new
table whenever the pair changes. This produces presentation such as **File
Changes**, **File Changes — Conflicts**, another **File Changes**, **File
Changes — Packages**, and **File Changes — Flags**, even though all of these are
one logical category. Adding or moving a variable requires a matching Rust edit,
and the `grouping_map_is_total` test exists only to keep that duplicate taxonomy
in step with the schema.

Simplified Schema already has the required presentation metadata:
`category(Name)` attaches a category to a property without changing validation,
and a schema document's ordered `categories:` list gives documentation a stable
category order. The context catalog should use those facilities instead of
maintaining a Rust grouping map.

Darkmatter's built-in globals are being moved to individual namespace
declarations by `2026-12-05-built-in-schema-registration`. That work establishes
`darkmatter/registration/ctx.yaml` as the declaration of the built-in `ctx`
namespace. This feature completes that declaration with categories and makes
`claudine context` a presentation of the prepared namespace.

## Outcome

A contributor changes the context report where the namespace is declared:

```yaml
# darkmatter/registration/ctx.yaml
kind: namespace-schema
namespace: ctx
description: Context captured once at the start of a composition run.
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

The shared context type assigns each property to one of those categories:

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
There is no **Conflicts** subsection and no second general **File Changes**
table.

## Rulings

Decided by the author on 2026-12-05.

1. **The `ctx` namespace is the source of truth for presentation grouping.**
   Its ordered `categories:` list supplies the categories, and each resolved
   property supplies its own `category(...)`. No Rust grouping sidecar remains.
2. **Subsections are removed, not relocated.** The six existing subsection
   labels are discarded. All properties in one category share one table.
3. **Category order and property order are declarative.** Categories use
   `categories:` order; properties retain their resolved declaration order
   within a category. Adjacent declarations are not a grouping requirement.
4. **`ctx` remains a Darkmatter built-in.** The declaration is
   `darkmatter/registration/ctx.yaml`; Claudine consumes it and does not
   register a competing host namespace.
5. **`ctx` and `current` continue to share their base member declarations.**
   The categorized properties stay in the shared context type library rather
   than being copied into two namespace files.

## Ownership and dependency

`ctx` is a Darkmatter built-in global. Its declaration belongs in
`darkmatter/registration/ctx.yaml`, not in `claudine/registration/`. Claudine is
a consumer of that built-in declaration, just as `md` and DMLS are. Do not add a
Claudine host namespace named `ctx`, and do not relax the existing rule that
refuses a host's ordinary declaration of a reserved Darkmatter root.

This feature starts after `2026-12-05-built-in-schema-registration`. That fix
supplies the namespace source layout, built-in preparation path, and generated
artifact this feature extends. Paths below are written in that resulting layout;
before the dependency lands, the shared context type is still
`darkmatter/schemas/partials/context-variables.yaml`.

The properties remain in the shared `context` type because both `ctx` and the
base `current` namespace use it. A namespace file is a catalog input, not a
named-type import source, so `current.yaml` cannot import `ctx.yaml`. Putting
`category(...)` on the shared properties gives both roots identical resolved
members while only the `ctx` declaration needs the ordered `categories:` list.

## Simplified Schema contract

### Categories on namespace documents

Extend `kind: namespace-schema` with the same optional `categories:` metadata
already understood by the other standalone schema envelopes:

- Add `categories` to the closed envelope definition and admitted-key list.
- Retain the parsed entries, in authored order, on the namespace document and
  its prepared representation. Each entry is a `Name` or
  `Name -> description` and uses the existing `SchemaCategory` rules.
- An omitted or `null` list means no declared category list. An explicitly empty
  list, a blank name, and a duplicate name remain errors. Existing namespace
  files without categories, including Claudine's `seq`, `loop`, `group`, and
  `current`, remain valid and unchanged.
- When a list is present, every `category(Name)` used by the namespace's local
  `types` or resolved `$schema` must name a listed category, with exact,
  case-sensitive matching. An unknown name is a located schema error.
- Namespace members live under `$schema`, so category checking must cover that
  mapping as well as `types`. Perform the resolved-payload check after imports
  and `$extends` have been assembled. A category inherited from a type library
  is checked against the importing namespace's list and retains its original
  declaration location for diagnostics and editor navigation.
- Categories remain documentation metadata. They add the existing
  `x-darkmatter-category` annotation and do not change property presence, null
  handling, coercion, defaults, or runtime values.

This is general namespace syntax support. The stronger rule that every direct
member must be categorized is specific to Darkmatter's built-in `ctx` catalog;
it is not imposed on every host namespace.

### Prepared catalogs and artifacts

The prepared global declaration must carry the namespace's ordered categories
as well as its resolved member shape. Reading a prepared artifact and preparing
the same embedded sources as a fallback must produce equivalent category names,
descriptions, order, member annotations, and source locations.

Do not have `claudine context` reopen or parse `ctx.yaml` directly. It consumes
Darkmatter's prepared built-in catalog. The generated artifact remains the
normal read path and must record everything needed to reconstruct the category
list without a checkout. Regenerate Simplified Schema, Darkmatter, and Claudine
artifacts through the existing `just shipped-schemas` flow, including identity
or preparation revisions required by the changed record semantics.

## Context descriptor contract

Replace `CONTEXT_VARIABLE_GROUPING` and its totality test with projection from
the prepared `ctx` declaration:

- `name`, type, description, constraints, default, and declaration order keep
  their existing schema sources.
- `ContextVariableDescriptor.category` comes from the direct member's resolved
  `category(...)` constraint.
- Remove `ContextVariableDescriptor.subsection` and every grouping rule that
  reads it. Do not retain it as an optional or deprecated field.
- The derived context catalog also exposes the namespace's ordered category
  entries. The descriptors and category entries must come from the same
  prepared catalog so their order and metadata cannot disagree.
- Keep `context_variable_descriptors()` as a view over that derived catalog for
  existing callers. First access still performs no host probe, runtime context
  capture, network access, or checkout read.
- Every direct built-in `ctx` member has exactly one category, and that category
  appears in `ctx.yaml`. A missing, repeated, or undeclared category fails
  artifact generation and source preparation with the member's location; there
  is no empty-string or **Uncategorized** fallback at render time.
- The existing bidirectional check between descriptor names and captured runtime
  keys remains. Category projection adds no second list of variable names.

The initial category assignments are the existing top-level categories:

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

The former subsection labels **Aliases**, **Git**, **Packages**, **Scope**,
**Conflicts**, and **Flags** are discarded, not promoted to new categories.
Their members stay in the positions they already occupy within the shared
property declaration.

## `claudine context` presentation

Both the default report and `--values` use one grouping function over the
prepared `ctx` category list:

1. Categories appear in `categories:` order.
2. Each category with members appears once, under its category name alone.
3. Within a category, properties appear in their resolved declaration order.
   Group by category membership, not by adjacent category labels, so moving a
   property cannot accidentally split a category into two tables.
4. A declared category with no members is omitted, matching the existing
   expression-function report's treatment of empty categories.
5. The default report keeps **Property**, **Type**, and **Description**. The
   values report keeps **Property**, **Type**, and **Value**, and still captures
   the live context exactly once.
6. Category descriptions remain catalog metadata; this feature adds no new
   description line or column to the terminal report.

For example, **Repository** is one table containing its Git-, package-, and
scope-related properties, and **Date and Time — Aliases** becomes part of the
single **Date and Time** table. No heading contains an em-dash subsection.

`--expressions`, `--side-effects`, footers, table widths, value formatting, and
live-value availability are unchanged.

## Other consumers

- `md schema about` reads the same derived category metadata. Its structured
  context entries continue to report `category`; they never gain a `subsection`
  field. Its Markdown context reference uses the same one-category-once ordering
  as `claudine context` rather than emitting nested subsection labels.
- DMLS completion, hover, and expression checking continue to use the resolved
  `ctx` members. Their types, descriptions, declaration locations, and ordering
  do not change. Category metadata must survive preparation without becoming a
  new completion item or validation rule.
- Base `current` and `ctx` still have equal resolved member shapes. Claudine's
  `current.yaml` continues to add only `claudine_pid` and `agent_pid`; neither
  PID appears in `claudine context`.
- Context capture groups such as `FileChanges` and `GitHistory` are runtime
  demand-capture units, not presentation categories. Do not derive one from the
  other or rename them to match the display labels.

## Failure behavior

Use the existing schema and registration diagnostic paths; do not add a
CLI-only validation pass.

- An invalid `categories:` carrier or entry is reported at that field or entry.
- An undeclared category on a direct namespace member or inherited property is
  reported at the property that uses it.
- A built-in `ctx` member without exactly one category is reported at that
  member during built-in preparation or artifact generation.
- A generated artifact missing the category metadata needed by the new record
  is refused or regenerated through the existing stale-artifact mechanism; it
  is not silently rendered as one ungrouped table.
- A malformed host namespace follows the existing host-registration refusal
  behavior. This feature does not let a host replace or extend `ctx`.

## Non-goals

- Adding, removing, renaming, retyping, or changing the value of any context
  variable.
- Changing when `ctx` or `current` is captured, refreshed, or memoized.
- Adding categories to every other built-in or Claudine namespace.
- Letting users supply presentation categories through configuration.
- Replacing subsections with another hierarchy, such as `group(...)`,
  dot-separated category names, or nested tables.
- Sorting context properties alphabetically or changing expression-function
  ordering.
- Adding examples, category-description prose, filters, or search to
  `claudine context`.

## Acceptance criteria

1. `darkmatter/registration/ctx.yaml` is the built-in `ctx` namespace
   declaration and declares the eleven categories in the order above. Every
   shared context property has exactly one listed `category(...)`. The initial
   assignments match the table above, and no former subsection label appears as
   a second-level grouping.
2. Simplified Schema accepts a namespace with categories and preserves their
   names, descriptions, and order. Cover omitted and `null` categories, an empty
   list, blank and duplicate names, direct `$schema` properties, local `types`,
   and an imported property whose category must be declared by the importing
   namespace. Existing namespace fixtures without categories are unchanged.
3. The prepared artifact and embedded-source fallback expose identical context
   descriptors and ordered categories without a checkout. Cover an unknown or
   missing category with a source-located error and prove that no runtime
   capture occurs while reading the catalog.
4. The Rust grouping map, `subsection` descriptor field, and
   `grouping_map_is_total` test are gone. Descriptor/schema parity now includes
   category, and the existing descriptor/runtime-key parity still passes.
5. `claudine context` and `claudine context --values` each render every
   descriptor exactly once, with one table per nonempty category in declared
   category order and declaration order within each table. **File Changes**,
   **Repository**, and **Date and Time** each occur once. No heading contains a
   former subsection. Include a noncontiguous-category fixture to prove that
   rendering groups by membership rather than adjacency. The values report
   retains its one-capture check.
6. `md schema about` reports the same categories and ordering in its structured
   and Markdown forms, without subsections. DMLS still completes and checks the
   same members with the same types, descriptions, and source navigation.
7. Base `current` still matches `ctx`; Claudine's `current` extension and its
   two added members still work and remain absent from `ctx` reports. A host's
   ordinary `ctx` declaration remains refused.
8. Captured values, types, required/generated/default flags, demand-capture
   groups, and `--values` output are unchanged apart from table grouping.
   Regenerate and check all affected shipped artifacts, then run `just test` and
   `just lint` in `simplified-schema/`, `darkmatter/`, and `claudine/`, including
   the normal cross-platform evidence for those areas.

## Documentation drift

Update the canonical documentation and skills in the same implementation:

- `claudine/docs/topics/state-management/context-variables.md`: explain the
  namespace and property categories, remove the Rust grouping-map instructions,
  and show the new one-step process for assigning a variable's category.
- `darkmatter/docs/topics/state-management/context-variables.md` and the schema
  and host-registration guides: distinguish the built-in `ctx` namespace, its
  shared type library, and presentation categories.
- `simplified-schema/docs/topics/language/schema-documents.md` and the type and
  custom-vocabulary references: document `categories:` on namespace schemas and
  the resolved-`$schema` check.
- The affected `claudine`, `darkmatter`, and `simplified-schema` repository
  skills, plus applicable caller-skill sources, so they no longer describe
  `CONTEXT_VARIABLE_GROUPING` or subsections.
- Area overviews only where they show the old catalog layout. Publish affected
  caller skills through each area's normal `just publish-skills` recipe and
  inspect composed examples for unintended interpolation.
