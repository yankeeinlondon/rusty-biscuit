---
kind: fix
name: windows-failures
date: 2026-11-23
status: draft-spec
related:
  - 2026-11-06-os-failure-reports
---

<!-- os-failure-report:v1:generated-begin:windows-latest -->
<!-- Generated once from verified CI evidence; later status is posted in the pull request comment. Write notes in the section after the generated-end marker. -->

# Windows failures on `main`

This fix collects the test and build failures, slow tests, and unverified work that verified CI evidence shows for Windows (`windows-latest`) at the evaluated `main` head. Native Windows and WSL2 are reported separately and never merged.

## Summary

**2 active findings on Windows (`windows-latest`):** 1 failing, 0 conflicting, 1 slow.

- Active: 2 (failing 1, conflicting 0, slow 1)
- Resolved: 0
- No longer applicable: 0
- Unverified: 0 findings, 1 work item
- Required coverage: 0 of 1 required cell proven by verified evidence
- Evaluated `main` head: commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)
- Slow threshold: 5 s from `.config/nextest.toml` blob `cc1192f841deb6ad017b40c7517e01a5355d28b6` at commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)
- Plans consulted: `b56da6ec15737bf5f10767d2ef553a3d1af63ccdde6de03366d8f1c3b2af2c86`

Active work:

- Test failure: `tests::broken` (failing): every surviving observation that covers the test failed it
- Slow test: `tests::other` (slow): measured 7.5 s, at or above the 5 s threshold

## Active

### Test failure: `tests::broken`

- **Identity:** test-failure in package `alpha`, environment `windows-latest`, gate `L1`; test binary `alpha::alpha`, test `tests::broken`
- **Status:** failing — every surviving observation that covers the test failed it
- **First observed:**
  - [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), observation `d2fe2551613e4a37aa35771ab41eab3fd6a5a535225049d0525b2cf5cd4c3775`, key `rb/main/alpha/windows-latest/L1/tree-cccccccccccccccccccccccccccccccccccccccc.json`
- **Latest evidence:** [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), observation `d2fe2551613e4a37aa35771ab41eab3fd6a5a535225049d0525b2cf5cd4c3775`, key `rb/main/alpha/windows-latest/L1/tree-cccccccccccccccccccccccccccccccccccccccc.json`; coverage whole tier; verifier decision: failing

**Diagnostic** (class `test-failure`); full diagnostic: [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), observation `d2fe2551613e4a37aa35771ab41eab3fd6a5a535225049d0525b2cf5cd4c3775`, key `rb/blobs/sha256/115aae28305e3528e291cb0f364b02d5c08d612c3828de0b5ac52212f7e64b25`, digest `115aae28305e3528e291cb0f364b02d5c08d612c3828de0b5ac52212f7e64b25`

```text
thread 'tests::broken' panicked
assertion `left == right` failed
  left: 0
 right: 3
```

### Slow test: `tests::other`

- **Identity:** slow-test in package `alpha`, environment `windows-latest`, gate `L1`; test binary `alpha::alpha`, test `tests::other`
- **Status:** slow — measured 7.5 s, at or above the 5 s threshold
- **First observed:**
  - [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), observation `d2fe2551613e4a37aa35771ab41eab3fd6a5a535225049d0525b2cf5cd4c3775`, key `rb/main/alpha/windows-latest/L1/tree-cccccccccccccccccccccccccccccccccccccccc.json`
- **Latest evidence:** [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), observation `d2fe2551613e4a37aa35771ab41eab3fd6a5a535225049d0525b2cf5cd4c3775`, key `rb/main/alpha/windows-latest/L1/tree-cccccccccccccccccccccccccccccccccccccccc.json`; coverage whole tier; verifier decision: measured
- **Duration:** measured 7.5 s, threshold 5 s, outcome passed; threshold from `.config/nextest.toml` blob `cc1192f841deb6ad017b40c7517e01a5355d28b6` at commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)

## Resolved

None.

## No longer applicable

None.

## Unverified

Unverified work (outcome unknown; not a test defect):

- **build beta for x86\_64-pc-windows-msvc on windows-latest:** the build was interrupted \(outcome infrastructure\); it is not a compile failure; cells `beta` / `windows-latest` / `L1`; source [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), [job 7003](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7003), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), key `rb/runs/900/1/post-merge-record.json`

<!-- os-failure-report:v1:generated-end:windows-latest -->

## Human implementation notes

<!-- Human-owned: automation never writes to this section. -->
