---
kind: feature
created: 2026-12-04
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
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

> **This is a draft.** The direction is settled by the rulings below, but
> the design is not written and the spec is not ready to plan. The one part
> that is ready has its own spec (see "First piece").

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

These came out of discussion. Where a ruling below covers the same point,
the ruling is what was decided; the rest are still proposals.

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

## Rulings

Decided by the author on 2026-12-04.

1. **Bracket 1 is the nearest tests, up to the slice cap.** Tests are taken
   in distance order until the 200-test `just test-slice` cap is reached. A
   small change gets every test it reaches; a large one gets its closest.
   The report says where it cut and how many reached tests it left for
   bracket 2.
2. **Tests are mapped to symbols by static reference only.** The command
   uses tree-hugger's reference graph and collects no coverage. A test that
   reaches a change only by spawning a binary or through a dynamic call is
   not found this way; the file-to-test map and the full-package bracket
   cover it. Measured coverage may be revisited with real miss rates.
3. **The seam changed when existing tests or fixtures changed.** Besides a
   changed exported signature, the command treats a package's seam as
   changed when an existing integration test was modified or removed, or a
   golden file, snapshot, or embedded template or schema changed. An added
   test alone does not count. It is read from the diff and errs toward
   running dependents: a pure test refactor also triggers bracket 3.
4. **A `blast-radius` entry is a symbol name first.** The frontmatter list
   accepts three forms:

    ```yaml
    blast-radius:
        - UserEvent                                        # a symbol
        - Parser::parse                                    # partly qualified
        - darkmatter/lib/src/user_events/mod.rs#UserEvent  # file and symbol
        - darkmatter/user-events/**/event.md               # path or glob
    ```

    - a name with no file is looked up in the document's own package area;
      code outside it needs the file form. How a document with no area
      (a repo skill) finds its area is still open
    - an entry containing `/`, `#`, or a file extension is a path
    - a name may be a module, meaning everything declared in it
    - an entry that matches more than one declaration is a finding that
      lists the candidates, raised every time the command runs, so a name
      that becomes ambiguous later is noticed. An entry that matches nothing
      is also a finding
    - DMLS completes symbol names for the key. That needs a completion
      source backed by tree-hugger's database, which DMLS does not depend on
      today
5. **Rust first, every language by design.** Phase one selects tests for
   Rust only. Everything is designed on the intent that every language
   tree-hugger supports is added, in this order:
    1. Rust
    2. JavaScript, TypeScript, and Python, immediately after
    3. Lua, PHP, and Go
    4. every other language tree-hugger supports

    So the report, the test mapping, and the `blast-radius` frontmatter name
    no language or test runner in their shape: a test is reported with the
    runner that runs it and that runner's selector, and Cargo and nextest
    are the first runner, not the model. Until a language is added, a
    changed file in it is reported as changed with its tests not selected,
    never left out.
6. **The default base is the branch's work.** With no `--base`, the command
   compares against the point where the branch left the default branch, so
   commits on the branch and uncommitted edits both count. A separate job
   commits between phases, so "uncommitted only" would report nothing right
   after it runs. `--base` takes the same values as `hug blast-radius`
   (`head`, `upstream`, `default`, or a ref) to narrow it.
7. **Dependents are searched in the repository only.** Every package in
   the current repository is searched, across package areas, and nothing
   outside it. The report lists the exported declarations whose interface
   changed and says that consumers outside the repository were not
   searched.
8. **Both commands are named `blast-radius`.** `hug blast-radius` answers
   for the symbols of one package; `claudine blast-radius` answers for the
   whole change and is built on it. Each tool's docs say how they differ.

9. **Claudine registers a schema for `blast-radius`.** The frontmatter
   property gets a schema in `claudine/registration/`, published with the
   schemas Claudine already registers, so `md`, DMLS, and Claudine all read
   one definition. It declares the list and the three entry forms of ruling
   4, with a description for hover, and is where DMLS's symbol-name
   completion attaches. The work includes the schema file, its row in
   `claudine/docs/topics/schemas.md`, and a `docs/` example of a document
   that declares its blast radius.

## Still to design

No ruling is waiting. These need design work before the spec can be
planned:

- the terminal report and the JSON shape
- how a document with no package area (a repo skill) finds the area its
  bare symbol names are looked up in
- references across packages in tree-hugger, which secondary tests in other
  packages depend on, and whether resolved references are stored (see
  "Performance")
- which folders hold the documents the secondary documentation check reads,
  and where that is configured
- which documents the `blast-radius` schema applies to. Every trigger in
  `claudine/registration/` today identifies a document Claudine runs (a
  prompt, a sequence), and a document that selects none of them is not
  Claudine's. A `docs/` page or a skill that only declares `blast-radius`
  is not such a document, so the schema needs a trigger that matches on the
  property alone, without making that page a Claudine composition
- where the suggested symbol names come from, and how many are offered
  (see "Symbol suggestions")

## Expression functions

The author's direction (2026-12-05): blast-radius reporting and symbols are
part of the expression engine, so a document can use them wherever an
expression is allowed:

```md
{{ blast_radius(params) }}
{{ symbol(symbol-name) }}
{{ find_symbols(glob) }}
```

What this gives:

- A prompt reads the report directly. The implementation prompts can place
  the tests for each bracket in the agent's instructions, with no command
  for the agent to run and interpret.
- A schema slot can offer symbol names by calling `find_symbols` inside
  `suggest(...)`. This answers "a slot cannot ask tree-hugger" under
  "Symbol suggestions".
