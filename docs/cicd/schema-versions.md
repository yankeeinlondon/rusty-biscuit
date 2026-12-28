# CI schema versions

The version history of every versioned document the CI system writes or reads:
what each generation changed, why, and what happens to a document of an older
generation. It is the one changelog for these documents. Field contracts live
with their owners (listed below); this page records how they got there.

Specs are named by their `{date}-{name}` directory. Find them under `features/`
or `fixes/`, in whichever lifecycle directory holds them now.

## Current versions

| Document | Version | Owner (writer and validator) | Mirrors that must move with it |
|---|---|---|---|
| [Resolved plan](#resolved-plan) | 14 (reads 10 through 15; writes 15 only when the [activation decision](#attempt-proof-generations-and-their-rollout) is `active`, and 10 through 13 only when asked) | `evidence_client::contracts::RESOLVED_PLAN_SCHEMA_VERSION` (the default `ci-planner` writes), `REPORTING_PLAN_SCHEMA_VERSION` (read, and written on request; the compatibility document advertises it as `resolved-plan`), and their predecessors `PREDECESSOR_PLAN_SCHEMA_VERSION` and `PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION` | `scripts/ci/schema.py::RESOLVED_PLAN_SCHEMA_VERSION`, `REPORTING_PLAN_SCHEMA_VERSION`, their `PREDECESSOR_*` pair, and `MAINTENANCE_PLAN_SCHEMA_VERSIONS` (the Python validator, which `ci_planner_pin.py` also reads), `.github/ci/schemas/contract.json` (regenerated), `ci-rollup.rs::PLAN_SCHEMA_VERSION`, the `scripts/ci/fixtures/pre-push/plans/plan-*.json` fixtures; for the version read, `REPORTING_PLAN_SCHEMA_VERSION` in `ci-rollup.rs`, and `scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json`. `scripts/ci-push/documents.rs` takes both versions from `evidence_client::contracts`, and the archive-path guard mirrors none |
| [Validation receipt](#validation-receipt) | 2 (reads 1) | `schema.py::RECEIPT_SCHEMA_VERSION`, `LEGACY_RECEIPT_SCHEMA_VERSION` | — |
| [Run receipt](#run-receipt) (`ci-validation.json`) | 2 (version 1 is not read) | `scripts/ci/reuse_validation.py::RUN_RECEIPT_SCHEMA_VERSION` (writer and strict reader) | none: `evidence_client::reuse` still implements version 1, and no workflow calls it |
| [Observation collection](#observation-collection) | 3 | `schema.py::COLLECTION_SCHEMA_VERSION` | — (its cells are the version-2 receipt cell, so `RECEIPT_SCHEMA_VERSION` does not move) |
| [Coverage certification](#coverage-certification) | 2 (reads 1 as stored proof) | `schema.py::CERTIFICATION_SCHEMA_VERSION`, `HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS`, `COVERAGE_POLICY_VERSION` | `evidence_client::contracts::anchor_envelope::CERTIFICATION_SCHEMA_VERSION`; notes reader in `reuse_validation.py` |
| [Scope receipt](#scope-receipt) | 1 (retired: read only as history) | `schema.py::SCOPE_RECEIPT_SCHEMA_VERSION` | none: the Rust reader (`evidence_client::scope`) was removed with the transport |
| [Expected-test manifest](#expected-test-manifest) | 2 | `schema.py::EXPECTED_MANIFEST_SCHEMA_VERSION` | `ci-rollup.rs::EXPECTED_MANIFEST_SCHEMA_VERSION` stays **1** on purpose (see below) |
| [Completion record](#completion-record) | 1 | `schema.py::COMPLETION_RECORD_SCHEMA_VERSION` | `ci-rollup.rs::COMPLETION_RECORD_SCHEMA_VERSION` |
| [Result document](#result-document) (`ci-results.json`) | 5 | `ci-rollup.rs::RESULT_SCHEMA_VERSION` | — |
| [Coverage proof](#coverage-proof) (`coverage-proof.json`) | 1 | `ci-rollup.rs::COVERAGE_PROOF_SCHEMA_VERSION` | the readers' own checks: `scripts/ci/post_merge_report.py::PROOF_SCHEMA_VERSION` and `evidence_client::anchors::SliceProof` (`contracts::INTRODUCED`) |
| [Admission](#attempt-bound-run-documents) (`admission.json`) | 1 | `scripts/ci/post_merge_report.py::ADMISSION_SCHEMA_VERSION` | `evidence_client::run_records::Admission` (`contracts::INTRODUCED`); both read `scripts/ci/fixtures/run-records/admission-v1.json` |
| [Artifact binding](#attempt-bound-run-documents) (`binding.json`) | 1 | `scripts/ci/artifact_binding.py::BINDING_SCHEMA_VERSION` | `evidence_client::run_records::ArtifactBinding` (`contracts::INTRODUCED`); both read `evidence-client/tests/fixtures/run-records/binding-v1.json` |
| [Post-merge run record](#attempt-bound-run-documents) (`post-merge-record.json`) | 2 (reads 1) | `scripts/ci/post_merge_report.py::RECORD_SCHEMA_VERSION` (writer and strict reader) | `evidence_client::run_records::contracts::PostMergeRecord` (`contracts::INTRODUCED`); both read `scripts/ci/fixtures/run-records/post-merge-record-v1.json` and `post-merge-record-v2.json` |
| [Build classification](#attempt-bound-run-documents) (`build-classification.json`) | 1 | `ci-build-archive.rs::CLASSIFICATION_SCHEMA_VERSION` | `evidence_client::run_records::contracts::BuildClassification` (`contracts::INTRODUCED`), `post_merge_report.py` |
| [Run-record set and index](#attempt-bound-run-documents) (`manifest.json`, `started.json`, `ref.json`) | 1 | `evidence_client::run_records::contracts` | `contracts::INTRODUCED` |
| [Run-record receipt and ingestion source](#attempt-bound-run-documents) (`ci_run_record_receipt`, `source.json`) | 1 | `evidence_client::run_records::contracts` | `contracts::INTRODUCED` |
| [Certification outcome](#attempt-bound-run-documents) (`outcome.json`) | 1 | `evidence_client::anchors::OUTCOME_SCHEMA_VERSION` | — |
| [Failure-report state and proposal](#failure-report-documents) (`ci_failure_report_state`, `ci_failure_report_proposal`) | 1 | `evidence_client::failure_reports::{state, proposal}` | `contracts::INTRODUCED` |
| [Skip baseline](#skip-baseline) (`.github/ci/ci-baseline.toml`) | 3 | `ci-rollup.rs::BASELINE_SCHEMA_VERSION` | `ci_planner::tables::BASELINE_SCHEMA_VERSION`, the file's own `schema_version` |
| [Environment table](#environment-table) (`.github/ci/environments.json`) | 3 | `ci_planner::tables::ENVIRONMENTS_SCHEMA_VERSION` | `ci-rollup.rs::ENVIRONMENTS_SCHEMA_VERSION` |
| [Build archive documents](#build-archive-documents) | 3 (manifest); status, classification, verdict, sidecar 1 | `ci-build-archive.rs` | sidecar: `ci_planner::tables::SIDECAR_SCHEMA_VERSION` |
| [Build key and compiler-work documents](#build-key-and-compiler-work-documents) | 1 | `ci-build.rs` | none: the planner hashes keys in-process with the same `biscuit_hash::planned_build_key` |
| [Execution constraint record](#execution-constraint-record) | unversioned | `scripts/ci/constraints.py::validate_record` and `scripts/ci-push/documents.rs::parse_constraint_record` | each other: both read `scripts/ci/fixtures/pre-push/constraints/parity.json` and must give its every case the same outcome |
| [Cell record](#evidence-store-documents) | 2 (reads 1) | `evidence_client::contracts::CellRecord` | `contracts::INTRODUCED` |
| [Attempt proof](#evidence-store-documents) | 1 | `evidence_client::contracts::AttemptProof` (only inside a version-2 cell record) | `contracts::INTRODUCED` |
| [CI evidence advisory](../../evidence-client/docs/contracts.md#ci-evidence-advisory) (`ci-evidence-advisory`) | 1 | `evidence_client::qualification::advisory` (written by `evidence-client verify --advisory`) | the strict reader in `ci-rollup.rs`; both read `scripts/ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json` |
| [Candidate selection](../../ci-planner/docs/operations.md#search-a-change-yourself) (`candidate-selection.json`) | 1 | `ci_planner::selection::test_code::shipped::CANDIDATE_VERSION` (written by `ci-planner select --candidate-out`) | the strict reader in `ci-rollup-candidates.rs`; both sides' tests read `scripts/ci/fixtures/candidate-selection/` |
| [Reviewed misses](../../ci-planner/docs/operations.md#review-a-possible-miss) (`.github/ci/candidate-misses.toml`) | 1 | `ci-rollup-candidates.rs::LEDGER_SCHEMA_VERSION` | the file's own `schema_version` |
| [Command observation](#evidence-store-documents) | 1 | `evidence_client::contracts::CommandObservation` | `contracts::INTRODUCED` |
| [Cell index and main pointer](#evidence-store-documents) | 2 (reads 1) | `evidence_client::contracts::{CellIndex, MainPointer}` | `contracts::INTRODUCED` |
| [Attachment manifest](#evidence-store-documents) | 1 | `evidence_client::contracts::AttachmentManifest` | `contracts::INTRODUCED` |
| [Cutover state](#authority-and-cutover-documents) | 1 | `evidence_client::contracts::CutoverState` | `contracts::INTRODUCED` |
| Committed `cutover_state`, `cutover_reading`, and local `authority_cache` | 1 | `migration::read_authority` and `operator cutover` | `contracts::INTRODUCED` |
| [Public inbox submission](../../evidence-client/docs/inbox.md) | 2 (reads 1) | `evidence_client::inbox::InboxManifest` | `contracts::INTRODUCED` |
| [Hosted observation envelope](../../evidence-client/docs/hosted.md#envelope-versions) | 2 (reads 1; `hosted emit` writes 1 unless given `--envelope-version 2`) | `evidence_client::hosted` | `contracts::INTRODUCED` |
| Inbox ingestion and refusal | 1 | `evidence_client::provenance::{IngestionReceipt, RefusalReceipt}` | `contracts::INTRODUCED` |
| Hosted run audit | 1 | `evidence_client::hosted::record_audit` | — |
| [Sweep manifest and pointer](#evidence-store-documents) | manifest 3 (reads 2 and 1), pointer 2 (reads 1) | `evidence_client::contracts::{SweepManifest, SweepPointer}` | `contracts::INTRODUCED` |
| [Release manifest and authorization](#evidence-store-documents) | Manifest 2 (reads 1), authorization 1 | `evidence_client::contracts::{ReleaseManifest, ReleaseAuthorization}` | `contracts::INTRODUCED` |

`evidence_client::contracts::EXISTING` (`evidence-client/lib/src/contracts.rs`)
mirrors the resolved plan, receipt, collection, certification, scope receipt,
expected-test manifest, completion record, and result document versions
above. Its `generations` tests read the owners' constants and fail when a
bump leaves it behind, so a bump moves it too.

## Attempt-proof generations and their rollout

Six generations work together so that a complete passing run can carry proof
of where and how it ran: the plan states what the run report must cover, a
cell record carries one attempt proof per observation, the two transports
carry those proofs from a host or a hosted job to the store, and the run
report reads one advisory document. They are switched on together, never one
at a time.

| Document | Generation | Written by | Read by |
|---|---|---|---|
| Resolved plan | 15 | `ci-planner --plan-generation 15`, called by the CI scope and promotion jobs, the pre-push hook, `just cross-check`, `just ci-seed`, and release admission when the decision is `active` | `schema.py`, `completion.py`, `publish_gaps.py`, the evidence client, `ci-rollup`, `ci-push` (all also read 10, 11, and 12) |
| `cell_record` | 2 | `evidence-client capture finish --proof-writes attempt-proof` (the hook, a rig leg) and `hosted ingest` for a hosted group with proofs | the verifier, promotion, retention, and release readiness (all also read 1) |
| `attempt_proof` | 1 | the same writers, inside a version-2 cell record | the same readers |
| `inbox_submission` | 2 | the hook, a rig leg, and `inbox submit`, exactly when a staged record is a version-2 cell record | protected inbox ingestion and the verifier's open-inbox read (both also read 1) |
| `hosted_observation_envelope` | 2 | `hosted emit --envelope-version 2` in a producer job whose `evidence-proof` input is `attempt-proof` | `hosted ingest` (also reads 1) |
| `ci-evidence-advisory` | 1 | `evidence-client verify --advisory` in the CI scope job, for a reporting plan (version 15) under `r2` with credit allowed | `ci-rollup summarize --evidence-advisory`, for the run report only |

**One decision selects them.** `evidence-client activation` (or
`python3 scripts/ci/evidence_client.py activation`) decides from two inputs
read at the same canonical `main` commit: the evidence authority
(`notes`, `paused`, or `r2`) and the client pin
`.github/ci/evidence-client-pin.json`. While `main` commits no pin, the client
is built from its checkout and is `active` under `r2` when it supports the
generations below itself. With a pin, the decision is `active` only when the
authority is `r2` and the pin's compatibility document advertises
`resolved-plan` 15 under `existing` and `cell_record` 2, `attempt_proof` 1,
`inbox_submission` 2, and `hosted_observation_envelope` 2 under `introduced`,
each at exactly that version. Otherwise it is `legacy` (plan 14, version-1
records and envelopes), or `refused` when main's pin cannot be read or enables
generations this client lacks. The advisory has no switch of its own: it is
written only for a reporting plan. The full rule is in the
[cutover guide](../../evidence-client/docs/cutover.md#activate-the-attempt-proof-generations).

**Rollout order.** Readers ship first, then main's pin, then writers switch:

```mermaid
flowchart LR
    R["1. Readers: every reader accepts both plan generations, record 1 and 2, inbox and envelope 1 and 2"] --> P["2. Pin: main commits a client pin that advertises the new generations"]
    P --> W["3. Writers: the decision is active under r2, so planners, captures, and hosted jobs write the new generations"]
    W -. "rollback: pause the authority" .-> L["legacy writes; version-2 records stay readable"]
```

1. **Readers first.** Every reader listed above accepts both generations
   before any writer produces the new one, so a mixed deployment, where some
   hosts still write version 1, reads correctly.
2. **Then the pin.** A branch cannot activate anything by building a newer
   client: only canonical `main`'s pin counts, and a pin that does not
   advertise every required generation keeps the decision `legacy`.
3. **Then the writers.** Once main's authority is `r2` and its pin advertises
   the generations, every caller of the decision writes them. A client that
   does not advertise them itself is `refused`: it credits no evidence and
   writes nothing new, rather than writing a generation the pin has moved
   past. Current limitation: hosted producer jobs do not yet read the scope
   job's `evidence_writes` output, so under `refused` they still record
   version-1 evidence; only the pre-push hook and `just cross-check` withhold
   their writes.

A rollback pauses the authority, which makes the decision `legacy` again.
Records already written at version 2 stay readable, a merge never lowers a
generation, and a version-1-only writer refuses a version-2 record rather than
replacing it and dropping its proof.

Passing tests that exercise this path against fixtures (a fake pin, a fake
forge, an in-memory bucket) prove the code, not a deployment. Whether the new
generations are live is decided only by what canonical `main` commits; check
it with `python3 scripts/ci/evidence_client.py authority` and
`python3 scripts/ci/evidence_client.py activation`.

## Authority and cutover documents

Check the current table above when selecting a parser for an existing document.
The committed authority (`cutover_state` 1) is read strictly from the full
canonical `main` commit, and the reading (`cutover_reading` 1) binds the
repository, the authority's source, and its commit when known. An unavailable
reading pauses; a host's local cache supplies only the last validated reading,
and only during a transport outage. The R2 control object that used to hold
the authority is retired.

Keep collection 3, validation receipt 2 and its v1 read adapter, expected
listing 2, completion 1, and existing JUnit/command proof loaders. Compare new
public proof with the original fixtures and retain old observation IDs and
bytes. A modified payload requires a newly produced observation.

Before activation, the immutable setup receipt binds the canonical repository
and setup commit to the bucket, lifecycle policy, protected environment,
rulesets, and proven reader capabilities. Storage credentials and authority
are independent inputs. The protected inbox path records the verified
creation activity and current actor permission, then deletes only the
acknowledged ref lifetime under an exact-commit lease.

The admitted main head binds the canonical plan, the attempt artifact
inventory, and per-environment certification. Known failures remain visible
even when proof attachments are unavailable. Historical audit-only
recovery carries context without covered cells. A protected retirement
inventory binds the exact service resources and exclusive account token IDs
before any deletion. The bootstrap pin remains tied to the verified asset
release and compatibility document.

## Rules for changing a version

- **Bump on any change to a required field.** Making a field optional, or
  adding an optional field that no reader relies on yet, doesn't need a bump.
  The plan's version-1 amendments below show where that line falls.
- **Readers check the version before the field set.** A document from another
  generation is refused as `unknown-schema-version` (or `scope-schema` for a
  scope receipt). Otherwise a reader reports a missing field, which looks like
  a corrupt document when the real answer is version skew.
- **Two branches never share a number.** If two lines of work both claim the
  next version, the merge gives their union a new number of its own. Otherwise
  one number names two incompatible shapes. It has happened twice: version 4
  and version 7 of the plan.
- **A plan bump never moves the receipt version.** A new plan shape isn't a
  reason to invalidate a cell that was already validated. The retired scope
  receipt carries the plan's version inside it (`plan_schema_version`), so
  its validator refuses an older one as `scope-schema`. Nothing is ever
  upgraded in place.
- **Every mirror moves in the same change.** The mirrors are listed in the
  table above. Contract tests catch most drift
  (`the_plan_schema_version_matches_the_frozen_contract`,
  `plan_fields_match_the_frozen_contract`, `test_schema.py` against
  `contract.json`). When the environment table moved to 3 and
  `ci-rollup.rs` didn't, every area's coverage audit refused the shipped
  table for two runs.
- **Record the change here in the same commit.** Also regenerate
  `contract.json` with `python3 scripts/ci/schema.py`.

## Resolved plan

Version 8 adds an omitted `known-failure` cell that cites the verified
observation and its reason. The cell keeps its area audit and cannot certify
coverage. Hosted recovery and stored anchors retain access to historical plans.

Version 9 added three required arrays — the reporting view, its pre-reuse
requirement rows, and the selected fresh-output guards — and the package flag
`reporting_only`, written only on request beside the default 8.

Versions 10 and 11 are versions 8 and 9 without the `archive_guard` scan scope:
the archive-path guard always scans the full eligible tree, and whether it runs
is the `archive-path-guard` companion of an `ubuntu-latest` lint cell. Version
11 is the reporting partner of 10, as 9 was of 8. Every current reader accepts
both and refuses 7, 8, and 9 by version. A
version-10 plan that carries a reporting array is refused, and a version-11
plan missing one is refused. A version-10 plan's reporting and fresh-output
guard facts are unknown, never empty: a reader that needs the guard selection
from one selects the producer of every `schematic-gen` test cell instead.
Versions 7, 8, and 9 stay readable only as stored history.

Versions 12 and 13 are versions 10 and 11 plus the maintenance shapes: a
companion-only L1 cell or requirement row, a companion record's
`maintenance` attachment, `cargo_gap`, and a coverage anchor's
`component_coverage` and required-cell `components`. Versions 10 to 13 stay
readable and are written only on request (for example `--plan-generation 12`). A
plan of any generation before 12, historical ones included, that carries a
maintenance shape is refused by generation, naming the record that carries
it, for example `malformed-receipt: resolved plan version 10 cell
sniff/ubuntu-latest/L1 carries companions_only, which no version before 12
defines`.

Versions 14 and 15 are versions 12 and 13 plus the change-aware members. They
let a plan say not only what runs but what it left out because of what
changed:

| Member | What it says | Written today |
|---|---|---|
| package `input_exclusions`, `input_additions` | the files a cell's [gate-input identity](../../evidence-client/docs/input-identity.md#the-packages-code) leaves out of, and adds to, `input_paths` | yes |
| `filter_kind` and `selectors` on a filtered cell or requirement row | why it is filtered, and which tests of which test binary run; `test_filter` is the text built from them. Kind `test-input` is L1 on any environment; kind `test-code` is L1, L2, or browser on any environment | yes; `test-code` only for a pull request ([when only test code changed](test-inputs.md#when-only-test-code-changed)) |
| `selected_test_reads` on a package | the repository paths its selected L1 tests name, so that their pass counts on another commit only while those are unchanged; absent when no L1 cell runs selected tests or the planner cannot say | yes |
| `input_paths` in a package's `dependent_seam` | the directories of the unchanged dependents its check compiles, so that the check's own pass counts on another commit | yes |
| top-level `reductions` | which ordinary cells were narrowed or left out, and why | yes, empty when nothing was |
| lint cell `clippy_evidence` | passing evidence from the cell's own environment already covers Clippy, and only the cell's companions run | yes |

`clippy_evidence` sits on an executing lint cell, on any environment, that still
has companion suites to run. For example, a package already linted on a Linux
machine whose archive guard must still run:

```json
{"package": "sniff", "environment": "ubuntu-latest", "gate": "lint",
 "execution": "execute", "companions_only": true,
 "clippy_evidence": {"package": "sniff", "environment": "ubuntu-latest", "gate": "lint",
                     "outcome": "pass"}}
```

The evidence names the cell it sits on: one system's lint never stands for
another's.

The planner writes 14 by default and 15 when the activation decision is
`active`. Every earlier generation refuses these members, naming the record:
`malformed-receipt: resolved plan version 12: package beta carries
input_exclusions, which no version before 14 defines`.

A hosted run asks its planner which generations it can write before it asks for
one (`scripts/ci/plan-generation.sh`). A pinned planner older than 14 is asked
for 12 or 13 instead, whose plans select the same work.

The document that describes everything one run will do. Field contract:
[`.github/ci/schemas/README.md`](../../.github/ci/schemas/README.md#resolved-plan).

| Version | Change | Source |
|---|---|---|
| 1 | First frozen contract. Amended twice without a bump, because no consumer had read the document yet: `source_packages` and `reverse_dependencies` (AC1 is stated over the difference between *changed* and *selected*, and the seam report needs the dependent names), then the optional `input_paths` and `evidence_rejections`. | `2026-09-11-cicd-cleanup` |
| 2 | The plan becomes self-sufficient for what CI does with a carried scope receipt: applying verified evidence and re-projecting `scope.json` without selecting again. Adds the plan-level `environments` table, per-package `l1_include_slow` and (non-gating) `exclusion`, and per-cell `reusable`. | `2026-09-11-cicd-cleanup` |
| 3 | Two branches, two incompatible shapes: build records (plan-level `builds[]`, per-cell `build`) on one, and the required `change_inventory` on the other. | `2026-09-12-single-os-compile` and the change-inventory work |
| 4 | The union of both version-3 shapes. Either version-3 document is refused by version. | — |
| 5 | On `main`: the required `archive_guard` scan scope and `change_inventory.deleted`. The planner is the only component that knows which files an event put in scope, so the guard reads its scope from the plan instead of choosing between an empty scan and a full one. | `2026-09-19-less-brittle` |
| 5, 6 (unreleased) | On the direct-cell-execution branch: one dispatch row per executing cell, so every execution input has to come from the plan. Adds `skip_policy`, area `execution_path`, per-cell `profile` and `requires_node` (5), then an executing L2 cell's `backends` (6). Never reached `main` under these numbers. | `2026-09-19-direct-cell-execution` |
| 7 | The union of `main`'s 5 and the branch's 6. The optional per-cell `companions_only` (a lint cell whose required work is its companions) arrives with it; versions 12 and 13 later extend it to L1. | both of the above |
| 7 (amended) | The optional per-cell `test_filter`: an L1 cell narrowed to the tests that read a changed file. No bump, because absence means exactly what every version-7 plan already meant — the whole tier — and a plan is only ever read by the code at the head it was resolved for, so no reader meets the field without understanding it. | `2026-09-22-test-input-blind-spot` |
| 7 (amended) | The optional package `unimplemented: {reason, tests_found}`, and a selected gating package may now carry an empty gate list without an exclusion when the plan schedules no environment or the package is `unimplemented` with no tests. No bump: absence means what it always did, and only the same head's code reads the plan. | `2026-10-08-windows-to-nightly` |
| 7 (amended) | The optional `release_scope` (`packages`, `ineligible_packages`, `environments_without_cells`), present only on a release-readiness plan (`ci-planner select --release-packages-file`); such a plan's `change_inventory` reports no diff. No bump: absence means an ordinary plan, every other plan is byte-identical, and `validate_resolved_plan` checks the field against the plan it rides in. | — |
| 8 | An omitted `known-failure` cell, as described above. | — |
| 9 | The required `reporting_environments`, `reporting_requirements`, and `fresh_output_guards`, and the package `reporting_only`. A bump rather than an amendment, because absence has to mean "unknown" and an amended version-8 plan could not say that. Readers were taught it before any writer, so that switching the planner strands no pinned reader. The planner writes it only under `--plan-generation 9`, which callers pass only when the activation decision is `active`. The strict readers that check the generation and the arrays' presence before reading on: `validate_resolved_plan` and `plan_generation_problem` (used by `completion.py` and `publish_gaps.py`), the evidence client's plan and scope-receipt readers, `ci-rollup`'s `--plan` loader, `ci-push`'s plan reader, and the archive-path guard. | — |
| 9 (amended) | The optional top-level `rust_toolchain`: the committed `rust-toolchain.toml` channel the plan was resolved with, which the evidence client compares every attempt proof's compiler with (`execution-toolchain`). Only the version-9 planner writes it, so a version-8 plan's bytes are unchanged and its attempts are not compared with a toolchain; a version-9 plan without it refuses every proof-bearing pass. No bump: version 9 is written only when the activation decision is `active`, and the closed field list (`schema.py::RESOLVED_PLAN_FIELDS`, mirrored by `evidence_client::scope`) and `.github/ci/schemas/contract.json` moved with it. | — |
| 10 | Version 8 without the required `archive_guard` scan scope. The guard scans the full eligible tree on every run, so the planner decides only whether it runs, and that decision is already the lint cell's `archive-path-guard` companion; the scanner's Rust reader of the plan (`test_toolkit::archive_guard`) and its version mirror are gone, and the hand-authored `archive_guard_cases.json` corpus with them. `change_inventory.deleted` is retained: it belongs to the declared change inventory, not to scan scope. The default writer generation. Both writer generations moved together, because each carried the field. Versions 7, 8, and 9 are read only as history (`validate_resolved_plan(..., historical=True)` and the evidence client's historical readers), each still carrying `archive_guard`, which is required there and never interpreted; every current reader refuses them by version, before the field set. A scope receipt carrying 8 or 9 misses once as `scope-schema`. | `2026-10-06-archive-guard-full-tree` |
| 11 | Version 9 without `archive_guard`, for the same reason: the reporting arrays, `reporting_only`, and the optional `rust_toolchain` are unchanged, and historical 9 keeps their meaning. Written only under `--plan-generation 11`, which callers pass only when the activation decision is `active`; main's client pin must advertise `resolved-plan` 11 for the decision to be `active`. | `2026-10-06-archive-guard-full-tree` |
| 10/11 (amended) | The optional per-cell `blocking_evidence: {kind, reason, references}`, the evidence verifier's typed disposition applied by the planner's `--blocking-evidence FILE` on a carried plan. Kind `failure` makes the cell an omitted `known-failure` with that disposition in place of the `evidence` locator (`failure_reason` equals its `reason`); kind `conflict` rides on a cell that still executes, as context. `references` is a nonempty, unique list of `{identifier, source}`. No bump: absence means exactly what every version-10 and -11 cell already meant, the Rust plan readers (`ci-rollup`, the evidence client) keep cell fields open, and `schema.py::CELL_FIELDS` and `.github/ci/schemas/contract.json` moved with the field. Historical 7, 8, and 9 refuse it. | — |
| 10/11 (amended again) | Two optional members of each `coverage_anchors` row, so certification can verify an inherited cell: `source.certification_sha256` and `source.plan_sha256` (both or neither; `null` when the source kind is `none` or `nightly-legacy`, otherwise 64 lowercase hex), the exact certification and stored plan of the anchor the row was planned from; and `inherited_probe` `{packages, cells, builds}`, the would-be inherited candidates filtered to the row's final `inherited_cells` and the packages and builds they reference, which the certifier re-evaluates against durable evidence. The current planner always writes both (a full row has `null` digests and an empty probe). No bump: absence keeps today's meaning for every reader but the certifier, which blocks the inherited cells of a row that lacks them, so an older plan loads and its environments simply do not advance until a newer plan supplies them. Certification version 1 leaves both out of `anchors_used` (`schema.certification_anchor`). | — |
| 10/11 (amended for releases) | The optional top-level `release_comparison` `{head, outcome, reason, applied_environments, pr?, base?, verdict?, path?}`, present only when the planner was given a release comparison (`ci-planner select --release-comparison FILE --release-guard GUARD`) that is not an ordinary change. `outcome` is `conforming` (reason `verified`), `rejected` (`guard-rejected`, `package-selection`, or `changelog-input`, which alone carries `path`, the changelog compiled code embeds or a test reads), or `unavailable` (the forge comparison's `record-missing`, `record-invalid`, `association-mismatch`, `stale-base`, or `tree-mismatch`, or the planner's `comparison-unavailable`). `conforming` and `rejected` carry `pr`, `base` (the tested commit H), and `verdict`, the `release-guard check` result with its packages sorted by name, its paths sorted, and its violations sorted; `unavailable` carries no verdict and omits `pr` when the comparison never identified one. `head` equals the plan's head, and `applied_environments` (sorted, all in the plan's table) names the environments whose selection read only the range before H, so it is non-empty only on `conforming`. The plan's `change_inventory` still reports the event's actual diff. A present `null` is invalid. A scope receipt whose plan carries the field is refused as `scope-malformed`, because only the trusted planner may project it; the `--apply-to` overlay keeps it unchanged. No bump: absence means an ordinary plan, every other plan is byte-identical, and `validate_resolved_plan` checks the field against the plan it rides in; `schema.py::RESOLVED_PLAN_FIELDS`, `RELEASE_COMPARISON_FIELDS`, `RELEASE_COMPARISON_REASONS`, and the `release_verdict` tables in `.github/ci/schemas/contract.json` moved with it. | — |
| 12 | Version 10 plus the maintenance shapes. On an L1 cell, `companions_only: true` means the cell's required work is its companions and not the package's Cargo tests, so the cell carries no build, profile, filter, or target kinds; `cargo_gap` beside it is the governed Cargo capability gap its package's Cargo tests stand under on that environment. A companion record's `maintenance` (exactly `{cases, inputs}`) attaches a registered maintenance suite, whose result is bound to the listed inputs and must report exactly the listed cases: `inputs` are sorted, canonical repository paths (at least one), and `cases` are sorted, unique lowercase IDs, none on a lint cell and at least one on L1. `cargo_gap` is a governed, unexpired gap; it rides only on a companion-only L1 cell, executing or not, and never beside `gap`. A coverage anchor's required cell may carry `components` (component name to coverage digest, whose identity is the cell's `contract`), and the row a `component_coverage` list stating which components this plan's own cell runs and which its anchor proves. A bump rather than an amendment, because a reader that does not know these shapes would treat a companion-only L1 as a Cargo cell, or a component-bearing anchor as a whole-cell proof. The default writer generation until 14; every reader was taught it with the writer. Every generation before it, historical ones included, refuses each shape by generation (`schema._maintenance_generation_problems`, `evidence_client::plan_contract::maintenance::generation_problems`); a companion-only lint cell is as old as version 7 and is not one. | — |
| 13 | Version 11 plus the same maintenance shapes, with the requirement rows' `coverage` carrying `companions_only` and `cargo_gap` like their cells (a companion-only row's `mode` is `native` and it carries no `profile`). Written when the activation decision was `active`, until 15 replaced it. | — |
| 14 | Version 12 plus the change-aware members in the table above, and the default writer generation. `test_filter` is now derived text: a filtered cell must carry `selectors`, a validator rebuilds the filter from them, and a filter over 16,384 bytes is refused, because Windows limits a whole command line to 32,767 characters. `reductions` is required, so an absent list can never be read as "nothing was reduced". A bump rather than an amendment, because an older reader would miss that a package was narrowed. The Python and Rust validators give the same message for each case of `scripts/ci/fixtures/resolved-plan/refined-plan-cases.json`. | — |
| 14/15 (amended for lint evidence) | The optional cell `clippy_evidence` described above. In version 15 the requirement row keeps what the cell required before reuse, so a cell with `clippy_evidence` may have shed target kinds, become companion-only, and dropped companions the row still lists; a companion the row does not list is refused. No bump: absence means what it always did, no writer has written either, and the validators moved together. | — |
| 14/15 (amended) | A `test-code` filter may ride on an L1, L2, or browser cell or requirement row, on any environment; `test-input` stays L1. No bump: no writer had written `test-code`, and the validators, recipes, completion check, and evidence readers that meet it moved together. | — |
| 14/15 (amended for one list on every system) | Lint, check, and `test-input` cells are planned on every environment that can host them, and each is proved only by a run on its own environment. `clippy_evidence` may sit on an executing companion-only lint cell of any environment. No bump: versions 14 and 15 had not reached `main`. | `2026-12-26-test-once` |
| 15 | Version 13 plus the same members, with `filter_kind` and `selectors` in the requirement rows' `coverage` like their cells. Written only under `--plan-generation 15`, which callers pass only when the activation decision is `active`; main's client pin must advertise `resolved-plan` 15 for the decision to be `active`. | — |

The scope receipt validator refuses a receipt from any earlier generation as `scope-schema`.

## Validation receipt

What the pre-push hook (and `scripts/cross-check.sh`) proved on one host, stored
under `refs/notes/ci-local/<environment>` and read by
`scripts/ci/local_evidence.py`.

| Version | Change | Source |
|---|---|---|
| 1 | Whole-environment receipt: exact-tree only, pass only, with no per-cell measurements and no gate-input equivalence. Still read, never written, never upgraded in place. Its missing measurements render as `not recorded (v1 receipt)`. | `2026-09-11-cicd-cleanup` |
| 2 | Keyed per `{package, environment, gate}`. `strict` and `warn` publish a complete run whether it passed or failed; only passing cells qualify for reuse. Live since 2026-09-12. | `2026-09-11-cicd-cleanup` |
| 2 (amended) | The optional per-cell `test_filter`: the narrowing a test-input run applied. Such a cell satisfies only the plan cell with the same filter, on the exact tree, from any host (`docs/cicd/test-inputs.md`). No bump: a reader that predates it would see an ordinary L1 cell on the host's environment, and the only such reader is the same head's code. | `2026-09-22-test-input-blind-spot` |
| 2 (amended again) | The optional per-cell `cargo_reports`, a non-empty list of JUnit report paths other than `report`, written only for a mixed maintenance cell (nextest plus maintenance cases), whose `report` names its case results. The adapter cites each path before `report` and leaves the field out of the observation's `cell`, so an observation keeps the hosted mixed shape and the collection version does not move. No bump: every other receipt is byte-identical, a receipt is adapted by the same head's code that wrote it, and a reader that predates the field refuses such a receipt as malformed, so its cell executes. `validate_receipt` (Rust, `schema.py`, and `tools/evidence-store`), the three adapters, and `schemas/ci-evidence.yaml` moved together. | — |

Every plan bump since has left this at 2 on purpose.

## Run receipt

What a successful pull-request run tested, so the push that merges it can leave
Linux out while the evidence authority is `notes`. It is a workflow artifact
named `ci-validation-v<version>-<tree>-<base>-<head>`, unrelated to the
validation receipt above. How a push uses it is in
[When a merge skips Linux](../topics/ci-cd.md#when-a-merge-skips-linux).

| Version | Change | Source |
|---|---|---|
| 1 | The artifact's name was the whole receipt: tested tree, integration base, and head. Its file repeated the name and nothing read it. | — |
| 2 | Adds a document, `ci-validation.json`, holding exactly `schema_version`, `tree`, `base`, `head`, `run_id`, `attempt`, and `digest` (the SHA-256 of the canonical document without `digest`). The push downloads the document and refuses it when any field, the digest, the run, or the attempt does not match. Version 1 has no document to check, so it no longer lets a push leave Linux out; such a push runs Linux in full. | — |

## Observation collection

What a note under `refs/notes/ci-local/<environment>` carries from version 3 on:
one commit's **observations**, each one run of one cell by one producer. A note
used to hold a single receipt, so a second package, a retry, or a second host at
the same head overwrote the first; a collection is unioned instead. The format
and the publication rules are in the
[evidence documentation](../../.github/ci/schemas/README.md#observation-collection).

| Version | Change | Source |
|---|---|---|
| 3 | Introduced. Version-1 and -2 notes stay readable as one observation per cell and are never upgraded in place; an older reader that meets a version-3 note fails safe (the cells execute). The observation's `cell` is the unchanged version-2 receipt cell, which is why `RECEIPT_SCHEMA_VERSION` stays at 2. | `2026-10-08-windows-to-nightly` |
| 4 | Version 3 plus the required `commands`: the lint and check runs recorded at the same commit, each with its proof and the bytes they cite. A note only: R2, the inbox, and hosted runs stay at version 3, and a note without a command record stays at version 3 too. The bound is 1 MiB, because a record carries its bytes; the version-3 collection inside keeps 256 KiB. A bump rather than an amendment, because a reader of 3 refuses an unknown field. Validated by `schema.validate_command_collection` and `contracts::parse_note_collection`. The pre-push hook writes one when it recorded a lint. | — |

The Python readers now check the version **before** the field set and accept only
an exact integer, as the rules above always required: a boolean `true` or the
float `2.0` is no longer version 1 or 2, and a duplicate key, `NaN`,
`Infinity`, or trailing content is refused while loading rather than parsed
last-wins.

## Coverage certification

What protected ingestion builds per environment for one attempt of a scoped
`main` request (a push or a main re-check) so a later request can use it as
that environment's comparison anchor: an artifact named by environment, head,
and the identity of the environment's scheduling policy, holding the cells the
environment is proven for and the audit counts that justify `certified`. The
retired scheduled nightly wrote the first ones, which stay readable with event
`schedule`. The resolved plan stays at its version: its `coverage_anchors` is
optional and present only on a plan that anchors environments, so no other
plan changes by a byte. The format and the
anchor reasons are in the
[evidence documentation](../../.github/ci/schemas/README.md#coverage-certification-and-anchors).

| Version | Change | Source |
|---|---|---|
| 1 | Introduced. `COVERAGE_POLICY_VERSION` (1) is the certification contract's own policy version; a certification below it earns no credit. | `2026-10-08-windows-to-nightly` |
| 1 (amended) | Each `covered_cells` entry gains a required `contract`, the cell's coverage contract digest, so a later nightly inherits a cell only while what it must prove is unchanged; `anchors_used` entries omit the plan's new `required_cells`. The plan's optional `coverage_anchors` entries gain `required_cells`, and the planner's anchor input carries the contracts on `covered_cells`. No bump, because no certification had been published yet: the document had no reader outside the change that defined it. A document of the earlier shape is refused as malformed, which costs one full-scope nightly for that environment. | `2026-10-08-windows-to-nightly` |
| 1 (amended again) | `anchors_used` entries, like the plan's optional `coverage_anchors` entries, gain a required `reopened_cells`: the cells the anchor covers that the plan selects anyway because published evidence (a later qualifying failure, or results nothing orders) requires them to execute. A reopened cell is a plan cell and never also inherited, and the writer refuses an anchor that both inherits and reopens one cell. No bump, for the same reason: still nothing published. | `2026-10-08-windows-to-nightly` |
| 1 (unchanged by per-attempt certification) | A certification is now decided from what one attempt observed, environment by environment, instead of from the final gate: `certified` means every requirement of that environment was met, and `audits` counts the area slices it needed and those that were valid. Its `event` may also be `workflow_dispatch` (a re-check). The field set is unchanged: `anchors_used` keeps the version-1 entry shape by leaving out the plan's newer `inherited_probe` and source digests, and `advance_anchor` reproduces a certification with the same projection, so stored anchors and frozen fixtures keep their bytes. | — |
| 2 | A `covered_cells` entry may carry `components`: the per-component coverage digests of a cell that carries a maintenance attachment, so a later plan can inherit one component (the ordinary Cargo work, or the maintenance cases) while the other is re-run. A cell's aggregate `contract` is the identity of its components. The certifier requires every component to be selected and executed or reused, or inherited from the bound prior anchor, and refuses full certification when one is missing. Version 1 is still read as stored proof (`HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS`), and its entries are whole-cell contracts; a version-1 entry whose digest equals today's ordinary component proves that component alone. Only version 2 admits `components`. `anchors_used` entries also leave out the plan's `component_coverage`. `COVERAGE_POLICY_VERSION` stays 1, and certification artifacts are named `ci-coverage-v2-*`. | — |

## Scope receipt

What the planner selected for one exact `{base, head, tree}`. The hook used to
publish it under `refs/notes/ci-local/scope`, and CI adopted it as the plan on
an exact match.

It is **retired as a transport**: the hook no longer writes it, and no workflow
fetches or adopts it (CI's notes fetch excludes the ref). A selection is now
shared through the evidence store's planning-context lookup (`ci_planning_context`,
`plan_context`; see [Evidence store documents](#evidence-store-documents)).
The evidence client's reader and its `scope record|verify` commands were
removed with the transport; `schema.py` keeps the format's validator so an
existing note can still be read as history.

| Version | Change | Source |
|---|---|---|
| 1 | Introduced. It carries the plan it selected, plus that plan's version as `plan_schema_version`, and that inner version is what makes it miss after a plan bump. Keys the plan has since retired (`matrix`, `area_matrix`) are ignored rather than refused, because the check requires keys and ignores extras. | `2026-09-10-local-affected-scope` |
| 1 (amended) | A receipt may carry a version-8 or -9 plan, and `plan_schema_version` must equal the carried plan's `schema_version`. A reader that needs the reporting facts misses a version-8 receipt as `scope-schema` and plans again from the exact tree; dispatch readers replay either generation. | — |
| 1 (amended again) | The carried plan is version 10 or 11. A receipt carrying 8 or 9 misses as `scope-schema`, checked before anything else, and CI resolves one fresh plan; no receipt is rewritten in place. A reader that needs the reporting facts misses a version-10 receipt the same way. Validation-receipt versions do not move. | `2026-10-06-archive-guard-full-tree` |
| 1 (retired) | No longer written or adopted: the Rust planner's shared selection replaces it. The version does not move, and existing notes stay readable. | — |

## Expected-test manifest

A producer's listing of the tests its tier selects, written by
`just _expected_manifest` on the execution target.

| Version | Change | Source |
|---|---|---|
| 1 | The identities a tier selected. It can't tell a test that was never compiled for this target from one that stopped running. | — |
| 2 | Records `ignored` and `excluded` identities separately, plus the listing's provenance: environment, tier, target triple, resolved nextest version, archive mode, and the selection applied. | `2026-09-19-direct-cell-execution` |

`ci-rollup` deliberately reads version 1 only, and only for **legacy cells**
(reused, gap, or rolled up without a plan). It refuses a version-2 manifest and
names `scripts/ci/completion.py` as its reader: comparing a second time would
recompute what the completion contract already settled.

## Completion record

A producer's claim that it ran what the plan scheduled. `scripts/ci/completion.py`
writes it only after validation succeeds, and each area's coverage audit reads
it.

| Version | Change | Source |
|---|---|---|
| 1 | Introduced. It exists only after validation passes, so a missing record and a `complete: false` record mean the same thing. It binds the plan's head, the cell, its build, and the run. | `2026-09-19-direct-cell-execution` |

## Result document

`ci-results.json`, written by `ci-rollup rollup`. Each area uploads one slice
(`ci-results-<area>`).

| Version | Change |
|---|---|
| 1 | Keyed by area. |
| 2 | Every identity keyed by package. |
| 3 | The area-owned result model: each cell carries its derived `area`, its `origin`, the evidence behind a reused result, its measured duration, and its target coverage. The document carries the accepted evidence the run was scheduled against. |
| 4 | `counts` becomes an optional measurement alongside `duration_s`. An unmeasured cell omits it instead of reporting a zero, which would read as a suite that found nothing. |
| 5 | Each executing cell carries its `completion`. The meaning of an executing cell's skip set changes: it is only what that cell's reports observed, because the producer already compared them with the expected listing. |

A reader refuses a document from another generation before interpreting any
cell.

## Coverage proof

`coverage-proof.json`, written by `ci-rollup rollup` beside its `--out` result
document, before the area's verdict runs. It projects that verdict onto each
plan cell of the slice so a certifier never infers proof from a green job.
Field contract and vocabulary:
[`.github/ci/schemas/README.md`](../../.github/ci/schemas/README.md#coverage-proof).

| Version | Change |
|---|---|
| 1 | `kind: ci_slice_proof`; one `{package, environment, gate, disposition, findings}` per plan cell, sorted by key, and `global_findings` for the blocking findings no cell owns. The result document stays at 5. |

## Attempt-bound run documents

The documents that tie one attempt of a scoped `main` request (a push or a
main re-check) to what it tested and observed. Each names itself with
`kind` and `schema_version`, and every reader checks both before any other
field, refuses unknown fields and duplicate keys, and treats `null` as
distinct from absent. Who writes and reads each, and what their fields
mean: [`.github/ci/schemas/README.md`](../../.github/ci/schemas/README.md#attempt-bound-run-documents).

| Document | Version | Change |
|---|---|---|
| `ci_admission` (`admission.json` in `ci-admission-<attempt>`) | 1 | Introduced. The admitted head an attempt tests, with the triggering head, event, mode, run, attempt, and admission time. Written before any evidence is read, so every admitted attempt leaves one. |
| `ci_artifact_binding` (`binding.json`) | 1 | Introduced. Which run, source attempt, admitted head, plan digest, area, and producer job an artifact's members belong to, with each member's SHA-256, so a rerun can tell a retained job's output from a stale one. The status documents beside it keep their versions and member names. |
| `ci_post_merge_record` (`post-merge-record.json` in `ci-post-merge-record-<attempt>`) | 1 | Introduced. What one attempt observed: admission and run facts, the plan digest or why there is none, per-environment coverage, per-cell disposition, provenance, and failure class, builds, and latency. Advisory; it predicts no durable write. |
| `ci_post_merge_record` | 2 | Each build row adds `job_id` (the exact producer job, or `null`), a classified `outcome` (`built`, `compatible-reuse`, `compile-failed`, `infrastructure`, `unavailable`), `completed_stages` (in producer order: `preflight`, `setup`, `compile`, `archive`, `manifest`, `upload`), `archive` (the manifest's realized digest and the archive's BLAKE3, exactly for `built` and `compatible-reuse`), and `diagnostic` (`failure_class`, `compiler_code`, bounded sanitized `text`, required for `compile-failed` and `infrastructure`). The v1 fields and `affected_cells` are unchanged. A version-1 row is still read, and proves an interrupted build at most: its `compile` stage labeled every producer error. |
| `ci_build_classification` (`build-classification.json` beside `build-status.json`) | 1 | Introduced. A producer's own account of one planned build: identity, `outcome` (`built`, `compile-failed`, `infrastructure`), the failed `stage` (`null` when built), `completed_stages`, `archive`, and `diagnostic`. A compile failure needs a structured compiler or linker message; a build stage that ended without one is `infrastructure` with class `build-interrupted`. The build status keeps version 1. |
| `ci_run_record_manifest` (`rb/runs/<run>/<attempt>/manifest.json`) | 1 | Introduced. The finished set of one admitted attempt: repository, run, attempt, heads, event and mode, each stored member's SHA-256, size, and version, and the stored plan's digest or the record's `plan_unavailable_reason`. |
| `ci_run_record_start` and `ci_run_record_ref` (`rb/runs/by-head/<head>/<run>/<attempt>/{started,ref}.json`) | 1 | Introduced. The admitted-commit index: the start marker binds repository ID, admitted head, run, attempt, and the admission's SHA-256 and is written before any record; the reference adds the manifest's SHA-256 and is written last, over a finished set. |
| `ci_run_record_receipt` | 1 | Introduced. What one ingestion stored for one attempt: `complete`, `incomplete`, `not-admitted`, or `refused`, and each member's state (`stored`, `missing`, `invalid`, `unavailable`, or, for a pre-planning failure's plan, `absent`) with a digest or a reason. Kept as an artifact, never stored in R2. |
| `ci_ingestion_source` (`source.json` in `ci-ingestion-source-<attempt>`) | 1 | Introduced. Which CI attempt one ingestion run read: both runs' identities, the actual event, the scoped mode with how it was proved (or `unknown`), the admission state and admitted head, the `ingest` and `certify` job outcomes, and the receipt it cites. |
| `anchor_certification_outcome` (`outcome.json`) | 1 | Introduced. One certification run's result: whether the attempt is a validated scoped request, and each environment's outcome, reasons, and covered and blocked cells. |

## Failure-report documents

The documents the Windows and WSL2 failure reporter writes. Each names
itself with `kind` and `schema_version`; the reader checks both before any
other field, refuses unknown fields and duplicate keys, and treats `null` as
distinct from absent. What they mean and how delivery uses them:
[`evidence-client/docs/failure-reports.md`](../../evidence-client/docs/failure-reports.md);
which versions the reporter workflow accepts and how a pinned client is
gated: [Windows and WSL2 failure reports](os-failure-reports.md#supported-versions).

| Document | Version | Change |
|---|---|---|
| `ci_failure_report_state` (`windows-latest.json`, `wsl2-ubuntu.json` on `ci/report-state`) | 1 | Introduced. One environment's delivery state: the current or last episode (date, suffix, branch, spec path, base, signed genesis commit, pull request, draft body digest, comment, sticky handoff, how it ended), suppression by a closed pull request, a pending or consumed resume, the bounded finding history, the last evaluated head with its plan and policy digests, boundary, and consulted versions, the pending delivery stage (`reserved`, `spec-verified`, `draft-verified`, `comment-verified`) with its intended history and content digests, and what the last completed delivery published. Written only by the reporting App's signed expected-head commits, canonical JSON with a trailing newline. |
| `ci_failure_report_proposal` (`proposal.json` in `os-failure-report-<attempt>`) | 1 | Introduced. What a trusted evaluation proposes to publish: repository and ID, the trigger (event, mode, waking ingestion, resume target), the evaluator run, the evaluated head, one entry per environment (verdict, which is `incomplete` when that environment's coverage was not read completely; the count of active findings the evaluation established; the generated spec template, the comment without its preview link, the finding history, plan and policy digests, boundary), the read set, and the preview artifact. |
| `ci_failure_report_state`, `ci_failure_report_proposal` | 1 (amended) | Each finding-history record gains a required, nullable `duration`: `null` for a finding that was never timed, otherwise `{seconds, outcome, threshold: {seconds, config_blob, commit}, reclassified}` with finite, non-negative seconds, outcome `passed` or `failed`, and `reclassified` a text or `null`. A later evaluation reads the stored threshold to explain a reclassification after the earlier report's bytes are gone. No bump, because neither document had been published: no reporter had written state or a proposal outside the change that defined them, and the reporter workflow gates on version 1. A document of the earlier shape is refused as malformed (`missing-field` at `…/duration`). |
| `ci_failure_report_state`, `ci_failure_report_proposal` | 1 (amended again) | Each finding-history record's `sources` entries become typed objects: `{kind: "cell-index", key}` for a `main/` cell index, or `{kind: "run-record", key, head}` for a build's `rb/runs/<run_id>/<attempt>/post-merge-record.json` and the commit its attempt was admitted at, so a later evaluation rereads a build's run record after it leaves the coverage boundary. Each record also gains the required counts `impacted_cells_omitted` and `resolved_by_omitted` (non-negative integers) of entries dropped at the 256-cell and 32-ID bounds. No bump, for the same reason as the amendment above. A document of the earlier shape is refused as malformed (`invalid-field` at `…/sources/<n>` for a bare key, `missing-field` at `…/impacted_cells_omitted`). |

## Skip baseline

`.github/ci/ci-baseline.toml`, the hand-edited budget of approved exact skips.

| Version | Change |
|---|---|
| 2 | Its own version line, keyed on `{package, environment, tier}`, independent of the machine-generated result document. Earlier history is not recorded in the tree. |
| 3 | Removes `[[failure]]` known-failure entries. Producer jobs now fail visibly, so a downstream rollup can't pardon them consistently. The skip budget stays package-keyed. Since the direct-cell-execution work, producers and the audit read the plan's `skip_policy` snapshot of this file, never the file itself. |

## Environment table

`.github/ci/environments.json`, the capability table cells are resolved against.

| Version | Change | Source |
|---|---|---|
| 1 | Runner labels, native keys, and capabilities. | — |
| 2 | The per-environment `build` contract: the compile-affecting inputs a native producer declares, and the predicates an archive-only environment is checked against. | `2026-09-12-single-os-compile` |
| 3 | `events`: the GitHub events that schedule each environment. `ci-rollup` doesn't read this field but still checks the version. | `2026-09-18-ci-cadence` |

## Build archive documents

Written and verified by `scripts/ci-build-archive.rs`.

| Document | Version | Notes |
|---|---|---|
| Archive manifest | 3 | The constant first appears in the tree at 3 (2026-09-15), and no earlier generation shipped. A consumer refuses a generation it doesn't understand rather than checking only the fields it recognizes. |
| Build status | 1 | The account every attempted record leaves, success or failure. Its `stage` keeps the version-1 vocabulary: `compile` only for a compile-stage failure, `produce` for setup, archive, and manifest failures. |
| Build classification | 1 | `CLASSIFICATION_SCHEMA_VERSION`; the status's versioned sibling, naming the failed stage, the completed stages, the archive identity, and a bounded diagnostic. |
| `verify --json` verdict | 1 | — |
| Sidecar | 1 | Mirrored by the planner. |

## Build key and compiler-work documents

Written by `scripts/ci-build.rs`. The event, report, and key documents are all
at version 1. The planner does not call `ci-build key`: it computes the same
key in-process with `biscuit_hash::planned_build_key`, the function
`ci-build key` uses, so the planner and the builder derive the same key.

## Execution constraint record

A hand-written JSON file in the constraint store
(`<home>/.rusty-biscuit/ci-constraints/<repository>/`, or
`BISCUIT_CI_CONSTRAINTS_DIR`) that bans executing one environment's cells.
`just test-evidence` (through `constraints.py`) and the pre-push hook
(through `ci-push`) read it; CI never does. The record carries no version
field and has never had one: there is only one generation, and both readers
ship in the same tree.

```json
{
  "environment": "wsl2-ubuntu",
  "gate": "L1",
  "branch": "feature",
  "reason": "WSL L1 already ran for this branch on build-wsl",
  "owner": "maintainer",
  "expiry": "2099-01-01"
}
```

| Field | Shape | Meaning |
|---|---|---|
| `environment`, `reason`, `owner` | required, nonempty string | the banned environment; why; who to ask |
| `expiry` | required, exactly `YYYY-MM-DD`, a real calendar day | the record binds through that day and is announced and ignored after it |
| `gate`, `repository`, `branch` | optional string | absent or `""` matches every gate, repository, or branch |

Any other shape makes the record **malformed**, and a malformed record blocks
the push or the `--plan` review, naming the file and the field, because an
instruction that cannot be read cannot safely be ignored:

| Input | Outcome |
|---|---|
| a required field absent, `""`, `null`, or not a string | malformed |
| an optional field `null` or not a string (`"branch": 7`) | malformed; never read as "every branch" |
| an expiry in another date spelling (`20991231`, `2099-W01-1`), an impossible day (`2099-02-30`), or year `0000` | malformed |
| an unknown field (`"branchh": "x"`) | malformed; the alphabetically first unknown field is reported |
| a duplicate key, `NaN`/`Infinity`, trailing content, or a document that is not one JSON object | malformed |

**Correction without a version change.** The Python reader used to accept any
truthy value for a required field and convert it to text, and read an optional
field through a plain lookup, so `"branch": 7` or `"gate": null` was accepted
and a malformed `branch` silently widened the record to every branch. Both
readers now apply the rules above. Every record that was valid before keeps
its meaning and matching; only records that were already wrong change outcome,
from "silently accepted" to "malformed". No plan, receipt, or scope-receipt
version moved, because none of those documents carries a constraint record.

## Evidence store documents

The documents the evidence client writes to and reads from the object store,
as opposed to Git notes. Each is a JSON object that names itself with `kind`
and `schema_version`, and every reader checks both before any other field: a
document of another version is refused as an incompatible version, never as a
missing field. Unknown fields are refused, and `null` is not the same as an
absent field. Field contracts: [`schemas/ci-evidence.yaml`](../../schemas/ci-evidence.yaml)
and the [evidence client contracts](../../evidence-client/docs/contracts.md).

```json
{"kind":"cell_index","schema_version":2,"revision":"revisions/main/alpha/macos-latest/L1/deadbeef/0123456789ab4def8123456789abcdef.json","sha256":"<sha256>","bytes":4096}
```

| Document | Version | Change |
|---|---|---|
| `cell_record` | 1 | Introduced. The evidence for one cell under one scope and input binding, at most 262,144 bytes. It keeps each original observation unchanged inside a group that records the whole original collection's identity, and resolves each reference an observation cites through an attachment. A record past the bound is an error; it is never split. |
| `cell_record` | 2 | Adds the required `attempt_proofs` map: an `attempt_proof` per retained test or command observation ID that has one; an empty map or a missing entry carries no supplemental proof. Version 1 stays readable and is still what a record without attempt proofs is written as. A merge keeps the higher generation and nothing lowers one, so a version-1-only client refuses a version-2 record instead of replacing it. |
| `attempt_proof` | 1 | Introduced, only inside a version-2 `cell_record`. What one attempt established beyond its original observation: its binding (cell, head, tree, and original collection or run, never a storage scope), checkout isolation and before/after checks, execution mode, platform, tools, build settings and archive, and coverage (selection, backends, companions, and the bytes it cites, each bound by an `attempt-proof-member` attachment). |
| `attempt_proof` | 1 (amended) | `execution.platform.target`, `execution.tools.rust`, and `execution.build` become optional, present together or absent together. A proof without them is toolchain-free: it records an attempt that ran no Rust toolchain (a Bash-only maintenance cell), is `native`, and names no `nextest`. Qualification accepts one only for a cell whose plan says its work is companions alone. No bump: every proof written before keeps its bytes and meaning, and the activation that writes proofs already requires a client that reads resolved-plan 13, which includes this reader. |
| `command_observation` | 1 | Introduced. One run of a `lint` or `check` command, by a hosted workflow (`run.workflow` is `.github/workflows/ci.yml`) or on a developer's machine (`local:capture`), identified by the SHA-256 digest of its canonical content, and bound to its original `status.json` and completion record by digest. |
| `cell_index`, `main_pointer` | 1 | Introduced. Name the current cell record revision, and the revision that proves a cell for one `main` commit, by key, digest, and size. |
| `cell_index`, `main_pointer` | 2 | A random UUIDv4 identifies each new revision write attempt. SHA-256 and size verify the bytes independently. Version 1 digest keys remain readable. |
| `attachment_manifest` | 1 | Introduced. A standalone, sorted list of attachments. |
| `promotion_boundary` | 1 | Introduced. One completed promotion of merged pull-request evidence onto `main`, written create-only at `rb/promotions/<head>.json` after every covered pull request was processed: the previous boundary, the covered pull requests, each requested cell's outcome, and every source record's index version and original producer contexts. |
| `anchor_envelope` | 1 | Introduced. One environment's certified coverage boundary at `rb/anchors/<environment>.json`: the version-1 coverage certification's exact bytes (unchanged, so it keeps its identity), the content-addressed plan it was decided against, and the observation that qualified each reusable covered cell. Replaced only by a conditional write to an equal or descendant head. |
| `pending_bundle`, `pending_acknowledgments` | 1 | Introduced. A run retained on the producing host before upload, named by the SHA-256 of its canonical manifest, and the targets already published from it. Local files, never stored in the bucket. |
| `inventory_page` | 1 | Introduced. One content-addressed page of an inventory list (object keys with the entity tag each had, or none for an absent object), at most 1,048,576 bytes. Retention documents name their lists by page digest, size, and entry count. |
| `sweep_manifest`, `sweep_pointer` | 1 | Introduced. What one complete maintenance sweep found unindexed and unreferenced, named by its digest, and the replaceable pointer to the last complete sweep. A deletion needs two complete sweeps at least 24 hours apart that agree. |
| `sweep_manifest`, `sweep_pointer` | 2 | A deletion needs two complete version-2 sweeps at least 24 hours apart that agree on the same unreferenced object version. Both inventories stay paginated. The previous version remains readable as historical evidence. |
| `retention_certificate` | 1 | Introduced. What one retention request consulted, kept, compacted, sealed, and deleted, and why it deleted nothing when it was cancelled. |
| `retention_certificate` | 2 | A sweep certificate adds `plans`: that `plans/` was covered, why plan deletions were withheld, and how its lookup records, plan bytes, and conflict markers were classified. Version 1 is still read. |
| `sweep_manifest` | 3 | Adds `plans`: pages of the plan bytes found unreferenced and of the superseded lookup records with their earliest successor's start, so the next sweep pairs plans and keeps the supersession period. Versions 2 and 1 are still read; a version-2 pointer names a version-2 or version-3 manifest. |
| `plan_supersession_page` | 1 | Introduced. One content-addressed page of `{context, successor, started_at}` entries a sweep manifest names. |
| `ci_planning_context` | 1 | Introduced. Everything a shared CI selection depends on: repository ID, integration ref, base, head, tree, diff kind, change-inventory digest, event, request mode, overrides, whole-run and post-merge proof digests, planner policy and approval-state digests, and the resolved-plan and build-key versions. The SHA-256 of its canonical text is the lookup key. |
| `plan_selection_claim` | 1 | Introduced. A producer's claim that a selection answers a planning context: the context, the selection's digest and length, the policy evaluation date, the next policy boundary, and every time-bounded member exclusion. A selection-only inbox submission carries one. |
| `plan_context` | 1 | Introduced. The lookup record at `rb/plans/context/sha256/<context>.json`: a selection claim and the producer the protected writer verified. Written create-only. |
| `plan_conflict` | 1 | Introduced. The immutable marker at `rb/plans/conflicts/sha256/<context>.json` recording two disagreeing selections for one context; its presence disables reuse of that context. |
| `commit_plan` | 1 | Introduced. The record at `rb/plans/commits/<commit>.json` naming the one list of tests computed for a pushed commit: the commit, the stored plan's digest, and when it was stored. Written create-only; a different list for the same commit is refused. |
| `complete_through` | 1 | Introduced. `rb/complete/<environment>.json`: the commit of `main` one system has nothing open at or before, and when it was stored. It only moves forward ([what main still owes](../../evidence-client/docs/open-work.md)). |
| `open_work` | 1 | Introduced. What `evidence-client open-work read` writes and `ci-planner start --open-work` reads: the head, each system's complete commit, every landed list with an open entry (its commit, pull request, list head, digest, and plan), and the open entries. It is never stored. |
| `ci_planner_compatibility` | 1 | Introduced. The report `ci-planner compatibility --json` prints: plan generations read and written, the transport document versions, the inbox protocol, the gate-input policy version and digest, the build-key version, and the planner's implementation digest. |
| `ci_planner_lookup_snapshot` | 1 | Introduced. What a reader collected for one planning-context key, in one file: each candidate's source (the published lookup record's producer, or an open submission's ID), claim, and selection text (or `null` when the bytes are absent), the conflict marker or `null`, and every source it could not read. `evidence-client plan candidates` writes it and `ci-planner resolve --candidates` reads it; it is never stored. |
| `ci_planner_resolution` | 1 | Introduced. The status file `ci-planner resolve --status-out` writes: `resolution` (`reused` or `calculated`), the `miss` that made it calculate (`{code, detail}` or `null`), the candidate `source` it reused (or `null`), the context and selection digests, and the claim. The CI scope summary reads it; it is never stored. |
| `ci_planner_pin` | 1 | Introduced. `.github/ci/ci-planner-pin.json`: the one released `ci-planner` asset CI installs (package, command, version, tag, repository, commit, release ID, provenance, the expected `compatibility --json` report, and each target's asset name, size, and SHA-256). Written by `scripts/ci/ci_planner_pin.py generate` from published provenance and checked by `.github/actions/setup-ci-planner/install.py` before anything is extracted. No pin is committed yet: it waits for the first published planner release ([rollout status](../../ci-planner/docs/operations.md#pin-the-first-release)). |
| `inbox_submission` (1 and 2), `inbox_ingestion` 1 | unchanged | Both read an optional `selection` member. In a submission it names a selection claim and the selection bytes among the attachments, and admits a selection-only submission with no cells or collections; in an ingestion receipt it records the published context and selection. The generations do not move, so activation's exact `inbox_submission` 2 requirement still holds; a client that predates the member refuses such a document as having an unknown field. |
| `inbox_submission` 1 | 1 (amended) | A cell reads an optional `case_listing` member, a `{sha256, bytes}` reference to the attachment holding a maintenance-bearing hook cell's staged case listing (`companions/<gate>/<package>/companions-expected.json`). A version-1 hook record has no attempt proof to cite that listing, so the manifest cell binds it, and the inbox reads the cell's case results against it. It is refused in version 2, where the attempt proof cites the listing, and for any observation other than a hook observation citing its own case results. No bump: every submission written before keeps its bytes and ID, since the hook writes the member only for a version-1 submission with case results, which no earlier client could submit. A client that predates the member refuses such a submission as having an unknown field, so protected ingestion of one waits for a pinned client with this reader. |
| `evidence_client_config` | 1 | Introduced. The host's bucket endpoint, bucket, and credentials, in a file only its owner can read. |
| `release_request` | 1 | Introduced. The input of a release check: the head and the package versions its publication inventory reports, sorted by package; an empty list has nothing to release. A caller file, never stored. |
| `release_manifest`, `pin` | 1 | Introduced. One prepared release batch, created with identical bytes at `rb/releases/<tag>.json` for every tag before any tag exists: the head, the batch, the stored plan, the consulted versions, and the final check that main's tip was still the head. Its pin pages, under the batch's first tag, name each required cell's exact record snapshot (`rb/releases/<lead tag>/<package>/<environment>/<gate>/<inputs>/<sha256>.json`, keyed by the digest of its bytes) and the blobs its pass rests on. |
| `release_manifest` | 2 | The reviewed release binds H, A, the proposal number, and the content-addressed guard verdict: `head` is the accepted commit A, and the new `approval` object `{pr, base, base_tree, guard}` names the Release PR, H and its tree, and the guard verdict stored at `rb/release-guards/<sha256>.json`. A manifest without `approval` is written as version 1. Its pin pages add the full record revision key. Version 1 remains readable. |
| `release-proposal`, `release-selector` | 1 | Immutable provenance keyed by pull request number and a conditional selection keyed by the batch lead tag. |
| `publication_result` | 1 | Introduced. What the forge showed of one authorized tag over time (tagged, then published), at `rb/release-results/<tag>.json`, appended by a conditional write. |
| `release_readiness`, `release_authorization`, `publication_record` | 1 | Introduced. The JSON the `evidence-client release ready`, `release authorize`, and `release record-result` commands print; never stored. |

An attachment is not a versioned document of its own: it is versioned by the
document that carries it.

## Worker retirement inventory and receipt

The Rust retirement command emits and strictly reads a v1
`worker_store_retirement_inventory`. The protected workflow emits a v1
`worker_store_retirement_receipt` binding the inventory digest to its
repository, main commit, run attempt, and prerequisite runs. See the
[retirement procedure](../../evidence-client/docs/retirement.md).
