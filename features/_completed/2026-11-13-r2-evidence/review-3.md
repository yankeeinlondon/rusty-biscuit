---
$schema: feature-review.yaml
ready: false
findings:
  - 'R3-F1 (low): Release documentation still describes superseded workflows'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-21T06:47:44-08:00
spec: 2026-11-13-r2-evidence/spec.md
implemented: true
log: /Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/log.md
implemented_by: claude/opus
description: A **feature** review of `2026-11-13-r2-evidence/spec.md`
feature: 2026-11-13-r2-evidence/review-3.md
previous: 2026-11-13-r2-evidence/review-2.md
next: 2026-11-13-r2-evidence/review-4.md
---

# Review 3: R2 evidence

The two findings left open by review 2 are **verified fixed**. One documentation finding remains, so the feature is not ready under this review's rule that every finding must close. No author decision is needed.

## Previous Finding Verification

Read both earlier reviews and both repair ledgers before assessing the changes. Neither earlier review contains a Human rulings section. No previously blocked work required a new decision.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: Import drops failure history when a version-2 report is missing | R1-F1.1–.10, already closed by review 2 | verified fixed | Rechecked retaining adapter, import caller and journal invariant; current 560-test client run includes the missing-pass, missing-failure, mixed-receipt, version-1/version-3 and public evaluation controls | Nothing |
| R1-F2: Maintenance misses closed pull requests outside its discovery window | R1-F2.1–.8, already closed by review 2 | verified fixed | Shipped workflow still paginates every closed PR without an age cutoff; current test-toolkit run executes the actual Bash step with old closures, a second page and a failing certification; client retention controls pass | Nothing |
| R1-F3: Recorded Windows L1 timing failures | All original controls and R1-F3.4 plus R1-F3.13.1–.12 below | verified fixed | Inspected raw native package, individual and load logs, assertion-preserving splits, setup-script reuse and current macOS package run | Nothing; this closes the partial repair, rather than finding another sibling |
| R2-F1: macOS archive verification requires a bundled library at the producer path | R2-F1.1–.9 below | verified fixed | Public command now accepts both shared and target-hidden fixtures; relocation tests verify admission before execution; missing external-library refusal remains intact | Nothing |

### Timing instances

Windows package evidence is `/tmp/r1f3b-win-pkg3.log`, with its contemporaneous `/tmp/r1f3b-winload-pkg3.txt`; individual measurements are `/tmp/r1f3b-win-alone2.log`. The package run has 934 assertion passes and ten cases over five seconds, none reaching ten seconds. The sampler records CPU saturation and processor queues reaching 30 on 12 cores during execution. Every slow case has an individual measurement below five seconds. This satisfies the loaded-host rule, rather than treating nextest's success status as timing clearance.

