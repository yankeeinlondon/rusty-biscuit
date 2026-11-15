---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/spec.md
plan: features/2026-11-13-r2-evidence/plan.md
implemented_by: claude/opus
started_phase: 1
source_files_during_phase_1:
  - Cargo.toml
  - Cargo.lock
  - justfile
  - scripts/Cargo.toml
  - docs/deployment.yaml
  - evidence-client/justfile
  - evidence-client/lib/Cargo.toml
  - evidence-client/lib/src/anchors.rs
  - evidence-client/lib/src/canonical.rs
  - evidence-client/lib/src/client.rs
  - evidence-client/lib/src/contracts.rs
  - evidence-client/lib/src/error.rs
  - evidence-client/lib/src/git_inputs.rs
  - evidence-client/lib/src/inspection.rs
  - evidence-client/lib/src/keys.rs
  - evidence-client/lib/src/lib.rs
  - evidence-client/lib/src/migration.rs
  - evidence-client/lib/src/operator.rs
  - evidence-client/lib/src/pending.rs
  - evidence-client/lib/src/promotion.rs
  - evidence-client/lib/src/qualification.rs
  - evidence-client/lib/src/recording.rs
  - evidence-client/lib/src/release.rs
  - evidence-client/lib/src/retention.rs
  - evidence-client/lib/src/reuse.rs
  - evidence-client/lib/src/scope.rs
  - evidence-client/lib/src/storage.rs
  - evidence-client/lib/tests/l1/client_seams.rs
  - evidence-client/lib/tests/l1/fixture_corpora.rs
  - evidence-client/lib/tests/l1/generations.rs
  - evidence-client/lib/tests/l1/main.rs
  - evidence-client/lib/tests/l1/test_layout.rs
  - evidence-client/cli/Cargo.toml
  - evidence-client/cli/src/main.rs
  - evidence-client/cli/tests/l1/compatibility.rs
  - evidence-client/cli/tests/l1/main.rs
  - evidence-client/cli/tests/l1/test_layout.rs
  - evidence-client/tests/fixtures/capture_parity.py
  - evidence-client/tests/fixtures/parity_program.py
  - evidence-client/tests/fixtures/qualification/capture.py
  - evidence-client/tests/fixtures/parity/
  - evidence-client/tests/fixtures/hosted-cell/
  - evidence-client/tests/fixtures/qualification/
docs_updated_during_phase_1:
  - docs/dependencies.md
  - docs/cicd/schema-versions.md
docs_created_during_phase_1:
  - evidence-client/README.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/fixtures.md
  - evidence-client/docs/dependencies.md
  - evidence-client/tests/fixtures/qualification/README.md
  - features/2026-11-13-r2-evidence/caller-ledger.md
skills_files_updated_during_phase_1: []
packages:
  - evidence-client
  - evidence-client-cli
  - repo-deps
