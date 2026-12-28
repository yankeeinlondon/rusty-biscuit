# What main still owes

After a merge, CI on `main` has to finish what the pull request could not run,
such as its Windows and WSL2 tests. This page explains how `evidence-client`
works out what that is, and what to do when it cannot.

Some terms first:

- A **list** is the one resolved plan stored for a pushed commit
  ([the list of a commit](storage.md#the-list-of-a-commit)). A pull request's
  list is the list of its head commit.
- An **entry** is one line of a list: a package, a test type (`L1`, `L2`,
  `lint`, and so on), and one system. Each system the list names owes it.
- An entry is **closed** by a qualifying pass, stored in Cloudflare R2, for the
  files as they landed on `main` or as they are at any later commit of `main`.
  Until then it is **open**.

Nothing records that an entry is open. It is worked out each time, so a run
that failed, was cancelled, or never started leaves its entries open without
writing anything.

## How open work is found

```mermaid
flowchart TD
    Complete[("rb/complete/SYSTEM.json:<br/>nothing is open at or before this commit")] --> Walk
    Walk["Walk main from there to its head"] --> Lists["For each merge or direct push:<br/>read its list"]
    Lists -->|a list is missing| Stop["Stop with an error:<br/>no test is started"]
    Lists --> Results["Look for a qualifying pass<br/>of each entry"]
    Results -->|found| Closed[closed]
    Results -->|failed, missing, or older inputs| Open[open: started]
```

For example, pull request #1 changes `sniff` and pull request #2 changes
`playa`. If the `sniff` tests fail on Windows after #1 lands, the run after #2
starts the `playa` tests **and** the `sniff` tests on Windows, although #2 never
touched `sniff`. If #2 lands before #1's run has started, the run after #2
starts both as well.

Three details decide what is started:

- **A later list can replace an earlier entry.** When two lists hold the same
  cell and the later one runs at least as much, only the later one is started.
- **Two narrowed entries of the same cell are combined.** When two open lists
  each run different tests of a cell, the whole cell is started.
- **A package that no longer exists** owes nothing.

## Commands

All three talk to GitHub, to find which pull request a commit of `main` came
from, and to the bucket. Run them in a checkout that has `main`'s history and
the pull requests' heads (`git fetch origin
'+refs/pull/*/head:refs/remotes/origin/pull/*'`).

| Command | What it does | Who runs it |
| --- | --- | --- |
| `open-work read --head SHA --out FILE` | writes the open entries and their lists | the `scope` job of `ci.yml`, through `scripts/ci/start-list.sh` |
| `open-work advance --head SHA` | copies the landed pull requests' results to `main` and moves each system's complete commit up to the first change still open | the `promote` job of `ci.yml`, before `read` |
| `open-work start-at --environment NAME --commit SHA` | declares that a system has nothing open at or before a commit | you, once per system |

`read` and `advance` take `--event` (default `push`) and handle the systems that
event runs. The complete commit never moves backward.

`start-at` sets the starting point: before the first run there is no complete
commit, and `read` stops with an error naming this command rather than guess.
It uses this machine's [writer key](recording.md#the-writer-key-of-a-host) and
works while the evidence authority is `notes`, so it can be run before the
switch to the bucket:

```sh
evidence-client open-work start-at --environment windows-latest --commit <commit of main>
```

Set it for **every** system a push to `main` runs, not only the ones you expect
to owe something: `read` stops if any of them has none. The `events` column of
`.github/ci/environments.json` lists them (today `ubuntu-latest`,
`windows-latest`, and `wsl2-ubuntu`). For a system that already passed the last
merge, name that merge commit; for one that did not, name the commit of `main`
before it.

## Run what main owes on your own machine

A run on GitHub is not the only way to close an entry. `just ci-seed` runs
`main`'s open entries for this machine's system and stores the results in the
bucket, so the next run on `main` does not start them again:

```sh
git switch --detach origin/main
just ci-seed --plan    # preview: list what would run
just ci-seed           # run it and store the results
```

It needs:

- the evidence authority `r2`, because only then do stored lists say what is
  open;
- a clean checkout of a commit on `origin/main`;
- this machine's [writer key](recording.md#the-writer-key-of-a-host).

Run it on native Windows or x86_64 Linux. It runs nothing elsewhere:

- On a Mac, a merge starts no macOS tests, so `main` never owes any.
- In WSL2, only the test archive GitHub builds on Linux can close an entry, and
  this command builds the tests itself.

## When a list is missing

A merge whose list is missing starts no tests, and the run says which commit
needs one. Someone may have pushed without the hook, or merged with commits
added on GitHub. Compute and store the list from a clean checkout of that
commit, then re-run the workflow:

```sh
git switch --detach <commit>
just store-list                       # what differs from origin/main
just store-list --base <commit>~1     # for a commit already on main
```

The run never tests everything instead. `gh workflow run ci.yml -f mode=full` is
the only way to ask for that.

## What an open entry does not cover

- **Companion suites with no Rust test result** (for example `repo-deps`'
  Python suites) store no result, so they run with an entry that is open for
  another reason and never keep one open themselves.
- **Work outside packages**, such as the area drift check, runs on the pull
  request and is not repeated after the merge.

The plan a push runs marks each system with the reason `open-work` in
`coverage_anchors`. It describes only what was owed, so it never
[certifies a system](anchors.md).
