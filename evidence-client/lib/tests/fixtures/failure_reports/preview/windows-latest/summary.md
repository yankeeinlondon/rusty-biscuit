# OS failure reports

## Windows (`windows-latest`)

**2 active findings on Windows (`windows-latest`):** 1 failing, 0 conflicting, 1 slow.

- Active: 2 (failing 1, conflicting 0, slow 1)
- Resolved: 0
- No longer applicable: 0
- Unverified: 0 findings, 1 work item
- Required coverage: 0 of 1 required cell proven by verified evidence
- Evaluated `main` head: commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)
- Slow threshold: 5 s from `.config/nextest.toml` blob `cc1192f841deb6ad017b40c7517e01a5355d28b6` at commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)

Active findings:

- Test failure: `tests::broken` (failing): every surviving observation that covers the test failed it
- Slow test: `tests::other` (slow): measured 7.5 s, at or above the 5 s threshold

Unverified work:

- **build beta for x86\_64-pc-windows-msvc on windows-latest:** the build was interrupted \(outcome infrastructure\); it is not a compile failure; cells `beta` / `windows-latest` / `L1`; source [run 900 attempt 1](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/attempts/1), [job 7003](https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/900/job/7003), commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333), key `rb/runs/900/1/post-merge-record.json`

Regenerate:

```sh
evidence-client failure-report preview --head 3333333333333333333333333333333333333333 --environment windows-latest --out <dir>
```

## Run events

No run events.
