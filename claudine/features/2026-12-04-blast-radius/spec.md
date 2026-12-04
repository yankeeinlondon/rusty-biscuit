---
kind: feature
created: 2026-12-04
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
needs-rulings: true
reviewed: false
implemented: false
depends-on:
    - 2026-12-04-runnable-test-dependents
related:
    - 2026-11-30-log-entries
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

# `claudine blast-radius`: what a change can affect

> **This is a brainstorming draft.** It records the direction and the open
> questions. Nothing here is decided unless it says so. The one part that
> is ready to plan has its own spec (see "First piece").

## Why this exists

Testing is the most expensive part of an implementation run. The final phase
of `2026-11-30-log-entries` took about 13 hours, most of it finding and
fixing tests the change had broken in batches, and it reported Windows as
passing after running only selected tests there.

The implementation prompts now tell an agent to work outward through
brackets (`prompts/_test-scope.md`): the changed symbols within their
package, then the changed packages in full, then the packages that depend on
them, and only then other operating systems. Today the agent works each
bracket out by hand, mostly at the package level, and no tool tells it which
documentation a change has made stale.

One command should answer, quickly, "what can this change affect?"

## What the command returns

`claudine blast-radius` compares the working tree with a Git base and
reports:

1. **The symbols that changed**: added, removed, and modified, and for each
   whether its public interface changed.
2. **Direct tests**: the tests in the same package that test the changed and
   added symbols.
3. **Secondary tests**: the tests that reach a changed symbol through a
   public interface, in the same package and in other packages.
4. **Documentation that may need updating**:
    - **primary**: a document whose `blast-radius` frontmatter names a symbol
      that changed;
    - **secondary**: a document under a configured set of folders (in this
      repository, `{package-area}/docs`) that links to or transcludes a
      source file that changed, or that refers to a symbol that changed.

It serves two readers: an agent deciding what to run and what to update, and
a person reviewing a change.

## Where the work lands

The command is Claudine's because prompts and agents are its main consumer.
Most of the work is elsewhere, and the command only joins the answers:

| Capability | Owner | Exists today |
|---|---|---|
| Changed declarations against a Git base, classified as signature, body, docs, or formatting | tree-hugger | yes (`hug blast-radius`) |
| Dependents of a changed declaration, with a proof tier and a depth | tree-hugger | within one package only |
| Dependents in other packages | tree-hugger | no |
| Which tests test a symbol, as runnable test names | tree-hugger | no; `2026-12-04-runnable-test-dependents` |
| The package graph and which packages depend on which | sniff | yes |
| Document links, transclusions, and frontmatter | Darkmatter | yes (`md graph`, `md get`) |
| Which tests read a repository file | the CI test-input rules | yes, for CI scope only |
| Joining these and printing the report | Claudine | no |

## Direction so far

These came out of discussion and are proposals, not rulings.

- **Brackets map to the report.** Direct tests are bracket 1. Secondary tests
  are split by package so brackets 2 and 3 can be read off the report.
- **Each tier comes back runnable.** A tier is reported as a nextest filter
  per package as well as a list, so a prompt runs a bracket without
  interpreting the report.
- **Proof tiers are kept.** tree-hugger already separates a proven dependent
  from one that only shares a name. A name-only test is included in a
  bracket, marked as a lead.
- **A static reference is not the whole truth.** A test that spawns a binary
  or compares a golden file reaches a change through no symbol. The report
  joins the file-to-test map for those, and says which tests it could not
  place.
- **The seam decides the outer bracket.** When no exported signature changed
  and no public-surface test needed a new expected value, dependents are not
  run. The command reports the first half; the second is the agent's
  evidence.
- **`blast-radius` frontmatter is checked.** A symbol it names that no longer
  exists is itself a finding; otherwise the list goes stale silently.
- **Symbol mentions in prose are leads.** Match code spans, prefer qualified
  names, and never report a common name such as `parse` as a fact.
- **Skills are documentation.** `.claude/skills/` and `docs/use-skills/`
  must track behavior, so they belong in the configured folder set.

## First piece

The part that is concrete enough to plan is tree-hugger's, and has its own
spec: `2026-12-04-runnable-test-dependents`. It makes `hug blast-radius`
mark runnable tests, follow callers to them, and report each as the package,
target, and path nextest uses. It also holds the measurements from a real
run. This command is built on that report.

## Performance

The command must be fast enough to run at the start of every phase and after
every round of fixes. The case to design for is a change the size of the one
above: about 1,040 files in three areas.

tree-hugger's cache today (one SQLite database per user, `~/.tree-hugger.db`):

- stores each file's analysis by **content**, so an unchanged file is never
  parsed twice, in any checkout;
- keeps per-file **name indexes** (declared, imported, exported, member, and
  used names), which `hug blast-radius` uses to decode only the files that
  can mention a changed name;
- stores **nothing across files**: which reference binds to which
  declaration is worked out again on every run, and there is no stored
  symbol-to-test or package-to-package reference graph.

So the per-file half is in place. What the cross-package and test-mapping
work needs to settle is whether resolved references are recomputed from the
name indexes each run or stored, and how a stored graph is invalidated when
one file changes.

## Open questions

1. **Where does each bracket cut?** tree-hugger will report every test a
   change reaches, with its distance and proof tier. Is bracket 1 distance 1
   only? At depth 2 a large change already reached about 1,200 test owners,
   so an unbounded walk through a widely used function selects most of a
   suite.
2. **Is static reference enough?** It is cheap and approximate. Measured
   per-test coverage is exact and expensive to collect.
3. **How is a changed public interface detected for output?** Signatures are
   covered. Codes, message text, serialized shapes, and CLI output are not.
4. **The `blast-radius` frontmatter key.** What does an entry look like (a
   qualified name, a file and symbol, a glob), which documents carry it, and
   what does DMLS offer for it?
5. **Languages.** Rust first. The repository also holds TypeScript, Python,
   and shell.
6. **Output.** The terminal report, the JSON shape, and whether the default
   base is uncommitted changes or the branch's work.
7. **Cross-package scope.** The workspace only, or also dependents outside
   the repository?
8. **Does `hug blast-radius` keep its name** once Claudine has a command of
   the same name with a wider answer?

## Non-goals, for now

- Running the tests. The command reports; recipes and prompts run.
- Deciding operating-system risk. `prompts/_os.md` holds those criteria.
- Rewriting stale documentation.
