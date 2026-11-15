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
  - biscuit-hash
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
  - |-
    Only the storage documents Phase 2 reads are implemented. Rule 5 lists 17 new version-1 documents. This phase built the shared machinery (version checked before fields, unknown fields refused, null distinct from absent) and, on it, cell_record, command_observation, attachments, cell_index, main_pointer, and attachment_manifest. The others (promotion_boundary, anchor_envelope, release_manifest, publication_result, retention_certificate, sweep_manifest, pending_bundle, migration_journal, cutover_state, decision, pin) are left to the phase that builds their operation, and are marked planned in the docs. The alternative was to define every document now, before any code reads or writes it, which risks fields that later work must change. Choosing that means adding types under lib/src/contracts/ and rows to schemas/ci-evidence.yaml; nothing built would need redoing.
  - |-
    Three deliberate departures from the Python validators. A count part that is a string or null makes schema.py crash; Rust reports one malformed-receipt problem instead. A float such as 1e400, which Python loads as infinity and writes as Infinity, is refused as nonfinite-number. A document over the size limit gets a new loader code, document-too-large. The receipt adapter lists every problem instead of stopping at the first. Where schema.py and the Worker's TypeScript wording differ, schema.py's wording is used. The alternative was to reproduce the crash or the non-JSON output. Changing back touches lib/src/canonical/loader.rs and contracts/original.rs and their tests.
  - |-
    The client validates only the plan fields qualification reads, not the whole resolved plan. Plan::from_bytes strictly checks packages and input paths, cells (environment, gate, reusable, filter, build, backends, target kinds, dependents, companions), and builds. The planner validated the full plan (schema.py::validate_resolved_plan, about 350 lines) when it wrote it. `packages` may be absent, meaning no closures and so exact-tree reuse only, because some recorded plans lack it. The alternative was to port the full validator, at a cost of about 1,000 lines duplicating the Python while the planner stays in Python. Choosing it means a new module behind Plan::from_bytes; callers would not change.
  - |-
    How storage failures reach decisions. An authentication, transport, or incompatible-version failure fails the whole evaluation (exit 7 or 6) instead of marking single cells Unavailable, so no cell can be skipped on a partial read. A malformed or integrity-failing record or index makes the cell Rejected (code malformed-record), including a check cell whose L1 it affects, which is stricter than the Git-note reader. A version-1 legacy pass never stands in for a check cell. This follows the documented intent where the Python code is looser. New codes: equivalence-unproved, not-reusable, check-not-covered, narrowed-mismatch, malformed-record, command-invocation-mismatch, command-proof-missing. The alternative was per-cell Unavailable decisions, which suits callers that want partial reuse during an outage. Changing this is confined to lib/src/qualification/lookup.rs and the evaluate tests.
  - |-
    Gate-input identity is computed against the policy compiled into the binary, not the policy file at the requested commit. The library embeds scripts/ci/gate-input-policy.json with include_str! and reports policy_digest() in every result; a test checks that the embedded copy equals the file on disk. GixObjects::open takes an explicit repository path instead of discovering one through sniff. Trees, commits, and ancestry are parsed from gix's raw objects, so names and modes stay exact and a missing parent returns "unknown" instead of an error. Ancestry is a breadth-first walk with no commit-graph shortcut, so a "not an ancestor" answer walks the whole history. The alternatives were reading the policy through GitObjects at each head (reproducible per commit, but then the client and the Python planner can disagree about which policy applies), sniff-based discovery, and gix's own revision walk. Each change is local to lib/src/git_inputs/.
  - |-
    Object-key layout details the spec leaves open. Revisions live at rb/revisions/{main | prs/<n> | branches/<digest>}/<package>/<environment>/<gate>/<inputs>/<sha256>.json. Superseded snapshots live at rb/superseded/<yyyy-mm-dd>/<original key without rb/>. A release record is rb/releases/<tag>/<package>/<environment>/<gate>/<inputs>.json. An empty key segment is an error. Identities, digests, and object IDs must be lowercase hex, so the three input-descriptor forms can never collide. Nothing has been written to a bucket yet, so changing any of these means editing lib/src/keys.rs and tests/l1/keys.rs only.
  - |-
    Reader-scope rules. A pull-request reader must be verified through the Forge as a same-repository PR. A fork or unknown PR is invalid input, and the store is never called. The PR's current head does not have to equal the requested head, because candidates are qualified by ancestry. A Scope::Branch reader's digest is used as given; computing it is the caller's job through keys::branch_digest. A companion's identity is the SHA-256 of the plan's canonical record for that companion. The alternatives were to require the PR head to equal the requested head (stricter, but a PR evaluated right after a push would miss) and to derive the branch digest inside the request. Changing this touches lib/src/qualification/lookup.rs and plan.rs.
  - |-
    How a cell record treats references it cannot bind. When an observation cites a report path or proof digest that is not valid Unicode, or a byte count too large for u64, the record refuses the observation outright instead of keeping it as unproven. Without that, a pass could look proven while missing an attachment. When attachments merge, an available attachment replaces an unavailable one for the same reference, and two different available ones are a conflict. Real report paths are ASCII, so no import is expected to hit the refusal. The alternative, keeping such observations with an explicit unattachable marker, keeps every bit of history at the cost of one more attachment state. That change lives in lib/src/contracts/cell_record.rs.
  - |-
    Retries live in the client's own HTTP connector, not in the storage library's retry loop. That loop ignores Retry-After and always sleeps on the real timer, so tests could not skip its waits. The connector retries connection errors, timeouts, 429, and every 5xx (the plan says transport, 429, and 503), at most five attempts, with jitter up to a 30 s cap and Retry-After up to 60 s. Retrying writes is safe because every write is conditional. Timeouts are 60 s to connect and 60 s between reads, with no limit on a whole request, so a slow 64 MiB blob is not cut off. The alternative is the library's retry config, which loses Retry-After and the injectable delay. Changing it touches lib/src/storage/r2.rs and the transport tests.
  - |-
    An append whose merged record would pass the 256 KiB revision bound fails with a new error, RecordFull (exit 7), and leaves the index unchanged and the pending bundle on disk. It is not reported as "unavailable", because retrying cannot help until retention compacts the record. The bundle stays and every replay fails the same way until then. The alternatives were Unavailable (which invites pointless retries) or dropping the bundle after one refusal (which loses local proof). Changing it touches lib/src/error.rs, storage/append.rs, and two tests.
  - |-
    Append does not write main's latest.json pointer. Advancing it needs a "same or newer head" check against Git ancestry, which belongs with promotion and maintenance in the next phase. Nothing reads the pointer yet. Adding it later is a new step at the end of append; nothing built here changes.
  - |-
    The host configuration is one owner-only JSON file, ~/.rusty-biscuit/evidence-client/config.json (kind evidence_client_config), that holds the endpoint, bucket, access level, and both key values. There is no separate credential file. The EVIDENCE_R2_* variables take precedence over it. Setting both the writer and the read-only variable families is refused, and the endpoint must be https. On Windows the file's owner must be the current user, so a file created from an elevated shell (owned by the Administrators group) is refused. Accepting that owner is a one-line change in lib/src/config.rs. The alternative layout, a config file that points to a separate credential file, adds a second permission check and a second document.
  - |-
    Recording refuses rather than guesses. A cell missing from the plan refuses the whole recording, a branch scope must equal the source branch's digest, and a local file over 64 MiB refuses the recording. Under a gate-input identity key, a record keeps only unfiltered observations whose recorded identity matches. Missing or mismatched local report bytes do not refuse: they become an explicit "unavailable" attachment, so a failure is kept and a pass can never prove. Recording takes only original version-3 collections. Producer JSONL, JUnit XML, and lint/check command observations are left to the hosted-ingestion phase. Each rule is in lib/src/recording.rs.
  - |-
    Retention defines "the latest qualifying pass per cell" per input key. Classification never compares passes across different input keys, because inputs often change and later revert (the spec's own warning), and an older key's pass becomes useful again when they do. A record keeps the resolver's survivors, its latest qualifying pass even when a later failure supersedes it, every unresolved failure and conflict with their retry predecessors, and anything unsettled, such as a pass with missing bytes or an incomplete run. Storage therefore grows with the number of distinct input keys a cell has seen. The alternative, one pass per cell across all keys, is smaller but loses reusable evidence on a revert. Changing it is confined to lib/src/retention/classify.rs and its tests.
  - |-
    Closing a pull request is classified more strictly than a main sweep. It keeps only unresolved failures, conflicts, and their retry predecessors, and leaves anything that arrives during the request for the next one. A merged pull request is cleaned only when the request lists it as covered by a completed promotion. That list (RetentionRequest::promoted) is an explicit input for now, because promotion boundaries are written in the next phase. Without it, the request returns a cancelled certificate and touches nothing. One known cost: a branch prefix shared with a later pull request from the same branch can lose that branch's passes on close. Failures are always kept, so the worst case is a rerun. Choosing to read the promotion boundaries directly means changing lib/src/retention.rs once that document exists.
  - |-
    Orphan revisions and blobs need two complete sweeps at least 24 hours apart. A revision no index names is deleted only when the previous complete sweep listed it with the same ETag and nothing in it needs keeping beyond what the index already has. It gets a grace copy only if it held something released. A blob is deleted only when it is unreferenced now and was unreferenced, with the same ETag, in the baseline sweep. A sweep within 24 hours of the last one deletes nothing and writes no manifest, and the first sweep only records. Any document that has no reader yet (release manifests, promotion boundaries, legacy envelopes) cancels all deletion, as does an unreadable record. That is safe but means nothing is deleted once such documents exist, until their readers land. Each rule is in lib/src/retention/.
  - |-
    biscuit-hash gains Sha256Hasher, an incremental SHA-256 in its existing sha256 feature. It hashes a streamed blob of up to 64 MiB without holding it in memory, where the transport had added sha2 directly. This keeps the repository rule that hashing goes through biscuit-hash. The alternative was buffering whole blobs and calling sha256_hash_bytes. Reverting it touches biscuit-hash/lib/src/sha256.rs and evidence-client/lib/src/storage.rs.
source_files_during_phase_2:
  - Cargo.lock
  - biscuit-hash/lib/Cargo.toml
  - biscuit-hash/lib/src/lib.rs
  - biscuit-hash/lib/src/sha256.rs
  - evidence-client/lib/Cargo.toml
  - evidence-client/lib/src/canonical.rs
  - evidence-client/lib/src/canonical/loader.rs
  - evidence-client/lib/src/canonical/python.rs
  - evidence-client/lib/src/canonical/value.rs
  - evidence-client/lib/src/client.rs
  - evidence-client/lib/src/contracts.rs
  - evidence-client/lib/src/contracts/adapter.rs
  - evidence-client/lib/src/contracts/attachment.rs
  - evidence-client/lib/src/contracts/cell_record.rs
  - evidence-client/lib/src/contracts/command.rs
  - evidence-client/lib/src/contracts/document.rs
  - evidence-client/lib/src/contracts/original.rs
  - evidence-client/lib/src/contracts/parse.rs
  - evidence-client/lib/src/contracts/pointers.rs
  - evidence-client/lib/src/contracts/proofs.rs
  - evidence-client/lib/src/git_inputs.rs
  - evidence-client/lib/src/git_inputs/mod.rs
  - evidence-client/lib/src/git_inputs/gix_backend.rs
  - evidence-client/lib/src/git_inputs/identity.rs
  - evidence-client/lib/src/git_inputs/just.rs
  - evidence-client/lib/src/git_inputs/ls_tree.rs
  - evidence-client/lib/src/git_inputs/objects.rs
  - evidence-client/lib/src/git_inputs/policy.rs
  - evidence-client/lib/src/keys.rs
  - evidence-client/lib/src/qualification.rs
  - evidence-client/lib/src/qualification/mod.rs
  - evidence-client/lib/src/qualification/commands.rs
  - evidence-client/lib/src/qualification/lineage.rs
  - evidence-client/lib/src/qualification/lookup.rs
  - evidence-client/lib/src/qualification/plan.rs
  - evidence-client/lib/src/qualification/resolve.rs
  - evidence-client/lib/tests/l1/main.rs
  - evidence-client/lib/tests/l1/common/mod.rs
  - evidence-client/lib/tests/l1/client_seams.rs
  - evidence-client/lib/tests/l1/documents.rs
  - evidence-client/lib/tests/l1/evaluate.rs
  - evidence-client/lib/tests/l1/input_identity.rs
  - evidence-client/lib/tests/l1/keys.rs
  - evidence-client/lib/tests/l1/parity.rs
  - evidence-client/lib/tests/l1/qualification.rs
  - evidence-client/lib/tests/l1/robustness.rs
  - evidence-client/tests/fixtures/qualification/manifest.json
  - evidence-client/tests/fixtures/robustness/
  - schemas/ci-evidence.yaml
  - scripts/ci/affected_scope.py
  - scripts/ci/gate-input-policy.json
  - .gitattributes
  - evidence-client/tests/fixtures/hosted-cell/
  - evidence-client/tests/fixtures/parity/loader-trailing-whitespace.json
  - evidence-client/tests/fixtures/parity/loader-whitespace-only.txt
docs_updated_during_phase_2:
  - biscuit-hash/README.md
  - docs/dependencies.md
  - docs/cicd/schema-versions.md
  - evidence-client/README.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/fixtures.md
  - evidence-client/docs/dependencies.md
docs_created_during_phase_2:
  - evidence-client/docs/contracts.md
  - evidence-client/docs/input-identity.md
  - evidence-client/docs/qualification.md
  - evidence-client/docs/input-validation.md
skills_files_updated_during_phase_2:
  - .claude/skills/biscuit-hash/library-api.md
  - .claude/skills/rust-devops/ci-cd.md
  - .claude/skills/os/SKILL.md
message_to_agent: |-
  Phase 3 built the R2 transport, append, pending bundles and replay, the host configuration, and retention. Promotion, anchors, and release still return Unimplemented.
  - Read first: evidence-client/docs/{storage,recording,retention}.md, then overview.md.
  - Phase 4 builds on:
    - storage::append::append_record, the one write path (blobs, revision, index). Promotion should call it with a BlobSource that reads the bucket, since a promoted record cites blobs that already exist there.
    - Keys builders, including the rb/maintenance/... keys and parse_index / parse_revision / parse_release_record.
    - EvidenceError::RecordFull, for a merge past 256 KiB.
  - Pending items the next phase owns:
    - Append does not write latest.json. Pointer advancement (same or descendant head only) is still to do.
    - Retention fails closed on any releases/<tag>.json, promotions/, or legacy/ object, because none has a reader yet. When you define promotion_boundary or release_manifest, teach retention/scan.rs to read it and pin what it cites; otherwise every sweep after the first promotion deletes nothing.
    - RetentionRequest::promoted is a caller-supplied set of merged PRs; fill it from completed promotion boundaries.
  - Tests: tests/l1/common/memory.rs is a conditional in-memory store with hooks for scripted interleavings, and tests/l1/common/s3_fake.rs is the loopback S3 fake for wire tests. Reuse both.
  - Keep the Input Robustness Matrix current (docs/input-validation.md plus tests/l1/robustness.rs) for every new document.
  - Worktree notes, unchanged from Phase 2: Phase 3 and the later part of Phase 2 are uncommitted. The staged rename lib/src/qualification.rs -> qualification_old.rs is still in the index and must not be committed. features/2026-11-06-python-retirement/plan.md has an edit from outside this work.
source_files_during_phase_3:
  - Cargo.lock
  - biscuit-hash/lib/src/lib.rs
  - biscuit-hash/lib/src/sha256.rs
  - evidence-client/lib/Cargo.toml
  - evidence-client/lib/src/client.rs
  - evidence-client/lib/src/config.rs
  - evidence-client/lib/src/contracts.rs
  - evidence-client/lib/src/contracts/cell_record.rs
  - evidence-client/lib/src/contracts/maintenance.rs
  - evidence-client/lib/src/error.rs
  - evidence-client/lib/src/keys.rs
  - evidence-client/lib/src/lib.rs
  - evidence-client/lib/src/pending.rs
  - evidence-client/lib/src/pending/manifest.rs
  - evidence-client/lib/src/qualification/lookup.rs
  - evidence-client/lib/src/qualification/mod.rs
  - evidence-client/lib/src/recording.rs
  - evidence-client/lib/src/retention.rs
  - evidence-client/lib/src/retention/classify.rs
  - evidence-client/lib/src/retention/scan.rs
  - evidence-client/lib/src/storage.rs
  - evidence-client/lib/src/storage/append.rs
  - evidence-client/lib/src/storage/r2.rs
  - evidence-client/lib/tests/l1/append.rs
  - evidence-client/lib/tests/l1/common/memory.rs
  - evidence-client/lib/tests/l1/common/mod.rs
  - evidence-client/lib/tests/l1/common/s3_fake.rs
  - evidence-client/lib/tests/l1/documents.rs
  - evidence-client/lib/tests/l1/evaluate.rs
  - evidence-client/lib/tests/l1/keys.rs
  - evidence-client/lib/tests/l1/main.rs
  - evidence-client/lib/tests/l1/pending.rs
  - evidence-client/lib/tests/l1/recording.rs
  - evidence-client/lib/tests/l1/retention.rs
  - evidence-client/lib/tests/l1/robustness.rs
  - evidence-client/lib/tests/l1/transport.rs
  - evidence-client/tests/fixtures/retention/certification-report.json
  - evidence-client/tests/fixtures/robustness/evidence-client-config.json
  - evidence-client/tests/fixtures/robustness/inventory-page.json
  - evidence-client/tests/fixtures/robustness/pending-acknowledgments.json
  - evidence-client/tests/fixtures/robustness/pending-bundle.json
  - evidence-client/tests/fixtures/robustness/retention-certificate.json
  - evidence-client/tests/fixtures/robustness/sweep-manifest.json
  - evidence-client/tests/fixtures/robustness/sweep-pointer.json
  - schemas/ci-evidence.yaml
docs_updated_during_phase_3:
  - docs/cicd/schema-versions.md
  - docs/dependencies.md
  - evidence-client/README.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/dependencies.md
  - evidence-client/docs/input-identity.md
  - evidence-client/docs/input-validation.md
  - evidence-client/docs/qualification.md
docs_created_during_phase_3:
  - evidence-client/docs/storage.md
  - evidence-client/docs/recording.md
  - evidence-client/docs/retention.md
skills_files_updated_during_phase_3:
  - .claude/skills/biscuit-hash/library-api.md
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

### Cross-OS (Windows)

`just cross-check evidence-client --os windows` (build-win), first run: 129
of 131 passed. Two failed, each for its own reason:

- `documents::hosted_proof_documents_bind_to_their_observation`: digest
  mismatch. Phase 1 copied five CR-bearing fixtures but not their `-text`
  rule, so `* text=auto eol=lf` committed them normalized to LF. They are
  `hosted-cell/{completion/completion.json, junit/expected-L1.json,
  observation/observation.json}` and the parity loader inputs
  `loader-trailing-whitespace.json` and `loader-whitespace-only.txt`;
  `git ls-files --eol` showed `i/lf w/crlf`. Every checkout, CI's included,
  would have had the wrong bytes.
  - Fix: `.gitattributes` gains `-text` rules for the client's copies.
    Touching the files makes Git rehash them, so the raw bytes are now a
    visible modification for the commit to pick up. Their contents are
    unchanged.
- `input_identity::the_gix_listing_is_byte_for_byte_git_ls_tree`: `git
  fast-import` failed. Git for Windows defaults `core.protectNTFS=true` and
  refuses the test's backslash and quote names even without a checkout.
  - Fix: the fixture's Git commands pass `-c core.protectNTFS=false`.

Both lessons are new rows in the `os` skill's "Red on one environment only"
table.

After both fixes: `just cross-check evidence-client --os windows` passed
131/131. No observation was published, because the tested tree is the
uncommitted working tree. `biscuit-hash` was not cross-checked: its only
change is a pure-Rust SHA-256 wrapper with no OS-specific code.

### Gates

- Scope calculator, run over the whole phase: both outside commits
  (`658d169d1`, `a7a6db308`) plus the working tree, excluding the edit from
  outside the phase. Result: `packages` = biscuit-hash, evidence-client,
  repo-deps, test-toolkit, darkmatter, sniff; `change_class` = `package`. The
  gates are required. (The prescribed working-tree-only command reported
  only evidence-client and test-toolkit, because part of the phase was
  already committed.)
- `just lint` (evidence-client): passed. `just test`: 134/134 passed, none at
  or above 5 s; the slowest was 0.27 s. `just doctest`: passed.
  `just check-tier-coverage evidence-client`: 0 stranded.
- `biscuit-hash`: `cargo nextest run -p biscuit-hash --all-features`, 69/69
  passed, plus doctests.
- Downstream, using the narrowed cells from the resolved plan, run serially:
  darkmatter 2/2, sniff 2/2, and test-toolkit `ci_workflow_contracts`
  233/233, none slow.
- `repo-deps`: none of its Rust code calls `evidence_client` yet. `cargo
  clippy -p repo-deps --all-targets -D warnings` passed, and
  `--no-default-features` and `--features build-tools` both compile. Its
  Python suites were run by the input-identities subagent
  (`test_affected_scope` 494 OK, `test_local_evidence` 31 OK).
- `just fixtures-check`: parity 297/297 matched. The qualification
  manifest's `sources` hash for `affected_scope.py` had changed again,
  because the merge from `main` edited that file. The corpus was regenerated,
  and only that one entry changed (`cd8261fc…` → `26a32ed7…`); all 1365
  cases are identical.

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

### How the phase ran

Two waves, two foreground subagents each, with disjoint file ownership. The
orchestrator pre-declared each wave's `l1` test modules, so no two agents
edited the same file.

- Wave 2: "Port canonical contracts" (`canonical/`, `contracts/`, `parity`,
  `documents`) and "Port input identities" (`git_inputs/`, `keys`, the policy
  file, `input_identity`, `keys` tests).
- Wave 3: "Resolve observations" (`qualification/`, `client.rs::evaluate`,
  `qualification`, `evaluate`, `tests/l1/common/`) and "Validate document
  inputs" (`docs/input-validation.md`, `robustness`, `tests/fixtures/robustness/`).
- The orchestrator wired the branch digest after Wave 2 and made the
  follow-up fixes after Wave 3 (below), then ran the gates once, with no
  subagent running.

**Outside activity in the worktree.** While the Wave 3 subagents were
running, something outside this session committed this phase's Wave 2 state
and the setup log section (`658d169d1 feat(evidence-client): implement R2
evidence contracts and identities` and `a7a6db308 planning(repo): record
Phase 2 close`), then merged `main` (`3dfdeaf82`). All three are signed by the
author. Two other changes left in the working tree are also not this phase's,
and were left untouched:
- an edit to `features/2026-11-06-python-retirement/plan.md`;
- a staged rename of `lib/src/qualification.rs` to `qualification_old.rs`,
  whose working-tree file is deleted; the module now lives in
  `lib/src/qualification/`, so `qualification_old.rs` should not be committed.

Nothing in this session staged or committed. The frontmatter lists below
cover the whole phase, both the files already committed and the uncommitted
ones.

**Formatting.** The Wave 2 contracts subagent ran `rustfmt` from stdin on
the new files it created, against the rule. Those files are new, so this
creates no merge risk. No other agent and no part of the orchestration ran a
formatter.

### Port canonical contracts

- `canonical/` (`value`, `loader`, `python`): the `Json` value model keeps
  number lexemes and stores strings as WTF-8, so a lone surrogate escape
  survives and re-escapes, while a valid surrogate pair joins into one code
  point, as Python does.
  - `load_strict(bytes, max_bytes)` is iterative, with depth 1,000 and a
    4,300-digit integer bound. Problems carry a code, an RFC 6901 pointer,
    and a message; the codes are the Worker's, plus `document-too-large`.
  - `canonical`, `identity`, and `observation_identity` match
    `schema.py`'s byte for byte, including Python `repr(float)`.
- `contracts/`: the original-generation validators (`original.rs`), the v2
  receipt to v3 collection adapter (`adapter.rs`, with an injected report
  reader), and the structural checks of the completion record and expected
  listing (`proofs.rs`).
- New version-1 documents use one `Document` trait, which reads the version
  before any field and refuses unknown fields: `CellRecord` (original groups,
  command groups, attachments, the 262,144-byte bounds, deterministic order,
  identical-only dedupe), `CommandObservation`/`CommandGroup` (rule 27),
  `Attachment` with explicit `Unavailable`, `CellIndex`, `MainPointer`, and
  `AttachmentManifest`.
  - `Attachment::proof()` and `CellRecord::proof_blobs()` yield proof only
    for available, digest-bound bytes.
- Schema descriptions are in `schemas/ci-evidence.yaml` and
  `docs/cicd/schema-versions.md`.
- Tests: `parity` covers all 268 frozen cases in 6 tests, plus a kind guard.
  `documents` has 33 tests (loader robustness, version-first rejection,
  bounds, ordering, unavailable attachments, and command-observation
  bindings).

### Port input identities

- `scripts/ci/gate-input-policy.json` holds the gate-input tables.
  - `affected_scope.py` loads it into the same names and types.
  - `SUITE_OWNER_PATHS` maps the file to `repo-deps`, so a policy edit also
    runs the planner suites.
- `git_inputs/` ports `gate_global_inputs`, `planner_gate_of`,
  `just_sources_at_ref`, `just_gate_inputs` (including the Just recipe parser
  and closure), `gate_input_identity`, and `cell_input_paths`.
  - `gate_input_identity` returns `InputIdentity::{Proved, Unproved}`: a
    missing object never yields a fabricated identity.
  - `GixObjects::open(path)` is the gix `=0.90.0` backend (`sha1`,
    `parallel`). Its ls-tree lines reproduce Git's `core.quotePath` quoting.
  - The policy is embedded with `include_str!` and has a `policy_digest()`.
- `keys`:
  - RFC 3986 segment encoding (periods encoded, no double decode) and the
    filter digest;
  - `InputDescriptor` and `Keys` builders for the object layout;
  - `branch_digest(source_repository_id, branch)`, wired by the orchestrator
    and tested against Python-computed digests, one of them with a surrogate
    pair.
- Python: `test_local_evidence` 31 OK; `test_affected_scope` 494 OK; the two
  ownership classes were rerun after the `SUITE_OWNER_PATHS` edit (29 OK).
  `just fixtures-check` showed one difference, in the qualification manifest's
  `sources` entry for `affected_scope.py`. The corpus was regenerated and only
  that one key changed; every case file is identical.
- Tests: `input_identity` replays all 278 `gate_input_identity`, 24
  `gate_global_inputs`, and 88 `cell_input_paths` cases, and compares gix
  output with `git ls-tree` on `fast-import`-built temporary repositories
  (mode change, symlink, missing path, quoted Unicode path, and a recipe
  reached through a Just module). `keys` has 8 tests.

### Resolve observations

- `qualification/` (`plan`, `resolve`, `lineage`, `commands`, `lookup`):
  - `Plan::from_bytes`/`from_value` validates strictly only the plan fields
    qualification reads.
  - `VerificationRequest` owns the plan, repository, head, and scope.
  - `decide()` is the storage-independent resolver, a port of `verify_cells`,
    `_resolve`, `blocking_evidence`, `_observation_refusal`, and the legacy
    v1 reader.
  - Also ported: `merge_observations` and `retry_predecessor`, plus
    `resolve_command_proofs`, the separate rule-27 readiness path.
- `EvidenceClient::evaluate` is built. It uses point lookups only:
  `main/`, plus the PR number and the source-branch digest for a forge-verified
  same-repository PR, the legacy exact-tree probe after modern evidence fails
  to pass, and the four-environment probe for a narrowed cell. Blobs are
  verified by digest and cached within one evaluation. Every consulted index
  ETag (or its absence) is recorded and rechecked, with re-evaluation bounded
  to 3 rounds.
  - The other five operations still return `Unimplemented`.
- Replay through the public resolver, all matching with no exclusions:
  `verify_cells` 374, `blocking_evidence` 5, `_resolve` 1,
  `_observation_refusal` 4, `merge_observations` 115, `retry_predecessor` 4.
  The `EXCLUDED` guard list is empty.
- Tests labeled as new behavior (not parity) cover the corpus's gaps:
  - a check is covered only by its passing L1, and a check with dependents
    or a cell with companions is never reused;
  - a retry supersedes only within its original collection group;
  - rule 27: a missing completion record, dependent half, or companion
    identity cannot satisfy a gate; a dependent check proves only its exact
    head; and command evidence never broadens normal reuse.
  - `evaluate` has 12 tests over a scripted store whose `list_page` panics.

### Validate document inputs

- `evidence-client/docs/input-validation.md`: the default outcome, the
  loaders (JSONL, JUnit XML, and inspection JSONL marked **planned**), the
  shared validators, and the field-to-validator map in the plan's four
  groups, each row citing its test. Operational-state fields are listed as
  **planned**, with their rules.
- `tests/fixtures/robustness/`: control documents. `robustness` holds about
  232 one-edit cells in 15 tests; each table starts from an unedited control.
  The new collection, receipt, and completion-record cells were checked
  against `schema.py` (all matched).
- Library defects found and fixed, each with a regression test that failed
  before the fix:
  - a malformed `status.json` `dependents` read as an empty list;
  - an unrepresentable hosted `attempt` skipped its completion binding;
  - `MainPointer.inputs` was not checked to be a descriptor;
  - `Attachment.observation_id` accepted any string;
  - `CellRecord` skipped non-Unicode report paths, proof digests, and test
    filters, and oversized byte counts.

### Orchestrator follow-ups after Wave 3

- **A narrowed run could stand in for a whole-tier cell.**
  `qualification/resolve.rs` read `test_filter` through `as_str`, so a
  non-empty filter that is not valid Unicode (a lone surrogate, which the
  frozen validator accepts) read as "not narrowed". Python narrows on
  `bool(cell.get("test_filter"))`.
  - Fix: `Entry::is_narrowed` decides narrowing by presence, and a narrowed
    entry whose filter cannot be named stands in for no plan cell.
    `retry_predecessor`'s whole-tier peer test also decides by presence.
  - Regression test:
    `qualification::new_a_filter_that_is_not_unicode_still_narrows_and_covers_no_full_tier_cell`.
    With the fix reverted the cell was `Accepted`; with it, the test passes.
- **An oversized report byte count read as 0.** `ReportReference.bytes`
  coerced a count too large for u64 to 0, so an empty report with the empty
  digest matched it, where Python's `len(content) != report["bytes"]`
  refuses.
  - Fix: `bytes` is now `Option<u64>`.
  - Regression test:
    `qualification::new_a_report_byte_count_past_u64_matches_no_bytes`.
    It failed with the old coercion and passes with the fix.
- **The gate-input policy is read by the strict loader.**
  `GateInputPolicy::from_bytes` refuses duplicate keys, trailing content,
  unknown members (other than `$comment`), a version other than the integer
  1, and wrong-shaped lists or tables, each with a located `invalid-policy`
  problem. The library's normal `serde_json` dependency is removed (it stays
  a dev-dependency).
  - `robustness::robustness_gate_input_policy_fields` replaces the earlier
    "the shipped bytes load strictly" check: a control row, a shape walk
    through the shared list validator, one wiring cell per other member, and
    the duplicate-key and trailing-content document shapes.
