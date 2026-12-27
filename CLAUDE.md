# Rusty Biscuit Monorepo

## Language

- always prefer **US English (en-US)** over other English variants such as UK English (en-GB) when creating symbol names or writing documentation

## Package Area Conventions

- you can run `sniff repo package-areas` for a list of all the _package areas_ in this monorepo
    - most of the package areas consist of a library and CLI pairing though there is some variance to that pattern
- you can run `sniff repo packages` to get the full list of packages in this monorepo

## Operating Systems

- every package must compile and work on macOS, Linux, native Windows, and WSL2
- the `os` agent skill (`.claude/skills/os/`) records the non-obvious, repo-specific facts: which hosts can produce evidence for each OS and how to reach them, how the WSL2 CI leg runs nextest archives and how to reproduce its failures, and the Windows and macOS traps that have already cost time
    - load it before claiming an OS cannot be tested from the current host, before touching `#[cfg(windows)]` or path-comparison code, and whenever a test is red on exactly one CI environment
    - when you learn a new OS-specific fact the hard way, add it to that skill in the same change

## CI Structure

- **Area groups, package identifies.** CI fans out one top-level entry per
  selected package _area_, but every stored name — artifact, JUnit manifest
  record, baseline entry, receipt cell — stays keyed on
  `{package, environment, tier}`. Area is derived from the manifest directory,
  never re-keyed onto anything, and never folded into a parent for nested areas
  like `claudine/rendezvous`. Do not introduce an area-keyed store.
- the Rust planner (`ci-planner`, in the `ci-planner/` package area) emits
  **one** canonical resolved plan with a
  `{package, environment, gate}` cell per unit of work. Every consumer reads
  that document; nothing recalculates scope. Hosted scope installs the release
  pinned in `main`'s `.github/ci/ci-planner-pin.json` (until the first release
  creates that pin, it builds the planner from the run's own checkout),
  reuses a matching published selection, and a pin-only change runs `repo-deps`' suites.
