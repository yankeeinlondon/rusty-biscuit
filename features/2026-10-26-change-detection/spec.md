---
kind: feature
name: change-detection
date: 2026-10-26
status: draft-spec
depends-on:
  # Gates planner integration (Phase 4) only; Phases 1-3 do not wait for it.
  - 2026-11-06-rust-ci-planner
related:
  - 2026-10-26-next-gen-pipeline
  - 2026-11-13-r2-evidence
reviewed: false
implemented: false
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
  reviewed_by: string -> the agent and model used in the spec review
  reviewed_on: date -> the date the spec was reviewed
  review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented_by: string -> the agent who implemented the plan
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 0
needs_rulings: false
rulings:
  - id: worth-it-insufficient-data
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      When the worth-it spike ends with `insufficient-data`, Phase 4 is
      closed for this feature: record the verdict with its counts and stop at
      the advisory CLI. A later rerun with more data is a new spec.
---

# Change detection and blast radius

Describe what changed and explain which code, packages, tests, and documents
may be affected. Here, **blast radius** means those downstream effects; it is
an explanation with stated limits, not a guarantee that everything else is safe.

[`detection-and-blast.md`](./detection-and-blast.md) contains the original
exploration. This spec supplies the delivery contract and takes precedence over
its incomplete bullets and draft commands. The evidence store belongs to
`2026-10-26-next-gen-pipeline`; this feature neither stores test results nor
decides whether a previous passing run is reusable.

## Revision of 2026-11-19

A light refresh after `2026-11-13-r2-evidence` was revised. That revision
needs no design change here: this feature does not use the evidence Worker
API, and evidence (now in R2) is written only by GitHub Actions. What changes:

- **Cross-OS proof.** Windows and WSL2 are proven by the post-merge run (a
  push to `main`), which needs a merge; the nightly schedule is only
  recovery. See *Delivery and acceptance*.
- **Worth-it spike data.** Besides local JUnit reports, the spike may read R2
  report blobs when a read-only credential is available (ruling
  `availability-not-host-roles`); availability is not a precondition.
  `insufficient-data` is an accepted, recorded outcome, not a spike failure.
  It closes Phase 4 for this feature (ruling `worth-it-insufficient-data`):
  the verdict is recorded with its counts and work stops at the advisory CLI.
- **Ordering.** `2026-11-06-rust-ci-planner` gates only planner integration;
  the advisory CLI does not wait for it. *Why this is last* now says so.

## Why

The current planner usually selects a package's test suites when its source
changes. It already makes narrower selections for files read by tests, excludes
internal prompt changes, and reuses qualifying passing evidence. More precise
descriptions can help developers review changes and find documentation to update.
Whether they can safely remove more test execution is a separate question.

The current contracts are [CI behavior](../../docs/topics/ci-cd.md),
[test-input selection](../../docs/cicd/test-inputs.md), and
[evidence qualification](../../docs/cicd/evidence.md). The prerequisite
`2026-11-06-rust-ci-planner` ports planning without intentionally changing those
selection rules. This feature must not introduce a scheduling change into that port.

## Outcome and delivery boundary

Create a `change-detection` package area containing the `change-detection`
library and `change-detection-cli` package, with binary `change`. The library
owns analysis; the CLI exposes it without another implementation. Initial
detailed source analysis targets Rust in this workspace. Other languages retain
file-level reporting and explicit unsupported-analysis reasons; supporting a
language in Tree Hugger does not establish complete dependency analysis for it.

Deliver a deterministic, versioned report with:

- Changes to paths, configuration values, declarations, dependency declarations,
  and tests, retaining both old and new identities where available.
- Package ownership and possible downstream effects, with the reason and
  evidence behind each relationship.
- Documentation candidates from existing frontmatter declarations.
- Explicit incomplete-analysis reasons. An empty relationship list must never
  be presented as proof that a change has no downstream effects.

**Reader's note:** the original proposal treated static symbol mapping as
straightforward. Tree Hugger currently resolves references within one file,
not across the workspace, and its changed-file command lists current
declarations rather than comparing old and new declarations. See
[reference analysis](../../tree-hugger/docs/references.md),
[coverage limits](../../tree-hugger/docs/references/coverage.md), and
[changed-file reporting](../../tree-hugger/docs/symbol-reports/changed-files.md).
Reusing those capabilities is useful, but treating them as a complete call
graph could hide regressions. Separate observed changes, proven local
relationships, declared relationships, and possible effects in every report.