- `docs/input-validation.md`'s "Plans and requests" section is filled from
  the qualification validator. Stale `serde_json` mentions were removed from
  both dependency pages.

### Requirement → test mapping

| Requirement | Tests (all L1 `evidence-client`, `tests/l1/`) |
| --- | --- |
| frozen canonical bytes, IDs, adapter, loader refusals, and problem strings (rule 4) | `parity::*` (268 cases) |
| lossless loader robustness (matrix "Document loaders") | `documents::loader_*`, `robustness::*` loader wiring |
| new documents: version first, unknown fields, bounds, ordering, unavailable attachments, command bindings (rules 5–7, 27) | `documents::*`, `robustness::robustness_record_*`, `robustness_command_*` |
| SHA-256 feature | `biscuit-hash` `sha256::tests::*` and its doctest |
| committed-input identity and recipe closure, exactly as Python computes them (rule 9) | `input_identity::every_frozen_*` (390 cases), `the_gix_listing_is_byte_for_byte_git_ls_tree`, `a_mode_change_moves_the_identity_and_ancestry_follows_history`, `recipes_reached_through_a_just_module_enter_the_identity` |
| missing objects leave equivalence unproved | `input_identity::an_unavailable_object_leaves_the_identity_unproved` |
| shared policy: one file, digest, strict load | `input_identity::the_policy_is_the_shared_file_and_its_digest_covers_its_bytes`, `robustness::robustness_gate_input_policy_fields` |
| key encoding, layout, filter and branch digests (rule 8) | `keys::*` |
| unchanged qualification decisions (rules 10–12) | `qualification::verify_cells_replay_00..09`, `blocking_evidence`, `_resolve`, `observation_refusal_replays`, `merge_observations_replays`, `retry_predecessor_replays`, guard `every_replayed_entry_point_is_covered_by_its_chunks` |
| a retry cannot cross original groups | `qualification::new_a_retry_supersedes_only_within_its_own_collection_group` |
| check/L1, dependent seams, companions | `qualification::new_a_check_*`, `new_a_cell_running_companion_suites_is_never_reused` |
| command proofs are a separate path (rule 27) | `qualification::new_rule_27_*` |
| point lookups, PR key set, freshness, distinct storage failures, legacy and narrowed probes, empty no-op, invalid input before any call | `evaluate::*` |
| plan and request field shapes | `qualification::robustness_*` |
| narrowing by presence, and an oversized byte count | `qualification::new_a_filter_that_is_not_unicode_*`, `new_a_report_byte_count_past_u64_matches_no_bytes` |

