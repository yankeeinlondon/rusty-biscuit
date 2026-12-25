---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- ci-planner/tests/fixtures/reference/capture.py
- ci-planner/tests/fixtures/reference/harness.py
- ci-planner/tests/fixtures/reference/manifest.json
- ci-planner/tests/fixtures/reference/cases/
- ci-planner/tests/fixtures/reference/blobs/
- scripts/ci/test_affected_scope.py
docs_updated_during_phase_1:
- docs/topics/ci-cd.md
- docs/cicd/test-inputs.md
- .github/ci/README.md
docs_created_during_phase_1:
- ci-planner/tests/fixtures/reference/README.md
skills_files_updated_during_phase_1:
- .claude/skills/rust-devops/ci-cd.md
packages:
- repo-deps
- ci-planner
- ci-planner-cli
- evidence-client
- biscuit-hash
- sniff
- evidence-client-cli
- test-toolkit
- claudine-catalog-types
- '@rusty-biscuit/evidence-store'
decisions_for_review:
- |-
  The reference baseline is branch commit 8c245898a (feat/fuzz-infra-release), not main (e94a4a2ea).
  The plan says to freeze current behavior, but main's environment table still schedules Windows and
  WSL2 on `schedule`, while this branch carries the landed post-merge push schedule the Rust planner
  must reproduce. Alternative: freeze main and recapture after merge. If the branch's schedule changes
  before merge, recapture the corpus with `capture.py` (one command) and review the plan differences.
- |-
  The corpus lives in a new directory, ci-planner/tests/fixtures/reference/, ahead of the ci-planner crate.
  The alternatives were the evidence-client differential fixtures or the release-plan fixtures. Both are
  owned by other packages, and the Rust port will read this corpus from its own tests. If the crate is
  named or placed differently in Phase 2, the directory moves and four links (the README, the docs, the
  skill, and test_affected_scope.py's REFERENCE_CORPUS) change with it.
- |-
  Corpus size: 2,426 content-addressed blobs, about 60 MB loose and about 10 MB in a Git pack.
  `pr-claudine-all-os` alone adds about 10 MB because it reads most of the workspace.
  The alternatives were a compressed bundle (opaque to diffs) or dropping the largest real cases (losing
  deletion, rename, and all-os coverage). If the size is unacceptable, drop or narrow that case and run
  `capture.py` again; nothing else depends on the blob count.
- |-
  Stored inputs are minimized, not full files. Markdown keeps only its `::file` lines; a Rust file the
  search cannot match keeps its module lines, their attributes, and its test markers. Each case is kept
  at the first minimization level that replays byte-identically (structure, then markdown, then none).
  The alternative was storing full files, which made the corpus about 227 MB. The risk: a Rust planner
  that reads more of a file than Python does could see a minimized file and decide differently. In that
  case, recapture at `none` for the affected case.
- |-
  The corpus guard runs inside scripts/ci/test_affected_scope.py (PlannerReferenceCorpusTests, one test
  per case). That adds about 28 s to the companion Python suite. The alternative was only the
  standalone `capture.py --check`, which no CI path runs. Once the Python planner retires, the guard
  moves to the Rust crate's tests.
- |-
  `evidence-client verify` and `release-guard check` are answered by fixed, canned outputs recorded in
  each case, not by running the real tools. That keeps the corpus free of R2, the network, and binary
  versions. The trade-off is that the corpus checks the planner's handling of those answers, not the
  tools themselves (their own suites cover them).
- |-
  The `--proven-event` argument is exercised by `push-darkmatter-proven` and both `a816f1447` cases,
  even though the inventory found no production caller that passes it. The spec's a816f1447 shape
  needs a proven push. If Phase 2 retires the flag, those cases are rewritten to prove the push the
  way the replacement interface does, and the frozen plans should not move.
- |-
  The real deletion/rename case uses claudine commit 34a581e8f with `ci:all-os`. It is a branch commit
  carrying both deletions and renames; any such commit would serve.
- |-
  The two a816f1447 cases are synthetic: a two-package alpha-core/beta-app workspace with the landed
  environment table, running the real cargo metadata and Git. Reproducing the 2026 commit a816f1447
  itself against today's planner would mix in unrelated workspace drift. The log's historical-bug
  section records the corrected behavior.
- |-
  The planner works on the evidence client's insertion-ordered `canonical::Json`/`Object` and stays close
  to the Python, function by function, instead of using typed serde structs. The plan asks for typed
  requests and results; those exist at the API boundary (`SelectRequest`, `ApplyRequest`, `Outcome`,
  `Selection`, `VerifiedDecisions`), but the plan document itself stays a JSON value. Typed structs would
  make byte parity (member order, the reference's KeyError/TypeError text) much harder to prove, and the
  plan contract is still `schema.py`'s. If typed cells are wanted later, they can wrap the validated
  document without changing the bytes.
- |-
  `tables.rs` and `tables/suite_registry.json` are generated once from the imported `affected_scope.py`
  module (sets sorted, tuples in order) and are not regenerated by any recipe. The alternative was
  hand-copying the constants. If the Python constants change before cutover, regenerate the tables and
  rerun the corpus replay.
- |-
  Rule 9 lives in a new `decisions` module. The `verifier` argument of `verify_selection` is a closure
  (`&dyn Fn(&VerificationRequest) -> Result<VerificationResult, EvidenceError>`), not a call to the async
  `qualification::decide` with its candidates, Git objects, and availability. That keeps the library
  synchronous and lets the tests forge results. Phase 4's adapters pass `decide`. If the binding should
  also own candidate collection, `verify_selection` needs an async variant.
- |-
  The bound path takes the name `apply_evidence`, which Rule 3 lists. The existing raw-file `--apply-to`
  path is renamed `apply_carried_evidence` and kept for corpus parity and the CLI's `apply`. Both share one
  overlay core (`apply::overlay` with a reuse source), so re-projection cannot drift between them.
  Alternative: one function with an enum input. Retiring the raw `--accepted-cells` seam at production
  callers (Rule 9) is Phase 4 adapter work.
- |-
  `validate_selection` requires selection bytes to equal the plan's canonical text, which is stricter than
  "exact bytes". One plan then has exactly one byte form and SHA-256 to bind to, and every stored and frozen
  plan is already canonical. A caller holding pretty-printed plan bytes must canonicalize them first.
- |-
  The decision binding's context digest is supplied by the caller, as 64 lowercase hex digits, and
  compared exactly. `prepare_context` and the context codec are Phase 3 (Implement context), so the
  library does not yet compute or recompute it, and there is no context-digest golden vector. Phase 3
  must make `apply_evidence`'s caller derive the digest from its own request, not from transported data.
- |-
  Reuse eligibility in `apply_evidence`: an `Accepted` decision for a pending/prohibited cell that the
  selection marks not reusable, or whose evidence carries another test filter, refuses the whole
  application. An `Accepted` decision for a cell the selection already settled (accepted gap, omission,
  reuse) is ignored, so gaps are preserved. The alternative was to ignore every ineligible acceptance
  silently. `decide` never accepts a non-reusable cell, so such a result means the verifier and selection
  disagree on policy, and refusing is the safer outcome. If production shows benign cases, relax this to
  ignoring.
- |-
  Only each cell's own `Accepted` decision supplies reuse. The verifier's `accepted_evidence` array is
  not read at all, so a companion L1 entry cannot reuse an L1 or check cell whose decision is not
  `Accepted`. A check is reused only through its own decision's evidence (`covered_by: "L1"`). The
  check-by-L1 substitution therefore belongs to the verifier, as `decide` already does it.
- |-
  Constraint (ban) checks stay with their callers (`review.rs::check_constraints` evaluates the applied
  plan). The planner adds no constraint logic in Phase 2; `apply_evidence` returns the applied plan they
  read. Rule 9's "apply bans after evidence" is met by the hook adapter in Phase 4 calling the constraint
  check on this output.
- |-
  An absent, `null`, or empty `events` list in `environments.json` is accepted and means the default
  events, as the plan's robustness rule asks. The Python refused these. This is an intentional
  correction; the shipped table always sets `events`, so the corpus does not move.
- |-
  Under the `notes` evidence authority every inherited cell is blocked (conservative). When no authority
  is configured, the planner asks `evidence-client operator cutover --output json` through `Tools::run`,
  as the reference's subprocess does. A future in-process authority read would remove the subprocess.
- |-
  Directory walks skip symbolically linked directories (`Entry.link`), matching `os.walk` and Python 3.12
  `rglob`. The replay harness treats a recorded directory with no recorded listing as a link, because the
  capture recorded no listing for it. If the corpus is recaptured with listings for linked directories, the
  harness inference can go.
- |-
  On Windows, discovery compares case-folded paths, as `ntpath.normcase` does, but reads through
  `Workspace` with the stored spelling (`Builder::stored_spelling`, which lists directories
  case-insensitively). The Python reads the folded spelling and relies on NTFS. A committed-tree or
  in-memory workspace does not fold case, so the guard against member replacements would have passed
  silently. This was found by the Windows cross-check.
- |-
  `tempfile` is a normal dependency of the library, not only a dev-dependency, because the
  `--plan-out` writer replaces the target atomically through it.
- |-
  `project_workflow` takes the policy date explicitly (`today: PolicyDate`) and never reads a clock. The
  CLI derives it in UTC. The reference used the local date. CI runs in UTC, so nothing moves, but a
  developer east or west of UTC near midnight sees UTC's date.
- |-
  `scripts/ci-push/git.rs::ChangedPaths` was not moved into the planner. The planner has its own gix
  `committed_changes` with the same rename and sorting behavior. The move, and switching the hook to it,
  belongs with the hook adapter in Phase 4. The `repo-deps` dependency on `ci-planner` is deferred to then
  as well.
- |-
  Duplicate cell keys in a plan are accepted, because `schema.validate_resolved_plan` does not refuse
  them. `VerificationRequest::new` still refuses a duplicate request, so `verify_selection` fails on such a
  plan. Tightening the validator would change the shared contract for all readers.
- |-
  Python `repr` and type-name helpers exist three times (`discovery/python.rs`, `policy/pyfmt.rs`,
  `selection/readers.rs`), and the evidence client's `canonical/python.rs` is private. This was accepted
  while agents worked in parallel. Consolidating into one public helper module is a mechanical follow-up
  with no behavior change.
- |-
  A missing `--arguments-file` path exits 1 (runtime error) with the reference's `[Errno 2]` text, not 2
  (usage), as `affected_scope.py` does.
- |-
  Two `inputs` tests were renamed (`tests_at_level2_…`, `tests_named_slow_…`). Their names started with
  `level2_` and `slow_`, so the tier filter silently kept them out of L1.
- |-
  The planning context binds the whole-run proof and the post-merge proof as nullable SHA-256 digests,
  not as structured objects (the spec's example shows `whole_run_proof: null` without saying what a present
  value looks like). The context also carries both `diff_kind` and `full_workspace`, and they must agree.
  Alternative: nested proof objects (event, run, anchor digests), which are readable but give the key more
  shapes to keep stable. Redo cost: the context codec, its vectors, and `prepare_context`.
- |-
  The claim a producer submits is its own document (`plan_selection_claim`): the lookup record without
  the producer. The protected writer adds the producer to make the record (`plan_context`). This was needed
  because a submission's ID is the digest of its own manifest, so the submission cannot name itself as the
  producer. Alternative: one envelope type with an optional producer, which blurs "claimed" and "verified".
  Redo cost: the transport types, the inbox attachment, and their tests.
- |-
  `inbox_submission` stays at generation 2. It gains an optional `selection` member, and the
  `inbox_ingestion` receipt gains an optional `selection` member at version 1. Activation requires exactly
  `inbox_submission` 2, so a bump would refuse every current client. An older client refuses a
  selection-carrying submission or receipt as having an unknown field, which is safe. Alternative: bump both
  generations together with activation's required table and main's pin. Redo cost: the generation table,
  the activation constants, the pin, and the schema mirror.
- |-
  A submission carries either a selection or results, never both. Inbox ingestion publishes a verified,
  eligible submitter's selection without waiting for its source to land, then acknowledges the submission;
  result submissions still wait for landing. Publishing before landing is what makes the selection useful
  to the pull request's own run. Alternative: let a submission mix both, which needs `persist_inbox` to skip
  selection attachments. Redo cost: the manifest invariants and the ingestion branch in `inbox ingest`.
- |-
  The inbox reader now accepts an empty `collections/` subtree, and only that one, because the shared Git
  writer always writes it and a selection-only submission has no collections. Alternative: a one-line change
  in `git_inputs/gix_backend.rs` to skip empty trees, with the reader kept strict. Redo cost: one reader rule
  and one writer change.
- |-
  Hosted ingestion publishes a pristine selection only from a `push` run or a `workflow_dispatch` run on
  `main` that carries a request mode. `schedule` runs and pull-request runs are refused. The claim's head may
  be the run's head or a later `main` tip that passes the existing tested-head check. The selection is
  checked in a second pass after the run's evidence is collected, which costs a few extra GitHub reads.
  Alternative: accept any admitted run. Redo cost: `plan_publication::collect_run_selection` and its tests.
- |-
  `collect_candidates` decides three cases. A stored selection over 8 MiB reaches admission as empty
  bytes, an invalid candidate rather than an absent one. A failed read of the selection bytes drops that
  candidate and adds an `unavailable` line. An invalid lookup record or conflict marker is also an
  `unavailable` line. Each case leads to a recalculation, never to a reuse. Alternative: one distinct error
  kind per case. Redo cost: `collect_candidates` and the planner's miss mapping.
- |-
  Retention stored-document changes:
  - `sweep_manifest` goes to 3 and `retention_certificate` to 2, and `plan_supersession_page` 1 is new;
  - the earlier generations are still read;
  - `contracts::Document` gains `READS_EARLIER`.
  Until the maintenance workflow is pinned to a client release with this code, the old pinned client reads
  a v3 manifest as an unreadable baseline, so it deletes nothing. That is safe, but no garbage is collected
  in that window. Alternative: add the plan state without a version bump, which old readers would refuse
  anyway. Redo cost: the maintenance documents and the retention tests.
- |-
  Retention withholds every plan deletion in a sweep when any plan-related object is unreadable or
  unknown, or changed after it was listed. Cell-record and blob retention continue. The withholding covers
  all of `plans/`, not only the affected plans. Run records' `post-merge-record.json` and the historical
  anchor certifications count as plan citations. Conflict markers do not keep their two selections' bytes
  alive. A partial deletion returns success, with a `withheld` reason and an unmoved pointer. Alternatives:
  cancel the whole sweep, or withhold per plan. Redo cost: `retention/plans.rs` and its tests.
- |-
  Supersession groups lookups by exact integration base, as Rule 12 says. A consequence: two pushes to
  `main` with different bases never supersede each other, so `main`'s lookups may never be pruned. Post-merge
  contexts also always recalculate (Rule 8), so their lookups are never read. Possible fixes: publish no
  lookup for post-merge contexts, or group `main` pushes without the base. Redo cost: the grouping key in
  `retention/plans.rs`, or the publishability rule in `prepare_context`.
- |-
  The planner implementation digest covers `ci-planner/lib/src/**`, the evidence client's
  `plan_contract` and `canonical` sources, `biscuit-hash`'s `xx.rs`, and the planner's `Cargo.toml` and
  `build.rs`, with CRLF normalized to LF. The build fails if a listed file is missing, so the crate cannot be
  built outside this repository; it is released only as a GitHub asset built from a checkout. Alternative:
  a looser list, or a digest that falls back when packaged. Redo cost: `build.rs` and the context tests.
- |-
  `POLICY_INPUTS` frames 10 fixed paths into `planner_policy_sha256`: the baseline, the evidence-client
  pin, the environments table, the sidecars, `Cargo.lock`, the root `Cargo.toml`, the root `justfile`,
  `release-plz.toml`, `rust-toolchain.toml`, and the gate-input policy. Every other tracked input,
  including each area's justfile and the member manifests, is covered by the context's `tree`. The approval
  digest hashes every capability declaration in the environment table, not only the governed gaps, plus
  every skip entry. Alternative: hash only governed gaps, which is narrower and could miss a capability
  flip. Redo cost: `context.rs` and its tests.
- |-
  Which requests may share a selection:
  - any `push` request, and any request in `recheck` mode, always recalculates (`post-merge-fresh`);
  - a manual `full` request, a release request, an anonymous request, a worktree preview, a caller-supplied
    partial path list, and a non-computed diff that still lists paths ("unbound paths") are unpublishable.
  `resolve_selection` refuses, as a usage error, a request that does not match its context or that carries
  evidence, constraints, or release inputs, so a calculated selection is always publishable as-is.
  Alternative: treat these mismatches as misses. Redo cost: `admission.rs`.
- |-
  `ci-planner apply --context FILE` checks the carried selection against the context (head, base,
  event, generation, full scope) and nothing more. Bound verification inside the receiving command, through
  `verify_selection` and `apply_evidence`, is wired with the adapters in Phase 4. When every candidate
  agrees, admission prefers a published record over an open submission as the reported source.
- |-
  The working tree holds the cutover, which includes the bootstrap. The plan says to record the bootstrap change
  before wiring the cutover. With nothing committed between them, the bootstrap is recorded as a file and hunk list in
  the log ("Deployment boundaries"), for Phase 6's temporary-index export. `release_path.py` mixes one bootstrap hunk
  (the allowlist) with one cutover hunk (the planner call). Alternative: two working-tree states with a stash between
  them. Redo cost: none in code; only the export in Phase 6.
- |-
  No real `.github/ci/ci-planner-pin.json` is added, because a pin can only be generated from a published release.
  In the cutover, the scope, promote, and release-publication jobs therefore fail at the planner install, before any
  plan exists, as the spec requires (no fallback build). The cutover cannot merge before production step 2.
  Alternative: a source-build fallback when the pin is absent, which the spec forbids. Redo cost: the setup steps in
  three workflows.
- |-
  The frozen reference corpus predates `ci-planner-cli`'s release registration. Both replay harnesses (Rust
  `tests/l1/reference.rs` and Python `capture.py materialize`) append the same `[[package]] ci-planner-cli` entry to
  every frozen `release-plz.toml`, instead of recapturing the corpus. No frozen plan moved. Alternative: recapture at a
  later tree, which mixes in unrelated workspace drift. Redo cost: delete both amendments after a recapture.
- |-
  The release allowlist exists twice, in `release_path.APPROVED_RELEASE_SET` and in the planner's
  `policy/toolchain.rs`, and both now list four packages. The planner requires the enabled set to equal its own copy,
  so each new release package needs both edits. Alternative: the planner reads the set from one data file. Redo cost:
  `toolchain.rs` and the release-path reader.
- |-
  The hook does not reuse published selections (no `resolve_selection` with candidates). Collecting candidates needs
  the verified open-inbox batch, which only the hook's evidence evaluation builds, and every push-event context is
  `post-merge-fresh`, so it always recalculates. The hook still publishes its selection. The hosted scope job does
  the lookup, for pull requests only. Alternative: thread the verified inbox batch out of `evaluate_evidence`. Redo
  cost: `scripts/ci-push/review.rs` and its tests.
- |-
  The hook's selection submission is withheld unless the authority is r2 with activation writes, the remote is this
  repository, and the context is publishable. A null-base push drafts an `unavailable_base` context; previously such a
  push recorded no receipt. The integration ref is the pull request's base branch, otherwise `main`. Alternative:
  submit under every authority. Redo cost: `scripts/ci-push/evidence.rs`.
- |-
  The new bound `ci-planner apply --verification` ignores the verifier's blocking evidence and known failures unless
  `--overlay-failures` is passed. That flag is refused outside a `main`-scope push or dispatch selection, and `ci.yml`
  passes it exactly where it used to pass `--blocking-evidence`. Dropping failures can only add work. Alternative:
  always overlay them. Redo cost: `adapter/verification.rs`.
- |-
  The candidates file `ci_planner_lookup_snapshot` v1 lives in `evidence-client`'s transport module (registered in
  the generation table) and is written by a new `evidence-client plan candidates --context F --snapshot-out F`. The
  command does not check the authority itself; `ci.yml` calls it only for pull requests on r2 with credit. A failed
  collection is written as a snapshot with an unavailable source, so the planner calculates. Alternative: a
  planner-side reader with its own R2 access. Redo cost: the CLI command and one workflow step.
- |-
  A re-check (`workflow_dispatch` with mode `recheck`) does not upload its pristine selection.
  `collect_run_selection` requires the claim's event to equal the run's event, and a re-check plans as `push`. Only
  `push` runs hand over a selection. Alternative: relax the rule in `plan_publication.rs`. Redo cost: that rule and one
  workflow condition.
- |-
  When `ci-planner resolve` reuses a selection, the nested members of its stdout projection are in code-point order
  (as `project` prints them), not byte-identical to a fresh `select`. The JSON is equal. The context file and the
  commands each use today's UTC date, so a scope job that crosses UTC midnight between `context` and `resolve`
  refuses the mismatch (exit 1). Alternative: a `--policy-date` flag. Redo cost: the CLI flags and `projection.rs`.
- |-
  `evidence-client-bootstrap.yml` is kept, not retired: the evidence client's first release has not been
  bootstrapped, so its provenance is not captured. Its planner call is now `bash scripts/ci/ci-planner.sh calc
  select`, built from the checked-out main source. Alternative: delete it now. Redo cost: the workflow and its
  contract.
- |-
  Local `--plan` uses the `calc` launcher mode for the evidence overlay, so it runs the same freshly built binary as
  the selection did. `--plan-in` validates and projects with `carried project`. The new local ban recheck treats every
  executed unit as a cell of this host's environment. Alternative: carried mode everywhere. Redo cost:
  `just/ci-local.just`.
- |-
  The test-input ownership tables changed in both planners: `AREA_DRIFT_PATHS` gains
  `ci-planner/lib/src/policy/toolchain.rs`, and `ARCHIVE_GUARD_OWN_INPUTS` gains `suite_registry.json`. These are
  small planner behavior changes made during the join. Without them, a change to the Rust area rule or the registry
  would not schedule its guards. Redo cost: two table rows in each planner and one test.
- |-
  Python companion suites and the area-drift job build `ci-planner-cli` with Cargo when `BISCUIT_CI_PLANNER` is unset
  (`scripts/ci/real_planner.py`), which adds build time to those CI legs. Six `JustRecipeIdentityTests` agreement
  checks were initially dropped because their fixture repo is not a workspace the Rust planner can load. Phase 5
  restored all six cases in the Rust test `input_identity::each_just_edit_moves_exactly_the_gates_whose_ci_recipes_reach_it`.
- |-
  Frozen-corpus replay after retiring two Python suites. The frozen inputs still declare `test_affected_scope.py`
  and `test_build_key.py` as `repo-deps` companion suites, and the planner refuses names its registry lacks. I added
  a replay-only amendment (`RETIRED_COMPANION_SUITES` in `ci-planner/lib/tests/l1/reference.rs`). It removes the two
  names from the frozen inputs. Where a frozen plan names them, it removes their records and the `repo-deps` cells'
  `contract` digest from both sides before comparing. All 19 corpus cases still run (the reference module also runs helper tests). Alternatives: keep two placeholder
  entries in the live registry (the frozen files stay exact, but the shipped registry names files that no longer
  exist), or retire the 15 affected cases (less coverage). Redo cost: one test file.
- |-
  `PolicyDate::next_day` now returns nothing after 9999-12-31, so an approval or exclusion expiring on that date
  never expires and adds no policy boundary to a selection claim. Before, the planner wrote `10000-01-01`, which its
  own claim reader refused. Alternative: refuse a 9999-12-31 expiry when policy loads. Redo cost: `plan_contract.rs`,
  two lines in `ci-planner/lib/src/context.rs`, the claim validator, and three tests.
- |-
  `scripts/ci/gate-input-policy.json` drops the deleted `scripts/ci/affected_scope.py` from both lists and adds no
  replacement path (for example the planner's own sources). The file's SHA-256 is bound into evidence decisions, so
  evidence recorded under the old policy file is not reused once. Alternative: list `ci-planner/` paths as global
  or orchestration inputs. Redo cost: the JSON file and its readers' tests.
- |-
  Three checks from the deleted Python suite were not ported: the real-workspace comparison of the planner's member
  graph with Cargo's full resolve (it needs a full, non-`--no-deps` resolve; the small-workspace comparison is
  ported), `DependentSeamFixtureTests` (a real `cargo check` of a broken consumer), and
  `HistoricalDocumentationBlindSpotReplayTests` (a replay of three historical commits). `docs/topics/ci-cd.md`
  states the first gap. The two other real-workspace audits (L2 sidecars, and source inputs being spelled by a test)
  were ported to `workspace_audit.rs`. Redo cost: one tool-guarded test each.
- |-
  `evidence-client` keeps the `scope-receipt` v1 row in `contracts::EXISTING`, although nothing reads scope receipts
  any more, because the compatibility document advertises that table and removing the row would change the
  published contract. Alternative: drop the row and bump the compatibility document. Redo cost: the table and its
  generation tests.
- |-
  The handoff baseline for the deployment patches is commit f7cc37c24. This branch's history mixes this
  feature's commits with unrelated release, distribution and CI work, so no single "before" commit exists.
  f7cc37c24 is the last commit before the transport, adapter and retirement commits: the planner library exists
  but nothing calls it. Alternative: rebuild a baseline from main. That would pull unrelated branch work into the
  bootstrap patch. Redo cost: rerun export-patches.sh with a different BASELINE.
- |-
  The bootstrap change was redrawn from the Phase 4 list. It now carries the final ci-planner and evidence-client
  packages, including their docs, plus the plan-aware guard in evidence-maintenance.yml, because a release cut from
  the old boundary would have shipped the stub planner. Four ci-planner tests that compare the compiled suite
  registry with the live checkout (two in policy.rs, and all of workspace_audit.rs) are held back to the cutover,
  because the bootstrap still runs the Python planner's suites. Alternatives: a bootstrap-only registry, which
  changes the planner digest; switching the suites early, which stops the Python planner's tests while it is live;
  or leaving the tests red. Redo cost: bootstrap-holdback.patch and export-patches.sh.
- |-
  The plan lands both pins in the cutover (production step 3). The rehearsal shows the plan-aware evidence-client
  pin must land first, as a pin-only change on main, because evidence-maintenance.yml installs main's evidence-client
  pin and the step 2 sweep needs a plan-aware client. The cutover then adds only the planner pin. Alternative: add a
  pin input to the maintenance dispatch, which is a new workflow surface. Redo cost: the production checklist only.
- |-
  The coordinated rollback is git apply -R of the cutover, which restores the bootstrap exactly. Under the r2
  authority, that brings back scope-receipt reading for plan selection on ordinary pull requests, including receipts
  written before the cutover. It does not bring back evidence qualification from notes, which the spec forbids.
  Receipts are bound to head, tree, base, event and plan generation, but not to the policy date or the planner
  digest. This was accepted as within the spec's rule. Alternative: a dedicated rollback adapter that keeps the
  cutover's fetch exclusion and drops scope-verify, so no scope-note reader remains. Redo cost: a small ci.yml and
  hook change, written and rehearsed as a third patch.
