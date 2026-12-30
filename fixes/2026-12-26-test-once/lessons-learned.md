---
created: 2026-12-28
related:
    - 2026-12-26-test-once
---

# Lessons from the "test once" pull requests

This page covers the pull requests that brought in and settled "test once", in the
order they were pushed. All times are Pacific, on 2026-12-28 and 2026-12-29.

| Pull request | First push to merge | Runs on GitHub | Why it took that long |
| --- | --- | --- | --- |
| [#171](#pull-request-171) | about 11 hours | 2 failed, then a bypass | Limits of GitHub's machines |
| [#172](#pull-request-172) | 2 hours | 1, passed | A blocked push (21 minutes), then a 65-minute run |
| [#173](#pull-request-173) | about 7 hours | 1, passed | Five pushes from the Mac: passing results that could not be stored, or did not count |
| [#174](#pull-request-174) | about 4 hours | 1 canceled by a newer push, 1 passed | A Mac run that could not be stored (70 minutes), then an 85-minute run |
| [#175](#pull-request-175) | 75 minutes | 1, passed | A 62-minute run, then storing its results |

# The overall picture

This part compares the runs and ranks what to fix next. The parts after it cover each
pull request.

## How long the runs took on GitHub

"Wait" is from start to finish. "Machine time" adds up every job. Both are in minutes.

| Run | Wait | Machine time | Jobs | Result |
| --- | --- | --- | --- | --- |
| #171, first run | 142 | 404 | 65 | failed: the build machine died |
| #171, second run | 218 | 537 | 65 | failed: a 45-minute limit |
| #172 | 65 | 99 | 24 | passed |
| #173 | 106 | 228 | 35 | passed |
| #174 | 85 | 186 | 32 | passed |
| #175 | 62 | 75 | 17 | passed |
| `main` after #170 | 277 | 797 | 206 | canceled |
| `main` after #173 | 370 | 1,132 | 106 | 9 jobs failed |
| `main` after #174 | 249 | 977 | 100 | every test passed; 2 machines were lost |
| `main` after #175 | 197 | 684 | 87 | passed |

`main` runs one merge at a time. #175's run also waited 70 minutes for #174's to end,
which its 197 minutes leave out.

Do not read this as a speed trend: the pull requests changed different packages. #171
is the only one that ran before stored results counted fully.

**Fewer tests is what helped most.** On #172, #173, #174, and #175 the test jobs took
10, 32, 30, and 8 minutes of machine time in total, because our machines had already
passed most of them.

## Where the time goes now

What is left is mostly not testing. #173's 106 minutes, in order:

| Step | Minutes |
| --- | --- |
| Admit the request and choose the work | 18 |
| Build the test programs on Linux | 53 |
| Everything after the build, the longest being `claudine`'s compile check | 30 |
| Final checks | 5 |

- **Building our own CI tools.** Choosing the work took 13 minutes in #173, of which 11
  were compiling the evidence client and the planner. Neither has a published release
  to download. The same happens on every run, and again in other jobs.
- **Waiting for a build that is not used.** Lint and compile checks do not use the test
  build, but start only after it, because one job covers a whole area. In #173 the
  30-minute compile check waited 53 minutes first.
- **The Windows build.** On `main` it used its whole 3 hours and built 21 of 24
  packages. `claudine-cli` alone took 27 minutes. No Windows test starts before it ends.
- **Getting ready on `main`.** After #175's merge, an hour passed before any build
  started: 6 minutes to admit the run, 26 to recover earlier results, 12 to choose the
  work, and 16 to check the Windows machine.
- **The slowest build holds up every check.** All builds are one job in the workflow, and
  every check waits for that whole job. After #175's merge the Windows build took 41
  minutes and the Linux one 82. The five Windows suites waited for a Linux build they do
  not use, and the 36 lint and compile checks use neither.
- **Lint and compile checks now cost more than tests.** In that run they took 298
  minutes of machine time, against 174 for all 25 test suites.
- **Checking out the code.** 195 minutes of machine time on `main`, 128 of them in
  two stalled jobs.

## Where our own machines' time goes

| Run | Minutes |
| --- | --- |
| #173's five pushes from the Mac: checks run twice in full, and partly again | about 230 |
| #174 on the Mac, wasted because nothing could be recorded | 70 |
| #174 on the Mac, stored | 60, then 8 for a later push |

Compiling takes most of it. #174's 25 checks spent only about 6 minutes running tests.

## Patterns

1. **Most lost time was not slow tests.** It was passing results that could not be
   stored, or were stored and did not count. `main` lost 20 WSL2 suites and every
   Windows lint and compile check that way, until #175 fixed it
   ([#174, lesson 4](#4-main-passed-its-wsl2-suites-and-windows-lints-and-recorded-none-of-them)).
2. **We learn this too late.** Each case could have been known before the first test.
3. **A limit hides the cause.** Slow startup, waiting for hover text, and
   `claudine`'s four-test limit were all first treated as a time limit to raise.
4. **GitHub's machines differ from ours in ways a test sees:** short folder names, a
   second build of Git, no Cargo in the WSL2 guest, and fewer processor cores.

## What to fix next, in order

| | Change | What it saves | Needs |
| --- | --- | --- | --- |
| 1 | Publish the evidence client and planner, so runs download them | about 11 minutes of waiting on every run | the author: a first release |
| 2 | Let each check wait only for the build it uses, and lint and compile checks for none | up to 82 minutes of waiting for 36 checks in `main`'s run after #175 | a workflow change: each area's checks are one group today |
| 3 | Split each system's build across several machines | tests start earlier, and no package is left unbuilt | a workflow change |
| 4 | Ask, before the first test, whether each result can be stored and will count | an hour whenever it goes wrong | a hook change |
| 5 | Read only runs not read before when `main` recovers results | most of a 26-minute step on every merge | a client change |
| 6 | Keep the connection to GitHub alive while the hook runs its checks, or run them before connecting | a second push whenever the checks take several minutes | a hook change |
| 7 | Let a full pass of a suite cover a request for part of it | `darkmatter-lsp`'s 2,770 tests repeated in #174 | a planner or client change |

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
| Store build machines' results as evidence CI can use | 6 | Windows and WSL2 already worked; Linux and macOS are fixed in #173 |
| Warn when a suite's time grows sharply between runs | 2 | proposed |
| Save progress inside the step that copies results | 4 | proposed; decide after timing the faster version |
| Find why WSL2 jobs fail before any test runs, and fix the 10 known Windows failures of `claudine` and `claudine-cli` | [#172, lesson 3](#3-read-every-failure-on-main-not-the-first-one) | fixed in #173 |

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
| Record a Linux or macOS build machine's results | 2 | done, in #173 |
| Match the WSL2 guest to `ubuntu-latest`, and verify as the test user | 3 | done, in #173 |
| Recognize a run whose pull request already merged | 5 | done, in #173 |
| Fail the ingestion job when it stores none of a run's results | 5 | proposed |
| Build Windows packages within the 3-hour limit when a backlog is large | 3 | open |
| Publish a first client release, so runs stop building it (about 8 minutes each) | none | needs the author |

# Pull request #173

It made results from a Linux or macOS build machine count, kept passes valid from
one commit to the next, and fixed the known Windows and WSL2 failures.

## What happened

| Time | Event |
| --- | --- |
| 6:24 PM | First push. The Mac's 24 checks pass over 89 minutes, and the push is refused: their results cannot be stored. |
| 7:57 PM | Second push. It lands at 9:04 PM. Asking the planner shows that three of the Mac's results do not count. |
| 9:40 PM | Third push. It is refused at once: GitHub's allowance for anonymous requests is used up. |
| 10:05 PM | Fourth push. It lands at 10:58 PM, and every macOS result counts. Two Linux results do not. |
| 11:14 PM | Fifth push. It lands at 11:33 PM, and everything counts. |
| 11:34 PM | The pull request opens and its only run starts. |
| 11:51 PM | GitHub has chosen the work: nothing on macOS, and no Linux suite our machine had passed. |
| 12:45 AM | The Linux build finishes after 53 minutes. |
| 1:18 AM | `ci-gate` passes: 35 jobs, no failure. |
| 1:35 AM | All 20 results are stored, and #173 is merged. |
| 2:13 AM | `main` repeats one Linux package, `repo-deps`, and no other. |
| 4:17 AM | On `main`, the Linux build finishes and the WSL2 suites start. |
| 5:27 AM | The Windows build stops at its 3-hour limit with 21 of 24 packages built. |
| 6:33 AM | A checkout that had hung since 5:28 recovers. Another recovers at 6:54. |
| 7:46 AM | The run ends. `claudine-cli` passes on Windows, its last suite. |

**No push was refused for a failing test.** Every repeat came from storing results or
deciding whether they count.

## The lessons

### 1. Check that a result can be stored before spending an hour on it

The first push ran every check and only then learned that the client refused the
names of tests inside a program (`package::bin/name`). The names were known before
the first test started. The original listings had not been kept either, so the
results could not be repaired, and the suites ran again.

**Next time:** ask the client to accept a suite's listing before running the suite,
and keep the listing until its result is stored.

### 2. "Stored" does not mean "counts"

The second push reported "passed" and "stored" for three results the planner then
refused. `claudine-cli` declared stand-in programs that only a GitHub job could
provide. `repo-deps` stored its result without its `sweep` check, because the hook
did not read the folder where that check is recorded.

We found this only by running `just test-evidence --verbose` before opening the pull
request. That takes about a minute and saved a run.

**Next time:** right after storing a result, ask the verifier whether it counts, and
say so in the push's output.

### 3. Test reuse in the case it exists for

A pass from an archived build was accepted only at the commit it was built from,
because the commit is part of the build's key. Every merge makes a new commit, so
`main` would have repeated every such Linux suite after every merge. #172's 11
repeated Linux checks had another cause (its lesson 5), which hid this one.

Reuse had tests, but each used one commit for both the pass and the question.

**Next time:** a test of reuse needs two commits with the same inputs.

### 4. An error message must name what went wrong

The hook read `main`'s settings from GitHub without logging in, which GitHub limits
to 60 requests an hour. When it was refused, it said "this checkout's tools are too
old". Following that advice would have changed nothing.

### 5. A limit outlives its reason

`claudine`'s tests were held to four at a time for GitHub's four-core machines. The
same setting applied on our 16-core Linux machine. Removing it took the suite there
from 385 seconds to 132.

Changing that setting used to discard every package's stored test results, because
`.config/nextest.toml` counted as an input to every test. It decides how tests are
scheduled, not what they check, so it no longer counts.

### 6. `main` tested Windows and WSL2 properly for the first time, and it paid off

Earlier runs on `main` failed before most of these suites could start. This one ran
them, and six suites had failing tests:

| Suites | Failed tests | Cause |
| --- | --- | --- |
| `darkmatter-cli`, Windows | 18 of 3,466 | GitHub's temporary directory has a short name (`RUNNER~1`). `md` did not resolve it, so paths did not match. |
| `sniff` and `sniff-detection-cli`, Windows | 6 | GitHub's Git installation holds two builds of Git, a layout `sniff` deliberately does not recognize. |
| `sniff-detection-cli`, Windows | 2 | Help named the command `sniff.exe`, and Git changed a fixture's line endings. |
| `darkmatter-lsp`, Windows | 7 of 1,671 | Tests waited 10 seconds for hover text that most of them never use. |
| `ci-planner-cli` and `evidence-client`, WSL2 | 7 | The tests run Cargo, which the WSL2 guest does not have. |

Two were real defects in our tools: the unresolved directory and the `sniff.exe`
help text. The others were in the tests or their setup. Three more jobs failed because
the Windows build had stopped before reaching their packages.

We reproduced the `darkmatter-cli` failures and the six Git ones on our own Windows
machine. That took a temporary directory with a short name, and a copy of the
two-build Git layout, in which exactly GitHub's six Git tests failed. A plain run on
that machine shows neither.

**Next time:** before a merge, run changed packages on our Windows machine with a
short temporary directory name. `just cross-check` cannot set that yet.

### 7. A test that waits for work it does not need fails first on a slow machine

The editor server prepares hover text for a whole host in the background, and the
test harness waited for that in every session. Starting sessions without it where
no hover text is requested cut those tests on the Mac from 4.0 to 1.6 seconds. A
longer wait alone would have hidden that.

### 8. Read what a stuck step is waiting for before limiting it

A checkout normally takes under two minutes. Two on `main` took 63 and 65 minutes, as
one did in #171. Both then recovered, and their suites passed, `claudine-cli`'s 8,170
Windows tests among them.

We first added a 10-minute limit to the step. That would have turned both passes into
failures. The log shows the real cause: the download's connection died, Git kept
waiting on it, and the checkout's own retry then took 42 seconds. Git now gives up on
a connection that carries nothing for two minutes, so the retry starts then.

**Next time:** read the finished log before choosing the fix.

### 9. A build machine that lacks one tool cannot prove a suite

`repo-deps` passed all its Rust tests on our Linux machine, but one attached check
needs the `python3-venv` package, which is not installed there. The whole result
was refused after the run, so GitHub runs the suite again.

### 10. We repeated lesson 1 before fixing it

#174's first run on the Mac took 70 minutes and passed all 25
checks. None of the results could be recorded. The client had refused the list of
tests before the first test started, and the hook carried on.

The refusal was a defect. When a machine has already passed a package's lint, only
the checks attached to it still run. Two copies of one validation rule exist, and
only one knew that.

The hook now stops before the first test when nothing could be recorded. Lesson 1
was marked "proposed", and that cost more than the fix did.

**Next time:** fix a follow-up that costs an hour whenever it happens before the
next push, not after.

## Follow-ups

| Action | Lesson | State |
| --- | --- | --- |
| Keep an archived build's pass when only the commit changes | 3 | done, in #173 |
| Read GitHub with the host's `gh` login, and name the real cause when it refuses | 4 | done, in #174 |
| Remove `claudine`'s four-test limit, and stop counting `.config/nextest.toml` as an input | 5 | done, in #174 |
| Stop `repo-deps`'s suite leaving a file that voids its result on GitHub | 2 | done, in #174 |
| Check that results can be stored before running the tests | 1 | proposed |
| Say after storing whether each result counts | 2 | proposed |
| Count a script check that ran inside a lint job, so `repo-deps`'s lint is not repeated (about 3 minutes) | 2 | open: the rule is deliberate |
| Remove the unused `ai-provider-stubs` setting | 2 | open |
| Give the inbox cleanup job its missing token; it fails after every run, without losing results | none | needs the author |
| Find why GitHub stops the nightly fuzz job while it compiles | none | open |
| Resolve `md`'s launch directory, and fix the other Windows and WSL2 failures | 6 | done, in #174 |
| Make Git abandon a dead connection after 2 minutes, so the checkout retries | 8 | done, in #174 |
| Let `just cross-check` use a temporary directory with a short name | 6 | proposed |
| Build Windows packages within the 3-hour limit when a backlog is large (also in #172) | 6 | open: `tree-hugger`, `tree-hugger-cli`, and `unchained-ai-cli` were not built |
| Install `python3-venv` on our Linux build machine | 9 | open |
| Remove the old record format's "stays unproved" message, which appears even when the stored result counts | 9 | open |
| Accept a lint job that has only attached checks left | 10 | done, in #174 |
| Stop before the first test when results cannot be recorded | 1, 10 | done for the list and the private copy; test names are still checked afterwards |

# Pull request #174

It fixed the Windows and WSL2 failures `main` found after #173, and the defect that
threw away its own first run on the Mac.

## What happened

| Time | Event |
| --- | --- |
| 6:30 AM | The fixes are pushed, before a pull request exists, so only the list of tests is stored. |
| 7:47 AM | The Mac has passed all 25 checks in 70 minutes, and none can be recorded ([#173, lesson 10](#10-we-repeated-lesson-1-before-fixing-it)). |
| 8:57 AM | With that fixed, the Mac has passed them again in 60 minutes, and all are stored. |
| 8:58 AM | The pull request opens and its first run starts. |
| 9:01 AM | The checkout fix is corrected ([#173, lesson 8](#8-read-what-a-stuck-step-is-waiting-for-before-limiting-it)). The Mac runs three checks again, about 8 minutes. |
| 9:12 AM | GitHub has closed the connection by then, so the push fails. A second one takes 18 seconds and replaces the first run. |
| 9:31 AM | GitHub has chosen the work: nothing on macOS, 18 checks on Linux. |
| 10:18 AM | The Linux build finishes after 46 minutes, and those checks start. |
| 10:36 AM | `ci-gate` passes: 32 jobs, no failure. |
| 10:50 AM | Storing the run's results fails on one `403` from GitHub. |
| 10:52 AM | The retry reaches the results and refuses all of them (lesson 1). |
| 10:55 AM | Merged, with no bypass. |
| 11:24 AM | `main`'s run stores all 18 of #174's results, after re-reading its 20 latest runs in 16 minutes. |
| 11:38 AM | `main` chooses 74 checks: 48 on Windows, 21 on WSL2, and 5 on Linux. Most had passed that morning (lesson 4). |

## The lessons

### 1. A fix to the client cannot store its own pull request's results

After a run, a protected job stores its results using `main`'s copy of the evidence
client, never the pull request's. #174 fixed a rule in that client, and its own plan
needed the fix. `main`'s copy refused the whole plan, so nothing could be stored
until #174 was merged.

Waiting for results to be stored before merging was the right rule after #172. Here
it could never succeed, and cost 16 minutes.

`main`'s next run recovers unstored results before it chooses its work, now with the
fixed client. It stored all 18, and no Linux check was repeated because of this.

**Next time:** before waiting, check whether the pull request changes how results are
read. If it does, merge once `ci-gate` passes.

### 2. One refused request should not discard a run's results

The storing job asked GitHub one question, was told `403 Forbidden`, and gave up. The
same question had worked in the job before it, and it worked again two minutes later.

Refusing to write when the answer is unknown is right. Giving up after one try is not.

### 3. The hook holds a connection open for as long as it tests

Git connects to GitHub before it runs the hook. When the hook takes several minutes,
GitHub closes the idle connection and the push fails, although every check passed.
The results are stored by then, so pushing again is quick.

### 4. `main` passed its WSL2 suites and Windows lints, and recorded none of them

`main`'s run after #173 was the first to test WSL2 and Windows properly with the new
records. It passed 20 WSL2 suites and every Windows lint and compile check, and none of
those passes counted. #174's merge planned nearly all of them again. Three defects each lost
the record of a check that had passed:

| Checks | Why nothing usable was recorded |
| --- | --- |
| Every WSL2 suite | The tests run as an ordinary user who owns the checkout. The recording step ran as root, and the client refuses a repository another user owns. |
| Every Windows lint and compile check | The Windows build of `jq` ends lines with a carriage return. The client received `--rust` plus that character and rejected it. |
| `darkmatter-lsp`'s lint, Linux | Checking the Zed extension rewrote a tracked file, so the record said the checkout had changed. |

Without a fix, every merge would have repeated these checks for every package that
still owed them.

The recording steps are allowed to fail, so that a recording problem never fails a
passing test. The error was in each job's log, and each job was green. We had even
written down the `jq` trap, for another script.

All three were reproduced on our own machines with the failed run's files, and the
fixed steps produce complete records there. Two tests now check the workflows for
the first two.

**Next time:** after a run, compare the checks that passed with the results that were
stored, and report the difference.

### 5. Changing what counts as an input repeats work once

`claudine`, `claudine-cli`, and `darkmatter` are tested again on Linux because #174
stopped counting `.config/nextest.toml`. That changes the key under which a pass is
found, so older passes no longer match. It happens once per such change.

## Follow-ups

| Action | Lesson | State |
| --- | --- | --- |
| Retry a refused read of the evidence authority a few times before pausing | 2 | proposed |
| Say, when a run's results are refused, that `main`'s older client refused them | 1 | proposed |
| Run the checks before connecting, or keep the connection alive | 3 | proposed |
| Record WSL2 results as the checkout's owner, strip carriage returns from the recorded facts, and check the Zed extension on a copy | 4 | done, in the next pull request |
| Report each check that passed without storing a result | 4 | proposed |
| Skip runs already read in full when recovering results (16 minutes on every merge) | 1 | proposed |

# Pull request #175

It fixed the three defects that lost `main`'s WSL2 passes and its Windows lint and
compile passes ([#174, lesson 4](#4-main-passed-its-wsl2-suites-and-windows-lints-and-recorded-none-of-them)).

## What happened

| Time | Event |
| --- | --- |
| 12:40 PM | The pull request opens. The Mac had already passed its checks in 17 minutes, before the pull request existed. |
| 1:00 PM | GitHub has chosen the work: nothing on macOS, 6 checks on Linux. |
| 1:36 PM | The Linux build finishes after 35 minutes, and those checks start. |
| 1:40 PM | `ci-gate` passes: 17 jobs, no failure, on the first run. |
| 1:54 PM | All 6 Linux results are stored, and #175 is merged 18 seconds later, with no bypass. |

## The lessons

### 1. The checks took 4 minutes of a 62-minute run

The six checks ran side by side and finished within 4 minutes. Most of the rest went to
building the test programs (35 minutes), choosing the work (14), and admitting the
request (6). Testing less cannot shorten this run further. The first items in
[what to fix next](#what-to-fix-next-in-order) can.

### 2. Proving the Mac's share before opening the pull request worked

One push, one run, no restart. The hook had nothing left to run, so its connection to
GitHub did not time out as it did in #174.

### 3. A check that passed on our Linux machine still could not be stored

`test-toolkit`'s Linux suite passed on our machine, but one of the smaller checks that
go with it reported success and "recorded no outcome". The result was refused and GitHub
ran the suite again. It cost 2 minutes here, but is the same pattern as before: a pass
that does not count.

## Follow-ups

| Action | Lesson | State |
| --- | --- | --- |
| Find why `test-audit-typecheck` records no outcome in `just cross-check` | 3 | proposed |
| Confirm that `main` stores its WSL2 suites and its Windows lint and compile checks | [`main`, lesson 1](#1-the-recording-fixes-work) | done |
| Name WSL2 jobs after their package. GitHub's list hides the middle of a job's name, so each one shows only as "Run guest tests". Two scripts, `runner_loss.py` and `evidence_report.py`, read that name and must change with it | – | proposed |

# `main` after #174 and #175

These two runs show whether the baseline works from start to finish.

## What happened

| Time | Event |
| --- | --- |
| 10:55 AM | #174's run starts, with 74 checks. |
| 1:51 PM | Its builds finish and its checks start, 3 hours after the merge. |
| 1:54 PM | #175 is merged. Its run waits for #174's to end. |
| 2:03 PM, 2:15 PM | Two WSL2 jobs, `claudine-cli` and `evidence-client-cli`, lose their machines while WSL2 is being installed. |
| 3:02 PM | #174's run ends as failed because of them. Every test that ran passed. |
| 3:04 PM | #175's run starts. It first stores 17 test suites and 36 lint and compile checks from #174's run. |
| 3:49 PM | It has chosen 61 checks. |
| 5:27 PM | The Linux build finishes, 41 minutes after the Windows one, and the checks start. |
| 6:20 PM | `ci-gate` passes: every check passed, and no machine was lost. |
| 6:41 PM | All 61 results are stored, 25 test suites and 36 lint and compile checks. Asked afterward, the store accepts 60 of them. |

## The lessons

### 1. The recording fixes work

The store now accepts all 20 WSL2 suites and all 34 Windows lint and compile checks that
#175's run passed. Before #175, none of these counted. The next merge
should not repeat them unless it changes something they depend on.

The one result it does not accept is `repo-deps`' Linux lint. That check also runs two
script checks, `sweep` and `sync-recipe`, whose passes are not recorded, so it repeats
on every run that owes it. It takes about 3 minutes.

### 2. Finished work is no longer repeated

#174's run passed 14 Windows suites and 3 Linux suites, and all 17 counted. #175's run
repeated only the Windows suites whose inputs #175 had changed, five of them.

| | #174's run | #175's run |
| --- | --- | --- |
| Windows test suites | 14 | 5 |
| WSL2 test suites | 21 | 20 |
| Windows lint and compile checks | 34 | 34 |
| Linux checks | 5 | 2 |

The WSL2 and Windows lint and compile rows barely moved because #174's run still used
the old recording steps.

### 3. A lost machine costs 45 minutes and leaves nothing to read

GitHub reported both losses 45 minutes after the machine went quiet, and kept no log.
The run could not end until then, and neither could #175's start. The automatic retry
did not rerun them: it acts only while the tested commit is still the newest on `main`,
and #175 had been merged. The lost suites stayed owed, so #175's run did them.

The cause is still unknown. Both stopped in the step that installs WSL2.

### 4. A run that will be repeated can be stopped

Canceling a run on `main` changes no code and loses no finished result: #173's run
ended as canceled, and its 22 suites and 33 other checks were stored. Checks that did
not finish stay owed. So a run whose useful checks are done can be stopped to let the
next one start.

We decided to do that for #174's run, but the remaining checks finished too soon for it to
save anything.

### 5. A red "Evidence ingestion" run does not mean the results were lost

After #174's run that workflow failed, yet every result had been stored. The release job
at its end failed, because the planner has no published release to install. That one
missing release costs time on every run and also makes this workflow look broken.

### 6. Storing is quick; getting ready to store is not

| Step, after #174's run | Minutes |
| --- | --- |
| Check out the code, twice | 1.5 |
| Read one setting: whether results may be written | 3 |
| Set up the evidence client | 5.6 |
| Check and store the results | 3.6 |

Without a published release, GitHub compiles the evidence client from source. The job
that reads one setting compiles it, and the job that stores the results compiles it
again. A release would remove most of those 8 minutes, as well as the time in
[the first item to fix](#what-to-fix-next-in-order).

## Follow-ups

| Action | Lesson | State |
| --- | --- | --- |
| Publish the first planner and evidence client releases | 5, 6 | needs the author |
| Find why the machine is lost while WSL2 is being installed | 3 | open |
| Record the script checks that go with `repo-deps`' Linux lint, so that it stops repeating | 1 | proposed |
| Measure what the storing step itself spends its time on: 5 minutes for 61 results | 6 | proposed |