The subsequent `/tmp/r2-impl-win-final.log` has 934 passes and seven cases between 5.472 and 7.510 seconds. It has no separate load sample; clearance here relies on the earlier sampled package run of the relevant implementations, not an assumption about that later run's load. The intervening real-package-copy and Git-maintenance changes do not affect these measured test paths. The individual run's expected-listing command rejected `--test-threads`; its nextest execution nevertheless selected and ran all 25 named tests serially. It is usable as a timing measurement, not as a publishable evidence receipt.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F3.1: Extraction timing | Consumer extraction and identity check | verified fixed | Windows 1.075 s alone / 1.914 s package; current macOS package passes | Nothing |
| R1-F3.2: Relocated L1 timing | Verify and execute hidden-target fixture | verified fixed | Windows 1.309 s alone / under 2.4 s package; current macOS 1.230 s | Nothing |
| R1-F3.3: Relocated L2 fixture timing | Same, L2 fixture selection | verified fixed | Windows 1.130 s alone / under 2.4 s package; current macOS 1.087 s | Nothing |
| R1-F3.3a: Relocated browser fixture timing | Same, browser fixture selection | verified fixed | Windows 1.142 s alone / under 2.4 s package; current macOS 1.170 s | Nothing |
| R1-F3.4: Forwarded-feature build timing | Declared alignment, as-built model and credited compile time | verified fixed | Two declared tests preserve both independent builds and assertions: Windows 3.070 / 4.573 s and 2.693 / 3.904 s; current macOS 1.850 and 1.569 s | Nothing |
| R1-F3.5: Wrapped fixture control | Actual compiles match predicted configurations | verified fixed | Windows 4.957 s alone / 6.405 s sampled loaded package; current macOS 2.691 s | Nothing |
| R1-F3.6: Claudine differential control | Retain cleared client timing | verified fixed | Earlier native 4.718 s retained; unchanged client implementation this repair; current full client run has no slow tests | Nothing |
| R1-F3.7: Terminal differential control | Same | verified fixed | Earlier native 4.492 s retained; current client run clean | Nothing |
| R1-F3.8: Workspace differential control | Same | verified fixed | Earlier native 4.325 s retained; current client run clean | Nothing |
| R1-F3.9: Import reconciliation control | Retain tree-cache and optimized client clearance | verified fixed | Earlier native 3.660 s retained; current migration cases pass | Nothing |
| R1-F3.10: CLI control | Retain native CLI timing | verified fixed | Earlier native 49-test run clean; current combined client run clean | Nothing |
| R1-F3.11: macOS client control | Both client packages | verified fixed | Review: 560 passed, none at or above five seconds | Nothing |
| R1-F3.12: macOS repo-deps control | Full L1 package | verified fixed | Final review run: 945 passed, none at or above five seconds | Nothing |
| R1-F3.13.1: Unreadable archive path | L1, L2 and browser recipe refusals | verified fixed | Three tests replace the loop; Windows 1.27–1.95 s alone / 3.22–4.33 s package; all three selected in current package run | Nothing |
| R1-F3.13.2: Shared dependency compile | Two owner records, feature isolation and counters | verified fixed | Setup produces immutable measured records; test validates plan/sidecars before reuse; Windows 0.549 / 0.898 s; current macOS 0.387 s | Nothing |
| R1-F3.13.3: Missing nextest driver | L1, L2 and browser recipe refusals | verified fixed | Three tests retain all recipe assertions; Windows 1.016–1.620 s alone / 2.18–3.53 s package; current package selects all three | Nothing |
| R1-F3.13.4: Canonical browser recipe | Run archive without rebuild | verified fixed | Windows 3.248 / 7.342 s, sampled loaded package; hard-link tool placement preserves copy fallback | Nothing |
| R1-F3.13.5: Canonical L1 recipe | Same | verified fixed | Windows 3.744 / 7.905 s, sampled loaded package | Nothing |
| R1-F3.13.6: Canonical L2 recipe | Same | verified fixed | Windows 3.206 / 6.850 s, sampled loaded package | Nothing |
| R1-F3.13.7: Planned head versus merge revision | Refuse wrong source before compilation; produce correct head | verified fixed | Windows 4.303 / 7.511 s, sampled loaded package; assertions retained | Nothing |
| R1-F3.13.8: Failed and refused keys | Unrelated key still completes | verified fixed | Windows 3.696 / 7.043 s, sampled loaded package | Nothing |
| R1-F3.13.9: Stacked pull request | Receipt base remains target tip | verified fixed | Windows 2.864 / 5.443 s, sampled loaded package | Nothing |
| R1-F3.13.10: Advanced non-main target | Publish exact receipts | verified fixed | Windows 2.928 / 5.391 s, sampled loaded package | Nothing |
| R1-F3.13.11: Advanced target with prior proof | Reuse cells and publish exact receipts | verified fixed | Windows 2.829 / 5.898 s, sampled loaded package | Nothing |
| R1-F3.13.12: Seeded hook evidence | Hook records seeded evidence | verified fixed | Windows 3.176 / 5.926 s, sampled loaded package | Nothing |

The first review package run measured the genuine external-library control at 5.738 s. Host load immediately afterward was 12.58 / 12.67 / 11.44; the focused measurement was 4.661 s. To avoid relying on a borderline load classification, the final package run was repeated after the other Rust suites finished: that test took 4.364 s and every package test stayed below five seconds. The first run is not presented as an unconditionally passing timing gate.

### Archive classification instances

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1.1: macOS dependency reader | Absolute producer install name of shipped dylib | verified fixed | Reader matches exact `LC_ID_DYLIB` plus basename against shipped payloads before opening an external path; basename alone does not qualify | Nothing |
| R2-F1.2: Producer observation | Inventory excludes shipped dylib | verified fixed | Fresh shared and relocated manifests contain only system library identity and macOS build identity | Nothing |
| R2-F1.3: Consumer inventory and CLI | Target-hidden archive admitted | verified fixed | Shipped `target/debug/ci-build verify` exits 0 with `accepted: true`, `inventory_checked: true` for both fixtures in `target/ci-build-archive-fixture/run-3ce47b56` | Nothing |
| R2-F1.4: Canonical verify recipe | Fixed reader reached before test stage | verified fixed | `_ci_build_verify` still invokes that verifier; canonical recipe tests pass in current package run | Nothing |
| R2-F1.5: Relocated L1 regression | Verify then execute without producer target | verified fixed | Shared helper now calls `run_verify` before standalone nextest; six L1 fixture tests succeed | Nothing |
| R2-F1.6: Relocated L2 fixture regression | Same admission for L2 fixture | verified fixed | Same helper; selected and passed in package run | Nothing |
| R2-F1.7: Relocated browser fixture regression | Same admission for browser fixture | verified fixed | Same helper; selected and passed in package run | Nothing |
| R2-F1.8: Genuine external library control | Present, changed and removed library | verified fixed | Public verification accepts present and changed bytes, refuses removal; current package 4.364 s | Nothing |
| R2-F1.9: Other platforms | Linux resolved bundled paths and Windows DLL identities | verified fixed | Existing Linux resolved-path exclusion and Windows case-insensitive bundled-name exclusion remain unchanged; inspected contracts, no new native run claimed | Nothing |

