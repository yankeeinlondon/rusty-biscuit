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
created: 2026-11-21T06:56:30-08:00
spec: 2026-11-13-r2-evidence/spec.md
implemented: false
description: A **feature** review of `2026-11-13-r2-evidence/spec.md`
feature: 2026-11-13-r2-evidence/review-4.md
previous: 2026-11-13-r2-evidence/review-3.md
---

# Review 4: R2 evidence

The implementation is **production ready under the review criteria**. R3-F1 is
verified fixed in every required instance. No new findings, remaining defects,
or author decisions were identified.

This closes the implementation review, not production activation. The revised
plan explicitly places provisioning receipts, bootstrap publication, the client
pin, live R2 acceptance, authority cutover, and exact resource deletion after
review. That accepted sequence remains unchanged. No production workflow,
publication, credential change, or deletion was performed.

## Previous Finding Verification

Read all three earlier reviews and the repair's `### Finding Ledger` before
reviewing new work. None of the earlier reviews contains human rulings. No
finding was blocked or needed a changed prerequisite. The latest repair changes
documentation only; the earlier code repairs retain their verified status.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1: Release documentation still describes superseded workflows | R3-F1.1–.6; detailed below | verified fixed | Independently compared all four repaired passages, the sibling search and both control guides with the implemented release workflow | Nothing |
| R1-F1: Import drops failure history when a version-2 report is missing | R1-F1.1–.10; already closed in review 2 | verified fixed | Rechecked retaining versus strict adaptation, import dispatch and journal contract; current client run executes missing-pass, missing-failure, mixed-receipt, readable-identity and version-1/version-3 controls; 32 Python companion tests also pass | Nothing |
| R1-F2: Maintenance misses closed pull requests outside its discovery window | R1-F2.1–.8; already closed in review 2 | verified fixed | Workflow still uses complete `gh api --paginate` discovery without a date cutoff and accumulates certification failures; current workflow-body and public retention tests pass | Nothing |
| R1-F3: Recorded Windows L1 timing failures | Original controls, R1-F3.3a, R1-F3.4 and R1-F3.13.1–.12; closed in review 3 | verified fixed | Retained review-3 child verification; rechecked native package, individual and contemporaneous load logs, including both split feature tests; current client run has no slow tests | Nothing; the earlier partial repair was closed by review 3 |
| R2-F1: macOS archive verification requires a bundled library at the producer path | R2-F1.1–.9; closed in review 3 | verified fixed | Retained review-3 public-command and per-instance execution evidence; rechecked `scripts/ci-build-runtime.rs`: exact shipped install-name matching precedes external-library lookup, while genuine external dependencies still require inspection | Nothing |

### R3-F1 required instances

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1.1: Rust DevOps release contract | Release sequence and bootstrap exception | verified fixed | `.claude/skills/rust-devops/ci-cd.md`, Release contract item 1, now describes `admit`, draft calculation, `propose`, accepted-commit publication and recovery; matches `.github/workflows/release-publication.yml`; bootstrap remains distinct | Nothing |
| R3-F1.2: CI/CD Release Strategy | Draft approval, four-environment readiness and activation | verified fixed | `docs/topics/ci-cd.md`, Release Strategy, describes propose/publish/recover and distinguishes implemented enforcement from activation under `r2`; current workflow applies that authority guard | Nothing |
| R3-F1.3: Release App setup | Pull-request permission and actual PR creation | verified fixed | `docs/releases.md`, Create and install the App and following setup guidance, explains draft creation/maintenance and the `release-plz-*` branch; checked `GitHubForge.open_draft`, `_command_propose` and the App-token step | Nothing |
| R3-F1.4: Integration workflow summary | Token and source revision | verified fixed | `docs/topics/ci-cd.md`, Build UC Integrations summary, now names the App token and exact selected tag commit; `.github/workflows/build-integrations.yml` checks out that commit and asserts equality | Nothing |
| R3-F1.5: Sibling sweep | Other current guides and skills asserting the removed release path | verified fixed | Repeated search across `docs/`, `.claude/skills/`, `evidence-client/docs/`, the client README, CI README and `CLAUDE.md` for the obsolete no-proposal/no-PR claims and command spellings; no matches. Ordinary code PRs in the release walkthrough are correctly distinct from the generated Release PR | Nothing |
| R3-F1.6: Clean controls | Detailed release walkthrough and client release guide | verified fixed | `docs/releases.md` and `evidence-client/docs/release.md` retain the H-to-A flow: test H, obtain author acceptance at A, guard the comparison, pin evidence and publish at A | Nothing |

The draft implementation preserves an existing proposal and author edits at the
same tested commit. It closes verified stale proposals before deciding whether
the newer commit is ready. The accepted-commit path runs the guard and evidence
authorization; the revised prose does not create a second testing path.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

None. No new sibling or regression was identified. R3-F1 is a complete repair;
the earlier timing finding remains closed rather than becoming a new finding.

## Spec coverage and verification level

