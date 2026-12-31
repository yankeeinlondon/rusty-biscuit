---
kind: fix
created: 2026-12-30
status: finalized-spec
area: biscuit-file
packages:
    - biscuit-file
    - darkmatter
needs-rulings: false
reviewed: true
reviewed-by: "codex/gpt-6.3-astra"
reviewed-on: "2026-12-30"
review-iterations: 0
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
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Make file searches fast during composition

A single [`find_files()`](../../../darkmatter/lib/src/markdown/compose/expression/functions/fs.rs)
lookup in Darkmatter adds about 13 seconds to document composition in this
checkout. Bring the added time below **0.2 seconds** for the shallow search
and **1 second** for the recursive search measured below. Keep the same
files, in the same order, including matches in build output.

## What is slow

Measured on 2026-12-30 with the installed `md`, on a 32-core Linux host, in a
checkout of about 559,000 files and 39,700 directories. `target/` holds
502,000 of those files; Git tracks 30,600.

| Document | Time |
| --- | --- |
| no lookup | 1.9 s |
| one lookup, `&{features,fixes}/*/spec.md` | 14.6 s |
| one lookup, `&**/fixes/**/{name}/spec.md` | 15.0 s |
| two lookups of the second form | 27.8 s |
| for comparison, `find` over the same tree | 0.2 s |

The `find` measurement shows that reading the tree quickly is feasible. It
doesn't isolate the time spent matching, sorting, or evaluating expressions.

- **Unnecessary directory reads.** The biscuit-file walker
  [`PreparedSet::walk`](../../lib/src/file_reference/glob/list.rs) starts at
  the literal directory prefix. The brace pattern has no literal directory
  prefix, so it searches the whole checkout even though only `features/` and
  `fixes/` can contain matches.
- **Repeated searches.** A system-call trace of one body lookup showed four
  extra opens of the repository root and about 158,500 extra file opens,
  consistent with four walks of 39,700 directories. A frontmatter trace had
  passed four walks when stopped at 58 seconds. The traces don't identify
  the stages or prove all searches had identical inputs.
- **Work per rejected file.** The walker builds an owned path, copies its
  components, and records it in a set before testing the pattern. Assuming
  four walks, 13 seconds averages roughly 6 microseconds per file across all
  work. The allocation cost alone hasn't been measured.

## Skip directories before opening them

Extend biscuit-file's [`may_list_below`](../../lib/src/file_reference/glob/mod.rs),
the check that tells callers whether a directory could contain a match.
Use the same decision in the library walker and when deciding whether a
directory read error could hide a match. Claudine's [completion search](../../../claudine/cli/src/completion/schema_completion/candidates.rs)
and simplified-schema's [file matching](../../../simplified-schema/lib/src/file_match.rs)
also rely on this check.

> **Why check before opening?** The current `walkdir` iterator opens a
> directory before handing it to an entry filter. Filtering there still
> pays for opening every sibling and can encounter irrelevant errors.
> Make the decision at the parent before requesting the child's entries.
> Keep open directory handles bounded even on deep trees.

Prepare the checks once in biscuit-file's [pattern preparation](../../lib/src/file_reference/glob/roots.rs).
Use the [existing glob rules](../../lib/src/file_reference/glob/parse.rs)
after prefix resolution and literal environment substitution. Compare
directory components relative to each applicable root, case-sensitively on
every platform. Keep a directory if **any positive pattern** can reach a
file beneath it, including through a nested search root. Exclusions alone
never justify skipping a directory.

| Pattern | Directories to enter below the repository root |
| --- | --- |
| `&{features,fixes}/*/spec.md` | Only `features/`, `fixes/`, and their immediate child directories |
| `&{features,fixes}/**/spec.md` | Both named directories and all their descendants |
| `&**/fixes/**/{name}/spec.md` | All directories, including `target/` when present |

Support alternatives within one component. Keep the known prefix before
`**`, which can match zero or more directories. If a component cannot be
judged safely (for example, alternatives spanning a slash), keep searching
subject to proven bounds. A pattern matching file names alone can reach
every depth. Never split the authored text on slashes or commas as a
substitute for parsing.