The Input Robustness Matrix applies, because this phase adds readers for
JSON evidence, plans, policy, and R2 documents.
`evidence-client/docs/input-validation.md` is the field-to-validator map.
The code-smell grep (`#[serde(default)]`, `unwrap_or_default`, `.ok()`,
`filter_map(as_str)`) found the defects listed above. The remaining uses
operate on values that are already validated, format messages, or fail safe.
Two of those are documented, not fixed: `Observation::test_filter()` and
`features()` return `None` for non-Unicode text. Every decision path now
checks presence instead.

## Phase 3

### Setup (orchestrator)

- Seams written before Wave 4 so its two subagents edit disjoint files:
  - `lib/src/storage/append.rs`: the `append_record` signature, `BlobSource`,
    `AppendReceipt`/`AppendOutcome`, and `APPEND_ROUNDS = 5`, as a stub
    returning `Unimplemented`. The transport subagent implements it; the
    pending subagent codes against it.
  - `lib/src/config.rs` (declared in `lib.rs`) for the local protected
    configuration.
  - `tests/l1/common/memory.rs`: a shared conditional in-memory store (R2
    create-only and ETag-match semantics, never-reused ETags, paged
    listings, a call log, and hooks that mutate objects before a call and
    then fail it or lose its response). Interleavings are scripted with it,
    never with sleeps.
  - `l1` modules `append`, `transport`, `pending`, and `recording` declared up
    front.

