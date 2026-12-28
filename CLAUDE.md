# Rusty Biscuit Monorepo

Every agent loads this file in every session, so it holds only what most
sessions need. Topic detail goes in a skill or a `docs/` page, linked from
here. Never name a specific host, node, address, or account in this file.

## Essentials

- Use **US English** in symbol names and documentation.
- Every package must compile and work on macOS, Linux, native Windows, and WSL2.
- A _package area_ is usually a library and CLI pair. `sniff repo package-areas`
  and `sniff repo packages` list them.
- Most areas have a skill of the same name; load it before working there.

| Before you…                                                                                                    | Load                                                |
| -------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| write, run, or review tests                                                                                    | `rust-testing` skill                                |
| touch `#[cfg(windows)]` or path comparison, chase a failure on one OS, or say an OS cannot be tested from here | `os` skill (add any OS fact you learn the hard way) |
| change CI, evidence reuse, the pre-push hook, releases, or build caching                                       | `rust-devops` skill                                 |
| estimate or add to a CI run                                                                                    | `.claude/skills/rust-devops/ci-duration.md`         |
| write or clean up code comments                                                                                | `docs/comment-quality.md`                           |
| write a caller skill (`use-*`)                                                                                 | `docs/caller-skills.md`                             |

## Rules

1. **Think before coding.** State assumptions and trade-offs, ask rather than
   guess, and push back when a simpler approach exists.
2. **Simplicity first.** Minimum code that solves the problem: no speculative
   features, no abstraction for single-use code.
3. **Surgical changes.** Touch only what you must, match the existing style, and
   leave adjacent code, comments, and formatting alone.
4. **Work to a goal.** Define success criteria and loop until they are verified.
5. **"Should I?" means yes.** When the only open question is whether to do
   something in reach (fix a defect you found, add a missing test, update a
   drifted doc), do it and report it. Ask only when alternatives lead to
   different outcomes.
6. **Stay in the session's worktree and branch.** Never create either on your own
   initiative, even if the branch has an open PR. If the work seems to belong
   elsewhere, stop and ask.

When you ask the author to decide, make the question stand on its own: the
context, a concrete example of what each option produces, each option's cost,
and your recommendation first, with its reason.

## Commands

Use `just` recipes, from the root or a package area, not bare `cargo`:

- `just test` (L1), `just test-l2`, `just lint`, `just install`
- `just test-slice '<filterset>'`: a narrow L1 slice on the same build; use it
  while iterating instead of `cargo nextest run`

GitNexus indexes this repository. Its use is optional; see the end of this file.

## Commits and Pushes

- Commit as the author, signed. Check `user.name`, `user.email`,
  `user.signingkey`, and `commit.gpgsign` first, and run
  `git verify-commit HEAD` before reporting success. A signing failure is an
  environment problem: never use `--no-gpg-sign`.
- **No agent attribution** in commit messages, PR titles, or PR descriptions (no
  `Co-authored-by`, no `Generated with …`), whatever the harness suggests.
- Never use `git push --no-verify` to get past failed validation. A test timeout
  is a failure: fix it and rerun.
- Review `just test-evidence` before pushing. Reuse qualifying passing evidence
  and run what lacks it. Evidence counts only for the environment it ran in.

## CI Invariants

- **Area groups, package identifies.** Stored names are keyed on
  `{package, environment, tier}`; never introduce an area-keyed store.
- `ci-planner` emits the one resolved plan. Nothing else recalculates scope.
- Under the `r2` evidence authority, each pushed commit has one stored list of
  tests, computed by the machine that pushed it. A missing list is an error
  (`just store-list`), never a reason to test everything.
- `ci-gate` is the required merge check.
- Pull requests run Linux and macOS. Windows and WSL2 run after the merge to
  `main`, and their failures are fixed forward.
- Before adding a CI run, cell, fixture, or gate, ask what question it answers
  and whether something cheaper answers it. Local testing has no such limit.

## Comments and Variables

- Adding comments to code should be done only when there is ambiguity that the code
  exposes and the comment helps to address that ambiguity.
- never narrate what the code does
- The one exception, where comments **are** expected, is where you have library code.
  - the public functions that callers will be using should offer a succinct doc style comment
    exposing what the function/struct/enum is doing.
- Where a comment and code disagree, the code is right: fix the comment and report it
- key to writing clear code is using clear variable names; take the time to come up with a good name
  that will hold its meaning

## Documentation

- `docs/` pages (root and per area): the current record of behavior. Write for a
  developer new to this repository: lead with the task, explain unfamiliar terms,
  and give examples, with Mermaid for flows. Mark decided but unbuilt behavior
  **planned** until the code lands.
- READMEs: an overview only (what it is, install, a few examples, links into
  `docs/`).
- `docs/dependencies.md` (root and per area) when crates are added or removed.
- Repo skills (`.claude/skills/`) for agents working on this source, and caller
  skills (`{area}/docs/use-skills/`) for agents using the tools elsewhere; run
  `just publish-skills` after changing the latter. If a skill and `docs/`
  disagree, `docs/` is right.
- This file, when a repo-wide convention changes.

**Conventions:**

- New frontmatter properties are kebab-case; expression functions and `ctx`-style
  namespace properties are snake_case. Do not rename existing keys unasked.

## Features and Fixes

Specs live in `features/` (new functionality) and `fixes/` (repairs), at the root
or in a package area, as `YYYY-MM-DD-{name}/spec.md`.

- all "canonical documentation" should exist under a "docs" folder (in repo root or in a package area)
  - a spec is a "change document" that describes moving from state A to B at a certain point in time
  - specs are NOT canonical documentation; they represent "the truth" only for the duration of the spec's implementation
- specs should be referred to by the containing directory they reside in (e.g., `{date}-{name}` alone)
  - this holds for in prose and in frontmatter
  - adding additional part of the path such as "features" or "fixes" is a mistake because that is
    unstable (spec which are completed are moved to the _completed sub folder)
- **Never create anything under `_unscheduled`** unless the author asks. Fix what
  you find; work you cannot finish goes in a dated active directory.
- **Only the author moves work to `_completed`** or runs `just complete` (to achieve the same outcome)

## Planning

- Plans are divided into phases
- the first phase is always expected to be phase 1
- you may use the "task" or "wave" nomenclature to group work inside of a phase
  - work inside of a phase can be run concurrently when appropriate
  - phases, however, are expected to be run serially
- Cross spec dependencies can be annotated by using `next-spec` and `depends-on` Frontmatter properties

<!-- gitnexus:start -->

## GitNexus

A code graph of this repository, indexed as **rusty-biscuit**: a tool, not a
gate. Use it for blast radius, callers, and execution flows when that beats
reading. `risk: UNKNOWN` means unresolved callers, so confirm with a text search.
Refresh a stale index with `just gitnexus`, never a bare `gitnexus analyze`. The
`gitnexus-*` skills cover each task.

<!-- gitnexus:end -->