decisions_for_review:
  - |-
    Placeholder operations return an error instead of panicking. The plan fixes the six core async methods of EvidenceClient, but they are built in Phases 2 to 4. Until then each one returns EvidenceError::Unimplemented, which the CLI maps to exit 7 ("unavailable"), so an unbuilt operation can never look like a finished evaluation that found nothing. The alternatives were todo!() panics, or leaving the methods out until their phase. The variant is deleted once the last operation lands. Picking another option means editing only lib/src/client.rs, lib/src/error.rs, and one test.
  - |-
    The injected traits (GitObjects, Forge, LocalBytes, Clock) have small, provisional method sets: tree entry, blob, ancestry, and commit tree for Git; pull_request for the forge; a bounded native-path read for local bytes; now() for the clock. The plan names the traits but not their methods. The ObjectStore methods follow the plan exactly. The phase that implements each trait may extend it. Request and result types (PendingBundle, PromotionRequest, ReleaseRequest, and others) hold only the fields the rules already fix.
  - |-
    I added an `evidence-client compatibility` command and a version-1 "compatibility" document kind. The command prints the document-generation table as JSON. It is on the plan's fixed command list, but its output shape was not specified. Its purpose is to let a caller refuse a mismatched binary before handing it documents, which also serves Phase 6's version-specific binary checks. Changing the shape touches cli/src/main.rs and the compatibility test.
  - |-
    The parity generator moved out of TypeScript. It was a Python program embedded in tools/evidence-store/cli/capture-parity.ts, so it would have been deleted with the Worker. I moved the program verbatim into evidence-client/tests/fixtures/parity_program.py and added a stdlib Python driver, capture_parity.py. The only byte that changed in the frozen corpus is the manifest's "generator" line. The alternative was keeping the TS generator until Phase 9, which leaves the Rust port's contract owned by code scheduled for deletion.
  - |-
    The qualification corpus is about 8 MB across about 3,500 files, above the 5 MB the subagent aimed for. Case files are pretty-printed for review, and Git objects, files, and large values are already stored once by content address. Its generator runs only on POSIX hosts, inside a fixed /tmp sandbox, because recorded note blobs contain absolute report paths that observation IDs hash. The corpus itself is plain files that any OS can read. The alternatives were a smaller corpus (fewer recorded entry points) or compact JSON (harder to review). Shrinking it means regenerating it with capture.py.
  - |-
    New packages are not marked `publish = false`, matching the rest of the workspace. Workspace-wide `release = false` in release-plz.toml already keeps them unreleased. They are listed in docs/deployment.yaml as unapproved with every channel false, and Phase 6 approves the bootstrap pin. Cargo's publish flag was left alone so that it does not interfere with release-plz tagging of evidence-client-cli-v0.1.0 later.
message_to_agent: |-
  Phase 1 set up the boundaries, and almost nothing is implemented yet.
  - Read evidence-client/docs/overview.md and evidence-client/docs/fixtures.md first.
  - Frozen contracts for Phase 2 are in evidence-client/tests/fixtures/:
    - parity/ (268 cases; manifest.json lists canonical/identity/problems for each case);
    - qualification/ (1365 recorded Python calls with replayable Git objects; its README.md explains the case format and replay).
  - Recheck the corpora against the Python with `just fixtures-check` from evidence-client/ (about 3 minutes, POSIX only). Regenerate a corpus only if the Python changed intentionally.
  - Qualification coverage gaps: dependent seams, companion counts, check-covered-by-L1, and rig CLI recording have no recorded case. Cover them from test_affected_scope.py or with new fixtures.
  - The six EvidenceClient methods return EvidenceError::Unimplemented. Replace that as each operation lands, and delete the variant when the last one does.
  - biscuit-hash's sha256 feature has NOT been added yet (Phase 2 task).
  - The caller ledger, features/2026-11-13-r2-evidence/caller-ledger.md, corrects some of the plan's names:
    - blocking_inherited_cells is actually affected_scope.py::inherited_blockers;
    - scripts/ci-plan-render.rs also renders evidence locators.
---

# Implementation Log for 2026-11-13-r2-evidence (9 phases)

## Phase 1

### Summary

Phase 1 (Wave 1: "Freeze behavior" and "Establish workspace") is complete.
The new `evidence-client` area exists with packages `evidence-client` (library)
and `evidence-client-cli` (binary `evidence-client`), both `0.1.0`. The current
Python behavior is frozen as two fixture corpora, and the callers that Phase 5
migrates are listed in a caller ledger. No producer or reader uses the new
crate yet, and no Python under `scripts/` changed.

### Freeze behavior

- **Parity corpus** (`evidence-client/tests/fixtures/parity/`, 268 cases, 297
  files). Copied unchanged from `tools/evidence-store/tests/fixtures/parity/`,
  with the manifest, `.canonical` files, raw malformed-byte loader inputs, and
  the receipt-adapter report trees (`*.home/`). The generator was a Python
  program inside a TypeScript file (`tools/evidence-store/cli/capture-parity.ts`).
  I moved that Python verbatim into `evidence-client/tests/fixtures/parity_program.py`
  and wrote a stdlib Python driver, `capture_parity.py`, with the same pinned
  environment and the same `--check`/regenerate behavior. Before I edited
  anything, the moved program reproduced all 297 frozen files byte for byte.
  The only regenerated difference is the manifest's `generator` line, which
  now names the new driver. Every identity, canonical byte, and problem string
  is unchanged (checked with `diff -r` against the Worker copy). That way the
  corpus outlives the Worker's deletion in Phase 9.
