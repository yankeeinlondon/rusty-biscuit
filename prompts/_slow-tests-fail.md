### Slow Tests: Two Attempts, Then Report

An L1 test that takes 5 s or longer is **slow**, on every operating system
you test. Every canonical recipe prints a line such as
`🐌 L1 run recorded: 185 of 11917 test(s) at or above 5.0s`, and nextest marks
each one `SLOW`. Never describe a run that has slow tests as "all tests
passing" without naming them.

Make a best effort to bring each slow test under 5 s, then stop:

- **An attempt** is: find where the time goes, change the test or the code
  it exercises, and measure again. Measure the test alone
  (`-E 'test(=<name>)'`) and inside its package run. Slow alone means the
  test itself is slow; fast alone but slow in the package run means it
  competes for a shared resource such as process spawns or CPU. Load the
  `rust-testing` skill (`test-speed.md`) for causes and fixes
- **Make at most two attempts** for a slow test, or for a group of slow
  tests that share one cause. Tests with one cause are one piece of work,
  not one each
- **After the second attempt, report and move on.** A test that is still
  slow no longer holds up your work. Do not make a third attempt, and do not
  rerun a suite again to re-measure it

Report every test that is still slow, in your final summary and in the
record your task keeps (the implementation log or the review's ledger): its
name, the operating system, its time before and after, alone and in the
package run, and what each attempt changed. One list, not one entry per
measurement.

- a slow test counts wherever it lives, including in code this work did not
  touch
- a `slow_` prefix, a `slow-timeout` override, `#[ignore]`, or removing
  cases is not an attempt, and a test must check as much after an attempt as
  it did before
- `target/slow-tests/current.md` (at the repository root) lists every slow
  test recorded for the working tree's current state; `just slow-tests fresh`
  exits 0 when it describes the tree as it is now
