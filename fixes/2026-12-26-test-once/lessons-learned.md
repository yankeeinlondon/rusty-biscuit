---
created: 2026-12-28
related:
    - 2026-12-26-test-once
---

# Lessons from the "test once" pull requests

This page covers the pull requests that brought in and settled "test once", in the
order they were pushed. All times are Pacific, on 2026-12-28.

| Pull request | First push to merge | Runs on GitHub | Why it took that long |
| --- | --- | --- | --- |
| [#171](#pull-request-171) | about 11 hours | 2 failed, then a bypass | Limits of GitHub's machines |
| [#172](#pull-request-172) | 2 hours | 1, passed | A blocked push (21 minutes), then a 65-minute run |

# Pull request #171

Pull request #171 brought in "test once": one stored list of tests per commit,
shared by every operating system. Its tests were sound, but getting it merged
took most of a day. This page records what cost the time, what we changed, and
what to do differently.

## What happened

| Time | Event |
| --- | --- |
| 1:40 AM | The first push is running its checks on the author's Mac. All 39 pass. |
| 4:00 AM | #171 opens, with 632 changed files. The first GitHub run starts. |
| 6:23 AM | The run fails. The Linux build machine died while linking, so every Linux test that needed its output failed too. Five of six macOS compile checks were canceled. |
| 7:36 AM | The second run starts, with a fix for the linker. |
| 11:14 AM | The run fails. The Linux build and 59 other jobs pass, but `claudine-cli`'s unit suite is stopped at the 45-minute job limit with 2,375 of 7,290 tests done and none failed. Three macOS jobs were canceled. |
| 12:25 PM | #171 is merged with an administrator bypass the author approved. The full `claudine-cli` suite had passed on our own Linux machine. |
| 1:00 PM | The run on `main` is cut off while copying #171's results. It plans 38 Linux jobs that did not need repeating, so we cancel it. |

In the second run, 64 of the Linux build's 134 minutes went to checking out the
code. The same step took one minute in the first run, so this looks like a
one-time stall at GitHub.

The two failed runs took six hours. **Neither found a failing test.** They failed
on memory, on a time limit, and on machines GitHub did not have.

## The lessons

### 1. Find CI's limits on our own machines first

Both Linux failures could be reproduced locally, and were, but only after GitHub
had spent hours finding them. Our machines have more memory and more cores than
GitHub's Linux runner, which has 4 cores and 16 GB, so "it passes here" did not
answer "does it fit there".

- Linking `claudine-cli` peaked at 17.5 GB. Rust's bundled linker does it in 8.7.
- The slow tests are the same ones everywhere. Compared with the Mac, GitHub's
  Linux is about 2.4 times slower and Windows about 3.2, in nearly the same order.

**Next time:** before a push that changes how things are built, or a large one,
measure peak memory and time a sample of the biggest suite on 4 cores of the
Linux build machine.

### 2. A growing time is a defect, not a reason for a bigger limit

`claudine-cli`'s suite took 10 minutes on GitHub's Linux on November 21 (5,342
tests) and 34 on November 27 (6,124 tests). Nobody noticed until it hit the limit a month later. The first
response was to raise the limit from 45 to 330 minutes. The author's question,
"why would we need more time when we haven't needed it before?", was the right
one: every `claudine` launch was preparing thousands of schema locations and
using a few. Fixing that made a 180-test sample 2.4 times faster on 4 cores.

This slowed real users of `claudine` too, not only tests.

**Next time:** when a limit is hit, compare with an older run of the same tests
before changing the limit.

### 3. Rehearse the switch, not only the parts

The new system's first real merge was also the first time it copied results at
full size. That step made one request per merged pull request (160 of them), per
storage prefix, per planned cell, one after another. It ran for 17 minutes and
hit the job's 30-minute limit before recording that it had finished, so every
later merge would have started the search again.

Its unit tests passed, because their history held three pull requests.

**Next time:** run any step that will first happen on `main` against the real
history before merging, read-only where possible. Test the number of requests,
not just the answer. The fix now has such a test.

### 4. A step that can be cut off must save its progress

This is the other half of lesson 3. A step that records only its end turns one
slow run into a permanent failure. The step now makes far fewer requests, but it
still records its progress only at the end.

### 5. Do not wait on GitHub's macOS machines

GitHub canceled eight macOS jobs across the two runs for lack of machines. The
Mac that pushed had already passed the same compile checks. The old rules could
not reuse that kind of result. Under the new ones it counts, so this should not
recur for compile checks. The macOS prerequisites job still needs a GitHub
machine whenever it is planned.

### 6. Results from our build machines should count

The whole `claudine-cli` suite passed on our Linux machine in 17 minutes. CI
could not see that result, so the merge needed a manual bypass, and Linux had to
be marked complete by hand afterward. Any result we trust enough to merge on
should be stored where CI can read it.

### 7. Smaller pull requests

#171 carried 54 commits and 632 files, covering the new CI system and the
change-aware test selection merged into it. Every failure held up all of it, and
each fix repeated part of the wait.

## What went right

- **The checks on the pushing Mac were reliable.** In everything GitHub ran for
  #171, it found no test failure they had missed. Windows and WSL2 have not run
  yet.
- **Reuse worked.** The second push repeated only the work the linker fix affected.
- **A canceled run lost nothing.** What `main` owes is worked out from stored
  lists, so canceling its run left the Windows and WSL2 work still listed.
- **The bypass had written terms.** It covered named jobs only. When a Linux job
  failed, it was not used until that suite had passed elsewhere.

## Mistakes in how the work was run

- **Estimates were far too short.** The merge was forecast at 2 to 3 hours from
  the start of the push and took about 11. The forecast allowed for no failed run
  and no waiting for machines.
- **Work was repeated to be safe.** The Mac ran the `claudine-cli` suite again for
  a push that changed only two workflow files and a skill page. The reason is not
  confirmed.
- **A credential was printed.** Dumping a test's environment to reproduce it put
  secrets into a session transcript. Reproduce with an empty environment
  (`env -i`) plus the few variables the test needs, and never print one whole.

## Follow-ups

| Action | Lesson | State |
| --- | --- | --- |
| Link Linux test builds with Rust's bundled linker | 1 | done, in #171 |
| Compile schema defaults on demand | 2 | done, in #172 |
| List each pull request's results before reading them | 3 | done, in #172 |
| Set the job limit from measurements (150 minutes) | 2 | done, in #172 |
| Speed up reading Claudine's built-in schemas at launch | 2 | dropped: they are already prepared at build time, and reading them back takes about 0.1 s of a dry run |
| Store build machines' results as evidence CI can use | 6 | Windows and WSL2 already worked; Linux and macOS are fixed in the third pull request |
| Warn when a suite's time grows sharply between runs | 2 | proposed |
| Save progress inside the step that copies results | 4 | proposed; decide after timing the faster version |
| Find why WSL2 jobs fail before any test runs, and fix the 10 known Windows failures of `claudine` and `claudine-cli` | [#172, lesson 3](#3-read-every-failure-on-main-not-the-first-one) | fixed in the third pull request; not yet run on GitHub |

# Pull request #172

It made `claudine` start faster, made copying results after a merge cheap enough to
finish, and was the first to run with its list and results in Cloudflare R2.

## What happened

| Time | Event |
| --- | --- |
| 3:26 PM | First push. The Mac's checks all pass. |
| 3:49 PM | The push is refused: its results cannot be stored. |
| 4:05 PM | Second push goes through. |
| 4:20 PM | The pull request opens and its only run starts. |
| 4:42 PM | GitHub has chosen the work: 6 packages on Linux and nothing on macOS. |
| 5:12 PM | The Linux build finishes. |
| 5:22 PM | `ci-gate` passes. |
| 5:24 PM | Merged, with no bypass. |
| 5:44 PM | On `main`, copying results over takes 96 seconds. It ran 17 minutes without finishing after #171. |
| 5:54 PM | `main` plans 88 checks: 56 on Windows, 21 on WSL2, and 11 on Linux that #172 had just passed. We cancel it, because the WSL2 jobs could not pass (lesson 3) and Linux was a repeat (lesson 5). |

Of the run's 62 minutes to `ci-gate`, 22 went to starting up and choosing work, 30 to
one build, and 10 to every test, lint, and compile check together. **The time is no
longer in the tests.**

## The lessons

### 1. One odd test name held back six packages

Darkmatter has a test called `r#try`, a legal Rust name. The client refused it as
unsafe, and the hook then stored no proof for any of the six packages it was
handling. All six had passed. The messages named the wrong problem ("no expected
listing"), and the Mac had to run most of the checks again for the second push.

Nothing had tried the client's limits on the repository's real test names. This is
lesson 3 of #171 again: the first real use was the first use at full size.

**Next time:** check a rule about names or sizes against everything the repository
already has. One package's bad result should not discard another's good one.

### 2. A result that is not stored is a test we run twice

The Linux build machine passed three of these suites before the push. Two defects
meant `just cross-check` recorded nothing for Linux, so GitHub ran them again. The
command printed one line saying so, and it was easy to miss.

**Next time:** after running a suite meant to save CI work, check that its result is
in the store.

### 3. Read every failure on `main`, not the first one

`main`'s run of 2026-12-26 had 122 failed test jobs, and we had recorded it as "8
known Windows failures, and WSL2 fails before any test". Reading all of them took
minutes and showed four separate causes:

| Cause | Jobs |
| --- | --- |
| The Windows and Linux builds hit their 3-hour limit, so later packages were never built | 71 |
| A guest step run as root left a directory the test user could not write to | about 34 |
| GitHub moved `ubuntu-latest` to Ubuntu 26.04, and the WSL2 guest was still 24.04 | about 16 |
| Tests that really failed on Windows | 1, plus the canceled `claudine-cli` job |

A mostly red run had hidden two defects that would have failed every WSL2 job no
matter what was tested.

The "8 known failures" were also only the start. That `claudine-cli` job was
canceled a fifth of the way through. Run on our own Windows machine with the short
folder name GitHub uses (`RUNNER~1`), 60 tests failed in the first half of the
suite, nearly all from one defect in `claudine` itself. With it fixed, the whole
suite passes there.

**Next time:** group a red run's failures by message before naming a cause.

### 4. Fixing startup time paid for itself at once

`claudine-cli`'s suite on the Linux build machine went from 17.1 to 7.7 minutes, and
its tests of 5 seconds or more from 455 to none. Raising the time limit, the first
response, would have bought nothing.

### 5. Merging quickly lost the results

#172 merged 31 seconds after its run finished. GitHub lists only *open* pull
requests on a run, so when the results were read minutes later, the run named no
pull request and all of them were refused. The refusal was one line in the log of a
job that still reported success.

The Mac's results were not affected: the Mac stores its own, without GitHub.

**Next time:** treat "nothing was stored" as a failure when a run had results to
store. The merge that followed was the first place anyone could notice.

## Follow-ups

| Action | Lesson | State |
| --- | --- | --- |
| Accept raw Rust identifiers as test names | 1 | done, in #172 |
| Keep one package's refused result from holding back the others | 1 | proposed |
| Record a Linux or macOS build machine's results | 2 | done, in the third pull request |
| Match the WSL2 guest to `ubuntu-latest`, and verify as the test user | 3 | done, in the third pull request; not yet run on GitHub |
| Recognize a run whose pull request already merged | 5 | done, in the third pull request; its merge also recovers #172's results |
| Fail the ingestion job when it stores none of a run's results | 5 | proposed |
| Build Windows packages within the 3-hour limit when a backlog is large | 3 | open |
| Publish a first client release, so runs stop building it (about 8 minutes each) | none | needs the author |
