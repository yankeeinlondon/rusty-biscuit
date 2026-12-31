---
kind: feature
created: 2026-12-30
status: draft-spec
area: ci
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
depends-on:
    - 2026-12-30-keyless-hosts
related:
    - 2026-12-30-keyless-hosts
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
    implemented: boolean -> indicates whether this spec's plan has been implemented
---

# Contributor process: a small, fair gate for outside pull requests

An outside contributor learns the rules before writing code, simple checks reject
work that ignores them, and outside CI never competes with the author's own.

The process is small on purpose: on 2026-12-30 the repository had 3 stars and no
forks. All of its state lives on GitHub, with no database and no bucket.

**Outside** means the pull request comes from a fork. Pull requests from this
repository's own branches, including its bots, are not affected.

## The path of a contribution

```mermaid
flowchart TD
    Idea[Contributor: submits the idea form] --> Want{Author: wanted?}
    Want -->|no| Decline[issue closed with a reason; no strike]
    Want -->|yes| Approved[issue labeled approved]
    Approved --> PR[Contributor: opens a pull request]
    Typo[Contributor: small documentation fix, no issue] --> PR
    PR --> Small{small documentation fix?}
    Small -->|yes| Ready
    Small -->|no| Linked{names their own approved issue?}
    Linked -->|no| Close[closed, with a link to the form; no strike]
    Linked -->|yes| Docs{documentation only?}
    Docs -->|yes| Ready
    Docs -->|no| Check{spec and tests present?}
    Check -->|no| Strike[closed with the reason, and a strike]
    Strike --> Two{second strike before a first merge?}
    Two -->|yes| Banned[banned]
    Check -->|yes| Ready[ready-for-ci: waits for midnight]
    Ready --> CI[tests and lint on Linux and macOS]
    CI -->|fail| Fix[Contributor: fixes and pushes; no strike]
    Fix --> Small
    CI -->|pass| Considering[considering]
    Considering --> Review[Author: AI review, then a decision]
    Review -->|changes needed| Fix
    Review -->|yes, small documentation fix| Accepted
    Review -->|yes, anything else| All[all four systems]
    All -->|fail| Fix
    All -->|pass| Accepted[accepted; the author merges when ready]
```

### 1. Propose the idea

- `CONTRIBUTING.md` states what a pull request needs: a spec, tests, and what makes
  each one good, with an example.
- An issue form repeats the rules, asks what the person wants to change and why, and
  has a required checkbox to agree. GitHub enforces required fields and a minimum
  length on public repositories.
- The author reads the idea and either adds the label `approved` or closes the issue
  with a reason (author, 2026-12-30). Declining an idea is never a strike.
- **Each idea needs its own approved issue.** A person is "known" once they have one.
  Applying a label needs at least triage access, which outsiders lack.

### 2. Check the pull request

GitHub lets anyone open a pull request, so the gate closes the ones that skipped
step 1. A banned person's pull request is always closed. Unless it is a
[small documentation fix](#small-documentation-fixes), the description must name an `approved` issue that the same person opened.
Otherwise it is closed with a link to the form. This is not a strike, because they
may not have seen the rules.

The remaining checks read the list of changed files and run nothing from the pull request:

- **Spec**: it adds or changes a `spec.md` under a `features/` or `fixes/`
  directory, with at least 200 characters of text after the frontmatter.
- **Tests**: it adds or changes a test.

**Documentation-only pull requests are exempt from both** (author, 2026-12-30): every
changed file is Markdown, and none is under `.github/` or `.claude/`, where Markdown
instructs tools.

If a pull request that is not exempt lacks either, it is closed, labeled `strike`, and given a
comment that names what is missing. The strikes of an author are their pull requests
with that label. Two before a first merged pull request add `banned` to their
approved issue, and later pull requests are closed. The author can remove any label
to reverse a mistake. After a first merge, a failed check closes nothing and asks
for the missing part. A merged small documentation fix does not count as a first
merge, so fixing a typo does not lift the two-strike rule.

#### Small documentation fixes

A small documentation fix needs no approved issue (author, 2026-12-30), because it
takes no longer to read than an issue about it. It is a documentation-only pull
request that also:

- only edits existing files: it adds, deletes, and renames none;
- changes at most 50 lines, counting added and deleted lines together, so rewording
  one line counts as two;
- is the author's only open pull request without an approved issue.

One that breaks a limit is closed with a link to the form, and gets no strike. The
limits are checked again on every push. It still waits for off hours and for the
author's review, but does not run on all four systems before it is accepted.

#### Keeping the checks safe

These checks run on `pull_request_target`, which has write access. The workflow must
therefore never check out, build, or run pull request code, and must treat titles,
file names, and text as data. A later push repeats the checks and removes
`ready-for-ci` first, so an approval never covers commits that were not checked.

### 3. Run CI in off hours

GitHub has no documented way to rank one run above another that we found. Holding
outside runs back gives the same result:

- The repository setting becomes **Require approval for all external
  contributors**, so every outside run waits. Today only first-time contributors
  wait. GitHub fails a run that has waited more than 30 days.
- **Off hours are midnight to 6:00 a.m. Pacific time** (author, 2026-12-30), read in
  the `America/Los_Angeles` time zone so the window stays at midnight in summer.
- A scheduled workflow on `main` releases waiting runs of `ready-for-ci` pull
  requests, oldest first, **one at a time**, inside that window.
- It releases nothing while one of the author's own runs is active or queued, so
  the author still comes first when working late.
- It starts none after 4:00 a.m., because recent successful runs took
  1 to 1¾ hours. A run already going is not stopped.
- The author can approve a run by hand at any time.

This run is the ordinary pull request run: the packages the change reaches, and
lint, on Linux and macOS. A pass adds `considering`.

**To prove first:** GitHub's documentation does not say whether a workflow's own
token may approve a waiting run. If it may not, use a GitHub App token that can do
only this. Scheduled runs can also start late, and GitHub disables them after 60
days without repository activity.

### 4. Review

- The author runs a local AI review, which reports whether the spec is clear,
  whether the tests cover it, and whether a "fix" repairs a real bug or changes
  intended behavior.
- **The review is text only.** It runs in a sandbox with no network beyond the
  model, no credentials, and no tools, and never builds or runs the change. The text
  may try to instruct the model, so its report is advice and changes no label.
- The author decides whether the finished change is good enough to take. The idea
  itself was approved in step 1.
- If it is, all four systems run, except for a small documentation fix. The `ci:all-os` label selects them, but today only
  on the next push, so adding it must start a run without starting one for every
  other label.
- A pass adds `accepted`. Merging stays a separate decision.

## Done when

- A pull request that names no approved issue of its own author, and is not a small
  documentation fix, is closed with a link to the form, and gets no strike.
- A documentation fix of 50 changed lines and no approved issue is let through. One
  of 51 lines, one that adds a file, one under `.claude/`, and a second one open at
  the same time are each closed without a strike.
- A person whose only merge is a small documentation fix is still banned by a second
  strike.
- A documentation-only pull request with an approved issue passes without a spec or
  tests.
- With an approved issue, any other pull request without a spec, or without tests, is closed
  with a strike that names the missing part, and a second one bans the account.
- A pull request that passes its checks starts no CI until the window opens, and
  none while an author's run is active.
- A push after the checks passed is checked again before its CI is released.
- A contract test proves that the checking workflow checks out no pull request code.
- The whole path is exercised once from a second GitHub account.

## Not part of this feature

- Trust shared between projects, or automatic scoring of contributors.
- Accepting an outside contributor's local test results.
- Automating the AI review.
