---
kind: feature
name: just-recipe-contracts
date: 2026-12-25
status: draft-spec
depends-on: []
reviewed: false
review-iterations: 0
clarified: false
implemented: false
---

# Make Just workflows predictable across package areas

## Outcome

A developer can start a specification workflow with the same command in
any participating area, tell which checks an area supports, and trust
the result of a recipe from a script. A maintainer can change how a shared
operation works without updating a second implementation.

This draft covers recommendations 4–8 from the recipe review. The existing
groups, descriptions, and scope hints are the starting point. All command
changes below are proposals until this draft is reviewed.

## 4. Use Claudine sequences for specification workflows

Today `just/review.just` runs a Bash loop with a five-cycle limit.
`prompts/fix.yaml` can resume work from disk, collect rulings, and extend a
round after an explicit verdict. The two implementations can end the same
review differently.

| Proposed command | Owner of the workflow | Starting point and result |
| --- | --- | --- |
| `just fix <spec>` | `prompts/fix.yaml` | An implemented spec. Resume review or repairs without writing a summary. |
| `just implement <spec>` | `prompts/implement.yaml` | A planned spec. Run pending phases, review and repair, then write the summary. |
| `just deliver <spec>` | `prompts/complete.yaml` | A reviewed spec. Create a missing plan when required and delegate to implementation. |
| `just complete [name]` | `just/lifecycle.just` | The author archives a finished feature or fix after review closes. |

The first three recipes invoke `claudine sequence` once with a spec and
explicit provider choices. The sequence owns readiness, prerequisites,
holds, rulings, repair order, verdicts, and resumption. Remove the parallel
Bash loop. Preserve the existing interactive role selection, `--use-defaults`,
and `--just-codex` options for `just fix`. Read provider defaults from their
existing source wherever possible. Keep current flags and the spec path
usable in either order. Explain that an `extend` verdict may now allow up to
three rounds of five passes in one run.

Accept a specification as the workflow input. A review document cannot
initiate implementation. None of the sequence wrappers may archive work,
invoke `just complete`, or override a hold. A missing terminal during a
required ruling must leave work resumable. Keep the author-only archive
operation independent of prompt execution.

**Acceptance.** Exercise each wrapper with a recording Claudine substitute.
Verify the sequence path, single invocation, role setters, a spec path with
spaces, and propagation of a failed or interrupted run. Cover resume,
extension, stop and pending rulings with opt-in prompt checks. Demonstrate
that rerunning an implemented spec cannot repeat implementation phases.
No test may contact a live agent or archive a real spec.

## 5. Make command names describe side effects

Use descriptive verb-led kebab-case for new commands. Preserve established
names such as `lint`, `test` and `build`. Start with these migrations.

| Current | Proposed | Behavior to preserve |
| --- | --- | --- |
| `cp` | `commit-push` | Stage changes in the current scope, commit, then push. The root has repository-wide scope. |
| `full` | `generate-verify` | In Schematic, regenerate clients, check compilation, lint and test the generated crate. |
| `test-fresh-output` | `test-generated-compile` | Compile freshly generated client crates offline outside the checkout. |
| `check-canonical` | `check-recipes` | Check recipe metadata, required area recipes and portability from the root. |

Inventory callers before renaming, including CI, local hooks, shell scripts,
tests that read justfiles, documentation and skills. Update them together.
Propose a temporary compatibility alias with a migration notice for each
existing name, subject to author approval of its retirement point. A
compatibility entry must execute the action only once and preserve its exit
status. Keep the retired standalone `all` recipe absent. Leave `all` as
the broader `test-prompts` selector unless separately changed.

**Acceptance.** Each new name appears in the appropriate group with its
scope and effects documented. Exercise old and new invocations against
recording substitutes. Verify the exact staging directory, command order,
and failure before push when the commit step fails.

## 6. Declare which checks an area supports

The current twelve-recipe requirement creates many commands that print
“not applicable” and exit successfully. For example, Schematic exposes
`test-browser` even though it emits client code. Root orchestration needs
to distinguish an unsupported capability from a broken or missing command.

- Require `build`, `test`, `lint`, `sanity` and `slow-tests` in curated
  package areas. Audit coverage of `build` before enforcing it. Preserve
  specialized tools outside that list.
- Make `test-l2`, `test-l3`, `test-browser`, `test-real`, `bench`, `fuzz`,
  `coverage` and `doctest` conditional on actual support. Use existing
  package declarations and test inventories to check what should be
  present. A missing recipe alone never proves a tier unsupported.
