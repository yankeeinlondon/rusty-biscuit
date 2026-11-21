---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Import drops failure history when a version-2 report is missing'
  - 'R1-F2 (high): Maintenance permanently misses closed pull requests outside its discovery window'
  - 'R1-F3 (high): Recorded Windows L1 timing failures remain unresolved'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-21T03:59:37-08:00
spec: 2026-11-13-r2-evidence/spec.md
implemented: false
description: A **feature** review of `2026-11-13-r2-evidence/spec.md`
feature: 2026-11-13-r2-evidence/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/log.md
implemented_by: claude/opus
next: 2026-11-13-r2-evidence/review-2.md
---

# Review 1

The implementation is not production ready. Three findings need repair; none needs a new author decision. This is the first review, so there are no previous findings to resolve or classify as recurrences.

The review treats the revised seven-phase plan as the delivery contract. That plan explicitly places live setup, bootstrap, activation, and resource deletion after review. Their missing production receipts are therefore not findings. The staged cleanup patches preserve the bootstrap sequence and must remain staged until their prerequisites pass.

## Findings

### R1-F1 (high): Import drops failure history when a version-2 report is missing

**Authority: spec.** “Cutover from Git notes,” step 3 requires: “A missing report cannot prove a pass, but its failure metadata remains.” A valid version-2 receipt with a complete failing cell and an expired local report is a realistic migration input. The importer currently records a whole-receipt `unavailable` entry but writes no cell evidence. Its journal still becomes `reconciled`.

**Defect class:** an unavailable attachment discards the containing evidence rather than retaining the failure independently of its proof bytes.