- **Hosted cell fixture** (`evidence-client/tests/fixtures/hosted-cell/`):
  copied unchanged.
- **Qualification corpus** (`evidence-client/tests/fixtures/qualification/`,
  1365 cases). A subagent wrote it, and I reviewed its outputs and integrity.
  `capture.py` runs `test_local_evidence.py` (31 tests), `test_evidence_reuse.py`
  (180), `test_hosted_observations.py` (44), `test_reuse_validation.py` (52), and
  `test_evidence_index.py` (10), all 317 passing, under an in-process recorder.
  The recorder wraps the qualification entry points (`verify_cells`,
  `gate_input_identity`, `cell_input_paths`, `merge_observations`,
  `resolve_anchors`, `certification_document`, `evidence_index.collect`,
  `load_envelopes`, ...). Each case stores the normalized arguments and
  result, the exact Git objects read (raw loose-object bytes, content
  addressed), refs and symrefs, a snapshot of the visible files, and tapes
  of callback answers (for example hosted report probes). Git dates, identity,
  locale, `HOME`, and `PYTHONHASHSEED` are pinned, and the sandbox path is
  fixed at `/tmp/evidence-client-qualification`, because note blobs contain
  absolute report paths that observation IDs hash. `--check` matched three
  times in a row, and `--replay` rebuilt every case from the corpus alone and
  got the same answer from the Python. A run takes about 2.6 minutes.
  `manifest.json` records per-test outcomes (`suite_results`) and the Git blob
  IDs of the 19 `scripts/ci` modules that were loaded. The corpus's own
  `README.md` documents the format and maps behaviors to cases.
- **Qualification coverage gaps.** The five suites have no case for these,
  which the Phase 2 port must cover from other sources:
  - dependent seams and the check-covered-by-L1 restriction, tested in
    `test_affected_scope.py`;
  - companion counts (every fixture plan has `companion_suites: []`);
  - rig recording through the `observation_notes.py` CLI, which tests run in
    a subprocess;
  - 38 CLI, printing, and vocabulary tests that call no recorded entry point
    (their pass/fail is still frozen).
- **Unchanged parity versus new scenarios.** Every case in both corpora is
  unchanged parity. Promotion, durable availability, and the other new R2
  behaviors have no frozen counterpart and need fixtures of their own in the
  phases that build them.
- **Caller ledger**: `features/2026-11-13-r2-evidence/caller-ledger.md`, 28
  entries, written by a subagent. Each entry covers path:line,
  evidence role, exit/stdout protocol, owning tests, retained
  responsibilities, and the replacing `evidence-client` command. Findings
  later phases need:
  - the plan's `blocking_inherited_cells` is `affected_scope.py::inherited_blockers`;
  - `scripts/ci-plan-render.rs` also renders evidence locators, and the plan
    names only `ci-rollup.rs`;
  - `just ci-seed` lives in the root `justfile`;
  - `test_evidence_index.py` is not in `SUITE_REGISTRY` and runs only from
    the `just ci-local` self-test;
  - `tools/test-toolkit/src/evidence.rs` mirrors `local_evidence.py`'s
    backend proofs;
  - `reuse_validation.py::AUDIT_JOB` finds audits by job display name;
  - `ci.yml`'s nightly recovery `publish --recent` is coupled to planning.

### Establish workspace

- Workspace members: `evidence-client/lib` and `evidence-client/cli`. Root
  `justfile` `areas` gains `evidence-client`. `docs/deployment.yaml` gains both
  packages, unapproved, with every channel false (Phase 6 approves the
  bootstrap pin). `release-plz.toml` is unchanged, because workspace-wide
  `release = false` already keeps the new packages from being released.
