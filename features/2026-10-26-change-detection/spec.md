---
kind: feature
name: change-detection
date: 2026-10-26
status: human-in-the-loop
depends-on:
  # Gates planner integration (Phase 4) only; Phases 1-3 do not wait for it.
  - 2026-11-06-rust-ci-planner
related:
  - 2026-10-26-next-gen-pipeline
  - 2026-11-13-r2-evidence
reviewed: true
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
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-19"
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

  - id: advisory-manifest-source
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      The advisory command reads package manifests from the captured
      trees on each side of the comparison, not from cargo metadata,
      because cargo metadata reads only the working tree and cannot
      describe a historical or staged side.

  - id: test-selection-delivery
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      This feature finishes with advisory reporting only. If the savings
      study finds a promising case, automatic test selection is
      specified in a separate, later spec, reviewed against an exact
      eligibility rule, measured savings, its effect on what passing
      evidence proves, and rollback.
---

# Change detection and blast radius

Describe what changed and explain which code, packages, tests, and documents
may be affected. Here, **blast radius** means those downstream effects; it is
an explanation with stated limits, not a guarantee that everything else is safe.

[`detection-and-blast.md`](./detection-and-blast.md) contains the original
exploration. This spec supplies the delivery contract and takes precedence over
its incomplete bullets and draft commands. The evidence store design is covered by `2026-11-13-r2-evidence`. The
existing verifier decides whether prior passing evidence can be reused.

## Revision of 2026-11-19

A light refresh after `2026-11-13-r2-evidence` was revised. That revision
needs no design change here: this feature does not use the evidence Worker
API, and evidence (now in R2) is written only by GitHub Actions. What changes:

- **Cross-OS proof.** Windows and WSL2 are proven by the post-merge run (a
  push to `main`), which needs a merge; there is no nightly schedule, and a
  manually dispatched re-check of `main` recovers a lost run
  (`2026-11-06-merge-triggered-os-runs`, ruling `no-nightly`). See
  *Delivery and acceptance*.
- **Worth-it spike data.** Besides local JUnit reports, the spike (the
  *Potential savings* study under *Local studies*) may read R2 report blobs
  when a read-only credential is available (ruling
  `availability-not-host-roles`); availability is not a precondition.
  `insufficient-data` is an accepted, recorded outcome, not a spike failure.
  It closes Phase 4 for this feature (ruling `worth-it-insufficient-data`):
  the verdict is recorded with its counts and work stops at the advisory CLI.
- **Ordering.** `2026-11-06-rust-ci-planner` gates only planner integration;
  the advisory CLI does not wait for it.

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