Automatic test reduction is gated on the spikes below (see
[Automatic test selection](#automatic-test-selection)). Until a narrowing
policy is activated, analysis is advisory and the canonical planner's selection
stays unchanged. The CLI can deliver value independently: its implementation
need not wait for the planner port, but planner integration does.

## Comparison inputs

Make the compared content explicit so that a report can be reproduced:

| Invocation | Compared content |
|---|---|
| `change` or `change repo` | `HEAD` versus current working-tree bytes, including staged, unstaged, and nonignored untracked paths. |
| `change repo --staged` | `HEAD` versus the index, reading staged bytes even if the working copy differs. |
| `change repo --base <commit> --head <commit>` | The two resolved commit trees, without local edits. Both options are required together and cannot combine with `--staged`. |

The committed comparison is direct tree-to-tree, not an implicit common-ancestor
comparison. A planner caller supplies its own base and head. Record repository
identity, resolved revisions, comparison mode, analyzer version, and content
identities for analyzed inputs. No mode fetches or changes refs, index, or files.

For the default mode, collect the union of changed paths but compare final
on-disk bytes with `HEAD`. A staged edit undone on disk is reported as a staged
path whose final content is unchanged, not as a changed declaration. An unborn
repository uses an empty base for local modes; explicit revisions must resolve.
Conflicted indexes, invalid revisions, and unreadable required Git objects are
errors, never successful empty reports.

Analyze both sides of additions, modifications, deletions, renames, file-mode
changes, and file-type replacements. A rename retains old and new paths when
established; otherwise report removal plus addition without guessing. Map
ownership on each side so moved or deleted packages remain attributable.
Ignored untracked files, submodule contents, and independent nested repositories
are not recursively analyzed. Report a changed submodule pointer as such.

Capture each file's bytes once for all analysis of that file.

## Change descriptions

### Configuration

Parse TOML, JSON, and YAML as structured values using existing repository
libraries. Distinguish added, removed, modified, and type-changed keys, with
unambiguous key segments and old/new locations. Preserve array order; report
array changes as a whole initially rather than inventing element identity.
Formatting-only or comment-only edits remain visible as byte changes even when
parsed values are equal. Retain scalar types; do not equate `1` with `"1"`.
Ambiguous duplicate keys, unsupported tags, or parse failures retain the raw
file change and a diagnostic instead of a semantic no-change claim.

Recognize `Cargo.toml` and Cargo lockfiles for Rust-specific descriptions.
Other configuration files receive structural comparisons without guessed
meaning: a changed `timeout` key does not establish which consumers read it.
Repository-specific configuration adapters and other package managers' semantics
are outside initial delivery.

Do not echo configuration values into terminal or JSON output by default;
key paths and change kinds explain the change without copying credentials.
Value display, if provided, requires an explicit option.

### Source and public interface

Compare declarations extracted from old and new bytes. Report added, removed,
modified, and unchanged declarations, with separate flags for body, signature,
visibility, attributes, and documentation changes when supported. Match by file,
containing declaration, kind, and qualified name only when unambiguous; uncertain
moves or renames remain removal/addition candidates. Do not assume extractor
IDs remain stable across moves or edits.

A visible signature change is a **possible public-interface change**, not a
compiler-verified compatibility judgment. Reexports, trait implementations,
conditional compilation, macros, constants, generated code, and build scripts
can affect behavior without an ordinary function-body change. Retain unassigned
changed ranges at file level; do not discard edits outside extracted declarations.
A file can contain both production and test code; retain both roles rather than
choosing one label for the entire file.

### Dependencies

Describe Cargo normal, development, and build dependencies separately, retaining
renames, versions, sources, optional status, feature selection, target conditions,
and workspace inheritance. Compare lockfile package identity and resolved
versions separately from manifest requirements. A lockfile edit does not by
itself prove which active target or feature uses that resolution.

Distinguish workspace-member edges from external dependencies. Report direct
and transitive consumers separately and explain the connecting path. Use Cargo
metadata for member edges with the planner's existing offline, no-dependencies
contract; do not add registry access or full dependency resolution to planning.
An unresolved inherited value or conditional edge remains explicitly uncertain.
JavaScript peer dependencies are not Rust build dependencies; their analysis
is deferred with other package managers.

### Tests and coverage

Describe added, removed, and modified test declarations and known relationships
to changed code or repository inputs. A reference from a test to a declaration
proves a reference, not that the declaration's behavior is asserted. Shared
setup references do not identify an exclusive set of tests.

"Coverage" here means limits of static analysis, not measured runtime test
coverage. Do not invent a coverage percentage or infer lost behavioral coverage
from a deleted reference. Runtime instrumentation and a historical test-to-symbol
coverage database are outside this feature.

Reuse the established test-input rules, including embedded files, shared-helper
binary selection, Markdown transclusions, declared cross-package source inputs,
and deletion/rename handling. Do not replace that index with name matching or
claim that paths assembled at runtime are fully understood.

## Impact reporting and documentation metadata

Every effect carries its origin: an established syntax relationship, a Cargo
dependency, an explicit documentation declaration, or an uncertain candidate.
Include the connecting path for indirect effects. Walk cycles once, deduplicate
results, and disclose truncation or unsupported boundaries. Limits must not turn
partial results into a claim of completeness.

An analyzer's complete region means complete under its stated file-local rules.
It does not prove the absence of callers in another file or effects from runtime
data, environment variables, generated code, or dynamic dispatch. Unknown
relationships remain unknown.

Preserve `kind` as defined in the [kind catalog](../../docs/kind-documents.md)
and [schema](../../schemas/kind.yaml). It classifies documents; it does not
specify dependency direction or authorize excluding work. A document need not
have `kind: canonical-documentation` to participate in impact reporting.

The existing `blast_radius` grammar is a list of repository-root-relative file
paths, as used by [Sniff's documentation matching](../../sniff/docs/cli/repo_blast-radius.md):

```yaml
kind: canonical-documentation
blast_radius:
  - example/lib/src/parser.rs
  - example/lib/Cargo.toml
```

This declares that the document may need review when either file changes;
it does not mean editing the document changes those source files. Match exact
paths, including the old path of a deletion or move. Preserve existing normalization
of `.` segments and absolute paths inside the repository to repository-relative
form; prefer portable relative paths for new declarations. Do not silently add directory-prefix, glob, symbol,
or concept-tag semantics to this list. Report malformed entries and unresolved
declarations as diagnostics. Existing non-list declarations need correction;
do not quietly treat them as empty dependencies or require a repository-wide
metadata rewrite.

The new report intentionally extends documentation candidates to listed
non-source inputs such as manifests. Consult declarations on both sides so a
removed declaration cannot hide an effect. Label matches as declared candidates.
Keep the existing `sniff blast-radius` command's behavior unchanged; share
metadata interpretation through its existing owner rather than maintaining two
grammars. Symbol-to-document metadata is deferred: file-level declarations
already provide a useful contract.

## Library, CLI, and planner boundaries

Use focused `sniff` discovery for repository/package ownership and Git state,
and in-process `gix` for historical/index bytes where a focused API is missing.
Keep shared discovery improvements in `sniff`, extraction improvements in
`tree-hugger`, and comparison/impact composition in `change-detection`. Do not
launch a subprocess per file or symbol. Read only requested domains; share
captured repository facts and parse each distinct content once per report.

Resolve user file references through the `biscuit-file` package's
[`FileReference`](../../biscuit-file/lib/src/file_reference/mod.rs), which
interprets portable file references, using captured repository context. Keep
historical Git paths as tree lookups so deleted files need not exist on disk.
Use `biscuit-hash` for new content identities. No shared analysis cache or
evidence-store extension is required; any later cache must bind content and
analyzer semantics and preserve incomplete-analysis reasons.

Support `--json` and `--plain`. JSON has an explicit schema version, comparison
context, changes, relationships, completeness, and diagnostics; ordering is
stable for identical inputs. Human output summarizes changes and limits before
listing effects, using `biscuit-terminal` components. Diagnostics go to stderr
without corrupting JSON stdout. Exit `0` means a complete report, including a
valid empty report; `1` means failed or incomplete requested analysis, with any
partial JSON explicitly marked; `2` means invalid arguments. Successfully
reporting a known capability limit is not an execution failure: exit `0` can
carry limited relationship coverage, which remains explicit in JSON and text.
Outside a repository, a
bare invocation shows help; an explicit `repo` request fails. Never prompt.

The Rust planner remains the only authority selecting required work and writing
the canonical plan. Analysis is not a second scheduler, a passing observation,
or permission to reuse evidence. Store required work by
`{package, environment, gate}`; derive areas for grouping only. Preserve event
environment selection, prompt exclusions, existing narrowed filters, compilation
of unchanged direct consumers, completion checks, and merge-gate behavior.

Before automatic narrowing is activated, define its selection-policy identity,
compatible plan fields, and verifier rules before activation. Apply
[schema-version rules](../../docs/cicd/schema-versions.md) to changed contracts.
Do not extend the existing cross-host exception for narrowed test-input cells
to source-symbol filters. A filtered pass cannot satisfy a full suite, and a
changed or incompatible filter cannot inherit an old pass. Missing, stale,
partial, or failed analysis retains existing selection for affected packages;
it must not produce an empty plan or an implicit full-workspace run.

## Spikes

These decide whether and where automatic narrowing is activated. They run
locally; they do not justify new CI jobs or a multi-host benchmark campaign.

- **Is it worth it?** With evidence reused per package, measure how much test
  time remains that finer detection could remove, from a small sample of
  current plans and passing reports. Separate compilation cost
  from execution cost: filtering tests still compiles their archive. Summarize
  removable execution time, analysis overhead, and missing data. Use existing
  figures if they already settle whether savings are meaningful. Data
  sources are local JUnit reports and, when a read-only R2 credential is
  available, the evidence store's report blobs; the spike checks what is
  present and does not require either. Too little data yields the verdict
  `insufficient-data`, which is an accepted outcome recorded with its
  counts, not a failure of the spike or of delivery.
- **`tree-hugger` readiness:** inventory old/new extraction, cross-file
  references, macros, traits, generated inputs, and test identity. Identify useful existing
  APIs and necessary owner changes rather than presuming a workspace-wide graph.
- **Is it safe?** Replay history locally: for past failing tests, find how
  often a proposed filter would have wrongly skipped them, alongside small
  fixed examples for macros, traits, build scripts, and runtime-read files.
  Report incomplete history honestly; no observed misses in a sample is not
  proof of safety, and replay is not an acceptance gate for the advisory CLI.

## Delivery and acceptance

1. **Phase 1 — Establish inputs and limits.** Run the spikes and document comparison/report schemas with examples.
2. **Phase 2 — Deliver reports.** Implement the library and CLI, including
   old/new analysis, configuration/dependency descriptions, documentation
   matching, and visible uncertainty. Add only required shared-owner improvements.
3. **Phase 3 — Verify and document.** Use fixed, self-contained fixtures for the
   behaviors below. Deliver package topic pages, overview README, CLI help,
   dependency documentation, and relevant skill updates alongside code. Record
   checks and approved departures in an implementation log.
4. **Phase 4 — Opt-in narrowing (conditional).** Only when the spikes show a
   safe, worthwhile subset; see [Automatic test selection](#automatic-test-selection).

Acceptance covers staged bytes differing from disk, unborn repositories,
committed comparisons unaffected by dirty files, additions/deletions/moves,
ownership changes, mixed source/test files, parse failures, unsupported files,
configuration type/order changes, workspace-inherited dependencies, and edits
outside extracted declarations. Include same-named declarations, ambiguous
references, trait/macro/generated-code limits, cycles, partial reports, and
deleted documentation declarations. Verify stable machine output and that
configuration values are omitted by default.

Verify advisory reports leave planner selection and evidence decisions unchanged.

Local L1 and lint pass on macOS and Linux, which the pull request also proves.
Windows and WSL2 are proven by the post-merge run (a push to `main`), so that
proof follows the merge; the nightly schedule only recovers coverage the
post-merge run did not complete.

## Automatic test selection

The author's goal is that the planner requires less evidence wherever doing so
is safe; the spikes decide where that is. The advisory CLI ships regardless.
Narrowing is added only as opt-in selection for a precisely supported subset in
which every relevant relationship is understood, with unchanged selection as the
fallback. Before activation, specify that subset, how macros, traits,
conditional compilation, shared setup, and runtime inputs force fallback, exact
test identities, filter-aware evidence qualification, policy versioning, and
rollback. Today's file-local reference analysis cannot establish the absence of
workspace callers, and historical samples alone cannot establish completeness.
Compiler- or runtime-assisted dependency tracking is out of scope.

## Why this is last

It is an optimization of a working system and nothing else depends on it.
"Last" applies to planner integration, which waits for
`2026-11-06-rust-ci-planner`; the advisory CLI does not. Value
exists without CI too, in the CLI's descriptions of a change. If the "is it
worth it" spike comes back low, this stops at that CLI.
