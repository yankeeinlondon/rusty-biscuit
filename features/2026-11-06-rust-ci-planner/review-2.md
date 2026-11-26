---
$schema: feature-review.yaml
ready: false
findings:
  - 'R2-F1 (medium): Hidden local policy edits still enter the hook committed selection'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-26T06:02:38-08:00'
spec: 2026-11-06-rust-ci-planner/spec.md
implemented: true
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/log.md
implemented_by: claude/opus
description: 'A **feature** review of `2026-11-06-rust-ci-planner/spec.md`'
feature: 2026-11-06-rust-ci-planner/review-2.md
previous: 2026-11-06-rust-ci-planner/review-1.md
next: 2026-11-06-rust-ci-planner/review-3.md
---

# Review 2

The feature is not production ready. Four previous findings are verified fixed. R1-F2's original CLI failures are repaired, but its committed-input boundary remains incomplete in the push hook. The newly found sibling is inventoried once as R2-F1 below; it is the remaining portion of R1-F2, not a second independent repair.

No finding requires an author decision. The review preserves the spec's release targets, R2 publication design, staged deployment, and dedicated rollback decision. Review 1 has no pending Human rulings section. Its informational local-preview event change is consistent with the bound context and needs no renewed approval.

## Previous Finding Verification

The required instances include the repair ledger's child rows, including sites recorded there as clean. “Clean” below means the stated invariant or exercised input protects that site; it does not mean every possible input was tested.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Duplicate plan identities reach runnable output | R1-F1.1–R1-F1.6: cells, packages, environments, areas, build owners, rows. Ledger additions R1-F1.7–R1-F1.10: other environment lists, package-name lists, existing unique collections, repeatable descriptors and derived lists. | verified fixed | Read the shared validator and its consumers. Ran `duplicate_plan_identities_are_refused`, `producing_and_proven_environments_are_refused_when_repeated`, selection validation, and CLI wiring in the complete package suites. Independently mutated the frozen darkmatter plan: control project/apply succeeded; duplicate cells, packages, environments, areas, and build owners each failed with empty stdout. Existing row/build guards remain; reporting and reference validators enforce their own uniqueness. Descriptors are not cell identities, and apply/project rebuild derived outcome lists. | None. |
| R1-F2 — Dirty selections share committed-tree lookup keys | R1-F2.1–R1-F2.5: CLI context, selection, claim, candidate admission, policy framing. R1-F2.6–R1-F2.8: hook, hosted checkout, explicit preview API. R1-F2.9–R1-F2.13: hook recheck, select-only callers, hosted fixture, hidden index flags, converted line endings. | partially fixed | The CLI now derives departure before context/admission and rechecks before claim output. Complete planner suite ran the real-Git checkout controls, edited manifests/tests/recipes, untracked inputs, staged addition/deletion, differing head, hidden flags, CRLF, preview resolution and claim refusal. Hook ordinary-edit and edit-during-planning tests passed in repo-deps. Hosted fixture and select-only callers were inspected. A separate real-binary probe found that the hook's status-only guard still overlooks both hidden flags; details below. | R2-F1: the newly found hook sibling of the hidden-index case. Original CLI failures are fixed; the hook's “clean” ledger classification was too broad. |
| R1-F3 — Local plan previews bypass verification binding | R1-F3.1–R1-F3.7: local preview, transplant, hosted scope, hook, withheld credit, notes, supplied plan. R1-F3.8–R1-F3.13: seed, verifier subcommand, unused projection, blocker probe, bootstrap, cross-check/release. | verified fixed | Read the real recipe and receiver binding. Ran `PlanPreviewEvidenceTests`, `VerifyTests`, and planner binding/wiring tests. Valid decisions reuse; another head/digest, wrong scope/policy or incomplete/reordered decisions are refused. The recipe overlays once and keeps its pristine selection on failure. Seed checks request binding before accepting projections. Notes-only paths remain authority guarded; blockers add work; supplied execution plans and callers obtaining no new acceptance do not cross this boundary. | None. |
| R1-F4 — The rollback restores retired scope-note selection | R1-F4.1–R1-F4.5: fetch, adoption, publisher, qualification, forward exclusion. R1-F4.6–R1-F4.13: removed hook receipt sites, unused helpers, other callers/workflows, inventory comment, package isolation, docs. R1-F4.14–R1-F4.18: patch freshness, stray file, rehearsal/inventory, external assertions, remaining docs. | verified fixed | Independently applied `rollback.patch` to the exported cutover in a temporary Git index: exactly `e4abc4155fbab8195a6ce29242b222ac4ec40b9f`. Applying `rollback-hunks.patch` to bootstrap produced the same tree. Inspected the resulting workflow and hook: no receipt adoption/publication; fetch remains notes-only with the scope exclusion; R2 verification remains. Read the historical-receipt positive/negative rehearsal tests and the repaired doc hunks. Checked inventories and export restrictions. Retired helper implementations have no production callers; package sources are unchanged by rollback hunks. | None. The full deployment rehearsal was not repeated; the repair's recorded 38 checks are supplementary evidence, not a substitute for inspecting the exported state. |
| R1-F5 — Three L1 tests still compile the planner inside their deadlines | R1-F5.1–R1-F5.6: three consumer tests, warm control, setup, launcher smoke. R1-F5.7–R1-F5.12: subprocesses, other compile fixtures, hook stub, toolkit, Rust suites, Python setup. | verified fixed | Read the Nextest filter, setup recipe, and all three mandatory prebuilt checks. Canonical repo-deps run executed `build-ci-planner` before tests. Consumer timings: 0.238 s, 0.226 s, 0.152 s. Setup now owns cold compilation; the tests cannot fall back to a launcher build when its variable is absent. Launcher smoke passed separately. Other Cargo calls are metadata or explicit compilation fixtures; hook fixture uses its stub. Python setup builds are outside individual Nextest tests. | None. No additional cold build was needed to verify that compilation moved outside the measured bodies. |