In the evidence-client package, [the receipt import branch](../../evidence-client/lib/src/migration/import.rs#L778) uses the all-or-nothing [receipt adapter](../../evidence-client/lib/src/contracts/adapter.rs#L187). The adapter requires every completed cell's report. On failure, import settles the entire receipt without a write. [Journal settlement](../../evidence-client/lib/src/migration/import.rs#L194) checks only the writes that were planned, so this loss does not prevent a reconciled result. The journal's note identifier and diagnostic do not preserve the individual cell's outcome for R2 qualification or failure history.

**Reproduction.** Temporarily extended the existing `lib/tests/l1/migration.rs` fixture with `review_missing_report_receipt_matrix`, using the public `migration::import_notes` and `recording::read_record` APIs. For each format and outcome, wrote the fixture's report and note, then deleted only the report for the missing-report case. Ran `just test review_missing_report_receipt_matrix --success-output immediate`; all eight observations below were confirmed in 1.128 seconds. A second temporary test, `review_missing_report_mixed_receipts`, confirmed both mixed-receipt variants in 0.219 seconds: removing either the passing cell's report or the failing cell's report drops both cells. Removed both temporary tests and restored the original source bytes afterward.

| Instance | Site / input | Report present: observed control | Report absent: observed | Expected with report absent |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Version-2 import, failing cell | Cell imported | No cell; journal reconciled | Failure metadata retained and visible |
| R1-F1.2 | Version-2 import, passing cell | Cell imported | No cell; journal reconciled | No qualifying pass; dropping an unproved pass alone is conservative |
| R1-F1.3 | Version-3 import, failing cell | Cell imported | Cell retained with unavailable proof | Clean: failure remains visible |
| R1-F1.4 | Version-3 import, passing cell | Cell imported | Cell retained with unavailable proof | Clean: cannot qualify as a pass |
| R1-F1.5 | Shared version-2 adapter and mixed receipts | All readable cells adapt | Any unreadable completed report returns an error for the whole receipt | Import must not lose readable sibling cells or failing-cell metadata; both mixed-receipt variants reproduced through the public API |
| R1-F1.6 | Import journal settlement and protected import admission | Completed writes reconcile | Zero planned cell writes also reconcile | Do not classify lost required failure history as successfully migrated; `evidence_cutover.py` currently admits import by this reconciled state |
| R1-F1.7 | Version-1 legacy import | Preserves original receipt bytes | Does not use this report adapter | Clean for this class: pass-only exact-tree historical format; tested by `import_writes_a_version_1_receipt_unchanged_as_an_exact_tree_legacy_record` |
| R1-F1.8 | Version-3 verification after import | Pass can qualify with bytes | Failure is rejected; pass cannot qualify | Clean: existing `import_journals_missing_report_bytes_as_unavailable_and_keeps_failure_history` exercises the public evaluation result |

The implementation log explicitly identifies the version-2 omission as a departure. It remains a contract defect, not a question for the author. The existing missing-report test covers only version 3 and therefore does not protect the version-2 branch.

**Recommended repair:** give migration a partial receipt adaptation path that preserves cell outcomes when reports are unavailable, while keeping passes unproved. Preserve existing fully readable receipt identities. Until the missing-history case can be represented, refuse successful migration/activation for that receipt rather than settling it as reconciled. Add a version-2 missing-report failure test and a mixed-receipt test through import and evaluation; retain the version-3 controls. No broader report-recovery service or new transport is needed.

### R1-F2 (high): Maintenance permanently misses closed pull requests outside its discovery window

**Authority: spec.** “Supersession and expiry” requires: “Reconcile missed cleanup through protected maintenance.” The protected workflow discovers only the first 100 closed PRs and then keeps only PRs closed in the last seven days. Maintenance is manually dispatched. A first run, interruption, or delayed promotion lasting eight days therefore leaves a closed PR permanently outside this recovery path, even on every later successful dispatch.

**Defect class:** a bounded recent-history sample is treated as the complete backlog for an eventual cleanup operation.

The cutoff and unpaginated query are in [the maintenance workflow](../../.github/workflows/evidence-maintenance.yml#L130). A later full sweep does not repair the omission: in the evidence-client package, [retention's scope mode](../../evidence-client/lib/src/retention.rs#L313) treats all scopes as live during a general sweep. That intentionally preserves the latest pass in the missed PR and branch prefixes. No durable pending-cleanup inventory or alternate protected workflow input recovers the omitted PR.

**Reproduction.** Executed the workflow's actual Bash body with a fixed clock, a local `gh` fake applying its actual `--jq` expression, and a recording `evidence-client` command. With a November 21 clock, a PR closed November 13 was omitted, a PR closed November 15 was certified, and the step exited 0. Repeated with 101 recent eligible PRs and normal page-size behavior: exactly 100 certifications, no certification of the 101st PR, exit 0. These were isolated local commands; no GitHub or bucket writes occurred.

| Instance | Site / shape | Observed | Expected |
| --- | --- | --- | --- |
| R1-F2.1 | Maintenance: recent closed PR on page 1 | Certification called | Clean control |
| R1-F2.2 | Maintenance: closed eight days ago | Omitted; success | Discover and retry missed cleanup |
| R1-F2.3 | Maintenance: eligible PR on page 2 | Omitted; success | Consume remaining pages or a complete durable backlog |
| R1-F2.4 | General retention sweep after omission | Classifies that scope as live, preserving its latest pass | Must not be relied on as closed-PR reconciliation; contract in `Run::mode` rules out that recovery |
| R1-F2.5 | Explicit `retention certify --pull-request N` | Classifies the named scope as closed | Clean when reached; existing public tests cover unmerged cleanup and promotion-gated merged cleanup |
| R1-F2.6 | Retention object-store listing | Consumes every page; incomplete listings refuse deletion | Clean; existing `paged_listings_are_consumed_to_their_last_page` and truncated-listing tests passed in this review's client run |

**Recommended repair:** remove the seven-day exclusion and paginate the closed-PR discovery before certification. That is the smallest repair at this repository's scale and preserves the existing idempotent certification and promotion checks. If a recent-window optimization is kept later, it needs a durable backlog first. Add a workflow-body test with an older PR and a second page; no new CI matrix or scheduled workflow is needed.

### R1-F3 (high): Recorded Windows L1 timing failures remain unresolved

**Authority: review acceptance rule.** “A Slow Test Is a Failing Test” makes an L1 test over five seconds failing; a loaded run's five-to-ten-second result clears only with an individual measurement of five seconds or less. Missing cross-OS evidence is exempt from readiness, but recorded test failures are not. `os_failing: windows` permits implementation to advance; it does not make this review ready.

**Defect class:** expensive fixture builds/imports exceed the L1 budget, either individually or under package-level contention.

The revised Phase 2 Windows table records five unresolved repo-deps cases. Phase 7 records four more evidence-client cases above the bar after three package runs. The latter pass alone, but the record does not establish the loaded-host exception with a corresponding load measurement; a Defender CPU share by itself is not the required clearance. The five repo-deps cases also exceed five seconds individually. No later native Windows result clears those five. The Phase 7 repo-deps WSL2 subset is a different environment and scope.

| Instance | Package / test | Recorded package timing | Recorded individual timing / status | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | repo-deps: `a_consumer_reports_its_extraction_apart_from_its_identity_checks` | 8.636 s | 5.159 s final | At most 5 s individually and qualifying package run |
| R1-F3.2 | repo-deps: `relocated_archive_runs_l1_without_a_compiler` | 10.361 s before split | 5.891 s after split | Same |
| R1-F3.3 | repo-deps: `relocated_archive_runs_l2_without_a_compiler` | 10.361 s before split | 5.085 s after split | Same; this is an L1 archive test despite “l2” inside its name |
| R1-F3.4 | repo-deps: `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | 8.016 s | 6.780 s final | Same |
| R1-F3.5 | repo-deps: `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` | 8.232 s | 5.992 s final | Same |
| R1-F3.6 | evidence-client: `differential_main_tip_claudine_decisions_match_the_python` | Within recorded 5.4–5.7 s range | Under 5 s alone; package clearance unresolved | Qualifying package measurement, with measured load if using the exception |
| R1-F3.7 | evidence-client: `differential_main_tip_terminal_decisions_match_the_python` | Within recorded 5.4–5.7 s range | Under 5 s alone; package clearance unresolved | Same |
| R1-F3.8 | evidence-client: `differential_main_tip_workspace_decisions_match_the_python` | Within recorded 5.4–5.7 s range | Under 5 s alone; package clearance unresolved | Same |
| R1-F3.9 | evidence-client: `import_reconciles_every_source_record_and_never_imports_pull_request_commits` | 5.46 s final | Under 5 s alone; package clearance unresolved | Same |
| R1-F3.10 | Evidence-client CLI, final Windows run | All 49 under 5 s | Clean | Retain this coverage |
| R1-F3.11 | Evidence-client library/CLI, this review on macOS | All 555 under 5 s | Clean; 8.886 s total execution | Does not clear Windows timings |
| R1-F3.12 | Three named macOS repo-deps timing cases in Phase 7 | Approximately 5.0–5.4 s under recorded load | Each has an individual measurement under 5 s; final wrapped case also under 5 s in package | Clean under the stated loaded-host exception |

**Recommended repair:** reduce redundant fixture/import/build work in the listed tests, preserving their asserted boundaries, then measure the affected tests individually and in their packages. For the four contention-only cases, first record the load and repeat the package measurement: a demonstrated loaded-host exception plus the existing appropriate individual measurements may clear them without code changes. Keep named measurements for every row. Do not rename them into an excluded tier, raise timeouts, drop cases, or require CI to discover the same known failures again.

## Verification and coverage

The review read the spec and revised plan, the cumulative implementation log and caller ledger, and the code paths for authority, inbox qualification, storage appends, retention, migration, protected ingestion, release proposal/acceptance, and retirement. This is a source-and-focused-execution review; it did not dispatch production operations or reproduce all recorded historical runs.

| Requirement group | Strongest relevant verification reviewed | Result / limit |
| --- | --- | --- |
| Host submission, inbox provenance, acknowledgment and early reuse | L1 public client/CLI tests with Git/forge fakes and exact-ref fixtures; producer contracts in recorded implementation runs | Client cases passed; no interactive terminal behavior is required |
| Durable CAS appends, conflicts, cleanup races and grace | L1 in-memory/local S3 boundary tests with injected ordering and failures | Client cases passed; live R2 semantics remain the explicitly deferred protected acceptance step |
| Promotion, four-environment residual planning, failures and anchors | L1 public client tests and recorded planner/workflow contracts | Client cases passed; no new hosted OS run was requested |
| Draft approval, accepted release edits, pins, restart and publication recovery | L1 client release tests; inspected Python release adapter and fake-forge driver | Client cases and the fake-forge draft idempotency/readiness case passed; actual publication remains a post-review operation |
| Authority and missing credentials | L1 canonical-main HTTP fixture, cache and CLI tests | Passed in client run |
| Import and rollback | L1 public import/export tests plus the eight-case review reproduction | Version-2 gap in R1-F1 |
| Closed-PR retention recovery | Shipped Bash step against local API/command fakes, plus L1 retention API tests | Discovery gap in R1-F2 |
| Exact retirement and protected admission | L1 Cloudflare-fake client tests and Python workflow orchestration tests | Passed locally; exact production inventory/deletion remains deferred |
| Test duration | Recorded package/individual timings and review run | R1-F3 remains open |

Commands run during review:

- `cd evidence-client && just test`: 555 passed, one opt-in live case outside L1, zero tests at or above five seconds; nextest execution 8.886 seconds, canonical recipe 13 seconds.
- Temporary public-API migration reproductions through `just test review_missing_report_receipt_matrix --success-output immediate` and `just test review_missing_report_mixed_receipts --success-output immediate`: eight format/outcome/availability cases in 1.128 seconds and two mixed-receipt variants in 0.219 seconds, zero slow; source restored afterward.
- `cd scripts/ci && python3 -m unittest test_evidence_retirement test_evidence_cutover test_evidence_client`: 32 passed in 1.658 seconds.
- `python3 tools/test-toolkit/tests/fixtures/release_path/driver.py /Volumes/coding/rusty-biscuit protected_draft_is_idempotent_and_checks_main_after_readiness`: passed.
- Two isolated executions of the shipped maintenance Bash body: age-window and pagination omissions confirmed.
- `git apply --check features/2026-11-13-r2-evidence/notes-cleanup.patch`: passed against the reviewed working tree.

L2/L3 terminal tests are not needed for this feature's storage, GitHub workflow, and release-authorization contract. The opt-in live R2 test is a real-resource test, not terminal evidence; the plan correctly keeps it separate from ordinary L1.

### Input robustness

The default contract is a located refusal with no reuse or write for invalid inputs. The main exception is historical metadata with unavailable proof: keep the metadata, but never count an unproved pass. Optional historical plan package/build lists have explicitly conservative absence behavior; explicit null and wrong shapes still record validation problems.

Reviewed the shared strict JSON loader, `Document`/`Fields` validators, original receipt/collection adapters, plan readers, inbox provenance readers, and retirement inventory parser. The client suite executed its document-boundary and field-shape tests: absent, null, wrong whole type, mixed/all-invalid collection elements, and empty values at shared validators; duplicate keys, trailing/concatenated content, malformed UTF-8, nonfinite numbers, byte/depth bounds, comments and trailing commas at the loader. The grep sweep included `serde(default)`, `filter_map`, `unwrap_or_default()`, and `.ok()`; no additional realistic permissive-default defect was established. R1-F1 concerns missing external proof bytes, not a malformed-field shape, and its table covers both formats, both outcomes, both report-availability states and the downstream reconciliation decision.

## Implementation decisions (informational)

Two independent readers examined the log and spec in parallel before this assessment. The following inventory includes the cumulative log's discretionary choices, author flags, and deferrals. Historical choices are identified where the revised implementation superseded them. These items do not require confirmation. A choice that violates the contract is assigned to the ordinary repair finding above.

### Contracts, structure and fixtures

- Typed unavailable errors replaced temporary unimplemented panics; provisional injected trait methods grew with their consumers. Both were staging choices, not unfinished final operations.
- `compatibility` uses versioned JSON containing the document-generation table.
- The parity generator moved from its TypeScript wrapper to Python, preserving fixture bytes apart from its generator label.
- The approximately 8 MB qualification corpus stays pretty-printed; regeneration is POSIX-only because frozen report paths affect identities, while reading the corpus is portable.
- New packages follow workspace publishing conventions instead of adding Cargo `publish = false`; release/distribution policy controls eligibility.
- New contracts landed alongside their consumers rather than all at once.
- Rust reports located errors for Python crashes, nonfinite values and oversized documents; receipt validation collects all problems and follows Python's wording where the old implementations differed.
- Qualification validates the plan fields it consumes rather than duplicating the full planner validator. Missing historical closure metadata permits exact-tree reuse only.
- Authentication, transport and incompatible generations fail evaluation as a whole. Malformed records reject their affected cells. Explicit reason codes distinguish equivalence, invocation and missing-proof failures.
- Gate-input policy is compiled into the client. Explicit repository paths use gix raw objects and breadth-first ancestry; no repository discovery is needed for those calls.
- Revision/superseded/release keys require unambiguous lowercase identities and nonempty segments. The original digest-based revision decision was replaced by unique attempt IDs under the author's later ruling.
- PR reader scope requires verified same-repository facts but may evaluate an earlier head. Callers compute branch digests; companion identity hashes its canonical plan record.
- Unrepresentable attachment references refuse recording. Available proof replaces unavailable proof; differing available proof conflicts.
- Incremental SHA-256 was added to biscuit-hash for streaming verification rather than adding a separate hash dependency or buffering whole blobs.
- Additional forge reads are required trait methods, making missing implementations compile errors.

### Storage, qualification and retention

- The HTTP connector owns injectable retries, honors Retry-After, retries transport/429/all 5xx responses, and uses five attempts with bounded jitter and connect/read timeouts instead of a whole-download timeout.
- A full revision returns `RecordFull` and preserves its pending source; it is not silently dropped or endlessly labeled transient.
- Pointer advancement was initially deferred until ancestry-aware promotion/maintenance existed; append itself still does not move main's pointer.
- Host configuration combines capability and credentials in one owner-protected JSON file. Environment values override it; ambiguous credential families and non-HTTPS endpoints refuse; Windows requires current-user ownership.
- Recording refuses missing plan cells, wrong branch scope and oversized local files; missing reports become unavailable attachments. Initial version-3-only recording was extended by the later hosted paths.
- Retention keeps a qualifying pass per input key so input reversions remain reusable.
- Closed-PR cleanup originally took promotion coverage from its caller; current code reads completed promotion boundaries. Branch-prefix pass disposal may cause a safe rerun if a branch is reused.
- Orphan revisions/blobs need two complete same-version sweeps at least 24 hours apart. Initial cancellation for not-yet-supported document readers was a temporary conservative implementation stage.
- Promotion refuses the whole operation for malformed/conflicting records or unavailable required proof. Start boundaries come from ancestry over recorded boundaries rather than another pointer.
- A same-head promotion boundary can be reused without equating a newly supplied plan digest; qualification still validates actual evidence.
- Anchor certification reconstructs its cited plan. Initially scheduled-only certification was extended to pushes and manual rechecks. Whole-run validation artifacts remain archival proof.
- A completed promotion does not preserve its source PR revision forever; main owns the copied observations. Unselected release pins remain retained without canceling every cleanup.
- Sealed version-2 grace keys contain both the random attempt identity and integrity digest, because they can outlive the live index.

### Producers, workflows and releases

- Hook submissions use branch prefixes without a preflight PR lookup; publication from main or another repository is withheld. Scope receipts remain on their independent notes ref.
- Initial Python staging/scope calls are replaced through the tested cleanup patch rather than removed before bootstrap.
- Host-writable bucket authority/fallback was superseded by the author's committed-main authority and central Actions writer rulings.
- Protected ingestion and acknowledgment validate GitHub tree metadata before downloading bounded raw members; local submission uses Git objects and exact leases.
- Hook observation generation stays unchanged; the inbox manifest binds selected-name proof.
- Hosted imports may carry the newer admitted main head only with ancestry/tree/history checks. Missing GitHub archive digest metadata is labeled unverified even though downloaded bytes are hashed.
- Expected ingestion refusal and reconcile-needs-publication exits are handled explicitly in workflows.
- Rig completion certification continues through the existing Python implementation instead of duplicating roughly 900 lines in Rust.
- Windows/WSL2 share the noncanceling post-merge queue rather than a separate scheduler.
- Release authorization uses exit 1 on refusal; read-only readiness reports its verdict in JSON. Shared batch snapshots live under the first sorted tag with integrity-bound keys.
- Recovery/result/distribution readers do not independently select authority, allowing historical recovery; protected callers enforce live authority where publication starts.
- The old publication route was disabled during transition to avoid two publication mechanisms.
- Optional generation-7 release fields were an interim step; integrated scheduling and release comparison use generation 8. New authority/inbox/proposal/guard contracts use generation 1; revised release/authorization/sweep envelopes use generation 2.
- Live release comparison stays in the Python adapter that already owns forge identity and history checks; Rust rechecks the guard during authorization.
- Optional release-note generation stays in that Python adapter with a deterministic fallback instead of introducing another TypeScript action.
- Late proof is checked against the latest completed promotion plan after the original merge is verified.
- A supplemental immutable hosted-run audit preserves runner/build failure context while the separately owned run-report producer remains unfinished. This does not replace cell proof.

### Operations, bootstrap, migration and staged removal

- Provisioning is create-only and refuses drift or ambiguous token creation; Cloudflare's exact default multipart-abort rule is tolerated.
- Initial Cloudflare permission/query assumptions require live confirmation during the already planned acceptance operation; no production behavior is claimed proven by fakes alone.
- Usage monitoring sums monthly bucket peaks, uses decimal allowances, conservatively charges unknown operation types as Class A, and refuses a possibly truncated 10,000-group response.
- Usage alerts exit 1; inspection can report drift with exit 0. Read-only inspection is not journaled and account identifiers are not printed.
- Bootstrap separates asset creation and first-client publication, binds exact archives in a certificate, and uses its own credential-minimal environment.
- Pin generation reuses installer validation; later verification also downloads and hashes asset bytes. Windows accepts flat or rooted ZIPs, rejecting mixed layouts.
- One opt-in real R2 test has a required-mode switch for protected acceptance.
- The initial import heuristic was repaired to keep an older qualifying pass when a newer pass lacks proof. The remaining version-2 missing-report loss is R1-F1, not an author choice.
- Import is allowed under notes/paused and refused under R2. Artifact retrieval needs a token; missing bytes are journaled. Rollback exports collection observations because command observations have no legacy representation.
- The migration journal is one ETag-updated object with an 8 MB bound; private content-addressed staging supports restart on a fresh runner.
- Differential comparison separately classifies identity-keyed diagnostic differences that cannot affect acceptance. Bounded historical plans avoid expensive all-workspace replay; synthetic promotion tests cover squash/rebase.
- Test-only unflushed pending stores and optimized test hashing preserve production durability. Batched Git ref writes reduce fixture setup without changing asserted results.
- Setup receipts are pinned to main commit objects and separately supplied digests instead of expiring artifacts. Capacity acceptance combines measured growth classes with actual bucket size. Live comparison permits no unexplained differences.
- Retirement prerequisites live in a committed main document so inventory and interrupted apply share exact inputs; token IDs wait for verified live inventory.
- Notes-reader removal and Worker removal are separate tested patches. Cleanup keeps explicit import/export, removes obsolete comparison inputs and bootstrap after its provenance is recorded, and retires unusable Python-dependent recipes while keeping capture provenance and the Rust differential report.
- Scope fan-out is derived from the carried plan through `--project-scope`; inert whole-run workflow outputs were removed and admission naming was aligned with its role.
- After staged cleanup, notes authority conservatively withholds hook publication and retains source proof. Hook OS/kernel spelling follows the client recorder rather than adding new mappings.
- The demo comment edit is excluded from cleanup so retirement applies independently. Authority tests now tolerate an authority-only activation PR.
- Accept-and-close loopback fixtures replace closed-port proxies because WSL2 may drop those connections. Existing assertions still check the intended unavailable-authority outcome.
- The choice to leave recorded Windows timing failures after three attempts is addressed by R1-F3. It does not require a human ruling or a cross-OS execution ban.

### Deferred work and disposition

- Author-controlled production setup, credentials, rulesets and the immutable setup receipt remain after review; no production resources were touched.
- Bootstrap tag/assets/certificate, platform compatibility receipts and the second pin merge require merged trusted workflows and real assets.
- Live credential/conditional-write, retention, account usage/capacity and isolated export receipts require protected production capabilities.
- Paused inventory/import/comparison, R2 activation/replay/recheck, the R2-only failure witness and independent release guard follow those prerequisites.
- Applying notes cleanup, exact Worker/D1/bucket retirement, user-owned token revocation and archiving the unused acceptance repository remain the explicit rollout sequence. Source commits/pushes were not authorized in this review.
- Optional historical corpus regeneration remains deferred because the capture tools reflect older generations; frozen fixtures and focused replay are the regression controls.
- The separate run-report producer and a full Python completion port were not added to this feature's scope. Existing audit and completion seams preserve the required behavior.
- Earlier phase-local deferrals for contracts, pointer writes, forge reads, hosted formats, migration and retirement implementation were subsequently completed or superseded; they are not new unfinished work.
- No new performance spike was added: measured inventory supplies the capacity estimate, and the dedicated live test checks R2 semantics.

All recommended internal choices can stand without author intervention. Required live rollout operations are already authorized by the plan's sequencing and do not constitute unresolved review decisions.

## Implementation record corrections

Added a dated correction to the implementation log and corrected its final success claim and the Phase 2 Windows repo-deps gate outcome. The recorded assertion counts remain intact; the correction distinguishes assertion success from the required timing gate. No spec decision was rewritten.
