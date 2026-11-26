---
kind: log
feature: 2026-11-06-rust-ci-planner
implementation_1: '2026-11-26T01:51:09-08:00'
implementation_2: '2026-11-26T06:09:13-08:00'
implementation_3: '2026-11-26T07:25:31-08:00'
---

# Review-cycle log for Rust CI planner

## Implementation of Review Findings #1

> **started at:** 2026-11-26T01:51:09-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the review lists no `human_in_the_loop` items and no blocked findings; every finding is repairable in this cycle
- host load at start: load average 7.2 on macOS

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1 | Duplicate plan identities reach runnable output | fixed | every child fixed or verified clean; one shared fix in `evidence-client/lib/src/plan_contract/validate.rs` reaches every consumer (`validate_selection`, `project_workflow`, apply overlay, selection, readers, `admission::check_candidate`, `ci-push`) |
| R1-F1.1 | Duplicate cell `{package, environment, gate}` rejected before output (validate_selection, project, apply) | fixed | `plan_contract::duplicate_plan_identities_are_refused`, `decisions::selections::duplicate_identities_are_refused_before_a_selection_exists`, `wiring::project_refuses_a_plan_that_repeats_a_cell`, `wiring::apply_refuses_a_selection_that_repeats_a_cell` (exit 1, located message, no plan file) |
| R1-F1.2 | Duplicate package record rejected before output | fixed | same two library tests: `resolved plan packages names package 'darkmatter' twice` |
| R1-F1.3 | Duplicate named environment rejected before output | fixed | same two library tests: `resolved plan environments names environment 'ubuntu-latest' twice` |
| R1-F1.4 | Duplicate area record rejected before output | fixed | same two library tests: `resolved plan areas names area 'darkmatter' twice` |
| R1-F1.5 | Duplicate build owner already rejected (keep guard) | clean | existing guard kept; `build key … has two owners` asserted in both library tests |
| R1-F1.6 | Duplicate dispatch row already rejected (keep guard) | clean | existing guard kept; `rows dispatch … from both` asserted in both library tests |
| R1-F1.7 | Sibling: `deferred_environments`, `proven_environments`, `producing_environments` repeated by name | fixed | `duplicate_plan_identities_are_refused`, `producing_and_proven_environments_are_refused_when_repeated` |
| R1-F1.8 | Sibling: package-name lists `source_packages`, `reverse_dependencies`, an area's `packages` | fixed | `duplicate_plan_identities_are_refused` (all three), `validate_selection` test (`reverse_dependencies`) |
| R1-F1.9 | Sibling: build keys, rows, coverage anchors, blocking references, v11 reporting arrays, consumers, compatible environments, release verdicts | clean | already unique before this change (existing guards) |
| R1-F1.10 | Sibling: `skip_policy.entries`, a package's `gates`/`targets`/`tiers`, `accepted_evidence`/`policy_gaps`/`prohibited_cells` | clean | not identities: several approvals may share a cell; package descriptors are not cell identities; the derived lists are recomputed from cells by project and apply |
| R1-F2 | Dirty selections share committed-tree lookup keys | partially fixed | CLI instances repaired; review 2 reproduced the hidden-index hook sibling R2-F1. The original claim that every consumer was protected was too broad. |
| R1-F2.1 | CLI `context` on a dirty member manifest must not report `publishable: true` under the committed key | fixed | `context` on a departed checkout reports `publishable:false`, `unpublishable:worktree-preview`; `wiring::context_of_a_checkout_that_is_not_its_head_is_a_worktree_preview`, `adapter::checkout::a_departed_checkout_is_a_preview_that_claims_and_borrows_nothing` |
| R1-F2.2 | CLI `select` publishable selection must use committed feature policy | fixed | `select` writes no context, key, or claim; sharing now requires `resolve` on a verified-clean checkout; `every_uncommitted_planning_input_makes_the_checkout_depart` covers manifest, test source, area justfile, workspace Cargo.toml, untracked `tests/new.rs`, untracked `.cargo/config.toml`, deletion, staged addition, HEAD ≠ `--head` |
| R1-F2.3 | CLI `resolve` absent candidate on dirty tree must not write a publication claim | fixed | no claim on a departed checkout; `recheck_checkout` before writing; `a_claim_is_refused_when_the_checkout_changes_before_it_is_written`, `wiring::resolve_of_a_checkout_edited_after_its_context_is_a_worktree_preview` |
| R1-F2.4 | CLI `resolve` existing candidate on dirty tree must not borrow committed selection | fixed | a preview with the committed candidate in its snapshot misses as `unpublishable` and reuses nothing (`a_departed_checkout_is_a_preview_that_claims_and_borrows_nothing`) |
| R1-F2.5 | Fixed policy-input framing (clean for identity separation) | clean | fixed policy files are framed with their bytes or absence; whole-tree cleanliness is now the departure check's job |
| R1-F2.6 | Hook adapter committed-tree guard | partially fixed | Ordinary visible edits materialize the commit; its status-only `checkout_departure` misses assume-unchanged and present skip-worktree edits (review 2, R2-F1). |
| R1-F2.7 | Hosted adapter checkout at admitted revision (clean) | clean | the scope job checks out the admitted head; its scratch files sit under top-level names the committed tree lacks or are gitignored; a guard in `WorkflowScopeStepTests` now fails if a step writes under a committed name |
| R1-F2.8 | Library `ContextRequest.worktree_preview = true` (clean) | clean | existing `context::` tests with `worktree_preview: true` pass; the CLI now reaches the same path |
| R1-F2.9 | Sibling: hook `draft_selection` planned in place must recheck before submitting | partially fixed | The added test and recheck protect status-visible edits. Hidden-index inputs still evade that same check (review 2, R2-F1). |
| R1-F2.10 | Sibling: `just ci-local --plan`, `ci-seed`, `release_path.py`, `evidence_cutover.py`, bootstrap workflow | clean | these run only `select`, which writes no context, key, or claim; `seed.py` already refuses a dirty or moved checkout |
| R1-F2.11 | Consumer: `WorkflowScopeStepTests` fixture (7 regressions after the repair) | fixed | fixture defect (`--repo` was the developer workspace); new `HostedCheckout` models `actions/checkout`; 23 passed, whole `test_ci_local` 141 passed |
| R1-F2.12 | Sibling: assume-unchanged or present skip-worktree paths hidden from status | fixed | `hidden_from_status` departs; sparse and absent stays clean; `a_path_the_index_hides_from_status_departs_unless_sparse_and_absent` |
| R1-F2.13 | Cross-OS: `core.autocrlf` checkout must not depart | clean | `line_endings_git_converted_on_checkout_are_not_a_change` |
| R1-F3 | Local plan previews bypass verification binding | fixed | every child fixed or verified clean, including the `ci-seed` sibling (R1-F3.8) |
| R1-F3.1 | Local committed `--plan` preview passes the complete bound decision and receiver context | fixed | recipe writes its own context (`planner calc context`), obtains the full `verify --output json` decision for the exact selection bytes, and runs `planner calc apply --selection --context --verification --scope main`; a failure keeps the pristine plan and says why; `test_ci_local.PlanPreviewEvidenceTests` 10 passed (3 new). Decision: diff previews now plan with `--event pull_request` because a context requires an event; alternative of an event-less context does not exist in the contract |
| R1-F3.2 | Raw apply reached by that recipe must not reuse a cell for a different head/plan on the production path | fixed | `wiring::apply_refuses_a_passing_decision_for_another_head` (raw control reuses; bound path exits 1 `evidence-binding: the verification is of head 1…1, not the context's 2…2`, writes nothing); recipe test `test_a_transplanted_decision_keeps_the_pristine_plan_and_reuses_nothing` covers another head and another selection digest |
| R1-F3.3 | Hosted scope on R2 bound apply (clean) | clean | `ci.yml` uses `--verification/--context/--scope`; `adapter::bound_apply::*` (9) and contract `the_evidence_verifier_runs_for_scoped_requests_and_skips_full_dispatch` pass |
| R1-F3.4 | Hook on R2 bound apply (clean) | clean | `review.rs` `verify_in_bucket` → `verify_selection` → `apply_evidence`; `decisions::binding::*` transplant/reorder tests and `bucket::r2_reads_the_pushed_branch_scope_and_no_environment_note` pass |
| R1-F3.5 | Paused/withheld-credit hook and workflow (clean) | clean | no verifier runs and nothing is accepted when credit is withheld; `bucket::paused_accepts_nothing…` and the preview's paused tests pass |
| R1-F3.6 | Notes compatibility branches (outside R2 authority; not a model) | clean | reached only when the authority is literally `notes` (recipe `case notes)`, `ci.yml` `AUTHORITY == "notes"`, hook `Authority::Notes`); R2 always takes the bound branch |
| R1-F3.7 | Local `--plan-in` distinct contract (preserve) | clean | `--plan-in` untouched: merge base empty, evidence block skipped |
| R1-F3.8 | Sibling: `just ci-seed` skipped rig legs from a bare accepted-cell projection | fixed | `evidence_client.verify()` projects only a decision bound to this repository, plan SHA-256, head, and scope; `VerifyTests.test_a_decision_bound_to_another_request_projects_nothing`; `test_evidence_client test_seed` 77 passed |
| R1-F3.9 | Sibling: `evidence_client.py verify` subcommand | fixed | no production caller left; goes through the same bound `verify()` |
| R1-F3.10 | Sibling: `dispatch-acceptances` | clean | no production caller; `ci_workflow_contracts.rs` asserts `ci.yml` does not use it |
| R1-F3.11 | Sibling: inherited-blocker probe `selection/anchors.rs` `client_blockers` | clean | projects only `blocked` cells, which reopen work and never authorize reuse |
| R1-F3.12 | Sibling: `evidence-client-bootstrap.yml` | clean | one-time notes certificate before any R2 client exists |
| R1-F3.13 | Sibling: `cross-check.sh`, release paths | clean | no verify/overlay; release scope runs in the bound scope job |
| R1-F4 | The rollback restores retired scope-note selection | fixed | every child fixed or verified clean; dedicated `rollback.patch` (built from `rollback-hunks.patch`, 28 files) replaces reverse-applying the cutover; `rehearse.sh` exit 0, 38 PASS / 0 FAIL, 895 s (`/tmp/rb-rehearse-green-2.log`) |
| R1-F4.1 | Rollback `ci.yml` leaves historical scope notes unfetched | fixed | step g: the rollback's notes-fetch step is byte-identical to the cutover's (notes authority only, nothing fetched under r2) |
| R1-F4.2 | Rollback ordinary PR scope calculates fresh (no receipt adoption) | fixed | `scope-verify` adoption removed; step g: a historical receipt the retired verifier accepts is present, ignored, and unchanged; scope is calculated afresh; control: the bootstrap `ci.yml` adopts it |
| R1-F4.3 | Rollback hook makes no scope-note write/publication | fixed | `ScopePublication`/`publish_scope`/`publish_scope_note` removed from the rollback hook; `no_push_records_or_publishes_a_scope_receipt`; step g: real-Git pushes leave no scope ref locally or on the remote |
| R1-F4.4 | Evidence qualification stays on R2 (clean; preserve) | clean | step g: under r2 evidence is qualified by the pinned evidence client; `local_evidence.py verify` runs only under notes |
| R1-F4.5 | Forward cutover negative fetch refspec (clean; retain in rollback) | clean | step g: `'^refs/notes/ci-local/scope'` exclusion retained (part of the byte-identical fetch check) |
| R1-F4.6 | Sibling: hook `record_scope`/`ScopeReceipt`/`SCOPE_NOTES_REF` in the rollback | fixed | removed; step g classifier finds no live use |
| R1-F4.7 | Sibling: `local_evidence.py` `record_scope`/`verify_scope` subcommands | clean | no rollback caller (classifier); kept only so the tests prove their receipt is one the retired path would accept |
| R1-F4.8 | Sibling: `git.rs` `attach_note`/`push_ref` | clean | no production caller after the hook change |
| R1-F4.9 | Sibling: just recipes, `seed.py`, `cross-check.sh`, `release_path.py`, `release-publication.yml` | clean | no scope-note references; run `affected_scope.py` again (step g) |
| R1-F4.10 | Sibling: other workflows and composite actions | fixed | new rollback contract `no_workflow_reads_or_publishes_the_retired_scope_receipt` (passes in step g) |
| R1-F4.11 | Sibling: `tools/evidence-store/cli/inventory.ts` | clean | read-only inventory; the only mention is a comment |
| R1-F4.12 | Sibling: evidence-client / ci-planner in the rollback | clean | the export refuses rollback hunks under `evidence-client/`, `ci-planner/`, `features/` |
| R1-F4.13 | Docs: `.github/ci/README.md`, `docs/topics/ci-cd.md` in the rollback | fixed | scope-receipt passages rewritten in `rollback-hunks.patch` |
| R1-F4.14 | Stale bootstrap/cutover patches after this cycle's repairs | fixed | regenerated after R1-F5 landed: bootstrap `796aa6dae6`, cutover `add125311b`, rollback `e4abc4155f`; steps a, e, g assert tree equality |
| R1-F4.15 | Stray `scripts/ci/ctx.json` captured by the export | fixed | moved to `/tmp/rb-stray-ctx.json` before export |
| R1-F4.16 | Rehearsal, README checklist, rollback inventory, implementation-log | fixed | step g rebuilt; README names `rollback.patch`; `rollback.files`/`rollback.stat` regenerated; dated correction in `implementation-log.md` |
| R1-F4.17 | Tests elsewhere asserting the old rollback shape | clean | `git grep` outside `deployment/` found none |
| R1-F4.18 | Docs: `.claude/skills/rust-devops/ci-cd.md`, `.github/ci/schemas/README.md`, `docs/cicd/schema-versions.md`, `docs/cicd/release-planning.md`, `docs/dependencies.md` in the rollback | fixed | added to `rollback-hunks.patch` (scope receipt described as retired history); step g confirms only the 28 hunk files differ from the bootstrap |
| R1-F5 | Three L1 tests still compile the planner inside their deadlines | fixed | every child fixed or verified clean; the planner is built by a Nextest setup script before the tests |
| R1-F5.1 | `every_build_record_the_shipped_planner_writes_round_trips_through_this_reader` uses a prebuilt planner | fixed | cold target: setup `build-ci-planner` 26.7 s, test 0.215 s; warm 0.205 s (default) / 0.211 s (`ci` profile) |
| R1-F5.2 | `every_real_build_record_declares_only_payloads_the_producer_can_emit` uses a prebuilt planner | fixed | cold 0.204 s; warm 0.194 s / 0.200 s |
| R1-F5.3 | `ci-rollup tests::the_real_planners_plan_rolls_up` uses a prebuilt planner | fixed | cold 0.144 s; warm 0.133 s / 0.139 s; without the variable it fails in 0.00 s naming `build-ci-planner` |
| R1-F5.4 | Warm canonical `just test repo-deps` control (clean) | clean | warm control unchanged; final `just test repo-deps` result in the Completion Report |
| R1-F5.5 | Existing `ci-build` setup-script pattern (clean; extend) | fixed | pattern extended: `[scripts.setup.build-ci-planner]` in `.config/nextest.toml` and recipe `_ci_planner_for_tests` in `just/devops.just`, filtered to the three tests |
| R1-F5.6 | Planner prebuilt smoke tests (clean; keep launcher test separate) | clean | `scripts/ci/test_ci_planner_launcher.py` keeps the launcher build path bounded (stub cargo, 30 s limit): 9 passed in 1.24 s |
| R1-F5.7 | Sibling: the planner's own subprocesses in these tests | clean | shim trace: only `cargo metadata --no-deps --offline`; evidence-client `cargo run` path needs anchors/inherited cells, never used here |
| R1-F5.8 | Sibling: other `cargo` spawns in `scripts/*-tests.rs` | clean | fixture compiles whose build is the subject (isolated group `repo-deps-fixture-compiles`) or the prebuilt `ci-build` |
| R1-F5.9 | Sibling: `scripts/ci-push/integration/evidence_fixture.rs` | clean | stubs `ci-planner.sh` with a non-building stub |
| R1-F5.10 | Sibling: `tools/test-toolkit` spawns | clean | `cargo metadata`, `just _tier_filter`, a refusal test that compiles nothing |
| R1-F5.11 | Sibling: `ci-planner` / `evidence-client` Rust tests | clean | only `cargo metadata` comparisons behind `expect_level!`; no launcher calls |
| R1-F5.12 | Sibling: Python companion suites building a planner | clean | build at most once per process in `setUpClass` or a cached helper under unittest, outside Nextest's L1 deadline |