### How the phase ran

Two waves of two foreground subagents each, with disjoint file ownership;
the orchestrator integrated docs and ran every gate once, with no subagent
running.

- Wave 4: "Implement object transport" (`storage/`, `R2Store`, the append
  protocol, the loopback S3 fake, `append` and `transport` tests,
  `docs/storage.md`) and "Retain pending bundles" (`pending/`, `recording`,
  `config`, `EvidenceClient::append`, the shared input-descriptor function,
  `pending`/`recording`/`robustness` tests, `docs/recording.md`,
  `docs/input-validation.md`).
- Wave 5: "Connect candidate reads" (`qualification/`, `evaluate` tests,
  `docs/qualification.md`) and "Certify safe retention" (`retention/`,
  `contracts/maintenance.rs`, `CollectionGroup::retain`, maintenance keys,
  `retention` tests, the certification report, `docs/retention.md`, schema
  catalog rows).
- One process slip: the retention subagent ran nextest once with
  `--no-fail-fast` early on; it was not repeated and caused no rerun storm.

### Implement object transport

- `storage::r2::R2Store` wraps `object_store` 0.14.2's S3 backend
  (`aws-base`, `reqwest`, `ring`; path style, region `auto`,
  `S3ConditionalPut::ETagMatch`) with its own HTTP connector: reqwest 0.13.2
  on `rustls-no-provider` with an explicit ring `ClientConfig` and WebPKI
  roots. `cargo tree -i aws-lc-rs` finds nothing for either package on any
  target.
