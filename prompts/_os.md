---
# Where a cross-OS failure is recorded: the including prompt's spec, else its
# review, else its plan
os-failing-file: "{{ spec || review || plan || null }}"
# A plan is checked on the other OSes once, in its final phase. The including
# prompt passes `phase` and `total-phases` down; a prompt without phases sets
# neither, so both stay false and the check is decided per task.
os-earlier-phase: "{{ phase && total-phases && phase < total-phases ? true : false }}"
os-final-phase: "{{ phase && total-phases && total-phases > 1 && phase >= total-phases ? true : false }}"
---
# OS Testing

All functionality must work across Windows, macOS, Linux, and WSL2/Ubuntu. Your current host runs **{{ ctx.os }}**: get your tests passing here first, and test no other OS until they do. Then decide whether the work needs a cross-OS check, using the criteria below and not your impression of the risk.

::block when="os-earlier-phase"
## Does Phase {{ phase }} of {{ total-phases }} Need a Cross-OS Check?

The other OSes are tested once for the whole plan, by its final phase, on the tree every phase has finished changing. This phase needs its own check only when **either** of these is true:

- it adds or changes OS-specific code (`#[cfg(...)]`, an OS-specific crate)
- it changes path handling, file-system access, or process spawning

Later phases build on that code, so a design that is wrong on another OS must be found before they do. Use the 'os' agent skill to learn about OS variance before you change code of either kind.

Say in your report which of these applied. When neither does, stay on **{{ ctx.os }}** and say that the check was left to the final phase.
::end-block
::block when="!os-earlier-phase"
## Does This Work Need a Cross-OS Check?

It does when **any** of these is true:

- it changes path handling, file-system access, process spawning, or terminal output
- it changes text that tests compare and that can contain a path or a line ending: diagnostics, reports, snapshots, golden files
- it adds or changes OS-specific code (`#[cfg(...)]`, an OS-specific crate)
- its blast radius (the packages you changed and the packages that depend on them) is more than three packages

Use the 'os' agent skill to learn about OS variance before you change code of the first three kinds.

::block when="os-final-phase"
This is the plan's final phase, and earlier phases left their cross-OS check to it. Apply these criteria to everything the plan changed in **all** of its phases, and where the check below says "every package you changed", read it as every package any phase of the plan changed.

::end-block
Say in your report which of these applied. When none does, stay on **{{ ctx.os }}**: the CI/CD pipeline tests the other OSes later.
::end-block

::block when="env.BUILD_LINUX || env.BUILD_WIN || env.BUILD_WSL || env.BUILD_MACOS"
## Cross-OS Check

When the work needs a cross-OS check, run it once everything passes on **{{ ctx.os }}**:

- test every OS listed under "Local OS Testing Rigs" other than the one this host runs
- test every package you changed at the package level, even where you narrowed it on this host, and every dependent package that bracket 3 of "Test Scope" ran
- run the OSes **concurrently**: start one process per OS, each running `just cross-check <package> --os <os>` for the packages in turn. `--os all` runs the OSes one after another, so do not use it here. Each rig is a separate machine, so the runs do not compete
- every run goes to completion (`just cross-check` already passes `--no-fail-fast`); keep each OS's list of failing tests

Fix from those lists, whether or not you believe a failure came from your changes. A failure seen on every OS is one fix. Rerun an OS in full only when its list is worked through. Make at most three rounds of fixes per OS. If an OS is still failing after the third:

::block when="os-failing-file"
- set the `os-failing` frontmatter property of {{ os-failing-file }} to that OS, and name every test still failing there in your report
::end-block
::block when="!os-failing-file"
- there is no spec, review, or plan for this task, so report that OS, and every test still failing there, in your final summary
::end-block
- you may NOT finish this phase of the work with any failing tests on **{{ ctx.os }}**, but it is OK to continue to the next phase while another OS is still failing after your third round. Sometimes a bug can only be fixed properly by running directly on the failing OS; this will be flagged later in the process so that it gets done (this is not your concern directly)

Report each OS by what ran there: the tests run, failed, and slow. Never write that an OS passed when only selected tests ran on it; say which tests ran.
::end-block

## Local OS Testing Rigs

::block when="env.BUILD_LINUX || env.BUILD_WIN || env.BUILD_WSL || env.BUILD_MACOS"
The following local testing rigs are available to you:

::block when="env.BUILD_LINUX"
- Linux testing can be done on: **{{env.BUILD_LINUX}}**
::end-block
::block when="env.BUILD_WIN"
- Windows testing can be done on: **{{env.BUILD_WIN}}**
::end-block
::block when="env.BUILD_WSL"
- WSL testing can be done on: **{{env.BUILD_WSL}}**
::end-block
::block when="env.BUILD_MACOS"
- macOS testing can be done on: **{{env.BUILD_MACOS}}**
::end-block

These environments are MUCH faster than CI/CD. Each of these test rigs allows SSH access, but to make your life easier, and to make sure we act as "good citizens" on these test rigs, use the `just cross-check` recipe instead; it already knows which hosts per OS are available and how to interact with them:

```sh
just cross-check <package> --os [linux, windows, wsl, macos, all]
```
::end-block
::block when="!env.BUILD_LINUX && !env.BUILD_WIN && !env.BUILD_WSL && !env.BUILD_MACOS"
Currently there are no local testing rigs for you to use. You should report to the caller that this is the case and tell them which ENV variables they should set to do this: 

- BUILD_LINUX - set to the configured SSH host that will run Linux based testing
- BUILD_WIN - set to the configured SSH host that will run native Windows based testing
- BUILD_WSL - set to the configured SSH host that will run WSL based testing on Windows
- BUILD_MACOS - set to the configured SSH host that will run macOS based testing

The benefits to having these environments available should be seen as important so you should not only report the lack of these environments at the point of discovery but also at the end of any task as part of your summary.
::end-block