## Unblocked Findings

### R2-F1 (medium): Hidden local policy edits still enter the hook committed selection

**Authority — spec:** publication inputs must be derived “from the committed tree”; “Dirty-tree previews may be useful locally but cannot publish reusable committed-tree plans.” The preserved constraints contract applies bans to work the committed selection actually owes. This is the remaining hook sibling of R1-F2, whose CLI repair already recognizes hidden index entries.

**Defect class:** a status-only cleanliness check is used as proof that filesystem planning inputs equal the committed snapshot, even when index flags explicitly tell status to skip those files.

The repo-deps push hook's [checkout guard](../../scripts/ci-push/review.rs#L314) calls [Repository::is_dirty](../../scripts/ci-push/git.rs#L264), which reads ordinary status through sniff. It does not use ci-planner's stronger [checkout_departure](../../ci-planner/lib/src/adapter/checkout.rs#L42), which checks `ASSUME_VALID` and present `SKIP_WORKTREE` entries before status. Consequently, a developer's locally customized policy file can be read as committed policy when they use either flag to keep that customization out of status.

**Reproduction:** reuse repo-deps' existing `an_unstaged_policy_edit_never_reaches_the_committed_plan` fixture. Its committed environment table schedules only the host environment. Before writing the same local edit that adds another environment, mark `.github/ci/environments.json` with either `git update-index --assume-unchanged` or `git update-index --skip-worktree`. Retain the fixture's execution ban on the added environment. Run the shipped `ci-push` binary in `scope-only` mode through the fixture's normal `push_feature` method.

The ordinary edited-file control passes and plans the committed table in a temporary tree. With either hidden flag, the hook instead plans in the checkout, schedules the extra `wsl2-ubuntu/L1` cell on this macOS host, and exits 1 because of the ban. The pushed commit does not schedule that cell. Both cases reproduced in a temporary test using the existing real-binary fixture (2.018 s combined); the temporary source addition was then removed byte for byte. The probe used only local fixture repositories and contacted no service.

The demonstrated wrong result is an unnecessary push refusal. Following that same value also shows the submission risk: the hook's context constructor sets `worktree_preview: false`, and its final selection-drafting guard repeats the same status-only check. In an eligible R2 context without the conflicting ban, those checks do not establish committed inputs. This latter path is established by code inspection, not a claim that the local anonymous fixture actually published a selection.

| Child ID | Site | Shape tested or invariant checked | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Hook initial status and tree selection (`review_push`, `review_update`, `checkout_departure`) | Existing edited environment-table fixture; each hidden flag; ordinary-edit control | Both hidden cases select the checkout and wrongly refuse the push; ordinary edit materializes and passes | Hidden inputs must also use the committed snapshot |
| R2-F1.2 | Hook context construction and constraint decision (`prepare`, `check_constraints`) | Selection from R2-F1.1 | Context hard-codes `worktree_preview: false`; constraint decision reads the locally added cell and blocks | Context and constraint scope describe committed policy |
| R2-F1.3 | Hook `draft_selection` | Same hidden checkout after selection | Final check delegates to the same status-only guard; no hidden-entry check before `selection_claim` | A hidden mutable input cannot become a committed selection submission |
| R2-F1.4 | Hook validation eligibility (`evidence.rs` checkout checks) | Gates executed in place with hidden input; code-path inspection | Initial/final dirty checks use the same status API; private-tree protection is bypassed when the initial check misses the hidden entry | When hidden inputs exist, run against the committed tree or withhold proof for the mutable checkout |
| R2-F1.5 | Planner CLI context/resolve and claim recheck | Both index flags, present paths; absent sparse path; public checkout tests | Clean: stronger shared guard rejects present hidden inputs, tolerates absent sparse paths, disables claim/admission, rechecks before output | Preserve this bounded behavior |
| R2-F1.6 | Hosted resolve | Clean admitted checkout; same CLI guard | Clean by guard invariant: a hidden present path would make resolve unpublishable rather than produce a committed claim | Preserve |
| R2-F1.7 | Local preview, seed, release and cutover select-only adapters | No reusable selection claim produced | Clean for this publication class: these do not publish a context/selection lookup; preview's bound application remains separate | Preserve |

**Smallest repair:** make the hook's committed-tree selection and final claim check use the planner's existing hidden-entry-aware guard through its host/session seam. Materialize the committed tree when it reports departure, preserving the hook's established behavior. Apply the same protection to validation eligibility when gates would otherwise run in the checkout. Reuse the existing implementation rather than adding another index parser. Add one real-binary case per flag beside the existing ordinary-edit control, and cover the final drafting check with the same departure result. Regenerate the exported deployment patches after the repair; do not change their coordinated transport contract.

The flags are unusual local configuration, so this finding is medium. A broad new protection framework or a matrix over every policy field is unnecessary: one shared guard decides whether any hidden path invalidates the committed-input claim.

## Blocked Findings

None.

## Recurrence

R2-F1 repeats the committed-input class of **review-1.md, R1-F2 — Dirty selections share committed-tree lookup keys**. It is a sibling the repair sweep missed, rather than a regression introduced by the repair. The CLI's hidden-entry protection is correct. The same sweep should also have checked the hook's initial status, committed-tree choice, context construction, final selection drafting, and validation eligibility, because all rely on the claim that checkout files equal the commit. They are enumerated above, with the clean CLI and hosted sites retained as controls.

The earlier hook edit-during-planning repair is effective for edits ordinary status can see. It should be retained and supplied with the stronger existing departure decision. This review does not ask for a stronger general concurrency guarantee or a new persisted format.

## Verification and acceptance coverage

These requirements need Level 1 verification: they concern deterministic planning, files, Git state, process adapters, JSON, and store decisions. No terminal interaction or keyboard behavior is specified, so Level 2 or Level 3 would not strengthen the relevant assertions.

| Requirement | Strongest verification inspected or run | Result |
| --- | --- | --- |
| Preserved scheduling, ownership, dependencies, archive-only producers, nested areas, rename/deletion, narrowed readers, release and post-merge policy | Planner decision tests and frozen reference replay in canonical L1 suite | Pass |
| Invalid plans refused before dispatch | Public validator tests plus independent project/apply duplicate mutations | Pass |
| Committed context, publication eligibility, candidate admission | Public real-Git checkout tests, CLI wiring, hook tests and extra hidden-input probe | Hook sibling remains: R2-F1 |
| Fresh bound decisions, failure fallback, no reselection | Planner binding and toolchain-disabled CLI tests; real local recipe with fake evidence client | Pass |
| Publication trust, selection-only submissions, conflicts and retries | Evidence-client public publication/inbox/transport tests with local fakes | Pass |
| Retention citations, new references, partial deletion/retry | Evidence-client retention-plan tests with local fake store | Pass |
| Bootstrap/cutover and dedicated rollback | Patch reconstruction, resulting source inspection, historical-receipt rehearsal tests inspected | Dedicated rollback verified; live deployment remains staged |
| Live test placement and speed | Declared targets/modules, canonical runs and tier audits | No stranded tests; no tests at or above five seconds in these runs |

| Command/check | Result |
| --- | --- |
| `just test` in `ci-planner/` | 759 passed, zero skipped; none at or above 5 s |
| `just test` in `evidence-client/` | 1,269 passed, two skipped; none at or above 5 s |
| `just test repo-deps` | 1,166 passed, one skipped; none at or above 5 s |
| `python3 -m unittest test_ci_local.PlanPreviewEvidenceTests test_evidence_client.VerifyTests test_ci_planner_launcher` | 24 passed, 17.462 s total |
| `just check-tier-coverage ci-planner` and `evidence-client` | No stranded tests |
| Frozen-plan project/apply controls and duplicate mutations | Control accepted; all tested duplicates refused with empty stdout |
| Temporary real-binary hidden-input probe | Both flags reproduced the wrong push refusal, 2.018 s combined; probe source restored |
| Temporary-index rollback reconstruction | Both exported routes produce the advertised rollback tree |

No formatter, commit, push to an external repository, deployment, or terminal/browser window was used. Cross-OS results remain CI's responsibility and were not added as a readiness condition. The review did not repeat the full deployment rehearsal or claim live bucket/release acceptance.

## Input robustness matrix

Default for the new transport/configuration readers: invalid shape produces a located error before a selection, dispatch, or publication result is accepted. Shared validators are tested once through their public results; CLI tests establish wiring rather than respawning for every field.

| Loader or shared validator | Coverage inspected and executed | Defined exceptions |
| --- | --- | --- |
| Strict JSON loader | Duplicate keys, malformed/trailing content, wrong document type and unsupported versions through transport and adapter APIs | Adapter snapshots have a larger bounded read ceiling than a single plan |
| Planning context, claim, envelope, conflict, compatibility and lookup snapshot | Required/nullable fields; absent, null, wrong scalar/collection types, mixed/invalid elements, empty values, nested versions and consistency checks in `plan_transport` and adapter tests | Nullable proof values and missing selection bytes are explicit states |
| Serialized evidence decisions | Located field/type failures, decision order/completeness, repository/head/tree/scope/policy/selection binding through bound apply and CLI wiring | Aggregate accepted lists do not authorize planner reuse; per-cell decisions do |
| Environment policy and package CI metadata | Public policy tests distinguish defaults from invalid/null leaves, list element errors, empty lists, event/build/native/tool contracts and metadata input paths | Absent/null/empty environment `events` intentionally use the documented default; absent package policy has declared defaults |
| TOML baseline/release configuration | Invalid/trailing syntax, duplicate/redefined keys, dates, governance, candidate eligibility | Missing or zero-byte skip baseline is explicitly empty policy |
| Resolved plans and compatibility request inputs | Public field/version/environment/build/row tests, duplicate identity sweep and command wiring | Existing compatibility shapes remain supported; R2 production reuse goes through bound decisions |

The source scan included `serde(default)`, `Option`, `filter_map`, `unwrap_or_default`, and `.ok()` in reader/decision code. Reviewed projections operate after validation or implement declared compatibility/default behavior. No additional realistic malformed-input defect was established. R2-F1 concerns filesystem identity rather than a serialized field shape, and its full decision-site sweep is above.

## Implementation-record corrections

Corrected the repair log's claim that all five parent findings were fully closed, its hook “clean” classification, and its unqualified final-recheck statement. The dated note records the actual hidden-index reproduction and distinguishes the repaired CLI from the status-only hook. These factual corrections are not separate findings or author-review items. The spec body is unchanged; only `review_iterations` is updated.