### Progress

- starting the work on 'R1-F1 Duplicate plan identities reach runnable output' at 01:51:48
- R1-F1 defect class: identity collections are validated record by record without enforcing uniqueness, because `validate_resolved_plan` keys them into maps and sets that drop the repetition
        - every ci-planner consumer (`validate_selection`, `project_workflow`, `apply`'s `overlay`, `selection.rs`, `selection/readers.rs`, and `admission::check_candidate` through `validate_selection`) and `ci-push` take the first problem of the one shared validator, so the fix lives only in `evidence-client/lib/src/plan_contract/validate.rs`
        - sibling sweep: already unique before this change were build keys (`build_records`, two owners), dispatch rows (`rows`, one cell from two rows), `coverage_anchors` environments and their `{package, gate}` keys, blocking-evidence references, the version-11 reporting arrays (`sorted_unique`), build `consumers` and `compatible_environments`, and release verdict packages and paths
        - newly refused: `areas` by `area`, `packages` by `package`, `environments` by `name`, `cells` by `{package, environment, gate}`, plus the siblings found in the sweep (named R1-F1.7 and R1-F1.8 for the ledger): `deferred_environments`, `proven_environments`, and `producing_environments` by `name` (`cell_environments` silently kept the last repeated producer entry), and the package-name lists `source_packages`, `reverse_dependencies`, and an area's `packages`, which the projection copies into its output
        - left repeatable, by contract: `skip_policy.entries` (one cell may carry several approvals, each for its own tests or backend); a package's `gates`, `targets`, and `tiers` are attribute lists rather than identities, and cells are explicit records; `accepted_evidence`, `policy_gaps`, and `prohibited_cells` are recomputed from the cells by `outcome_fields` in both projection and apply
        - a repeated record is reported once and not validated again; the Python `scripts/ci/schema.py` predecessor stays permissive (its retirement belongs to `2026-11-06-python-retirement`), so the duplicate-identity messages are the Rust validator's own text; the `plan_contract.rs` header now says so
- R1-F1 tests added
        - `evidence-client` `plan_contract::duplicate_plan_identities_are_refused` (control plus areas, packages, environments, cells, deferred environments, source packages, reverse dependencies, area packages, build owner, dispatch row on `pr-darkmatter-ci`) and `plan_contract::producing_and_proven_environments_are_refused_when_repeated`; the old pin `duplicate cell key is not refused` in `frozen_plan_mutations_name_their_rule` now expects the refusal
        - `ci-planner` `decisions::selections::duplicate_identities_are_refused_before_a_selection_exists` through `validate_selection` on canonical bytes (control plus eight collections)
        - `ci-planner-cli` `wiring::project_refuses_a_plan_that_repeats_a_cell` and `wiring::apply_refuses_a_selection_that_repeats_a_cell`: control exits 0 and writes the plan; the repeated cell exits 1 with the validator's message on stderr, empty stdout, and no plan file
- R1-F1 docs: `.github/ci/schemas/README.md` (Resolved plan) states that every identity appears once, with the collection-to-identity table, an example refusal, and the skip-entry exception
- R1-F1 verification
        - `just test 'plan_contract::'` in `evidence-client/`: 43 passed
        - `just test plan_ qualification documents generations release hosted` in `evidence-client/`: 372 passed, none at or above 5 s
        - `just test duplicate` and `just test repeats_a_cell` in `ci-planner/`: 9 and 2 passed
        - `just test decisions:: projection:: apply:: admission:: selection:: reference:: adapter:: golden:: wiring::` in `ci-planner/`: 359 passed, none at or above 5 s
        - `cargo nextest run -p repo-deps -E 'test(every_fixture_plan_meets_the_contract_in_every_generation)'`: 1 passed
        - `just lint` in `evidence-client/` (after replacing one complex tuple type with an alias) and in `ci-planner/`: clean
- work completed for 'R1-F1 Duplicate plan identities reach runnable output' at 02:12:54
- starting the work on 'R1-F2 Dirty selections share committed-tree lookup keys' at 02:12:54
- R1-F2 defect class: a context identifies committed inputs (the head and its tree) while selection reads mutable filesystem inputs (Cargo metadata, member manifests, recipes, test sources) that the context does not bind; the CLI's `context_request` hard-coded `worktree_preview: false`, so a dirty checkout keyed, claimed, and borrowed as the committed tree
        - sibling sites checked: every `ContextRequest` constructor (`adapter::context_request`, the hook's `review.rs` `prepare`); every claim producer (`adapter::resolve` through `selection_claim`, the hook's `draft_selection`); every candidate admission path (`admission::admit` via `resolve_selection`, reached only from `adapter::resolve` and the hook); and every adapter that runs a selection from a working tree (`ci-planner select`, `just ci-local --plan` through `ci-planner.sh calc select`, `ci-seed` (`seed.py pin_revision`), `release_path.py`, `evidence_cutover.py inventory`, `evidence-client-bootstrap.yml`)
        - `select` and every script that only runs `select` write no context, key, or claim, so their output is never shared (ci-seed also refuses a dirty or moved checkout itself, and release requests are unpublishable); not in the class
        - new sibling found (R1-F2.9): the hook checked `checkout_departure` once before an in-place review, but drafted the selection submission after the selection ran without checking again, so an edit made while the checkout was being planned could be submitted as the commit's selection
- R1-F2 decision: verify the checkout against the requested head and make a mismatch a worktree preview, rather than selecting from a materialized committed snapshot
        - why: it reuses the existing `Unpublishable::WorktreePreview` path end to end (no key, admission misses `unpublishable`, no claim), keeps local preview behavior (a dirty `context`/`resolve` still succeeds and plans the files on disk), and needs no temporary worktree or second Cargo target directory in the hosted scope job; materializing is what the hook already does because it must plan the pushed commit, whereas `context`/`resolve` callers can commit first
        - alternatives rejected: materializing the head tree for every publishable request (a checkout write plus a cold `cargo metadata` per run, and a reimplementation of the hook's worktree code); recording the planner's `Workspace` reads and intersecting them with status (Cargo's reads happen in a subprocess, and the shadow-workspace probe reads every top-level directory's `Cargo.toml`, so the hosted job's nested `planner-trusted/` checkout would count); treating every untracked file as dirty like the hook (the hosted scope job writes `context.json`, `lookup-snapshot.json`, `coverage-anchors.json`, and checks out `planner-trusted/` into `$GITHUB_WORKSPACE`, none ignored, so every hosted run would become unpublishable)
        - rule (`adapter::checkout_departure`): departs when `HEAD` is not `--head`'s commit, any tracked path is staged, modified, or deleted, any path is unmerged, the status or index cannot be read, or a nonignored untracked path lies under a top-level name the head tree contains, under `.cargo/`, or at a fixed policy input's top-level name; untracked top-level names the committed tree lacks are tolerated; status is `sniff::GitRepo::changed_paths(ChangedBase::Omitted)` (gix, filters applied), HEAD and the index come from gix; no `git status` parser
        - recheck: `adapter::recheck_checkout` runs after `resolve` and before any output when a claim was produced, failing the command (exit 1, nothing written) when the checkout changed; an edit already present when `resolve` starts makes it a preview (the context file's fields still match, the snapshot is ignored, no claim)
- R1-F2 fixes
        - `ci-planner/lib/src/adapter/checkout.rs` (new): `checkout_departure`; `adapter.rs`: `CommittedFacts::departure` (read by `committed_facts`), `context_request` sets `worktree_preview` from it, `recheck_checkout`; module docs updated
        - `ci-planner/cli/src/main.rs`: `context` and `resolve` print one stderr line naming the departure; `resolve` calls `recheck_checkout` before writing; `context --help` and `resolve --help` describe the rule
        - `ci-planner/lib/Cargo.toml`: gix `index` feature declared (already unified through `sniff`); dependency comments name the guard
        - `scripts/ci-push/review.rs` `draft_selection`: a selection planned in place (`TreeSource::Checkout`) is withheld with `the checkout changed while it was planned (...)` when `checkout_departure` reports a change at drafting time
        - docs: `ci-planner/docs/plan-reuse.md` gains "A checkout that is not its commit" (departure table, examples, Mermaid flow, how to get a shareable selection) and the `worktree-preview` row, the policy-digest paragraph, and the `context`/`resolve` sections now state the rule; `ci-planner/docs/operations.md` lists the new hook withholding reason; `.claude/skills/rust-devops/ci-cd.md` records it for agents
- R1-F2 tests added
        - `ci-planner` `adapter::checkout::a_clean_checkout_of_its_head_is_its_committed_tree` (control, plus root scratch `context.json` and a nested `planner-trusted/` tolerated)
        - `adapter::checkout::every_uncommitted_planning_input_makes_the_checkout_depart` (edited member manifest, test source, area `justfile`, workspace `Cargo.toml`; untracked `alpha/lib/tests/new.rs` and `.cargo/config.toml`; a deleted recipe; a staged root addition; each restored to the clean control in between)
        - `adapter::checkout::a_head_other_than_the_checkouts_departs` and `adapter::checkout::line_endings_git_converted_on_checkout_are_not_a_change` (`core.autocrlf=true` checkout writes CRLF; not a change; a real CRLF edit is)
        - `adapter::checkout::a_departed_checkout_is_a_preview_that_claims_and_borrows_nothing` (`committed_facts` on a real dirty checkout gives a keyless `worktree-preview` with the same context file; through resolution, no claim, and a snapshot holding the committed claim and selection is not borrowed: miss `unpublishable`)
        - `adapter::checkout::a_claim_is_refused_when_the_checkout_changes_before_it_is_written`
        - `ci-planner-cli` `wiring::context_of_a_checkout_that_is_not_its_head_is_a_worktree_preview` (edited tracked file and `--head` other than HEAD; control publishable) and `wiring::resolve_of_a_checkout_edited_after_its_context_is_a_worktree_preview` (an edit between `context` and `resolve`: the context file still matches, stderr names the departure before planning, nothing is written); the fixture has no Cargo workspace because archive consumers have no Cargo, so a successful calculation's claim or its absence is proven in the library suite above
        - `repo-deps` `ci_push::tests::orchestration::a_checkout_that_changes_while_it_is_planned_in_place_submits_no_selection`
        - the git fixture of `ci-planner/lib/tests/l1/diff.rs` is shared (`pub(crate)`) rather than duplicated
- R1-F2 verification
        - `just test adapter::checkout:: worktree_preview resolve_writes_no_claim` and then `just test checkout worktree_preview` in `ci-planner/`: 9 passed (6 `adapter::checkout`, 2 wiring, 1 unrelated `inputs::` name match), each at most 0.71 s
        - `just test adapter:: context:: admission:: wiring:: diff:: decisions:: selection:: reference:: golden::` in `ci-planner/`: 311 passed, none at or above 5 s; `just test wiring:: adapter::checkout::` after the final wiring edit: 22 passed
        - `cargo nextest run -p repo-deps -E 'test(/selection/) | test(/planned_in_place/) | test(/changes_before/) | test(/temporary_tree/)'`: 25 passed; `cargo nextest run -p repo-deps -E 'test(/ci_push/) | binary(ci-push)'`: 476 passed
        - `just lint` in `ci-planner/` and `cargo clippy -p ci-planner -p ci-planner-cli -p repo-deps --all-targets -- -D warnings`: clean
        - manual: `ci-planner context --all` on this (dirty) checkout prints `worktree-preview` with the departure on stderr in 1.1 s (debug build); a temporary committed workspace's `context`/`resolve` stays publishable and writes its claim
        - not run here: native Windows and WSL2; the CRLF case is covered by `core.autocrlf=true` on macOS, and paths are compared in Git's `/` spelling
- work completed for 'R1-F2 Dirty selections share committed-tree lookup keys' at 02:41:44
- starting the work on 'R1-F3 Local plan previews bypass verification binding' at 02:41:44
- R1-F3 defect class: a production adapter discards the verifier's binding fields (plan digest, repository, head/tree, scope, ordered decisions, policy digest) and authorizes reuse from a bare accepted-cell projection
        - swept every production caller of `--accepted-cells`, `apply_carried_evidence`, `calc apply`/`carried apply`, `dispatch-acceptances`, and `evidence_client.verify` in `just/`, `scripts/`, `.github/workflows/`, and the repo-deps tools; two R2 sites took a bare projection: `just ci-local --plan` (raw overlay) and `just ci-seed` (`seed.client_verified_cells`, which skips rig legs for "reused" cells)
- R1-F3 fixes
        - `just/ci-local.just`: on `r2` with credit the preview writes its own context (`planner calc context`, repository ID 1131837348, `refs/heads/main`, `--event pull_request`, the merge base, `HEAD`, the same diff tail), keeps the whole `evidence-client verify --output json` decision (through `evidence_client.py exec --`, read at `main` over `plan_file`, the selection's exact bytes), and overlays it with `planner calc apply --selection plan_file --context … --verification … --scope main`; the result replaces the plan only on success, otherwise the pristine plan stays and stderr says which step refused and why
        - a `--plan` over a diff now plans `--event pull_request` (as the hook plans a branch push), because the bound overlay refuses a plan whose event is not its context's; `--all --plan` and smoke runs keep planning without an event
        - the `notes` branch keeps the historical accepted-cell overlay; `--plan-in` is unchanged
        - `scripts/ci/evidence_client.py` `verify()`: projects only after the decision names this repository, the SHA-256 of the plan bytes, the requested head, and the requested scope (`main`, `prs/N`, or a `branches/` digest); otherwise `EvidenceClientError`, which `seed.py` already treats as "nothing verified"; `REPOSITORY_ID` constant shared with the authority reading
        - docs: `docs/topics/ci-cd.md` (`--plan` section: event, bound overlay, refusal example), `.github/ci/README.md` (which previews plan without an event), `.claude/skills/rust-devops/ci-cd.md` (R2 overlays are bound), `evidence-client/docs/cli.md` (the launcher's `verify` binding)
- R1-F3 tests added
        - `scripts/ci/test_ci_local.py` `PlanPreviewEvidenceTests` (the real recipe, stub planner, the real launcher in front of a fake client that prints a full decision): `test_r2_overlays_the_whole_decision_bound_to_its_own_context`, `test_r2_overlay_reselects_nothing_and_takes_no_bare_projection` (call order `select, context, verify, apply`; the overlay's `--selection` is the file the decision was made for; no `--accepted-cells`), `test_a_transplanted_decision_keeps_the_pristine_plan_and_reuses_nothing` (decision for head `1…1`, and for another selection digest); generation expectations updated for the context call
        - `ci-planner-cli` `wiring::apply_refuses_a_passing_decision_for_another_head`: the R1-F3.2 reproduction (darkmatter fixture at head `2…2`, a passing L1 decision for `1…1`); the raw overlay reuses it, the bound overlay refuses with `evidence-binding: the verification is of head 1…1, not the context's 2…2` and writes nothing
        - `scripts/ci/test_evidence_client.py` `VerifyTests.test_a_decision_bound_to_another_request_projects_nothing` (another plan, head, repository, scope, no binding, `main` for a pull request) and the CLI `verify` case for an unbound decision
- R1-F3 verification
        - `python3 -m unittest test_ci_local.PlanPreviewEvidenceTests`: 10 passed (about 1 s each); `test_ci_local.PlanSurfaceTests test_ci_local.CiLocalDiffScopeTests`: 15 passed; `test_evidence_client test_seed`: 77 passed; `test_cross_check`: passed
        - `cargo nextest run -p ci-planner-cli -E 'test(apply_)'`: 4 passed; `cargo nextest run -p ci-planner -E 'test(/transplanted|another_head_or_scope|reordered_decisions|bound_apply::/)'`: 13 passed; repo-deps `bucket::` r2/paused cases: 4 passed; test-toolkit recipe and scope-job contracts: 9 passed; `just lint` in `ci-planner/`: clean
        - manual: the real planner's `context` and `select` with the recipe's argument vectors on this checkout, then `apply --selection … --context …`: the plan and context agree (exit 0)
        - the whole `test_ci_local` module: 134 passed, 7 `WorkflowScopeStepTests` fail on the scope source reading `unpublishable: … worktree-preview` instead of `absent`; that suite runs `ci.yml`'s scope step against the real planner, which this repair does not touch, and the text is the R1-F2 departure rule
        - orchestrator check: the R1-F3 preview now plans `--plan` over a diff with `--event pull_request`; confirmed required because `ContextRequest.event` is a non-optional `String` and `adapter::context_request` refuses a context without `--event`, so an event-less preview cannot carry a bound decision; `pull_request` matches the hook's provisional review of a branch push
        - orchestrator check: `python3 -m unittest test_ci_local.WorkflowScopeStepTests` gives 23 run, 7 failed: the fixture checkout holds only trampolines over a tree copied from the workspace HEAD, so the R1-F2 rule marks it `worktree-preview`; recorded as R1-F2.11 and sent to a follow-up subagent
- R1-F2.11 root cause: all 7 `WorkflowScopeStepTests` failures are the fixture (a), not the hosted job. The step passed `--repo "$GITHUB_WORKSPACE"` with `GITHUB_WORKSPACE` set to the developer workspace (`ROOT`), so `checkout_departure` compared the workspace's own `HEAD` with a synthetic `workspace_commit` head and reported `its HEAD is …, not …`. That check returns before any status walk, which is also why the class used to take about 49 s. The fixture root's unborn `HEAD` and the trampolines under `scripts/` were never `--repo`, because the steps only run in it as their working directory
        - per test: `pull_request` diff, `ci:all-os`, manual full (worktree-preview has precedence over `manual-full`), and the four scoped push/recheck cases (`post-merge-fresh`); the cause was the same in every one
- R1-F2.11 hosted job (b) checked, nothing to fix: the scope job checks out `needs.validation.outputs.head` detached (`TESTED_REVISION` = the PR head SHA or `github.sha`), and that same head is `--head`. Everything the job writes into the checkout before `context`/`resolve` sits under a top-level name the committed tree does not have: `planner-trusted/`, `coverage-anchors.json`, `context.json`, `lookup-snapshot.json`, `lookup-candidates.json`, `resolved-plan.json`, `selection-claim.json`, `resolution.json`, `pristine-selection/`. `scripts/ci/__pycache__/` (the activation launcher's imports) is under a guarded name but is ignored (`.gitignore` `__pycache__/`), and so is `target/` (`**/target/*`). `release-comparison.json`, `release-trusted/`, and both installers write under `$RUNNER_TEMP`/`$RUNNER_TOOL_CACHE`, and the notes fetch writes refs only
- R1-F2.11 fixture fix (`scripts/ci/test_ci_local.py`)
        - `HostedCheckout`: one checkout per class, with alternates to the workspace objects. It holds a `read-tree` of the head, `checkout-index --all --index`, a `--really-refresh` (so no entry is racily clean and no planner walk rehashes the tree), and a detached `HEAD` set with `update-ref --no-deref`. Each test moves it to its head with `read-tree -m -u HEAD <head>`, which takes about 0.1 s and refuses to overwrite a tracked file the steps changed. Blobs of 1 MB or more (93 images, recordings, galleries, about 616 MB) are skip-worktree entries that are never written, as in a sparse checkout. A class cleanup asserts `git status` is empty at the end
        - why this model: it is the faithful one (detached `HEAD` at the head, index of the head tree, the head's files on disk), and the full materialization (about 4 s) is paid once per class, not per test. Committing the trampolines into the head would put `scripts/ci/*.py` into every diff and change the scope under test; a full checkout per test would cost about 4 s × 23
        - `workspace_snapshot()`: the fixture chain now starts from the workspace's working state (a copy of the real index plus `add -A`, then `write-tree`, about 0.3 s once per process) instead of `HEAD^{tree}`. Before, the planner read the dirty working tree from disk. With a real checkout it reads the head tree, so on an uncommitted branch a `HEAD`-based tree would plan stale policy and manifests against the working-tree scripts the trampolines run
        - `GITHUB_WORKSPACE` is the checkout, and the steps still run in the fixture root. `test_the_context_and_the_selection_share_one_request` now expects `--repo` to be the checkout
        - new guard `assert_scratch_is_no_planning_input`, run on every `run_step`: on a hosted runner the working directory is the checkout, so any file the steps write under a committed top-level name (or `.cargo/`) that `git check-ignore` does not ignore fails the test
        - `fixture_git` now drops `GIT_DIR`/`GIT_INDEX_FILE`/… (as `workspace_git` already did), so a hook's exported location cannot aim the checkout's index writes at the workspace
- R1-F2.11 production fix (`ci-planner/lib/src/adapter/checkout.rs`): gix status honors skip-worktree (`gix-status` 0.37 `index_as_worktree` skips `SKIP_WORKTREE | ASSUME_VALID` entries), so a sparse checkout is not misreported as deleted. That same skip let a file the planner reads go uncompared: an `--assume-unchanged` entry (the idiom for hiding a local edit) or a skip-worktree entry whose file is present. `hidden_from_status` now treats either as a departure, and an absent skip-worktree path still is not one. `ci-planner/docs/plan-reuse.md` lists this departure and says a sparse checkout does not depart
        - test `adapter::checkout::a_path_the_index_hides_from_status_departs_unless_sparse_and_absent`
- R1-F2.11 verification
        - `python3 -m unittest test_ci_local.WorkflowScopeStepTests`: 23 passed. With the debug planner (the local default) it takes 94–103 s, and the four two-run tests (recheck ×2, scoped push subtests, empty-overlay) take 6.5–7.2 s each. With a release planner (`BISCUIT_CI_PLANNER`, as `ci-tooling` builds it) it takes 65 s with every test under 5 s. The extra time is the departure check's three status walks per step (`context` 1, `resolve` 2) over the roughly 27,900 materialized files, about 0.4 s each in a debug build; the old 49 s never reached a walk
        - `python3 -m unittest test_ci_local`: 141 passed (162 s)
        - `just test checkout` in `ci-planner/`: 10 passed; `just test worktree_preview adapter:: wiring::`: 49 passed, none at or above 5 s; `just lint`: clean
- work completed for 'R1-F3 Local plan previews bypass verification binding' at 03:46:02
- starting the work on 'R1-F4 The rollback restores retired scope-note selection' at 03:46:02
- R1-F4 defect class: the rollback reversed the whole transport migration (`git apply -R cutover.patch`) instead of changing only the planner adapter while keeping the retired scope-note boundary
        - swept every rollback-tree site that fetches, reads, writes, publishes, or adopts `refs/notes/ci-local/scope`: workflows and composite actions, `just/` recipes, the hook (`scripts/ci-push`), `local_evidence.py`, `seed.py`, `cross-check.sh`, `release_path.py`, `tools/evidence-store` inventory, the evidence-client package, tests, and docs
- R1-F4 fixes
        - patches were stale (exported before the R1-F1–F3 repairs): `export-patches.sh` regenerated bootstrap (165 files, tree `9d278873fe`) and cutover (119 files, tree `15f1b2a2a2`); a scratch `scripts/ci/ctx.json` from a manual planner run, which the export would have carried into the cutover, was moved to `/tmp/rb-stray-ctx.json`
        - new committed input `deployment/rollback-hunks.patch` (bootstrap → rollback, 19 files); `export-patches.sh` builds the rollback tree from it in a temporary index (refusing hunks in `ci-planner/`, `evidence-client/`, `features/`) and writes `rollback.patch` (cutover → rollback: 118 files, 6 A, 14 D, 98 M, tree `34fbde6162`), `rollback.stat`, `rollback.files`, and `ROLLBACK_TREE` in `trees.env`
        - rollback `ci.yml`: the cutover's notes-fetch step (notes only, `'^refs/notes/ci-local/scope'`), and the scope step without the `scope-verify` branch: every request selects afresh
        - rollback hook: no `ScopePublication`, `publish_scope`, `PushSession::publish_scope_note`, `record_scope`, `ScopeReceipt`, `SCOPE_NOTES_REF`; tests rewritten (`no_push_records_or_publishes_a_scope_receipt`, integration `assert_no_scope_receipt` on checkout and remote)
        - rollback `test_ci_local.WorkflowScopeStepTests`: a historical receipt (as recorded, and pre-retirement) that the retired `scope-verify` accepts is attached; the step must select once, call no `scope-verify`/`scope-record`, and leave `refs/notes/` unchanged; contract `no_workflow_reads_or_publishes_the_retired_scope_receipt`
        - rollback docs: `.github/ci/README.md` and `docs/topics/ci-cd.md` scope-receipt passages; `local_evidence.py`/`schema.py`/stub comments
        - `rehearse.sh` step g applies `rollback.patch` and asserts the rollback tree, the cutover's fetch byte for byte, no live scope-receipt consumer or publisher, R2 qualification kept, the historical-receipt tests plus a control against the bootstrap `ci.yml` (must adopt), the whole scope-step class, and from a second build copy (`REHEARSE_ROLLBACK_SRC`) clippy, `repo-deps` L1, and the workflow contracts
        - `deployment/README.md` (files, steps, new "Rollback" section, finding 3, checklist row) and a dated correction in `implementation-log.md`
- R1-F4 verification
        - negative controls: the new scope-step tests and contract fail against the bootstrap `ci.yml` (`local (refs/notes/ci-local/scope @ …)`, "names the retired scope-receipt ref")
        - `rehearse.sh`: every step PASS, 574 s warm; step g: scope-step tests 28 OK, `repo-deps` 1158 passed (1 skipped), `ci_workflow_contracts` 318 passed, clippy clean
        - earlier attempts failed on a SIGPIPE in step g's `awk` (fixed), on the classifier reading a reworded docstring as live (reworded), and once on a transient `signal 9` in an unrelated launcher test, which then passed 3/3 alone and in the green run
        - orchestrator: the rollback tree's three bootstrap-era docs (`.claude/skills/rust-devops/ci-cd.md`, `.github/ci/schemas/README.md`, `docs/cicd/schema-versions.md`) still describe receipt consultation; recorded as R1-F4.18 and scheduled for a final follow-up that also regenerates every patch after R1-F5 lands
        - orchestrator: the subagent moved an untracked stray `scripts/ci/ctx.json` (left by an earlier manual planner run in this cycle) to `/tmp/rb-stray-ctx.json` so the export would not carry it
- starting the work on 'R1-F5 Three L1 tests still compile the planner inside their deadlines' at 04:52:10
- R1-F5 defect class: a test of a downstream plan consumer performs a production tooling build inside the measured test body (the launcher's `cargo build` of `ci-planner` when `BISCUIT_CI_PLANNER` is unset)
        - new Nextest setup script `build-ci-planner` (`.config/nextest.toml`, recipe `_ci_planner_for_tests` in `just/devops.just`), filtered to the three tests by binary id and exact name: builds with the launcher's own command (`cargo build --quiet --locked -p ci-planner-cli --bin ci-planner`, debug profile, the target directory `cargo metadata` names) after removing Cargo's per-crate variables as the tests do, runs the binary once (first-exec signature or Defender cost), and writes a `/`-spelled path to `$NEXTEST_ENV` as `BISCUIT_CI_PLANNER`; an ambient `BISCUIT_CI_PLANNER` passes through unbuilt; without Cargo it exports nothing and the tests fail naming the script
        - `shipped_planner_plan` (`scripts/ci-build-archive-tests.rs`) and `the_real_planners_plan_rolls_up` (`scripts/ci-rollup-tests.rs`) now assert `BISCUIT_CI_PLANNER` is set before running the launcher; doc comments, `without_crate_variables`' rationale, and the `requires-toolchain` comment in `scripts/Cargo.toml` updated
        - archive execution: `profile.default` setup scripts also run under `NEXTEST_PROFILE=ci` (verified: both setup scripts ran in a `ci`-profile run). repo-deps declares `requires-toolchain`, so its hosted consumers install the pinned toolchain and the setup script builds there before any test; `wsl2-ubuntu` has no `cargo_toolchain` and plans the governed accepted gap, so no toolchain-free archive run executes these tests. A toolchain-free run supplies `BISCUIT_CI_PLANNER` explicitly or the three tests fail at once
        - R1-F5.6: the launcher's build path stays tested on its own by `scripts/ci/test_ci_planner_launcher.py` (stub `cargo`, 30 s subprocess bound): 9 passed in 1.24 s
        - sweep: `scripts/*-tests.rs`, `scripts/ci-push/`, `tools/test-toolkit`, `ci-planner`, `evidence-client` test sources; the planner reached only `cargo metadata` (shim trace) in both test invocations, never the evidence client's `cargo run`; other Cargo spawns are fixture compiles whose build is the subject, `cargo metadata`, `just _tier_filter`, or the existing `build-ci-build` path; Python companion suites build once per process outside Nextest's deadline
        - docs: `.claude/skills/rust-testing/test-speed.md` (cause 10), `ci-planner/docs/overview.md` (callers table)
- R1-F5 verification
        - cold (`CARGO_TARGET_DIR=/tmp/rb-f5-cold-target`, deleted afterwards, load average 6.7 rising to 11.3): `build-ci-planner` setup 26.7 s; tests 0.144 s (rollup), 0.204 s, 0.215 s; 3 passed; the launcher's own `calc` against that target afterwards was a 1.1 s no-op build
        - without the setup script (test binary run directly, variable removed): the rollup test fails in 0.00 s with the message naming `build-ci-planner`
        - warm default profile: setup 1.27 s, tests 0.13–0.21 s; warm `ci` profile: setup 1.10 s, tests 0.14–0.21 s
        - `binary_id(repo-deps::bin/ci-build) & !slow_`: 137 passed, 1 skipped, 11.5 s, with all three setup scripts; ci-rollup + feature-attribution L1: 453 passed, 5.1 s (load average 14–15)
        - an unfiltered `binary_id(repo-deps::bin/ci-build)` run also selected the slow-tier `slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout`, which timed out at 60 s under load 14; it is outside L1, does not run the planner, and is unrelated to this change
- work completed for 'R1-F5 Three L1 tests still compile the planner inside their deadlines' at 05:09:21
- starting the final follow-up on 'R1-F4' (R1-F4.18 rollback docs; regenerate patches after R1-F5) at 05:09:21
        - orchestrator: the follow-up subagent extended `rollback-hunks.patch` (28 files now, including the three docs plus `docs/cicd/release-planning.md`, `docs/dependencies.md`) and regenerated every patch (bootstrap `796aa6dae6`, cutover `add125311b`, rollback `e4abc4155f`), but returned before its rehearsal finished; the abandoned run stopped in step b2, so the orchestrator reran the rehearsal
- work completed for 'R1-F4 The rollback restores retired scope-note selection' at 05:32:36 (rehearsal rerun by the orchestrator: exit 0, 38 PASS, 0 FAIL, 895 s, log `/tmp/rb-rehearse-green-2.log`)
- orchestrator reconciliation at 06:02:03: every ledger row has a final disposition; each subagent's evidence was checked against the combined diff and the phase gates below

### Completion Report

- **outcome:** partially complete (corrected by review 2 on 2026-11-26)
- **elapsed:** 4 h 11 min (01:51:09 → 06:02:03, 2026-11-26)
- **parent findings:** 4 verified fixed; R1-F2 partially fixed, with remaining hook sibling R2-F1 (review 2 correction, 2026-11-26)
- **ledger rows:** 5 parents, 31 review-named children, and 39 sibling/consumer rows added by the sweeps; the hook hidden-index sibling remains open as R2-F1 (review 2 correction)
- **verified repairs**
        - R1-F1: the shared resolved-plan validator refuses a repeated area, package, environment, cell, deferred/proven/producing environment, and package-name list entry before maps or sets are built; every consumer (selection validation, projection, apply, admission, the hook) inherits it; the CLI refuses with empty stdout and no plan file
        - R1-F2: `context`/`resolve` verify the checkout is the clean committed tree of `--head` (sniff/gix status, no shell parsing); a departure, including assume-unchanged or present skip-worktree paths, makes the request a worktree preview with no key, claim, or reuse; `recheck_checkout` runs before a claim is written, and the hook rechecks status-visible edits before submitting; it still misses hidden-index edits (R2-F1); the scope-step fixture now models a hosted checkout
        - R1-F3: `just ci-local --plan` on R2 writes its own context, keeps the full verifier decision, and runs the bound `apply --context --verification --scope`; a transplanted decision keeps the pristine plan; `ci-seed`'s Python projection is bound the same way
        - R1-F4: a dedicated coordinated `rollback.patch` (from `rollback-hunks.patch`) restores the Python planner but keeps the scope-note fetch exclusion, drops receipt adoption and scope publication, keeps R2 qualification, and has accurate docs; rehearsal step g proves it against a historical receipt the retired verifier would accept
        - R1-F5: the Nextest setup script `build-ci-planner` builds the planner before the three consumer tests and exports `BISCUIT_CI_PLANNER`; cold, the tests take 0.14–0.22 s, and without the variable they fail immediately naming the script
- **decision for author attention:** `just ci-local --plan` over a diff now plans as a `pull_request` (Linux and macOS) so its context can bind a verified decision; recorded in the review's `human_review_items`
- **open findings:** R2-F1, the hidden-index hook sibling of R1-F2 (review 2 correction, 2026-11-26)
- **known, outside this cycle's classes**
        - the slow-tier test `slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout` timed out once at 60 s under load average 14 in an unfiltered subagent run; it is not L1, does not run the planner, and is outside the canonical L1 recipe, which reported no slow tests
        - with a debug planner, four Python `WorkflowScopeStepTests` take 6.5–7.0 s each (three status walks over the checkout); with the release planner that `ci-tooling` uses, every test is under 5 s; these are unittest cases outside the Nextest L1 budget
- **changed files**
        - R1-F1: `evidence-client/lib/src/plan_contract/validate.rs`, `evidence-client/lib/tests/l1/plan_contract.rs`, `ci-planner/lib/tests/l1/decisions.rs`, `ci-planner/cli/tests/l1/wiring.rs`, `.github/ci/schemas/README.md`
        - R1-F2: `ci-planner/lib/src/adapter/checkout.rs` (new), `ci-planner/lib/src/adapter.rs`, `ci-planner/lib/Cargo.toml`, `ci-planner/cli/src/main.rs`, `ci-planner/lib/tests/l1/adapter.rs`, `ci-planner/lib/tests/l1/diff.rs`, `ci-planner/cli/tests/l1/wiring.rs`, `scripts/ci-push/review.rs`, `scripts/ci-push/tests/orchestration.rs`, `scripts/ci/test_ci_local.py`, `ci-planner/docs/plan-reuse.md`, `ci-planner/docs/operations.md`, `.github/ci/README.md`, `.claude/skills/rust-devops/ci-cd.md`
        - R1-F3: `just/ci-local.just`, `scripts/ci/evidence_client.py`, `scripts/ci/test_ci_local.py`, `scripts/ci/test_evidence_client.py`, `ci-planner/cli/tests/l1/wiring.rs`, `docs/topics/ci-cd.md`, `.github/ci/README.md`, `.claude/skills/rust-devops/ci-cd.md`, `evidence-client/docs/cli.md`
        - R1-F4: `features/2026-11-06-rust-ci-planner/deployment/` (`rollback-hunks.patch` and `rollback.patch` new; `export-patches.sh`, `rehearse.sh`, `README.md`, regenerated `bootstrap.patch`, `cutover.patch`, `trees.env`, `rollback.files`, `rollback.stat`), `features/2026-11-06-rust-ci-planner/implementation-log.md` (dated correction)
        - R1-F5: `.config/nextest.toml`, `just/devops.just`, `scripts/ci-build-archive-tests.rs`, `scripts/ci-rollup-tests.rs`, `scripts/Cargo.toml`, `.claude/skills/rust-testing/test-speed.md`, `ci-planner/docs/overview.md`
- **final verification** (run by the orchestrator after the last change, with no subagent running)

| Command | Result | Verifies |
| ------- | ------ | -------- |
| `just test` in `ci-planner/` | 759 passed, 0 skipped, none at or above 5 s | R1-F1, R1-F2, R1-F3 |
| `just test` in `evidence-client/` | 1269 passed, 2 skipped, none at or above 5 s | R1-F1 |
| `just test repo-deps` (root) | 1166 passed, 1 skipped, none at or above 5 s | R1-F2.9, R1-F5 |
| `just lint` in `ci-planner/` and `evidence-client/` | exit 0 | all |
| `cargo clippy -p repo-deps -p test-toolkit --all-targets -- -D warnings` | exit 0 | R1-F2, R1-F5 |
| `just check-tier-coverage ci-planner` / `evidence-client` | no stranded tests | all |
| `cargo nextest run -p test-toolkit --test ci_workflow_contracts` | 322 passed | R1-F3, R1-F4 |
| `python3 -m unittest test_ci_local test_evidence_client test_seed test_ci_planner_launcher` | 227 OK (170 s) | R1-F2.11, R1-F3, R1-F5.6 |
| `bash deployment/rehearse.sh` | exit 0, 38 PASS, 0 FAIL, 895 s | R1-F4 |
| `just cross-check ci-planner --os windows` | pass | R1-F2 cross-OS |
| `just cross-check repo-deps --os windows` | pass | R1-F2.9, R1-F5 cross-OS |

### Review 2 record correction — 2026-11-26

The completion report and R1-F2 ledger overstated the hook protection. The CLI's new `adapter::checkout_departure` checks hidden index entries, but the hook's distinct function of the same name still uses ordinary `is_dirty` status, including at final selection drafting. Review 2 reused the existing real-binary `an_unstaged_policy_edit_never_reaches_the_committed_plan` fixture, adding `git update-index --assume-unchanged` and `--skip-worktree` before the same environment-table edit. Both runs planned in the mutable checkout and wrongly refused a scope-only push on the locally added environment's ban; the ordinary-edit control materializes the committed tree and passes. The temporary probe passed its reproduction assertions in 2.018 s and was removed byte for byte. The full planner, evidence-client and repo-deps L1 suites also passed with no tests at or above five seconds. The original CLI repairs remain verified; the missing hook sibling is review 2's R2-F1. No live selection was published by the anonymous local fixture.

## Implementation of Review Findings #2

> **started at:** 2026-11-26T06:09:13-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/review-2.md'
- this is iteration 2 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review lists no `human_in_the_loop` items and no blocked findings; R2-F1 is repairable in this cycle
- defect class (R2-F1): a status-only cleanliness check is accepted as proof that the files planning reads equal the committed snapshot, although index flags (`assume-unchanged`, `skip-worktree`) tell status to skip those files
- starting the work on 'R2-F1 — Hidden local policy edits still enter the hook committed selection' at 06:10:40
        - orchestrator did this repair directly (one bounded change; no subagent was needed)
        - sweep: every hook cleanliness decision (`review_push` initial status, `review_update` tree choice, `draft_selection` final check, `run_gates` reviewed-plan handoff, `evidence::withhold_reason`) goes through the single `PushSession::is_dirty` seam, whose host implementation is `Repository::is_dirty` (status through sniff only)
        - sweep beyond the review: evidence-client's `GitCheckout` inspector (the attempt proof's six checkout checks, used by the hook's capture, `capture begin`/`finish`, and so by `cross-check.sh` and `just ci-seed`) also read `git status` alone, so a hidden edit passed `tracked`; added as R2-F1.8
        - decision: the hook keeps its stricter status test (any untracked file materializes the committed tree) and adds only the hidden-entry part of the planner's guard, exposed as `ci_planner::adapter::hidden_departure` (the same private `hidden_from_status` that `checkout_departure` uses); alternative was calling the whole `checkout_departure`, which would have loosened the hook's handling of untracked scratch files and changed established behavior
        - evidence-client cannot depend on ci-planner (the dependency runs the other way), so the inspector reads Git's own flags with `git ls-files -v -z` (lowercase tag = assume-unchanged, `S` = skip-worktree, counted only when the file exists) and reports those paths as tracked differences; no contract or check list changed
        - confirmed the new hook tests are load-bearing: with the hidden-entry check disabled both real-binary cases fail (planned in the checkout and refused)
- work completed for 'R2-F1 — Hidden local policy edits still enter the hook committed selection' at 06:41:00

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R2-F1 | Hidden local policy edits still enter the hook committed selection | fixed | every child fixed or verified clean; one shared predicate (`Repository::is_dirty` = status ∪ `ci_planner::adapter::hidden_departure`) reaches every hook decision; evidence-client inspector sibling fixed |
| R2-F1.1 | Hook initial status and tree selection (`review_push`, `review_update`, `checkout_departure`): a hidden input uses the committed snapshot | fixed | real-binary `parity::an_assume_unchanged_policy_edit_never_reaches_the_committed_plan` and `parity::a_skip_worktree_policy_edit_never_reaches_the_committed_plan` (exit 0, planned in a temporary worktree, no refusal) beside the ordinary-edit control `an_unstaged_policy_edit_never_reaches_the_committed_plan` and `a_clean_checkout_is_planned_in_place`; both new cases fail with the fix disabled; predicate unit test `ci_push::tests::git::dirtiness_counts_a_file_the_index_hides_from_status` (clean false, each flag true, restored false, sparse-absent skip-worktree false) |
| R2-F1.2 | Hook context construction and constraint decision (`prepare`, `check_constraints`): describe committed policy | fixed | follows from R2-F1.1: with a hidden input the root is the temporary worktree, so `worktree_preview: false` is now true of what is read; the two real-binary cases assert no `PROHIBITION_REASON` for the locally added environment |
| R2-F1.3 | Hook `draft_selection` final check: no committed selection from a hidden mutable input | fixed | it calls the same `PushSession::is_dirty` seam, now hidden-aware (predicate test above); its withhold path is covered by `orchestration::a_checkout_that_changes_while_it_is_planned_in_place_submits_no_selection` |
| R2-F1.4 | Hook validation eligibility (`mod.rs` reviewed-plan handoff, `evidence::withhold_reason`): run against committed tree or withhold | fixed | both read the same seam: a hidden entry now sets `initial_dirty`, so gates replan from the working tree and validation is withheld (`InitialDirty`), as `orchestration::a_dirty_checkout_still_submits_its_committed_selection` asserts for the dirty state |
| R2-F1.5 | Planner CLI context/resolve and claim recheck | clean | unchanged; `checkout_departure` now shares its hidden-entry helper with `hidden_departure`; existing `adapter` hidden-flag test (`ci-planner/lib/tests/l1/adapter.rs`) passes in the full suite |
| R2-F1.6 | Hosted resolve | clean | same CLI guard invariant; no code change |
| R2-F1.7 | Local preview, seed, release and cutover select-only adapters | clean | produce no reusable selection lookup (review's classification re-read; no code path changed) |
| R2-F1.8 | Sibling found by sweep: evidence-client `GitCheckout` inspector (attempt-proof checkout checks; hook capture, `capture begin/finish`, `cross-check.sh`, `just ci-seed`) trusted status alone | fixed | `capture::a_file_the_index_hides_from_status_is_a_tracked_difference` (clean control empty; assume-unchanged and present skip-worktree report `source.txt` as modified; sparse-absent skip-worktree empty); snapshot capture tests still pass |
| R2-F1.9 | Sibling sweep: Python status checks (`seed.py` precheck, `release_path.py`, `distribution.py`, `consolidation.py`) | clean | not selection publication: release and distribution run in fresh CI checkouts with no local index flags; `seed.py`'s precheck is advisory and every seed attempt is recorded through `cross-check.sh` → evidence-client capture, whose `tracked` check now refuses a hidden edit (R2-F1.8) |
| R2-F1.10 | Docs: `docs/topics/ci-cd.md` hook tree choice, `ci-planner/docs/plan-reuse.md` (new `hidden_departure`), `evidence-client/docs/recording.md` `tracked` check | fixed | updated in this change |
| R2-F1.11 | Exported deployment patches regenerated after the repair | fixed | `export-patches.sh` rerun after the final source change: bootstrap `b7a8a8fd76` (168 files), cutover `dd45ec126b` (120), rollback `84bd2b9258` (119); independent scratch-index replay: baseline+bootstrap, bootstrap+cutover, cutover+rollback, and bootstrap+`rollback-hunks.patch` each reproduce the recorded tree; tree deltas against the previous export are exactly this cycle's files; ordinary index unchanged; `deployment/README.md` tree ids, counts, and stats updated; transport contract and `rollback-hunks.patch` unchanged. Full rehearsal (`rehearse.sh`) was not repeated |
| R2-X1 | Windows slow-test gate (found by the cross-OS check; not a review finding) | fixed | run 1: `inbox_git::inbox_git_creation_is_create_only_and_fetch_leaves_tracking_refs_alone` 5.199 s → split into it and `inbox_git_deletion_removes_only_the_exact_tip` (3.3 s / 3.6 s on Windows); run 2: `release_comparison::comparison_refuses_a_retargeted_base_or_foreign_repository` 5.352 s (a four-world loop) → split into four tests; `differential_main_tip_terminal_decisions_match_the_python` 5.106 s (4.03 s in run 1, under 4 s in run 3); run 3: an unrelated burst of nine in-memory `append::*` tests finishing together at 6.3–6.9 s (all under 1 s on macOS), a rig stall. All 1,178 assertions passed in run 3, but the three runs alone did not clear the runtime gate: isolated remeasurement was still needed for the slow identities. Review 3 subsequently measured them sequentially and ran the canonical Windows package suite with none at or above 5 s (dated correction below); `os_failing` was not set in the original runs |
- starting the work on 'Windows cross-check and slow-test gate' at 06:58:00
        - `just cross-check evidence-client --os windows` (the new inspector joins Git paths onto the checkout and runs the Git CLI): pass in all three runs; the slow tests each run flagged are recorded in R2-X1
        - `repo-deps` was not cross-checked: its change adds one in-process call into the same `hidden_from_status` helper ci-planner already runs on Windows in CI, with no new path handling
- work completed for 'Windows cross-check and slow-test gate' at 07:10:26

### Completion Report

- outcome: **complete** — elapsed 06:09:13 → 07:14 (about 65 minutes)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
        - R2-F1 fixed: child rows R2-F1.1–R2-F1.4, R2-F1.8, R2-F1.10, R2-F1.11 fixed; R2-F1.5–R2-F1.7, R2-F1.9 clean; no row open
        - R2-X1 (not a review finding) fixed
- verified repairs
        - the hook's one cleanliness seam (`PushSession::is_dirty` → `Repository::is_dirty`) now adds the planner's hidden-entry guard (`ci_planner::adapter::hidden_departure`, which shares `hidden_from_status` with `checkout_departure`), so the initial tree choice, context and constraint scope, final selection drafting, reviewed-plan handoff and validation eligibility all see an assume-unchanged or present skip-worktree file as a departure; the committed tree is planned in a temporary worktree, as for a visible edit
        - the evidence-client checkout inspector reports such files as tracked differences, so an attempt proof from a checkout with a hidden edit fails its `tracked` check
- open findings: none
- changed files
        - R2-F1 code: `ci-planner/lib/src/adapter.rs`, `ci-planner/lib/src/adapter/checkout.rs`, `scripts/ci-push/git.rs`, `scripts/ci-push/mod.rs`, `evidence-client/lib/src/recording/capture/checkout.rs`
        - R2-F1 tests: `scripts/ci-push/tests/git.rs`, `scripts/ci-push/integration/parity.rs`, `evidence-client/lib/tests/l1/capture.rs`
        - R2-F1 docs: `docs/topics/ci-cd.md`, `ci-planner/docs/plan-reuse.md`, `evidence-client/docs/recording.md`
        - R2-F1.11: `features/2026-11-06-rust-ci-planner/deployment/` (`bootstrap.patch`, `cutover.patch`, `rollback.patch`, `rollback.files`, `rollback.stat`, `trees.env`, `README.md`)
        - R2-X1: `evidence-client/lib/tests/l1/inbox_git.rs`, `evidence-client/lib/tests/l1/release_comparison.rs`
- final verification (macOS, after the last change in each area)
        - `just test` in `ci-planner/`: 759 passed, 0 skipped, none at or above 5 s (R2-F1.5 and the shared helper)
        - `just test` in `evidence-client/`: 1,274 passed, 2 skipped, none at or above 5 s (R2-F1.8, R2-X1)
        - `just test repo-deps`: 1,169 passed, 1 skipped, none at or above 5 s (R2-F1.1–R2-F1.4)
        - `just lint` in `ci-planner/` and `evidence-client/`: exit 0; `cargo clippy -p repo-deps --all-targets -- -D warnings`: clean (the first lint attempt ran from `scripts/`, which has no justfile, so it fell through to the root workspace lint and was stopped at the 10-minute background limit; it was replaced by the package clippy above)
        - `just check-tier-coverage ci-planner` and `evidence-client`: no stranded tests
        - load-bearing check: with the hidden-entry check disabled, both new real-binary hook tests fail
        - `just cross-check evidence-client --os windows`: assertions passed (1,178 tests); these recorded runs did not by themselves clear the slow-test gate. See R2-X1 and the review 3 dated correction for subsequent timing clearance
        - deployment patch replay: all four routes reproduce `trees.env` (R2-F1.11)

### Review 3 record correction — 2026-11-26

The review-2 repair's third archived Windows run (`/tmp/r2-xc-ec3.log`) recorded **nine**, not ten, append tests at or above five seconds (6.301–6.930 s). Its assertion-success summary and the fact that a test was not slow twice were not sufficient runtime-gate evidence. Those statements are corrected above. Review 3 inspected all three original logs, ran all append cases plus the differential terminal case sequentially from native PowerShell (34 passed; the nine append cases took 0.169–2.045 s and the differential case 1.608 s), and measured the differential case again alone at 1.578 s after a 5.015 s run with concurrent test activity. The canonical Windows `just _test evidence-client` then ran 1,178 tests successfully with two skipped and none at or above five seconds (`/tmp/rust-ci-review3-windows-canonical.log`, test execution 33.380 s). This supplies the missing current timing evidence; the original archived runs remain accurately described as assertion successes with slow tests.

Separately, direct native PowerShell execution on the same tracked-clean repair snapshot (`91bc4b75f62d4c40bc803d21f6c287ab7ac45d42`) reproduced private-file ownership failures in authority-cache, activation, operations-journal, provisioning-probe and host-config test controls. The canonical wrapper run's success does not establish those direct invocations work. That code defect is review 3's R3-F1; it does not change the verified closure of R2-F1's hidden-input repair.

## Implementation of Review Findings #3

> **started at:** 2026-11-26T07:25:31-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/review-3.md'
- this is iteration 3 of the review-to-implement cycle 
- the review's `implemented` flag was confirmed `false` before repairs began
- the review lists no `human_in_the_loop` items and no blocked findings; R3-F1 is repairable in this cycle
- authority for R3-F1: a regression reached by existing public operations and their ordinary fixtures (journal open, provisioning probe, authority-cache save) on a native elevated Windows process; the spec requires portability on native Windows (acceptance: "Portability verification on macOS, Linux, native Windows, and WSL2") and CLAUDE.md requires every package to work on native Windows
- defect class (R3-F1): a creation helper installs an access list but leaves the platform's default owner in place, while the validator that follows requires the process user as owner, so the writer rejects its own new file

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R3-F1 | Native elevated Windows processes reject their own private files | fixed | every child fixed or verified clean; creation boundary `acl::restrict` now sets the current user as owner after the protected DACL; validator unchanged |
| R3-F1.1 | Authority cache save/load: a cached live reading is available on disconnection | fixed | native elevated PowerShell on BUILD_WIN: `cutover::cache_round_trips_and_updates_only_after_valid_live_reads` FAIL 0.035 s (`Paused`) before → PASS 0.084 s after |
| R3-F1.2 | Activation authority fallback: cached R2 reading preserved, stays legacy without pin | fixed | `activation::a_cached_r2_reading_reads_no_pin_and_stays_legacy` FAIL 0.036 s (`Paused`, `Unreadable("offline")`) before → PASS 0.077 s after (native) |
| R3-F1.3 | Operations journal: a new journal satisfies the current-user ownership rule and accepts entries | fixed | `operator::journal_lines_carry_ids_and_no_secret_in_an_owner_only_file` FAIL 0.034 s (owned by `S-1-5-32-544`) before → PASS 0.073 s after (native) |
| R3-F1.4 | Secret-directory probe and secret/host-config creation pass the same protection rule | fixed | `operator::created_secrets_land_only_in_owner_restricted_files_with_the_derived_s3_secret` FAIL 0.060 s at the probe before → PASS 0.109 s after (native); create and probe share `restrict_to_owner` → `check_private` (`operator/private.rs:59/62`, `:99/101`) |
| R3-F1.5 | Windows host-config ACL test fixture explicitly establishes current-user ownership; reader still refuses foreign owners | fixed | `pending::a_host_file_whose_acl_reaches_beyond_the_owner_is_refused` now runs `icacls /setowner *<user SID>` for its positive control and asserts an `Administrators`-owned file is refused (runs when `/setowner` succeeds, i.e. elevated; confirmed on the rig); FAIL 0.100 s before → PASS 0.299 s after (native) |
| R3-F1.6 | Capture plan/session files and session reopen keep working with restricted access | clean | `write_private` (`recording/capture.rs:135`) restricts and never checks ownership; `capture::begin_prints_the_cells_the_mode_and_reusable_and_writes_a_private_session` PASS before (0.060 s) and after (0.087 s), `begin_refuses_usage_errors_before_writing_anything` PASS both (native) |
| R3-F1.7 | Capture copied report/proof members and qualification keep working | clean | `capture::an_unavailable_listing_leaves_a_captured_pass_unproved_through_record_and_qualification` PASS before (0.579 s) and after (0.607 s); all capture tests 18/18 before and pass after (native) |
| R3-F1.8 | Shared directory restriction; existing foreign-owned files still refused (no global Administrators-owner acceptance) | fixed | `create_private_directory` callers (`authority.rs:144`, `private.rs:22`, `capture.rs:351/728/739`) now also get user ownership; `protected::verify` unchanged; foreign-owner refusal asserted on the elevated rig by the operator regression (existing `Administrators`-owned journal refused), the cutover regression (rewritten `Administrators`-owned `authority.json` reads `Paused`/`Unreadable`), and the `pending` `/setowner` refusal |
| R3-F1.9 | Sweep: other creation helpers in the repository with the same DACL-without-owner pattern (`claudine/rendezvous/daemon/src/private_dir.rs`) | clean | rendezvous sets the owner at creation: SDDL `O:{sid}D:P(A;;GA;;;{sid})` (`private_dir.rs:291–294`) passed to `CreateDirectoryW` via `SECURITY_ATTRIBUTES` (`:218–234`), then `verify_private` (`:429–447`) checks it; native `cargo nextest run -p rendezvous-daemon --lib -E 'test(/private_dir::/)'` 10/10 in 0.080 s; repo-wide grep finds no other `SetFileSecurityW`/`SetNamedSecurityInfoW`/`SetSecurityInfo`/`D:P(` helper |
| R3-F1.10 | Regression: Windows creation followed by validation where the default owner differs from the user | fixed | new `cutover::a_cache_written_where_new_files_default_to_administrators_is_read_back` (PASS 0.066 s; FAIL on old code from PowerShell 0.027 s and Cygwin `bash` 0.033 s) and `operator::a_journal_created_where_new_files_default_to_administrators_is_owned_by_this_user` (PASS 0.100 s; FAIL on old code 0.033 s / 0.028 s), using `common/windows_owner.rs` (`SetTokenInformation(TokenOwner)`) so the precondition does not depend on the launching shell; when not elevated they still prove the ordinary round trip (commented) |

### Progress

- starting the work on 'R3-F1 Native elevated Windows processes reject their own private files' at 07:27:00
        - subagent (rust-developer) report, grouped:
                - reproduced natively on BUILD_WIN (elevated native PowerShell) at `91bc4b75`: 5 failures — activation cached-R2 0.036 s, cutover cache round trip 0.035 s, journal 0.034 s (owner `S-1-5-32-544`), secrets probe 0.060 s, pending ACL fixture 0.100 s; all 18 capture controls passed
                - fix: `acl::restrict` (`evidence-client/lib/src/config.rs`) builds `O:{user}D:P(A;;FA;;;{user})(A;;FA;;;SY)(A;;FA;;;BA)` and applies it in two `SetFileSecurityW` calls, protected DACL first (grants the user `WRITE_OWNER` whatever was inherited), then `OWNER_SECURITY_INFORMATION` (a process may always name its own token user as owner); `verify` is unchanged, so existing foreign-owned files are still refused
                - decision: owner set at the creation boundary rather than accepting `Administrators` ownership in the validator (rejected: weakens the existing-file contract); two calls rather than one (rejected: one combined call needs `WRITE_OWNER` before the new DACL grants it)
                - why `just cross-check` hid it: under Cygwin `bash` (the rig's `just` shell) new files are owned by the user; native elevated PowerShell processes default to `Administrators`
                - new test helper `evidence-client/lib/tests/l1/common/windows_owner.rs` sets the test process's default owner to `Administrators` via `SetTokenInformation(TokenOwner)` (each nextest test is its own process), so the regressions reproduce whatever shell launches them
                - new regressions `cutover::a_cache_written_where_new_files_default_to_administrators_is_read_back` and `operator::a_journal_created_where_new_files_default_to_administrators_is_owned_by_this_user` fail on the old `restrict` under both PowerShell and Cygwin `bash`, and pass with the fix
                - `pending.rs` fixture now sets current-user ownership with `icacls /setowner` and also checks an `Administrators`-owned file is refused (runs when elevated; confirmed on the rig)
                - after the fix, native elevated PowerShell on the rig: 109/109 (`activation`, `capture`, `cutover`, `operator`, `pending`, new regressions) in 3.255 s, max 0.607 s; Windows `cargo clippy -p evidence-client --all-targets -- -D warnings` clean
                - sweep: `claudine/rendezvous/daemon/src/private_dir.rs` is clean (owner set at `CreateDirectoryW` via SDDL `O:{sid}…`, then verified); 10/10 native tests passed; no other `SetFileSecurityW`/`SetNamedSecurityInfoW`/`D:P(` helper in the repo
                - docs: `evidence-client/docs/operations.md`, `recording.md`, `dependencies.md`; `os` skill `windows.md` paragraph rewritten and one `SKILL.md` symptom row
        - orchestrator: inspected the combined diff (`config.rs`, `operator/private.rs`, the new test helper); the deployment patches carry `evidence-client/**` (bootstrap) and `.claude/skills/os/**` (cutover/rollback), so they must be re-exported after the final change
        - orchestrator verification after the final change:
                - `just test` in `evidence-client/` (macOS): 1,274 passed, 2 skipped, none at or above 5 s; `just lint`: exit 0; `just check-tier-coverage evidence-client`: no stranded tests
                - `just cross-check evidence-client --os windows`, run 1: 1,180 passed, 2 skipped; two pre-existing tests this cycle did not touch were at or above 5 s in the package run — `fixture_corpora::qualification_cases_and_their_stores_are_complete` 5.806 s and `inbox::a_saved_ref_closed_after_creation_recovers_only_through_its_durable_disposition` 5.368 s
                - measured alone and sequentially on the rig (`-j 1`): 0.757 s and 2.251 s, so the cause is contention within the package run, not test-body cost
                - run 2 of the full Windows package: 1,180 passed, 2 skipped, none at or above 5 s (34.922 s); the same identities took 2.945 s and 3.812 s; the R3-F1 tests took 0.051–0.272 s; the rig's `just` shell is Cygwin `bash`, and the new regressions force the `Administrators` default owner, so they exercised the failing context in this wrapper too
                - the two first-run slow identities are recorded as load-sensitive on the Windows rig (I/O-heavy: a 1,365-case JSON corpus scan and repeated `git` spawns); the current tree's latest package run is clean, and review 3's canonical run of the same tests was also clean
                - deployment patches re-exported (`export-patches.sh`, exit 0, ordinary index unchanged): bootstrap `147b64ed96` (177 files), cutover `9028ea7a9c` (120), rollback `5280b67b95` (119); the trees' deltas from the previous export are exactly this cycle's files plus `evidence-client/lib/tests/l1/release_comparison.rs` (review 2's R2-X1 test split, made after that cycle's export, so the earlier export lacked it); independent scratch-index replay: baseline+bootstrap, bootstrap+cutover, cutover+rollback, and bootstrap+`rollback-hunks.patch` each reproduce `trees.env`; `deployment/README.md` tree ids and counts updated (bootstrap 168 → 177 files, `evidence-client/**` 86 → 95, rollback deletions 7114 → 7138; that last figure was already stale before this cycle)
- work completed for 'R3-F1 Native elevated Windows processes reject their own private files' at 08:04:00

### Completion Report

- outcome: **ownership repair complete; runtime gate not cleared** — elapsed 07:25:31 → 08:05 (about 40 minutes). Review 4 correction, 2026-11-26: R3-F1 is fixed, but the first Windows package run contains two over-budget L1 tests; the later fast run alone does not clear them.
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
        - R3-F1 fixed: child rows R3-F1.1–R3-F1.5, R3-F1.8, R3-F1.10 fixed; R3-F1.6, R3-F1.7, R3-F1.9 clean; no row open
- verified repairs
        - on Windows, the private-file creation boundary (`restrict_to_owner` → `acl::restrict`) now makes the current user the owner, after installing the protected DACL; a native elevated process's own new authority cache, operations journal, secret files and probe, capture files, and private directories now pass the unchanged current-user ownership check
        - existing files owned by another principal, including `Administrators`, are still refused
        - the Windows host-config ACL fixture sets its owner explicitly; two new regressions force the `Administrators` default owner, whichever shell launches them
- open findings: R3-F1 has no remaining ownership instance; review 4 records the uncleared runtime failures as R4-F1 and the serial timing command's manifest-argument failure as R4-F2 (2026-11-26 correction).
- human review items: none (no decision met the worth-the-author's-time test)
- changed files
        - R3-F1 code: `evidence-client/lib/src/config.rs`, `evidence-client/lib/src/operator/private.rs` (module doc)
        - R3-F1 tests: `evidence-client/lib/tests/l1/common/windows_owner.rs` (new), `evidence-client/lib/tests/l1/common/mod.rs`, `evidence-client/lib/tests/l1/cutover.rs`, `evidence-client/lib/tests/l1/operator.rs`, `evidence-client/lib/tests/l1/pending.rs`
        - R3-F1 docs: `evidence-client/docs/operations.md`, `evidence-client/docs/recording.md`, `evidence-client/docs/dependencies.md`, `.claude/skills/os/windows.md`, `.claude/skills/os/SKILL.md`
        - deployment export: `features/2026-11-06-rust-ci-planner/deployment/` (`bootstrap.patch`, `cutover.patch`, `rollback.patch`, `rollback.files`, `rollback.stat`, `trees.env`, `README.md`)
- final verification commands and results
        - native elevated PowerShell on BUILD_WIN (subagent): before the fix, 5 of 28 targeted tests failed (R3-F1.1–R3-F1.5); after it, 109/109 targeted tests passed (max 0.607 s); Windows `cargo clippy -p evidence-client --all-targets -- -D warnings` clean (R3-F1.1–R3-F1.8, R3-F1.10)
        - native `cargo nextest run -p rendezvous-daemon --lib -E 'test(/private_dir::/)'`: 10/10 (R3-F1.9)
        - `just test` in `evidence-client/` (macOS): 1,274 passed, 2 skipped, none at or above 5 s
        - `just lint` in `evidence-client/`: exit 0; `just check-tier-coverage evidence-client`: no stranded tests
        - `just cross-check evidence-client --os windows`: final run 1,180 passed, 2 skipped, none at or above 5 s; the earlier run's two load-sensitive identities are recorded above with their timings alone
        - deployment patch replay: all four routes reproduce `trees.env`
        - `ci-planner` and `repo-deps` were not rerun: this cycle changed no file in either area

### Review 4 record correction — 2026-11-26

The completion report conflated completion of the Windows ownership repair with clearance of the complete test gate. R3-F1 is verified fixed, but `/tmp/r3-xc-win.log` records `fixture_corpora::qualification_cases_and_their_stores_are_complete` at 5.806 s and `inbox::a_saved_ref_closed_after_creation_recovers_only_through_its_durable_disposition` at 5.368 s. Parsing all 1,180 PASS durations confirms these are the only two over-budget tests in that run. Their isolated measurements in `/tmp/r3-xc-win-slow.log` are 0.757 s and 2.251 s; the second package run in `/tmp/r3-xc-win2.log` records 2.945 s and 3.812 s. Those measurements are accurate, but there is no recorded independent heavy-job/load observation establishing the loaded-host exception for the first run; labeling the cases load-sensitive and rerunning the package does not alone clear the gate. This is review 4's R4-F1.

The isolated timing log also records `_expected_manifest` rejecting `-j` and `cross-check-manifest-exit: 1`. The tests did execute and their timings are valid; that command did not establish a successful expected-test/completion check. Independently verified through the shipped `_expected_manifest` recipe: the unchanged ci-planner control produces a 735-test manifest, while adding only `-j 1` or `--status-level fail` fails with the corresponding unexpected-argument error. Review 4's R4-F2 covers the shared argument handling and all captured native/archive routes. These corrections concern the verification summary, not the successful ownership repair or the measured test assertions.

## Implementation of Review Findings #4

> **started at:** 2026-11-26T08:16:44-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/review-4.md'
- this is iteration 4 of the review-to-implement cycle
- the review's `implemented` flag was confirmed `false` before repairs began
- the review lists no `human_in_the_loop` items and no blocked findings; both findings are repairable in this cycle
- recurrence: R4-F1 is a sibling of R1-F5 (L1 runtime-budget class); the minimum sweep scope is every measured test in evidence-client's recorded Windows package runs plus every consumer of the shared fixtures

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R4-F1 | Two recorded Windows L1 tests still exceed the runtime budget | pending | |
| R4-F1.1 | `fixture_corpora::qualification_cases_and_their_stores_are_complete` — full corpus integrity within L1 budget in Windows package run | pending | |
| R4-F1.2 | `inbox::a_saved_ref_closed_after_creation_recovers_only_through_its_durable_disposition` — all recovery assertions within budget | pending | |
| R4-F1.3 | `fixture_corpora::parity_manifest_names_exactly_the_files_on_disk` — preserve | pending | |
| R4-F1.4 | `inbox::a_saved_submission_rejected_before_creating_its_ref_retries_once_the_remote_accepts` — shared `Saved` setup; preserve | pending | |
| R4-F1.5 | `inbox::a_saved_push_with_no_remote_status_stays_refused_until_its_lifetime_is_known` — preserve | pending | |
| R4-F1.6 | `inbox::inbox_pending_replay_uses_exact_staged_bytes_and_refuses_replaced_members` — preserve | pending | |
| R4-F1.7 | Every other test in evidence-client's Windows package runs stays under 5 s | pending | |
| R4-F1.8 | Sweep-discovered: `differential::differential_main_tip_*` family (5.29–9.51 s in a Windows package run; 2.4–4.0 s alone) within budget with margin | pending | |
| R4-F1.9 | Sweep-discovered: `append::*` family (9 tests at 5.45–6.05 s in one Windows package run; 1–2 ms bodies) within budget | pending | |
| R4-F1.10 | Sweep-discovered: `replay::*` (2.4–3.8 s alone on macOS, flushed staging) | pending | |
| R4-F1.11 | Sweep-discovered: `release_comparison::comparison_refuses_a_stale_base` and `comparison_is_ordinary_unless_the_exact_app_account_authored_it` (4.81–5.80 s in Windows package runs; 5.21 s with only two modules) | pending | |
| R4-F1.12 | Sweep-discovered: `inbox_git::inbox_git_creation_is_create_only_and_fetch_leaves_tracking_refs_alone` (4.38–5.03 s in Windows package runs) | pending | |
| R4-F2 | Cross-check sends execution-only options to the test lister | pending | |
| R4-F2.1 | Shared `_expected_manifest`, native listing: omit execution-only options, keep selection args | pending | |
| R4-F2.2 | Shared `_expected_manifest`, archive listing: same, execution option retained for run | pending | |
| R4-F2.3 | Linux native/archive route generation | pending | |
| R4-F2.4 | macOS native/archive route generation | pending | |
| R4-F2.5 | Windows native/archive route generation | pending | |
| R4-F2.6 | WSL2 native/archive route generation | pending | |
| R4-F2.7 | Implicit build-flag fallback keeps `-j` on direct `nextest run`; no listing | pending | |
| R4-F2.8 | Failed listing still prevents qualification | pending | |
- starting the work on 'R4-F2 Cross-check sends execution-only options to the test lister' at 08:17:30
        - defect class: one argument list is forwarded unchanged to two nextest subcommands (`list` and `run`) whose accepted options differ, so options valid only for execution break the listing
        - delegated to a `rust-developer` subagent (foreground); its log items are recorded below when it returns
- starting the work on 'R4-F1 Two recorded Windows L1 tests still exceed the runtime budget' at 08:18:25
        - defect class: a single L1 test performs a large fixed batch of file reads or repeated real subprocess round trips serially, so ordinary package concurrency pushes it past the 5 s budget even though it is fast alone
        - run in parallel with the R4-F2 subagent (disjoint files: evidence-client tests vs. `just/devops.just` and `scripts/ci/`); delegated to a `rust-developer` subagent in the foreground
        - R4-F2 subagent results
                - fixed at the shared recipe boundary: new `_list_drop_run_flags` recipe in `just/devops.just`, applied by `_expected_manifest` to its listing (after `_archive_drop_build_flags` in archive mode); `_test` still receives the arguments unchanged; `scripts/cross-check.sh` needed no change
                - dropped set = `cargo nextest run --help` minus `cargo nextest list --help` on nextest 0.9.146: `-j`/`--test-threads`/`--jobs`, `-R`/`--rerun`, `--retries`, `--flaky-result`, `--max-fail`, `--debugger`, `--tracer`, `--no-tests`, `--stress-*`, `--failure-output`, `--success-output`, `--status-level`, `--final-status-level`, `--max-progress-running`, `--message-format*`, and the flags `--no-run`, `--fail-fast`/`--ff`, `--no-fail-fast`/`--nff`, `--no-capture`, `--no-output-indent`, `--hide-progress-bar`, `--no-input-handler`; separated, `=` and joined short forms handled; everything after `--` kept; list-accepted options (`--run-ignored`, `--partition`, `-E`, `--profile`, features, archive inputs) kept
                - reviewer's reproduction rerun (`just _expected_manifest L1 ci-planner`, `BISCUIT_CI_ENVIRONMENT=macos-latest`): control, `-j 1`, `--status-level fail`, and `-j1 --no-fail-fast --test-threads=1` each list the same 735 tests (identical `packages`) in about 1.5–1.6 s warm; `-j 1 --bogus-flag` still exits 1
                - new tests: `test_completion.ShippedListingProjectionTests` (5 tests: native separated/joined forms, a real `cargo nextest archive` listing, exact kept/dropped projection, still-failing unknown option); shown to fail on 3 tests with the projection replaced by a pass-through
                - new tests: `test_cross_check` `test_execution_options_reach_both_recipes__{linux,macos,windows}_{archive,native}` and `__wsl_archive`, guard `test_every_captured_leg_has_its_own_execution_option_test`, fallback `test_the_build_flag_fallback_keeps_execution_options_and_lists_nothing`
                - whole suites: `test_completion.py` 81 passed in 13.4 s; `test_cross_check.py` 129 passed in 166.9 s
                - sibling callers checked: `_package-ci.yml`, `_wsl-ci.yml`, `ci-local.just` `stage_public_listing` forward only planned test args (unaffected, benefit if they ever carry run options); `check-tier-coverage`, `consolidation.py`, `ci-build-archive.rs` build fixed list arguments (clean)
- work completed for 'R4-F2 Cross-check sends execution-only options to the test lister' at 09:27:30 (orchestrator reconciliation and gates still to follow)
        - R4-F1 subagent results
                - R4-F1.1 fixed: `qualification_cases_and_their_stores_are_complete` replaced by `qualification_manifest_lists_exactly_the_case_files` (walks only `cases/`), eight shard tests `qualification_case_references_resolve_shard_0`…`_7` (manifest index modulo 8, each keeping its own fixture-path literal), `qualification_graph_objects_resolve`, `qualification_snapshot_blobs_resolve`, and guard `every_qualification_case_belongs_to_exactly_one_shard` (reads the file's source: shards are exactly 0..8, each checks its own index, ≤ 200 cases each); `files_under` uses the entry's file type instead of a second `stat`; mutation checks (removed object/blob/graph, miswired shard) fail the right tests
                - R4-F1.2 fixed: four disposition tests — `a_saved_ref_closed_after_creation_is_refused_without_durable_recovery` (keeps the real push + `git update-ref -d` round trip and asserts the shared starting state), `…stays_refused_without_a_durable_disposition`, `a_saved_ref_closed_after_ingestion_is_stored_and_never_recreated`, `a_saved_ref_closed_after_refusal_is_recreated` (the last three start from `closed_saved_ref()`, the in-process state a push plus remote deletion leaves)
                - R4-F1.4 split for margin: replay half moved to `an_accepted_saved_submission_replays_against_its_identical_ref_without_pushing`
                - Windows package runs 2/3 (final code): slowest corpus test 2.25/1.36 s; slowest recovery test 3.07/2.51 s; R4-F1.4 3.37/2.72 s and 2.21/1.91 s; R4-F1.3 0.055/0.050 s; R4-F1.5 1.35/1.20 s; R4-F1.6 3.01/2.33 s
                - R4-F1.7 not clean: run 1 had 5 `differential::differential_main_tip_*` tests at 5.29–9.51 s; run 3 had 9 `append::*` tests at 5.45–6.05 s; run 2 had none ≥ 5 s (max 4.49 s)
                - `differential::*` scenarios are 2.4–4.0 s alone on Windows (time in `import_notes`, mostly repeated SHA-256 integrity hashing in product code); `append::*` bodies take 1–2 ms, and run 3's nine slow ones completed consecutively (125–133/1195), which points to a launch stall, not test work
                - added rows R4-F1.8 (differential family) and R4-F1.9 (append family) to the ledger and dispatched a follow-up subagent
- starting the work on 'R4-F1.8/R4-F1.9 sweep-discovered Windows runtime siblings' at 09:27:44
        - delegated to a new foreground `rust-developer` subagent with the previous subagent's findings
        - follow-up subagent results (R4-F1.8–R4-F1.10)
                - R4-F1.9 root cause: on `build-win`, Defender real-time protection holds any process whose command line contains `append:` (case-insensitive) for about 0.2 s, one at a time; nextest puts the test name on each process's command line, so every `append::` test queued behind the others (8 concurrent `append::xN` launches 1.37 s vs 0.12 s for `anchors::xN`; nonmatching `--exact append::<random>` 0.17–0.21 s vs 0.013 s for other prefixes); module renamed `append_protocol` with a module-doc note; Windows package-run max 6.05 s → 0.125/0.171 s; fact recorded in `.claude/skills/os/windows.md` and `SKILL.md`
                - R4-F1.8: `import_notes` redundancy removed without dropping any verification — `CollectionGroup::from_parsed` (no per-record re-parse/re-hash of the collection; macOS hashed 90 MB for 6.5 MB of unique data), `bundle_manifest` no longer hashes each member twice (staging still rehashes every member), `PendingStore::stage` no longer reads back the bundle it just renamed into place (another writer's bundle is still read back; publication rereads and re-verifies under its lock); Windows same-condition main-tip 5.06–5.28 s → 3.04–3.26 s, alone 2.09–3.41 s; macOS 0.91–1.11 s → 0.65–0.85 s
                - R4-F1.8 still open: in two Windows package runs, main-tip scenarios took 4.66–5.95 s and 4.83–5.53 s (rig CPU 89–100 %, processor queue 6–28 on 12 logical cores, from the package itself); the remaining cost is staging-file I/O under Defender, including 140 per-target acknowledgment temp files
                - R4-F1.10 fixed: `replay::*` used flushed `PendingStore::open`; they now use `open_unflushed` like `differential` (macOS 2.4–3.8 s → 0.11–0.45 s); staging durability is not what they test
                - new siblings R4-F1.11 and R4-F1.12 added to the ledger
                - orchestrator review of product diff (`contracts/cell_record.rs`, `recording.rs`, `pending.rs`): verification boundaries preserved (member digests are rechecked at staging; untrusted reads still verified)
- starting the work on 'R4-F1.8/R4-F1.11/R4-F1.12 remaining Windows runtime siblings' at 10:27:24