- The connector owns retries (5 attempts on transport errors, 429 and 5xx,
  capped exponential jitter at 30 s, `Retry-After` up to 60 s, 60 s
  connect/read timeouts) through an injected `Sleeper`, so tests record the
  delays instead of waiting. `object_store`'s own retries are off.
- It refuses a listing page that is not `ListBucketResult`, lacks
  `IsTruncated`, or is truncated without a token (`Unavailable`), and maps
  401/403 on every class to `Unauthorized`. ETags pass through byte for byte.
- `RequestCounts` reports logical calls and attempts per request class.
- `storage::append::append_record`: blobs create-only (an existing blob is
  streamed once and must match), the merged revision create-only at its
  SHA-256 key (identical bytes reused, different bytes `Integrity`), the
  index created or replaced by ETag with reread-and-merge, at most 5 rounds;
  a lost index response is reconciled by rereading. After the index write
  every cited blob is checked with `HEAD` and a missing one restored from the
  caller's `BlobSource`.
- `latest.json` pointer advancement is not part of append (it needs
  ancestry); it stays **planned**.

### Retain pending bundles

- `recording::record` validates the original v3 collection and every local
  member before staging anything, resolves report/proof paths with
  `FileReference` against an explicit run root (a path native to another
  host is never read here), and builds one target per cell and input
  descriptor. A missing or mismatched local file becomes an explicit
  `Unavailable` attachment: a failure stays recorded, a pass can never prove.
