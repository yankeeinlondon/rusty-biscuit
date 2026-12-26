---
kind: fix
name: wsl2-failures
date: 2026-11-23
status: draft-spec
related:
  - 2026-11-06-os-failure-reports
---

<!-- os-failure-report:v1:generated-begin:wsl2-ubuntu -->
<!-- Generated once from verified CI evidence; later status is posted in the pull request comment. Write notes in the section after the generated-end marker. -->

# WSL2 failures on `main`

This fix collects the test and build failures, slow tests, and unverified work that verified CI evidence shows for WSL2 (`wsl2-ubuntu`) at the evaluated `main` head. Native Windows and WSL2 are reported separately and never merged.

## Summary

**1 active finding on WSL2 (`wsl2-ubuntu`):** 1 failing, 0 conflicting, 0 slow.

- Active: 1 (failing 1, conflicting 0, slow 0)
- Resolved: 1
- No longer applicable: 0
- Unverified: 0 findings, 0 work items
- Required coverage: 1 of 2 required cells proven by verified evidence
- Evaluated `main` head: commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)
- Slow threshold: 5 s from `.config/nextest.toml` blob `cc1192f841deb6ad017b40c7517e01a5355d28b6` at commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)
- Plans consulted: `b56da6ec15737bf5f10767d2ef553a3d1af63ccdde6de03366d8f1c3b2af2c86`, `ffa678861170a067a74cb2527471e01e086b4bcf88630a288552dee935501916`

Active work:

- Build failure: `alpha` `x86_64-unknown-linux-gnu` (failing): alpha failed to compile for x86\_64-unknown-linux-gnu on ubuntu-latest, and no later attempt built it

## Active

### Build failure: `alpha` `x86_64-unknown-linux-gnu`

- **Identity:** build-failure: producer `ubuntu-latest`, package `alpha`, target `x86_64-unknown-linux-gnu`, profile `test`, stage `compile`
- **Impacted cells:** `alpha` / `wsl2-ubuntu` / `L1`
- **Status:** failing — alpha failed to compile for x86\_64-unknown-linux-gnu on ubuntu-latest, and no later attempt built it
- **First observed:**
  - [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), [job 7003](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7003), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), key `rb/runs/900/1/post-merge-record.json`
- **Latest evidence:** [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), [job 7003](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7003), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), key `rb/runs/900/1/post-merge-record.json`; coverage build; verifier decision: compile-failed

**Diagnostic** (class `compiler-error`, compiler code `E0308`); full diagnostic: [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), [job 7003](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7003), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), key `rb/runs/900/1/post-merge-record.json`

```text
error[E0308]: mismatched types
 --> alpha/src/lib.rs:4:5
```

## Resolved

### Test failure: `tests::broken`

- **Identity:** test-failure in package `beta`, environment `wsl2-ubuntu`, gate `L1`; test binary `beta::beta`, test `tests::broken`
- **Status:** resolved — a qualifying current observation that covers the test passes it
- **First observed:** no retained observation
- **Latest evidence:** commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), observation `2c9f9a0c52a8b486a0204791d21c9b0bd0b7cb84ac3126620d226b96d0699153`, key `rb/main/beta/wsl2-ubuntu/L1/tree-cccccccccccccccccccccccccccccccccccccccc.json`; coverage whole tier; verifier decision: passed
- **Resolved by:** `2c9f9a0c52a8b486a0204791d21c9b0bd0b7cb84ac3126620d226b96d0699153`

## No longer applicable

None.

## Unverified

None.

<!-- os-failure-report:v1:generated-end:wsl2-ubuntu -->

## Human implementation notes

<!-- Human-owned: automation never writes to this section. -->
