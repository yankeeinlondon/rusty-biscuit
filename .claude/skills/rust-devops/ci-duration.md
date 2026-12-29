# CI Cost: Whether to Run It, and How Long It Takes

Part of the `rust-devops` skill; [SKILL.md](SKILL.md) is the index.

## Should the cell exist?

Before adding a CI run, matrix cell, fixture, or gate, ask what question it
answers and whether something cheaper answers the same question. Never trigger
a full-scope run to learn UI behavior or ruleset semantics that could be read or
reasoned out. This comes before evidence reuse, which asks whether an existing
cell must run again. It is a CI rule only: local runs are cheap and catch
problems early.

## Estimating a run

Estimate from the scope, never from a general impression. `just test-evidence`
estimates each operating system's remaining work from past runs. As a check,
count the cells it marks `○` (not tested yet) for the environments the event
runs (a pull request runs Linux, and macOS unless reused), then read the band.
Measured start to finish on first-attempt, successful `ci.yml` pull-request
runs, 2026-09-18 to 2026-09-28 (n=24):

| Executing cells | Typical duration |
| --- | --- |
| 0–5 | 5–25 min |
| 6–30 | 30–45 min |
| more than 30, or `ci:all-os` | 60–100 min |

Two runs in the middle band took 66 and 83 min, so give the band as the
estimate and allow about 1.5 h before treating a run as stuck.

A run that tests all of `claudine-cli`'s L1 suite is outside these bands. Its
7,290 tests should need about 1 hour on GitHub's 4-core Linux runner and 1.5 on
Windows, after a build of about an hour. Both are projections, not completed
runs: jobs cut off at 45 minutes (2026-12) projected 2.3 and 3.5 hours, and
compiling schema defaults on demand then made a 180-test sample 2.4 times
faster on 4 Linux cores (307 to 127 s). Replace them once a run finishes.

Most of what is left is `claudine` launches: a typical slow test starts it two
or three times, at 0.4 to 0.8 CPU seconds each on a fast Mac. Building
`claudine`, `claudine-cli`, `darkmatter`, `biscuit-file`, and `sniff` with
`opt-level = 1` is not worth it: the same sample took 115 s instead of 127, and
the build 763 s instead of 267.

Across all outcomes in that period, pull requests had a median of 34 min (p90
83) and pushes to `main` 40 min (p90 78). Those pushes predate the scoped
post-merge queue, which has no measured figures yet. Durations from before
2026-09-18, and from the retired WSL2 nightly, no longer apply.

Refresh the figures with `gh run list --workflow ci.yml --status completed`
when the event plan or the runners change.