**Error behavior.** The old depth check can report an unreadable `target/`
for the shallow brace pattern. Intentionally stop reporting that error
because no matching file can be hidden there. An unreadable `fixes/item/`
still fails that search and names the directory. Preserve errors resolving
roots and checking containment. Preserve the [first-match rule](../../docs/topics/file-references.md#glob-references-globreference)
for biscuit-file's [`take_first`](../../lib/src/file_reference/glob/mod.rs)
and recursive `%` references. Stop at the first successful root and report
a read failure there if it could hide a file at the winning depth or
shallower. Missing directories, vanished entries, and dangling links remain
absent.

## Reject files before copying paths

In biscuit-file, reuse the parent directory's components and matching text.
Test the file name and root-relative path with the existing matcher before
allocating a full [`PathIdentity`](../../lib/src/file_reference/portable/path_identity.rs)
for deduplication. A cheap rejection must rule out **every** possible
admission. A later walk can see the same file under a different relative
name. Always judge each pattern against its first containing root, including
for exclusions. Keep the first admitting pattern's link boundary.

Keep original operating-system names for identity, sorting, and returned
paths. Two names that display alike can be distinct. Merge roots in precedence
order, list each file once using the owning root's spelling, and sort within
each root by depth then component by component. Preserve literal search
directory resolution. Never descend through directory symlinks encountered
below it. Check matched file links as before, including errors examining a
target and skipped links that escape the permitted tree. Hidden, ignored,
and underscore-prefixed entries remain eligible.

## Reuse a listing within one Darkmatter composition

Count calls at the [Darkmatter expression handler](../../../darkmatter/lib/src/markdown/compose/expression/functions/fs.rs)
and the actual listing boundary by stage for the body and frontmatter cases.
Remove redundant evaluation where doing so preserves all observable effects.
One listing means one execution of the complete search, which may require
multiple roots or disjoint starting directories.

For repeated calls, share successful, unfiltered listings (including empty
results and skipped links) through Darkmatter's [`DataRuntime`](../../../darkmatter/lib/src/markdown/compose/expression/data/runtime.rs).
This object already shares reads across passes and nested documents.
Keep the following limits.

1. Reuse only within the same command and the same interval between changes.
   Match the normalized pattern and effective resolution inputs, including
   ordered roots and their spellings, starting directories, tree boundary,
   and substituted values. Derive these from the existing request context.
   Identical `./*.md` text in two document folders can select different
   files. Never share by pattern text alone or store errors.
2. Share one in-progress search for identical inputs. Use Darkmatter's
   [existing invalidation hook](../../../darkmatter/lib/src/markdown/compose/context/options.rs)
   after a [shell command](../../../darkmatter/lib/src/markdown/compose/shell_expansion/mod.rs)
   or [lifecycle action](../../../darkmatter/lib/src/lifecycle/md_host.rs)
   that can change files, even on failure. A cached command that did not run
   leaves listings valid. Discard old entries and prevent an earlier search
   finishing late from populating the new generation. Never carry listings
   into another command.
3. On **every evaluation**, retain root authorization and the passive check
   that defers a result when initialization could change it. Only then obtain
   the listing. Record [skipped-link warnings](../../../darkmatter/lib/src/markdown/compose/glob_listing.rs),
   filter matches using the current caller's permissions without changing the
   shared listing, and record the original pattern and visible paths as an
   observation. Keep glob patterns out of the file read set. Return absolute
   paths with forward slashes. Null still returns an empty array without a walk.

> **Freshness limit.** Like other reads shared by Darkmatter, a repeated
> lookup can see the first result until the next invalidation. Unrelated
> external edits during that interval may only appear in a later command.
> Detecting every external edit would require watching or rereading the
> tree. Document this limit and continue to check permissions on every use.

## Acceptance checks

Use the installed `md` containing the fix on the measured checkout.
Subtract the no-lookup document time from each corresponding single-lookup
time. Apply the targets above to those two examples only. Keep elapsed time
out of automated tests.

- In biscuit-file, count actual directory open attempts on a temporary tree.
  Verify the shallow example skips unrelated siblings and deeper descendants.
  Compare ordered results and skipped links against a test-only walk without
  pruning or early file rejection. Cover braces, character classes, literal
  substitutions, recursive and file-name patterns, overlapping roots,
  exclusions, symlinks, and hidden and ignored files. Check relevant and
  irrelevant read failures separately, including first-match depth.
- In Darkmatter, count actual listings. Require one for a single lookup in
  the body and one in the separate frontmatter case. Repeating the lookup
  with unchanged inputs adds none. Verify separate document roots and
  commands, different permissions, warnings and observations on reuse,
  passive deferral, and a failed search followed by a retry.
- Start with an empty result. A shell command creating a matching file must
  cause a fresh listing that includes it. Cover a lifecycle change, a command
  that writes then fails, and a search completing after invalidation.
- Run `just test` in both package areas. Keep biscuit-file resolution tests
  behind the `file-reference` feature. Existing glob tests must continue to
  pass unchanged on macOS, Linux, native Windows, and WSL2.
- Update the [biscuit-file reference](../../docs/topics/file-references.md)
  and [Darkmatter expression reference](../../../darkmatter/docs/topics/darkmatter-expressions.md)
  with the bounded and recursive examples, error behavior, and scope of
  reuse. If replacing the walker removes a dependency, update both dependency
  guides and feature descriptions.

## Out of scope

- A persistent file index or new expression options. Consider parallel
  traversal only if the measured targets are still missed.
- Rewriting the dependency lookup in
  [the implementation prompt](../../../prompts/_implement/implement-plan.md).
  Its exact folder searches can be reconsidered after this fix.
