---
kind: fix
created: 2026-12-27
status: draft-spec
area: ci-planner
related:
    - 2026-12-25-change-aware-scope
    - 2026-12-04-blast-radius
    - 2026-12-04-runnable-test-dependents
---

# Reduce testing by identifying which Rust symbols changed

A developer runs `cargo fmt --all` on a clean branch. If the resulting diff
changes only formatting, the report can list the files it reformatted.
The change adds **zero** symbols, consumers, tests, lint or compile checks
to the plan and invalidates no otherwise eligible evidence. If the developer
also fixes one function, the impact must match that of the fix alone.

A prompt author should eventually be able to ask which functions and tests
that fix reaches and get the same findings the planner used. This draft
defines the shared analysis and its first CI consumer. The prompt integration
is planned follow-up work.

## Starting point

[Current state](current-state.md) records the 29 to 21 executing cells in
the previous replay. That example changed no shipped Rust code. The one
recorded production analysis proposed full L1 for all five packages. Neither
result predicts savings from production symbol selection.

[Tree Hugger](../../../tree-hugger/docs/blast-radius.md) already compares
declarations, distinguishes signature, body, documentation and formatting
edits, and follows references to Rust tests within a package. Its syntax
analysis has limits. A package boundary or a search depth limit can hide a
caller. Today [CI narrows test-only Rust changes](../../../docs/cicd/test-inputs.md#when-only-test-code-changed)
and reports production candidates separately. Extend these paths together.

## Who decides what

| Owner | Responsibility |
|---|---|
| `tree-hugger` | Compare source snapshots, classify changes, trace consumers and tests, explain potential effects and gaps. Provide reusable Rust rules through the library and `hug`. |
| `ci-planner` | Supply the comparison and repository scope. Combine findings with file readers, package policy, gates, environments, evidence and merge obligations. Emit the only resolved CI plan. |
| Darkmatter | Eventually expose the shared findings as structured, request-scoped context for prompt authors. |
| Claudine | Use that context through prompt composition. |

A rule about which callers a signature change may break belongs in Tree
Hugger. A rule requiring Linux compilation or a particular L2 backend belongs
in the planner. A prompt can use partial findings to guide investigation
even when CI must retain the whole suite. Tree Hugger must remain usable
without this repository's policies or a dependency on the planner.

## Phase 1 — Exclude formatting before following references

Compare the actual base and head snapshots. Use the same classification for
the working tree and committed diffs given equivalent inputs. Never infer
equivalence from the command name, commit message or a whitespace-stripped
text comparison.

1. Identify formatting independently in each edited region, including
   regions outside declarations. Ignore layout and ordinary comment changes
   wherever they have no observable effect. Preserve the original locations
   for reporting. A line shift alone cannot change symbol identity.
2. Keep meaningful edits in mixed files. Account for changes to literals,
   doc comments, attributes, macro input, token grouping and ordering.
   A formatter can change syntax such as import order or trailing commas.
   Only discard such edits when the applicable Rust rule establishes that
   they preserve meaning. Record why any remaining edit needs analysis.
3. Check for consumers that observe source bytes or locations, including
   embedded source, source-reading tests, build scripts and line-sensitive
   macros. An observable input change has its own impact even if the Rust
   declaration is unchanged. Preserve that route without inventing callers
   of an unchanged symbol. If observability cannot be resolved, retain the
   affected ordinary scope and explain why.
4. Feed equivalent inputs into selection and gate-input identity together.
   Reuse the shared classification in evidence handling. Keep actual commit
   and tree identifiers, provenance, environment and eligibility checks
   intact. Never rewrite a receipt. Version any changed identity contract
   and prevent incompatible readers from accepting an unverified match.

A formatting report is informational. Existing requirements independent of
the diff still apply. No new CI job is needed to report formatting.

## Phase 2 — Explain changes at declaration level

For Rust, cover functions, methods, structs, enums, traits, implementations,
modules, constants, statics, type aliases and macro definitions. Associate
field, variant and associated-item edits with their enclosing declaration.
Keep unrelated siblings out of the result. Retain file-level changes such as
imports, conditional compilation and module wiring when they affect binding.

For each change, expose the package, qualified symbol, kind, visibility,
base and head locations where present, and all applicable change classes.
Distinguish additions, removals, moves, renames, visibility, signatures,
attributes, documentation and implementation edits. Use removal plus
addition when correspondence is ambiguous. Preserve existing CLI output
contracts or explicitly version changes.

Trace from both revisions so deleted references and former consumers remain
visible. Follow callers, reexports, implementations and downstream workspace
consumers within the requested scope. Deduplicate cycles and tests while
retaining the reasons each was reached. Identify runnable tests by package,
target and test name. Distinguish tests removed at head from runnable tests.

Expose direct changes separately from transitive effects. Return the scope
searched, supporting reference paths and completeness by affected region.
Report unresolved dispatch, macros, missing inputs, unsupported syntax,
unsearched consumers and exhausted budgets. An empty partial result cannot
establish that no tests are affected.

### General impact rules

| Edit | What Tree Hugger should investigate |
|---|---|
| Function or method body | Behavioral callers and their tests, including callers through a public API |
| Signature, visibility, removal or rename | Former and current users, potential compilation failures and behavioral effects |
| Added declaration | New tests and possible changes to name or method resolution |
| Struct field or enum variant | Construction, matching, layout, derived behavior and serialization |
| Trait or implementation | Implementors, bounds and dispatch sites, including unresolved calls |
| Constant, macro or attribute | Uses, expansions, generated behavior and configuration-dependent consumers |
| Documentation | Doctests and other documentation readers |

Visibility alone never bounds behavioral reach. A private helper behind a
public function can change results in another package. A public function
with an unchanged signature can still break its behavioral contract.

## Phase 3 — Evaluate CI reductions against ordinary runs

Use the existing candidate report to compare proposed production selections
with required execution. Keep ordinary production coverage during evaluation.
Apply the formatting rule independently once its equivalence checks pass.

For each package, combine all changed symbols and independent file inputs.
Decide lint, compilation, downstream checks and each test tier separately.
Incomplete analysis widens the affected scope even if another edit produced
a precise match. Never drop a requirement because a search found zero tests.
Keep existing test-only narrowing, empty-filter failures and evidence rules.

Replay representative small fixes, broad refactors, formatting-only and mixed
diffs against the same baseline. Record tests, binaries, tiers and compile
checks omitted, analysis time, fallback reasons and failures outside the
proposed selection. Use existing run data for elapsed time and runner minutes.
Count work restored at merge separately. Label estimates and report the
sample size. Do not extrapolate test counts directly to CI cost.

Before enforcing a production rule, document its supported cases, replay
results, missed failures and fallback behavior. Keep any rule with an
unexplained miss advisory. Promotion requires an explicit policy decision
covering evidence, merge restoration and release coverage. A narrowed pass
proves only what ran. Preserve `ci-gate` and the existing OS schedule.

## Phase 4 — Planned prompt integration

Proposed Darkmatter properties use the same comparison and analysis result.

| Property | Value |
|---|---|
| `ctx.changed_symbols` | Direct declaration changes and classifications |
| `ctx.changed_tests` | Directly edited tests, including removals |
| `ctx.formatting_changes` | Informational formatting edits |
| `ctx.blast_radius_symbols` | Affected symbols with paths back to the changes |
| `ctx.blast_radius_tests` | Relevant runnable tests and the reasons they were selected |
| `ctx.blast_radius_files` and `ctx.blast_radius_packages` | Affected files and packages |
| `ctx.blast_radius_public_api` | Affected public declarations and potential compatibility effects |
| `ctx.blast_radius_confidence` | Search scope, completeness and unresolved cases |

For example, a review prompt could include the following.

```md
Review {{ ctx.changed_symbols }} against callers in {{ ctx.blast_radius_symbols }}.
Check which behaviors {{ ctx.blast_radius_tests }} covers.
Explain any gaps identified by {{ ctx.blast_radius_confidence }}.
```

Resolve lazily, at most once per comparison in a composition request. Reuse
the captured repository context and access policy. Distinguish unavailable
analysis from a successful empty result. Preserve the separate meaning of
existing `blast-radius` frontmatter. A prompt author needs no CI configuration.

## Acceptance cases

Verify locally with paired snapshots and existing replay tools.

- Compare an unchanged tree with a clean branch after `cargo fmt --all`.
  Include a fixture with a nonempty formatting diff. For formatting alone,
  only the informational report and actual revision metadata may differ.
  Verify evidence reuse as well as the selected work.
- Format a file containing two functions and edit one body. Compare with
  the body edit alone. Both reach the same symbols, tests and gates.
- Change whitespace inside a string, a doctest, a macro-sensitive token or
  a file embedded as text. Preserve each observable effect.
- Change a private helper reached through a public method in another
  package. Show the downstream test and reference path. Change the public
  signature separately and show the additional compatibility risk.
- Remove a variant and move a method. Preserve former consumers and avoid
  conflating same-named methods on different types.
- Combine a known caller with unresolved trait dispatch or a depth limit.
  Report the known match and the gap. CI retains sufficient ordinary scope.
- Compare the library, CLI and planner candidate report for identical
  snapshots and scope. They must agree on findings. When prompt support
  lands, verify the same agreement through Darkmatter and Claudine.