completed_phase: 6
source_files_during_phase_2:
- Cargo.toml
- biscuit-hash/lib/src/lib.rs
- biscuit-hash/lib/src/xx.rs
- scripts/ci-build.rs
- sniff/lib/src/filesystem/repo/detection.rs
- sniff/lib/src/filesystem/repo/mod.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/canonical.rs
- evidence-client/lib/src/canonical/value.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/inventory.rs
- evidence-client/lib/src/plan_contract/release.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/support.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- ci-planner/justfile
- ci-planner/lib/Cargo.toml
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/apply.rs
- ci-planner/lib/src/decisions.rs
- ci-planner/lib/src/diff.rs
- ci-planner/lib/src/discovery.rs
- ci-planner/lib/src/discovery/graph.rs
- ci-planner/lib/src/discovery/paths.rs
- ci-planner/lib/src/discovery/python.rs
- ci-planner/lib/src/doc.rs
- ci-planner/lib/src/error.rs
- ci-planner/lib/src/host.rs
- ci-planner/lib/src/inputs.rs
- ci-planner/lib/src/inputs/scan.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/baseline.rs
- ci-planner/lib/src/policy/environments.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/pyfmt.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/projection/rows.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/readers.rs
- ci-planner/lib/src/selection/release.rs
- ci-planner/lib/src/selection/schedule.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/apply.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/diff.rs
- ci-planner/lib/tests/l1/discovery.rs
- ci-planner/lib/tests/l1/golden.rs
- ci-planner/lib/tests/l1/inputs.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/lib/tests/l1/test_layout.rs
- ci-planner/cli/Cargo.toml
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/src/policy_date.rs
- ci-planner/cli/tests/l1/main.rs
- ci-planner/cli/tests/l1/test_layout.rs
- ci-planner/cli/tests/l1/wiring.rs
docs_updated_during_phase_2:
- docs/dependencies.md
docs_created_during_phase_2:
- ci-planner/README.md
- ci-planner/docs/overview.md
skills_files_updated_during_phase_2:
- .claude/skills/os/windows-paths.md
- .claude/skills/os/SKILL.md
source_files_during_phase_3:
- ci-planner/lib/Cargo.toml
- ci-planner/lib/build.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/context.rs
- ci-planner/lib/src/context/framing.rs
- ci-planner/lib/src/admission.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/apply.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/tests/l1/wiring.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/src/plan_publication.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/storage/plans.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/plans.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/retention/classify.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/plan_publication.rs
- evidence-client/lib/tests/l1/retention_plans.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- schemas/ci-evidence.yaml
docs_updated_during_phase_3:
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- ci-planner/README.md
- ci-planner/docs/overview.md
docs_created_during_phase_3:
- evidence-client/docs/plan-transport.md
- ci-planner/docs/plan-reuse.md
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
- .github/actions/setup-ci-planner/action.yml
- .github/actions/setup-ci-planner/install.py
- .github/distribution/rollout.json
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/area-drift.yml
- .github/workflows/ci.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/src/adapter.rs
- ci-planner/lib/src/adapter/resolve.rs
- ci-planner/lib/src/adapter/verification.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/adapter.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/tests/fixtures/reference/capture.py
- docs/deployment.yaml
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/plan_candidates.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/plan_candidates.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- just/ci-local.just
- release-plz.toml
- scripts/Cargo.toml
- scripts/ci-build-archive-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/git.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/fixture.rs
- scripts/ci-push/integration/launcher.rs
- scripts/ci-push/integration/main.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/integration/workspace.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/planner.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/git.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/cell_contract.py
- scripts/ci/ci-planner.sh
- scripts/ci/ci_planner_pin.py
- scripts/ci/companion_suites.py
- scripts/ci/distribution.py
- scripts/ci/evidence_cutover.py
- scripts/ci/fixtures/frozen_plans/completion/audit-rows.json
- scripts/ci/fixtures/frozen_plans/completion/biscuit-terminal-cli-l2.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/policy/environments.json
- scripts/ci/fixtures/pre-push/workspace/cargo_metadata.py
- scripts/ci/fixtures/pre-push/workspace/metadata.json
- scripts/ci/real_planner.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_ci_planner_launcher.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_seed.py
- scripts/ci/test_setup_ci_planner.py
- scripts/cross-check.sh
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_4:
- .github/ci/README.md
- .github/ci/schemas/README.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- ci-planner/tests/fixtures/reference/README.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/plan-transport.md
- scripts/ci/fixtures/pre-push/README.md
docs_created_during_phase_4:
- ci-planner/docs/installation.md
- scripts/ci/fixtures/frozen_plans/README.md
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- ci-planner/cli/src/main.rs
- ci-planner/cli/tests/l1/main.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/justfile
- ci-planner/lib/src/context.rs
- ci-planner/lib/src/diff.rs
- ci-planner/lib/src/discovery.rs
- ci-planner/lib/src/discovery/graph.rs
- ci-planner/lib/src/inputs.rs
- ci-planner/lib/src/inputs/scan.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/baseline.rs
- ci-planner/lib/src/policy/environments.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/readers.rs
- ci-planner/lib/src/selection/release.rs
- ci-planner/lib/src/selection/schedule.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/lib/tests/l1/discovery.rs
- ci-planner/lib/tests/l1/inputs.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/tests/fixtures/reference/capture.py
- ci-planner/tests/fixtures/reference/harness.py
- claudine/catalog-types/Cargo.toml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/git_inputs/just.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/migration/notes.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/differential/capture.py
- evidence-client/tests/fixtures/qualification/capture.py
- evidence-client/tests/fixtures/release-plan/capture.py
- just/ci-local.just
- just/devops.just
- just/distribution.just
- scripts/Cargo.toml
- scripts/ci-push-test-tool.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci/affected_scope.py
- scripts/ci/build_key.py
- scripts/ci/diff_scope.py
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/gate-input-policy.json
- scripts/ci/local_evidence.py
- scripts/ci/plan_fixtures.py
- scripts/ci/post_merge_report.py
- scripts/ci/publish_gaps.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_artifact_dirs.py
- scripts/ci/test_build_key.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_inputs.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/distribution/run_suites.py
- tools/evidence-store/cli/inventory.ts
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.json
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.json
- tools/evidence-store/tests/fixtures/parity/manifest.json
- tools/evidence-store/tests/node/inventory.test.ts
- tools/test-toolkit/src/backend.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- ci-planner/cli/tests/l1/prebuilt_smoke.rs
- ci-planner/lib/tests/l1/workspace_audit.rs
- scripts/ci/test_companion_suites.py
- scripts/ci/test_diff_scope.py
docs_updated_during_phase_5:
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- ci-planner/tests/fixtures/reference/README.md
- docs/cicd/release-planning.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/dependencies.md
- docs/testing-strategy.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/differential.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/overview.md
- evidence-client/tests/fixtures/qualification/README.md
- evidence-client/tests/fixtures/release-plan/README.md
- scripts/ci/fixtures/pre-push/README.md
- scripts/ci/fixtures/run-records/replay/README.md
- tools/test-toolkit/README.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/os/ci-runners.md
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/rust-testing/test-speed.md
source_files_during_phase_6:
- evidence-client/lib/tests/l1/retention_plans.rs
- ci-planner/lib/tests/l1/decisions.rs
- scripts/ci-push/tests/orchestration.rs
- features/2026-11-06-rust-ci-planner/deployment/export-patches.sh
- features/2026-11-06-rust-ci-planner/deployment/rehearse.sh
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-hunks.patch
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-holdback.patch
docs_updated_during_phase_6:
- CLAUDE.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- ci-planner/docs/installation.md
- docs/topics/ci-cd.md
- docs/cicd/test-inputs.md
- docs/cicd/schema-versions.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/release-planning.md
- evidence-client/README.md
- evidence-client/docs/plan-transport.md
- evidence-client/docs/retention.md
- evidence-client/docs/cutover.md
- evidence-client/docs/operations.md
- evidence-client/docs/cli.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- docs/distribution.md
- docs/dependencies.md
docs_created_during_phase_6:
- ci-planner/docs/operations.md
- ci-planner/docs/dependencies.md
- features/2026-11-06-rust-ci-planner/deployment/README.md
skills_files_updated_during_phase_6:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/os/ci-runners.md
- .claude/skills/os/windows.md
source_code:
- ci-planner/tests/fixtures/reference/capture.py
- ci-planner/tests/fixtures/reference/harness.py
- ci-planner/tests/fixtures/reference/manifest.json
- ci-planner/tests/fixtures/reference/cases/
- ci-planner/tests/fixtures/reference/blobs/
- scripts/ci/test_affected_scope.py
- Cargo.toml
- biscuit-hash/lib/src/lib.rs
- biscuit-hash/lib/src/xx.rs
- scripts/ci-build.rs
- sniff/lib/src/filesystem/repo/detection.rs
- sniff/lib/src/filesystem/repo/mod.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/canonical.rs
- evidence-client/lib/src/canonical/value.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/inventory.rs
- evidence-client/lib/src/plan_contract/release.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/support.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- ci-planner/justfile
- ci-planner/lib/Cargo.toml
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/apply.rs
- ci-planner/lib/src/decisions.rs
- ci-planner/lib/src/diff.rs
- ci-planner/lib/src/discovery.rs
- ci-planner/lib/src/discovery/graph.rs
- ci-planner/lib/src/discovery/paths.rs
- ci-planner/lib/src/discovery/python.rs
- ci-planner/lib/src/doc.rs
- ci-planner/lib/src/error.rs
- ci-planner/lib/src/host.rs
- ci-planner/lib/src/inputs.rs
- ci-planner/lib/src/inputs/scan.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/baseline.rs
- ci-planner/lib/src/policy/environments.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/pyfmt.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/policy/toolchain.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/projection/rows.rs
- ci-planner/lib/src/request.rs
- ci-planner/lib/src/selection.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/readers.rs
- ci-planner/lib/src/selection/release.rs
- ci-planner/lib/src/selection/schedule.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/src/tables/suite_registry.json
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/apply.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/diff.rs
- ci-planner/lib/tests/l1/discovery.rs
- ci-planner/lib/tests/l1/golden.rs
- ci-planner/lib/tests/l1/inputs.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- ci-planner/lib/tests/l1/test_layout.rs
- ci-planner/cli/Cargo.toml
- ci-planner/cli/src/main.rs
- ci-planner/cli/src/output.rs
- ci-planner/cli/src/policy_date.rs
- ci-planner/cli/tests/l1/main.rs
- ci-planner/cli/tests/l1/test_layout.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/build.rs
- ci-planner/lib/src/context.rs
- ci-planner/lib/src/context/framing.rs
- ci-planner/lib/src/admission.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/admission.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/policy.rs
- evidence-client/lib/src/plan_contract/transport.rs
- evidence-client/lib/src/plan_publication.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/storage/plans.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/plans.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/retention/classify.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/plan_publication.rs
- evidence-client/lib/tests/l1/retention_plans.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- schemas/ci-evidence.yaml
- .github/actions/setup-ci-planner/action.yml
- .github/actions/setup-ci-planner/install.py
- .github/distribution/rollout.json
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/area-drift.yml
- .github/workflows/ci.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- ci-planner/lib/src/adapter.rs
- ci-planner/lib/src/adapter/resolve.rs
- ci-planner/lib/src/adapter/verification.rs
- ci-planner/lib/tests/l1/adapter.rs
- docs/deployment.yaml
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/plan_candidates.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/plan_candidates.rs
- just/ci-local.just
- release-plz.toml
- scripts/Cargo.toml
- scripts/ci-build-archive-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/git.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/fixture.rs
- scripts/ci-push/integration/launcher.rs
- scripts/ci-push/integration/main.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/integration/workspace.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/planner.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/git.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/cell_contract.py
- scripts/ci/ci-planner.sh
- scripts/ci/ci_planner_pin.py
- scripts/ci/companion_suites.py
- scripts/ci/distribution.py
- scripts/ci/evidence_cutover.py
- scripts/ci/fixtures/frozen_plans/completion/audit-rows.json
- scripts/ci/fixtures/frozen_plans/completion/biscuit-terminal-cli-l2.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/policy/environments.json
- scripts/ci/fixtures/pre-push/workspace/cargo_metadata.py
- scripts/ci/fixtures/pre-push/workspace/metadata.json
- scripts/ci/real_planner.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_ci_planner_launcher.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_seed.py
- scripts/ci/test_setup_ci_planner.py
- scripts/cross-check.sh
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- claudine/catalog-types/Cargo.toml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/git_inputs/just.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/migration/notes.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/differential/capture.py
- evidence-client/tests/fixtures/qualification/capture.py
- evidence-client/tests/fixtures/release-plan/capture.py
- just/devops.just
- just/distribution.just
- scripts/ci-push-test-tool.rs
- scripts/ci/build_key.py
- scripts/ci/diff_scope.py
- scripts/ci/gate-input-policy.json
- scripts/ci/local_evidence.py
- scripts/ci/plan_fixtures.py
- scripts/ci/post_merge_report.py
- scripts/ci/publish_gaps.py
- scripts/ci/test_artifact_dirs.py
- scripts/ci/test_build_key.py
- scripts/ci/test_inputs.py
- scripts/ci/test_schema.py
- scripts/distribution/run_suites.py
- tools/evidence-store/cli/inventory.ts
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-fail.json
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.canonical
- tools/evidence-store/tests/fixtures/parity/collection-hosted-pass.json
- tools/evidence-store/tests/fixtures/parity/manifest.json
- tools/evidence-store/tests/node/inventory.test.ts
- tools/test-toolkit/src/backend.rs
- ci-planner/cli/tests/l1/prebuilt_smoke.rs
- ci-planner/lib/tests/l1/workspace_audit.rs
- scripts/ci/test_companion_suites.py
- scripts/ci/test_diff_scope.py
- features/2026-11-06-rust-ci-planner/deployment/export-patches.sh
- features/2026-11-06-rust-ci-planner/deployment/rehearse.sh
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-hunks.patch
- features/2026-11-06-rust-ci-planner/deployment/bootstrap-holdback.patch
documentation:
- docs/topics/ci-cd.md
- docs/cicd/test-inputs.md
- .github/ci/README.md
- ci-planner/tests/fixtures/reference/README.md
- .claude/skills/rust-devops/ci-cd.md
- docs/dependencies.md
- ci-planner/README.md
- ci-planner/docs/overview.md
- .claude/skills/os/windows-paths.md
- .claude/skills/os/SKILL.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- docs/cicd/schema-versions.md
- evidence-client/docs/plan-transport.md
- ci-planner/docs/plan-reuse.md
- .github/ci/schemas/README.md
- docs/distribution.md
- docs/releases.md
- scripts/ci/fixtures/pre-push/README.md
- ci-planner/docs/installation.md
- scripts/ci/fixtures/frozen_plans/README.md
- CLAUDE.md
- docs/cicd/release-planning.md
- docs/testing-strategy.md
- evidence-client/README.md
- evidence-client/docs/cutover.md
- evidence-client/docs/differential.md
- evidence-client/tests/fixtures/qualification/README.md
- evidence-client/tests/fixtures/release-plan/README.md
- scripts/ci/fixtures/run-records/replay/README.md
- tools/test-toolkit/README.md
- .claude/skills/os/ci-runners.md
- .claude/skills/rust-testing/test-speed.md
- docs/cicd/evidence-ingestion.md
- evidence-client/docs/operations.md
- ci-planner/docs/operations.md
- ci-planner/docs/dependencies.md
- features/2026-11-06-rust-ci-planner/deployment/README.md
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/os/windows.md
phase_result:
  phase: 6
  status: complete
  checks:
  - command: just test (ci-planner)
    outcome: passed
    evidence: 746 tests passed, none at or above 5 s
  - command: just lint (ci-planner)
    outcome: passed
    evidence: clean
  - command: just reference-replay
    outcome: passed
    evidence: 24 tests passed
  - command: just test (evidence-client)
    outcome: passed
    evidence: 1267 passed, 2 skipped, none at or above 5 s
  - command: just lint (evidence-client)
    outcome: passed
    evidence: clean
  - command: just check-tier-coverage ci-planner / evidence-client
    outcome: passed
    evidence: 0 stranded
  - command: dependent checks (repo-deps clippy + orchestration tests, just test test-toolkit, darkmatter narrowed cell)
    outcome: passed
    evidence: clippy clean; 78 passed; 620 passed, 4 skipped; 2 passed
  - command: deployment/export-patches.sh and deployment/rehearse.sh
    outcome: passed
    evidence: every step PASS cold (633 s) and warm (457 s); trees bootstrap 0c788fab84, cutover eb65a5bd04
implemented: true
---

# Implementation Log for 2026-11-06-rust-ci-planner (6 phases)

## Phase 1

Phase 1 freezes the planning contract: the rule, caller and test inventory, a
self-contained reference corpus replayed against the Python planner without a
live service, and the current planning rules in `docs/`.

### Reference scope and baseline

- **Handoff tree.** Rule 1 asks for the landed R2 handoff. In this checkout
  that is the branch `feat/fuzz-infra-release`, whose commit `b20d8408b`
  (`ci(repo): roll out the R2 evidence pipeline`) and its successors carry
  the landed post-merge schedule: `.github/ci/environments.json` schedules
  `windows-latest` and `wsl2-ubuntu` on `push` and `workflow_dispatch`.
  `main`'s tip at capture (`e94a4a2ea`) still schedules them on `schedule`, so
  `main` is **not** the baseline. The reference head is `8c245898a`.
- **Reference planner.** The working tree carries uncommitted edits to
  `scripts/ci/affected_scope.py`, `schema.py`, and `test_affected_scope.py`
  (release comparison and distribution work already on this branch, not
  made by this phase). The corpus therefore names each planner file by Git
  blob and SHA-256 of the bytes it read, in
  `ci-planner/tests/fixtures/reference/manifest.json` (`reference.files`,
  `reference.uncommitted_reference_files`). The digests in that manifest are
  the frozen reference; `--check` reports any drift.
- **Exact active versions.** Resolved plan: written version 10, readable 10
  and 11 (11 is the reporting generation the activation selects); build key 1
  (`build_key.KEY_SCHEMA_VERSION`); environment table 3; anchor input 1;
  release packages 1; scope receipt 1 (the note transport this feature
  retires). Evidence verifier: `evidence-client` 0.1.0 (lib and CLI).
  Gate-input policy: `scripts/ci/gate-input-policy.json`, SHA-256
  `22cbca4836d7d60adbccf7a7579a86fdba3eec45521b47dd52ad0246e5a020dc`, which is
  exactly `git_inputs/policy.rs::policy_digest` (SHA-256 of the file bytes).
  Policy date for every case: 2026-11-25.
- **Live prerequisites observed.** `.github/ci/evidence-authority.json` says
  `notes` ("Bootstrap and migration staging"), and `evidence_client.py
  authority` on this host reports `paused` (the committed state at main's
  tip is unreadable here). There is no `.github/ci/evidence-client-pin.json`.
  Rule 1 requires R2 authority for *deployment*, not for implementation, so
  this does not block Phase 1; it stays on the Phase 6 production checklist.
  `.github/workflows/evidence-client-bootstrap.yml` still exists and still
  calls the planner with `--release-packages-file` (line 131).

### Predecessor interfaces this port consumes

| Interface | Where | Used for |
| --- | --- | --- |
| `VerificationRequest`, `VerificationResult`, `CellState` | `evidence-client/lib/src/qualification/mod.rs:59,344,204` | Rule 9 bound decisions |
| `put_plan`, `get_plan`, `PLAN_SIZE_LIMIT` (8 MiB) | `evidence-client/lib/src/storage/plans.rs`, `qualification` | Rule 10 selection bytes |
| inbox manifest and transport | `evidence-client/lib/src/inbox/manifest.rs`, `inbox_transport.rs` | Rule 11 selection attachment |
| anchors (`evidence-client anchors read --event push`) | `evidence-client/lib/src/anchors*`, `ci.yml` scope job | Rule 8 per-anchor groups |
| retention rounds and supersession | `evidence-client/lib/src/retention*` | Rule 12 plan sweep |
| authority and activation (`evidence_client.py authority`, `activation`) | `scripts/ci/evidence_client.py`, `evidence-client/lib/src/activation.rs` | Rule 10 authority gate |
| gate-input policy digest | `evidence-client/lib/src/git_inputs/policy.rs:55` | Rule 6 digest match |
| canonical JSON and identity | `evidence-client/lib/src/canonical*` | Rule 4 canonical bytes |

`evidence-client/lib/src/plan_contract.rs` does not exist yet (Phase 2), and
`sniff` has no public `package_area_from_manifest_dir`; the rule is the
private `make_package_area` in `sniff/lib/src/filesystem/repo/detection.rs`.

### Reference corpus