- `scripts/Cargo.toml` (`repo-deps`): `evidence-client` is an optional
  dependency enabled only by `local-tools`. `ci-rollup` (no features) and the
  `build-tools` binaries do not compile it (checked with `cargo tree`, below).
- Library skeleton (`evidence-client/lib/src/`): all 17 plan modules plus
  `client` and `error`.
  - Exports `EvidenceClient`, `RepositoryContext`, `VerificationRequest`,
    `VerificationResult`, `CellDecision`, `CellState`, `CellKey`, `Scope`, and
    `EvidenceError`.
  - The injected `async-trait` traits are `ObjectStore` (`get`/`put_create`/
    `put_match`/`head`/`list_page`/`delete`, owned `ObjectKey`/`ETag`, and a
    streamed `ObjectBody` with an explicit byte limit), `GitObjects`, `Forge`,
    `Clock`, and `LocalBytes`.
  - The six core async methods (`evaluate`, `append`, `promote`,
    `certify_retention`, `release_ready`, `authorize_release`) have their fixed
    signatures and return `EvidenceError::Unimplemented` (exit 7) until their
    phases land.
  - `contracts` fixes the existing and introduced document generations.
  - The error type maps exits 2/6/7 per rule 25.
- CLI: `evidence-client compatibility` prints the generation table as JSON.
  `--version` comes from clap.
- CI ownership: both packages declare `tiers = ["L1"]`. The library declares
  `source-inputs = ["scripts/ci-rollup.rs", "scripts/ci/schema.py"]`, because
  its `generations` test reads their version constants. A `schema.py` change
  now schedules evidence-client (checked with `affected_scope.py`).
  `test-real` is a "not applicable" stub, since there are no live-bucket tests
  yet. `just check-tier-coverage evidence-client` reports 0 stranded. No
  workflow or scheduler was added.
- Area recipe `just fixtures-check` runs both corpus checks (POSIX).
- Docs:
  - created: `evidence-client/README.md`, `docs/overview.md`,
    `docs/fixtures.md`, and `docs/dependencies.md`;
  - updated: root `docs/dependencies.md` and `docs/cicd/schema-versions.md`
    (a note that `contracts::EXISTING` mirrors the owners).

### Requirement → test mapping

| Behavior | Test (all L1, `evidence-client` / `evidence-client-cli`) |
| --- | --- |
| parity corpus is complete (manifest ↔ disk, 268+ cases, generator path) | `fixture_corpora::parity_manifest_names_exactly_the_files_on_disk` |
| qualification corpus is complete (cases ↔ manifest; every graph/object/snapshot/blob/value reference resolves) | `fixture_corpora::qualification_cases_and_their_stores_are_complete` |
| existing generations equal `schema.py` constants | `generations::existing_generations_match_schema_py` |
| results generation equals `ci-rollup.rs::RESULT_SCHEMA_VERSION` | `generations::results_generation_matches_ci_rollup` |
| introduced documents start at 1, kinds are unique, and an unknown kind is absent | `generations::every_introduced_document_starts_at_version_one_and_names_are_unique` |
| repository binding `rb` / `1131837348` / `yankeeinlondon/rusty-biscuit` | `client_seams::the_repository_binding_is_rusty_biscuit` |
| the client builds over injected fakes; unbuilt operations are `Unimplemented` → exit 7, never a "completed" 0 | `client_seams::unbuilt_operations_report_unimplemented_and_exit_unavailable` |
| exit mapping 2/6/7 for every error variant | `client_seams::exit_codes_follow_the_evaluation_contract` |
| accepted/rejected projections | `client_seams::projections_partition_decisions_by_state` |
| CLI prints the library's generation table | `compatibility::compatibility_prints_the_library_generation_table` |
| unknown CLI command → exit 2, no stdout | `compatibility::an_unknown_command_is_a_usage_error` |
| test sources are compiled by declared targets | `test_layout::every_test_source_is_compiled_by_a_declared_target` (both packages) |

The corpus tests are load-bearing. Removing one blob made the qualification
test fail, and adding a stray file made the parity test fail; I restored both
afterward. The Python-side equivalence checks are `capture_parity.py --check`
(297 files match) and `qualification/capture.py --check`/`--replay`
(1365/1365).