- `qualification::input_descriptors` is now the one function both the reader
  (`lookup.rs`) and the writer call, so they cannot drift.
- `pending::PendingStore` stages under
  `<root>/pending-upload/<segment>/<bundle-id>/` in a temporary sibling,
  flushes, and renames, so a crash leaves no bundle or a complete one. The
  bundle ID is the SHA-256 of the canonical `pending_bundle` manifest, so
  re-recording a run is idempotent. Host report files are copied, never
  moved. Replay locks the bundle (`File::try_lock`; a second replay is
  `Busy`), acknowledges a target only after `append_record` succeeded, and
  removes the bundle only when every target is acknowledged; the
  `pending_acknowledgments` document is replaced atomically.
- `config` reads `EVIDENCE_R2_*` / `EVIDENCE_R2_READ_*` from an injected
  environment, or `~/.rusty-biscuit/evidence-client/config.json` (version-1
  `evidence_client_config`), refusing group/other access or another owner on
  Unix, drvfs under WSL, and an ACL beyond the owner, SYSTEM, and
  Administrators on Windows. Secrets never appear in `Debug`, `Display`, or
  errors.
- `recording::publish` returns the test outcome and the publication outcome
  separately; a publication failure never changes the test result.

### Connect candidate reads

- `lookup.rs` was audited clause by clause and needed no change. The new
  tests were checked by temporarily breaking `lookup.rs` (then restoring it
  byte for byte): skipping absent keys in the freshness recheck, removing the
  per-evaluation blob cache, and probing legacy receipts after a pass each
  made a test fail.