Reviewed the specification, revised delivery plan, implementation record and
repair ledgers. Rechecked the release boundary against the workflow and Python
orchestration, and the relevant Rust validation, readiness, authorization,
migration and archive classification paths. Current execution targets the
client and workflow companions; unchanged repo-deps code retains review 3's
full-package and public archive-verifier evidence.

| User-facing requirement | Appropriate verification and evidence | Assessment |
| --- | --- | --- |
| Submit host proof, verify inbox eligibility, reuse before acknowledgment, retry partial ingestion | L1 public client/CLI tests with Git and forge fixtures | Current client suite passes |
| Preserve concurrent appends, conflicts and ancestry; refuse missing proof | L1 object-store fakes with injected failures and controlled interleaving | Current append, qualification and generation tests pass |
| Promote merged PR proof, schedule missing work, certify each environment independently | L1 public promotion/anchor tests and workflow contracts | Current client and workflow suites pass; no scheduling change in this repair |
| Retain unresolved failures and release pins, respect grace periods and cleanup races | L1 public retention tests and execution of the maintenance workflow body | Current suites pass, including complete closed-PR discovery |
| Require four-environment release proof, author acceptance, exact pins and partial-publication recovery | L1 public release tests, Python orchestration through contract tests, workflow source contracts | Current suites pass; repaired documentation matches the enforced flow |
| Agree on authority with or without bucket credentials and fail conservatively offline | L1 public authority/cache/CLI tests | Current suite passes; invalid authority cannot restore notes |
| Import missing proof without losing failure history; reconcile and export for rollback | L1 public migration tests plus Python cutover companions | Current suites pass |
| Validate exact retirement inventory and preserve unrelated resources | L1 Cloudflare fixtures and Python retirement companions | Current suites pass; live deletion remains the accepted rollout step |
| Admit and execute relocated test archives without the producer target | Review-3 L1 real archive, public verifier and standalone nextest evidence; current source inspection | Earlier correctness repair retained |
| Verify actual R2 create-only and stale-ETag behavior | Opt-in real-resource test and protected acceptance dispatch | Remains the accepted post-review rollout check; not claimed proven by a fake |

No terminal rendering or keyboard-input requirement needs L2/L3 here. Selecting
L2/browser fixture contents inside an archive tests archive plumbing at L1;
it is not evidence of a terminal emulator or browser's behavior. This repair
adds or renames no tests. Existing client modules are declared by the L1 target;
the opt-in live test remains excluded from ordinary L1 intentionally.

### Input robustness

Default invalid-input behavior is located refusal with no reuse or publication.
The explicit historical-import exception retains unavailable attachments and
failure metadata without making an unproved pass reusable. An empty release
candidate list means nothing to release; required environment coverage cannot
be established by an empty required-cell set.

The latest repair changes no parser or loader. Rechecked the strict JSON loader
and shared document validators, migration adapter boundary and configuration
entry point. Repeated the search for `serde(default)`, `Option`, `filter_map`,
`unwrap_or_default()` and `.ok()` in the relevant readers. The inspected
fallbacks follow validation or conservatively refuse proof; no realistic
permissive-input defect was established.

The executed client suite exercises public results for absent, null,
wrong-type, mixed/all-invalid collection elements and empty fields, together
with duplicate keys, trailing content, invalid encoding and resource bounds.
CLI tests verify surfaced locations and refusal before storage/publication.
No redundant field-by-format matrix was added for this documentation repair.

### Executed checks and timing

- `cd evidence-client && just test`: **560 passed**, one opt-in test excluded,
  nextest 10.606 seconds; no test reached five seconds.
- `just _test test-toolkit`: final run **586 passed**, four excluded, nextest
  23.133 seconds; no test reached five seconds. Full output is retained at
  `/tmp/r4-toolkit-verification.log`.
- `cd scripts/ci && python3 -m unittest test_evidence_retirement test_evidence_cutover test_evidence_client`:
  **32 passed**, 2.224 seconds total.

The first toolkit run had five release-path tests above five seconds:
`release_path_commands_write_step_outputs_and_locate_errors` (5.931),
`release_path_bootstraps_the_client_once_without_the_evidence_client` (7.717),
`release_path_publishes_each_package_once_from_a_fresh_clone` (7.075),
`release_path_recovers_a_missing_release_and_keeps_a_failing_status` (7.363),
and `release_path_refuses_inconsistent_remote_state_before_mutation` (8.519).
That run is not counted as passing the timing gate. A complete package rerun
after the client suite finished measured those same tests at 2.617, 2.743,
2.432, 2.959 and 3.308 seconds respectively, with every package test below
five seconds. This supplies a passing package measurement without assuming a
loaded-host exemption or dropping assertions.

## Implementation record correction

Updated the implementation record's closure sentence that still described the
Windows timing gate as failing after its repair had been verified. Added a
dated note with the raw native logs used to verify the corrected state. The
historical failed measurements remain intact. This is a record correction,
not a finding or an item for author review.