The Input Robustness Matrix does not apply: this phase adds no reader of a
file format. The two fixture-manifest readers are test code only.

### Gates

- Scope calculator: `affected_scope.py` over the changed paths (NUL-separated,
  because one fixture name contains a space). Result: `packages` =
  evidence-client, evidence-client-cli, repo-deps, test-toolkit, darkmatter,
  simplified-schema, sniff; `change_class` = `package`. The gates are required.
- `just lint` (evidence-client): passed. `cargo clippy -p repo-deps
  --all-targets -D warnings`: passed.
- `just test` (evidence-client): 13/13 passed, none at or above 5 s. `just
  doctest` has no doctests. `just check-tier-coverage evidence-client`: 0
  stranded.
- Feature levels: `cargo tree` shows `evidence-client` absent from `repo-deps
  --no-default-features` and from `--features build-tools`, and present under
  the default `local-tools`. `ci-rollup` and `build-tools` builds pass.
- Downstream narrowed cells from the resolved plan, each run with its exact
  filter:
  - simplified-schema 1/1, sniff 2/2, darkmatter 3/3, and test-toolkit
    114/114 passed, none slow;
  - `just distribution-test` (reads `docs/deployment.yaml`): 447 Python tests
    OK.
- `repo-deps` (direct dependent, 920 tests, raw `cargo nextest run`, load
  average 14–17 on 10 cores): 919 passed and 1 failed.
  - The failure is `archive::tests::slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout`.
    It is a `slow_`-tier test, outside L1, which the raw run selected. Run
    alone it fails the same way, inside `git clone` of the consumer checkout
    (`fatal: failed to copy file to …/test-toolkit/.git/objects/…: No such
    file or directory`). That is a host Git/temp-directory problem, unrelated
    to this phase's changes.
  - 7 tests ran over 5 s. Re-measured alone (load about 8–11), 4 are under
    5 s. The other three, all untouched repo-deps code, stay over 5 s:
    - `the_canonical_tier_recipes_run_the_fixture_archive_without_rebuilding_it`, 7.9 s;
    - `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared`, 5.4 s;
    - `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations`, 5.1 s.

    `target/slow-tests/runs.jsonl` has recorded these at about 7–8 s across
    many earlier runs, so they are pre-existing slow tests in repo-deps. They
    are not caused by this phase and are not fixed here.
- Cross-OS: `just cross-check evidence-client --os windows` passed 10/10, and
  `just cross-check evidence-client-cli --os windows` passed 3/3, both on
  build-win. That covers fixture paths of up to 188 characters, one with a
  space, and `/`-joined relative names. No observation was published, because
  the tested tree is the uncommitted working tree.

### Not done in this phase (by plan)

`biscuit-hash` SHA-256, canonical JSON, and all validation and qualification
logic are Phase 2. No Python under `scripts/` changed, no producer or reader
calls the new crate, and the Worker under `tools/evidence-store/` is
untouched; its own parity copy still exists.

## Phase 2

### Setup (orchestrator)

- `biscuit-hash` gains the optional `sha256` feature: `sha256_hash_bytes(&[u8])
  -> String` and `sha256_hash_reader(impl Read) -> io::Result<String>`, lowercase
  hex, on `sha2` 0.10.9, which was already in the lock through
  `biscuit-terminal-cli`. Default features and the JSON canonicalizer are
  unchanged. Tests: FIPS 180-2 vectors, a streamed read in uneven, interrupted
  chunks equal to the whole slice, and a propagated read error (unit tests,
  plus the module doctest). `cargo nextest run -p biscuit-hash --all-features`
  ran 69 tests and all passed. README, `docs/dependencies.md`, and the `biscuit-hash` skill's
  `library-api.md` describe the feature.
- `evidence-client` depends on `biscuit-hash` with `default-features = false`
  and `sha256`. The `l1` binary declares the new modules `documents`,
  `input_identity`, `keys`, and `parity` up front, so the two Wave 2
  subagents never edit the same file.