- Documented, not changed: the frozen legacy reader credits every requested
  cell of its environment, so a narrowed cell with no evidence can come back
  `Rejected (narrowed-mismatch)` instead of `Missing` when a sibling
  full-tier cell triggers the probe. The cell runs either way, and the
  parity corpus pins the behavior.

### Certify safe retention

- `EvidenceClient::certify_retention` runs a sweep or a pull-request-close
  cleanup: complete paged listings, classification with the resolver's
  order, compaction by index CAS (an index is never deleted; an empty
  compacted record stays), create-only grace copies under
  `superseded/<date>/`, orphan-revision classification across two sweeps,
  and blob deletion only for blobs unreferenced, with the same ETag, in two
  complete sweeps at least 24 hours apart.
- Before deleting, it rechecks every consulted version and re-lists
  `releases/`; a change recalculates (3 rounds, then `Unavailable`). Any
  partial listing, unreadable record, or document without a reader yet
  (`releases/<tag>.json`, `promotions/`, `legacy/`) cancels deletion.
- New version-1 documents: `sweep_manifest`, `sweep_pointer`,
  `inventory_page` (content-addressed, 1 MiB pages), and
  `retention_certificate`, under `rb/maintenance/`.
- The machine-readable retention certification report is
  `evidence-client/tests/fixtures/retention/certification-report.json`; a
  guard test fails if a scenario lacks its test or a scenario test is
  missing from the report.

### Orchestrator follow-ups

- **An oversized merge read as a transient outage.** `append_record`
  reported it as `Unavailable`, which tells a caller to retry, though no
  retry can succeed. Added `EvidenceError::RecordFull { key, reason }`
  (exit 7); `append::a_merge_over_the_revision_limit_fails_before_the_index_is_replaced`
  now asserts it, and `docs/storage.md` says so.
- **Hashing went around `biscuit-hash`.** The transport added `sha2`
  directly for streamed blob hashing. Added `biscuit_hash::Sha256Hasher`
  (incremental, in the existing `sha256` feature, with a doctest), switched
  `ObjectBody::sha256` to it, and removed the direct `sha2` dependency. The
  `biscuit-hash` skill's `library-api.md` lists it.
- Schema catalog: `pending_bundle`, `pending_acknowledgments`, and
  `evidence_client_config` added to `schemas/ci-evidence.yaml` and
  `docs/cicd/schema-versions.md` (the retention subagent added its own).
- Docs integrated: `overview.md` (operations and module status, links),
  `storage.md` (sweeps no longer planned), `input-identity.md` (maintenance
  keys), both dependency pages, and the README.

### Gates

All run once, after both waves, with no subagent running (load average
4.9 at the start, on a 16+ core host).

- `just test` (evidence-client): 248 tests, 248 passed; "none at or above
  5.0s". The slowest was ~1.0 s
  (`pending::replay_after_a_crash_between_the_store_and_the_acknowledgment`,
  macOS fsync).
- `just lint` (evidence-client): clean for both packages.
- `just check-tier-coverage evidence-client`: 0 stranded.
- `biscuit-hash` (changed directly): `cargo nextest run -p biscuit-hash
  --all-features` 69 passed; doctests 20 passed, including the new
  `Sha256Hasher` example.
- Dependent `repo-deps`: `cargo check -p repo-deps --features local-tools`
  compiles. Its tests do not exercise the changed symbols (it only links the
  library), so they were not run.
- `darkmatter`: the retention subagent ran
  `meta_schema_repo_schemas::repo_root_schemas_all_classify_as_standalone_schemas`
  after the last `schemas/ci-evidence.yaml` edit; it passed.
- Cross-OS (Windows ACLs, file locks, and directory fsync carry OS risk):
  `just cross-check evidence-client --os windows` passed, 243 tests, none at
  or above 5 s. It ran the Windows-only ACL test; the Unix-only permission
  tests do not compile there. No windows observation was published, because
  the tested tree is the uncommitted working tree.