- Omit unsupported recipes from local listings. An aggregate run identifies
  each unsupported area as skipped, separately from passes. An explicit
  request for an unsupported check returns a useful error. A declared
  capability with a missing implementation is always an error.
- Keep `just test` and `just test-l2` dedicated to source behavior. Live
  workflow checks remain opt-in. Preserve Schematic's generated-output and
  compile-fail checks, Claudine's signal replay, and Worktree's isolated
  performance check as distinct capabilities where applicable.

Update root dispatch, the local and root recipe checks, `check-tier-coverage`,
and the stub detection in `scripts/ci/completion.py` together. Migrate
the checks before deleting placeholders. Preserve the single resolved CI
plan and package-level identities for tests and evidence. A recipe change
must never strand a test or turn missing coverage into a pass.

**Acceptance.** Use fixtures for an unsupported tier, a supported tier,
a missing required recipe, and a tier with tests but no runner. Compare
selected packages and test names before and after migration. Verify a
mixed-area run reports skips, continues after failure, and exits nonzero.
Verify a direct unsupported request cannot appear green.

## 7. Standardize arguments, help and exit status

Today `just test-prompts` and `just test-prompts all` report failures but
return success, while a filtered invocation returns Nextest's status.
Propose one script-friendly contract for test and verification recipes.

| Situation | Expected result |
| --- | --- |
| Successful checks or requested help | Exit 0 |
| A requested check fails | Nonzero, with failed checks identified |
| Invalid arguments | Exit 2 with usage and no side effects |
| Interrupted run | Exit 130 and stop dispatching immediately |
| Explicit `--informational` for an advisory suite | Report assertion failures and return 0. Preserve setup, usage and interruption failures. |

Document supported modes and options in `--help` before any build, prompt,
or mutation. Use positional arguments and quoted forwarding so spaces, empty
values, filter expressions and leading hyphens survive. Keep root area
selectors distinct from package-level runner arguments. Specify where a
`--` separator is needed. Keep the core and broad prompt selections intact
and call out the proposed exit-status change in the migration guide.

**Acceptance.** Drive the public recipes with stub runners that record
argument boundaries and return success, failure, usage error and interrupt.
Check the summary and process status for each mode, including a failed
setup with `--informational`. Keep the existing interrupt check passing.

## 8. Give shared recipe infrastructure one owner

- Share the scope banner and discovery hints while keeping area branding,
  nested paths, the plain-text fallback and tool-specific default actions.
- Keep one definition of required and optional recipes. Have root and area
  checks consume it, preserving the root's extra portability checks.
- Give `test-prompts` a shared testing home, with the same availability at
  the root and in participating areas. Keep provider launch shortcuts
  independent of test dispatch.
- Verify every public wrapper can reach its helper. Eight `readme` recipes
  currently invoke `_readme_files` as a shell command with an area argument.
  The shared Just helper takes no arguments and discovers the area. In
  Messenger and Unchained AI, `lint-fix` calls `_lint_fix` on failure while
  the shared helper is named `_fix_lint`. Test these paths with stubs,
  including the failure branch, before relying on their exit status.
- Audit `just/plan.just`, which currently supplies color bindings and a
  private helper. Retire unused imports only after checking overrides,
  variable resolution and the effective default recipe in every importer.

**Acceptance.** Compare Just's parsed recipe inventory and grouped listings
across all tracked justfiles. Allow only reviewed command migrations,
capability removals and deliberate visibility changes. Check both top-level
and nested areas, with and without the Markdown CLI. Listing commands must
work on a clean checkout without building repository binaries.

## Delivery and decisions for review

1. Capture baseline listings, dispatch and failure behavior. Agree on names,
   alias lifetime, the scope of strict exit codes, and the capability source
   for areas whose existing package metadata is incomplete.
2. Establish shared ownership and argument handling, then switch the
   specification wrappers to the sequences. Verify the author-only archive
   boundary with a disposable fixture.
3. Migrate capability detection and its CI consumers before removing any
   no-op. Migrate command names and callers together.
4. Update repository instructions, topic documentation and relevant skills
   in each change. Verify Linux, macOS, native Windows and WSL2 behavior,
   including Bash argument handling and recipe discovery.

This work does not change how CI gates a merge, add live prompt checks to
CI, rewrite existing specs, or introduce a replacement umbrella command.