Location: `ci-planner/tests/fixtures/reference/` (`README.md`, `capture.py`,
`harness.py`, `manifest.json`, `cases/<name>/{case.json,plan.json,stdout.json}`,
`blobs/`). 19 cases: 17 on real commits of the handoff branch, whose table carries
the landed push schedule, and 2 on a synthetic two-package workspace. 17
produce a plan; 2 are refusals. Every case replays
byte-identically with `PATH=/nonexistent` (no Git, Cargo, or network):
`python3 -I ci-planner/tests/fixtures/reference/capture.py --check` → 19 `ok`
in 28 s. Mutating one input (WSL2's `events` in the stored table) or removing
the `cargo metadata` tape makes the replay fail with named differences, so
the check is load-bearing.

| Case | Request (argv form) | Covers |
| --- | --- | --- |
| `pr-docs-hook` | hook PR form, `--arguments-file` | documents select only readers; legacy stdout |
| `pr-darkmatter-ci` | `ci.yml` PR form, lists in argv | source ownership; Linux dependents check |
| `pr-claudine-all-os` | `--all-environments`, argument file | six deletions and renames; four environments |
| `push-tooling` | push, argument file | Just recipe and tooling are no blanket trigger |
| `pr-feature-resolved` | PR, `--resolved-plan` | 82 paths with a rename (`R093`) |
| `push-darkmatter-proven` | push, `--proven-event pull_request` | real a816f1447 shape |
| `post-merge-full-recovery` | `--full-recovery-anchors api-failure`, authority `paused` | missing-anchor full coverage |
| `post-merge-certified-anchor` | `--anchors`, generation 11, authority `r2`, fixed verifier | per-anchor diff; 72 inherited Windows cells |
| `post-merge-reopened-cell` | same, verifier blocks `biscuit-file` L1 on Windows | inherited cell reopens and executes |
| `dispatch-full` | `--all --resolved-plan` (promotion form) | full workspace |
| `seed-windows-wsl2` | `--all --environment windows-latest --environment wsl2-ubuntu` | explicit seed subset; Linux joins cell-less |
| `release-readiness` | `--release-packages-file` (`evidence-client-cli`, `sniff`) | readiness list and eligibility |
| `release-guard-rejected` | `--release-comparison` + guard verdict `rejected` (exit 1) | guard refusal keeps ordinary scope, records verdict |
| `release-guard-error` | same, guard exits 2 | `unavailable` comparison keeps ordinary scope |
| `apply-hook-evidence` | `--apply-to` + accepted cells + rejections | carried-plan overlay reads no checkout |
| `refuse-environment-without-all` | `--environment` without `--all` | usage error, exit 2, no plan |
| `refuse-malformed-anchors` | anchor document repeating an environment | located error, exit 1, no plan |
| `a816f1447-proven-push` | synthetic two-package workspace, proven push | corrected behavior of a816f1447 |
| `a816f1447-unproven-push` | same, unproven push | exactly one Linux check with `dependents: ["beta-app"]` |

**Expected corrected behavior of historical bugs** (the corpus freezes the
repaired output, never the failing one):

- *a816f1447* (pushes to `main` failing `cell-contract-mismatch: the plan knows
  no environment 'ubuntu-latest'`): on a push its pull request proved, Linux
  owns no cells, so no dependents check is planned. Frozen output of
  `a816f1447-proven-push`: `proven_environments` = macOS; `producing_environments`
  = Linux for WSL2; cells only on Windows and WSL2 L1; builds `alpha-core` on
  Linux consumed by WSL2 only, and on Windows; rows `test: 1, wsl: 1`, no
  `check`; `reverse_dependencies` still `["beta-app"]`. The real-tree
  equivalent, `push-darkmatter-proven`, has the same shape. Linux appears as a
  producer, not as proven, because WSL2 needs its archive.
- *PR 92/93* (BSD `xargs` split a 5,439-argument diff and lost `--deleted`):
  the argument-file form is used by the hook cases, with deletions and renames.
- *PR #39* (a lockfile or manifest edit escalated to the whole workspace):
  `push-tooling` and `pr-feature-resolved` change tooling and manifests and stay
  source-driven.

**Determinism and trust boundaries.** The harness pins `date.today()` (a
`date` subclass that still accepts real TOML dates), clears the environment to
the pinned set, points `CARGO_HOME` at an empty directory (the planner's
replacement scan reads it), and sets `BISCUIT_EVIDENCE_CLIENT` to a name that
only the fixed answers serve, so no real verifier can run. Absolute paths are
folded to `{root}`, `{out}`, `{repo}`, and `{ci-build}`. `subprocess.Popen` is
refused outside `subprocess.run`; the planner uses it only for a conforming
comparison's changelog search (`committed_reader`), which no case reaches,
so that branch stays covered by the synthetic `ReleaseComparisonTests`.

**Inputs are minimized and proven equivalent.** The test-input search reads
5,800–8,600 files on a documentation or refactor change (227 MB on the
first attempt). Capture stores Markdown as its `::file` lines only and a
non-matching Rust file as its module declarations, the attributes above them,
and its test markers, then replays the minimized case and keeps it only when
byte-identical (every case passed at the first, `structure`, level). The
corpus is 2,426 blobs: 60 MB on disk, about 10 MB as compressed Git objects
(measured with `gzip -9` over the tree: 10.2 MB). The `ci-build key` tapes
(request material and keys) double as build-key golden vectors for Phase 2.

**Retained assertions and redundancy.** 52 source methods (180 at run time)
of `test_affected_scope.py` read the real workspace; the corpus is their
replacement, while the 497 hermetic synthetic methods stay as focused Rust
cases (test map below). `PlannerReferenceCorpusTests` (one test per manifest
case) now guards the Python reference until Phase 5 removes it.

### Input Robustness Matrix: loaders and planned cases

The plan's default outcome: every invalid shape produces a located public
error before any dispatch or publication from that input; a bad remote
candidate produces a located miss and a fresh calculation. Versions are
checked before fields. The table lists each loader or shared validator, its
current Python owner (the reference the corpus freezes), the Rust owner, the
exceptions to the default, and where the cases land. Cells are tested once per
validator; each field wired to a validator gets one control and one invalid
mutation; each CLI loader gets one good and at most two invalid wiring cases.

| Loader or validator | Python reference | Rust owner (phase) | Exceptions to the default | Cases |
| --- | --- | --- | --- | --- |
| Shared strict JSON | `schema.loads_strict` | `evidence_client::canonical::load_strict` through `plan_contract` (2) | none: duplicate keys at any depth, BOM, bad UTF-8, trailing or concatenated values, NaN/Infinity, comments, trailing commas, and over-limit bytes or depth all fail | full shape suite once through a public plan parse; then one control and one mutation each for Cargo stdout, `environments.json`, `sidecars.json`, gate policy, anchors, proof, inbox, context, conflict marker, plan, release list, compatibility report, and pin |
| TOML | `tomllib` in `load_skip_policy`, `rust_channel`, release config, manifests read directly | `toml` strict parser in `policy.rs` (2) | absent or zero-byte `ci-baseline.toml` is the empty skip policy; a supported-version document with no entries is valid; Cargo stays the authority for workspace manifests | duplicate key, table redefinition, trailing garbage, valid comment and date controls |
| Identifiers, paths, digests, scalars | `schema._sha`, `_keys`, `validate_expiry`, `normalized_path` | `plan_contract` and `policy.rs` (2) | approval expiry is valid through the named day; zero is valid for counters and for an empty diff; stored immutable objects need a positive length | absent, `null`, wrong type, empty; digest length and case; enum values; date shape; repo-relative containment |
| Optional and defaulted fields | `validate_package_ci`, `load_environments` | `policy.rs` (2) | absent package CI fields take `validate_package_ci` defaults; absent, empty, or historical `null` environment `events` means every event; lookup proof slots that do not apply and an absent next boundary are explicit `null`; a missing applicable proof stays unproved | absent versus `null` per field |
| Collections and records | `schema.validate_resolved_plan`, `member_dependency_graph`, `read_release_packages` | `plan_contract`, `discovery.rs` (2) | zero release candidates is an empty release plan; zero cells, zero rows, and a verified zero-decision request are valid | wrong whole type, one bad member, all bad, missing, `null`, empty; duplicate cells, list keys, package ids; bad cross-references; companion records checked before launch |
| NUL argument framing | `expand_arguments_file`, `diff_scope.parse_name_status` | gix diff module and CLI (2), retained `diff_scope.py` for worktree previews | one terminator after the last record is valid; an empty diff is `--` alone | spaces, newline, leading hyphen, deletions, rename sources; truncated record, missing operand, bad decoding, unsupported path |
| Evidence and retention responses | `evidence_client.verify`, `client_blockers` | `evidence-client` inbox and retention (3) | a missing candidate is a miss; a valid empty inventory is a complete sweep that found nothing; unknown contents or references keep the objects | missing, corrupt, partial listing, absent provenance, unauthorized, stale ETag; reuse R2's inbox tree matrix with a selection-only control |
| Configuration and execution constraints | `read_prohibitions`, `evidence_authority` | shared authority and credential loader; constraints in the planner request (2, 4) | wholly unset credentials leave storage unconfigured and keep eligible inbox reads; a missing constraints store means no bans | partial or conflicting credential families; known, expired, and malformed bans through the planner request, then once through the local check command |

Smell audit for Phase 2: `#[serde(default)]` on a load-bearing field,
`Option<T>` where absent and `null` differ, `filter_map(.. as_str())`,
`unwrap_or_default()`, and `.ok()` on a load-bearing parse.

### Live-policy, compatibility, and dead-code inventory

Produced by a read-only inventory pass over the working tree and spot-checked (for example, `calculate_scope` never calls its `differ`, `reader`, `base_lockfile`, or `base_ref` parameters). Line numbers are those of the reference planner named in the corpus manifest.

Snapshot of the working tree at `/Volumes/coding/rusty-biscuit` on 2026-11-25
(branch `feat/fuzz-infra-release`, uncommitted edits included). Every line number
was read from the files as they are now. "AS" = `scripts/ci/affected_scope.py`,
"TAS" = `scripts/ci/test_affected_scope.py`, "TRP" = `scripts/ci/test_resolved_plan.py`.

#### Section A: Rule inventory by function

| Function(s) | Concern | Class | Rust owner | Evidence |
| --- | --- | --- | --- | --- |
| module tables: `GATES`, `GLOBAL_PATHS*`, `ORCHESTRATION_*`, `LOCKFILE_PATH`, `CI_RECIPES_*` (AS:72-144, loaded from `gate-input-policy.json` AS:79-80) | changed inputs | live policy | evidence-client `git_inputs/policy.rs` (already embeds the JSON); planner needs only `GATES` | read by `local_evidence.py:178-183,235-236`; planner scheduling reads none except `GATES` |
| module tables: `SUITE_REGISTRY` (AS:195), `SUITE_OWNER_PREFIXES/PATHS` (AS:341-346), `ARCHIVE_GUARD_*` (AS:419-497), `KNOWN_*`, `CI_FIELDS`, target-kind tables, budgets | compile & test coverage | live policy | policy.rs / inputs.rs | `companion_suites.py:214,223,227`; `ci_workflow_contracts.rs:6593-6771` greps them in AS source |
| `tomllib` import fallback (AS:41-50; guards AS:815, AS:2147) | loading | compatibility | retire | exists so `companion_suites.py:56` (3.9 hosts) and `local_evidence.py:45` importers load AS; Rust uses `toml` |
| `load_metadata` | loading | live policy | discovery.rs | main:7474; `test_completion.py:1554` |
| `validate_expiry` | gaps & skips | live policy | policy.rs | load_skip_policy:855, load_environments:995, validate_package_ci:1503 |
| `load_skip_policy`, `applicable_skip_entries` | gaps & skips | live policy | policy.rs | calculate_scope:5613 (baseline snapshot, `content_hash` via build_key AS:877) |
| `load_environments` | event scheduling | live policy | policy.rs | main:7472; TRP, `test_completion.py:1555` |
| `validate_build_contracts`, `_validate_runtime_predicates`, `_validate_producer_contract`, `_validate_compatibility` | compile & test coverage | live policy | policy.rs | load_environments:1011 -> 1048/1055/1077 |
| `build_contract` | compile & test coverage | live policy | policy.rs | derive_build_records:3838,3859 |
| `archive_producers`, `producer_of`, `native_environments` | compile & test coverage | live policy | policy.rs | archive_builds:4046, build_owner_matrix:4069; archive_demand:3895, classify_preflight:6519; package_cells:3501 |
| `capability`, `capability_gap`, `backend_hostable` | gaps & skips | live policy | policy.rs | many (load_environments:906+); gap_record:3091; package_cells:3595 |
| `companion_counts_problems`, `validate_suite_registry` | compile & test coverage | live policy | policy.rs | validate_suite_registry:1377; validate_package_ci:1624, calculate_scope:5184 |
| `validate_native_map` | dependencies | live policy | policy.rs | validate_package_ci:1505 |
| `validate_package_ci` | loading | live policy | policy.rs | package_ci_policy:1844 |
| `load_sidecars`, `validate_sidecars`, `validate_archive_includes`, `validate_source_inputs` | compile & test coverage | live policy | policy.rs | validate_sidecars:1778; validate_package_ci:1608-1610 |
| `missing_tier_sidecars` | compile & test coverage | unreachable | retire (or policy.rs test helper) | only callers TAS:7428-7466; no production caller |
| `package_ci_policy` | loading | live policy | policy.rs | main:7476; validate_source_inputs:1795 |
| `workspace_packages` | loading | live policy | discovery.rs | main:7476,7495; calculate_scope:5050; validate_no_shadow_workspaces:2570 |
| `package_area` | dispatch | live policy | sniff | calculate_scope:5219,5334, select_test_inputs:6392; replicates private `sniff` `make_package_area` (detection.rs:1432) |
| `area_slug` | dispatch | live policy | projection.rs | legacy_scope_document:6682; `post_merge_report.py:802`; Rust twin `evidence-client/lib/src/anchors/evaluate.rs:71` |
| `package_has_tests` | compile & test coverage | live policy | inputs.rs | calculate_scope:5250 |
| `manifest_directory`, `declared_target_kinds` | dependencies | live policy | discovery.rs | calculate_scope:5219,5242,5341; select_test_inputs:6392,6402; reconcile_selected_dependents:4755 |
| `uncovered_target_kinds`, `check_arguments` | compile & test coverage | live policy | selection.rs | package_cells:3494; calculate_scope:5280, archive_guard_only_selection:6190, compile_guard_owner:6241 |
| `dependent_seam` | dependencies | live policy | selection.rs | merge_selections:4339, reconcile_selected_dependents:4673+ |
| `package_directories` | changed inputs | live policy | inputs.rs | source_paths_by_package:2982 |
| `_GraphEntry`, `_GraphNode`, `_graph_error`, `_expect`, `_expect_strings`, `_MemberGraphBuilder`, `_reject_member_replacements`, `_solve_member_graph`, `member_dependency_graph` | dependencies | live policy | discovery.rs | member_dependency_graph <- load_metadata:680, build_closure:2521, calculate_scope:5072 |
| `reverse_dependency_map`, `direct_dependents` | dependencies | live policy | discovery.rs | calculate_scope:5148,5150 |
| `is_package_source_path` | changed inputs | live policy | inputs.rs | source_paths_by_package:2988, test_input_references:6304,6331, validate_source_inputs:1814 |
| `build_closure` | dependencies | live policy | discovery.rs | native_closure:5885, closure_directories:5913 |
| `validate_no_shadow_workspaces` | loading | live policy | discovery.rs | main:7475 |
| `normalized_path` | changed inputs | live policy | inputs.rs | source_paths_by_package:2986, suite_owner_paths:3019, change_inventory:6058, normalized_paths:6075 |
| `is_global_path` | changed inputs | unreachable | retire | only caller gate_triggers:2834 (itself dead) |
| `diff_against`, `read_at_ref` | changed inputs | unreachable | retire | passed as `differ`/`reader` at main:7505-7506 into calculate_scope, whose body never calls them; live only inside dead gate_triggers/global_trigger/just_change_gates |
| `diff_changes_more_than_comments` | changed inputs | unreachable | retire | only gate_triggers:2838; tests TAS:582-586 |
| `is_just_path` | changed inputs | unreachable | retire | only gate_triggers:2841 |
| `parse_just_recipes`, `just_recipe_closure` | changed inputs | live policy (gate-input identity, not scheduling) | evidence-client `git_inputs/just.rs` (port exists); retained Python while `local_evidence.py` lives | `local_evidence.py:231,238`; in AS only just_change_gates:2791-2812 (dead) |
| `just_sources` | compile & test coverage | live policy | policy.rs | validate_package_ci:1641 (registered `just` recipe check); just_change_gates:2788 (dead) |
| `just_change_gates` | changed inputs | unreachable | retire (oracle lives in `git_inputs/just.rs`) | only gate_triggers:2844; tests TAS:8295, `test_evidence_reuse.py:461` |
| `gate_triggers` | changed inputs | unreachable | retire | only global_trigger:2868; AS:116 is a comment; no test or external caller |
| `global_trigger` | changed inputs | unreachable | retire | only TAS:44,590,744,746; AS:2586 is a comment |
| `parse_lockfile`, `lockfile_impacted_names` | dependencies | unreachable | retire | lockfile_impacted_names has no caller in AS; only TAS:47-48,2104,2108 |
| `source_paths_by_package` | changed inputs | live policy | inputs.rs | calculate_scope:5116, suite_owner_paths:3012 |
| `suite_owner_paths` | changed inputs | live policy | inputs.rs | calculate_scope:5146 |
| `changed_package_ids` | changed inputs | unreachable | retire | no caller anywhere (AS:330 is a comment); returns `(…, False)` vestige of lockfile flag |
| `feature_args` | compile & test coverage | live policy | selection.rs | calculate_scope:5267, select_test_inputs:6417,6428; mirrored by `test_inputs.py:274` |
| `gap_record` | gaps & skips | live policy | selection.rs | package_cells:3564,3604,3615 |
| `whole_environment_evidence` | constraints | compatibility (no production input) | apply (or retire) | calculate_scope:5409, apply_accepted_cells:5802; fed only by `--accepted-environment`, passed only in TAS:12132,13381 |
| `direct_command_evidence` | compile & test coverage | compatibility (generation switch 10 vs 11) | selection.rs | cell_evidence:3194, package_cells:3451 |
| `dependent_seam_reason`, `seam_native` | dependencies | live policy | selection.rs | package_cells:3496, reconcile_selected_dependents:4724,4747; calculate_scope:5296 |
| `never_reusable` | compile & test coverage | live policy | selection.rs | cell_evidence:3191, package_cells:3397,3452, reconcile_selected_dependents:4738 |
| `cell_evidence`, `check_evidence`, `mark_reused` | compile & test coverage | live policy | selection.rs (shared with apply) | apply_accepted_cells:5751,5819,5822; project_cell:3307,3309; `local_evidence.py` docs only |
| `mark_known_failure` | post-merge | live policy | apply | apply_accepted_cells:5810 (blocking `failure` kind from ci.yml:893/900) |
| `project_cell` | constraints | live policy | selection.rs | package_cells:3394,3472; calculate_scope:5421,5473,5504 |
| `companion_records` | compile & test coverage | live policy | policy.rs | package_cells:3489,3557, policy_record:3678; `companion_suites.py:223` |
| `package_cells` | compile & test coverage | live policy | selection.rs | calculate_scope:5257, reconcile_selected_dependents:4772, test_input_only_cells:6454 |
| `estimate_jobs` | dispatch | live policy | projection.rs | outcome_fields:5724 |
| `policy_record` | dispatch | live policy | projection.rs | legacy_scope_document:6691 (scope.json policy read by ci-rollup) |
| `rust_channel`, `lockfile_digest`, `build_identity`, `compatibility_reason`, `derive_build_records` | compile & test coverage | live policy | selection.rs (keys via biscuit-hash) | derive_build_records:3827-3867; calculate_scope:5564,5632; inherited_candidates:4443 |
| `archive_demand`, `fresh_output_guards` | compile & test coverage | live policy | selection.rs | derive_build_records:3820; calculate_scope:5549, apply_accepted_cells:5761 |
| `requirement_row`, `reporting_only_records` | compile & test coverage | live policy (generation 11 only) | selection.rs | calculate_scope:5544,5523 |
| `prune_build_records` | compile & test coverage | live policy | apply | apply_accepted_cells:5825 |
| `archive_builds`, `build_owner_matrix`, `guard_owner_accounting` | dispatch | live policy | projection.rs | build_owner_matrix:4090; legacy_scope_document:6671; calculate_scope:5663, apply_accepted_cells:5842 |
| `fresh_output_guard_demand` | compile & test coverage | live policy + compatibility (historical generations 7-9, AS:4151-4161) | projection.rs | build_owner_matrix:4057,4073; TRP 6 uses |
| `build_slices` | dispatch | live policy | projection.rs | legacy_scope_document:6672,6695 |
| `environment_events`, `schedule_environments` | event scheduling | live policy (`proven_event` branch unreachable) | selection.rs | schedule_environments:4258; calculate_scope:5076, full_recovery_anchor_input:4921 |
| `producing_environments` | event scheduling | live policy | selection.rs | calculate_scope:5082,5638 |
| `merge_selections` | post-merge | live policy | selection.rs | calculate_scope:5439 (anchor groups) |
| `coverage_contract`, `required_contracts`, `contract_cells` | post-merge | live policy | selection.rs | apply_policy_delta:4567,4596,4651; calculate_scope:5450 |
| `inherited_candidates`, `inherited_probe`, `inherited_blockers` | post-merge | live policy | selection.rs | calculate_scope:5451-5486; apply_policy_delta:4580,4652 |
| `evidence_authority` | post-merge | live policy | selection.rs (reads activation via evidence-client lib) | inherited_blockers:4504 (honors `BISCUIT_CI_EVIDENCE_AUTHORITY`, ci.yml:811); main:7489 only under `--artifact-repo` |
| `client_blockers` | post-merge | live policy | selection.rs (in-process evidence-client verify) | inherited_blockers:4513 (r2) |
| `apply_policy_delta` | post-merge | live policy | selection.rs | calculate_scope:5015,5465; reconcile_selected_dependents:4677 |
| `reconcile_selected_dependents` | dependencies | live policy | selection.rs | calculate_scope:5382,5468; merge_selections:4329; apply_policy_delta:4585 |
| `anchor_row`, `coverage_anchor_groups`, `full_recovery_anchor_input` | post-merge | live policy | selection.rs | calculate_scope:5446; main:7480,7483 (ci.yml `--anchors`/`--full-recovery-anchors`) |
| `git_changes` | changed inputs | live policy | gix committed-diff module | coverage_anchor_groups:4853, release_diff:7420,7435, main:7494; uses `diff_scope.parse_name_status` AS:4841 |
| `calculate_scope` | event scheduling | live policy | selection.rs | main:7498; `test_completion.py:1564`; TRP; params `differ`,`reader`,`base_lockfile`,`base_ref` are dead |
| `attach_rows`, `outcome_fields` | dispatch | live policy | projection.rs | calculate_scope:5566,5664; apply_accepted_cells:5829,5834 |
| `apply_accepted_cells` | dispatch | live policy | apply | main:7462 (`--apply-to`); `evidence-client/tests/fixtures/differential/capture.py:518` |
| `non_gating_package_record` | dispatch | live policy | selection.rs | calculate_scope:5238 |
| `native_closure`, `closure_directories` | dependencies | live policy | selection.rs | calculate_scope:5288,5337; select_test_inputs:6437; seam_native:3158 |
| `area_records` | dispatch | live policy | projection.rs | calculate_scope:5595 |
| `change_bucket`, `change_inventory`, `normalized_paths` | changed inputs | live policy | inputs.rs | calculate_scope:5312,5592; `test_*` 5 files; Rust reader `scripts/ci-change-inventory.rs` |
| `archive_guard_eligible`, `archive_guard_triggered`, `archive_guard_selection_reason` | changed inputs | live policy | inputs.rs (archive guard inputs) | calculate_scope:5185, archive_guard_only_selection:6167 |
| `archive_guard_only_selection`, `archive_guard_lint_reason`, `compile_guard_owner` | compile & test coverage | live policy | selection.rs | calculate_scope:5332,5336; reconcile_selected_dependents:4685,4766 |
| `worktree_reader`, `committed_reader` | changed inputs | live policy | inputs.rs (committed reader over gix) | calculate_scope:5125; changelog_input:7319 |
| `declared_source_inputs`, `test_input_references`, `markdown_documents` | changed inputs | live policy | inputs.rs | calculate_scope:5121,5127; changelog_input:7308,7320,7323 |
| `select_test_inputs`, `test_input_only_cells` | compile & test coverage | live policy | selection.rs | calculate_scope:5163,5356; select_test_inputs:6399 |
| `classify_preflight` | dispatch | live policy | projection.rs | outcome_fields:5699 |
| `row_sets`, `enforce_output_budgets` | dispatch | live policy | projection.rs | attach_rows:5678-5682, legacy_scope_document:6681; `test_completion.py:1581` |
| `legacy_scope_document` | dispatch | live policy (scope.json for ci.yml and ci-rollup) | projection.rs | main:7544; `local_evidence.py:2026` (scope-verify) |
| `expand_arguments_file` | CLI | live policy | CLI adapter | parse_args:6918; `review.rs:582` passes `--arguments-file` |
| `parse_args` | CLI | live policy | CLI adapter | main:7448 |
| `read_release_packages`, `release_eligible_packages` | release readiness | live policy | selection.rs (+ CLI reader) | main:7451,7523; release-publication.yml:171, evidence-client-bootstrap.yml:131, `release_path.py:2578` |
| `read_accepted_cells`, `read_evidence_rejections` | dispatch | live policy (apply path) | CLI adapter / apply | main:7455-7456; ci.yml:935-936, `review.rs:637-640`, ci-local.just:481-482 |
| `read_known_failures` | post-merge | unreachable in production | retire | main:7467 via `--failure-decision`; only TRP:1764; ci_workflow_contracts.rs:11146 asserts ci.yml never passes it |
| `read_blocking_evidence` | post-merge | live policy | CLI adapter / apply | main:7468, apply_accepted_cells:5753; ci.yml:893,900,935 |
| `read_prohibitions` | constraints | live policy | CLI adapter / policy.rs | main:7509; ci-local.just:329 `--constraints` |
| `read_release_comparison`, `changelog_input`, `release_comparison`, `release_diff`, `git_is_ancestor` | release readiness | live policy | selection.rs (+ gix module for ancestry) | main:7495,7497; ci.yml:755-756, `release_path.py:2565` |
| `main` | CLI | live policy | CLI adapter | `__main__` AS:7550 |
| `test_inputs.normalize` | changed inputs | live policy | inputs.rs | validate_source_inputs AS:1809 |
| `test_inputs.transcluded`, `transcluding_documents` | changed inputs | live policy | inputs.rs | test_inputs.py:256; test_input_references AS:6308; TAS:9019 |
| `test_inputs.targets_from_metadata`, `scan`, `Target`, `Reference`, `REPOSITORY_ROOTS` | changed inputs | live policy | inputs.rs | AS:6311,6313,5094,6279; TAS:885,8619-8620 |
| `build_key.planned_keys`, `planned_key`, `helper_command`, `_candidates`, `reset_helper_cache`, `KEY_SCHEMA_VERSION`, `HELPER_ENV` | compile & test coverage | live policy | biscuit-hash (drop the `ci-build key` subprocess) | AS:877,3732,3847; TRP:1401; `test_build_key.py`; hashes via `scripts/ci-build.rs:599` `planned_key` |
| `diff_scope.parse_name_status`, `arguments`, `main` | changed inputs | live policy | gix committed-diff module (`scripts/ci-push/git.rs:139` already emits the same bytes) | AS:4841; CLI ci.yml:737, ci-local.just:415; parity `scripts/ci-push/tests/git.rs:412` |
| `schema.validate_resolved_plan` | loading | live policy | evidence-client plan_contract; retained Python (completion/schema) | AS 6 calls; also constraints, hosted_observations, local_evidence, observation_notes, post_merge_report, release_path, reuse_validation |
| `schema.canonical`, `schema.loads_strict`, `schema.is_version`, `schema.identity` | loading | live policy | evidence-client plan_contract; retained Python | AS 6/8/4/2 calls; 7-12 other `scripts/ci/*.py` users each |
| `schema.validate_anchor_input`, `known_failure_problems`, `blocking_evidence_problems`, `release_verdict_problems` | post-merge / release readiness | live policy (known_failure_problems: unreachable with `--failure-decision`) | evidence-client plan_contract | AS is the only production caller of each |
| `schema.RESOLVED_PLAN_SCHEMA_VERSION` (10), `REPORTING_PLAN_SCHEMA_VERSION` (11), `READABLE_PLAN_SCHEMA_VERSIONS`, `HISTORICAL_PLAN_SCHEMA_VERSIONS` (7,8,9), `HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION` (9) | loading | live policy | evidence-client plan_contract (already in `contracts.rs:96-108`) | schema.py:137-148; see version checks list below |

#### Section B: Caller inventory

##### Planner CLI invocations (`affected_scope.py`)

| Caller (file:line) | What it uses | Kind | Phase-4/5 disposition |
| --- | --- | --- | --- |
| `.github/workflows/ci.yml:403` (promote job) | `--all --resolved-plan [--plan-generation 11] --base 0… --head --plan-out` | production | switch to ci-planner CLI |
| `.github/workflows/ci.yml:752-758,811-815` (scope job) | `--repo --plan-out --base --head --event [--all-environments] [--plan-generation]`; `--all`; `--anchors`; `--full-recovery-anchors`; diff tail from `diff_scope.py`; `BISCUIT_CI_EVIDENCE_AUTHORITY` env | production | switch to ci-planner CLI |
| `.github/workflows/ci.yml:755-756` | trusted release planner path `$RUNNER_TEMP/release-trusted/...affected_scope.py` + `--release-comparison --release-guard` | production | switch to ci-planner CLI (trusted binary path) |
| `.github/workflows/ci.yml:933-937` | `--apply-to --accepted-cells --evidence-rejections [--blocking-evidence] [--plan-generation] --plan-out` | production | switch to ci-planner CLI (`apply`) |
| `.github/workflows/release-publication.yml:171` | `--release-packages-file --head --plan-out` | production | switch to ci-planner CLI |
| `.github/workflows/evidence-client-bootstrap.yml:131-134` | `--release-packages-file --base 0… --head --plan-out` | production | switch to ci-planner CLI |
| `scripts/ci-push/review.rs:559-584` (`--event … --plan-out --base --head [--all or --arguments-file]`, generation args) | planning seam of the pre-push hook | production | in-process library |
| `scripts/ci-push/review.rs:633-644` | `--apply-to --accepted-cells --evidence-rejections --resolved-plan --plan-out` | production | in-process library (`apply`) |
| `just/ci-local.just:391` | `--apply-to PLAN` (projection only, `--plan-in`) | tooling | switch to ci-planner CLI |
| `just/ci-local.just:396,436` | `--plan-out --constraints [--resolved-plan] [--plan-generation] [--all]` + diff tail | tooling | switch to ci-planner CLI |
| `just/ci-local.just:480-484` | `--apply-to --accepted-cells --evidence-rejections --resolved-plan --plan-out` | tooling | switch to ci-planner CLI |
| `scripts/cross-check.sh:488-490` | `--all --resolved-plan [--plan-generation] --base --head` | tooling | switch to ci-planner CLI |
| `scripts/ci/seed.py:192` (via `justfile:211` `just ci-seed`) | `--all --environment X... --resolved-plan [--plan-generation] --plan-out` | tooling | switch to ci-planner CLI |
| `scripts/ci/release_path.py:2548` (`_run_planner`, called at 2565 and 2578) | `--repo --resolved-plan [--plan-generation]` + `--event push --base --head --release-comparison --release-guard --plan-out` or `--head --release-packages-file --plan-out` | production (release-publication.yml:148-166 and bootstrap) | switch to ci-planner CLI |
| `scripts/ci/evidence_cutover.py:350` | `--all --base 0… --head --plan-out` | tooling | switch to ci-planner CLI |
| `scripts/ci/test_post_merge_report.py:1692` | `--apply-to --accepted-cells --resolved-plan --plan-out` | test | switch to ci-planner CLI |
| `scripts/ci-rollup-tests.rs:4927` | runs real planner end to end | test | switch to ci-planner CLI (or library) |
| `scripts/ci-build-archive-tests.rs:2835,2973` | runs real planner for build keys | test | switch to ci-planner CLI (or library) |
| `scripts/ci-push/integration/parity.rs:1174-1177` | real planner `--apply-to --accepted-cells` | test | in-process library |
| `scripts/ci-push/integration/evidence_fixture.rs:44,200,992-1001,1290,1686` | stub planner + real `--apply-to` via runpy | test | rewrite against library |
| `scripts/ci-push/integration/launcher.rs:652-660,743-832`, `push.rs:20-27,93,201-203` | stub `affected_scope.py` (`--event`, `--apply-to`) | test | rewrite (fake library seam) |
| `scripts/ci-push/tests/orchestration.rs:476-527,844-1401`, `parity.rs:29,477`, `activation.rs:51-136`, `bucket.rs:231-410` | fake process recorder matching `affected_scope.py --event/--apply-to`, flags `--accepted-cells`, `--evidence-rejections`, `--plan-generation` | test | rewrite (fake library seam) |
| `scripts/ci-push/tests/capture.rs:397` | `include_str!` of AS to read `SUITE_REGISTRY` node rows | test | rewrite against policy.rs |
| `scripts/ci/fixtures/pre-push/affected_scope_stub.py` | stub planner (`--apply-to`, `--accepted-cells`, `--evidence-rejections`) | test | delete with Python hook fixtures |
| `scripts/ci/test_ci_local.py:224,745,822,1370,1588,1674,1940,2310-2317,2513,2688-2696,2903,3452` | copies/stubs/runs planner in fixture repos | test | switch to ci-planner CLI |
| `scripts/ci/test_cross_check.py:308-310,376-378` | loads planner module by path inside fixture repo | test | switch to ci-planner CLI |
| `TAS` (whole file), `TRP` `run_planner` (e.g. :1764), `scripts/ci/test_seed.py:67` | full CLI and library surface incl. `--failure-decision`, `--proven-event`, `--accepted-environment` | test | delete / port to Rust tests |
| `evidence-client/tests/fixtures/differential/capture.py:205,430,488,518` | runs `--head --plan-out`; imports `apply_accepted_cells` | test (fixture generator) | historical fixture |
| `evidence-client/tests/fixtures/qualification/capture.py:76,834,1078` | imports AS to trace `check_evidence` | test (fixture generator) | historical fixture |
| `evidence-client/tests/fixtures/release-plan/capture.py:22,29` | imports `test_affected_scope.release_plan_fixture` | test (fixture generator) | historical fixture |
| manifests pinning AS bytes: `evidence-client/tests/fixtures/differential/manifest.json:419-424`, `qualification/manifest.json:8296-8311` | blob hashes of AS, build_key.py, test_inputs.py | test | historical fixture |
| `tools/test-toolkit/tests/ci_workflow_contracts.rs:816,3659-3820,5015,5062,6593-6771,7074,7273,7872,7936,8369-8384,10338,11146-11165,13069,13200,14166` | greps AS source for tables and ci.yml for planner flags | test | rewrite against Rust sources/CLI |

##### Python imports of planner modules

| Caller (file:line) | What it uses | Kind | Phase-4/5 disposition |
| --- | --- | --- | --- |
| `scripts/ci/companion_suites.py:56,140,214-227` (run by `_package-ci.yml:1166,1743,1905`, `cross-check.sh:671`) | `SUITE_REGISTRY`, `companion_records`, `COUNTS_OUT_PLACEHOLDER` | production | retained Python fed by ci-planner output (registry export) or switch to ci-planner CLI |
| `scripts/ci/local_evidence.py:45,178-183,231-238,1951,2026` | `GLOBAL_PATHS_*`, `ORCHESTRATION_*`, `LOCKFILE_PATH`, `CI_RECIPES_*`, `parse_just_recipes`, `just_recipe_closure`, `EVENT_NAMES`, `legacy_scope_document` (scope-verify, ci.yml:786) | production (notes authority) | retained Python reading `gate-input-policy.json` directly; scope-verify projection via ci-planner CLI |
| transitive via `local_evidence`: `observation_notes.py:58`, `seed.py:82`, `hosted_observations.py`, `evidence_cutover.py` | AS module import side effects (gate policy load, `tomllib` fallback) | production/tooling | retained Python (drop AS import) |
| `scripts/ci/post_merge_report.py:788,802` (ci.yml:200,216,2409) | `area_slug` | production | retained Python (inline slug) |
| `affected_scope.py:4506` -> `local_evidence.blocking_evidence`; `:4522,4535` -> `evidence_client.authority/verify`; `:7066-7071` -> `release_path.load_release_config`; `:7491` -> `hosted_observations.gh_probe`; `:4830` -> `diff_scope` | planner's own lazy imports | production | in-process library (evidence-client lib) / retire probe |
| `scripts/ci/test_completion.py:82,1554-1581,2181` | `load_metadata`, `load_environments`, `package_ci_policy`, `workspace_packages`, `calculate_scope`, `row_sets` | test | switch to ci-planner CLI |
| `scripts/ci/test_ci_local.py:19,25,707,764,1519,3893,4281-4289` | `change_inventory`, `legacy_scope_document`, `companion_records`, `SUITE_REGISTRY`, `ARCHIVE_GUARD_SUITE`, `apply_accepted_cells`, `calculate_scope` | test | switch to ci-planner CLI |
| `scripts/ci/test_cross_check.py:38,222,233` | `companion_records`, `change_inventory` | test | switch to ci-planner CLI |
| `scripts/ci/test_evidence_reuse.py:36,42,461` | `GATES`, `just_change_gates` (oracle), `apply_accepted_cells`, `change_inventory` | test | rewrite (oracle -> `git_inputs/just.rs`) |
| `scripts/ci/test_hosted_observations.py:38,226` | `change_inventory` | test | switch to ci-planner CLI |
| `scripts/ci/test_local_evidence.py:13,18,553-554` | `change_inventory`, `legacy_scope_document`, `GLOBAL_PATHS_ALL_GATES`, `ORCHESTRATION_PATHS` | test | rewrite against gate-input-policy.json |
| `TRP:26-45` | `calculate_scope`, `apply_accepted_cells`, `row_sets`, `build_owner_matrix`, `fresh_output_guard_demand`, `read_known_failures`, `package_area`, `estimate_jobs`, `validate_suite_registry`, `rust_channel`, `build_key` | test (also `area-drift.yml:71` and ci.yml area-drift job run `AreaGroupingTests`) | port to Rust tests; area-drift job switches to Rust contract |
| `TAS:27-48` | everything incl. dead `global_trigger`, `lockfile_impacted_names`, `parse_lockfile`, `diff_changes_more_than_comments`; `companion_suites`, `diff_scope`, `test_inputs` | test | delete / port |
| `scripts/ci/test_build_key.py:23` | `build_key` | test | delete with build_key.py |
| `scripts/ci/test_inputs.py` users | only AS and TAS (`darkmatter/cli/src/render.rs:224` is an unrelated name) | — | port to inputs.rs |
| `just/ci-local.just:846` | runs the Python suites incl. TAS/TRP/test_build_key | tooling | update suite list |
| `scripts/Cargo.toml:192-224`, AS:240-274 | companion-suite registration of the Python tests to `repo-deps` | production policy | update registry |

##### Rust and other planner-adjacent callers

| Caller (file:line) | What it uses | Kind | Phase-4/5 disposition |
| --- | --- | --- | --- |
| `scripts/ci-push/git.rs:94-139,388` | `ChangedPaths`, `arguments_file` (byte parity with `diff_scope.py`) | production | move into ci-planner gix diff module |
| `scripts/ci-push/documents.rs:105-168` | own `READABLE_PLAN_SCHEMA_VERSIONS` plan reader | production | in-process library (plan_contract) |
| `scripts/ci-push/evidence.rs:45,118-130`, `host.rs:216-218`, `mod.rs:148,618` | `SCOPE_NOTES_REF`, `publish_scope` (pushes receipt note) | production | unchanged transport (receipt carries plan) |
| `scripts/ci-push/review.rs:681,862-900` | `record_scope` -> `local_evidence.py scope-record` | production | retained Python or `evidence-client scope-record` |
| `scripts/ci-push/review.rs:605-616`, `evidence.rs:220-279` | `local_evidence.py verify --cells`, `observation_notes.py` | production | retained Python (notes path) |
| `scripts/ci-push/bucket.rs:58-83` | authority + activation read in-process via evidence-client lib | production | unchanged |
| `scripts/ci-push/mod.rs:778-814` | feeds reviewed plan to `just ci-local` through `BISCUIT_CI_PLAN_IN` (then ci-local.just:391 `--apply-to`) | production | switch to ci-planner CLI (projection) |
| `scripts/ci-plan.rs:22`, `scripts/ci-plan-render.rs:596` (ci-local.just:549) | reads a resolved plan file and renders it | tooling | in-process library (plan_contract types) |
| `scripts/ci-rollup.rs:106-117,1985-2031,5534,5672` | plan version gate (10/11), reads plan + scope.json policy; `:4066` duplicates `validate_expiry` | production (`_area-ci.yml:379,458`, ci.yml:2257) | in-process library (plan_contract) |
| `scripts/ci-build.rs:575-614` (`ci-build key`) | `planned_key` XXH64 via biscuit-hash; called by `build_key.py:168` | production | biscuit-hash in-process; `key` subcommand retires with build_key.py |
| `scripts/ci-change-inventory.rs` | typed reader of plan `change_inventory` | production | unchanged (reader) |
| `evidence-client/lib/src/scope.rs:20-31,168,220-228,248,377-383,450-463`, CLI `evidence-client/cli/src/readers.rs:34-37,156-157,401-457` | `SCOPE_NOTES_REF`, `record_scope`, `scope-verify`; reuses carried `scope` instead of `legacy_scope_document` | library (no production CLI caller found) | unchanged / becomes the scope-verify path |
| `evidence-client/lib/src/migration/notes.rs:4` | excludes `refs/notes/ci-local/scope` from environment refs | production | unchanged |
| `tools/evidence-store/cli/inventory.ts:179,198-199,601-602` | counts scope notes as `kind: scope` | tooling | unchanged |
| `.github/workflows/ci.yml:514,760-798` | fetches `refs/notes/ci-local/scope`; `local_evidence.py scope-verify --plan-out --scope-out` | production | switch projection to ci-planner (or `evidence-client scope-verify`) |
| `evidence-client/lib/src/git_inputs/policy.rs:15,49`, `git_inputs/mod.rs:7`, `lib/tests/l1/input_identity.rs:122`, `robustness.rs:1910` | `include_str!` of `scripts/ci/gate-input-policy.json` | production / test | unchanged (live gate-input policy) |
| `scripts/ci/gate-input-policy.json:11,31` | lists `scripts/ci/affected_scope.py` as a global gate input | production policy | rename to ci-planner sources |
| AS:79-80, `local_evidence.py:178-238` (through AS) | Python readers of `gate-input-policy.json` | production | retained Python reads JSON directly |
| `scripts/ci/cell_contract.py:74`, `publish_gaps.py:51`, `tools/test-toolkit/src/backend.rs:9,55`, `evidence-client/lib/src/recording/observe.rs:54`, `evidence-client/lib/src/qualification/mod.rs:223,352,935,978`, `anchors/coverage.rs:2` | restate AS rules (capability, gap fields, `KNOWN_L2_BACKENDS`, `KNOWN_RUNNER_TOOLS`, check_evidence, apply_policy_delta) | doc (comments naming AS) | update references |
| `scripts/ci/plan_fixtures.py:13` | fixture helper, imports only `schema` | test | unchanged |
| `scripts/shipped_schemas.py` | unrelated (Darkmatter/Claudine schema artifacts) | — | none |
| `scripts/distribution/run_suites.py:6`, `just/distribution.just:4`, `just/devops.just:436`, `tools/test-toolkit/Cargo.toml:92`, `claudine/catalog-types/Cargo.toml:22` | comments naming AS / `SUITE_REGISTRY` | doc | update references |

##### `evidence_client.py authority` callers

| Caller (file:line) | Kind |
| --- | --- |
| `.github/workflows/ci.yml:275` | production |
| `.github/workflows/distribute-binaries.yml:306,1035,1475,1718` | production |
| `.github/workflows/evidence-client-bootstrap.yml:106` | production |
| `.github/workflows/evidence-ingest.yml:122` | production |
| `.github/workflows/evidence-maintenance.yml:74` | production |
| `.github/workflows/release-publication.yml:88` | production |
| `just/ci-local.just:353` (then `activation` at :357) | tooling |
| in-process: AS:4520-4527 `evidence_authority` (`evidence_client.authority`, env `BISCUIT_CI_EVIDENCE_AUTHORITY` set at ci.yml:811) | production |
| `activation` (not `authority`): `scripts/cross-check.sh:470`, `scripts/ci/seed.py:509` | tooling |

##### Resolved-plan version checks outside `schema.py`

| Location | Check |
| --- | --- |
| `evidence-client/lib/src/contracts.rs:96,103,108` | constants 10 / 11 / historical 9 |
| `evidence-client/lib/src/scope.rs:24-34,220-228,377-383,450-451` | dispatch needs 10 or 11; reporting needs 11; history 7,8,9 |
| `evidence-client/lib/src/qualification/plan.rs:118-120` | V9/V10/V11 mapping |
| `evidence-client/lib/src/activation.rs:36,194-195` | active -> 11, legacy/refused -> 10 |
| `evidence-client/lib/src/anchors/evaluate.rs:603` | writes plan `schema_version` 10 |
| `evidence-client/lib/tests/l1/generations.rs:35-63` | asserts Rust constants equal schema.py's |
| `scripts/ci-push/documents.rs:105-155`, `review.rs:692-693`, `tests/documents.rs:449` | readable `[10, 11]`; generation flag decision |
| `scripts/ci-rollup.rs:106-117,1985-2031,5534,5672` | own `PLAN_SCHEMA_VERSION = 10`, `REPORTING_PLAN_SCHEMA_VERSION = 11` (hand-copied, not imported) |
| `scripts/ci-push/integration/parity.rs:1274` | Python snippet reads `schema.RESOLVED_PLAN_SCHEMA_VERSION` |
| `.github/workflows/ci.yml:863,965` | `jq -e '.schema_version == 11'` gates `--advisory`; reports `plan-generation-N` |
| `scripts/ci/evidence_client.py:196,246,269` | activation plan_generation 10/11 |
| `scripts/ci/local_evidence.py:1209,1223,1289,1957-1961` | scope receipt `plan_schema_version`; `--plan-generation` choices |
| `scripts/ci/completion.py:656` | message over `READABLE_PLAN_SCHEMA_VERSIONS` |
| `scripts/ci/release_path.py:1428-1454,2541-2547` | activation -> generation; default passes no flag |
| `scripts/ci/seed.py:181-189`, `scripts/cross-check.sh:487` | default 10 passes no flag |
| AS:3132,4151-4161,5045,5416,6778-6782,7526 | planner's own generation switches |

#### Section C: Notes

1. **Rule 14 dead-code claims.**
   - `global_trigger`: **confirmed dead for scheduling.** Only callers are TAS:590,744,746. AS:2586 mentions it only in a comment.
   - `gate_triggers`: **confirmed dead.** Its only caller is `global_trigger` (AS:2868), and nothing outside AS references it. Its helpers are dead with it: `is_global_path` (2834), `is_just_path` (2841), `diff_changes_more_than_comments` (2838, plus TAS tests) and `just_change_gates` (2844, plus oracle tests TAS:8295 and `test_evidence_reuse.py:461`). `diff_against` and `read_at_ref` are dead as well. main:7505-7506 passes them as `differ`/`reader`, but `calculate_scope` never calls either parameter, and `base_lockfile`/`base_ref` are also unused in its body.
   - `lockfile_impacted_names` (and `parse_lockfile`): **confirmed dead.** Nothing in AS calls it; only TAS:2104,2108 do. `changed_package_ids` (AS:3034) is a further dead vestige with no caller anywhere; it returns a constant `False` flag.
   - Full-scope grant: **confirmed.** `select_group` sets `full_gates = set(GATES) if force_all` (AS:5113). `force_all` comes only from `--all` or from a group's `full` flag, which is set by `--full-recovery-anchors` or by anchor recovery inside `coverage_anchor_groups`. No path-based trigger reaches it.
   - `tomllib` fallback: **partly refuted.** It does exist for importers, not for the planner run. But `companion_suites.py` (3.9 hosts) is not the only importer. `local_evidence.py:45` imports AS at module level, and `observation_notes.py`, `seed.py`, `hosted_observations.py` and `evidence_cutover.py` import it transitively. The hook's interpreter minimum is 3.10 (`scripts/ci-push/python.rs:25`), which also lacks `tomllib`. The fallback can still be dropped once no Python module imports AS.
   - `parse_just_recipes` / `just_recipe_closure` are **live, but outside scheduling**. They feed the gate-input identity in `local_evidence.py:231,238`, and `evidence-client/lib/src/git_inputs/just.rs` ports them. `just_sources` is live planner policy because `validate_package_ci:1641` uses it to check registered `just` recipes.
2. **Flags the plan wants removed at production seams, and who passes them.**
   - `--apply-to`: ci.yml:934, `review.rs:635`, ci-local.just:391,480. Tests: parity.rs:1175, test_post_merge_report.py:1692, TAS, the ci-push fakes.
   - `--accepted-cells`: ci.yml:935, `review.rs:637`, ci-local.just:481. All three come together with `--apply-to`. No production caller passes it to selection (asserted in `test_ci_local.py:3452`).
   - `--evidence-rejections`: ci.yml:936, `review.rs:639`, ci-local.just:482, all with `--apply-to`.
   - `--blocking-evidence`: ci.yml:893,900 (scoped post-merge runs only, via `blocking_overlay`). Tests: TAS:4627, test_ci_local.py:3469-3500. `local_evidence.py:1980` is the verifier's own flag of the same name.
   - `--proven-event`: **no production passer.** Only TAS:12131,13374,13514. `ci_workflow_contracts.rs:5015` lists it.
   - `--accepted-environment`: **no production passer.** Only TAS:12132,13381. `ci_workflow_contracts.rs:8373` asserts ci.yml does not pass it.
   - `--failure-decision`: **no production passer.** Only TRP:1764 and TAS:4641. `ci_workflow_contracts.rs:11146` asserts it is absent from ci.yml.
   - Also unused at production seams: `--artifact-repo` (planner) is passed by nobody; ci.yml:906 and bootstrap:152 pass it to `local_evidence.py verify`, not to the planner. That makes the `hosted_observations.gh_probe` branch (AS:7489-7492) and the `report_probe` input unreachable in production. Selection-time evidence (calculate_scope `accepted_cells` / `accepted_environments` / `evidence_rejections`) is test-only too.
3. **`.github/workflows/evidence-client-bootstrap.yml` exists.** It reads the authority at :106, runs `release_path.py bootstrap-check` at :121, runs the planner at :131 (`--release-packages-file`), and passes `--artifact-repo` to the local-evidence verifier at :152.
4. **Live branches and facts not covered above.**
   - The planner reads three environment variables or files outside its CLI. `BISCUIT_CI_EVIDENCE_AUTHORITY` (AS:4524, set at ci.yml:811) overrides the authority. `release-plz.toml` is read through `release_path.load_release_config` (AS:7066-7071) in release mode. `rust-toolchain.toml` is read by `rust_channel`.
   - Under `notes` authority, `inherited_blockers` imports `local_evidence` (AS:4506, a circular import). Under `r2` it runs `evidence_client.verify` as a subprocess (AS:4542). The Rust port needs both seams: the notes reader and an in-process client verify.
   - `fresh_output_guard_demand` still decodes historical generations 7-9 (AS:4151-4161), and `direct_command_evidence` branches on generation 11. `projection.rs` has to keep both rules for as long as generation 10 is written.
   - `sniff` has no public `package_area_from_manifest_dir` yet. The rule lives in the private `make_package_area` (`sniff/lib/src/filesystem/repo/detection.rs:1432`), so the port must add the public function. Enforcement today is `area-drift.yml:71` plus the ci.yml area-drift job running `test_resolved_plan.py AreaGroupingTests`.
   - `scripts/ci-rollup.rs` hand-copies the plan versions (106-117) and `validate_expiry` (:4066) instead of importing them. It is a candidate consumer of `plan_contract`.
   - `evidence-client scope-record` / `scope-verify` exist (readers.rs:156-157) but no workflow or hook calls them. Production uses `local_evidence.py scope-record` (`review.rs:882`) and `scope-verify` (ci.yml:786). `scope-verify` re-projects with `legacy_scope_document` (`local_evidence.py:2026`), while the Rust `scope.rs:168` returns the carried `scope` document.
   - The `ci-build key` subprocess (`build_key.py:168` -> `scripts/ci-build.rs:599`) is the only hashing path for planned build keys and the skip-baseline `content_hash` (AS:877). A Rust planner calling biscuit-hash directly must produce byte-identical canonical JSON to `schema.canonical`.
   - `companion_suites.py` imports the planner on every native environment, as a module and not through the CLI (`_package-ci.yml:1166,1743`, `cross-check.sh:671`). Moving `SUITE_REGISTRY` and `companion_records` into Rust needs an export or a CLI for it. Otherwise the registry stays duplicated in Python.

### Test-group map

Every `test_affected_scope.py` test group and affected runner contract, mapped to its retained owner or recorded redundancy.

Reference: working tree on `feat/fuzz-infra-release` at `8c245898a` plus
uncommitted edits (`scripts/ci/test_affected_scope.py` sha256 prefix
`59b784bfb1c8b0b7`, 14,274 lines). Counts come from the AST. Runtime counts come
from `unittest.TestLoader` and include methods added by `stamp_row_tests`.

Markers in the first column:

- **[RW]**: reads the shipped workspace's real `cargo metadata`, either
  in-process with `load_metadata(ROOT)` or through a planner subprocess run
  with `cwd=ROOT` and no `--repo`. These become frozen real-push corpus cases.
  `WorkflowContractTests` is the exception: it becomes a workflow contract in
  `tools/test-toolkit/tests/ci_workflow_contracts.rs`.
- **[RC]**: synthetic metadata, but some methods read shipped repository
  files: `.github/ci/environments.json`, `sidecars.json`, recipes, workflow
  YAML, `git ls-files`, `release-plz.toml`, and `.config/nextest.toml`. In
  Rust they stay focused cases that read the shipped file with `include_str!`
  or a repo path.
- No marker: hermetic synthetic fixture.

Findings that affect the map:

1. `calculate_scope` accepts `base_lockfile`, `base_ref`, `differ` and
   `reader` but never reads them (lines 4934–5674). Every test that drives
   those parameters only shows that a non-source path selects nothing.
2. `gate_triggers` → `global_trigger` is a closed dead chain, together with
   `just_change_gates`, `is_just_path` and `diff_changes_more_than_comments`
   (called only from `gate_triggers`). The same holds for
   `lockfile_impacted_names` → `parse_lockfile`. One caveat:
   `test_evidence_reuse.JustRecipeIdentityTests` still calls
   `affected_scope.just_change_gates` as a parity oracle. `parse_just_recipes`
   and `just_recipe_closure` stay live in `local_evidence.py`, and in
   `evidence-client/lib/src/git_inputs/just.rs`.
3. The `tomllib` fallback reaches beyond `MissingTomllibTests`. It also
   covers one `SkipPolicySnapshotTests` method and two `@skipIf(tomllib is
   None)` class decorators (`CargoComparisonTests`,
   `ReplacementAndLoaderGuardTests`). Those decorators are dropped. The
   classes are kept.
4. No `test_diff_scope*.py`, `test_companion_suites*.py` or test file for
   `test_inputs.py` exists. Their tests are `DiffScopeParserTests`,
   `CompanionRunnerTests`, `TestInputIndexTests` and `TranscludedPathTests`,
   all inside `test_affected_scope.py`.
5. Of the 599 `def test_` lines, 595 are class methods. The other 4 are
   inside embedded fixture source (for example, lines 6719 and 6722 in
   `CompanionRunnerTests`).

#### Section 1: test groups in `test_affected_scope.py`

| Test group (class, line) | Tests | Behavior covered | Retained owner | Disposition |
| --- | --- | --- | --- | --- |
| `ResolveForbiddenMetadata` L269 (helper, not a test group) | 0 | Metadata wrapper whose `resolve` access fails the test | ci-planner discovery.rs test support | port (fixture helper) |
| `AffectedScopeTests` L307 | 34 | Source selects its own package; docs, manifests, configs and recipes select nothing; reuse merge; force-all; preflight breadth | ci-planner selection.rs L1 (in-process) | port: 20 methods. **consolidate** 13 just-recipe and comment-only methods (`a_change_inside_the_lint_recipe…` through `unobtainable_base_content…`, `comment_only_global_change_*`, `undecidable_global_diff…`) into one parameterized "non-source path selects nothing" case, because `differ` and `reader` are unused. Drop the `global_trigger` asserts in 2 of them. **retire** `comment_only_diff_is_not_a_content_change` (dead code: `diff_changes_more_than_comments` serves only `gate_triggers`). **move** `parse_just_recipes_shapes` to evidence-client `git_inputs/just.rs` L1 |
| `NoResolveFixtureTests` L770 | 6 | Fixtures and planner use `--no-deps` shape; `resolve` never read; dev-dep edges feed native union | ci-planner discovery.rs L1 | port |
| `ClosureTests` L889 | 1 | A seed selects direct dependents only | ci-planner discovery.rs/selection.rs L1 | port |
| `NativeClosureTests` L955 | 1 | Native requirements are the union over the dependency closure | ci-planner discovery.rs L1 | port |
| `PackagePolicyTests` L1014 [RC: 1] | 25 | `[package.metadata.ci]` validation: tiers, exclusions, expiry, backends, features, runner tools, serial, companions, native OS | ci-planner policy.rs L1 | port |
| `PackageExecutionTests` L1343 | 5 | Per-cell producer args: features, browser/node/toolchain environments; companion host never locally satisfied | ci-planner projection.rs L1 | port |
| `EnvironmentsTests` L1491 [RC: 1] | 3 | Shipped `environments.json` parses; capability governance and expiry | ci-planner policy.rs L1 | port |
| `ArchiveIncludeAndSidecarPolicyTests` L1557 [RC: 13] | 15 | Archive include placeholder and escape rules; closed sidecar vocabulary, generation, duplicates | ci-planner policy.rs L1 (sidecar/archive validators) | port |
| `BuildContractTests` L1702 [RC: 6] | 17 | Build contracts: producer/guest edges, ABI, native libraries, nextest skew, retired fields, sorted lists | ci-planner policy.rs L1 | port |
| `BuildDerivationTests` L1877 | 8 | Consumer demand → build records; includes and sidecars split the key; prune is idempotent; owner matrix | ci-planner selection.rs L1 (build records) + biscuit-hash key L1 | port |
| `ShadowWorkspaceTests` L2082 | 1 | A member that redeclares a workspace fails | ci-planner discovery.rs L1 | port |
| `LockfileScopeTests` L2099 | 2 | `lockfile_impacted_names` reaches dependents / returns None | none | retire (dead code: `lockfile_impacted_names`/`parse_lockfile` have no scheduling caller) |
| `GatesFalseScopeTests` L2121 | 1 | `gates = false` package selected, no fan-out | ci-planner selection.rs L1 | port |
| `NonPropagationTests` L2189 | 1 | Tiers, tools and companions do not propagate to dependents | ci-planner selection.rs L1 | port |
| `BuildClosureEdgeTests` L2260 | 1 | `build_closure` keeps seed dev-deps and drops transitive dev-deps | ci-planner discovery.rs L1 | port |
| `LockfileScopeBranchTests` L2297 | 3 | A `Cargo.lock` change selects nothing, decidable or not | ci-planner selection.rs L1 | consolidate with `AffectedScopeTests.compile_inputs_select_no_packages` (`base_lockfile` is unused, so the three cases are one rule) |
| `TopLevelDirectoryFallbackTests` L2372 | 2 | A directory-level justfile or root file selects nothing | ci-planner selection.rs L1 | consolidate with `AffectedScopeTests` non-source case (docstring drift: says "selects its top-level directory's packages", but the asserts say nothing) |
| `AreaFanOutTests` L2420 | 6 | Per-area dispatch, sorting, own rows, nested slugs, `gates=false` excluded | ci-planner projection.rs L1 + sniff area derivation | port |
| `AllReusedAreaFanOutTests` L2566 | 1 | An area with only reused cells still fans out for its audit | ci-planner projection.rs L1 | port |
| `MatrixLimitTests` L2648 | 1 | More than 256 gating packages fails loudly | ci-planner projection.rs L1 | port |
| `EstimateJobsTests` L2673 | 2 | WSL costs two jobs; a reused cell costs none | ci-planner projection.rs L1 (job estimate) | port |
| `CheckCellTests` L2728 | 8 | Check cell covers uncovered kinds on the check environment; reuse and prohibition rules | ci-planner selection.rs L1 | port |
| `EventSchedulingTests` L2890 [RC: 1] | 18 | Event-scheduled environments, deferral, guest/producer, proven events, label, schema refusal, CLI event | ci-planner selection.rs L1; schema case → evidence-client plan_contract L1; CLI case → CLI adapter L1 | port |
| `PostMergeSchedulingTests` L3212 | 5 | Push/recheck plan Windows/WSL2; one WSL archive owner | ci-planner selection.rs L1 | port |
| `DependentCheckSchedulingTests` L3332 [RC: 1] | 13 | Dependents-only check cell placement; validator refusals; coded problems; CLI publishes nothing invalid | ci-planner selection.rs L1 + evidence-client plan_contract L1 + CLI adapter L1 | port |
| `CheckCellScopeTests` L3734 | 2 | Examples checked natively, never in guest; only executing check envs dispatch | ci-planner projection.rs L1 | port |
| `DependentSeamTests` L3801 | 10 | Seam compiled in changed package's check; native closures; full scope attributes none; schema refusal | ci-planner selection.rs L1 + plan_contract L1 | port |
| `DependentSeamFixtureTests` L4025 | 1 | Real `cargo check` of broken consumer fails inside changed package's check | ci-planner selection.rs integration test (requires cargo, tool-guarded) | port |
| `ApplyFixture` L4123 (helper base for 6 classes) | 0 | Workspace with every evidence-eligibility case plus evidence | ci-planner apply test support | port (fixture helper) |
| `ApplyAcceptedCellsTests` L4225 | 9 | Applying evidence equals resolving with it; identity; failed injection refused; L2 hostable; generation | ci-planner apply L1 | port |
| `ApplyCliTests` L4398 | 3 | `--apply-to` writes plan and projection; refuses duplicate keys, trailing content, selection args | ci-planner CLI adapter L1 (`apply --selection --context`) + plan_contract strict reader | port |
| `BlockingEvidenceOverlayTests` L4478 | 7 | Blocking evidence overlay: failure omits cell/demand, conflict, gap, idempotent, located bad file | ci-planner apply L1 (blocking/known-failure overlay) + CLI adapter | port |
| `SuiteOwnershipRegistryTests` L4720 [RC: 1] | 13 | Suite registry: single owner, recipe, kind, environment; shipped registry self-consistent | ci-planner policy.rs L1 (suite registry) | port |
| `ToolingPathOwnershipTests` L4959 | 17 | Tooling inputs select the owning suite package (repo-deps/test-toolkit); Windows spelling; witness | ci-planner inputs.rs L1 (suite owners); repo-deps hook L1 for shipped owners manifest | port (retarget `scripts/ci/affected_scope.py` trigger to ci-planner paths) |
| `PreflightSkipTests` L5167 | 2 | Docs-only expands no preflight; package keeps breadth | ci-planner projection.rs L1 | consolidate with `AffectedScopeTests` preflight cases (`package_local_change_derives_three_runner_preflight`, `a_global_config_change_selecting_no_package…`) |
| `ChangeInventoryTests` L5219 | 5 | Each changed path in exactly one bucket; sorted, counted; renames; full scope has no inventory | ci-planner inputs.rs L1 | port |
| `ChangeBucketCorpusTests` L5334 [RC: `git ls-files`] | 3 | Every tracked path lands in a declared bucket; suffix tables disjoint | ci-planner inputs.rs L1 over a frozen tracked-path list | port + frozen corpus |
| `AreaDriftFlagTests` L5389 | 4 | Manifests and area authorities set the area-drift flag; it stays separate from suite ownership | ci-planner selection.rs L1 + sniff | port |
| `ArchiveGuardSelectionTests` L5485 [RC: 3] | 17 | Archive-path guard triggers: Rust source, own inputs, deletions, renames, events, normalization | ci-planner inputs.rs L1 (archive guard inputs) | port |
| `ArchiveGuardOnlyCellTests` L5678 [RW: 18] | 18 | Guard-only selection = one Linux lint cell; seam owner shape; no reuse | frozen reference corpus case(s) + ci-planner selection.rs focused synthetic case for shape | port + frozen corpus |
| `ArchiveGuardConfigurationInputTests` L6053 [RW: 2 (+2 stamped); RC: 2] | 7 (9 runtime) | Guard registry/config inputs trigger the guard, ride owner's lint, add no cell; inputs exist | ci-planner inputs.rs L1 + frozen corpus; existence → test-toolkit `ci_workflow_contracts.rs` (already mirrors) | port + frozen corpus |
| `CompanionRecipeCheckTests` L6227 | 3 | Companion recipe check is a definition match, not a substring | ci-planner policy.rs L1 | port |
| `CompanionCountsDeclarationTests` L6274 | 4 | Companion counts strategy or reason; never `0` | ci-planner policy.rs L1 (suite registry) | port |
| `CompanionAttachmentTests` L6332 | 8 | Companion attaches to its declared environment cell; lint half; node provisioning | ci-planner selection.rs L1 | port |
| `CompanionRunnerTests` L6481 [RC: 2] | 11 | `companion_suites.py` runs suites, records outcome, counts, reasons, slow threshold | retained Python companion runner (`run_one`) + `suite_runner` | port (move to retained Python test; rewrite the `SUITE_REGISTRY` lookups to validate carried `cell.companions` records) |
| `L2BackendAxisTests` L6747 | 3 | L2 executes where any declared backend is hostable | ci-planner selection.rs L1 | port |
| `RealWorkspaceNativeGuardTests` L6794 [RW: 2] | 2 | biscuit-speaks closure contains playa and inherits its system libraries | frozen reference corpus case | port + frozen corpus |
| `RealWorkspaceAreaFanOutTests` L6844 [RW: 4] | 4 | Full scope within GitHub matrix/job ceilings; nested area slugs | frozen reference corpus case | port + frozen corpus |
| `RealWorkspaceDocumentationOnlyTests` L6940 [RW: 0 (+3 stamped); RC: 1] | 2 (5 runtime) | Repository/area/package docs select nothing, named in inventory | frozen reference corpus case | port + frozen corpus |
| `RealWorkspaceRetirementScopeTests` L7011 [RW: 4] | 4 | messenger promotion, zed-extension companion, sniff direct dependents | frozen reference corpus case | port + frozen corpus |
| `WorkflowContractTests` L7187 [RC: workflow YAML] | 1 | `_area-ci.yml` rollup download unions current and run-wide artifacts | tools/test-toolkit `ci_workflow_contracts.rs` (workflow contract test) | port |
| `ArchiveInventoryClosureTests` L7390 [RW: 2; RC: 1] | 4 | CI-hostable L2 packages declare needed sidecars; rule naming; GUI-only exemption | ci-planner policy.rs L1 (synthetic 2) + frozen corpus (real 2) | port + frozen corpus |
| `DirectExecutionOracleTests` L7537 [RW: 1] | 5 | Row adapter reads only plan; selection unchanged; real PR shape; over-limit/oversized named errors | ci-planner projection.rs L1 + frozen corpus (Phase-1 PR shape) | port + frozen corpus |
| `CapacityGuardTests` L7766 [RW: 2] | 3 | Output budgets refuse many small/over-budget areas pre-dispatch; real plans fit ceilings | ci-planner projection.rs L1 (output budgets) + frozen corpus | port + frozen corpus |
| `SkipPolicySnapshotTests` L7899 [RC: 1] | 9 | Skip baseline snapshot: governance, hash, expiry, malformed refusal, narrowing | ci-planner policy.rs L1 (skip baseline) | port 8. **retire** `an_interpreter_without_tomllib_still_imports_and_says_why` (dead code: `tomllib` fallback) |
| `ExecutionPathTests` L8063 [RW: 1; RC: 1] | 3 | Every area uses the row path; no environment lists beside rows | ci-planner projection.rs L1 + frozen corpus | port. `the_retired_allowlist_file_is_not_consulted` is redundant: it asserts Python `hasattr` absence and the file's absence, with no Rust equivalent |
| `RowEmissionTests` L8136 | 6 | Rows in plan and projection; round-trip; evidence withdraws rows; per-cell inputs and node provisioning | ci-planner projection.rs L1 | port |
| `SelectionEntryPairingTests` L8250 [RC: 4] | 6 | Scheduling paths and recipes paired in global-scope and orchestration-exclusion tables | evidence-client `git_inputs/{policy,just}.rs` L1 | port |
| `DiffScopeParserTests` L8381 | 15 | `--name-status -z` → `--deleted`/`--renamed-from`/`--` tail; real git diff | retained Python `diff_scope.py` test (worktree NUL protocol); committed ranges → ci-planner gix diff module L1 | port (move to retained Python test) |
| `TestInputIndexTests` L8580 | 22 | Static index: test/helper/embed classification, tiers, features, rooted reads | ci-planner inputs.rs L1 (test-input scanning) | port |
| `TranscludedPathTests` L9005 | 2 | `::file` targets resolved; repo escape dropped | ci-planner inputs.rs L1 | port |
| `TestInputSelectionTests` L9026 | 23 | Read docs schedule one narrowed Linux L1 cell; fragments, prompts, embeds; narrowed evidence rules | ci-planner selection.rs L1 + apply L1 (evidence) + plan_contract L1 (filter refusal) | port |
| `HistoricalDocumentationBlindSpotReplayTests` L9428 (Historical; hermetic replay of 3 real commits) | 2 | Docs-only commits now schedule the reading test; README typo schedules nothing | frozen reference corpus case (real-push replay) | port + frozen corpus |
| `UnimplementedPackageTests` L9560 | 6 | `unimplemented` marker: no test cell until first test; stale marker reported | ci-planner policy.rs + selection.rs L1 | port |
| `SourceInputSelectionTests` L9675 | 5 | `source-inputs` schedule declarer's narrowed cell; malformed refused | ci-planner inputs.rs + selection.rs L1 | port |
| `RealWorkspaceTestInputTests` L9912 [RW: 7 (+123 stamped)] | 8 (131 runtime) | Shipped tree: read docs select their tests, kache, schemas, source inputs, guard owner | frozen reference corpus cases (one per stamped row) | port + frozen corpus |
| `ArgumentsFileTests` L10224 [RW: 1] | 3 | `--arguments-file` NUL tail appended; beyond xargs limits; planner reads a deletion | ci-planner CLI adapter L1 (argument files); real case → Rust adapter test | port |
| `CargoComparisonTests` L10588 | 2 | Derived member graph equals Cargo's resolve edge-for-edge | ci-planner discovery.rs L1 (requires cargo) | port (drop `tomllib` skipIf) |
| `DerivedGraphBase` L10639 (helper base for 2 classes) | 0 | Real `--no-deps` document to edit (needs cargo) | ci-planner discovery.rs test support (freeze the document) | port (fixture helper) |
| `GraphErrorTests` L10686 | 11 | Feature/dep naming errors, ambiguity, cycles, non-members, symlinks | ci-planner discovery.rs L1 | port |
| `PathIdentityTests` L10799 | 3 | Windows separator/case folding; Unix no folding; never by name | ci-planner discovery.rs L1 | port |
| `ReplacementAndLoaderGuardTests` L10836 | 6 | `[patch]`/`[replace]`/config overrides onto members refused | ci-planner discovery.rs L1 | port (drop `tomllib` skipIf) |
| `MissingTomllibTests` L10904 | 1 | Without `tomllib` outside-package loader refuses by name | none | retire (dead code: `tomllib`-missing fallback) |
| `MemberGraphRobustnessMatrixTests` L10929 | 4 | Each load-bearing metadata field has a defined outcome; empty, duplicate entries | ci-planner discovery.rs L1 (input robustness matrix) | port |
| `LoadMetadataBoundaryTests` L11095 [RW: 1] | 4 | `load_metadata` args, failure propagation, trailing content, offline empty CARGO_HOME | ci-planner discovery.rs L1 (stubbed cargo) + real-cargo case | port |
| `InheritedCoverageEvidenceTests` L11147 | 6 | Anchor-lent coverage reopened by later failures; retry restores; docs-only descendant | ci-planner selection.rs L1 (inherited blockers) with stubbed blocked-cells reader | port. Its end-to-end notes-reader setup (git notes, `local_evidence.verify_cells`) retires with the notes authority |
| `InheritedBlockersAuthorityTests` L11447 | 4 | Inherited-blocker reader follows authority: notes / r2 / paused-or-outage | ci-planner selection.rs L1 + evidence-client activation | port 3. `notes_asks_the_python_reader` and the notes half of the probe case retire with the notes authority |
| `CoverageAnchorTests` L11558 | 18 | Per-environment anchors and diffs; policy deltas; determinism; malformed anchor matrix; CLI refusals | ci-planner selection.rs L1 (post-merge anchors) + plan_contract L1 (anchor shape) + CLI adapter | port |
| `ReleasePackagesFileTests` L12046 | 4 | `--release-packages-file` validated whole before planning; exclusive with other inputs | ci-planner CLI adapter L1 | port |
| `ReleasePlanTests` L12148 | 12 | Release-readiness plan: all envs, lint/check Linux, gaps, ineligible, committed fixture | ci-planner selection.rs L1 (release readiness) + frozen `tests/fixtures/release-plan` | port + frozen corpus |
| `ReleaseEligibilityTests` L12347 [RW: 1; RC: 1] | 3 | Eligibility from `release-plz.toml` equals `APPROVED_RELEASE_SET`; invalid refused; real command | ci-planner selection.rs L1 + frozen corpus; parity with retained Python `release_path` | port + frozen corpus |
| `ReleaseComparisonTests` L12389 | 16 | `--release-comparison` trims by range, guard verdicts, unavailable/malformed, PR binding, changelog | ci-planner selection.rs L1 (release comparison/guard) + CLI adapter | port |
| `ReleaseGuardProjectionTests` L12869 [RC: 1] | 1 | Admissible handoff through real `release-guard` binary | ci-planner integration test with real `release-guard` (cargo-built) + frozen release-guard corpus | port + frozen corpus |
| `ReportingDeferredOnlyPackageTests` L12991 | 4 | Fully deferred package carried for reporting only; generation; overlay | ci-planner selection.rs/projection.rs L1 | port |
| `ReportingNarrowedInputTests` L13078 | 1 | Narrowed L1 requirement keeps its filter through evidence/constraints | ci-planner selection.rs L1 | port |
| `ReportingAnchorTests` L13106 | 1 | Late failure reopens inherited cell as a reporting requirement | ci-planner selection.rs L1 | port |
| `ReportingCliTests` L13151 | 2 | `--plan-generation` selection; apply-to refuses other generation | ci-planner CLI adapter L1 | port |
| `SeedEnvironmentSelectionTests` L13202 [RC: 1] | 8 | `--environment` explicit set for `ci-seed`; refusals; matches retired schedule fixture | ci-planner selection.rs L1 + CLI adapter L1 (`select --environment`) | port |
| `FullRecoveryAnchorTests` L13394 | 6 | `--full-recovery-anchors REASON` synthesizes full rows; refusals | ci-planner selection.rs L1 + CLI adapter L1 | port |
| `InheritedProbeTests` L13587 | 4 | Anchor rows keep inherited-cell probe and digests | ci-planner selection.rs L1 (via CLI adapter `main`) | port |
| `QueueCarryForwardTests` L13728 | 2 | Admitted tip plans every uncertified merge; previous-push diff alone would drop them | ci-planner selection.rs L1 (git fixture through gix) | port |
| `SelectedDependentReconciliationTests` L13910 [RW: 6] | 6 | A dependent selected by any group is never seamed or reported (F1-10/11/13) | frozen reference corpus cases + focused selection.rs case | port + frozen corpus |
| `ReopenedDependentReconciliationTests` L14137 | 4 | Reopened dependent cell moves the seam to its own lint (F1-12) | ci-planner selection.rs L1 | port |

#### Section 2: other affected runner contracts

Each row is a test class, in another Python test file, that imports or
invokes the planner (`affected_scope` / `calculate_scope` /
`legacy_scope_document` / `apply_accepted_cells` / `change_inventory` /
`companion_records` / `SUITE_REGISTRY`), `test_inputs`, or `build_key`,
whether directly or through a shared fixture base or helper. Tests are runtime
counts.

Files with no such class:

- `test_schema.py`: defines its own `change_inventory` helper and never
  imports the planner.
- `test_artifact_dirs.py`: mentions the planner in a comment only.
- No test file exists for `test_inputs.py`, `diff_scope.py` or
  `companion_suites.py`. See Section 1.

##### `test_ci_local.py`

Imports `affected_scope`, `change_inventory` and `legacy_scope_document`.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `CiLocalTests` L169 | 21 | Writes a stub `scripts/ci/affected_scope.py` that serves a fixed plan and scope; the self-test list names `test_affected_scope.py` and `test_build_key.py` | Stub `ci-planner` binary serving a frozen plan fixture; update the self-test list |
| `ArchiveGuardLocalExecutionTests` L633 | 11 | `companion_records`, `ARCHIVE_GUARD_SUITE`; real `affected_scope.py --resolved-plan` on ROOT | Frozen plan fixture (carried `cell.companions`); real Rust adapter for the live-planner case |
| `CiLocalDiffScopeTests` L778 | 1 | Logging planner stub, with the real `diff_scope.py` | Retained `diff_scope.py` plus a stub `ci-planner` (NUL argument-file protocol) |
| `PlanSurfaceTests` L1123 | 14 | `change_inventory`, `companion_records`, stub planner | Frozen plan fixture |
| `PlanPreviewEvidenceTests` L1592 | 7 | Stub planner (`PLANNER`) | Stub `ci-planner` plus a frozen plan fixture |
| `PlanFedRunTests` L1780 | 5 | Trampoline to the real `PLANNER`; `change_inventory` | Frozen plan plus the real Rust adapter (`ci-planner project`) |
| `SelectedInterpreterTests` L2177 | 5 | Planner trampoline/replanner, `change_inventory`, `SELF_TEST_SUITES` | Real Rust adapter; the interpreter contract applies only to retained Python |
| `StepRun` L2517 (helper) | 0 | `PLANNER_CALL` | Rename to the `ci-planner` call |
| `WorkflowScopeStepTests` L2570 | 37 | Real `affected_scope.py` in the `ci.yml` scope step; equality with `legacy_scope_document` | Real Rust adapter (`ci-planner select` / `project`) |
| `HookCompanionPreparationTests` L3850 | 3 | `SUITE_REGISTRY[...]["node"]` | Frozen plan with carried companion records |
| `EmptyMatrixGuardTests` L4226 | 5 | In-process `calculate_scope` on the real workspace, plus `apply_accepted_cells` | Frozen plan fixtures (three shapes) / Rust projection test |

##### `test_completion.py`

Imports `affected_scope`.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `WorkflowBoundaryTests` L1536 | 4 | `load_metadata(ROOT)`, `calculate_scope`, `row_sets` (real workspace) | Frozen real-push plan and rows fixture |
| `AuditEndToEndTests` L2071 | 5 | `row_sets` | Frozen rows, or the real Rust adapter `ci-planner project` |

##### `test_cross_check.py`

`planner_stub()` uses `companion_records` and `change_inventory`. Its
delegate mode execs the real `affected_scope.py` module for the publisher.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `CrossCheckHarness` L317 (helper base) | 0 | `planner_stub` | Stub `ci-planner` serving a frozen plan; the publisher drops the planner import (gate identity moves to evidence-client `git_inputs`) |
| `CrossCheckShipTests` L698 | 39 | Via harness | Same |
| `CrossCheckSourceIdentityTests` L1106 | 10 | Via harness | Same |
| `CrossCheckLayoutTests` L1211 | 4 | Via harness | Same |
| `CrossCheckStaleCloneTests` L1286 | 8 | Via harness | Same |
| `RigPublicationRunTests` L1417 | 50 | Via harness | Same |

##### `test_evidence_reuse.py`

Imports `affected_scope` and `change_inventory`. `EvidenceFixture` builds its
plan with `change_inventory`.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `JustRecipeIdentityTests` L393 | 9 | `just_change_gates`, `GATES` (parity oracle) | evidence-client `git_inputs/just.rs` Rust test; `just_change_gates` dies with the `gate_triggers` chain |
| `GateGlobalInputTests` L1652 | 6 | `"scripts/ci/affected_scope.py"` in the orchestration set | Retarget to `ci-planner` paths in evidence-client `git_inputs/policy.rs` |
| `PartialRecoveryTests` L3403 | 5 | `apply_accepted_cells` | Real Rust adapter `ci-planner apply`, or a frozen applied plan |
| 24 other subclasses of `EvidenceFixture`, `ObservationFixture` or `RigCellFixture`: `MultiEnvironment`, `GateInputIdentity`, `NoteAttachment`, `Outcome`, `DuplicateEvidence`, `Rejection`, `LegacyReceipt`, `SuccessiveReceipt`, `NarrowedEvidence`, `NoVerify`, `ReceiptRecording`, `BackendProof`, `CrossCheckPublication`, `ObservationCollection`, `ObservationReport`, `BootstrapDiscovery`, `StrictDocument`, `ObservationMatrix`, `Publication`, `RecorderPublication`, `BlockingEvidence`, `RigProducerToReuse`, `RigFailureAndIncomplete`, `RigQualification` (all `…Tests`) | 204 | `change_inventory`, through the fixture only | Frozen plan fixture in `EvidenceFixture` |

##### `test_hosted_observations.py`

`HostedFixture` uses `affected_scope.change_inventory`.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `EmitTests` L463 | 10 | Via fixture | Frozen plan fixture in `HostedFixture` |
| `PublishTests` L632 | 14 | Via fixture | Same |
| `DiscoveryTests` L831 | 17 | Via fixture | Same |
| `RecoveryTests` L991 | 8 | Via fixture | Same |
| `ObservationFieldMatrixTests` L1169 | 3 | Via fixture | Same |

##### `test_local_evidence.py`

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `ScopeReceiptTests` L151 | 17 | `change_inventory`, `legacy_scope_document` (note-era scope receipt) | Frozen plan plus frozen legacy projection; retire with the scope-note runtime glue |
| `OrchestrationExclusionTests` L529 | 3 | `GLOBAL_PATHS_ALL_GATES`, `ORCHESTRATION_PATHS` | evidence-client `git_inputs/policy.rs` Rust test |

##### `test_resolved_plan.py`

`PlannerFixture` runs in-process `calculate_scope` on the real workspace,
using `ROOT`, `load_metadata`, `ENVIRONMENTS_CONFIG` and others.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `SelectionTests` | 6 | `PlannerFixture`; `affected_scope.py` | Frozen real-push corpus / ci-planner selection.rs |
| `ReleaseInventoryTests` | 1 | `PlannerFixture` | Frozen corpus |
| `SuiteOwnershipCorpusTests` | 16 | `SUITE_REGISTRY`, `validate_suite_registry` | ci-planner policy.rs L1 |
| `DependentSeamTests` | 3 | `PlannerFixture` | Frozen corpus |
| `AreaGroupingTests` | 8 | `package_area`, `manifest_directory` vs sniff | sniff area derivation L1 plus the area-drift comparison |
| `TargetCoverageTests` | 7 | `CHECK_ENVIRONMENT`, real plan | Frozen corpus |
| `EnvironmentCoverageTests` | 2 | `PlannerFixture` | Frozen corpus |
| `PlanDocumentTests` | 5 | `PlannerFixture` | Frozen corpus plus plan_contract |
| `StoredPlanDocumentTests` | 2 | `affected_scope` plus the pre-push `affected_scope_stub.py` | Frozen plan fixtures; replace the hook stub |
| `FreshOutputGuardDemandTests` | 5 | `fresh_output_guard_demand` | ci-planner selection.rs L1 |
| `ClosurePathTests` | 4 | `PlannerFixture` | Frozen corpus |
| `ProhibitionTests` | 6 | `PlannerFixture` | Frozen corpus / apply L1 |
| `ResultCompletenessTests` | 3 | `area_slug`, `legacy_scope_document` | Frozen corpus plus `ci-planner project` |
| `BuildOwnershipTests` | 21 | `apply_accepted_cells`, `archive_producers`, `build_owner_matrix`, `build_key.planned_key` | Frozen corpus plus biscuit-hash key tests |
| `ScopeReceiptMigrationTests` | 3 | `legacy_scope_document` | Frozen historical fixtures |
| `ChangeInventoryEndToEndTests` | 5 | `affected_scope.py`, `read_known_failures`, `apply_accepted_cells` | Real Rust adapter |
| `RowAdapterOracleTests` | 3 | `row_sets`, `legacy_scope_document` | Frozen corpus plus `ci-planner project` |
| `RowSetBoundaryTests` | 3 | `row_sets` | Frozen corpus |
| `CellContractTests` | 15 | `row_sets` (real plan) | Frozen plan plus the retained `cell_contract.py` |
| `ArchiveGuardCorpusTests` | 2 | `ARCHIVE_GUARD_SUITE`, `SUITE_REGISTRY`, `validate_suite_registry` | Frozen corpus plus policy.rs |
| `ReportingGenerationTests` | 10 | `affected_scope.py`, `rust_channel`, `apply_accepted_cells` | Frozen corpus plus the real Rust adapter |
| `ReportingCommandEvidenceTests` | 3 | `apply_accepted_cells` | Rust apply L1 / frozen |
| `ReportingFreshOutputGuardTests` | 3 | `fresh_output_guard_demand` | ci-planner selection.rs L1 |
| `GuardOwnerTests` | 6 | `estimate_jobs`, `apply_accepted_cells`, `build_owner_matrix`, `legacy_scope_document` | Frozen corpus plus projection.rs |

##### `test_build_key.py`

Imports `build_key`.

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `HelperResolutionTests` L27 | 7 | `build_key.helper_command`, `planned_keys`, `HELPER_ENV` | Retire with `build_key.py` (Python-only boundary); the `ci-build key` contract test covers it |
| `DigestTests` L141 | 7 | `planned_key`, `KEY_SCHEMA_VERSION` | biscuit-hash deterministic key Rust tests |
| `CanonicalizationTests` L209 | 1 | `planned_key(s)` | biscuit-hash Rust test |

##### `test_post_merge_report.py`

| Class | Tests | Planner symbol used | Replacement |
| --- | --- | --- | --- |
| `ReplayFixtureTests` L1683 | 4 | Runs `affected_scope.py --apply-to` to regenerate and compare the replay plan | Real Rust adapter `ci-planner apply` (regenerate the frozen replay) |

The production module `post_merge_report.py` also imports
`affected_scope.area_slug` lazily (line 788). That import moves to the sniff
area slug.

Production planner callers outside tests, for the caller inventory:

- `companion_suites.py`: `SUITE_REGISTRY`, `companion_records`,
  `COUNTS_OUT_PLACEHOLDER`
- `local_evidence.py`: `GLOBAL_PATHS*`, `ORCHESTRATION_*`,
  `parse_just_recipes`, `just_recipe_closure`, `EVENT_NAMES`,
  `legacy_scope_document`
- `post_merge_report.py`: `area_slug`
- `seed.py`, `evidence_cutover.py`, `release_path.py`: invoke
  `affected_scope.py`
- `schema.py`: mentions it in docs only

**Section 2 totals:** 79 test classes (plus 7 helper bases: `StepRun`, `CrossCheckHarness`, `EvidenceFixture`, `ObservationFixture`, `RigCellFixture`, `HostedFixture`, `PlannerFixture`) across 9 files,
686 runtime test methods.

| File | Classes | Tests |
| --- | --- | --- |
| `test_ci_local.py` | 10 | 109 |
| `test_completion.py` | 2 | 9 |
| `test_cross_check.py` | 5 | 111 |
| `test_evidence_reuse.py` | 27 | 224 |
| `test_hosted_observations.py` | 5 | 52 |
| `test_local_evidence.py` | 2 | 20 |
| `test_resolved_plan.py` | 24 | 142 |
| `test_build_key.py` | 3 | 15 |
| `test_post_merge_report.py` | 1 | 4 |

Most of these depend on the planner only through a fixture constructor:
`EvidenceFixture`, `HostedFixture` and `CrossCheckHarness`. One frozen plan
fixture per base replaces it.

#### Counts

There are 94 classes, not the 99 the brief estimated:

- 91 test groups.
- 3 helper or fixture classes (`ResolveForbiddenMetadata`, `ApplyFixture`,
  `DerivedGraphBase`).

There are 595 static test methods, 723 at runtime. The difference is 128
stamped rows: 123 in `RealWorkspaceTestInputTests`, 3 in
`RealWorkspaceDocumentationOnlyTests` and 2 in
`ArchiveGuardConfigurationInputTests`. The "~599" figure counts `def test_`
lines, including 4 inside embedded fixture source.

Primary disposition per test group (91):

| Disposition | Groups | Static methods |
| --- | --- | --- |
| port | 70 | 501 |
| port + frozen corpus | 16 | 84 |
| consolidate | 3 | 7 (`LockfileScopeBranchTests`, `TopLevelDirectoryFallbackTests`, `PreflightSkipTests`) |
| retire (dead code) | 2 | 3 (`LockfileScopeTests` 2, `MissingTomllibTests` 1) |
| redundant (whole class) | 0 | 0 |

Method-level overrides inside classes otherwise ported:

- 13 consolidated (AffectedScope just/comment cases).
- 2 retired (`comment_only_diff_is_not_a_content_change`,
  `an_interpreter_without_tomllib…`).
- 1 moved to evidence-client (`parse_just_recipes_shapes`).
- 1 redundant (`the_retired_allowlist_file_is_not_consulted`).
- Notes-authority halves of `InheritedCoverageEvidenceTests` and
  `InheritedBlockersAuthorityTests` retire with the notes path. This is an
  assumption to confirm against the R2 retirement plan.

Retained outside Rust:

- `DiffScopeParserTests` (15): retained Python `diff_scope`.
- `CompanionRunnerTests` (11): retained Python companion runner.
- `WorkflowContractTests` (1): test-toolkit workflow contract.

Real workspace versus synthetic:

| Input | Static methods | Runtime methods | Covered by |
| --- | --- | --- | --- |
| Real `cargo metadata` [RW] | 52 | 180 | Frozen real-push corpus |
| Shipped files only, synthetic metadata [RC] | 46 | 46 | Focused Rust cases that read the shipped file, or test-toolkit/repo contracts |
| Synthetic fixtures only | 497 | 497 | Must stay as focused Rust cases (or retained Python for diff_scope/companion runner) |

The 52 [RW] methods are:

| Class | Methods |
| --- | --- |
| `ArchiveGuardOnlyCellTests` | 18 |
| `RealWorkspaceTestInputTests` | 7 |
| `SelectedDependentReconciliationTests` | 6 |
| `RealWorkspaceAreaFanOutTests` | 4 |
| `RealWorkspaceRetirementScopeTests` | 4 |
| `RealWorkspaceNativeGuardTests` | 2 |
| `ArchiveGuardConfigurationInputTests` | 2 |
| `ArchiveInventoryClosureTests` | 2 |
| `CapacityGuardTests` | 2 |
| `DirectExecutionOracleTests` | 1 |
| `ExecutionPathTests` | 1 |
| `ArgumentsFileTests` | 1 |
| `LoadMetadataBoundaryTests` | 1 |
| `ReleaseEligibilityTests` | 1 |

`HistoricalDocumentationBlindSpotReplayTests` (2) is hermetic, but it
replays real pushes. It is counted as synthetic, and it is a natural
frozen-corpus case.

### Gates run

Scope came from `python3 scripts/ci/affected_scope.py` over this phase's
changed paths: packages `repo-deps`, `darkmatter`, `test-toolkit`, with
`change_class` `package`, so the gates are required. The planner narrowed
darkmatter to the two `shipped_schema_corpus` tests that read the changed
documents, and test-toolkit to the `ci_workflow_contracts` binary.

| Gate | Result |
|---|---|
| `python3 -I ci-planner/tests/fixtures/reference/capture.py --check` | 19/19 cases `ok`, about 28 s, no Git, Cargo, or network |
| negative checks (mutated `environments.json`; removed `cargo metadata` tape) | both fail with named differences |
| `python3 -m unittest test_affected_scope` (in `scripts/ci`) | 742 tests OK, 303 s (723 existing + 19 corpus) |
| pyflakes on `harness.py`, `capture.py` | clean |
| `just _lint repo-deps` | pass |
| `just test repo-deps` | 1160 passed, 1 skipped; none at or above 5 s |
| darkmatter, narrowed filter | 2 passed |
| test-toolkit `binary_id(test-toolkit::ci_workflow_contracts)` | 317 passed |

No Rust or path-handling code changed, so there was no Windows cross-check.
There were no pre-existing failures.
## Phase 2

Phase 2 builds the selection core: the `ci-planner` library and
`ci-planner-cli` binary, the shared plan contract in `evidence-client`, and
the Rule 9 decision binding. All 19 frozen corpus cases replay byte for byte
(plan bytes, stdout bytes, exit status, and error text). Nothing calls the
crate yet; the cutover is Phase 4.

### Interfaces

The interfaces were fixed before any parallel work.

- **Workspace members and recipes.** `ci-planner/lib` (package `ci-planner`,
  lib `ci_planner`) and `ci-planner/cli` (package `ci-planner-cli`, binary
  `ci-planner`) are root workspace members. `ci-planner/justfile` has the
  standard recipes plus `reference-replay` (the Rust replay) and
  `reference-check` (the Python replay).
- **Host boundary.** `host::Workspace` reads repository-relative `/` paths
  (`read`, `list`, `kind`, `read_external`). `host::Tools` runs
  `cargo_metadata`, `git_name_status`, `git`, `run`, and reads `env`.
  Production uses `FsWorkspace` and `ProcessTools`. The replay answers both
  from the case and refuses anything the case did not record. `Entry.link`
  marks a symbolic link, because the reference's `os.walk` and `rglob` list a
  linked directory but never descend into it.
- **Typed requests.** `request::{SelectRequest, ApplyRequest, Outcome}`, plus
  the legacy argv parser (`parse_legacy_argv`), which keeps `parse_args`'s
  refusals and their messages.
- **Shared plan contract.** `evidence_client::plan_contract` provides:
  - `load_document`, `load_plan`, `plan_version`, `canonical_plan`,
    `plan_sha256`, `PolicyDate`, and the readable/historical version lists;
  - `validate_resolved_plan`, ported from `schema.validate_resolved_plan`
    with every problem code in reference order;
  - `validate_anchor_input`, `blocking_evidence_problems`,
    `known_failure_problems`, `release_verdict_problems`,
    `plan_generation_problem`, and `reporting_mode`.

  `qualification::Plan::from_bytes` now reads through `load_document`.
- **JSON model.** The planner uses the evidence client's `canonical::Json`
  and `Object`, which keep insertion order like a Python dict. `canonical()`
  is the plan writer. The new `canonical::compact()` prints the stdout
  document in insertion order.
- **Build keys and package areas.** `biscuit_hash::planned_build_key`
  replaces the `ci-build key` subprocess; `scripts/ci-build.rs` calls it too.
  `sniff::filesystem::repo::package_area_from_manifest_dir` is the area rule
  (the planner maps `""` to `root`).
- **Generated tables.** `tables.rs` holds every module constant of
  `affected_scope.py`, generated from the imported module. Sets are listed
  sorted; the effective `SOURCE_SUFFIXES` is the module's second definition.
  `tables/suite_registry.json` embeds `SUITE_REGISTRY` in insertion order.

### Wave 1 and selection (parallel agents, one module each)

| Module | Ports | L1 tests |
|---|---|---|
| `discovery` (+`graph`, `paths`, `python`), `diff` | `load_metadata`, `member_dependency_graph`, `_solve_member_graph`, `_reject_member_replacements`, build closure, `parse_name_status`, gix committed diff, NUL argument tails | 98 |
| `inputs` (+`scan`) | `source_paths_by_package`, `suite_owner_paths`, `test_input_references`, `select_test_inputs`, `test_inputs.py::scan`, change inventory, archive guard inputs | 111 |
| `policy` (+`environments`, `baseline`, `package`, `suites`, `toolchain`, `pyfmt`) | `load_environments`, `load_skip_policy`, `validate_suite_registry`, `validate_package_ci`, sidecar/archive validators, toolchain and lockfile keys | 155 |
| `projection` (+`rows`, `owners`, `outcome`) | `attach_rows`, `classify_preflight`, `row_sets`, `build_owner_matrix`, `build_slices`, `estimate_jobs`, `legacy_scope_document`, outcome fields, guard-owner accounting | 82 |
| `evidence-client` `plan_contract/*` | `schema.validate_resolved_plan` and its helpers | 37 + 2 golden + 3 unit |
| `selection/readers`, CLI | input readers, argv parser, `select`/`apply`/`project`/`compatibility` | 30 + 8 |
| `selection/{cells,builds,schedule}`, `apply` | `package_cells`, `schedule_environments`, `producing_environments`, `derive_build_records`, `prune_build_records`, `apply_accepted_cells` | 69 |
| `selection/{scope,anchors,release}` | `calculate_scope`, post-merge anchors and carry-forward, release readiness through the release guard | 72 |
| `reference` replay | one test per corpus case, a guard that every case has a test, build-key tape vectors | 23 |
| `decisions` (Rule 9) | see below | 23 |
| `golden` | frozen plans are canonical and hash to the manifest digest | 1 |

### Rule 9: bound decisions

The new module is `ci-planner/lib/src/decisions.rs`.

- `validate_selection(bytes, today)` loads strictly, checks the readable
  generation, runs `validate_resolved_plan`, and requires the bytes to be the
  plan's canonical text. It returns a `Selection` holding the bytes, the plan,
  its SHA-256, and the ordered cell keys.
- `verify_selection(selection, context, verifier)` builds the evidence
  client's `VerificationRequest` with every cell in plan order. The verifier
  is a closure; production passes `qualification::decide`, and the adapters
  wire it in Phase 4. The function refuses any result that:
  - does not have one decision per cell in request order;
  - answers for another head or scope;
  - carries no gate-input policy digest, or a foreign one;
  - has accepted evidence that is missing or names another cell;
  - blocks a cell that was not requested.

  It returns an opaque `VerifiedDecisions`.
- `apply_evidence(selection, context, decisions, today)` checks every binding
  before it mutates anything: selection SHA-256, context digest, repository,
  scope, head, cell order, and policy digest. It then checks reuse
  eligibility:
  - an accepted pending cell the selection marks not reusable is refused;
  - evidence with another test filter is refused;
  - a cell the selection already settled (a gap, an omission, a reuse) is
    left as it is.

  It overlays through the same core as `apply_accepted_cells` (`overlay`
  with a reuse source), so rows and outcome fields are re-projected the same
  way. Only a cell's own `Accepted` decision reuses it.
- The reference-compatible `--apply-to` path is renamed
  `apply_carried_evidence` and kept for byte parity.

Requirement-to-test mapping, all in `tests/l1/decisions.rs`:

| Requirement | Tests |
|---|---|
| transplanted results | `binding::decisions_transplanted_to_another_selection_are_refused`, `binding::decisions_transplanted_to_another_context_are_refused` |
| incomplete or misordered results | `binding::an_incomplete_result_is_refused`, `binding::reordered_decisions_are_refused`, `binding::a_result_for_another_head_or_scope_is_refused`, `binding::accepted_evidence_must_name_its_own_cell`, `overlay::a_known_failure_of_an_unrequested_cell_is_refused` |
| absent policy proof | `binding::absent_or_foreign_policy_proof_is_refused` |
| rejected evidence after an earlier pass | `overlay::rejected_evidence_after_an_earlier_pass_does_not_reuse` |
| nonreusable dependent checks | `overlay::a_nonreusable_dependent_check_is_refused_and_the_selection_is_unchanged` |
| preserved gaps | `overlay::a_governed_gap_is_preserved` |
| accepted L1 satisfies only its eligible check | `overlay::an_accepted_l1_satisfies_only_its_eligible_check` (on `dispatch-full`) |
| failure leaves the selection unchanged | `overlay::a_nonreusable_dependent_check_is_refused_and_the_selection_is_unchanged` (compares the `Selection` and its bytes before and after) |
| re-projection | `overlay::an_accepted_cell_is_reused_and_the_rest_keep_executing`, `overlay::no_decision_reuses_nothing` |
| request shape and context | `binding::the_request_lists_every_cell_in_plan_order`, `binding::a_malformed_context_digest_is_refused`, `binding::a_verifier_failure_is_refused` |
| selection bytes | `selections::*` (4 tests: canonical bytes, generation, malformed input, manifest digest) |
| known failures | `overlay::a_verified_known_failure_omits_its_cell`, `overlay::evidence_of_another_test_filter_is_refused` |

### Golden vectors

- **Canonical text.** `evidence-client/lib/tests/l1/plan_contract.rs::golden`
  holds four Python-computed vectors (text and SHA-256): `é` escaping,
  surrogate pairs, code-point key order (`~` < `￿` < U+1F600, which
  UTF-16 order would reverse), `-0` and integers above 2^64. It also checks
  that compact output keeps insertion order.
- **Plan digests.** `golden::frozen_plans_are_canonical_and_hash_to_the_manifest_digest`
  covers all 17 plan-writing cases.
- **Build keys.** `reference::build_key_tapes_match_planned_build_key` checks
  the build-key tapes.
- **Context digest.** There is no context digest vector yet: the context
  codec is Phase 3.

### Checkpoint: corpus replay

All 19 cases replay with identical plan bytes, stdout bytes, exit status,
and error text. Two differences were found and closed in production code:

- **Symbolic links.** `push-tooling` and `pr-claudine-all-os` read through
  symlinked directories. Walks now skip a linked directory (`Entry.link`),
  as `os.walk` does.
- **Missing listings.** The replay harness treats a recorded directory with
  no listing as a link, because the capture recorded no listing for one.

The remaining known differences are below. The corpus does not exercise
them; each is recorded as a deviation:

- **Unordered set iteration.** Some Python code iterates a `set` without
  sorting. Rust uses sorted order in these places:
  - `native_closure` label order: this affects only the insertion order of
    a `--resolved-plan` stdout, never the canonical plan;
  - test-input scan ties.
- **Error wording.** TOML and strict-JSON error text is the `toml` crate's
  and the strict loader's, not `tomllib`'s or `json`'s.
- **`events` values.** An absent, `null`, or empty `events` in
  `environments.json` is accepted. The plan's robustness rule requires this;
  the Python refused it.
- **Path handling.**
  - Discovery does not resolve symbolic links in path identity.
  - Non-UTF-8 paths are refused.
  - On Windows, a case-folded path is read with the workspace's stored
    spelling (below).
- **Defaults.** The policy date is UTC. `--artifact-repo` does no probe. The
  authority fallback runs `evidence-client operator cutover --output json`
  through `Tools::run`.

### Windows cross-check

`just cross-check ci-planner --os windows` took two attempts.

- **Attempt 1: 9 failures.**
  - 4 discovery tests failed because of a real defect.
    `Builder::read_file` derived the workspace-relative path from the
    case-folded identity spelling. On Windows it read `cargo.toml`, which a
    case-sensitive `Workspace` (a committed tree, or the replay) cannot find,
    so the member-replacement guard silently passed. The fix is
    `Builder::stored_spelling`, which reads with the workspace's stored
    spelling.
  - 5 policy tests built expectations without the doubled backslashes that
    Python's `repr` puts in an `OSError` message. The fix is the test helper
    `escaped`.
- **Attempt 2: pass, 663/663.**

Both lessons are recorded in `.claude/skills/os/windows-paths.md` (items 16
and 17).

### Gates run

The scope check
`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
selected packages `ci-planner`, `ci-planner-cli`, `evidence-client`, and
`test-toolkit` (a lint cell). The gates could not be skipped. The check sees
only uncommitted files; the author's tooling had already committed most of
this phase (`6be352e1e`, `5ff30aa71`, `6d0460e62`, `c3f70232f`,
`388b9e806`), so dependents were chosen from the full file list.

| Gate | Result |
|---|---|
| `just test` (ci-planner area) | 675 passed, 0 skipped; none at or above 5 s (slowest about 1.2 s, `reference::pr_claudine_all_os`) |
| `just lint` (ci-planner area) | clean |
| `cargo nextest run -p evidence-client` (full suite, once) | 1118 passed |
| `cargo clippy -p evidence-client --all-targets -- -D warnings` | clean |
| `cargo nextest run -p biscuit-hash` + `planned_build_key` doctest | 29 passed + 1 passed |
| `cargo nextest run -p sniff -E 'test(/package_area\|detection/)'` | 130 passed |
| `cargo nextest run -p repo-deps -E 'test(/build_key\|planned\|ci_build/)'` | 13 passed |
| `cargo clippy -p test-toolkit --all-targets -- -D warnings` | clean |
| `python3 -I ci-planner/tests/fixtures/reference/capture.py --check` | 19/19 `ok` |
| `just cross-check ci-planner --os windows` | pass on attempt 2 (663/663) |

There were no pre-existing failures. Two `inputs` tests had names starting
with `level2_` and `slow_`, so the tier filter kept them out of L1. They were
renamed (`tests_at_level2_in_a_mixed_tier_binary_are_still_not_units`,
`tests_named_slow_are_units_where_the_package_keeps_them_in_l1`) and now run.
The Windows run (663) predates the rename and the CLI package.
## Phase 3

Phase 3 adds shared plan transport: the planning context and its lookup
key, the lookup record, the conflict marker, the compatibility report,
lookup admission in the planner, selection-carrying inbox submissions and
their protected publication, and retention coverage of `plans/`.

### Shared contract (written first, before any parallel work)

`evidence-client/lib/src/plan_contract/transport.rs` holds every version-1
document and the types the three workstreams meet at:

- `PlanningContext` (`ci_planning_context` 1): repository ID, integration
  ref, base (null only for `unavailable_base`), head, tree, `diff_kind`
  (`computed`, `empty`, `full_workspace`, `unavailable_base`), change
  inventory digest, event, request mode, full-workspace and all-environments
  flags, explicit environment subset, whole-run proof digest, planner policy
  digest, approval state digest, post-merge proof digest, resolved-plan and
  build-key versions. Its canonical text's SHA-256 is the lookup key.
- `ChangeInventory`: the three sorted, de-duplicated path lists, hashed as
  the canonical `{"changed", "deleted", "renamed_from"}` object.
- `SelectionClaim` (`plan_selection_claim` 1): context, selection digest and
  length, policy evaluation date, next policy boundary, and the member
  exclusion expiry snapshot. `current_on(today)` is the reader's date check.
- `PlanEnvelope` (`plan_context` 1): a claim plus the verified `Producer`
  (`inbox_submission` ID or `workflow_run` `<run>/<attempt>`, with
  `started_at` seconds for retention).
- `PlanConflict` (`plan_conflict` 1): context digest, the published and the
  conflicting selection with their producers, `recorded_at`.
- `PlannerCompatibility` (`ci_planner_compatibility` 1): plan read/write
  versions, context/envelope/conflict versions, inbox protocol, gate-input
  policy version and digest, build-key version, implementation digest.
- `Candidate`, `CandidateSource`, `LookupSnapshot`: what readers collect
  and planner admission consumes.

Keys: `Keys::plan_context` (`rb/plans/context/sha256/<d>.json`) and
`Keys::plan_conflict` (`rb/plans/conflicts/sha256/<d>.json`). Readers:
`storage::plans::{get_lookup, get_conflict}`, bounded at 8 MiB, refusing a
record whose context does not hash to its name. All five kinds are in the
generation table. `inbox_submission` keeps generation 2: activation requires
exactly 2, so the selection attachment is an optional member, not a bump.

Tests: `evidence-client/lib/tests/l1/plan_transport.rs` (21 tests), with the
context and inventory digests checked against Python-computed vectors.

### Parallel work (three agents, disjoint files)

After the contract was fixed, three agents worked at the same time. Each ran
only the tests for its own slice. The full gates ran once afterwards, with
nothing else running.

**Planner context and admission (`ci-planner`).** The agent stopped while a
build was running, before it reported back. Its files were complete and
compiled. I finished the slice:

- Two tests were wrong. They read the live `.github/ci/environments.json`
  and assumed its earliest expiry was 2027-01-31; the table (live and
  frozen) has approvals that expire on 2026-12-31. The context tests now read
  the table frozen with the `pr-darkmatter-ci` corpus case. The boundary test
  now derives its dates from the prepared context.
- Two fixes in `context.rs`:
  - a comment described only governed gaps, but every capability
    declaration is hashed, and the comment now says so;
  - `unwrap_or_default()` on the loaded skip policy's `entries` became a
    located error.

What the slice provides:

- `build.rs` embeds `IMPLEMENTATION_SHA256`, which covers these files and
  the dependency declarations:
  - `ci-planner/lib/src/**`;
  - `evidence-client/lib/src/{plan_contract,canonical}{.rs,/**}`;
  - `biscuit-hash/lib/src/xx.rs`;
  - `ci-planner/lib/{Cargo.toml,build.rs}`.

  Each file is framed by its repository-relative path and length, with CRLF
  normalized to LF.
- `context::prepare_context` never calls `Tools`. It binds the inventory, the
  `POLICY_INPUTS` (10 fixed paths), and the approval state. It also reports
  why a request cannot publish: anonymous, worktree preview, partial paths,
  release, manual full, or unbound paths.
- `selection_claim` builds a claim from a pristine `select` outcome.
  `Outcome::exclusion_expiries` carries every member's time-bounded
  exclusion and never enters the plan or stdout bytes.
- `admission::admit` validates every candidate before it chooses one, and
  reports a named `Miss`: `unpublishable`, `post-merge-fresh`, `absent`,
  `unavailable`, `conflict`, `disagreement`, `invalid`, or `stale-policy`.
- `resolve_selection` returns the reused `Selection` on a hit. On a miss it
  runs `select` and reports the miss.
- `check_plan_against_context` compares `schema_version`, `head`, `base`,
  `event`, `full_scope`, and `diff_available`, and refuses any release
  fields.
- CLI: `compatibility --json` now prints `PlannerCompatibility`, and
  `apply --context FILE` refuses a contradicting selection.
- Docs: `ci-planner/docs/plan-reuse.md`.

**Selection publication (`evidence-client`).**

- `InboxManifest.selection` is an optional `{claim, selection}` pair of
  attachments. A selection-only submission has no cells and no collections.
- `ValidatedSubmission::selection_claim` returns the claim, and
  `inbox::prepare_selection` builds a selection-only submission.
- `plan_publication::{check_selection, publish_selection,
  collect_candidates, publish_submission_selection,
  collect_run_selection}` are new.
- The hosted constants are `PRISTINE_SELECTION_ARTIFACT`
  (`ci-pristine-selection-<attempt>`), `PRISTINE_SELECTION_CLAIM`, and
  `PRISTINE_SELECTION_MEMBER`.
- `provenance::record_selection_ingestion` is new, and the
  `inbox_ingestion` receipt has an optional `selection` member.
- `inbox ingest` publishes a verified selection before it acknowledges the
  submission. `hosted ingest` publishes a trusted `main` run's pristine
  selection and refuses one from a pull request.
- Docs: inbox.md, hosted.md, storage.md ("Shared selections"), cli.md,
  contracts.md, and `schemas/ci-evidence.yaml`.

**Retention of selections (`evidence-client`).**

- `retention/plans.rs` classifies plan bytes, lookups, and markers in the
  existing sweep:
  - lookups are grouped by repository, ref, event, request mode, and exact
    base;
  - a lookup is superseded by a strict-descendant head, decided by
    `Ancestry::before`, and pruned 14 days after the earliest successor's
    `started_at`; the supersession is persisted in
    `plan_supersession_page` documents;
  - plan bytes are deleted only after two sweeps at least 24 hours apart
    agree they are unreferenced, and lookups are deleted before the bytes
    they name;
  - markers are never deleted;
  - any plan problem withholds every plan deletion in that sweep.
- Citations come from anchors, anchor certifications, run records'
  `post-merge-record.json`, promotions, release manifests, and every
  lookup.
- Generations changed: `sweep_manifest` is 3 (reads 2 and 1),
  `retention_certificate` is 2 (reads 1), and `plan_supersession_page` 1 is
  new. `Document::READS_EARLIER` lets the manifest read earlier generations.
- The anchor, promotion, and release `put_plan` callers call
  `retention::plans::reverify_plan`, which restores cited bytes that a sweep
  deleted.
- `retention run` output is version 2 and has a `plans` block.
- Docs: retention.md, input-validation.md, cli.md, anchors.md,
  promotion.md, release.md, and `docs/cicd/schema-versions.md`.

**Docs I wrote:**

- `evidence-client/docs/plan-transport.md`, the page the module doc links
  to;
- the key-layout rows in input-identity.md;
- the overview module rows;
- the schema-version rows for the five transport kinds and the optional
  inbox `selection` member;
- the dependencies note for the build-dependency.

### Requirement-to-test map

| Requirement | Tests |
| --- | --- |
| order independence, Python vectors | `plan_transport::vectors::the_context_digest_is_order_independent_and_matches_the_vector`, `…::the_inventory_digest_tags_each_list_and_ignores_order_and_repeats` |
| producer/time metadata excluded from the key | `plan_transport::vectors::producer_and_time_metadata_never_change_the_key` |
| distinct diff/override/base/event/policy/proof states | `plan_transport::vectors::each_distinct_planning_state_has_its_own_key`, `ci-planner context::key::{each_diff_kind_has_its_own_key, overrides_and_proofs_change_the_key, every_fixed_policy_input_is_bound}` |
| same-state date reuse | `plan_transport::vectors::a_same_state_later_date_reuses_the_record_until_its_boundary`, `context::key::the_same_approvals_on_two_dates_share_a_key` |
| field and document shapes (matrix) | `plan_transport::{context_fields, envelope_fields, claim_fields, marker_and_report}::*` |
| bounded, misnamed, and corrupt reads | `plan_transport::store::*` |
| policy expiry is the loader's located error | `context::key::an_expired_approval_is_the_loaders_located_error` |
| exclusion snapshot covers unselected members | `context::exclusions::the_snapshot_holds_an_unselected_members_exclusion` |
| implementation digest | `context::implementation::*` |
| hits and named misses, Cargo disabled, evidence restores execution | `ci-planner admission::*` |
| CLI wiring | `ci-planner-cli wiring::{compatibility_prints_the_versioned_report, apply_refuses_a_selection_that_contradicts_its_context}` |
| publication ordering, faults, conflicts, ingestion, hosted, candidates | `plan_publication::{publication, inbox_ingestion, candidates, hosted_runs}::*` (21 tests) |
| inbox selection matrix with a selection-only control | `inbox::{a_selection_only_submission_round_trips_and_a_result_manifest_is_unchanged, selection_manifest_shapes_are_refused_at_their_pointer, selection_payloads_that_do_not_match_their_submission_are_refused_before_transport}`, plus the two existing tree/member matrix tests with a selection-only control |
| retention of plans | `retention_plans::*` (18 tests) |

### Affected scope

`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
reports `change_class: package` and the packages `ci-planner`, `ci-planner-cli`, `evidence-client`,
`evidence-client-cli`, `test-toolkit`, `darkmatter`, `darkmatter-cli`.
- **darkmatter**: selected because a changed test input is read by its schema mirror test (`schemas/ci-evidence.yaml`).
- **test-toolkit**: selected because a changed suite input is owned by its guards.

Each selected package's tests were run (below). The working tree also holds uncommitted Phase 2 files,
so this scope is a superset of Phase 3's.

### Archive-path guard finding

`just test test-toolkit` first failed in
`archive_path_guard::no_archive_executed_target_bakes_in_a_producer_path`. The cause was
`ci-planner/cli/tests/l1/wiring.rs:10`, which spawned the binary through
`env!("CARGO_BIN_EXE_ci-planner")`, a compile-time path that does not survive an archived (WSL2) run. The
line predates Phase 3, but it is in this phase's scope, so it was fixed: it now uses
`biscuit_test_harness::bin_exe!("ci-planner")`. The guard and the planner suites were rerun green.

### Gates run

| Command | Result |
| --- | --- |
| `just test` (ci-planner) | 704 passed, 0 skipped, none slow |
| `just lint` (ci-planner) | clean |
| `just reference-replay` (ci-planner) | 23 passed |
| `just test` (evidence-client) | 1272 passed, 2 skipped, none slow |
| `just lint` (evidence-client) | clean |
| tier coverage check (both areas) | 0 stranded |
| `just test test-toolkit` | 615 passed, 4 skipped (after the guard fix) |
| `just test darkmatter` | 17269 passed, 10 skipped |
| repo-deps clippy and its inbox/plan/scope test filter | clean; 231 passed |
| `just cross-check ci-planner --os windows` | pass: 693 passed |
| `just cross-check evidence-client --os windows` | pass: 1176 passed, 2 skipped |

The Windows cross-checks passed on the first attempt, so the spec gets no `os_failing`. The
evidence-client leg recorded no observation for this head, because the remote tree is the uncommitted
working tree and evidence publication is paused. That is expected and has no effect on the result.
## Phase 4

Phase 4 prepares the bootstrap release path and switches every planner
caller (hook, local tools, hosted scope, release) to the Rust planner.

Baseline before any edit: `just test` in ci-planner, 704 passed, none slow.

Work was split into slices with disjoint file ownership:

1. wave A, in parallel: bootstrap (release registration, pin, setup action), the planner
   CLI adapter surface, the host hook, and the local tools;
2. wave B: hosted scope (workflows), built on the setup action and CLI surface from wave A;
3. wave C: adapter join (contract tests, Python test migration, rollup, schemas).

### Bootstrap (release registration and pin)

- `ci-planner-cli` is registered for release as assets-only with four targets and no Windows target:
  - `release-plz.toml`, `release_path.APPROVED_RELEASE_SET`, `docs/deployment.yaml` (every channel off);
  - `.github/distribution/rollout.json` (a pending `live-release` entry);
  - `scripts/ci/distribution.py` (`PACKAGE_TARGETS`, `ROSTER`, `ASSETS_ONLY`);
  - `scripts/distribution/build.sh` (the smoke step saves `ci-planner compatibility --json`).
- The new `.github/actions/setup-ci-planner/{action.yml,install.py}`:
  - reads `.github/ci/ci-planner-pin.json` (kind `ci_planner_pin`, v1);
  - verifies size and SHA-256 before extraction, restricts the archive members, then checks `--version` and the
    canonical `compatibility --json` against the pin;
  - exports `BISCUIT_CI_PLANNER`;
  - refuses a Windows runner (`no Windows asset`).
- `scripts/ci/ci_planner_pin.py generate|check` reuses the installer's validator. No real pin exists: it can only be
  generated from published provenance (production sequence step 2).
- Tests: `test_setup_ci_planner.py` (45), `test_setup_evidence_client.py` (35), `test_release_path.py` (9),
  `test_distribution.py` (301, run in a venv with PyYAML and semver), `scripts/distribution/test_inspect.py` (59).
- The Rust planner's copy of the allowlist (`policy/toolchain.rs`) now has four packages, and its policy tests were
  updated. The frozen corpus predates the planner's registration, so the replay harness appends the
  `ci-planner-cli` allowlist entry to every frozen `release-plz.toml` (`RELEASE_ALLOWLIST_AMENDMENT` in
  `tests/l1/reference.rs`). No case names the planner as a candidate, so no frozen plan moved: `just reference-replay`
  passed 23 of 23.

### Local tools

- New `scripts/ci/ci-planner.sh` launcher, with two modes:
  - `calc`: `cargo build --locked -p ci-planner-cli`, so the source build stays fresh, then runs the built binary;
  - `carried`: runs an already-built binary from the target dir whose `compatibility --json` reads the plan's
    `schema_version`, with no Cargo call; it builds only when no compatible binary exists.

  `BISCUIT_CI_PLANNER` overrides both modes, and a `ci-planner` on PATH is never used.
- Each caller now goes through the launcher:
  - `just/ci-local.just`: every calculation and carried-plan call. `--plan-in` validates and projects the plan. A
    recheck of local bans on the work this host executes is new.
  - `seed.py` and `cross-check.sh`: `calc select`, always on the local host.
  - `companion_suites.py`: no longer imports the planner. It reads the frozen Rust `suite_registry.json` and takes
    `--plan FILE --package PKG` to run the records the plan carries.
- Tests: `test_ci_planner_launcher.py` (9 tests, zero Cargo calls in carried mode); `test_seed.py` (40).
- By hand: `just ci-local --plan` rendered a full plan (authority `paused`). A `--plan-in` plan with an unknown
  generation was refused with exit 2.
- Fixture migration of `test_ci_local.py`, `test_cross_check.py`, and `test_affected_scope.CompanionRunnerTests` is
  join work (below).

### Planner CLI adapter surface

The new library module `ci_planner::adapter` and three CLI commands (help text, and `ci-planner/docs/plan-reuse.md`):

- `ci-planner context … --repository-id N --integration-ref REF [--request-mode recheck|full] [--whole-run-proof SHA]
  --context-out FILE`:
  - writes the canonical `ci_planning_context` and prints `{publishable, context_sha256, unpublishable}`;
  - reads the head tree and committed diff in-process with gix;
  - a caller's path list that differs from the committed diff makes the request `partial-paths`.
- `ci-planner resolve [select flags] [context flags] --context FILE [--candidates FILE] --plan-out FILE
  [--claim-out FILE] [--status-out FILE]`:
  - rebuilds the context from its own flags and refuses a context file that differs, naming the first differing
    member;
  - reuses a candidate's exact bytes, or calculates;
  - stdout is what `select` prints;
  - the status file is `ci_planner_resolution` v1 (resolution, miss, source, digests, claim).
- `ci-planner apply --selection F --context F --verification F --scope main|prs/N|branches/<d> [--overlay-failures]`:
  the bound path. The receiver recomputes the selection digest, the context (head, tree, digest), the repository,
  the scope, the cell list and order, and the policy digest before anything is reused. Combining it with the legacy
  overlay flags is a usage error. Legacy `apply --accepted-cells` is unchanged.

Tests: `ci-planner/lib/tests/l1/adapter.rs` (25) and 11 CLI wiring tests (control plus invalid shapes per loader and
command, no file written on refusal).

### Hosted scope

- `ci.yml`:
  - the promote job and scope job install the pinned planner from a `refs/heads/main` checkout
    (`planner-trusted/.github/actions/setup-ci-planner`);
  - the scope step sequence is: `context`, then (pull requests on r2 with credit) `evidence-client plan
    candidates`, then `resolve` (`rustup show` only when there is no candidate), then `evidence-client verify`, then
    bound `apply --verification`;
  - the notes authority keeps `local_evidence.py verify --cells` with the legacy `apply`;
  - `local_evidence.py scope-verify` and the scope-note fetch are gone (the notes fetch excludes
    `refs/notes/ci-local/scope`);
  - a trusted `push` run on r2 uploads `ci-pristine-selection-<attempt>`;
  - job outputs, artifact names, and `ci-gate` folding are unchanged.
- `release-publication.yml` installs the pinned planner. `release_path.py _run_planner`, `evidence_cutover.py`, and
  `evidence-client-bootstrap.yml` call `bash scripts/ci/ci-planner.sh calc select`.
- `evidence-client-bootstrap.yml` is kept: the evidence client's first release has not been bootstrapped (there is
  no `evidence-client-pin.json`).
- `_package-ci.yml` companion runs pass `--plan … --package "$PACKAGE"`, so they run the whole carried records.
- `evidence-ingest.yml` gained a plan-aware handoff report step; `hosted ingest` already publishes the selection.
  `evidence-maintenance.yml` fails the sweep when the pinned client is not plan-aware.
- New `evidence-client plan candidates --context FILE --snapshot-out FILE`. The snapshot format
  (`ci_planner_lookup_snapshot` v1) moved into `evidence-client` (`LookupSnapshot::{to_canonical, load}`), is
  registered in the generation table, and has its row in `docs/cicd/schema-versions.md`. The planner's adapter wraps
  it with identical bytes.
- Tests run:
  - evidence-client-cli `plan|compatibility`: 10 passed;
  - evidence-client `plan_transport|generations|plan_publication`: 70 passed;
  - `ci-planner` and `ci-planner-cli`: 732 passed;
  - both lints clean;
  - Python suites: `test_evidence_client` 36, `test_release_path` 9, `test_evidence_cutover` 10;
  - actionlint: clean.
- 27 `ci_workflow_contracts` tests then failed: 10 assert the old `ci.yml` and bootstrap text, and 17 come from the
  allowlist change and the release-path fixture workspace. Both groups are join work.

### Host hook

- `ci-push` plans in-process through a new seam on `PushSession` (`scripts/ci-push/planner.rs`, `host.rs`):
  - `select_scope` runs `ci_planner::select` over `FsWorkspace` with `HookTools`, which supervises children and
    strips the variables that pin Git to the hook's repository;
  - `submit_selection` and `tree_of` are the other two methods;
  - `policy_today` returns the UTC date.
- Under r2 with credit, the review runs `validate_selection`, then `verify_selection` (the bucket's real
  evaluation is the verifier), then `apply_evidence`. Notes, paused, and no-credit authorities use
  `apply_carried_evidence`. Constraints are still checked on the reviewed plan.
- Scope publication is replaced by a selection-only inbox submission at the same point: after every review, before
  the gates, in every mode. It is built from `selection_claim` and `inbox::prepare_selection`, and is withheld (with
  one info line) for an unpublishable context or a non-r2 or no-writes activation. A failed submission is
  advisory.
- Deleted: `SCOPE_NOTES_REF`, `publish_scope`, `publish_scope_note`, and the note attach, read, and push plumbing in
  `git.rs`.
- `repo-deps` gains `ci-planner` and `biscuit-file` under `local-tools` only.
- The ordinary lookup (`resolve_selection` with candidates) is **not** wired into the hook. Resolving needs the
  verified open-inbox batch, which only `evaluate_evidence` builds internally, and a push event's admission always
  misses (see decisions).
- Tests: `ci_push` lib 393, `ci-push` integration 81. Targeted cross-checks passed on Linux (451), Windows (446),
  and WSL2 archive mode (451).

### Join

- Python suites were migrated off planner imports:
  - fixture trees carry the real launcher, with stub or real `ci-planner` binaries;
  - the new `scripts/ci/real_planner.py` builds the binary once per process, or takes `BISCUIT_CI_PLANNER`;
  - frozen plans are under `scripts/ci/fixtures/frozen_plans/`.
- Final counts:

  | Suite | Passed |
  | --- | --- |
  | `test_ci_local` | 138 |
  | `test_cross_check` | 120 |
  | `test_resolved_plan` | 139 |
  | `test_evidence_reuse` | 224 |
  | `test_local_evidence` | 38 |
  | `test_completion` | 76 |
  | `test_hosted_observations` | 54 |
  | `test_post_merge_report` | 84 |

- Tests still on the Python planner, until Phase 5 retires it:
  - `FreshOutputGuardDemandTests`, because of plan versions 7 and 8;
  - `AreaGroupingTests.test_a_directory_named_like_the_root_area_is_refused`;
  - one `test_local_evidence` test of `scope-verify`.
- Tests removed, and what covers them now:
  - 14 scope-note receipt tests in `test_ci_local`: the path is gone; `adapter.rs` covers reuse;
  - six `JustRecipeIdentityTests` agreement checks: the fixture repo is not a workspace the Rust planner loads.
    This is a possible parity gap for Phase 5.
- `test_setup_ci_planner.py` and `test_ci_planner_launcher.py` are registered as `repo-deps` companion suites in
  all four registries: `scripts/Cargo.toml`, `SUITE_REGISTRY`, `suite_registry.json`, and
  `EXPECTED_COMPANION_OWNERS`.
- `ci_workflow_contracts`: 321 passed. The 10 old-text contracts were rewritten to the same invariants on the new
  commands. The allowlist contract and the release-path driver fixture now include `ci-planner-cli`. Four new
  cutover contracts:
  - no workflow runs the Python planner or the scope-note transport;
  - every planner run installs a trusted planner or uses the launcher;
  - no native Windows job installs the prebuilt planner;
  - the pristine selection is handed over only on push.
- `area-drift.yml` and `ci.yml`'s area-drift job build `ci-planner-cli` and `sniff-detection-cli` from the tree
  under test, which keeps that comparison independent of the pinned planner.
- `AREA_DRIFT_PATHS` gains `ci-planner/lib/src/policy/toolchain.rs` and `ARCHIVE_GUARD_OWN_INPUTS` gains
  `suite_registry.json`, in both planners. No frozen plan moved.
- `scripts/shipped_schemas.py` lists no CI formats; it regenerates only the Simplified Schema, Darkmatter, and
  Claudine artifacts. The CI format rows are in `docs/cicd/schema-versions.md`, which gained
  `ci_planner_resolution` and `ci_planner_pin`, and `.github/ci/schemas/README.md`. In both, the scope receipt is
  marked retired and stays readable as history.
- `ci-rollup` diagnostics and comments now name `ci-planner select`.
- `ci-rollup-tests` and `ci-build-archive-tests` run the real planner through `ci-planner.sh calc`, from the
  checkout found at run time. Both first strip the Cargo crate variables nextest sets, because a changed
  `CARGO_MANIFEST_DIR` made `ring` rebuild on every alternation and the tests hit their 30 s timeout.
- The Python corpus replay (`capture.py materialize`) applies the same `release-plz.toml` amendment as the Rust
  harness: `just reference-check` 19 of 19, `just reference-replay` 23 of 23.
- Docs corrected for drift: `docs/dependencies.md`, `docs/releases.md` (now the four-package restriction),
  `docs/distribution.md`, the ci-planner README and docs, `docs/topics/ci-cd.md`, `.github/ci/README.md`,
  `docs/cicd/test-inputs.md`, and the rust-devops skill.
- At the end of Phase 4, `CLAUDE.md` still named `affected_scope.py` as the canonical planner. Phases 5–6 corrected
  it to name the Rust `ci-planner`; no author edit remains outstanding.
- After merge, `test_affected_scope.RealWorkspaceTestInputTests` failed: test-toolkit had newly declared
  `ci-planner/lib/src/tables.rs` in `source-inputs`. I added the path to
  `DECLARED_SOURCE_INPUTS`, and the class reran green (132).

### Deployment boundaries

The working tree holds the cutover, which includes the bootstrap. Phase 6 exports the two patches with a temporary
index.

The **bootstrap** change is the following files, or the named hunks:

- `release-plz.toml`, `.github/distribution/rollout.json`, `docs/deployment.yaml`, `scripts/ci/distribution.py`,
  `scripts/distribution/build.sh`;
- the `APPROVED_RELEASE_SET` hunk of `scripts/ci/release_path.py`;
- `.github/actions/setup-ci-planner/**`, `scripts/ci/ci_planner_pin.py`, `ci-planner/docs/installation.md`;
- the tests `test_setup_ci_planner.py`, `test_distribution.py`, `test_release_path.py`,
  `scripts/distribution/test_inspect.py`;
- the planner's allowlist (`policy/toolchain.rs` with `tests/l1/policy.rs`), and both corpus amendments
  (`tests/l1/reference.rs` and `capture.py`, with the corpus README);
- the test-toolkit release-path driver and the allowlist contract;
- the roster parts of `docs/distribution.md` and `docs/releases.md`;
- the suite registration of `test_setup_ci_planner.py`.

Every workflow keeps the Python planner in that patch.

Everything else is the **cutover**. It cannot pass CI until `.github/ci/ci-planner-pin.json` exists (production
sequence step 2): until then, the scope, promote, and release-publication jobs fail at the planner install, before
any plan, by design.

A bootstrap-only fixture run was not executed in this phase. The working tree cannot hold both states at once, so
that rehearsal stays in Phase 6.

### Gates (run once, after every slice was merged, with no slice running)

| Command | Result |
| --- | --- |
| `just test` (ci-planner) | 732 passed, none slow |
| `just lint` (ci-planner) | clean |
| `just reference-replay` / `reference-check` | 23 / 19 passed |
| `just test` (evidence-client) | 1278 passed, 2 skipped, none slow |
| `just lint` (evidence-client) | clean |
| `just check-tier-coverage ci-planner` / `evidence-client` | 0 stranded |
| `just test repo-deps` | 1164 passed, 1 skipped, none slow |
| `cargo clippy -p repo-deps --all-targets --all-features -D warnings` | clean |
| `just test test-toolkit` | 619 passed, 4 skipped, none slow |
| narrowed dependents (darkmatter 2, darkmatter-cli 1, sniff 2) | passed |
| `python3 scripts/ci/test_affected_scope.py` | 741 of 742, then the one failure fixed and its class 132 OK |
| `python3 scripts/ci/test_resolved_plan.py` | 139 OK |
| `just cross-check ci-planner --os windows` | pass |
| `just cross-check evidence-client --os windows` | pass (1179 passed, 2 skipped) |

Scope: `affected_scope.py` over the working tree reported `change_class: package`, with the packages
`ci-planner`, `ci-planner-cli`, `evidence-client`, `evidence-client-cli`, `repo-deps`, `test-toolkit`,
`darkmatter`, `darkmatter-cli`, and `sniff`. The last three were narrowed test-input cells and were run as such.

Load-sensitive: `test_cross_check RigPublicationRunTests.test_an_interrupted_leg_records_nothing_and_keeps_earlier_proof`
failed once while ten Python suites ran in parallel, then passed three times alone and in a full solo run.

Note: during the gates, an outside process committed the working tree (`c5ee93a46` through `41df3cce5`, author
Ken Snyder). Only the final `test_affected_scope.py` edit and these log and plan updates are uncommitted. This phase
made no commit.
## Phase 5

Phase 5 proves the executable paths of the Rust planner and retires the Python planner and the scope-note
transport.

Start: tree clean apart from the Phase 4 bookkeeping (log, plan, one `DECLARED_SOURCE_INPUTS` row in
`test_affected_scope.py`, which this phase deletes).

Work was split into four parallel slices with disjoint file ownership:

1. **evidence-client retirement**: note-only `scope.rs` APIs and `scope record|verify` CLI wiring, the scope
   classification in `migration/notes.rs`, the scope-note inventory branch in `tools/evidence-store`, the retired
   entries in `scripts/ci/gate-input-policy.json`, and the `JustRecipeIdentityTests` parity check;
2. **Python retirement**: `affected_scope.py`, `test_affected_scope.py`, `test_inputs.py`, `build_key.py`,
   `test_build_key.py`, the hook planner stub, the scope glue in `local_evidence.py`, the suite registries, recipes,
   and workflow contracts; `DiffScopeParserTests` and `CompanionRunnerTests` move to retained Python suites;
3. **executable-path proof**: the prebuilt smoke with failing toolchain shims, and the hermetic adapter-path audit
   (hook, local, hosted, admission);
4. **documentation drift**: Markdown, skills, ci-planner source comments, and the historical capture tools that
   named the deleted files.

### Executable-path proof

- New `ci-planner/cli/tests/l1/prebuilt_smoke.rs` runs the built `ci-planner` binary:
  - the environment is cleared;
  - `PATH` holds only logging shims for `cargo`, `rustc`, `rustup`, `git`, `python3`, `python` and `ci-build`;
  - every shim exits 3, except that `cargo` answers the exact `metadata --no-deps --offline --format-version 1`
    argv with a canned document.

  Six tests, each about 0.7 s:

  | Test | Proves |
  | --- | --- |
  | `a_published_hit_runs_no_subprocess` | `context` and `resolve --candidates` reuse the published bytes, and the log is empty |
  | `carried_plan_operations_run_no_subprocess` | bound `apply --verification` and `project --plan` log nothing |
  | `a_qualified_failure_returns_the_executing_row_without_selection_calls` | a pass reuses the cell; a qualified failure returns its row; zero calls; the pristine selection bytes are unchanged |
  | `a_cold_miss_runs_only_the_metadata_call_and_compiles_nothing` | `resolve` with no candidates, and `select`: the log is exactly the metadata call |
  | `a_missing_or_corrupt_published_selection_recalculates` | miss `invalid`, recalculation, only the metadata call |
  | `a_failed_recalculation_emits_nothing_and_fails` | exit 1, empty stdout, the old plan target untouched, no claim, status or temporary file |

  On Windows, `Command` resolves only `cargo.exe`, so script shims cannot work there. Instead `PATH` is an empty
  directory, and a successful run proves that nothing was spawned. The Windows leg has not run yet; CI covers it.
- The smoke found no unexpected subprocess. It did find two defects, both fixed:
  1. `project` treated `evidence_rejections` as required, but the plan contract makes it optional (fix in
     `ci-planner/lib/src/projection.rs`; regression test `wiring::project_reads_an_absent_evidence_rejections_as_none`).
  2. `PolicyDate::next_day` rolled 9999-12-31 into `10000-01-01`. `--claim-out` wrote that date and
     `SelectionClaim::load` then refused it.
     - `next_day` now returns `None` past 9999-12-31: an approval expiring on that date never expires. Callers
       updated: `context.rs` (two places) and the claim validator.
     - Regression tests: `plan_contract::tests::the_day_after_crosses_month_and_year_boundaries`,
       `plan_transport::a_claim_for_an_exclusion_that_never_expires_has_no_boundary_and_round_trips`, and the smoke
       fixture, which now uses the original failing input `9999-12-31` end to end through `--claim-out`.
- Hermetic adapter-path audit (requirement → test):

  | Requirement | Test(s) | |
  | --- | --- | --- |
  | Malformed request / failed recalculation: no dispatch, nonzero exit (hook) | `ci-push` `orchestration.rs::a_planner_failure_blocks_naming_the_revision_and_its_error`, `::a_later_context_failure_publishes_nothing_and_runs_no_gate`; `run.rs::a_malformed_line_blocks_the_whole_push_before_review` | existing |
  | Same (local) | `test_ci_planner_launcher.py::test_carried_with_no_compatible_binary_and_no_cargo_fails_clearly`, `::test_an_override_that_cannot_read_the_plan_is_refused_rather_than_replaced`; `test_ci_local.py::test_a_truncated_args_file_fails_and_runs_nothing` | existing |
  | Same (hosted `resolve`) | `prebuilt_smoke::a_failed_recalculation_emits_nothing_and_fails`; `wiring::resolve_reads_its_context_and_candidates_before_planning` | added + existing |
  | Missing/corrupt remote selection recalculates | `prebuilt_smoke::a_missing_or_corrupt_published_selection_recalculates`; `adapter::resolution::each_miss_is_reported_and_a_published_calculation_is_reused`; `admission::missing_corrupted_and_mislengthened_bytes_are_invalid` | added + existing |
  | Evidence removes/restores a cell; pristine selection unchanged | `prebuilt_smoke::a_qualified_failure_returns_the_executing_row_without_selection_calls`; `adapter::bound_apply::an_accepted_decision_reuses_and_a_later_rejection_restores_execution`; `admission::a_hit_runs_no_tool_and_current_evidence_restores_execution` | added + existing |
  | Local bans after the refresh | hook `orchestration.rs::an_executing_prohibited_cell_blocks_every_mode`; ci-local fed plan `parity.rs::the_real_recipe_refuses_a_fed_plan_a_later_constraint_forbids` | existing + added |
  | Stdout contract, diagnostics, atomic writes | `wiring::assert_accepted`/`assert_refused`, `::plan_out_replaces_the_target_with_the_canonical_plan`; `prebuilt_smoke` stderr and kept-target checks | existing + added |
  | Oversized plans/projections | `projection::an_over_limit_row_set_is_refused_with_a_named_error`, `::an_oversized_area_payload_is_refused_with_a_named_error`, `::the_combined_output_budget_refuses_many_small_areas`; `plan_transport::an_oversized_lookup_is_refused` | existing |
  | Provenance rejection | `test_setup_ci_planner.py` checksum, size, target, version and compatibility refusals | existing |
  | Admission of trusted runs and selection-only submissions | `plan_publication.rs::a_main_push_runs_selection_is_published_as_the_workflow_run`, `::a_pull_request_runs_selection_is_refused_as_a_shared_source`, `::an_untrusted_or_unbound_submission_is_never_a_candidate_or_a_conflict`; `orchestration.rs::scope_only_submits_heads_selection_built_from_its_claim` | existing |
  | Paused authority refuses, artifacts kept | `bucket.rs::paused_accepts_nothing_and_retains_a_bundle_without_uploading_it`; `orchestration.rs::an_authority_that_ingests_no_submission_withholds_the_selection::paused`; evidence-client-cli `producers.rs::inbox_submit_refuses_when_authority_is_unavailable` | existing |

### Retirement

- Deleted:
  - `scripts/ci/affected_scope.py`, `test_affected_scope.py`, `test_inputs.py`, `build_key.py`, `test_build_key.py`;
  - `scripts/ci/fixtures/pre-push/affected_scope_stub.py`;
  - `evidence-client/lib/src/scope.rs` (`Revisions` moved to `migration/notes.rs`) and `evidence-client/docs/scope.md`.
- Moved to retained Python suites:
  - `DiffScopeParserTests` → `scripts/ci/test_diff_scope.py` (15);
  - `CompanionRunnerTests` → `scripts/ci/test_companion_suites.py` (11, plus 3 new tests: a carried record runs, an
    unattached suite exits 2, the registry is the Rust `suite_registry.json`).

  Both are registered in `scripts/Cargo.toml`, `suite_registry.json`, the owners list in `tests/l1/policy.rs`, and
  the `ci-local.just` and `test_ci_local.py` self-test lists. The two deleted suites are unregistered from all of
  them.
- Retired with their feature, or already covered in Rust:
  - `FreshOutputGuardDemandTests` → `projection.rs` generation tests;
  - `AreaGroupingTests…root_area…` → `policy.rs::area_a_real_directory_named_root_is_refused`;
  - `test_local_evidence.ScopeReceiptTests` (17) retires with the scope-note glue;
  - the Python corpus replay retires with the Python planner;
  - `HelperResolutionTests` (build key) tested only the Python helper lookup.
- Build-key coverage: `scripts/ci-build-tests.rs` (key format, stability, splitting, batch order, empty batch,
  generation refusal, file/stdin), `biscuit_hash::planned_build_key`, and `reference::build_key_tapes_match_planned_build_key`.
- `local_evidence.py` no longer imports a planner:
  - its gate-input tables come from `scripts/ci/gate-input-policy.json`;
  - `parse_just_recipes` and `just_recipe_closure` moved in unchanged;
  - `record_scope`, `verify_scope`, `SCOPE_NOTES_REF` and the `scope-record`/`scope-verify` subcommands are removed;
    nothing in a workflow, recipe or script called them.
- evidence-client:
  - the `scope-record`/`scope-verify` subcommands are removed; a new test
    (`the_retired_scope_commands_are_usage_errors`) shows both exit 2;
  - 11 lib and 4 CLI scope tests retired; nothing reads scope receipts any more;
  - `contracts::EXISTING` keeps the `scope-receipt` v1 row, because the compatibility document advertises that
    table;
  - `migration/notes.rs` never had a special scope class (only a comment named the ref). The import test keeps the
    scope note as a labeled frozen input and asserts that it is not read.
- `tools/evidence-store`:
  - the `kind: "scope"` inventory branch and the `scope_notes` counter are removed, with a new test that a scope
    receipt on the retired ref is neither listed nor counted;
  - the `collection-hosted-{pass,fail}` parity fixtures were stale before this phase. Their derived
    `scope_identity`/`observation_id` changed; the agent saw the same value at HEAD and at `42d5f900d`. They were
    regenerated with `pnpm exec tsx cli/capture-parity.ts`: 5 files, only those two values per record. `--check`
    then reports "297 files match".
- `scripts/ci/gate-input-policy.json`:
  - the retired `scripts/ci/affected_scope.py` entries are removed from `global_paths_all_gates` and
    `orchestration_paths`;
  - the `$comment` now names the current readers.
- `ci-planner/lib/src/tables.rs` drops `scripts/ci/affected_scope.py` from `AREA_DRIFT_PATHS` and
  `ARCHIVE_GUARD_OWN_INPUTS`. The test-toolkit guard-input count goes from 9 to 8.
- `post_merge_report.py` computes the area slug inline with the planner's rule (`/` → `--`).
- `ci-push`:
  - the fixture carries `gate-input-policy.json` instead of the stub;
  - the `ci-local` harness launcher projects through a `ci-push-test-tool` mode that links the planner library;
    before, it called the Python `--apply-to`.
- Frozen corpus. 15 of 23 reference-module tests failed after the unregistration. The frozen `scripts/Cargo.toml` and `cargo metadata`
  still declare `test_affected_scope.py` and `test_build_key.py` for `repo-deps`, and the compiled registry no
  longer knows them.
  - `tests/l1/reference.rs` gained `RETIRED_COMPANION_SUITES`, the same kind of replay amendment as the release
    allowlist. It strips the two names from the frozen manifest and metadata. Where a frozen plan or stdout names
    them, it strips their companion records and the `repo-deps` cells' `contract` digests from both the frozen and
    the actual document before comparing.
  - New test: `reference::the_retired_suite_amendment_removes_only_the_retired_suites`.
  - Result: `just reference-replay` 24 of 24 reference-module tests (19 corpus cases and five helper tests). With the two registry entries
    temporarily restored, the unamended replay passed 23 of 23, so the unregistration is the only cause.
- `ci-planner/justfile` drops `reference-check`, which replayed against the live Python planner. `capture.py`,
  `harness.py` and the evidence-client `capture.py` tools are labeled historical; they run only from a checkout at
  `41df3cce5` or earlier.
- Whole-workspace audits that lived only in the deleted suite are ported to the new
  `ci-planner/lib/tests/l1/workspace_audit.rs`:
  - new `policy::missing_tier_sidecars` (the first user of `HOSTABLE_L2_SIDECARS`);
  - `every_ci_hostable_l2_package_declares_the_sidecars_its_recipe_needs` (0.10 s);
  - `every_declared_source_input_is_spelled_by_a_declarer_l1_test` (2.4 s). It derives declarations from the
    manifests, so the hand-kept `DECLARED_SOURCE_INPUTS` tuple is gone;
  - synthetic negative cases for each.

  The real workspace passes both.
- `JustRecipeIdentityTests` parity: the six dropped checks are now one Rust test,
  `input_identity::each_just_edit_moves_exactly_the_gates_whose_ci_recipes_reach_it`. It covers the unreached
  module recipe, the unreached root recipe, a helper reached through a module call, the lint recipe, text outside
  any recipe, and a comment-only edit, each against all gates. No parity gap was found.
- Not ported:
  - the real-workspace comparison of the planner graph with Cargo's full resolve (it needs a full resolve; the
    small-workspace comparison is in `discovery.rs`). `docs/topics/ci-cd.md` states the gap;
  - `DependentSeamFixtureTests` (a real `cargo check` of a broken consumer);
  - `HistoricalDocumentationBlindSpotReplayTests`.
- No-live-reference proof:
  - `git grep -n "affected_scope\|import build_key\|import test_inputs" -- scripts .github .githooks just tools`
    finds only the negative assertions in `ci_workflow_contracts.rs`;
  - the one `refs/notes/ci-local/scope` in `ci.yml` is the deliberate fetch exclusion;
  - new contract `the_python_planner_and_its_helpers_are_retired`: the six files are absent, and nothing imports
    or runs them.
- Docs and skills corrected for the deletion (the full operations write-up is Phase 6), including `CLAUDE.md`'s CI
  Structure bullet, which now names `ci-planner`.

### Gates (run once, after every slice was merged, with no slice running)

| Command | Result |
| --- | --- |
| `just test` (ci-planner: ci-planner + ci-planner-cli) | 746 passed, none slow |
| `just lint` (ci-planner) | clean |
| `just reference-replay` | 24 passed (19 corpus cases + five helper tests) |
| `just test` (evidence-client) | 1266 passed, 2 skipped, none slow |
| `just lint` (evidence-client) | clean |
| `just check-tier-coverage ci-planner` / `evidence-client` | 0 stranded |
| `just test repo-deps` | 1165 passed, 1 skipped, none slow (see below) |
| `cargo clippy -p repo-deps --all-targets --all-features -- -D warnings` | clean |
| `just test test-toolkit` | 620 passed, 4 skipped, none slow |
| `tools/evidence-store`: `just test` / `just typecheck` / `capture-parity --check` | 981 passed / clean / 297 files match |
| darkmatter narrowed cell (`shipped_schema_corpus::shipped_markdown_{inline_schemas_parse_passively,named_type_references_resolve}`) | 2 passed |
| `cargo check -p claudine-catalog-types` (comment-only manifest edit) | clean |
| 21 Python suites, run serially (test_diff_scope 15, test_companion_suites 14, test_local_evidence 21, test_evidence_reuse 224, test_ci_local 138, test_cross_check 120, test_resolved_plan 133, test_post_merge_report 84, test_completion 76, test_schema 234, test_artifact_dirs 27, test_hosted_observations 54, test_publish_gaps 30, test_setup_ci_planner 45, test_ci_planner_launcher 9, test_seed 40, test_constraints 48, test_runner_loss 94, test_evidence_client 36, test_release_path 9, test_evidence_cutover 10) | all OK |
| `just cross-check ci-planner --os windows` / `linux` / `wsl` | pass (725 / 727 / 727) |
| `just cross-check ci-planner-cli --os windows` / `linux` | pass (19 / 19; the six smoke tests ran on Windows through the empty-`PATH` branch) |
| `just cross-check evidence-client --os windows` | pass (1170 passed, 2 skipped) |

Cross-check evidence was not published: the authority is `paused`, and the rigs tested a patched tree. The macOS
evidence is the local runs above. Hosted proof stays with CI and the post-merge lane.

Load-sensitive or warm-up: the first `just test repo-deps` run timed out three tests at 30 s:
`ci-build archive::tests::every_build_record_the_shipped_planner_writes_round_trips_through_this_reader`,
`…every_real_build_record_declares_only_payloads_the_producer_can_emit`, and
`ci-rollup tests::the_real_planners_plan_rolls_up`. Each runs the real planner through `ci-planner.sh calc`, which
runs `cargo build` first, and this phase's planner and evidence-client source edits made that build cold (26 s
alone, load average 7.5). Warm, they took 1.1–1.5 s alone, and the full rerun of the package recorded none at or
above 5 s.

Scope: `affected_scope.py` no longer exists, so the gate-skip check ran through the Rust planner:
`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs bash scripts/ci/ci-planner.sh calc select`.
It reported `change_class: package`, with the packages `ci-planner`, `ci-planner-cli`, `evidence-client`,
`evidence-client-cli`, `repo-deps`, `test-toolkit`, and `darkmatter` (the narrowed 2-test cell above). No gate was
skipped.
## Phase 6

Phase 6 finishes the operations documentation and rehearses the two deployment changes (bootstrap and cutover)
against fixtures.

Start: HEAD `41df3cce5`, with Phase 5's work uncommitted in the working tree (136 paths).

Handoff baseline: `f7cc37c24`. This branch's history interleaves this feature's commits with unrelated work. The
first such commit, `5ff30aa71`, precedes release, distribution and CI work this feature does not own. So no single
"before" commit exists. `f7cc37c24` is the last commit before the transport, adapter and retirement commits
(`c5ee93a46` onward). At that tree the `ci-planner` library exists, but every caller still runs
`affected_scope.py` and the scope note is active. That is the state the bootstrap change starts from.

Work ran as three parallel foreground slices with disjoint files (two documentation slices and the deployment
rehearsal). A second rehearsal slice then redrew the bootstrap boundary, after the first rehearsal showed the boundary
recorded in Phase 4 could not be deployed.

### Documentation

- New `ci-planner/docs/operations.md`, the operator page. It covers:
  - a "not yet live" callout: no planner release and no pin exist yet, so hosted scope, promotion and release
    publication fail at install, with no source-build fallback;
  - a Mermaid flow from the request through context, candidate lookup (R2 plus the open inbox), hit or
    recalculation, bound evidence apply, local bans, and projection, to the selection handoff and protected
    publication or a conflict marker;
  - stored selection versus runnable plan, with a worked example of evidence removing and restoring a cell;
  - miss handling, conflict inspection and repair, protected sweeping, hook modes and withheld submissions;
  - which callers look up and which publish: a re-check does not upload, and a seed publishes evidence, not
    selections;
  - pin generation, checking, updating, and recovery from a bad release or pin.
- Miss codes and their cost stay canonical in `ci-planner/docs/plan-reuse.md`, which `admission.rs` points at.
- New `ci-planner/docs/dependencies.md`, the per-area dependency page.
- Updated:
  - `ci-planner/README.md`, cut back to an overview;
  - `ci-planner/docs/{overview,installation,plan-reuse}.md`;
  - `docs/topics/ci-cd.md`: the "Planned: one Rust planner and published selections" section is now
    "Published selections", described as current behavior; the corpus check is `just reference-replay`;
  - `docs/cicd/{test-inputs,schema-versions,evidence-ingestion,release-planning}.md`;
  - `evidence-client/README.md` and `evidence-client/docs/{plan-transport,retention,cutover,operations,cli}.md`;
  - `.github/ci/README.md` and `.github/ci/schemas/README.md`. The "Planned: four documents" paragraph is now
    built behavior: six transport documents, all version 1 (`ci_planning_context`, `plan_selection_claim`,
    `plan_context`, `plan_conflict`, `ci_planner_compatibility`, `ci_planner_lookup_snapshot`), owned by
    `evidence-client`'s `plan_contract::transport`. The resolved plan and build key versions are unchanged;
  - `docs/distribution.md`: the planner pin is still not live, and the page now says what is built (generator,
    checker, setup action) and what waits (the first release, then the pin);
  - `docs/dependencies.md`;
  - skills: `rust-devops/{ci-cd,SKILL}.md` and `os/{ci-runners,windows}.md`;
  - root `CLAUDE.md`, two lines on the pinned planner and selection reuse.
- Drift found and corrected (the code was taken as right):
  - `test-inputs.md` said no audit checks declared `source-inputs`; `workspace_audit.rs` does;
  - `plan-reuse.md` said "five" pre-candidate miss checks; the code has six. It also said post-merge selections are
    published; re-checks are not;
  - `release-planning.md` described the retired scope receipt;
  - `schema-versions.md` named `schema.py` as the resolved-plan writer; the Rust planner writes it;
  - `ci-cd.md` used the retired `capture.py --check` and called the planner Python;
  - `rust-devops/SKILL.md` said `evidence-client-cli` is the only assets-only package; `ci-planner-cli` is one too;
  - `docs/dependencies.md` said `ci-push` writes a scope note;
  - a broken anchor in `evidence-client/docs/operations.md`.
- `ci-planner/docs/operations.md` and the log record operational consequences that the code implies:
  - **A pin change cannot validate itself in its own pull request.** The scope job installs canonical `main`'s pin,
    so the first pin, or a repair, fails the pull request's scope job. How it lands depends on branch protection.
  - **The first planner release has to come from a `main` that does not require a pin yet.** That `main` is the
    bootstrap.
  - **A hook selection is found by CI only when the hook was built from the same planner sources as the pinned
    release.** The implementation digest is in the context, so after any planner source change, lookups miss as
    `absent` until the pin moves.
  - **Push selections accumulate.** They are published, but pushes always recalculate, and lookups supersede each
    other only under one exact base.
- No caller skill covers CI (only `claudine` and `darkmatter` have `docs/use-skills`), so nothing was republished.
- The `.claude/skills/sniff` skill does not describe planner use, so it was not changed. The planner calls only
  `sniff::package_area_from_manifest_dir`.
- Two violations of the no-spec-names rule were seen and left alone, because they predate this work and are not
  about the planner: `docs/cicd/schema-versions.md`'s Source columns, and two `features/_unscheduled` names in
  `.github/ci/README.md`.

### Public command surface (`ci-planner 0.1.0`)

`ci-planner --help` lists `select`, `apply`, `context`, `resolve`, `project`, `compatibility`:

- `select`: `--repo --base --head --event --all --all-environments --environment --proven-event --anchors
  --full-recovery-anchors --release-packages-file --release-comparison --release-guard --constraints
  --resolved-plan --plan-generation --plan-out --arguments-file --deleted --renamed-from`
- `apply`: `--selection --context --verification --scope --overlay-failures --accepted-cells
  --accepted-environment --evidence-rejections --failure-decision --blocking-evidence --resolved-plan
  --plan-generation --plan-out`
- `context`: `--repository-id --integration-ref --request-mode --whole-run-proof --partial-paths --context-out`
  plus the selection request flags
- `resolve`: `--context --candidates --plan-out --claim-out --status-out`
- `project --plan FILE`
- `compatibility --json` prints (abridged):
  `{"kind":"ci_planner_compatibility","schema_version":1,"planner_version":"0.1.0","context_version":1,
  "envelope_version":1,"conflict_version":1,"inbox_protocol":2,"plan_read":[10,11],"plan_write":[10,11],
  "plan_default_write":10,"build_key_version":1,"gate_input_policy_version":1,"gate_input_policy_sha256":"487df1d2…",
  "implementation_sha256":"b6b19b0a…"}`

Schema versions: resolved plan 10 (11 under an `active` activation), unchanged by the port; build key 1; the six
transport documents are each version 1. Parity: the frozen corpus replays 24 of 24 reference-module tests (19 corpus cases plus five helper tests), here and in the bootstrap fixture copy. Every mismatch, removed rule, and test
transfer is accounted for in Phases 1–5 above.

Plan check for invented scope: Phase 6 added no CI cell, gate, matrix entry, or workflow. It added one L1 test,
`retention_plans::a_clean_store_is_certified_with_nothing_withheld_and_every_plan_counted`, which closes a gap the
rehearsal found.

### Deployment rehearsal

Everything is in `features/2026-11-06-rust-ci-planner/deployment/`:

- `export-patches.sh` builds both trees in a temporary Git index; `.git/index` is never touched, and its hash was
  checked before and after;
- `rehearse.sh` runs the bounded fixture rehearsal;
- `bootstrap-hunks.patch` and `bootstrap-holdback.patch` are its committed inputs;
- the generated outputs are `bootstrap.patch`, `cutover.patch`, `trees.env`, `rollback.stat`, and `rollback.files`;
- `README.md` holds the change boundaries, coupling decisions, rollback facts, findings, and the production
  checklist.

The first rehearsal ran every step green, and showed that the bootstrap boundary recorded in Phase 4 could not be
deployed. That boundary held only the registration, the pin tool and the setup action, so a release cut from it
would ship the baseline's stub planner (`select` was "not implemented yet"; there was no `context` or `resolve`) and
an evidence-client without plan transport. The mock asset had been built from the working tree, which hid this.

The boundary was redrawn:

- The bootstrap (162 files, tree `0c788fab84…`) holds the baseline plus:
  - the final `ci-planner/**` and `evidence-client/**`, including their docs;
  - the registration, pin tool and setup-action set;
  - the plan-aware guard in `evidence-maintenance.yml`, which depends on the evidence client alone.
- Four ci-planner tests compare the compiled suite registry with the live checkout, so they are held back to the
  cutover (`bootstrap-holdback.patch`): two in `policy.rs`, and all of `workspace_audit.rs`, a port of Python
  suites that still run in the bootstrap.
- `Cargo.lock` stays at the baseline.
- The baseline `repo-deps` never uses the removed evidence-client scope module or the planner library.
- The cutover is 117 files (tree `eb65a5bd04…`).

Rehearsal steps:

| Step | What | Result |
| --- | --- | --- |
| setup | `git archive f7cc37c24` into a temp dir equals the baseline tree | PASS |
| a | `bootstrap.patch` applies; the tree equals the bootstrap tree | PASS |
| b | Every planner caller still runs `affected_scope.py`; the scope note is fetched, verified, recorded and published; registrations are present; no live caller uses the removed evidence-client scope commands | PASS |
| b2 | Bootstrap build and test in the copy: four packages 2007/2007 L1, corpus replay 24/24, clippy `-D warnings` clean, `repo-deps` 1160/1160 (1 skipped), `ci_workflow_contracts` 317/317, `test_affected_scope.py` 741 OK, `test_setup_ci_planner.py` 45 OK, `test_release_path.py` 9, distribution 301 + 59, release driver 51 cases, Python corpus replay 19 | PASS |
| c | Mock Release asset built from the bootstrap copy; the bootstrap's `ci_planner_pin.py` generates the pin twice, byte-identical, and `check` passes; `install.py` installs from a `file://` Release and reuses it; a toolchain-free smoke (`PATH` holds only failing `cargo`/`rustc`/`git`/`python3` stand-ins) runs `--version`, `compatibility` and `project`; a tampered archive (`digest mismatch`) and a wrong compatibility (`compatibility mismatch`) are refused before any plan | PASS |
| d | Sweep certificate: the maintenance guard accepts the bootstrap-built client; 8/8 `retention_plans` tests on the L1 fake store, including the new clean-store certificate test | PASS |
| e | `cutover.patch` plus a mock pin: the tree equals the cutover tree plus the pin; the cutover's generator reproduces the pin byte for byte; no live `affected_scope.py` or `refs/notes/ci-local/scope` use (only the deliberate negative refspec in `ci.yml`, plus comments, tests and frozen fixtures) | PASS |
| f | Conflict retry: 5 `plan_publication` tests (the first lookup is kept and one immutable marker is recorded, an identical retry is the same publication, concurrent identical producers succeed, a durable conflict is acknowledged and survives the branch, an untrusted submission never conflicts) plus `a_conflict_marker_disables_reuse` | PASS |
| g | `git apply -R cutover.patch` returns the copy exactly to the bootstrap tree (117 files: 6 re-added, 14 removed, 97 modified; see `rollback.stat`/`rollback.files`); the receipt-binding facts are asserted | PASS |
| h | Temp dir removed | PASS |

- Runtime: 633 s cold (Rust 151 s, Python 319 s) and 457 s warm. Builds use `~/.cache/rb-rehearse-target` and a
  fixed build copy at `~/.cache/rb-rehearse-src`.
- The evidence-client CLI accepts only an `https://` store endpoint. Steps d and f therefore run the narrowest
  existing L1 tests against the in-memory fake store rather than the CLI.
- Portability:
  - the full rehearsal ran on macOS;
  - `export-patches.sh` ran under GNU sed, grep and coreutils (Debian container) on a synthetic repository and
    produced a byte-identical `bootstrap.patch`;
  - both scripts avoid `sed -i`, `readlink -f`, and GNU-only flags.
- Rollback facts: a scope receipt is bound to head, tree, base, event, and plan generation. It is not bound to the
  policy date, a planner or policy digest, the authority, the pull request, or the writer. The bootstrap's `ci.yml`
  fetches the scope note under `r2`, and validation notes only under `notes`. So the rollback restores scope-note
  *selection* for matching pull-request contexts, but not evidence qualification from notes (see
  `decisions_for_review`).
- Live prerequisites, read on 2026-11-25 with read-only `gh` calls (names only, no values):

  | Prerequisite | Status |
  | --- | --- |
  | Evidence authority | **`paused`**: main has no `.github/ci/evidence-authority.json` |
  | `evidence-operator` environment | exists, `main` only |
  | R2 writer secrets | `EVIDENCE_R2_ACCESS_KEY_ID`/`EVIDENCE_R2_SECRET_ACCESS_KEY` present; **`EVIDENCE_R2_ENDPOINT`/`EVIDENCE_R2_BUCKET` missing** |
  | R2 read secrets | **all four `EVIDENCE_R2_READ_*` missing** |
  | Release App | **`RELEASE_APP_ID`, `RELEASE_APP_BOT_LOGIN`, `RELEASE_APP_PRIVATE_KEY` missing** |
  | Asset floors | glibc 2.35 and macOS 15 are configured in `.github/distribution/build-images.json` and `dist-workspace.toml`, unchanged |

  These block production steps 1–3, not this phase. The rehearsal touches no production ref, credential, or
  publication. The production checklist in `deployment/README.md` keeps each missing capability visible.
- Not rehearsed: the TypeScript suites and other packages' tests in the bootstrap copy (the bootstrap's own CI runs
  them), and live acceptance (the first trusted main run, a real PR lookup, a scope-only submission through
  admission).
- The handoff baseline `f7cc37c24` is on this branch, not on `origin/main`. Landing the bootstrap first needs this
  branch's earlier history on `main`.

### Small fixes

- `ci-planner/lib/tests/l1/decisions.rs` and `scripts/ci-push/tests/orchestration.rs` ended with an extra blank line,
  which made `git apply` warn on the cutover. Both are trimmed (whitespace only).
- New `evidence-client/lib/tests/l1/retention_plans.rs::a_clean_store_is_certified_with_nothing_withheld_and_every_plan_counted`.
  Production step 2 requires a certificate with complete plan coverage before publication starts, and no test
  asserted `plans.withheld == []`. On a store with one published selection, its lookup, and a promotion-cited plan,
  the first sweep reports the following, with all three objects kept:
  - `complete: true`;
  - `withheld: []`;
  - lookups retained 1, deleted 0;
  - bytes cited 2, unreferenced 0, deleted 0;
  - 0 conflicts;
  - nothing deleted, 3 preserved.

  The first sweep cancels deletion by design: it only records.

### Gates (run once, after every slice finished, with no slice running)

| Command | Result |
| --- | --- |
| `just test` (ci-planner) | 746 passed, none at or above 5 s |
| `just lint` (ci-planner) | clean |
| `just reference-replay` | 24 passed |
| `just test` (evidence-client) | 1267 passed, 2 skipped, none at or above 5 s |
| `just lint` (evidence-client) | clean |
| `just check-tier-coverage ci-planner` / `evidence-client` | 0 stranded |
| `cargo clippy -p repo-deps --all-targets --all-features -- -D warnings` | clean |
| `cargo nextest run -p repo-deps -E 'test(/orchestration::/)'` (the whitespace-only edit) | 78 passed |
| `just test test-toolkit` | 620 passed, 4 skipped, none slow |
| darkmatter narrowed cell (the 2 `shipped_schema_corpus` tests the planner selected) | 2 passed |
| `export-patches.sh` rerun after all edits | tree IDs unchanged; ordinary index unchanged |
| `rehearse.sh` (cold and warm) | every step PASS |

Scope: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs bash scripts/ci/ci-planner.sh calc select`
reported `change_class: package` with packages `ci-planner`, `ci-planner-cli`, `evidence-client`,
`evidence-client-cli`, `repo-deps`, `test-toolkit`, `darkmatter`. No gate was skipped.

The cross-OS check was not rerun: Phase 6 changed only Markdown, one in-memory L1 test, two trailing newlines, and
bash scripts under `features/`. Phase 5's Windows, Linux and WSL2 cross-checks cover the code.

## Review record corrections — 2026-11-26

- The final decision list still described six Just-recipe comparisons as dropped. They were restored in Phase 5 as `evidence-client`'s `input_identity::each_just_edit_moves_exactly_the_gates_whose_ci_recipes_reach_it`. Verified by reading that test's six cases and by the review's passing `just test` in evidence-client (1,267 tests, two skipped, none slow). The decision list now describes the completed transfer.
- Phase 4 said the canonical-planner description in `CLAUDE.md` was left for the author. Later phases updated it. Verified directly in `CLAUDE.md`'s CI Structure section; the Phase 4 entry now identifies its historical state and the subsequent correction.
- Current parity summaries confused reference-module test counts with corpus-case counts. There are 19 `case.json` files, 19 entries in the `corpus!` invocation, and five separately declared helper tests. `just reference-replay` on 2026-11-26 ran 24 tests successfully. Current summaries now distinguish 19 cases from the 24-test module; the earlier unregistration failure count is described as tests rather than cases.
- Correction (R1-F4): Phase 6 recorded the coordinated rollback as `git apply -R cutover.patch`, accepted in `decisions_for_review`, with step g of the rehearsal asserting that the reverse restores scope-note fetching under `r2`, `scope-verify` adoption, and hook publication. Review 1 ruled that reversal is not the plan's rollback. The rollback is now the dedicated `deployment/rollback.patch` (cutover → bootstrap plus `deployment/rollback-hunks.patch`), written by `export-patches.sh`. It restores the Python planner in every caller, keeps the cutover's notes fetch with its `'^refs/notes/ci-local/scope'` exclusion, removes receipt adoption from `ci.yml` and receipt recording and publication from the hook, rewrites the docs and comments that described the receipt as live (they now mark it retired and read only as history), and keeps R2 qualification. Step g applies it and rehearses it with a matching historical receipt present (see `deployment/README.md`, "Rollback"). The Phase 6 entries above stay as written.

## Departure from the spec: source build until the first pin — 2026-12-25

The spec forbids a source-build fallback in hosted scope and orders the first planner release before the cutover merges.
The author approved an exception so the branch can merge before a planner release exists:

- While `main` has no `.github/ci/ci-planner-pin.json`, `ci.yml`'s scope job builds `ci-planner` from its own checkout and
  prints a warning. Until then a pull request is planned by its own planner, as it was with the Python planner on `main`.
- Once `main` has a pin file, the scope job installs that release and never builds. A pin that is present but invalid or
  unverifiable still fails the job.
- The `promote` job and `release-publication.yml` keep the pinned install with no fallback.
- `ci_workflow_contracts` allows the build only in that one step, under that condition.
