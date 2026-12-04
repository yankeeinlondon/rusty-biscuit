## Test Scope

Test the **blast radius** of your change: the tests that can be affected by it. Work outward through the brackets below, on this host only. Each bracket is a wider set of tests than the one before. Iterate inside a bracket until it is all green, and only then extend to the next. Other operating systems come after the last bracket (see "OS Testing").

A small inner bracket gives fast iterations while the change is still moving; the wider brackets confirm it once the core holds.

### Bracket 1: the changed symbols, within their package

- run `hug blast-radius` in each package you changed (`--base <ref>` for the commit your work started from, `--depth 2` to follow dependents one step further). It lists the declarations you changed and the declarations in the same package that depend on them, test code included
- the bracket is the tests among those dependents, plus the tests you added or changed. Include a `name_only` dependent; it is unproven, not ruled out
- a symbol search does not see a test that reaches your change only by spawning a binary or reading a file (a golden file, a template, a fixture). Add the tests you know do that
- run the bracket with `just test-slice '<filterset>'`, and iterate here until it passes
- if the bracket cannot be narrowed this way (the installed `hug` has no `blast-radius` command, or the report is empty for a change you know has dependents), or is more than 200 tests, skip to bracket 2 and say so in your report

### Bracket 2: the packages you changed, in full

- the first run of each package or area goes **to completion**: `just test --no-fail-fast`. Never cap it with `--max-fail`; one complete list costs one run, and a capped run hides the size of the job
- when it shows failures, group them by cause before fixing anything, and fix from that list. Verify fixes with `just test-slice`; rerun in full once the list is worked through, not once per batch of fixes
- where sub-agents share the work, split it so that no two edit the same file. `just test-slice` holds one lock for the whole host, so each sub-agent verifies its fixes in one slice at the end of its work, not after every edit

### Bracket 3: the packages that depend on them

Keep this bracket as small as you can show it to be; it is the most expensive one.

**Skip it** when the seam between your packages and their dependents did not change. The seam is what a dependent can observe:

- the exported signatures and types
- the output a dependent reads or compares: diagnostic codes and text, serialized shapes, CLI output, embedded templates and schemas

The seam is unchanged when no exported signature or type changed, and nothing exported was added or removed (run in each changed package, `hug blast-radius --base <ref> --exported --exclude-tests --no-dependents` with `--class signature`, and again with `--change added --change removed`, both report no changes), **and** no existing test of a package's public surface needed a new expected value. Say in your report that you skipped the bracket and on which evidence.

**Otherwise run it:**

- run the packages that _depend on_ the package(s) you changed, serially, package by package, so that you do not overload the CPU
- narrow each one to the tests that use the part of the seam that changed (a search for the changed symbols, codes, or output text in that package's tests). Run a whole dependent package only when you cannot narrow it, and never when it has more than 200 tests: evaluate which _specific_ tests actually use what you changed, and run only those
- handle failures as in bracket 2

State each bracket in your report: what was in it, how you arrived at it, and its result. Every bracket you ran must pass on this host before you test any other OS.

> **Note:** testing can be expensive. It is important to make sure your changes both work in isolation and don't cause unintended downstream effects, but it is worth the time to work out how to test downstream packages in a smart way rather than just "test everything". Testing everything results in CPU throttling and very long implementation cycles!