- `md`, DMLS, and Claudine get the same answer from one implementation.
  `claudine blast-radius` becomes a rendering of what `blast_radius()`
  returns.

What it changes and what it leaves to design:

- **The functions are Darkmatter built-ins.** A function a host registers
  sees only its arguments and does not run under `md` or DMLS, so it could
  not serve a schema slot in the editor. Darkmatter does not depend on
  tree-hugger today (Claudine does not either), so this adds that
  dependency, with its grammars, to `md` and `dmls`. Measure the build and
  binary cost.
- **Where the join lives.** The report joins tree-hugger, sniff, and
  Darkmatter's own document graph. With the functions in Darkmatter, the
  join is no longer Claudine's. It belongs in a library both call; the table
  under "Where the work lands" predates this.
- **Function class and caching.** `blast_radius` depends on Git state, like
  the functions Darkmatter treats as volatile and never reuses across
  commands. `symbol` and `find_symbols` read source files, so their reads
  belong in the read set and behind the file-read approvals, and a result
  can be reused while those files are unchanged.
- **Cost is mostly not a problem** (the author's view, 2026-12-05, which
  the documented behavior supports):
    - In the editor, symbol suggestions may be eventually consistent. DMLS
      already resolves a slot in a background worker and completes from the
      last result, and a suggestion is advisory, so a list that is seconds
      old or still pending harms nothing. What is needed is that the
      background resolution is allowed the time a symbol scan takes, which
      the present allowance of about 25 ms of work does not cover.
    - Everywhere else the symbol list is not relevant at all, validation
      included. The suggestions exist only so DMLS can offer names. For
      `md`, Claudine, and any validation, an entry's type is `string` and
      nothing more, so no command other than DMLS evaluates the `suggest`
      slot. Confirm that resolving the schema for validation skips it
      today, and make it so if it does not. Whether an entry names a real
      symbol is the command's own finding (ruling 4), not schema validation.
    - The cost that remains is a document that calls `blast_radius()` in
      its own body or frontmatter. That is evaluated when the document is
      composed, and took 5 s to 48 s on a large change. Against an
      implementation run measured in hours that is acceptable for a first
      version.
- **Rendezvous is the intended answer to the remaining cost, later.** The Rendezvous
  daemon is long-running, so it can keep each repository's symbol and
  blast-radius data current and answer the Claudine CLI over gRPC with the
  latest cached value. The author wants Rendezvous to become a normal part
  of Claudine but it is not mature enough to depend on yet. So the first
  version computes in process and must be correct without the daemon. To
  leave room for it, the functions get their data through one seam: a
  provider Darkmatter defines, with the in-process computation as its
  default, which a host such as Claudine can replace with one backed by
  Rendezvous. Darkmatter itself never depends on the daemon.
- **Return shapes.** Each returns structured data a document formats with
  the existing functions, and each needs a declared return type so DMLS can
  complete its members. `symbol` needs a rule for a name that matches
  several declarations or none.
- **Names.** The author agreed to `find_symbols`, beside the existing
  `find_files`, in place of the first suggestion `get_symbols`.

## Symbol suggestions

The author's direction (2026-12-04): the schema offers symbol names with
`string(suggest(...))`, so an author gets completion for names that exist
while any other string stays valid. In Rust the offered names might be the
public structs and enums.

What the documentation says is already provided, read on 2026-12-05 and not
yet tried:

- A `suggest(...)` candidate may be a slot that returns an array.
  Candidates are advisory.

    ```yaml
    blast-radius: string(suggest(a, {{ list }}))[]
    ```
- A schema with a slot is evaluated lazily. DMLS resolves it in a background
  worker, never on a keystroke, and completion reads the last result held in
  memory. A result is reused while the files it read keep their size and
  modification time.
- A slot may call `load_data`, with the file made optional through
  `try(load_data(...), [])`, and may read `ctx` and `package_area()`.
- In the editor a slot is limited to 25,000 item visits and 4 MiB, about
  25 ms of work. The documentation's example of a realistic list is 500
  members.

What that leaves to design:

- **A slot cannot ask tree-hugger.** No expression function queries the
  symbol database, and a host function registered by Claudine sees only its
  arguments. So the names reach the slot as a data file read with
  `load_data`, or through a new function. A data file needs something to
  write it and keep it fresh, and a location `permissions.file-read`
  approves without a prompt.
- **The list is larger than the documented example.** Counted with `hug`
  on 2026-12-05, exported and outside test code:

    | Area | Types | All symbols |
    |---|---|---|
    | darkmatter | 1,959 | 5,081 |
    | claudine | 1,905 | 5,043 |
    | tree-hugger | 619 | 1,411 |
    | biscuit-terminal | 260 | 810 |

    Types alone are four times the documented example for the two largest
    areas. Measure a slot of that size in the editor before relying on it,
    and decide whether the offered set is narrower (the types re-exported
    from a crate root, for example).
- **The candidates depend on the document's area**, but the schema is one
  file in `claudine/registration/`. The slot has to choose its data by the
  document's area, which `package_area()` may provide.
- **A name left out of the suggestions is still valid** and still resolved
  by the command, so the offered set can be small without limiting what an
  author may write.

## Non-goals, for now

- Running the tests. The command reports; recipes and prompts run.
- Deciding operating-system risk. `prompts/_os.md` holds those criteria.
- Rewriting stale documentation.