The advisory library and CLI can ship independently of the Rust planner
port. The [automatic test selection](#automatic-test-selection) section sets
the conditions for considering a policy that schedules fewer tests. The
[open question](#where-should-automatic-test-selection-be-delivered-if-the-study-finds-a-promising-case)
asks where that policy should be specified if the study finds a promising case.

## Comparison inputs

Make the compared content explicit so that a report can be reproduced:

| Invocation | Compared content |
|---|---|
| `change` or `change repo` | `HEAD` versus current working-tree bytes, including staged, unstaged, and nonignored untracked paths. |
| `change repo --staged` | `HEAD` versus the index, reading staged bytes even if the working copy differs. |
| `change repo --base <commit> --head <commit>` | The two resolved commit trees, without local edits. Both options are required together and cannot combine with `--staged`. |

The committed comparison is direct tree-to-tree, not an implicit common-ancestor
comparison. A planner caller supplies its own base and head. Resolve each
revision once. Record the comparison mode, resolved revisions where available,
analyzer version, and identities of the captured inputs that affect the
report, including its comparison options. Use a repository identifier supplied
by the caller when available, or a local identifier that excludes remote
credentials. No mode fetches, executes repository code, or changes refs,
index, or files.

For the default mode, collect the union of changed paths but compare final
on-disk bytes with `HEAD`. A staged edit undone on disk is reported as a staged
path whose final content is unchanged, not as a changed declaration. An unborn
repository uses an empty base for local modes; explicit revisions must resolve.
Conflicted indexes, invalid revisions, and unreadable required Git objects are
errors, never successful empty reports.

Compare the available sides of additions, modifications, deletions, renames,
file-mode changes, and file-type replacements. Pair a removed path with an
added path as an inferred rename only when they have the same content and
entry type and the pairing is unique within the comparison. Otherwise keep
the removal and addition. Record executable-mode changes from the compared
Git entries or from worktree status when Git tracks file modes. Treat symlink
targets and submodule pointers as entry data. Read neither the symlink's
destination nor the submodule's contents. Exclude ignored untracked files and
independent nested repositories from the worktree scan.

Take package ownership and dependency inputs from the same side as the file
being analyzed. That lets a removed file retain its old owner and prevents
an unstaged manifest edit from changing a staged report. Capture input bytes
once per side and reuse them throughout the report. The worktree can change
while a report is being collected. If a selected entry disappears or changes
during capture, report the affected path and mark the requested analysis
incomplete. Content identities describe the bytes actually captured.

Display repository-relative paths with forward slashes. Keep Git path
identities lossless, with an explicit byte encoding in JSON for paths that
cannot be represented as UTF-8. If a path cannot be materialized on the
current filesystem, it can still appear in a committed comparison.

## Change descriptions

### Configuration

Compare TOML, JSON, and YAML using the repository's existing format parsers
without converting between formats. Represent a key path as an array of
literal segments, so `["service.timeout"]` and `["service", "timeout"]`
identify different keys. Attach old and new locations where the parser can
establish them. Ignore mapping key order when comparing values. Compare arrays
in order and report a changed array as a whole. Preserve scalar types,
including the difference between `1` and `"1"`. A byte change with equal
parsed values remains visible. Keep the file-level change and explain why
structured comparison was unavailable when a parser encounters duplicate
keys, unsupported tags or key types, or malformed data.

Recognize `Cargo.toml` and Cargo lockfiles for Rust-specific descriptions.
Other configuration files receive structural comparisons without guessed
meaning: a changed `timeout` key does not establish which consumers read it.
Repository-specific configuration adapters and other package managers' semantics
are outside initial delivery.

Omit raw configuration values and source snippets from the report, including
parser diagnostics in JSON and on stderr. Ordinary configuration changes
expose key paths, types, and change kinds. Cargo dependency descriptions expose
the dependency fields listed below, with credentials, query strings, and
fragments stripped from source URLs. If an unparseable source locator cannot
be sanitized, omit it and report a diagnostic.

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

For the advisory report, derive declared workspace membership and path
dependency links from the workspace and member manifests on each side,
including member patterns, exclusions, and inherited dependency declarations.
Keep old and new links so a removed dependency can still explain why its
former consumer may be affected. Report direct and transitive consumers with
a connecting path. Describe target- and feature-conditional links as declared
possibilities. Report external dependencies and unresolved inheritance without
guessing which workspace packages use them.

**Reader's note.** Cargo metadata run in the current checkout would see today's
manifests even when the comparison requests staged or historical data. Using
the captured manifests avoids that mix-up and lets the CLI work without
checking out a revision or resolving packages from a registry. Where the
advisory analyzer cannot establish membership or resolve a path on that side,
it reports the gap. A planner integration would continue to use the planner's
existing offline Cargo metadata and established rules for choosing work.

### Tests and coverage

Describe added, removed, and modified test declarations and known relationships
to changed code or repository inputs. Identify tests by package and target
when those are known, plus module path and declaration name on each side.
A source declaration is a candidate identity. Macros, feature settings, or
target conditions can change the names actually listed by a compiled test
binary. A reference from a test to a declaration records a source relationship.
Shared setup can affect multiple tests, and the reference alone cannot establish
which behavior a test verifies.

"Coverage" here means limits of static analysis, not measured runtime test
coverage. Do not invent a coverage percentage or infer lost behavioral coverage
from a deleted reference. Runtime instrumentation and a historical test-to-symbol
coverage database are outside this feature.

Use the planner's established [test-input rules](../../docs/cicd/test-inputs.md)
when reporting relationships inferred from embedded files, shared helpers,
Markdown transclusions, and declared cross-package source inputs. Use both
sides for deleted or moved inputs. Reuse facts from the existing index when
they describe the requested comparison. If matching index data or a shared
implementation is unavailable, report that gap and retain the other advisory
findings. Paths assembled at runtime can escape those rules.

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

This declares that the document may need review when either listed file
changes. Match exact paths, including the old path of a deletion or move.
Preserve Sniff's lexical normalization of `.` segments and absolute paths
under the captured repository root. Prefer repository-relative paths in new
declarations, especially when the same report will be generated on another
host. The grammar remains a list of paths to individual files.

The advisory report intentionally extends matching to any changed path named
in a declaration, including manifests. For example, changing
`example/lib/Cargo.toml` makes the document above a candidate even when the
document itself is unchanged. Read raw frontmatter from Markdown
files visible on each side, including unchanged documents. Match a declaration
against the path on its own side, so an added or removed declaration remains
visible. A candidate identifies the document's old and new locations when
known, whether it still exists on the new side, and which declaration matched.
Read frontmatter only and reuse it across the two sides when the document
content is identical.

Share interpretation with the `sniff` package's
[`parse_blast_radius`](../../sniff/lib/src/filesystem/docs.rs#L926), the
function that reads and normalizes the path list. The advisory report should
surface malformed entries and unresolved targets while retaining valid entries
from the same document. A path missing from both compared trees can be
unresolved. A path that existed on the old side and was deleted remains a
valid match. The existing `sniff blast-radius` command keeps its source-only
filter and current handling of malformed metadata. This feature requires no
repository-wide metadata rewrite.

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

Support `--json` and `--plain`. Document a versioned JSON schema for the
comparison context, changes, relationships, analysis limits, and diagnostics.
Include a stable diagnostic code, affected analysis, comparison side, and
path or location when known. Sort records by stable report identities, and
keep timestamps and elapsed time out of the deterministic report. Human
output summarizes changes and limits before listing effects, using
`biscuit-terminal` components.

For an accepted `--json` invocation, write one JSON report to stdout,
including diagnostics and a run outcome of completed, partial, or failed.
Human-readable diagnostics go to stderr in text modes. Use these exit codes:

| Code | When to return it |
|---|---|
| `0` | The report completed, including an empty comparison or a known limit such as file-level reporting for an unsupported language or a changed malformed configuration file. |
| `1` | The requested comparison could not be performed or required inputs could not be captured reliably. Mark available results as partial, or record failure when no results can be reported. |
| `2` | The arguments are invalid. |

Outside a repository, a bare invocation without output options shows help.
An explicit `repo` request or a request for JSON fails with exit `1`. Never prompt.

The Rust planner remains the only authority selecting required work and writing
the canonical plan. Analysis is not a second scheduler, a passing observation,
or permission to reuse evidence. Store required work by
`{package, environment, gate}`; derive areas for grouping only. Preserve event
environment selection, prompt exclusions, existing narrowed filters, compilation
of unchanged direct consumers, completion checks, and merge-gate behavior.

Before activating automatic narrowing, define its selection-policy identity,
compatible plan fields, and verifier rules. Apply
[schema-version rules](../../docs/cicd/schema-versions.md) to changed contracts.
Keep the existing cross-host exception limited to exact-tree test-input cells
with the same filter. A filtered pass cannot satisfy a full suite, and a
changed or incompatible filter cannot inherit an old pass. Missing, stale,
partial, or failed analysis retains existing selection for affected packages;
it must not produce an empty plan or an implicit full-workspace run.

## Local studies

Use existing figures when they answer the specific question. Any new
measurement uses a quick sample on one host. Keep the studies out of CI.

- **Potential savings.** Start with a small sample of current plans and
  passing reports. Count only tests the planner still executes after
  reusing evidence. Estimate the execution time a plausible filter could
  remove and compare it with the cost of analysis. Compilation is a separate
  cost because a filtered test run still compiles the full archive. Use
  available local JUnit reports or read-only R2 report access. Record the
  number of plans and reports used, missing data, and the verdict. If the
  sample cannot support a verdict, record `insufficient-data` and close
  planner integration for this feature, as the author ruled. If the estimate
  shows little benefit, ship the advisory CLI and stop there.
- **Safety of a specific filter.** Consider history only if the savings study
  identifies a worthwhile candidate and there is a precise rule to evaluate.
  Use a quick local replay of available failing test reports with their
  original comparison inputs. Record which failures the rule would have
  excluded and which runs could not be evaluated. Use fixed examples to
  exercise fallback for macros, traits, build scripts, and runtime reads.
  A replay with zero observed misses supplies supporting evidence for those
  examples. Approval still requires an argument that the rule covers the
  eligible cases. This study does not gate advisory delivery.

## Delivery and acceptance

1. **Phase 1 — Establish inputs and limits.** Check which declaration and
   reference facts Tree Hugger can supply from captured bytes. Document the
   comparison and report schemas with examples. Run the potential savings
   study from the inputs available and record the verdict before any planner
   integration work.
2. **Phase 2 — Deliver reports.** Implement the library and CLI, including
   old/new analysis, configuration/dependency descriptions, documentation
   matching, and visible uncertainty. Add only required shared-owner improvements.
3. **Phase 3 — Verify and document.** Use fixed, self-contained fixtures for the
   behaviors below. Deliver package topic pages, overview README, CLI help,
   dependency documentation, and relevant skill updates alongside code. Record
   checks and approved departures in an implementation log.
4. **Phase 4 — Opt-in test selection (conditional).** The author must decide
   where to deliver this work if the savings study finds a promising case.
   A policy needs the completed planner port and the safeguards below before
   it can be activated.

Acceptance covers these cases.

- Staged bytes differ from disk, and a staged edit undone on disk remains
  visible without inventing a declaration change. Unborn repositories compare
  against an empty base. Conflicts and unreadable Git objects fail clearly.
- A committed comparison produces the same report in clean and dirty
  checkouts of the same repository with the same captured context. Fixtures
  change workspace membership and dependency declarations between revisions
  and outside the index. Include ambiguous rename candidates, file-mode
  changes, symlinks, and submodule pointers.
- Mixed source and test files, duplicate declaration names, changes outside
  extracted declarations, and macro, trait, or generated-code limits retain
  their respective observations and uncertainty.
- Configuration fixtures cover duplicate keys, parse failures, unsupported
  files, scalar types, array order, and literal keys containing dots. Check
  that raw values, parser excerpts, and source URL credentials stay out of
  both the machine and human reports.
- Documentation fixtures cover an unchanged document with an affected input,
  a removed declaration, malformed entries alongside valid ones, and a deleted
  input. The new command can match a changed manifest. The existing Sniff
  command retains its current results for the same fixture.
- Relationship cycles terminate and repeated identical inputs produce stable
  machine output. Required read failures are distinguishable from supported
  file-level results and successfully completed empty reports.

Verify that advisory reports leave planner selection and evidence decisions
unchanged. Apply ordinary repository CI. Pull requests prove scheduled Linux
and macOS cells, with lint and check scheduled on Linux under the current
rules. Post-merge CI supplies Windows and WSL2 proof after the merge; there
is no nightly, and a manually dispatched re-check of `main` recovers a lost
run. Reuse qualifying evidence for the
same cell and run the required checks when it is absent.

## Automatic test selection

The goal is to schedule fewer test executions where a precise rule can
establish that the omitted tests cannot be affected. Ship the advisory
report independently. If the author approves carrying planner work forward,
limit any opt-in policy to cases with known relevant relationships and keep
ordinary selection for everything else.

Document the exact eligibility rules, fallback triggers for macros, traits,
conditional compilation, shared setup, and runtime inputs, and the mapping
from source declarations to compiled test identifiers. Preserve existing
compile checks and other gates. The producer must confirm the planned filter
against the test archive's listing before any filtered execution. If the listing
is unavailable, the identities differ, or the filter selects no tests, the
producer cannot report a pass for that filtered cell. The canonical planner
must select the ordinary suite before any fallback run, so the plan, execution,
completion record, and evidence all describe the same work. The completion
checker must still account for every selected test, and the evidence verifier
must enforce the exact filter and compatible policy. Rollback disables the
policy. Filtered results are ineligible for full suites in every mode.

File-local reference analysis cannot establish that a Rust declaration has no
workspace callers. No Rust source-symbol exclusion is established by this
draft. Compiler- or runtime-assisted dependency tracking is outside this
feature's scope.

## Open Questions

### Where should automatic test selection be delivered if the study finds a promising case? (resolved by ruling `test-selection-delivery`: separate spec)

The draft gives planner integration a conditional phase, but the current
analysis cannot establish which Rust source changes are safe to use for
skipping tests. Any activated rule also changes what a passing test report
proves. This choice applies only to a promising result. The existing author
ruling still closes planner work for this feature when the result is
`insufficient-data`.

| Option | Pros | Cons |
|---|---|---|
| Keep opt-in planner integration in this feature. | The same implementation can carry the study and a proven filter through to CI. | The feature stays open while the team defines and reviews a rule, its effects on reusable evidence, and its rollback. A promising estimate may arrive before a safe rule exists. |
| Finish this feature with advisory reporting and specify a promising filter separately. | The CLI can ship on its own. A follow-up can be reviewed against an exact eligibility rule, measured savings, and changes to what counts as passing evidence. | Scheduling savings arrive later and need a second review. |

**Recommendation.** Finish this feature with advisory reporting and move a
promising filter to a separate spec. The evidence and completion rules can
then be reviewed against a concrete filter with known inputs and failure
cases. The savings study gives the author a basis for deciding whether that
follow-up is worth doing.