- Scope calculator: `git status --porcelain --untracked-files=all | awk
  '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gives
  `packages` = `biscuit-hash, evidence-client, test-toolkit, darkmatter,
  sniff` and `change_class` = `package`, so the gates were required (and
  ran). `test-toolkit`, `darkmatter`, and `sniff` come from earlier phases'
  uncommitted edits (`.claude/skills/os/SKILL.md`, `.gitattributes`) and the
  shared schema file, not from code this phase changed.

### Requirement → test mapping

All L1 tests in `evidence-client`, `tests/l1/`, unless noted.

| Requirement | Tests |
| --- | --- |
| exact wire conditions: `If-None-Match: *`, `If-Match` with the exact ETag, 412/404 → condition failed, path style, region `auto` (rule 3) | `transport::put_create_sends_if_none_match_star_and_returns_the_exact_etag`, `put_match_sends_the_callers_etag_byte_for_byte`, `a_failed_precondition_is_condition_failed_for_both_writes`, `requests_are_path_style_and_signed_for_region_auto`, `a_percent_encoded_segment_is_sent_as_literal_key_bytes` |
| opaque ETags, read limits, distinct errors | `transport::reads_return_the_stores_etag_exactly`, `a_missing_object_is_none_for_get_and_head`, `a_body_past_the_limit_stops_with_malformed`, `refused_credentials_are_unauthorized_for_every_request_class`, `a_401_is_unauthorized_too` |
| bounded retries, backoff, Retry-After, timeouts (rule 7) | `transport::a_503_then_success_is_retried_once_and_counted`, `a_429_is_retried`, `five_503s_exhaust_the_retries_as_unavailable`, `backoff_doubles_from_the_base_and_stops_at_the_cap`, `retry_after_is_honored_up_to_its_cap`, `a_silent_server_times_out_and_is_unavailable` |
| complete pagination, never a short listing read as complete | `transport::a_listing_pages_with_its_continuation_token`, `a_truncated_page_without_a_continuation_is_unavailable_not_complete`, `malformed_listings_are_unavailable`; `retention::paged_listings_are_consumed_to_their_last_page`, `an_erroring_or_truncated_listing_cancels_everything` |
| request accounting; evaluate never lists | `transport::every_request_class_is_counted`, `evaluation_through_the_real_adapter_never_lists` (main, PR, branch, narrowed, legacy); scripted-store `evaluate::*` with a panicking `list_page` |
| ring TLS, no aws-lc, no plain HTTP in production | `transport::the_production_store_builds_its_ring_tls_connector`, `the_production_store_refuses_plain_http`; `cargo tree -i aws-lc-rs` empty |
| append: create, dedupe, merge, conflicts, deterministic revisions, lost responses, index race, contention, oversize, post-index blob restore (rules 8, 11) | `append::*` (23 tests in `append.rs`) |
| durability at every local and network boundary, idempotent bundles, locks, atomic acknowledgments, kept on failure (rule 11) | `pending::a_crash_before_the_staging_rename_leaves_no_bundle`, `recording_the_same_run_twice_is_one_bundle`, `different_bytes_under_a_bundle_id_are_an_integrity_error`, `replay_after_*` (6), `a_crash_between_acknowledgments_keeps_the_previous_state`, `concurrent_replays_of_one_bundle_publish_it_once`, `a_merge_past_the_record_limit_keeps_the_bundle`, `a_blob_deleted_after_the_index_write_is_restored_from_staged_bytes`, `the_host_report_files_are_copied_never_moved` |
| protected configuration and credentials (rule 13) | `pending::a_host_file_readable_by_others_is_refused_and_an_owner_only_one_is_read` (Unix), `a_host_file_behind_a_symbolic_link_or_not_a_file_is_refused` (Unix), `an_invalid_host_file_never_quotes_its_secrets` (Unix), `a_host_file_whose_acl_reaches_beyond_the_owner_is_refused` (Windows, passed on the rig), `drvfs_is_recognized_from_the_mount_table`, `the_variable_families_name_a_writer_or_a_reader`, `variables_outrank_the_host_file_and_an_absent_file_is_no_configuration`, `the_evidence_directory_comes_from_an_injected_environment` |
| recording, native paths, writer keys equal reader keys, test vs publication outcome (rule 25) | `recording::*` (8), including `the_writer_records_under_exactly_the_keys_the_reader_probes` and `a_published_recording_is_accepted_by_evaluate` |
| candidate reads: new failure at an absent PR key, original-digest binding, per-evaluation cache, narrowed and legacy bounds (rule 10) | `evaluate::a_failure_published_at_an_absent_pull_request_key_before_the_recheck_is_seen`, `an_attachment_bound_to_a_digest_the_observation_never_cited_proves_nothing`, `verified_blobs_are_cached_within_one_evaluation_only`, `a_branch_reader_reads_main_and_its_branch_only`, `a_narrowed_pass_from_any_environment_credits_the_narrowed_cell`, `narrowed_evidence_never_credits_a_full_tier_cell`, `a_legacy_pass_never_hides_a_modern_failure`, `a_legacy_probe_for_one_cell_leaves_modern_passes_of_its_environment_accepted`, `a_legacy_receipt_never_credits_a_narrowed_cell` |
| the seven scripted retention interleavings, plus recalculation of stale certificates (rules 19–20) | `retention::scenario_*` (9), listed in `tests/fixtures/retention/certification-report.json` |
| two-sweep deletion, 24 h spacing, grace copies, fail-closed roots, PR close | `retention::two_complete_sweeps_a_day_apart_seal_then_delete_and_blobs_need_two_more`, `a_second_sweep_within_a_day_deletes_nothing`, `an_unreadable_record_or_unknown_pinned_document_cancels_deletion`, `a_stale_certificate_is_recalculated_and_endless_change_is_unavailable`, `the_stored_certificate_manifest_and_pointer_name_each_other`, `a_sweep_compacts_superseded_observations_and_keeps_unresolved_failures`, `closing_an_unmerged_pull_request_keeps_only_its_unresolved_failures`, `a_merged_pull_request_without_a_promotion_acknowledgment_keeps_everything`, `closing_a_pull_request_the_forge_does_not_know_is_invalid` |
| machine-readable certification report | `retention::the_certification_report_lists_every_scenario_and_each_one_exists` |
| 1 MiB pages; subset groups keep their original identity | `documents::inventory_pages_partition_a_list_within_the_bound`, `documents::retaining_a_subset_keeps_the_original_identity_and_validates_the_retry_graph` |
| maintenance keys | `keys::listing_prefixes_and_maintenance_keys_follow_the_layout`, `keys::parsed_keys_round_trip_and_anything_else_is_refused` |
| Input Robustness Matrix for new documents | `robustness::robustness_pending_state_and_host_config_fields` (bundle 24, acknowledgments 6, config 14 cells, plus duplicate-key and trailing content), `robustness::robustness_retention_document_fields` |
| `RecordFull` is distinct from `Unavailable` | `append::a_merge_over_the_revision_limit_fails_before_the_index_is_replaced`, `pending::a_merge_past_the_record_limit_keeps_the_bundle` |
| `Sha256Hasher` equals the one-shot digest | `biscuit-hash` doctest on `Sha256Hasher` |

The Input Robustness Matrix applies, because this phase adds readers for the
pending bundle, the acknowledgments, the host configuration, the
environment variables, S3 listings, and the maintenance documents. Rows are
in `evidence-client/docs/input-validation.md`. The code-smell grep
(`#[serde(default)]`, `unwrap_or_default`, `.ok()`, `filter_map(as_str)`)
found one defect: an unsorted member list in a bundle was checked by
binary search and reported members as missing. Bundle validation now stops
before its membership checks when the list is unsorted. The certificate's
self-digest was moved from a silent default to an `expect`. The remaining
uses are the key parsers, which return `Option` by design, and sets that are
empty by meaning.

### Not done in this phase (by plan)

- `latest.json` pointer advancement (needs ancestry; maintenance and
  promotion in Phase 4).
- Producer JSONL and JUnit XML loaders, and lint/check command observations
  in bundles: hosted ingestion and callers, Phase 5.
- CLI commands for record, replay, and retention: callers, Phase 5.
- Promotion acknowledgments that fill `RetentionRequest::promoted`, and
  readers for release manifests, promotion boundaries, and legacy envelopes
  (until they exist, any such object cancels deletion).
- The bucket lifecycle rule that expires `superseded/` (operator, Phase 6).
