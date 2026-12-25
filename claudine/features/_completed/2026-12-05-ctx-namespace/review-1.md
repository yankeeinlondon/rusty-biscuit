---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Shipped type imports lose category annotation locations
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-11T18:12:45-08:00
spec: 2026-12-05-ctx-namespace/spec.md
implemented: true
description: A **feature** review of `2026-12-05-ctx-namespace/spec.md`
feature: 2026-12-05-ctx-namespace/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-11T18:22:22-08:00"
next: 2026-12-05-ctx-namespace/review-2.md
---

# Review of Ctx Namespace

The feature is not production ready. Category grouping, declaration order,
artifact fallback, report output, and existing editor behavior passed the
checks below. One diagnostic defect remains: importing a shipped type loses
the annotation's location on the disk-based preparation path. No finding
requires an author decision.

This is the first review; there are no previous findings to close or carry.
The review covered the implementation commits after `7f7f609c6` and the
current documentation changes. The spec was not edited.

## Findings

### R1-F1 — Shipped type imports lose category annotation locations

**Priority: high. Authority: spec.** The failure contract says, “Locate the
annotation in the file that wrote it,” preserve its “authored member path,”
and let an importing editor buffer navigate to the annotation. Acceptance
criterion 2 requires imported annotation locations and both diagnostic sites.
A namespace importing a normal `Name@darkmatter:stem` type fails these
requirements, although its category membership is checked correctly.

**Defect class:** source-location lookup handles disk files but omits shipped
sources, and downstream reporting loses the imported annotation's position
and navigation target.

For example, save this as `run.yaml` in a temporary directory and run the
current binary with `md schema validate run.yaml --output json`:

```yaml
kind: namespace-schema
namespace: run
categories: [Pass]
$schema:
    $extends: context@darkmatter:context-variables
```

The command correctly exits 1 with `schema/unknown` and
`detail.reason: undeclared_category`, but reports:

```json
{
  "detail": { "category": "Invocation", "property": "context.cwd" },
  "location": {
    "file": "darkmatter/registration/partials/context-variables.yaml",
    "line": null,
    "column": null
  }
}
```

The source is compiled into the binary. Its annotation is at line 19,
character column 33, and its authored path is `types.context.cwd`. The
namespace's list remains correctly located. An ordinary namespace that
imports the same type under `snapshot`, and a `current` extension adding
that member, have the same defect. These are supported ways to reuse the
shared declarations; no malformed payload is necessary beyond a missing
category name in the namespace's list.

In Simplified Schema's
[namespace resolver](simplified-schema/lib/src/resolve.rs), lines 521–526,
the category text lookup serves only `SchemaSourceId::File`. A shipped
import has `SchemaSourceId::Embedded`, so
[written_site](simplified-schema/lib/src/resolve/namespace_categories.rs),
lines 321–327, returns before finding the span or restoring the authored
carrier prefix. The embedded-source preparation entry point already looks
up shipped texts and gives the correct result.

Darkmatter's host registration uses the disk-based resolver even for an
embedded host bundle, so both host installation modes inherit the defect.
In DMLS, [category_related](darkmatter/dmls/src/diagnostics/yaml_document.rs),
lines 235–244, additionally sends the repository-relative shipped path to
`file_path_to_uri`, whose contract refuses relative paths. The importing
buffer consequently has no `relatedInformation` entry for the annotation.
Its event location also has no line or column.

#### Class sweep and repair ledger

