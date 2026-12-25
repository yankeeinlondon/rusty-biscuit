---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-25T12:19:17-08:00
spec: 2026-11-06-publish-more-channels/spec.md
implemented: false
description: A **feature** review of `2026-11-06-publish-more-channels/spec.md`
feature: 2026-11-06-publish-more-channels/review-2.md
previous: 2026-11-06-publish-more-channels/review-1.md
---

# Review 2: Publish More Channels

The implementation is ready for production rollout. The previous finding is verified fixed across every required instance, and this review found no additional defects. This verdict completes implementation review; it does not claim that either registry channel is live.

Reviewed the specification, implementation plan, both implementation records, the previous review, and the recorded source, test, workflow, and documentation changes. The author's decisions to wrap verified binaries in wheels and defer crates.io remain in effect. The plan explicitly places public-registry acceptance after implementation review and leaves approvals and the rollout ledger unchanged. No external publication, approval change, commit, or ledger update was performed. Unrelated worktree changes were excluded.

## Previous Finding Verification

The repair's `### Finding Ledger` in `log.md` supplies the complete instance inventory below. Each row was checked against implementation and executable evidence, rather than its completion flag. There are no earlier reviews or human rulings in this directory beyond review 1, which contains no human-ruling section.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: Registry authorization ignores a newly set prerelease flag | Every child below, including the repair's expanded sweep | verified fixed | The shared authorization checks the fetched Release flag before admitting registry writes; the canonical distribution suite passes the original controls and new late-change cases. | Nothing |
| R1-F1.1: Preflight stability | `select_release`, npm and uv | verified fixed | Preflight passes the fetched flag to the stable-release validator. Registry policy tests accept stable controls and refuse flagged Releases for both registries. | Nothing; originally clean |
| R1-F1.2: Saved-selection stability | `Selection.from_json`, npm and uv | verified fixed | Registry selection tests accept saved `false`, reject saved `true`, and reject absent or malformed required flags. | Nothing; originally clean |
| R1-F1.3: Fresh Release stability | `check_release_identity` → `authorize_write`, npm and uv | verified fixed | `test_a_release_marked_prerelease_after_preflight_refuses_every_registry` accepts the stable control, then refuses the same selection after changing only the current Release flag; refusal precedes supporting-run reads. | Nothing |
| R1-F1.3a: Archive-only authorization | Archive-only and mixed archive/npm requests | verified fixed | `test_a_late_prerelease_flag_still_permits_an_archive_write` permits brew alone and refuses brew plus npm against the same flagged Release. | Nothing |
| R1-F1.4: npm writer boundary | `publish_npm`, shared by trusted and first-publish routes | verified fixed | `test_a_release_marked_prerelease_before_the_write_is_never_published` uses the real shared guard: stable control publishes once; the late change returns exit 2, a failed receipt, and zero writer calls. Route selection does not bypass the guard. | Nothing |
| R1-F1.5: PyPI upload boundary | `prepare_pypi` → staged directory → upload action | verified fixed | `test_a_release_marked_prerelease_before_staging_leaves_the_stage_empty` uses the real shared guard: stable control stages four wheels; late change returns exit 2 and leaves an empty directory. The workflow runs its upload action only after a successful publish plan with staged files. | Nothing |
| R1-F1.6: Release flag readers | Production Release payload reader and `FixtureForge.release` | verified fixed | Independently reran both public readers against the existing Release fixture: `false` and `true` preserved; absent, null, 0, 1, string, empty string, list, and mapping refused with the field location. | Nothing; originally clean |
| R1-F1.7: Verification selection | `verify-select` supplies a literal false Release flag | verified fixed | Verification has no GitHub Release and creates a nonpublishable selection. Publisher refusal tests reject verification mode before registry reads or writes. | Nothing; nonpublishing contract excludes the defect |
| R1-F1.8: Publisher saved-flag checks | npm early check and PyPI input check | verified fixed | Existing prerelease-selection refusal tests pass; both publishers retain early saved-state validation and call fresh authorization again before exposing a write. | Nothing |
| R1-F1.9: GitHub asset identity check | Archive upload's use of `check_release_identity` | verified fixed | Archive-only behavior remains permitted, as required by the plan; registry restriction resides in the registry-aware guard. Archive authorization control and immutable-asset workflow checks pass. | Nothing; originally clean |
| R1-F1.10: Release fact gathering | `gather_facts` → preflight selection | verified fixed | The fetched Release remains part of `ReleaseFacts`, and `select_release` reads its flag. Fact-gathering, event-field, and registry-preflight tests pass. | Nothing; originally clean |

In the `repo-deps` distribution tooling, [authorize_write](../../scripts/ci/distribution.py) now checks both the saved flag and the freshly fetched flag. The [publisher boundary tests](../../scripts/distribution/test_registry_publish.py) change the current flag after the first successful authorization, so they exercise the actual planning-to-write transition. This is a complete repair of the original instance, with no newly found sibling.

## Unblocked Findings

None.

## Blocked Findings

None. No decision requires a human stop or later approval item.

## Recurrence

None. R1-F1 is closed; no repeated defect class was found.

## Spec coverage and verification level

