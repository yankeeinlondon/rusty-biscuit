---
spec: "2026-12-05-ctx-namespace/spec.md"
created: "2026-12-11T19:35:38-08:00"
written-by: "claude/opus"
---

# Summary: Derive `ctx` categories from its namespace schema

## What was built

`claudine context` and `claudine context --values` now show one table for
each nonempty category, with the tables in the order the built-in `ctx`
namespace lists them. **File Changes** is now a single table, and
`merge_conflicts` sits in it between `dirty_files` and
`dirty_source_code_files`. Darkmatter's `darkmatter/registration/ctx.yaml`
lists the eleven categories, and each of the 100 members in
`darkmatter/registration/partials/context-variables.yaml` carries exactly one
`category(...)`. The Rust grouping table (`CONTEXT_VARIABLE_GROUPING`) and the
six subsection labels are gone. To move or add a variable, an author now edits
only YAML. `md schema about` uses the same grouping in its verbose terminal,
Markdown, and HTML output, and in its flat structured `context_variables`. The
generated block in Darkmatter's context-variables doc comes from that same
renderer.

Any `kind: namespace-schema` document can now declare an optional
`categories:` list. Simplified Schema checks every effective `category(...)`
annotation against that list, including annotations imported through
`$extends` or a named type. An undeclared name is reported as
`schema/unknown` with `detail.reason: undeclared_category`. The error points
to the annotation in the file that wrote it and to the importing namespace's
list. It reaches `md schema validate`, host registration, and DMLS with the
same detail.

**Packages changed:** `simplified-schema` (namespace envelope, category
parsing, the effective-schema check, typed errors, artifact),
`darkmatter` (built-in `ctx` admission, the catalog record for categories,
`context_variable_groups()`, event templates), `darkmatter-cli`
(`md schema validate` and `md schema about`), `darkmatter-lsp` (DMLS diagnostics,
links to shipped copies, member hover), `claudine` (artifact revision), and
`claudine-cli` (both context reports). Docs and repo and caller skills changed
in all three areas.

## Departures from the spec

None. Every behavior the spec decided was built as written.

The implementation departed from the **plan** in places the spec left open. All
of these are recorded in the implementation log's `decisions-for-review`, and
review 1 accepted each one:

- Category errors travel inside Simplified Schema's existing
  `NamespaceDocumentError::Invalid` and do not get a new variant.
- Annotation origins are stamped by a scoped thread-local switch during
  resolution. The resolver was not refactored to carry parsed shapes.
- The Darkmatter shipped-catalog reader (`shipped.rs::accept_catalog`) checks
  the stored list before the built-in member rule. Plan rule 10 had the
  opposite order. A broken list is therefore reported at the list entry.
- Simplified Schema's `narrowing::type_identity` now ignores `category(...)`
  in the same way it ignores `example(...)`. Without this, the editor typed
  `ctx.today` as `date(category(Date and Time))`.
- DMLS hover and completion for `current.*` members hide the `category(...)`
  marker.
- The `ctx.hash` description was put in backticks so that `<frontmatter>`
  would not render as HTML. Only the text changed. The value did not.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | **1 high.** A namespace that imported a *shipped* type (`context@darkmatter:context-variables`) had its undeclared category caught correctly, but the error lost its location. It showed a null line and column and the path `context.cwd` instead of `types.context.cwd`. DMLS also had no link to the annotation. The defect affected disk-based preparation, both host-registration modes, the CLI, and DMLS. | Fixed in about one hour. Simplified Schema's disk resolver now looks up shipped texts as the embedded path already did. DMLS links to a checkout copy only when its text matches the compiled source, and otherwise keeps a textual position. The repair swept 19 consumer sites and added public-API, CLI, registration, and protocol tests. Full suites passed on Linux, macOS, Windows, and WSL2. |
| 2 | codex/gpt-6.1-sol | None. All 19 repair-ledger rows were verified. | A factual correction to the implementation log only. |

The feature reached production ready after **two reviews and one repair**.
The author did not have to rule on anything: the reviews flagged no blocked
findings and no human-review items.

## Lessons learned

1. **One shared rule was implemented twice and tested on only part of the
   matrix (the only finding).** Simplified Schema has two namespace
   preparation entry points: disk (`resolve_namespace_document`) and embedded
   (`prepare_embedded_namespace_document`). The plan required them to share
   one category verdict, and they do. Locating the annotation's source text,
   however, was written separately for each. The disk path served only
   `SchemaSourceId::File` and silently skipped `SchemaSourceId::Embedded`.
   The tests covered disk preparation with *local* imports and embedded
   preparation with *shipped* imports. Nobody tested a disk-prepared namespace
   that imports a shipped type, which is the most common real use. Host
   registration takes the disk path even for embedded bundles, so the gap
   reached every surface.
   - *What worked:* one text lookup that serves both source kinds, plus a test
     that requires disk and embedded preparation to locate the same shipped
     annotation identically.
   - *Prevention:* when a plan names several entry points for one rule, its
     Input Robustness Matrix should list the
     entry point × source kind cross-product (local file, unsaved buffer,
     shipped `@darkmatter:` import) explicitly. This belongs in **the way
     plans are written** (the planning prompt under `prompts/`). Also add a
     line to the `simplified-schema` **agent skill**: "a source lookup must
     handle both `SchemaSourceId::File` and `Embedded`".

2. **The implementation log claimed more than had been tested.** The Phase 2
   log said disk preparation "also looks up shipped-source text to locate its
   imported annotations". That was not true, and no test checked it. The
   claim hid the defect until review, and two reviews then had to correct
   the record.
   - *Prevention:* the implementation prompt under `prompts/` should require
     each behavioral claim in a log to cite the test that proves it, or to be
     marked unverified.

3. **Relative virtual paths reached a URI converter that accepts only
   absolute paths.** DMLS's `category_related` passed the repository-relative
   shipped path to `file_path_to_uri`, so the related link silently
   disappeared. This is the same class as lesson 1: a shipped source treated
   like a disk file.
   - *What worked:* reuse the built-in-definition approach, which links only
     to a checkout copy whose text matches.
   - *Prevention:* note in the `darkmatter` repo **skill** (DMLS section) that
     shipped paths are virtual and must go through `shipped_checkout_copy`.

## Follow-up work

None is required by the feature. The reviews accepted the following items as
out of scope. They can be scheduled if wanted:

- **Slow tests on Windows and WSL2.** About 23 tests reached 5 s or more
  during concurrent rig runs. Examples are Darkmatter `user_event_catalog::*`
  (up to 9.3 s on WSL2) and DMLS `lifecycle_host_profile::resume_pacing::*`.
  Some Claudine CLI `dry_run_*` tests took 10–18 s in package runs. None of
  these tests was changed by this feature, and none is slow on Linux or
  macOS. The per-test lists are in each host's
  `~/.rusty-biscuit/test-timings/…/slow-tests.jsonl`. No speed fix was
  attempted.
- **No diagnostic for an unknown `ctx` member** in DMLS. This gap predates
  the feature and was left alone (review 1, decision 20). Completion and hover
  already exclude the PID members from `ctx`.
- **Optional, reversible choices.** Each of these is a small, local change if
  the author ever wants it:
  - give category errors their own `NamespaceDocumentError` variant;
  - add a `failure: categories` token to the `integration/malformed` template;
  - escape angle brackets generically in the Markdown renderer, rather than
    relying on backticked descriptions.