- **Environments are scheduled by event** (`events` in
  `.github/ci/environments.json`). Pull requests plan Linux and macOS, with
  `ci:all-os` opting into all four. Pushes to `main` and a main
  `workflow_dispatch` in the default `recheck` mode share
  `ci-post-merge` without cancellation and admit main's tip when they start.
  That queue plans Linux, Windows, and WSL2 (never macOS, which hosted
  runners cannot supply: its proof is the pull request's local evidence)
  from the evidence available when
  scope resolves (while the authority is `notes`, a push also omits Linux when
  its pull request's run passed on the identical tree and base, except for
  the packages whose Linux work that run did only in part, and except for
  the Linux lint of the packages no other OS may lint for it), carries
  unproved coverage forward from each environment's anchor, and certifies
  each environment on its own results on R2. Explicit `mode: full`
  validates the selected revision in full, without reuse. Windows and WSL2
  failures after merge are fixed forward. `just ci-seed` can supply
  reusable Level 1 proof before the merge. A superseded or lost post-merge
  request is covered by the next push; dispatch `ci.yml` on main with
  `mode: recheck` to recover sooner. A pull request's
  run report lists its deferred Windows and WSL2 cells in an advisory
  "Evidence coverage" section that never affects `ci-gate`.
- **Evidence authority.** `python3 scripts/ci/evidence_client.py authority`
  prints `notes`, `paused`, or `r2`. Under `notes` the Git-note path is
  authoritative; `paused` refuses reuse and publication and keeps every
  artifact; `r2` selects the evidence bucket, where `evidence-ingest.yml`
  ingests every completed run, certifies post-merge coverage anchors, and
  calls the one release job (`release-publication.yml`). Only jobs in the
  `evidence-operator` environment hold the bucket's writer credential, and none
  of them is in `ci-gate`. See `docs/cicd/evidence-ingestion.md`.
  The **activation** (`evidence-client activation`, launched as `python3
  scripts/ci/evidence_client.py activation`) is the one decision combining
  the authority with `main`'s verified client pin into `legacy`, `refused`,
  or `active`; only `active` plans resolved-plan 15 and writes attempt proofs.
  Every caller (scope job, hook, `cross-check`, `ci-seed`, `just test-evidence`,
  release) reads it, so a branch cannot activate itself.
- **Compile coverage is per target kind.** L1 covers `lib`, `bin`, and `test`; a
  `check` cell exists where `example` or `bench` targets are declared, and on
  `ubuntu-latest` for a package with unchanged direct reverse dependencies,
  which it compiles inside that cell. An unchanged reverse dependency is
  reported by name and scheduled nowhere. The package's passing local L1 on
  an environment satisfies its check cell there, so the pushing host's OS is
  not compile-checked again; a *scheduled* check cell that compiles dependents
  always runs, because no local L1 receipt compiles the unchanged consumers;
  an environment the event does not schedule (Windows or WSL2 on an
  ordinary pull request) plans no such cell.
- **A changed file schedules the code that reads it, and nothing more.** A
  non-source change selects no package, except where compiled code names the
  path: embedded into shipped code it is that package's source; read by a
  test, directly or through a document that transcludes it with `::file`, it
  adds one `{package, ubuntu-latest, L1}` cell narrowed to exactly those
  tests. A changed file selects every package that compiles it (`mod`,
  `#[path]`, `include!`, an embed), not only the one whose directory holds it,
  on every event. Another package's source file that a test only opens while
  it runs gets the narrowed cell only for a package that declares it in
  `[package.metadata.ci.tests] source-inputs`. A test that examines only some
  recipes of a Just file declares them in `just-recipes` and runs only when
  what they do changes. Spell a test's repository reads in the forms the
  `rust-testing` skill lists. See `docs/cicd/test-inputs.md`.
- **A pull request that changes only test code runs only the tests that use
  it.** A Rust file that only test builds compile, on both sides of the change,
  is not source: its package gets Linux lint and `test-code` cells filtered to
  the affected tests, with no compile check of itself or its dependents. An
  edit the search cannot account for runs its whole test binary; a file that
  shipped code may compile, or a test binary that is gone, leaves the package
  ordinary. The plan's `reductions` say what was left out, and the push that
  merges the change restores the full Linux work of its `reduced_packages`.
  Pushes, full runs, and releases never narrow this way. To keep a package
  eligible, give a macro's `include_str!` path a literal ending. See
  `docs/cicd/test-inputs.md`.
- **The internal `prompts/` folders are never tested in CI.** A change under
  `prompts/`, `darkmatter/prompts/`, or `claudine/prompts/` schedules nothing.
  Tests of a prompt are opt-in (`prompt-tests`, `just test-prompts`), and a
  behavior test that needs a prompt reads a frozen copy under
  `tests/fixtures/frozen_prompts/`.
- **Producers prove their cells; each area audits its planned coverage.** Each
  executing cell is one dispatch row, and its producer compares its own
  expected-test listing with its reports and uploads a completion record
  (`completion-{package}-{gate}-{environment}`); a test that left no report
  fails even if a skip approval names it. The area's `coverage-audit` renders
  every result and, when producers succeeded or none were needed, enforces
  completion records, missing cells, governed gaps, and legacy exact skips for
  that area alone. Producer failures reach the gate
  directly and do not create a second red audit check. A governed, unexpired
  capability gap is a distinct `ACCEPTED GAP` state decided by the planner — it
  is never inferred from a GitHub conclusion, never baselined, published
  immediately as one `neutral` check run per cell by the only job holding
  `checks: write`, and a real failure outranks it.
- **The merge gate is `ci-gate`,** a policy-free fold of every blocking job's
  `needs.*.result` (`success` and `skipped` pass; `failure` and `cancelled`
  block). It reads no plan, baseline, or artifact; `MISSING` is each area's
  coverage audit to catch. It has been the `protect-your-bacon` required
  context since 2026-09-13, replacing `ci-verdict`. Load the `rust-devops`
  skill before changing CI scope, evidence reuse, or the gate.
- **Permission changes are reported, not gated.** `permission-scope` runs the
  **base** commit's checker against the candidate's Git objects and never runs
  candidate code; when a change widens or narrows committed `permissions`, it
  keeps one comment on the pull request, composed by Darkmatter from
  `.github/ci/permission-report.md`, that says which and lists every entry that
  changed, and the merge is the decision. Nothing waits for an approval; only a
  checker or render error fails the job, which feeds `ci-gate` like any
  blocking job.

## CI/CD Test-scope Discipline

- **This is a CI/CD rule. It does not extend to local testing**, where runs are
  cheap and catch things early; over-testing locally has not been a problem
  here.
- Before adding a CI run, matrix cell, fixture, or gate, ask what question it
  answers and whether something cheaper answers the same question.
- Never trigger a full-scope run to learn UI behavior or ruleset semantics that
  could be read or reasoned out. A speculative cell costs wall-clock time
  (see "Estimating CI duration" below) and runner minutes.
- This is the upstream question — should the cell exist at all. "Evidence Reuse
  and Execution Constraints" below is the downstream one — must an existing
  cell re-run.

### Estimating CI duration

Estimate from the scope, never from a general impression. `just test-evidence`
estimates each operating system's remaining work from past runs. As a check, count
the cells it marks `○` (not tested yet) for the environments the event runs
(a pull request runs Linux, and macOS unless reused), then read the band.
Measured on first-attempt, successful `ci.yml` pull-request runs,
2026-09-18 → 2026-09-28 (n=24), start to finish:

| Executing cells | Typical duration |
| --------------- | ---------------- |
| 0–5             | 5–25 min         |
| 6–30            | 30–45 min        |
| more than 30, or `ci:all-os` | 60–100 min |

Two runs in the middle band took 66 and 83 min, so give the band as the
estimate and allow up to about 1.5 h before treating a run as stuck.

By event across all outcomes (same period): pull request median 34 min (p90
83) and push to `main` median 40 min (p90 78); those pushes predate the
scoped post-merge lane, which plans every environment but macOS and has no
measured figures yet. The retired WSL2 nightly (history, not a post-merge
estimate) ran the full workspace in 114–140 min. Pull requests before
2026-09-18, which ran every environment, had a median of 2.5 h (p90 4.6 h);
those figures no longer apply. Refresh the figures with `gh run list
--workflow ci.yml --status completed` when the event plan or runners change.

## Evidence Reuse and Execution Constraints

- Never use `git push --no-verify` to ship changes after pre-push validation fails. Treat test timeouts as failures, diagnose and fix them, then rerun the required validation before pushing.
- Reuse qualifying passing evidence for each required cell on every OS. When
  qualifying passing evidence is absent, run the required tests. A request to
  avoid duplicate passing tests does not establish an environment ban.
- Only a separately explicit execution ban belongs in
  `<home>/.rusty-biscuit/ci-constraints/<repository>/`, overridden by
  `BISCUIT_CI_CONSTRAINTS_DIR`. Review `just test-evidence` before pushing.
  The hook enforces those bans; CI does not read the store and cannot silently
  skip required coverage because of a local constraint.
- Evidence counts only for the environment it ran in. Once the activation is
  `active`, that is the environment its attempt proof verifies (platform,
  native or archive mode, build, coverage), whichever host produced it:
  developer machine, rig, or hosted runner. `wsl2-ubuntu` admits only a
  verified relocated archive, so a native WSL2 run never satisfies it; a
  native Windows run qualifies for `windows-latest` (for example `just
  cross-check <pkg> --os windows --mode native`). Two exceptions: a narrowed test-input cell is satisfied by an
  exact-tree run carrying the same filter from any host
  (`docs/cicd/test-inputs.md`); and on a pull request the Linux lint of a
  package whose code compiles the same on both systems (`just
  lint-portability`) is satisfied by a recorded macOS or Windows lint. The
  push that merges it lints it on Linux, as it does a package that check
  refuses (`docs/cicd/evidence.md`).

## Just Runner

- we use the `just` runner extensively throughout this monorepo.
- you will find a justfile at the root of this monorepo and a justfile in each of the _package areas_
- shared recipes for just can be found in the @just/ directory
- run `just sweep [host|all]` to prune Cargo build artifacts and `just sweep-status [host|all]` to see projected free space, cleanup savings, and the schedule
    - omit the host to operate locally, pass an SSH destination, or use `all` for the local machine and configured `BUILD_*` destinations
    - use `just install-sweep` and `just uninstall-sweep` to manage the local schedule
- recipes you should find in nearly every package-area include:
    - `just test` - runs all L1 tests for this package area
    - `just test-l2` - runs all L2 tests for this package area
    - `just test-slice '<filterset>'` - runs a narrow slice of the L1 suite on the same build as `just test`, one slice per host at a time; use it instead of ad hoc `cargo nextest run` while iterating
    - `just lint` - runs linter over source code in this package area
    - `just install` - install the primary binary in the package area (if there is one)
    - etc.

## Git Identity and Signing

- all commits must use the author's name/email (NOT the agent used)
- all commits must be signed (look for OpenPGP signing key; should be present and not needing Github CLI authentication)
- the current host is expected to have the correct signing keys available; a signing failure is an environment or configuration problem and must not be bypassed with `--no-gpg-sign`
- commit messages must not include agent attribution, co-authorship, or co-signing trailers such as `Co-authored-by`, `Generated-by`, or similar agent-identifying metadata
- the same applies to pull request titles and descriptions: never add `Generated with Claude Code` or any other agent attribution line, whatever the harness suggests
- repository-local Git configuration should set `user.name`, `user.email`, `user.signingkey`, and `commit.gpgsign`; verify these values before committing
- verify every new commit with `git verify-commit HEAD` before reporting success

## Code Comment Quality

1. **HOW-narration** — prose that restates the implementation step-by-step.
2. **Tautological examples** — assertions guaranteed by the function signature.
3. **`## Arguments` / `## Returns` blocks that duplicate field docs** — use only when adding a constraint not expressed by the type.
4. **Format-string, color, or glyph narration** — quoting literal `format!` strings, ANSI colors, or emoji codepoints in prose. They drift.
5. **Redundant accessor docs** — one-line `///` on `fn foo() -> bool { self.foo }`. Prefer `#[allow(missing_docs)]` at impl level.
6. **Section-marker `//` comments** — `// Protocol` immediately above `extra.insert("protocol", …)`.
7. **Heavy-setup doc examples** — >20-line fixtures for one assertion. Link to a real test or omit.
8. **Stale comments past their code** — comments that no longer match what the code does. Worse than no comment.

Positive criteria — comments worth their length:

- **A. Contract or invariant** not derivable from types (e.g. `atomic_write`'s `last-rename-wins` semantics).
- **B. WHY a counter-intuitive choice was made** — at the surprising line, not in the surrounding docblock.
- **C. Semantics of complex return shapes** (e.g. `extract_frontmatter_text`'s `base_line`).
- **D. Hidden coupling or external surprise** (e.g. "serialize-compatible with X", "persisted to disk").
- **E. Link to authoritative design** at module (`//!`) / module-defining-type (`///`) level only. Per-function linking is a treadmill.

**Authoring discipline.** Any edit that changes a symbol's behavior must include a pass over its `///`/`//!` docs and inline `//` comments. Fix or delete drifted ones in the same change. Reviewers should flag behavior-changing PRs that do not touch the relevant comments.

**Scope discipline.** Comment-only cleanup commits must contain no behavior changes. If `git diff` of the commit shows non-comment line changes (rendering, format strings, constants, glyphs), split the behavior change into a separate commit before requesting review.

- When in doubt, ask: _would deleting this comment lose information a future reader needs?_ If no, delete.
- when drift between comments and code is detected, always assume the code is correct and the comment is wrong (unless instructed otherwise); take appropriate actions and communicate that this drift was detected and how it was resolved

## Drift Maintenance

Update alongside code changes:

- READMEs when public behavior changes
    - **a README is only an overview, never the canonical document**: what
      the package or CLI is, how to install it, a few examples, and links
      into `docs/`. Command, flag and output references (for example a CLI
      usage guide such as `tree-hugger/docs/cli.md`) live in the area's
      `docs/` tree; a README that has grown into a reference is cut back to
      an overview and its content moved there
- the area's `docs/` topic pages when behavior changes; **the `docs/` tree is
  the current record of how a package behaves**, so a page that describes
  behavior that no longer exists, or omits behavior that does, is a defect of
  the change that made it so
    - behavior that is decided but not yet built is written into the topic page
      and marked **planned**; the marker is removed by the change that lands
      the code
    - **the audience of a `docs/` page is a developer with no experience of
      this repository.** A spec can be dense because its readers were in the
      room; a doc cannot. Lead with what the reader can do, give a compact
      example for each rule, and use a Mermaid diagram wherever a flow,
      lifecycle, or state change is easier to see than to read. A page that
      only a repo veteran can follow is not finished
    - explain what a section covers before giving its rules or details. Do not
      assume knowledge of GitHub Actions or third-party tools; explain unfamiliar
      terms in plain language. Organize instructions around developer tasks,
      show exactly how to use the feature, and illustrate choices with examples
- `docs/dependencies.md` (and per-area `docs/dependencies.md`) when crates are added/removed
- `.claude/skills/` when architecture or workflows change
- the area's caller skills (`docs/use-skills/`) when what a caller can do changes, then `just publish-skills`
- This file when workspace layout, commands, or repo-wide conventions change

## Skill Audiences

- **Repo skills** (`.claude/skills/<name>/`, e.g. `darkmatter`, `claudine`)
  are for agents working on this repository's source: internals, module
  layout, invariants, tests. They may link into `docs/`.
- **Caller skills** (`use-darkmatter`, `use-dmls`, `use-claudine`, …) are for
  agents in *other* repositories that use these tools: commands, flags,
  document syntax, library APIs, never internals.
    - their canonical source is `{package-area}/docs/use-skills/<skill>/`;
      `just publish-skills` in that area composes each Markdown file with this
      repository's `md` and installs the result in `~/.claude/skills/<skill>/`.
      Never edit the installed copy. A link to a neighboring file of the same
      skill is published relative to the installed skill
    - they may use any Darkmatter composition feature (`::file`, `::code`,
      `::block`, interpolation, …). Prefer transcluding a passage of the
      package's canonical `docs/` over restating it, so the skill cannot drift
      from it; `./`, `../`, and bare references resolve beside the skill file
      (`::file ../../topics/lifecycle/index.md`). A transcluded passage is
      composed too: its inline `{{ … }}` examples are evaluated (against the
      skill's own frontmatter, if a name matches), while fenced examples and
      `::code` content stay verbatim. When a transcluded passage's prose
      shows expressions that must survive publication, include it with
      `::file … interpolate=false`, and check the published text.
      Publication runs with `--deny all`, so an undeclared name fails it
    - they are composed, so an interpolation shown as an example is written
      `{{{ … }}}` (it publishes as `{{ … }}`); show a triple-brace literal
      itself in a fenced code block in the body (frontmatter strings are
      interpolated even inside a fence, so describe it in words there).
      Composition normalizes layout (tables,
      line wrapping); do not fight it
    - write links as you would in `docs/`; publication repoints each local
      link at the bundled copy (a skill file, the page a whole-file `::file`
      mirror transcludes, or a non-Markdown file beside that page, which is
      copied in) and any other repository file at GitHub's `main`, and fails
      if a local link still would not resolve in the installed skill
- **A caller skill never contradicts its package's `docs/`.** It is a
  summary for outsiders; where they disagree, `docs/` is right and the skill is
  fixed in the same change. The same goes between a repo skill and its caller
  skill: each carries what its audience needs, and neither restates the
  other's details.

## Design Principles

These hold across every package. A document, spec, or code path that departs
from one is a defect to fix, not behavior to design around.

### One rule for passing state from parent to child

- A child document always starts with its own frontmatter, and the parent that
  calls it passes its state down.
- Precedence, highest first: invocation setters (`key=value`, `--set`), the
  call's explicit inputs (`with:`, a Darkmatter inclusion's `set=`), the
  child's own frontmatter, the parent's live state at the call, then the
  fallbacks (`default-values`, schema defaults). A parent that wants to
  outrank the child passes the value explicitly.
- The only thing that stops a property passing down is the schema `isolated`
  constraint on that property, and only the sender's schemas count; the
  child's marker governs what it sends on. Never add a per-site list of
  excluded keys.
- An explicit relative path (`./`, `../`) resolves beside the file that wrote
  it, so rows moved into another file resolve from that file; an inherited
  value keeps its supplier's directory.
- The rule is the same wherever a parent reaches a child: sequence tasks,
  lifecycle flow-control directives (`proxy`, `prep`, …), and transclusion
  (`::file`, `::code`, …). Do not give one of these its own rule.
- An inline `sequence: [ … ]` and the same list in a referenced file are
  interchangeable: moving an inline block into its own file must change
  nothing about how it runs.

### Errors are for document authors

- Every error has a specific, registered code that says what kind of thing
  went wrong, with typed structured detail. Free-form text carries only what
  varies beneath that. A new error never goes to a catch-all code such as
  `composition.failed`.
- A Markdown author handles errors in a lifecycle `failure` event by reading
  `err.*`, and knows nothing of the implementation. Judge an error from that
  seat: an author must be able to tell it apart with
  `when: "err.code == '…'"`, never by matching message text.
- Error work includes the DMLS guardrails for it (completion and validation of
  codes and their detail) and a `docs/` example of the common way to handle
  it.

## Document Conventions

- **New frontmatter properties are kebab-case** (`default-values`, not
  `default_values`). Expression functions and the properties of global
  namespaces such as `ctx` stay snake_case (`ctx.current_package_area`,
  `file_exists`). Older snake_case frontmatter keys (`side_effect`,
  `fail_fast`, lifecycle verbs like `ensure_file`) remain as they are; do not
  argue for snake_case to match them, and do not rename them unasked.
- **A convention change applies going forward only.** Update the prompts,
  schemas, `just` recipes, docs, and skills that produce or read documents.
  Never rewrite existing feature or fix specs, plans, implementation logs, or
  reviews to match, even active ones; say in the report that in-flight work
  still carries the old form.
- **A link never climbs two or more levels.** Write a file in the same
  directory as `./plan.md`, and any more distant file by its path from the
  repository root (`darkmatter/docs/topics/frontmatter.md`), never
  `../../docs/topics/frontmatter.md`. Another feature or fix is named by its
  `{date}-{name}` directory alone, not linked by path (see "Features and
  Fixes").
- **Use these terms for file paths** in new docs, skills, specs, comments,
  and diagnostics. Existing text is not rewritten to match.

    | Term | Meaning | Never write |
    | --- | --- | --- |
    | explicit relative path | `./x.md`, `../x.md`: relative to the document that wrote it | |
    | implicit relative path | `feat/x.md`: nothing in front of it | "bare path", "bare reference" |
    | launch directory | the directory the command was run in, or the one a library caller names | "request directory", "invoking cwd", "caller's CWD" |

- **Transclusion works only where a document is composed.** Files under
  `prompts/` and the caller skills under `docs/use-skills/` are composed, so
  share content there with `::file`. READMEs and `docs/` pages are read as
  written (there is no `md publish` yet), so a directive there shows as
  literal text: keep them standalone and point to the canonical source instead
  of repeating it.

## Asking the Author to Decide

Each decision question must stand on its own, since the author may read it
without the surrounding discussion. Give:

- the context: what the code or document does today and why the choice matters
- a concrete example of what each option produces (syntax or output)
- the cost of each option
- a recommendation with its reason, listed first

## Rules

- **Rule 1** — Think Before Coding.
  No silent assumptions. State what you're assuming. Surface trade-offs. Ask before guessing. Push back when a simpler approach exists.
- **Rule 2** — Simplicity First.
  Minimum code that solves the problem. No speculative features. No abstractions for single-use code. If a senior engineer would call it overcomplicated — simplify.
- **Rule 3** — Surgical Changes.
  Touch only what you must. Don't "improve" adjacent code, comments, or formatting. Don't refactor what isn't broken. Match existing style.
- **Rule 4** — Goal-Driven Execution.
  Define success criteria. Loop until verified. Don't tell Claude what steps to follow, tell it what success looks like and let it iterate.
- **Rule 5** — "Should I?" means yes.
  When the only open question is whether to do something in reach (fix a defect you found, add the missing test, update the drifted doc), do it and report it. Ask only when choosing between alternatives with different outcomes.
- **Rule 6** — Stay in the Session's Worktree.
  Write every change in the worktree and branch the session started in unless explicitly asked not to. Never create a worktree or branch on your own initiative, even when the current branch has an open PR or another worktree looks busy: work outside the starting worktree is invisible to the author's tooling. If the work seems to belong elsewhere, stop and ask where it should go.

## Features and Fixes

- each package area will have a `features` and `fixes` directory which contains specs
    - **features** tend to be larger in scope and can introduce new features
    - **fixes** are primarily focused on fixing existing functionality
- we have two lifecycle directories `_unscheduled` and `_completed` which can be found as subdirectories of features/fixes
    - features/fixes which have been identified but not scheduled (aka, lower urgency) will be found in `_unscheduled` with non-dated filename
    - **never create anything under `_unscheduled` unless the author explicitly asks**; new work, including follow-ups an implementation could not finish, goes in a dated active directory, and an implementation fixes what it finds rather than filing it
    - features/fixes as direct subdirectories are "active" features/fixes and should always follow the format `YYYY-MM-DD-{name}`
        - the files in a feature/fix can vary but almost always will be the `spec.md` file
    - the **author** moves a feature/fix into `_completed`, and only after the
      review cycle closes
        - an agent never makes that move and never runs `just complete`; an
          agent's terminal state is "implementation complete, ready for review"
- a plan's ordered units of work are called phases, numbered from Phase 1; tasks within a phase may run in parallel
- **a spec is a snapshot in time, not a current record.** It says what was
  decided and why as of its date, is not maintained after it closes, and is
  never the place to learn how something behaves now; that is the `docs/`
  tree
    - a spec may link to a `docs/` page; **a `docs/` page never links to, or
      names, a feature or fix**, by path or by `{date}-{name}`. A doc that says
      "tracked in `2026-…`" has delegated its content to a snapshot that will
      move and go stale; it states the behavior or the defect in its own words
    - when an implementation departs from its spec, the docs are corrected and
      the departure is recorded in the implementation log; the spec is left
      saying what was decided
- **reference a feature/fix by its `{date}-{name}` directory alone**, never by a
  path that carries a lifecycle directory
    - write `2026-09-13-cicd-redundancies`, not
      `fixes/_completed/2026-09-13-cicd-redundancies/spec.md`
    - the lifecycle directory records where a spec is in its life, not what it
      is; closing a spec moves it, and every reference that spelled out the old
      location goes stale in the same commit
    - this applies to `related:`/`depends-on:`/`next-spec:` frontmatter and
      to prose cross-references alike
- `next-spec:` names the one spec expected to follow this one (for example,
  the feature a fix unblocks); it is absent at the end of a chain

<!-- gitnexus:start -->

# GitNexus — Code Intelligence

This project is indexed by GitNexus as **rusty-biscuit** (158905 symbols, 335372 relationships, 815 execution flows).

> Index stale? Run **`just gitnexus`** from anywhere in the repo — always this recipe, never a bare `gitnexus analyze`. In an interactive terminal it starts a background watcher for the current worktree and prints its log file under `/tmp/gitnexus-watch-<user>/`, or reports the running watcher's log and `gitnexus status` when one already exists. Every run also stops watchers whose worktree has been removed. Linked worktrees have independent watcher scope and `.gitnexus/` storage. Non-interactive callers retain the finite status check and forced one-shot refresh without rewriting agent instruction files.

## Using it

GitNexus is a tool, not a gate. Reach for `impact`, `query`, `context`, or
`detect_changes` when the call graph would answer a question faster or more
reliably than reading — blast radius of a rename, who calls a symbol, what an
execution flow touches. It is never a precondition for editing, committing,
or pushing. `risk: UNKNOWN` means the index could not resolve the callers, so
confirm with a text search rather than reading it as either safe or unsafe.

## Resources

| Resource                                       | Use for                                  |
| ---------------------------------------------- | ---------------------------------------- |
| `gitnexus://repo/rusty-biscuit/context`        | Codebase overview, check index freshness |
| `gitnexus://repo/rusty-biscuit/clusters`       | All functional areas                     |
| `gitnexus://repo/rusty-biscuit/processes`      | All execution flows                      |
| `gitnexus://repo/rusty-biscuit/process/{name}` | Step-by-step execution trace             |

## CLI

| Task                                         | Read this skill file                               |
| -------------------------------------------- | -------------------------------------------------- |
| Understand architecture / "How does X work?" | `.claude/skills/gitnexus-exploring/SKILL.md`       |
| Blast radius / "What breaks if I change X?"  | `.claude/skills/gitnexus-impact-analysis/SKILL.md` |
| Trace bugs / "Why is X failing?"             | `.claude/skills/gitnexus-debugging/SKILL.md`       |
| Rename / extract / split / refactor          | `.claude/skills/gitnexus-refactoring/SKILL.md`     |
| Tools, resources, schema reference           | `.claude/skills/gitnexus-guide/SKILL.md`           |
| Index, status, clean, wiki CLI commands      | `.claude/skills/gitnexus-cli/SKILL.md`             |

<!-- gitnexus:end -->