| Requirement | Verification reviewed and rerun | Assessment |
| --- | --- | --- |
| Scoped npm names, normalized PyPI destinations, duplicate ownership, version matching, stable-only publication, two approval snapshots | Level 1 public policy, selection, authorization, and CLI loader tests | Appropriate; current Release stability now covered as well as saved state |
| npm exact-tag downloads, recorded checksum before extraction, four target choices and platform floors, unsupported-host refusal | Level 1 execution of the actual hardened generated JavaScript with controlled host/network inputs, plus isolated real npm fixture installs | Appropriate for process behavior |
| npm argument, stdin, numeric exit and signal-status forwarding; cleanup and retry | Level 1 Node execution and isolated fixture installation | Appropriate; no terminal input encoding requirement |
| Wheels contain the verified executable, license, source and notices; correct tags, modes and RECORD; audit actual Linux linkage | Level 1 public wheel builder and ZIP inspections, captured audit cases, real uv fixture installs; recorded real build/audit evidence | Appropriate; forbidden ALSA linkage continues to keep Claudine's uv channel disabled |
| Exact-byte existing-upload comparison, conflicting uploads, missing-only retries, quota handling, revocation | Level 1 public publisher functions with registry transports and writers replaced by fixtures; recorded credential-free end-to-end flow | Appropriate; no live write needed to verify these decisions |
| Credentials confined to publisher jobs, fresh checks before writes, independent registries, immutable bundle reuse | Level 1 workflow contracts and public authorization/bundle/recovery tests | Appropriate |
| bh base chain, then bh before bf per registry; separate publication and installation evidence; four native target receipts before a ledger candidate | Level 1 public ledger, gate, receipt and candidate tests, including failure/cancellation and legacy entries | Appropriate for the implementation; fixture receipts do not establish a live channel |
| Exact-version public installs on every advertised target, bh then bf | Production install matrices and verifier commands implemented; public execution remains an explicit post-review rollout step in the plan | Pending operational acceptance, not claimed as completed evidence |
| Current distribution and release documentation and maintainer skill | Read the updated guides and rust-devops skill against workflow and publisher behavior | Consistent, including the distinction between available automation and live channels |

No requirement needs terminal-emulator rendering, OS keyboard injection, or focus changes, so Level 2/3 terminal tests would not add relevant evidence. Cross-OS results remain CI's responsibility. The suite registry includes every new Python suite, and its unlisted-suite check prevents silent omission. The declared Rust `ci_workflow_contracts` target compiled and executed all 14 distribution checks; no new test placement or tier mismatch was found.

## Input robustness

The default remains a located error with no dependent build, install, or publication. Reviewed the changed validators and their public consumers: deployment YAML, saved selection, dist plan and recovery bundle, registry responses, audit reports, publication/install receipts, and rollout records. The suite exercises invalid shapes in process and uses CLI cases to prove loader wiring. Searched the changed readers for permissive defaults, discarded errors, and filtered bad elements; no additional realistic-input defect was established.

Intentional exceptions remain bounded: absent/false approval channels disable them; true expands the Cargo name; a selection may have an empty channel map; legacy bundles and ledger entries omit registry records; missing remote digests may be explicit null in receipts; registry 404 means missing; npm may omit `latest`; a PyPI project may have no stored files; a compliant audit has no forbidden external libraries. These exceptions do not make present malformed values permissive defaults.

Shared YAML tests reject duplicate keys, a second document, and invalid trailing content. Shared JSON tests reject duplicate keys, trailing content, and nonfinite values. The wheel and npm container readers have their own duplicate/path/member and metadata checks. The independent Release-flag reproduction covers every applicable scalar shape for both readers and follows the valid boolean through preflight, saved selection, final authorization, and both publication decisions. No new field validator or loader was introduced by the repair.

## Verification results and limits

`just distribution-check` passed: 740 Python tests in 30.441 seconds, followed by 14/14 Rust workflow checks in 0.092 seconds; the longest Rust check took 0.073 seconds. The Python run had no skips or failures. Review evidence is retained locally in `/tmp/publish-more-review2-check.log`.

Because the canonical Python runner reports only aggregate time, reran the same registered suite in the pinned environment with per-test timing. All 740 tests passed in 30.097 seconds, with no skips and zero tests at or above five seconds. The longest was `test_installers.TransformationTest.test_hardening_adds_no_new_shellcheck_findings` at 1.115 seconds; the real npm fixture install took 0.858 seconds. This run also independently checked both Release readers' boolean shapes. Its script and output are `/tmp/publish-more-review2-timing.py` and `/tmp/publish-more-review2-timing.log`. No repository test or production source was changed for measurement.

The implementation's recorded final package run reports 1,775 tests with no test at or above five seconds. The repair's recorded focused run reports 44 tests in 1.05 seconds. No contradictory historical behavior or test claim was established, so neither implementation record required an in-place correction.

The reviewed plan deliberately leaves public registry publication, hosted native install evidence, and reviewed ledger updates to operating the released workflow. Production approvals and the verified ledger remain unchanged, and neither npm nor PyPI is advertised as live. The spec's wheel-source and crates.io decisions are respected. No additional author decision is needed to close this implementation review.