The following covers the preparation entries and their consumers within the
change. “Clean” means an observed correct result or the stated source
contract rules the defect out, rather than agreement between two readers.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Standalone namespace parser | Category list and local annotation | clean | No change: `written_site` parses the supplied text with the standalone parser once the lookup serves it; `namespace_categories::files::a_shipped_import_refusal_is_located_in_the_shipped_text` exercises that parse. |
| R1-F1.2 | Disk preparation, local imports | Direct import and a second library alias; wrong-case category | clean | `File` arm unchanged; `namespace_categories::files::{an_inherited_annotation_is_located_in_the_file_that_wrote_it, an_unsaved_library_buffer_is_judged_and_located, an_inherited_refusal_opens_no_further_source}` pass. |
| R1-F1.3 | Disk preparation, shipped imports | Same category mismatch through a supplied shipped namespace | fixed | `resolve_namespace_document` lookup gains an `Embedded` arm over `shipped.documents()` (`prepare_namespace_document` delegates to it). New `namespace_categories::files::a_shipped_import_refusal_is_located_in_the_shipped_text` (virtual file, path exactly `types.state.mode`, span and line 5/column 22 computed from the fixture text, related site at `[Pass]`) and the positive control `a_shipped_import_prepares_when_its_category_is_listed`. With the arm reverted, the three location tests fail and the control passes. |
| R1-F1.4 | Embedded-source preparation | Same shipped-source fixture as R1-F1.3; bundled imports also checked | clean | Lookup already served shipped texts. New `namespace_categories::files::disk_and_embedded_preparation_locate_a_shipped_annotation_alike` asserts the same file, path, and position from both entries; `embedded_namespaces::*` pass (34 tests in the two modules). |
| R1-F1.5 | Built-in source preparation and catalog artifact | Categorized shared context; accepted and refused artifacts | clean | Built-in preparation uses the embedded entry (R1-F1.4). `builtin_namespaces::`, `shipped_artifacts::`, `host_namespaces::` slice: 143/143 passed. |
| R1-F1.6 | Installed host namespace | `run.snapshot: context@darkmatter:context-variables`, list `[Pass]` | fixed | Repaired by the R1-F1.3 resolver change; no registration code change. New `host_namespaces::an_undeclared_category_inherited_from_a_shipped_type_is_refused_at_the_shipped_annotation`, installed-namespace case: one refusal, no profile, shipped virtual path at line 19/column 33 (computed in the test from `include_str!` of the partial), related at `categories: [Pass]` 3:13, event `schema/unknown`/`undeclared_category`, `property: types.context.cwd`. |
| R1-F1.7 | Installed host extension | Same member under `current`, `extend: true` | fixed | Same test, installed `current` `extend: true` case: located against the extension's own list (4:13). |
| R1-F1.8 | Embedded host namespace | Same bundle and member as R1-F1.6 | fixed | Same test, embedded host bundle namespace case: same located refusal. |
| R1-F1.9 | Embedded host extension | Same bundle and member as R1-F1.7 | fixed | Same test, embedded host bundle extension case: same located refusal. |
| R1-F1.10 | Whole-file CLI validation | Reproduction above; local-file import control | fixed | Repaired by the resolver change; CLI renders the site as given. New `schema_validate_yaml::an_undeclared_category_inherited_from_a_shipped_type_is_located_in_the_shipped_partial` (the review's reproduction, one spawn): exit 1, `undeclared_category`, `types.context.cwd`, location at the virtual path 19:33, related `run.yaml` 3:13. Terminal `at:` uses the same `CategorySite` fields and was not spawned separately. |
| R1-F1.11 | DMLS namespace diagnostic and event | Open the reproduction through normal LSP messages | fixed | New shared matcher `workspace::shipped_checkout_copy` (same path and text, line endings aside), also used by `built_in_location` instead of its private copy. `category_related` links to the matching copy; `category_source` names the copy, else the virtual path with line and column. New `yaml_document_session::an_undeclared_category_from_a_shipped_partial_links_to_a_matching_checkout_copy_only` (matching copy → link at 0-based line 18; edited copy and no copy → no link, list diagnostic at 2:12, event at 19:33). Decision: no URI for a non-matching or missing file, per the review. |
| R1-F1.12 | Registration/editor event projection | Category refusals from R1-F1.6–9 | clean | Read `locate::category_site`, the related marks in `registration.rs`, and `user_events::document_schema`: they copy the site without re-reading. The R1-F1.6–9 test asserts the fields after projection. |

Verification used the shipped CLI, three temporary L1 probes through public
preparation/registration APIs and the LSP session harness, and the existing
local-import, embedded-registration, catalog, and editor tests. The probes
asserted the observed defect and passed; they were removed afterward and
both modified test files were restored byte for byte. The custom shipped
fixture included a positive control accepted by both preparation entries.

**Recommended repair:** include `shipped.documents()` in the disk resolver's
embedded-source text lookup, as the embedded preparation path already does.
Retain the carrier-qualified path and span. In DMLS, handle a shipped
source's navigation separately from an absolute disk path; reuse the existing
matching-source approach used for built-in definitions when a checkout holds
the compiled source. Preserve a textual located source when no matching file
exists. Do not invent a file URI for a missing file. Add permanent public-API
and protocol coverage for the failing rows above. This needs no new syntax,
public error code, or author ruling.

## Verification and acceptance coverage

All verification performed for this review was on Linux. Cross-platform
evidence is left to the normal CI rules and is not a readiness finding.

| Requirement | Strongest relevant verification | Result |
| --- | --- | --- |
| Eleven category assignments; descriptor and runtime-key agreement | L1 catalog assignment tests and Git context tests | Passed |
| List shapes, exact matching, overrides, recursive and unrelated imports | L1 public parser/preparation tests | Passed for existing fixtures; shipped location gap is R1-F1 |
| Catalog source/artifact parity, invalid-record fallback, no live capture | L1 artifact, built-in catalog, and catalog work checks | Passed |
| Both Claudine reports; interleaved members; omitted empty group; value formatting and one capture | L1 renderer tests and hermetic CLI spawns | Passed |
| Verbose terminal/Markdown/HTML grouping; flat structured order; generated documentation | L1 renderer and CLI output tests | Passed |
| DMLS completion order, hover, type checks, and shared-source navigation | L1 protocol sessions and built-in definition tests | Passed for context members; shipped category error navigation is R1-F1 |
| Shared `current` shape, PID exclusions, reserved `ctx`, frontmatter isolation, demand-driven capture | L1 built-in namespace, current-member, CLI boundary, and capture tests | Passed |

These requirements concern schema results, textual grouping, and editor
protocol messages. They add no keyboard encoder, mouse, focus, scrolling,
or new terminal-style contract requiring L2/L3 verification. Existing terminal
components and styles remain in use.

Executed checks:

- Simplified Schema: 22 category tests; the area's recipe also ran all 2,368
  tests without default features. All passed.
- Darkmatter: 83 report/catalog/diagnostic tests, then 50 editor/member/capture
  boundary tests. All passed.
- Claudine: 67 context-report and current-boundary tests. All passed.
- Three temporary reproduction tests passed while asserting the defect;
  these are evidence of R1-F1, not passing acceptance coverage.
- `just shipped-schemas --check` passed in all three areas;
  `just user-event-catalog --check` passed in Darkmatter.
- `just check-tier-coverage` passed for all three areas with no stranded
  tests. Changed test modules are declared in their L1 binaries and selected
  by the area's ordinary features and tier.
- No measured review test reached five seconds. `git diff --check` passed.

The Simplified Schema area does not support `test-slice`; its canonical
`just test namespace_categories::` supplied the focused run. The root artifact
recipe does not accept `--check`; the successful checks used the area recipes.
The full area test and lint runs recorded by the implementer were inspected,
not repeated wholesale during review.

### Input robustness

The default for invalid category-list shapes is a located refusal with no
prepared namespace or host profile. Exceptions are explicit: omitted and
null lists leave ordinary namespace category names unrestricted; a missing
or null built-in `ctx` list is refused. A null stored category description is
valid metadata, while an absent record field is invalid.

The shared raw-list validator is exercised with scalar/mapping values,
empty lists, mixed and entirely invalid elements, and null elements. Entry
checks cover trimmed names/descriptions, blanks, duplicates with the first
site, and quoted numeric strings. Loader checks cover duplicate keys,
trailing content, a second YAML document, flow lists, and null spellings.
Artifact tests cover required fields, null, wrong types, unknown fields,
empty values, duplicates, and invalid coordinates. CLI controls and invalid
cases prove the wiring; public API tests carry the matrix. Inspection of
the changed readers found no silent filtering or permissive parse default
on these load-bearing inputs. R1-F1 is a source-location projection defect
after membership validation, not an untested list-shape cell.

### Reported slow tests

No slow test was measured in this review. The implementation log reports
other-host slow results, retained here as reported rather than reclassified
as readiness findings:

- Concurrent Windows/WSL2 runs shared one physical machine. Windows recorded
  4 Darkmatter, 3 Darkmatter CLI, 22 DMLS, and 883 Claudine CLI slow tests;
  WSL2 recorded 6 Darkmatter, 1 Darkmatter CLI, 4 Claudine, and 1,176 Claudine
  CLI slow tests. Full per-test lists are in those hosts'
  `~/.rusty-biscuit/test-timings/…/slow-tests.jsonl`; the implementation
  record does not enumerate them or provide separate measurements for each.
- Windows samples were
  `dry_run_body_mode::rejected_group_of_referenced_sequence_does_not_register`,
  `dry_run_body_mode::rejected_group_from_selected_rows_does_not_register`, and
  `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::*`:
  10.9, 10.9, and 10.8 seconds in the package run, then 4.5–4.9 seconds alone.
  The record gives the isolated range rather than a time for each case.
- WSL2 samples were
  `dry_run_body_mode::rejected_selected_catalog_group_does_not_register`,
  `dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::*`,
  and `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::*`:
  17.8, 16.4, and 15.4 seconds in the package run, then 3.5–4.97 seconds alone.
  Again, individual isolated figures were not recorded.
- macOS:
  `registrations_command::configured_startup_never_reads_the_published_bundle::case_1_errors`
  took 5.23 seconds in the package run and 3.49 seconds alone. Diagnosis
  attributed the cost to rendering the existing error catalog.

No code speed changes were attempted for these tests, and the log identifies
them as outside this feature's changed tests. The isolated reruns and macOS
diagnosis are measurements, not two completed code-change attempts. No
before/after package rerun after a speed change is recorded. These limits in
the record do not create a finding under this review's readiness rules.

## Implementation decisions (informational)

Two independent readers compared the implementation log with the spec in
parallel. The spec has fixed author rulings and no additional clause granting
bounded autonomy. None of the following choices needs a human stop or a
post-cycle approval: each follows the spec or has a recommended, reversible
implementation path.

1. Preserve annotation origins with scoped thread-local stamping during
   resolution instead of refactoring the resolver around parsed shapes.
   Keep the approach; repair its shipped-text lookup under R1-F1.
2. Carry category errors inside Simplified Schema's existing
   [namespace preparation error](simplified-schema/lib/src/resolve.rs)
   rather than add an outer error variant. The typed cause remains available.
3. Attach the category-list related site only for inherited annotations;
   use enclosing type text where nested atoms have no independent span.
4. Centralize related-location labels in Simplified Schema's
   [category diagnostic site](simplified-schema/lib/src/errors.rs).
5. Keep the compatibility registration reason as `failure: envelope` with
   a specific category cause; publish the typed `schema/*` event.
6. Validate stored category-list data before the built-in member rule so
   errors point to the invalid list or member as appropriate.
7. Ignore category annotations in general type identity and narrowing,
   preserving the spec's expression-checking behavior for all namespaces.
8. Serialize Simplified Schema's
   [namespace category metadata](simplified-schema/lib/src/simplified/standalone.rs)
   directly rather than maintain a second Darkmatter storage type.
9. Use a temporary subsection-only bridge between phases, then remove it
   with the public subsection field. No bridge remains.
10. Compare accepted/fallback catalog inputs and locations, then check the
    cached descriptor projection, instead of adding a public test-only
    projection API. This is sufficient for the pure projection involved.
11. Hide only category annotations in editor member summaries, retaining
    the existing generated/required markers.
12. Put the angle-bracketed `ctx.hash` description in Markdown backticks
    instead of adding generic renderer escaping. This fixes the actual text.
13. Centralize byte-to-character column conversion in Simplified Schema's
    [diagnostic position type](simplified-schema/lib/src/errors.rs).
14. Use matching literal diagnostic fixtures across CLI and registration
    tests rather than share the host-loading fixture between test binaries.
15. Reuse the existing editor diagnostic publication path and its registered
    event code instead of introducing another diagnostic code.
16. Return complete report strings and write each once through Claudine's
    [CLI output helper](claudine/cli/src/log.rs).
17. Keep frozen recursive-schema inputs unchanged while regenerating outputs
    that reflect the shipped description.
18. Retain the description of types as projected from the base frontmatter
    schema because the frontmatter property and namespace share a type.
19. Retain the existing no-span statement for malformed categories in other
    schema kinds; the new located category error is namespace-specific.
20. Leave the pre-existing absence of unknown-`ctx`-member diagnostics alone.
    Completion/hover verify PID exclusion; adding another diagnostic is not
    required by this feature.
21. Defer intermediate documentation, bridge removal, and cross-platform
    checks to later phases, all recorded as completed. Leave unrelated
    other-host slow tests without speed changes, with the reporting limits
    described above. No feature implementation work remains intentionally
    deferred.

The first twelve choices were explicitly flagged in `decisions-for-review`;
the others were recorded in the implementation narrative. No item passes
the worth-the-author's-time test for `human-review-items`.

## Implementation record correction

The Phase 2 location paragraph in `implementation-log.md` now distinguishes
local-file positioning from the missing shipped-import positioning. A dated
2026-12-11 note records the CLI and public-API/protocol verification. This
corrects an overbroad factual claim; the record correction itself is not a
separate finding or an author-review item.

## Repair

> **started at:** 2026-12-11T18:22:22-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Shipped type imports lose category annotation locations | fixed | All 19 child rows closed: 10 fixed, 9 clean, none open. Class: a category-annotation site whose text was compiled into the binary is looked up by a resolver that serves only disk texts, or projected by a consumer that accepts only absolute disk paths, so its position, carrier-qualified path, or navigation target is lost. Scan: `grep -rn 'SchemaSourceId::Embedded\|PreparedTexts\|CategorySite\|file_path_to_uri'` over `simplified-schema/lib/src`, `darkmatter/lib/src/config/registration*`, `darkmatter/dmls/src`, `darkmatter/cli/src/commands/schema`; 2 `PreparedTexts` builders, 3 preparation callers, 11 `CategorySite`/URI consumers. |
| R1-F1.1 | Standalone namespace parser: list and local annotation parse; full preparation owns membership and imported locations | clean | No change: `written_site` parses the supplied text with the standalone parser once the lookup serves it; `namespace_categories::files::a_shipped_import_refusal_is_located_in_the_shipped_text` exercises that parse. |
| R1-F1.2 | Disk preparation, local imports (direct and second library alias, wrong-case category): library span, `types.run.count`, importing list | clean | `File` arm unchanged; `namespace_categories::files::{an_inherited_annotation_is_located_in_the_file_that_wrote_it, an_unsaved_library_buffer_is_judged_and_located, an_inherited_refusal_opens_no_further_source}` pass. |
| R1-F1.3 | Disk preparation, shipped imports (`resolve_namespace_document` lookup): span and carrier-qualified authored path from the supplied shipped text | fixed | `resolve_namespace_document` lookup gains an `Embedded` arm over `shipped.documents()` (`prepare_namespace_document` delegates to it). New `namespace_categories::files::a_shipped_import_refusal_is_located_in_the_shipped_text` (virtual file, path exactly `types.state.mode`, span and line 5/column 22 computed from the fixture text, related site at `[Pass]`) and the positive control `a_shipped_import_prepares_when_its_category_is_listed`. With the arm reverted, the three location tests fail and the control passes. |
| R1-F1.4 | Embedded-source preparation (`prepare_embedded_namespace_document`): exact `category(pass)` span; corrected control prepares | clean | Lookup already served shipped texts. New `namespace_categories::files::disk_and_embedded_preparation_locate_a_shipped_annotation_alike` asserts the same file, path, and position from both entries; `embedded_namespaces::*` pass (34 tests in the two modules). |
| R1-F1.5 | Built-in source preparation and catalog artifact: categories and member provenance survive preparation and fallback | clean | Built-in preparation uses the embedded entry (R1-F1.4). `builtin_namespaces::`, `shipped_artifacts::`, `host_namespaces::` slice: 143/143 passed. |
| R1-F1.6 | Installed host namespace `run.snapshot: context@darkmatter:context-variables`, list `[Pass]`: located typed refusal, no profile | fixed | Repaired by the R1-F1.3 resolver change; no registration code change. New `host_namespaces::an_undeclared_category_inherited_from_a_shipped_type_is_refused_at_the_shipped_annotation`, installed-namespace case: one refusal, no profile, shipped virtual path at line 19/column 33 (computed in the test from `include_str!` of the partial), related at `categories: [Pass]` 3:13, event `schema/unknown`/`undeclared_category`, `property: types.context.cwd`. |
| R1-F1.7 | Installed host extension (`current`, `extend: true`): same located refusal against the extension's own list | fixed | Same test, installed `current` `extend: true` case: located against the extension's own list (4:13). |
| R1-F1.8 | Embedded host namespace (same as R1-F1.6): same located refusal | fixed | Same test, embedded host bundle namespace case: same located refusal. |
| R1-F1.9 | Embedded host extension (same as R1-F1.7): same located refusal | fixed | Same test, embedded host bundle extension case: same located refusal. |
| R1-F1.10 | Whole-file CLI validation (`md schema validate --output json` and terminal `at:`/`related:`): registered reason, `types.`-qualified path, both sites located | fixed | Repaired by the resolver change; CLI renders the site as given. New `schema_validate_yaml::an_undeclared_category_inherited_from_a_shipped_type_is_located_in_the_shipped_partial` (the review's reproduction, one spawn): exit 1, `undeclared_category`, `types.context.cwd`, location at the virtual path 19:33, related `run.yaml` 3:13. Terminal `at:` uses the same `CategorySite` fields and was not spawned separately. |
| R1-F1.11 | DMLS namespace diagnostic (`category_related`) and event (`category_source`): event line/column present; annotation `relatedInformation` points at a matching checkout copy; no invented URI when none exists | fixed | New shared matcher `workspace::shipped_checkout_copy` (same path and text, line endings aside), also used by `built_in_location` instead of its private copy. `category_related` links to the matching copy; `category_source` names the copy, else the virtual path with line and column. New `yaml_document_session::an_undeclared_category_from_a_shipped_partial_links_to_a_matching_checkout_copy_only` (matching copy → link at 0-based line 18; edited copy and no copy → no link, list diagnostic at 2:12, event at 19:33). Decision: no URI for a non-matching or missing file, per the review. |
| R1-F1.12 | Registration/editor event projection (`locate::category_site`, registration related marks, `user_events::document_schema`): carry the repaired site through unchanged | clean | Read `locate::category_site`, the related marks in `registration.rs`, and `user_events::document_schema`: they copy the site without re-reading. The R1-F1.6–9 test asserts the fields after projection. |
| R1-F1.13 | Found by sweep: DMLS `publish_registration_files` skips a host-registration refusal whose primary file is a shipped virtual path, so the refusal is published nowhere; expected: published at the matching checkout copy, else at an on-disk site of the refusal | fixed | `publish_registration_files` now uses `frontmatter::registration_publication`: an absolute file as before; a compiled-in file on its matching copy (searched in repositories DMLS built a context for plus workspace folders, only when such a warning exists); otherwise on the first on-disk related site at its position, with `(at path:line:col)` in the message. New `host_registration_watches::a_refusal_in_a_shipped_partial_is_published_on_a_matching_copy_or_at_the_importing_list` (2 cases). Decision: ancestor walk from the related file rejected because installed bundles usually live outside any checkout. |
| R1-F1.14 | Found by sweep: DMLS `registration_related` drops a related site whose file is a shipped virtual path; expected: matching checkout copy, else omitted with no invented URI | fixed | `registration_related` maps a compiled-in related file through the same matcher; without a copy, no link and the location stays in the message. Covered by the R1-F1.13 test. |
| R1-F1.15 | Found by sweep: `simplified-schema` `yaml_documents/semantic.rs` `category_finding` (kind-check finding for `md`/DMLS): repaired site flows through without re-reading | fixed | `category_finding` copies the prepared error without reading files, so the located site flows through. New `namespace_categories::files::the_kind_check_keeps_the_located_shipped_site` asserts the kind-check problem on line 3 carries the shipped span. |
| R1-F1.16 | Found by sweep: `semantic.rs` `at_reference` and `triggers/finding.rs` `host_file` map `Embedded` to not-this-file for reference/trigger findings; expected unaffected | clean | `at_reference` only moves findings whose reference site is in this document, and category findings set `site: None`. `host_file` serves trigger findings and never sees a `CategorySite`. |
| R1-F1.17 | Found by sweep: DMLS `located_diagnostic_guard` allow-list names `category_source` as `no_site`; expected consistent with the repaired projection | clean | The `category_source` `no_site` entry still holds: the site may be in a file whose text DMLS doesn't hold. `located_diagnostic_guard::` passes. |
| R1-F1.18 | Found late: DMLS `yaml_document.rs` `selection_diagnostic` drops related information for a compiled-in kind definition | clean | Different class: kind-selection failures (duplicate/reserved/unavailable `kind` definitions), not category-annotation sites, and the spec requires navigation only for category annotations. The existing behavior is the documented choice for files no editor can open. |
| R1-F1.19 | Found late: DMLS `frontmatter.rs` `host_diagnostics` never maps a compiled-in primary file to a copy | clean | This lists host-wide warnings in a Markdown document that selects the host, at the top, with the primary location written as `(file:line)`, so the shipped location is shown as text. Its related sites now go through the matcher (R1-F1.14). The editable placement is the router's (R1-F1.13). |

> **inventory complete:** 18 rows

### Outcome

**Complete.** Elapsed: about 1 h 1 min (18:22 to 19:23).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

Final verification, all on the final tree:

- Linux `just test` in `simplified-schema/`: 2,853 passed, then 2,368 without default features.
- Linux `just test` in `darkmatter/`: 20,733 passed, 10 skipped.
- Linux `just test` in `claudine/`: 17,853 passed, 16 skipped.
- No Linux test reached 5 s.
- `just lint`: passed in all three areas.
- `just check-tier-coverage <area>` from the root: 0 stranded in all three areas.
- `just shipped-schemas --check` and `just user-event-catalog --check` in `darkmatter/`: passed.
- `git diff --check`: passed.
- `just publish-skills` in `darkmatter/` published `use-darkmatter` and `use-dmls`; the published shipped-type example was checked for unintended interpolation.

A cross-OS check was required because the change adds path matching and path-bearing diagnostics. `just cross-check` ran each package's full L1 suite, and every test passed (counts are tests run):

| OS | simplified-schema | darkmatter | darkmatter-cli | darkmatter-lsp |
| --- | --- | --- | --- | --- |
| macOS | 2,853 | 14,614 | 3,403 | 2,697 |
| Windows | 2,852 | 14,546 | 3,379 | 2,690 |
| WSL2 | 2,853 | 14,613 | 3,401 | 2,696 |

Slow tests: 23 tests reached 5 s, all on Windows or WSL2. Each was measured once, in its package run, while the three rigs ran concurrently. None was added or changed by this repair, none was slow on Linux or macOS, and no speed attempt was made, so they are reported rather than chased.

| OS | Package | Test | Package-run time |
| --- | --- | --- | --- |
| Windows | darkmatter-cli | `schema_robustness_matrix::alphanumeric_options_through_md_schema_validate` | 5.04 s |
| Windows | darkmatter-cli | `schema_robustness_matrix::union_definition_column` | 6.63 s |
| Windows | darkmatter-cli | `schema_robustness_matrix::property_definition_column` | 7.72 s |
| Windows | darkmatter-lsp | `edit_action_editor::claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` | 5.01 s |
| Windows | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 5.02 s |
| Windows | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 5.17 s |
| Windows | darkmatter | `host_trigger_merge::list_item_types_narrow_inside_each_covering_list` | 5.47 s |
| WSL2 | darkmatter-lsp | `current_member_diagnostics::sequence_task_guard_known` | 5.77 s |
| WSL2 | darkmatter-lsp | `current_member_diagnostics::sequence_task_guard_unknown` | 5.83 s |
| WSL2 | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 5.36 s |
| WSL2 | darkmatter-lsp | `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 5.77 s |
| WSL2 | darkmatter | `user_event_catalog::builtin_error_codes_equal_the_uncached_source_catalog_for_each_host` | 9.33 s |
| WSL2 | darkmatter | `user_event_catalog::the_detail_only_reading_equals_each_prepared_templates_detail` | 6.52 s |
| WSL2 | darkmatter | `user_event_catalog::event_templates_reject_undeclared_tool_context` | 6.39 s |
| WSL2 | darkmatter | `user_event_gallery::gallery_entries_share_the_frame_and_keep_source_and_policy_evidence` | 6.19 s |
| WSL2 | darkmatter | `user_event_catalog::the_catalog_refuses_a_changed_template_that_reads_a_source_coordinate` | 6.16 s |
| WSL2 | darkmatter | `user_event_catalog::embedded_examples_and_active_classifications_are_verified` | 6.00 s |
| WSL2 | darkmatter | `user_event_catalog::cold_runtime_templates_match_full_catalog_inheritance_and_cause_validation` | 5.79 s |
| WSL2 | darkmatter | `user_event_catalog::a_code_reads_the_declaration_of_its_longest_whole_segment_prefix` | 5.50 s |
| WSL2 | darkmatter | `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | 5.48 s |
| WSL2 | darkmatter | `schema_aggregate_events::preserves_independent_problem_facts_and_validates_the_closed_list` | 5.46 s |
| WSL2 | darkmatter | `user_event_catalog::embedded_templates_equal_their_sources_and_share_their_detail_entry` | 5.25 s |
| WSL2 | darkmatter | `user_event_catalog::five_hour_gallery_child_inherits_and_weekly_overrides_the_parent_template` | 5.01 s |
