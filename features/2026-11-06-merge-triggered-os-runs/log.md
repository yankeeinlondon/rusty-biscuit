---
feature: 2026-11-06-merge-triggered-os-runs
---

## Implementation of Review Findings #1

> **started at:** 2026-11-22T09:07:42-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the review has no `human_in_the_loop` items and no blocked findings

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Rerun evidence is rejected when artifact names repeat | pending | |
| R1-F1.1 | Native test observations (`_package-ci.yml` → `observations_of`): select the verified attempt's observation | pending | |
| R1-F1.2 | WSL2 observations (`_wsl-ci.yml` → `observations_of`): same attempt selection | pending | |
| R1-F1.3 | Native/WSL2 JUnit archives → observation report reader: resolve reports from the selected producer attempt | pending | |
| R1-F1.4 | Native/WSL2 test completions → observation proof reader: resolve the matching completion, keep whole-cell checks | pending | |
| R1-F1.5 | Lint/check statuses → `command_of`: select the verified command producer's status | pending | |
| R1-F1.6 | Lint/check completions → `command_of`: select that producer's completion | pending | |
| R1-F1.7 | Command attempt-proof archive → `command_of`/`command_proof`: select the verified producer's proof | pending | |
| R1-F1.8 | Protected certification slices/producer/build statuses: preserve existing bindings | pending | |
| R1-F1.9 | Resolved plan and admission selection: preserve exact-attempt checks | pending | |
| R1-F1.10 | Certification and later planning after failed-then-passing rerun: retry evidence available to qualification | pending | |
| R1-F2   | Single-artifact downloads disappear from run reports | pending | |
| R1-F2.1 | Run summary's area-slice download + `find`: include the one area's results | pending | |
| R1-F2.2 | Record's current-attempt pattern download → `read_area_slice`: read the single published slice | pending | |
| R1-F2.3 | Same download → `build_rows`: keep the single build's stage/result | pending | |
| R1-F2.4 | Record's retained run-wide pattern download: keep directory identity before attempt checks | pending | |
| R1-F2.5 | Area audit pattern downloads + status verification/rollup: attribute a single status | pending | |
| R1-F2.6 | Admission, plan, and explicit per-cell build-status named downloads: fixed-destination behavior preserved | pending | |
| R1-F2.7 | Rust protected ingestion/certification: no dependency on download-action layout | pending | |

### Progress

- starting the work on 'R1-F1: Rerun evidence is rejected when artifact names repeat' at 09:08:13
        - defect class: an artifact's identity is taken from a logical name that every attempt of a run reuses, so a rerun's evidence collides with the earlier attempt's instead of being selected by its verified producer attempt
        - delegated to one foreground rust-developer subagent; its log items are recorded below when it returns