## Unblocked Findings

### R3-F1 (low): Release documentation still describes superseded workflows

**Authority: spec.** The `release-pr-approval` ruling requires: “Nothing is published until the author accepts it”; the acceptance section requires opening a draft Release PR after all four environments pass. The repository's drift-maintenance instructions also require current topic pages and skills to match implemented behavior. Several release instructions still describe the superseded direct-publication path, even though nearby sections correctly describe the draft and acceptance flow.

A developer following the release setup and overview pages is told the App opens no pull request and that versions arrive through ordinary pull requests. The actual workflow calculates and opens a draft, then validates its accepted commit before publication. This is documentation drift, not a missing approval check in the implementation.

| Site | Incorrect current statement | Verified behavior / smallest correction |
| --- | --- | --- |
| [Rust DevOps release contract](../../.claude/skills/rust-devops/ci-cd.md#release-contract), item 1 | “Nothing opens a release proposal any more”; versions and changelogs arrive through ordinary PRs; describes the earlier request/reconcile/publish sequence | Replace that sequence with `admit`, draft calculation/readiness, `propose`, and accepted-commit publication; retain bootstrap's distinct exception. Item 4 already documents the correct approval path. |
| [CI/CD Release Strategy](../../docs/topics/ci-cd.md#release-strategy) | “Nothing opens a release proposal”; ordinary version-changing PRs drive publication; four-environment release evidence gate is described as planned | Describe the implemented draft approval and four-environment readiness flow, distinguishing any pending production activation from implemented enforcement. |
| [Release App setup](../../docs/releases.md#create-and-install-the-app), permission explanation and following configuration guidance | Pull-request write permission is explained only as linking release notes; later says “it opens no pull request” | Explain that the App creates and maintains the draft Release PR. Preserve only setup advice that remains true for an App installation token. |
| [Integration release workflow summary](../../docs/topics/ci-cd.md#build-integrationsyml--on-release-published) | Says release-plz uses `GITHUB_TOKEN`, so it cannot trigger integration builds, and integration archives check out the default branch rather than the release tag | The release job supplies an App token, and `build-integrations.yml` checks out `needs.select.outputs.commit`, the selected tag's commit. Update this neighboring release summary while removing the stale strategy claims. |

Verified against `.github/workflows/release-publication.yml` (draft calculation, `propose`, App token and publish/recover conditions), `scripts/ci/release_path.py` (draft creation, maintenance and accepted-commit admission), and `.github/workflows/build-integrations.yml` (selected commit checkout and equality assertion). The current `docs/releases.md` release walkthrough and `evidence-client/docs/release.md` approval explanation are clean controls; they already describe the intended behavior.

**Recommended repair:** correct these passages and link summaries to the detailed release guide. No behavior change, new parser, new test matrix, or author ruling is needed. Keep the existing bootstrap exception and distinguish draft pull requests from draft GitHub Releases, which publication correctly refuses.

## Blocked Findings

None.

## Recurrence

None. R3-F1 is a documentation consistency finding, distinct from missing migration history, incomplete retention discovery, execution budgets and runtime dependency classification. Both previously open findings close; no new sibling of either is carried forward.

## Spec coverage and verification level

Reviewed the spec and revised plan, historical implementation record, both reviews and repair ledgers. Followed the current storage, inbox, promotion, retention, authority, migration, release and retirement paths, with execution focused on their public tests and workflow companions. Previously accepted rollout sequencing remains unchanged; no production publication or destructive operator command was run.

| Requirement | Appropriate / present verification | Assessment |
| --- | --- | --- |
| Host submission, inbox trust, early reuse, acknowledgment and retry | L1 public API/CLI tests with Git and forge fixtures | Current client suite passes; source binds actor, ref, head and proof before reuse |
| Duplicate/conflicting writes, concurrent appends, pointer ancestry | L1 fake-store tests with injected failures and ordering | Current client suite passes; immutable attempt revisions and conditional index writes retained |
| Promotion, missing four-environment work, anchors and known failures | L1 public promotion/anchor tests plus planner and workflow contracts | Current client, repo-deps and test-toolkit suites pass |
| Retention grace, unresolved failures, release pins and cleanup races | L1 public retention tests and workflow-body execution | Current suites pass; complete closed-PR discovery retained |
| Author-approved Release PR, accepted-commit guard, exact pins and recovery | L1 release API tests and protected workflow contracts | Implementation tests pass; R3-F1 concerns contradictory instructions |
| Shared authority, absent credentials and offline behavior | L1 canonical-main/cache/CLI fixtures | Current client suite passes; invalid live authority does not fall back to notes |
| Import, missing proof, reconciliation and rollback | L1 public import/evaluation tests and Python cutover companions | Current suites pass; R1-F1 stays fixed |
| Exact retirement and protected inventory admission | L1 Cloudflare-fake and orchestration tests | Current suites pass; live inventory and deletion remain the agreed rollout operation |
| Archive admission and execution without producer target | L1 actual archive, public verifier and standalone nextest | R2-F1 fixed; genuine missing-library refusal preserved |
| L1 duration budget | Full package and individual measurements | Previous Windows failures cleared with measured load; final macOS runs have zero slow cases |
| Actual R2 conditional-write semantics | Opt-in real-resource test and protected acceptance operation | Remains the previously accepted rollout verification, not claimed proven by an S3 fake |

There is no terminal rendering or keyboard-input requirement here. The tests selecting L2/browser content inside the synthetic archive exercise archive plumbing at L1; they are not presented as emulator or browser evidence. `just check-tier-coverage repo-deps` reports zero stranded tests. The split tests compile through the existing `ci-build` and `feature-attribution` targets and are selected by L1; their setup filters include the new names.

The pre-existing opt-in `slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout` is not part of the feature's required L1 proof. Its cold-build timeout remains explicitly recorded in the repair log and is not claimed as passing here. No test was moved into that tier to clear R1-F3. The required relocated synthetic archive checks execute and pass, including the verifier boundary previously missing.

### Input robustness

Default behavior remains located refusal without reuse or publication for invalid documents. Historical missing proof is the explicit exception: retain failure metadata and an unavailable attachment, but never accept an unproved pass. Absence defaults apply only where the existing format contract defines them.

This repair adds no configuration loader or field validator: the new Mach-O install-name reader classifies executable payloads, not configuration. Rechecked the strict JSON loader/shared validators, retaining receipt adapter, migration journal invariant, scope reader and retirement inventory parser. Searched load-bearing readers for `serde(default)`, `Option`, `filter_map`, `unwrap_or_default()` and `.ok()`. Defaults in the receipt adapter follow validation; optional cache/revision lookup failure conservatively prevents reuse. No new permissive-default defect was established.

The executed client suite includes public-result controls for absent/null/wrong-type/empty fields, mixed and all-invalid collection elements, and document-level duplicate keys, trailing content, malformed encoding and bounds. Missing-report migration tests retain version-1/version-3 controls and mixed version-2 outcomes. The archive repair's relevant matrix is bundled absolute install name versus genuinely external library, present/changed/removed, followed through producer inventory, consumer admission and execution; those instances are enumerated above.

### Commands and results

- `cd evidence-client && just test`: final run 560 passed, one opt-in live case excluded, none at or above five seconds; nextest 7.605 s. `/tmp/r3-review-client-final.log`.
- `just _test repo-deps`: final run 945 passed, one excluded case, none at or above five seconds; nextest 20.824 s. `/tmp/r3-review-repo-deps-final.log`. Initial 5.738 s external-library case and its clearance are documented above.
- `just _test test-toolkit`: 586 passed, four excluded cases, none at or above five seconds; nextest 23.568 s. `/tmp/r3-review-toolkit.log`.
- `cd scripts/ci && python3 -m unittest test_evidence_retirement test_evidence_cutover test_evidence_client`: 32 passed in 1.868 s. `/tmp/r3-review-python-final.log`.
- Shipped `ci-build verify` on fresh shared and target-hidden fixtures: both exit 0 and report accepted, inventory checked, with no workspace dylib in external-library inventory.
- `just check-tier-coverage repo-deps`: zero stranded tests. `git diff --check`: clean before writing this review.
- Read retained native Windows package, individual and load logs; no new remote dispatch or full-workspace run.

One initial client invocation overlapped a test-toolkit run that removed the shared nextest report, so its slow-test recorder failed after 560 assertion passes. The client was rerun alone; only the final clean recording is used above. An initial Python command included a nonexistent `test_release_path` module; the three real companion modules were rerun successfully. Neither command mistake is attributed to the implementation.

## Implementation record corrections

No additional verified-false behavioral statement in the two implementation records required correction. Their historical partial timing result remains historical; the second ledger records its later repair. The final unsampled Windows run is not treated as independent load evidence. Incorrect statements in current release documentation are inventoried as R3-F1 rather than edited as implementation-record corrections.
