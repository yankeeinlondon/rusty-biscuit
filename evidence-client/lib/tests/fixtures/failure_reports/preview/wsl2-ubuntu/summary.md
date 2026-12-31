# OS failure reports

## WSL2 (`wsl2-ubuntu`)

**1 active finding on WSL2 (`wsl2-ubuntu`):** 1 failing, 0 conflicting, 0 slow.

- Active: 1 (failing 1, conflicting 0, slow 0)
- Resolved: 1
- No longer applicable: 0
- Unverified: 0 findings, 0 work items
- Required coverage: 1 of 2 required cells proven by verified evidence
- Evaluated `main` head: commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)
- Slow threshold: 5 s from `.config/nextest.toml` blob `cc1192f841deb6ad017b40c7517e01a5355d28b6` at commit [`333333333333`](https://github.com/yankeeinlondon/rusty-biscuit/commit/3333333333333333333333333333333333333333)

Active findings:

- Build failure: `alpha` `x86_64-unknown-linux-gnu` (failing): alpha failed to compile for x86\_64-unknown-linux-gnu on ubuntu-latest, and no later attempt built it

Regenerate:

```sh
evidence-client failure-report preview --head 3333333333333333333333333333333333333333 --environment wsl2-ubuntu --out <dir>
```

## Run events

No run events.
