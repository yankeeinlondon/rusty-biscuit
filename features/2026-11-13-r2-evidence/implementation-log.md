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
  - test-toolkit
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
  - |-
    Promotion needs four more forge reads, and they are required methods of the
    Forge trait with no defaults: listing merged pull requests page by page, a
    branch's head, a tag's target, and a GitHub Release. A missing
    implementation is then a compile error, not a silent gap. The alternative,
    default methods that return "unavailable", would have spared the five test
    fakes from changing. Undoing it touches lib/src/promotion.rs and those
    fakes.
  - |-
    Promotion is all-or-nothing. A malformed pull-request record, a cited blob
    missing from the bucket, or two pull requests' records that conflict stops
    the whole promotion with an error, and no boundary is written, following the
    rule that any storage error leaves promotion incomplete. The cost is that
    one bad record blocks every later promotion until someone repairs or removes
    it. The alternative is to record such a record as a miss and keep going.
    That is about one error mapping per case in promotion's source reader.
  - |-
    Promotion finds its starting point by listing rb/promotions/ and taking the
    newest boundary whose head is an ancestor of the admitted head. That costs
    one listing and one ancestry check per boundary. The alternative is a
    promotions/latest pointer, which needs a new document and its own
    conditional writes. A boundary that already exists at the head is returned
    as is, even when the request's plan differs; failing on a different plan
    digest would be a one-line change.
  - |-
    Anchors are advanced only for certifications whose event is "schedule", the
    frozen verifier's rule (anchors::CERTIFICATION_EVENT). Before advancing, the
    client rebuilds the certification from the cited plan and requires an exact
    match, which is how gaps and unplanned cells are refused. That requires the
    stored plans to carry their execution, state, and coverage-anchor sections.
    Whole-run validation receipts stay GitHub workflow artifacts, read through
    an injected Actions API, because R2 has no equivalent document yet. If post-
    merge push runs should certify anchors, the change is one constant and its
    tests.
  - |-
    `evidence-client release authorize` exits 1 when authorization is refused
    (stale head, a gap, a missing pass), so a workflow step fails closed.
    `release-ready` follows the general rule instead and exits 0 whether or not
    the release is ready, with the answer in its JSON. The alternative is exit 0
    for both, with callers reading the outcome field; that change is in
    cli/src/release.rs and its tests.
  - |-
    Release pins are laid out per batch. A batch of packages released from one
    head shares one manifest, written byte for byte under every tag. Record
    snapshots and pin pages live only under the lead tag (first in sort order),
    at rb/releases/<lead tag>/<package>/<environment>/<gate>/<inputs>/<record
    sha256>.json. The digest segment was added after integration, so that a
    record that changes between pinning and the final check can be pinned again
    rather than colliding. The alternative, one manifest and snapshot set per
    tag, multiplies writes by batch size. Changing it touches keys.rs,
    release/authorize.rs, retention's pin scan, and their tests.
  - |-
    The CLI has its own GitHub forge (cli/src/forge.rs, reading GITHUB_TOKEN or
    GH_TOKEN and an https-only GITHUB_API_URL) for release reads. It does not
    read pull requests yet, so EvidenceError::Unimplemented was kept rather than
    deleted when the last library operation landed, as an earlier decision had
    planned. Phase 5 callers fill in the pull-request reads.
  - |-
    Retention no longer takes the set of promoted pull requests from its caller.
    Closing a pull request now reads completed promotion boundaries itself, and
    a malformed boundary cancels deletion with a reason. A valid boundary keeps
    nothing alive: the observations it promoted live on in main's own records,
    so keeping the pull-request revisions it read would mean a merged pull
    request is never cleaned. Leftover pins from an authorization refused after
    pinning are kept, and their blobs counted, rather than blocking retention
    forever. The alternatives are to keep the source revisions a boundary names
    (a few lines in retention) and to restore the caller-supplied set.
  - |-
    The planner's release mode adds an optional release_scope field to the
    existing resolved-plan version 7 (the packages, the ineligible packages, and
    the environments without cells), following the precedent of other optional
    plan fields, instead of bumping the plan version or wrapping the plan.
    Packages not enabled for release are dropped from the plan and reported, not
    refused. Gaps and consumers are read from the existing policy_gaps,
    reverse_dependencies, and dependents fields. The input is a versioned
    release_packages object, not a bare array. Reversing the field choice is
    about an hour of schema, docs, and tests.
  - |-
    Until Phase 5 rewires the workflows, `release_path.py select publish` always
    skips. Merging a release proposal therefore publishes nothing in the
    meantime, rather than publishing through the old proposal trigger.
    Distribution's R2 proof is read from `evidence-client release record-
    result`, because the planned `release distribution-proof` command does not
    exist yet. The bootstrap proof's workflow path, job names, artifact name,
    and certificate fields are new names, marked planned in the docs.
    .github/distribution/rollout.json gains two pending records for the client
    (approval, bootstrap), and docs/deployment.yaml still lists the client as
    unapproved. The alternative was to keep the old trigger working until Phase
    5, leaving two publication paths alive at once.
  - |-
    The evidence authority's readings. With no storage configured, or with no rb/control/cutover.json in
    the bucket, every caller stays on the Git-note path; any read or validation failure reads as
    "paused" (reuse nothing, publish nothing, keep recorded work locally), never "notes" or "r2". The
    plan names the three states but not what an absent or unreadable document means. Alternatives: treat
    an unreadable document as "notes" (risks reactivating the old path after cutover) or as an error
    that stops the caller (a bucket outage would then block pushes). Changing it means editing
    migration::read_authority, its 6 tests, scripts/ci/evidence_client.py's authority(), and
    docs/cutover.md. A related choice: ci-push reads an unusable storage configuration as paused, and
    ci.yml's scope step reads an unset AUTHORITY as paused.
  - |-
    Hosts publish to the branch prefix only. The hook writes every run to branches/<digest of the pushed
    branch>, never prs/<n>, so it needs no GitHub lookup before the pull request exists; readers of a
    pull request read main, the pull request, and the branch digest. Pushes to main or to another
    repository withhold publication. Alternative: look up an open pull request and write prs/<n> (one
    GitHub call per push, and a pre-push run cannot match the pull request's head yet). Changing it is
    local to scripts/ci-push/evidence.rs and its bucket tests.
  - |-
    Scope receipts stay outside the cutover. scope-record and scope publication in ci-push still run
    through Python and refs/notes/ci-local/scope, and ci.yml's scope-verify stays on Python; the Rust
    scope-record/scope-verify commands exist and match Python byte for byte but no caller uses them yet.
    evidence-client scope-verify --scope-out writes the receipt's recorded scope projection instead of
    recomputing it with affected_scope.legacy_scope_document, because recomputing would be a second
    planner calculation. Alternative: switch callers now and add a projection mode to affected_scope.py.
    The switch is small and belongs with Phase 8's consolidation.
  - |-
    ci-push still produces its receipt with Python's local_evidence.py record-cells, then records and
    publishes it in-process. A Rust port of the staging (recording::staged) now exists, and the CLI's
    record-cells prints a bundle document {"bundle","test"} rather than the old receipt, with publish-
    receipt --kind hook reading that document. Switching ci-push to the Rust staging is a few lines in
    scripts/ci-push/evidence.rs.
  - |-
    Coverage anchors may be certified by push runs as well as schedule runs.
    anchors::CERTIFICATION_EVENT became CERTIFICATION_EVENTS = [push, schedule], because Windows and
    WSL2 now run after merge. Python's validate_certification already accepts any event and no frozen
    case uses push. anchors read gained --event (default schedule) so the post-merge run reads the
    environments a push proves. Reverting is one constant and two tests, but the post-merge workflow
    would then never advance an anchor.
  - |-
    The release commands (release ready, authorize, record-result, reconcile, distribution-proof) do not
    check the evidence authority. A release manifest is the release path's own immutable record, and
    distribution-proof refusing under notes would break recovery of historical releases (distribution.py
    treats exits other than 0/1 as errors and would never fall back to the legacy proposal). Under notes
    these commands fail anyway for lack of storage. Adding the check is one line per command plus one
    test.
  - |-
    Windows and WSL2 now run on every push to main (environments.json events), in ci.yml's push run
    under a shared queue group (ci-post-merge, no cancellation), instead of a separate post-merge
    workflow. Certification and release run in evidence-ingest.yml after that run's evidence is
    ingested. Under notes, publish-observations now also publishes on push. Alternatives: a dedicated
    post-merge.yml (cleaner job graph, but duplicates ci.yml's fan-out), or keeping Windows/WSL2 nightly
    until cutover (the plan moves them in this phase). Expect the policy digest change to force one full
    anchor recovery after cutover.
  - |-
    hosted ingest writes main runs at the plan's head when it is later than the run head GitHub reports.
    Because a queued push or nightly run rereads main's tip at admission, its plan can name a newer
    commit; that head is accepted only for a main run, only when it descends from the reported head, is
    still main's history, and GitHub's tree for it matches. An archive with no GitHub digest is accepted
    with the computed digest (verified_by_github: false). Exit 1 from hosted ingest (a refused run such
    as a fork's) and from release reconcile (something needs publication) are notices, not job failures.
    Alternatives: accept only GitHub-reported heads (queued runs' evidence would then be rejected),
    reject digest-less archives, or fail the jobs.
  - |-
    Rig legs are certified by running scripts/ci/completion.py from the Rust publish-receipt --kind rig
    (via python3, or BISCUIT_PYTHON), rather than porting about 900 lines, so the rig path still needs
    Python on the host. Under paused, cross-check.sh still calls publish-receipt, which retains the leg
    as a pending bundle (exit 4), and ci-seed still runs every owed leg. A full port of completion.py
    would remove the Python dependency.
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
source_files_during_phase_4:
  - Cargo.lock
  - .github/ci/schemas/contract.json
  - .github/distribution/rollout.json
  - release-plz.toml
  - schemas/ci-evidence.yaml
  - scripts/ci/affected_scope.py
  - scripts/ci/distribution.py
  - scripts/ci/release_path.py
  - scripts/ci/schema.py
  - scripts/ci/test_affected_scope.py
  - scripts/ci/test_distribution.py
  - tools/test-toolkit/tests/ci_workflow_contracts.rs
  - tools/test-toolkit/tests/fixtures/release_path/driver.py
  - evidence-client/justfile
  - evidence-client/cli/Cargo.toml
  - evidence-client/cli/src/forge.rs
  - evidence-client/cli/src/main.rs
  - evidence-client/cli/src/release.rs
  - evidence-client/cli/tests/l1/main.rs
  - evidence-client/cli/tests/l1/release.rs
  - evidence-client/lib/src/anchors.rs
  - evidence-client/lib/src/anchors/certify.rs
  - evidence-client/lib/src/anchors/coverage.rs
  - evidence-client/lib/src/client.rs
  - evidence-client/lib/src/contracts.rs
  - evidence-client/lib/src/contracts/anchor_envelope.rs
  - evidence-client/lib/src/contracts/promotion_boundary.rs
  - evidence-client/lib/src/contracts/release_manifest.rs
  - evidence-client/lib/src/keys.rs
  - evidence-client/lib/src/promotion.rs
  - evidence-client/lib/src/release.rs
  - evidence-client/lib/src/release/authorize.rs
  - evidence-client/lib/src/release/publication.rs
  - evidence-client/lib/src/release/readiness.rs
  - evidence-client/lib/src/retention.rs
  - evidence-client/lib/src/reuse.rs
  - evidence-client/lib/src/storage.rs
  - evidence-client/lib/src/storage/plans.rs
  - evidence-client/lib/src/storage/pointer.rs
  - evidence-client/lib/tests/l1/anchors.rs
  - evidence-client/lib/tests/l1/client_seams.rs
  - evidence-client/lib/tests/l1/documents.rs
  - evidence-client/lib/tests/l1/evaluate.rs
  - evidence-client/lib/tests/l1/keys.rs
  - evidence-client/lib/tests/l1/main.rs
  - evidence-client/lib/tests/l1/promotion.rs
  - evidence-client/lib/tests/l1/qualification.rs
  - evidence-client/lib/tests/l1/recording.rs
  - evidence-client/lib/tests/l1/release.rs
  - evidence-client/lib/tests/l1/retention.rs
  - evidence-client/lib/tests/l1/robustness.rs
  - evidence-client/lib/tests/l1/transport.rs
  - evidence-client/tests/fixtures/qualification/manifest.json
  - evidence-client/tests/fixtures/release-plan/capture.py
  - evidence-client/tests/fixtures/release-plan/plan.json
  - evidence-client/tests/fixtures/release-plan/release-packages.json
  - evidence-client/tests/fixtures/retention/certification-report.json
docs_updated_during_phase_4:
  - .github/ci/schemas/README.md
  - docs/cicd/schema-versions.md
  - docs/dependencies.md
  - docs/distribution.md
  - docs/releases.md
  - docs/topics/ci-cd.md
  - evidence-client/README.md
  - evidence-client/docs/contracts.md
  - evidence-client/docs/dependencies.md
  - evidence-client/docs/input-identity.md
  - evidence-client/docs/input-validation.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/qualification.md
  - evidence-client/docs/retention.md
  - evidence-client/docs/storage.md
docs_created_during_phase_4:
  - docs/cicd/release-planning.md
  - evidence-client/docs/anchors.md
  - evidence-client/docs/promotion.md
  - evidence-client/docs/release.md
  - evidence-client/tests/fixtures/release-plan/README.md
skills_files_updated_during_phase_4:
  - .claude/skills/rust-devops/ci-cd.md
  - .claude/skills/rust-devops/SKILL.md
source_files_during_phase_5:
  - .github/ci/environments.json
  - .github/workflows/_package-ci.yml
  - .github/workflows/_wsl-ci.yml
  - .github/workflows/ci.yml
  - .github/workflows/distribute-binaries.yml
  - .github/workflows/evidence-ingest.yml
  - .github/workflows/evidence-maintenance.yml
  - .github/workflows/release-plz.yml
  - .github/workflows/release-publication.yml
  - Cargo.lock
  - evidence-client/cli/src/actions.rs
  - evidence-client/cli/src/forge.rs
  - evidence-client/cli/src/hosted.rs
  - evidence-client/cli/src/main.rs
  - evidence-client/cli/src/maintenance.rs
  - evidence-client/cli/src/operator.rs
  - evidence-client/cli/src/producers.rs
  - evidence-client/cli/src/readers.rs
  - evidence-client/cli/src/release.rs
  - evidence-client/cli/src/reuse_actions.rs
  - evidence-client/cli/src/support.rs
  - evidence-client/cli/tests/l1/cutover.rs
  - evidence-client/cli/tests/l1/hosted.rs
  - evidence-client/cli/tests/l1/main.rs
  - evidence-client/cli/tests/l1/maintenance.rs
  - evidence-client/cli/tests/l1/producers.rs
  - evidence-client/cli/tests/l1/readers.rs
  - evidence-client/cli/tests/l1/release.rs
  - evidence-client/justfile
  - evidence-client/lib/Cargo.toml
  - evidence-client/lib/src/anchors.rs
  - evidence-client/lib/src/anchors/certify.rs
  - evidence-client/lib/src/contracts.rs
  - evidence-client/lib/src/contracts/cutover_state.rs
  - evidence-client/lib/src/error.rs
  - evidence-client/lib/src/git_inputs/gix_backend.rs
  - evidence-client/lib/src/hosted.rs
  - evidence-client/lib/src/inspection.rs
  - evidence-client/lib/src/keys.rs
  - evidence-client/lib/src/lib.rs
  - evidence-client/lib/src/migration.rs
  - evidence-client/lib/src/qualification/decision.rs
  - evidence-client/lib/src/qualification/mod.rs
  - evidence-client/lib/src/recording.rs
  - evidence-client/lib/src/recording/staged.rs
  - evidence-client/lib/src/release.rs
  - evidence-client/lib/src/release/readiness.rs
  - evidence-client/lib/src/release/reconcile.rs
  - evidence-client/lib/src/scope.rs
  - evidence-client/lib/tests/l1/anchors.rs
  - evidence-client/lib/tests/l1/client_seams.rs
  - evidence-client/lib/tests/l1/cutover.rs
  - evidence-client/lib/tests/l1/hosted.rs
  - evidence-client/lib/tests/l1/main.rs
  - evidence-client/lib/tests/l1/producers.rs
  - evidence-client/lib/tests/l1/readers.rs
  - evidence-client/lib/tests/l1/release.rs
  - evidence-client/tests/fixtures/hosted/
  - evidence-client/tests/fixtures/qualification/
  - just/ci-local.just
  - scripts/Cargo.toml
  - scripts/ci-plan-render.rs
  - scripts/ci-plan-tests.rs
  - scripts/ci-push/bucket.rs
  - scripts/ci-push/evidence.rs
  - scripts/ci-push/host.rs
  - scripts/ci-push/integration/launcher.rs
  - scripts/ci-push/integration/push.rs
  - scripts/ci-push/mod.rs
  - scripts/ci-push/review.rs
  - scripts/ci-push/tests/bucket.rs
  - scripts/ci-push/tests/mod.rs
  - scripts/ci-push/tests/orchestration.rs
  - scripts/ci-rollup-tests.rs
  - scripts/ci-rollup.rs
  - scripts/ci/affected_scope.py
  - scripts/ci/distribution.py
  - scripts/ci/evidence_client.py
  - scripts/ci/release_path.py
  - scripts/ci/seed.py
  - scripts/ci/test_affected_scope.py
  - scripts/ci/test_ci_local.py
  - scripts/ci/test_cross_check.py
  - scripts/ci/test_distribution.py
  - scripts/ci/test_evidence_client.py
  - scripts/ci/test_seed.py
  - scripts/cross-check.sh
  - tools/test-toolkit/tests/ci_workflow_contracts.rs
  - tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_5:
  - CLAUDE.md
  - .github/ci/README.md
  - docs/cicd/release-planning.md
  - docs/cicd/schema-versions.md
  - docs/dependencies.md
  - docs/distribution.md
  - docs/releases.md
  - docs/topics/ci-cd.md
  - evidence-client/README.md
  - evidence-client/docs/anchors.md
  - evidence-client/docs/dependencies.md
  - evidence-client/docs/fixtures.md
  - evidence-client/docs/input-validation.md
  - evidence-client/docs/overview.md
  - evidence-client/docs/promotion.md
  - evidence-client/docs/recording.md
  - evidence-client/docs/release.md
  - evidence-client/docs/retention.md
docs_created_during_phase_5:
  - docs/cicd/evidence-ingestion.md
  - evidence-client/docs/cli.md
  - evidence-client/docs/cutover.md
  - evidence-client/docs/hosted.md
  - evidence-client/docs/inspection.md
  - evidence-client/docs/scope.md
skills_files_updated_during_phase_5:
  - .claude/skills/rust-devops/SKILL.md
  - .claude/skills/rust-devops/ci-cd.md
message_to_agent: |-
  Phase 5 wired every caller behind the evidence authority (evidence-client/docs/cutover.md): with no storage configured, or no rb/control/cutover.json, everything runs the old Git-note path, and that is what CI does today. Every CLI command in the plan's fixed list now exists except import-notes, export-notes, and the operator writes (pause/activate), which belong to the migration. evidence-client/docs/cli.md is accurate to the code. Read it, plus docs/cicd/evidence-ingestion.md and the Phase 5 log, before Phase 6.
  - Phase 6 must provide what the r2 workflow jobs already call: .github/actions/setup-evidence-client/ (puts evidence-client on PATH), .github/ci/evidence-client-pin.json, the evidence-writer environment (main only, four EVIDENCE_R2_* secrets), and the four EVIDENCE_R2_READ_* repository secrets. Every r2 job is guarded so a missing action or pin never fails a notes run; grep the workflows for setup-evidence-client.
  - distribute-binaries.yml has no --bootstrap-certificate path yet (Phase 6's bootstrap).
  - Windows and WSL2 now run on every push to main; the nightly is recovery plus publication reconciliation. CLAUDE.md's CI Structure section says so.
  - Gotchas: editing scripts/ci or .github/ci/environments.json changes the qualification corpus (python3 -I evidence-client/tests/fixtures/qualification/capture.py, about 3 minutes; just fixtures-check). The planner suites (test_affected_scope, test_evidence_reuse) take over 10 minutes together, so run them in the background with a long timeout. cli/src/actions.rs (hosted ingest) and cli/src/reuse_actions.rs (reuse check) are two small GitHub Actions clients that could be merged.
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

## Phase 4

### Setup (orchestrator)

- Phase 3 is committed (`d8ca603ba`); the working tree was clean at the
  start, so the uncommitted-tree notes from earlier phases no longer apply.
- Seams written before Wave 6 so its subagents edit disjoint files:
  - `Forge` (in `lib/src/promotion.rs`) gains four reads:
    `merged_pull_requests` (paged, cursor passed back verbatim),
    `branch_head`, `tag_target`, and `release`, with `PullRequestPage` and
    `ReleaseFacts`. They are required trait methods, not defaults, so a
    production forge cannot silently lack one; the five existing test fakes
    answer them with `Unavailable`.
  - `EvidenceClient::{promote, release_ready, authorize_release}` delegate to
    `promotion::promote`, `release::ready`, and `release::authorize`; the
    client's fields are `pub(crate)` so a module can add its own
    `impl EvidenceClient` block.
  - `contracts/{promotion_boundary, anchor_envelope, release_manifest}.rs`
    are declared and glob-re-exported, one file per owner.
  - `Keys::plan` (`rb/plans/sha256/<sha256>`) and `storage::plans::{put_plan,
    get_plan}`, the content-addressed plan store anchors and releases cite.
  - `retention::scan` is `pub(crate)` so other modules reuse `read` and
    `put_content_named`.
  - `l1` modules `promotion`, `anchors`, and `release` declared up front.

### How the phase ran

- Wave 6 (promotion, anchors, release readiness) and the Python half of
  Wave 7 ("Add release planning", which reads no Rust) ran as four parallel
  subagents with disjoint files. They started in the background, not the
  foreground as intended, and the orchestrator waited for all four in-turn
  before going on. A second round of two parallel foreground subagents
  followed: Rust integration follow-ups, and "Adapt publication
  execution", which needed the authorization contract `docs/release.md`
  had just fixed. The orchestrator ran every gate once, after all
  subagents had finished.

### Implement promotion recovery

- `EvidenceClient::promote(&PromotionRequest)`. The request carries an
  explicit validated plan and cell list (`PromotionRequest::new` or
  `every_cell`). Promotion finds the newest completed ancestor boundary under
  `rb/promotions/` and reads every `Forge::merged_pull_requests` page; a
  repeated cursor is `Unavailable`. It keeps the pull requests whose merge
  commit is an ancestor of H and not of the previous boundary, then reads
  each one's `prs/<n>/` and verified branch keys at every cell's input keys
  at H. A source collection group is promoted only when its committed
  inputs at its original head equal H's. Each outcome is recorded per
  context (`promoted`, `inputs-differ`, `inputs-unproved`). The promotion
  merges into main through `append_record`, with a bucket-backed
  `BlobSource`, and writes `promotions/<H>.json` create-only after every
  candidate. An absent record is a recorded miss. A forge, storage, or
  integrity error leaves no boundary.
- `storage::pointer::advance_pointer` writes `latest.json` by create or
  `If-Match`, only to the same head or a descendant. A writer that loses the
  race rereads and decides again by ancestry, and an unrelated head is
  `Refused`.
- `promotion::covered_pull_requests` is what retention reads.
- Crash replay: six injected crash points each converge to the same main,
  revision, and boundary bytes as an uninterrupted run.

### Preserve coverage anchors

- `anchor_envelope` v1 at `rb/anchors/<environment>.json` holds the
  unchanged v1 certification bytes plus the cited plan digest (the plan is
  stored by `put_plan`) and the cited observation IDs.
  `EvidenceClient::advance_anchor` recomputes the certification with the
  ported `certification_document`, requires it to match, evaluates every
  cited reusable cell on main, and advances by create or `If-Match` only to
  an equal or descendant head.
- `resolve_anchors` turns a missing, invalid, unreadable, non-ancestor, or
  unplaceable anchor into `FullRecovery { reason }`, never an empty range.
  `plan_coverage` ports policy delta and the reopening of inherited cells.
- `reuse` ports `find_validation`/`check_validation` with the 90-minute wait
  on an injected clock and waiter. Whole-run receipts are still GitHub
  workflow artifacts, read through an `ActionsApi` trait.
- Frozen `test_reuse_validation` corpus: 142 of 165 cases ported. Not
  ported: 16 cases of GitHub nightly discovery (R2 replaces it), 6
  `legacy_audits_passed` cases, and one "other run" matrix case that R2 has
  no run ID to bind.

### Implement release readiness

- `release_ready` reads main by point lookup only (no LIST) over the
  canonical release plan and reports, per package and environment, `pass`,
  `fail`, `conflict`, `missing`, `gap`, or `unavailable`. An environment with
  no cells is not ready. Lint is Linux-only. A compile seam counts only
  inside its owning check cell. A narrowed result never stands in for a
  full-tier cell, and an accepted gap never counts. An empty scope is a
  no-op that reads nothing.
- `authorize_release` pins exact record bytes under
  `releases/<lead tag>/.../<inputs>/<sha256>.json` and stores the plan. It
  then rechecks main's tip and every source ETag, with three rounds of
  reevaluation, and creates one immutable `release_manifest` per tag.
  `stale-prepared-release`, recovery of a partly tagged batch, and a tag
  whose Release is missing are all covered. `record_publication` appends
  `publication_result` documents. `publish_release` runs a
  `ReleaseExecutor`, and an ordering test proves no external write happens
  before the pins and a verified authorization.
- CLI: `release-ready`, `release authorize`, `release record-result`, and
  `plan put`, plus the area recipe `just release-ready`. The JSON contracts
  are in `evidence-client/docs/release.md`.

### Add release planning

- `affected_scope.py --release-packages-file` takes a strict
  `release_packages` v1 document, validated before any workspace read. It
  plans all four environments through the existing selection and adds an
  optional `release_scope` (packages, ineligible packages, environments
  without cells) to the v7 plan; `schema.py` validates it. Gaps and
  consumers reuse `policy_gaps`, `reverse_dependencies`, and `dependents`.
- Golden fixture: `evidence-client/tests/fixtures/release-plan/`
  (`capture.py --check`).

### Adapt publication execution

- `release_path.py request` and `publish`: publication runs `evidence-client
  release authorize` through an injectable runner. It validates the
  authorization strictly and cross-checks the head, main's tip, candidates,
  and each previous tag's ancestry, rechecked before each tag operation.
  After each package it calls `release record-result`.
  `publication_candidates` is now the untagged enabled subset at H.
  `APPROVED_RELEASE_SET` adds `evidence-client-cli`, and `release-plz.toml`
  opts it in.
- `distribution.py`: a tagged `publication_proof` (`r2-authorization`,
  `legacy-proposal` in recovery only, and `client-bootstrap` only for
  `evidence-client-cli-v0.1.0`, validated from GitHub facts and never from
  a Release body). The proof is checked again at upload. Each package has
  its own target list (only the client adds the x86_64 MSVC ZIP). The
  client is in `ROSTER`, and it alone is exempt from the `bh` rollout
  prerequisite.
- Because the workflows move in Phase 5, `select publish` now always skips:
  until `release-plz.yml` calls `request`/`publish`, a merge publishes
  nothing.

### Orchestrator follow-ups

- **A release pin could never be re-pinned.** Snapshot keys had no revision
  segment, so a record that changed between pinning and the final check
  collided and failed with `Integrity`, which defeats bounded reevaluation.
  The key now ends in the record's SHA-256.
  `release::a_record_changed_after_pinning_is_pinned_again_beside_the_old_snapshot`
  fails with the old layout and passes with the new one.
- **Retention reads the new documents.** Promotion boundaries and release
  manifests are validated. Everything a manifest cites (snapshots, pin
  pages, blobs) is preserved, and an invalid document still cancels
  deletion. `legacy/` still blocks deletion, because its reader comes in a
  later phase.
- `RetentionRequest::promoted` was removed: closing a pull request now reads
  `promotion::covered_pull_requests` itself.
- Schema catalog: `release_readiness` and `publication_record` added.
- **A CI test-input regression.** The literal `.github/workflows/ci.yml` in
  `documents.rs` and `qualification.rs` made the test-input index treat those
  tests as readers of `ci.yml` (`test_resolved_plan` failed). They now use
  `evidence_client::anchors::WORKFLOW_PATH`.
- `test-toolkit`'s `no_ci_python_suite_gates_a_host_tool_outside_the_shared_guard`
  failed on a new planner test that used `skipUnless(shutil.which("cargo"))`.
  It now calls `require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)`.
- `evidence-client/tests/fixtures/qualification/manifest.json` was
  regenerated (`capture.py`). Only the recorded blob hashes of
  `affected_scope.py` and `schema.py` changed, and every case still
  matches.
- `EvidenceError::Unimplemented` is kept: the CLI's GitHub forge has no
  pull-request reads yet (Phase 5 callers).

### Gates

All run after both rounds, with no subagent running (load average 5.5).

- `just test` (evidence-client): 318 tests, 318 passed; "none at or above
  5.0s".
- `just lint` (evidence-client): exit 0, no warnings.
- `just check-tier-coverage evidence-client`: 0 stranded.
- `just fixtures-check`: parity corpus 297 files match. The qualification
  corpus differed only in `manifest.json` source hashes; regenerated.
- `test-toolkit` (`ci_workflow_contracts`, edited this phase): 233 passed,
  after the `require_tools` fix above.
- `repo-deps`: `cargo check -p repo-deps --features local-tools` compiles.
  It only links the library, so its tests were not run.
- Python: `test_affected_scope.py` full suite 513 OK (subagent); after later
  edits, its release classes (19) OK; `test_resolved_plan` +
  `test_schema` 306 OK; `test_distribution.py` 214 OK (pinned PyYAML/semver
  venv); the release-path driver ran through `ci_workflow_contracts`.
- `darkmatter` `meta_schema_repo_schemas` (3) passed after the last
  `schemas/ci-evidence.yaml` edit (subagent).
- Scope calculator: `git status --porcelain --untracked-files=all | awk
  '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gives
  `packages` = `evidence-client, evidence-client-cli, repo-deps,
  test-toolkit, darkmatter, sniff` and `change_class` = `package`, so the
  gates were required, and they ran. `darkmatter` comes from
  `schemas/ci-evidence.yaml` (its schema-classification test passed), and
  `sniff` from the shared skill and doc edits, not from code this phase
  changed.
- Cross-OS: not run. This phase's code is pure logic over injected stores,
  Git, and forge fakes, plus an HTTPS client in the CLI. It adds no path,
  permission, lock, or process-spawn behavior, so the Windows check from
  Phase 3 still covers the OS-sensitive code. CI's nightly proves Windows
  and WSL2.

### Requirement → test mapping

All tests are `evidence-client` L1 (`lib/tests/l1/`) unless a row names
another suite.

| Requirement | Tests |
| --- | --- |
| promotion: pagination, direct push, misses, squash/rebase, identical inputs, inputs differ, merge into main, forks, errors, crash replay, restart from the last boundary (rule 15) | `promotion::*` (19), including `every_forge_page_is_read_and_each_merged_pull_request_promoted`, `a_direct_push_with_no_pull_requests_completes_an_empty_boundary`, `a_squash_merge_promotes_evidence_from_a_head_main_never_reaches`, `a_crash_after_each_copied_cell_converges_on_replay`, `a_second_promotion_starts_at_the_last_completed_boundary` |
| `latest.json` advances only forward | `promotion::the_pointer_never_moves_backward`, `an_equal_pointer_is_unchanged_and_an_equal_head_may_name_a_newer_revision`, `a_pointer_writer_that_loses_the_race_decides_again_by_ancestry` |
| anchors: old head, equal head, failing/partial/canceled runs, ancestry fallback, missing/invalid anchors, policy delta, reopening, gaps, CAS race, 90-minute wait, plan binding (rule 21) | `anchors::*` (22), including `an_older_head_is_refused_and_the_anchor_does_not_move_backward`, `an_equal_head_is_idempotent`, `a_failing_canceled_or_partial_run_cannot_advance_the_anchor`, `a_missing_invalid_or_unreadable_anchor_recovers_fully`, `the_reuse_wait_gives_up_after_ninety_minutes_on_the_injected_clock`, `the_cited_plan_must_exist_and_match`, plus 142 frozen corpus cases |
| readiness: empty scope, zero-cell environment, Linux-only lint, compile seam, no narrowed substitution, gaps, outages, no LIST | `release::an_empty_scope_is_a_successful_no_op_that_reads_nothing`, `a_publication_package_without_cells_on_an_environment_is_not_ready`, `lint_is_required_on_linux_only`, `an_unchanged_consumer_compiles_only_inside_its_owning_check_cell`, `narrowed_evidence_never_stands_in_for_a_full_tier_cell`, `an_accepted_capability_gap_does_not_count_for_release`, `failures_conflicts_and_outages_are_never_ready`, `a_ready_scope_reads_main_by_point_lookup_and_never_lists` |
| authorization: exact pins, stale ETags, main advanced, pin failure, stale prepared release, batch recovery, missing Release, results, ordering (rule 18) | `release::authorization_pins_exact_records_and_creates_one_manifest_per_tag`, `a_source_change_between_readiness_and_authorization_reevaluates`, `a_record_changed_after_pinning_is_pinned_again_beside_the_old_snapshot`, `main_advanced_before_authorization_is_refused_without_a_write`, `a_failed_pin_blocks_the_release_before_any_external_write`, `a_prepared_release_whose_head_went_stale_before_any_tag_is_retained`, `a_partly_tagged_batch_recovers_its_authorized_head_without_main`, `a_tag_whose_release_is_missing_is_recovered_without_moving_the_tag`, `a_publication_result_is_appended_once_per_state_and_never_rewritten`, `no_external_write_happens_before_pins_and_a_verified_authorization` |
| CLI wiring (exit 2 with empty stdout, nothing to release) | `evidence-client-cli` `release::an_invalid_request_is_refused_with_exit_2_and_empty_stdout`, `release::nothing_to_release_completes_as_one_json_value` |
| retention reads boundaries and manifests; merged pull requests are cleaned from boundaries | `retention::a_valid_promotion_boundary_and_release_manifest_do_not_cancel_deletion`, `scenario_release_manifest_citations_survive_sweeps`, `an_invalid_release_manifest_or_promotion_boundary_cancels_deletion`, `a_merged_pull_request_is_cleaned_only_once_a_completed_boundary_covers_it` |
| release planning mode (rule 16) | `test_affected_scope.py`: `ReleasePackagesFileTests` (4), `ReleasePlanTests` (12, including the golden fixture test and `test_a_plan_without_release_packages_is_unchanged`), `ReleaseEligibilityTests` (3) |
| publication execution and distribution provenance (rules 16, 18, 26) | release-path driver cases (42, via `test-toolkit` `ci_workflow_contracts`), including `publication_refuses_without_a_verified_authorization`, `previous_tag_ancestry_is_rechecked_before_each_tag`, `a_partial_batch_resumes_idempotently`, `candidates_are_the_untagged_enabled_subset_at_the_head`; `test_distribution.py`: `GatherProofTests`, `GitHubR2ProofTests`, `BootstrapProofTests`, `BootstrapUploadTests`, `AssetsOnlyClientTests` |
| Input Robustness Matrix for new documents | `robustness::robustness_promotion_boundary_fields`, `robustness_anchor_envelope_fields`, `robustness_release_document_fields`; `ReleasePackagesFileTests.test_every_invalid_shape_is_refused_naming_the_file_and_the_location` (20 shapes); `malformed_authorizations_are_refused_at_a_located_path` |

The matrix applies, because this phase adds readers for promotion boundaries,
anchor envelopes, the release documents, forge pages, the release-packages
file, and the client's authorization in Python. Rows are in
`evidence-client/docs/input-validation.md`. The code-smell grep found one
load-bearing `unwrap_or_default()` (release readiness, on proof artifacts
that could not be read again). It now yields `unavailable` with reason
`record-unavailable`. No skipped or pre-existing failures remain.

### Not done in this phase (by plan)

- Workflows: `release-plz.yml` must call `release_path.py request` and then
  `publish`, and `distribute-binaries.yml` must pass `--evidence-client`.
  `release-pr`/`select prepare` are removed in Phase 5. Until then a merge
  publishes nothing.
- CLI commands replacing `reuse_validation.py`'s modes, and the forge's
  pull-request reads: Phase 5.
- The bootstrap workflow, Windows build runner, and client approval in
  `docs/deployment.yaml`: Phase 6.
- A reader for `legacy/` envelopes: migration (Phase 7).

## Phase 5

### Setup (orchestrator)

- Phase 4 is still uncommitted in the working tree, so the tree holds both
  phases' changes; Phase 5's own files are listed in the frontmatter.
- Seams written before the parallel work so subagents edit disjoint files:
  - The evidence authority. `contracts/cutover_state.rs` (`cutover_state`
    v1: `state` in `notes|paused|r2`, `reason`), `Keys::cutover()`
    (`rb/control/cutover.json`), and `migration::read_authority`: no storage
    configured or an absent document is `notes`; any read or validation
    failure is `paused`; never an error. Tests: `l1 cutover::*` (6, including
    the field and document matrix) and CLI `cutover::*` (2).
  - The CLI's command surface. `cli/src/main.rs` routes every fixed command
    name to one owner file: `readers.rs`, `producers.rs`, `hosted.rs`,
    `maintenance.rs` (with the `anchors`, `reuse`, `retention` groups),
    `release.rs`, and `operator.rs`. Shared output, runtime, store, client,
    and authority helpers moved from `release.rs` into `support.rs`.
    `release-ready` became `release ready`, as the plan's fixed surface
    names it (`just release-ready` keeps its recipe name).
  - `operator cutover` prints the reading (`cutover_reading`).
  - `evidence-client/docs/cli.md` fixes the protocol every launcher codes
    against: ported commands take the Python flags unchanged (minus note
    transport flags), the exit table, and the decision projections.
    `evidence-client/docs/cutover.md` describes the authority.

### How the phase ran

- Six subagents worked in parallel on disjoint files: reader commands (A1),
  producer and hosted commands (A2), maintenance and release commands (A3),
  `ci-push` (B), the Python launchers and plan renderers (C), and the
  workflows (D). They were meant to run in the foreground but started in
  the background; the orchestrator waited for all six in-turn. Two more
  foreground subagents followed, one after the other: one reconciled every
  `evidence-client` call with the flags that were actually built, and one
  closed the main-scope ingestion gap that reconciliation found. The
  orchestrator ran the gates once, after all subagents had finished.
- The plan says the queue and event changes of
  `2026-11-06-merge-triggered-os-runs` are integrated in this wave; they
  were (D), and that spec's queue ruling is implemented here rather than
  left as a prerequisite.

### Wire host adapters

- `ci-push` (B): `scripts/ci-push/bucket.rs` is the single blocking facade
  over the library. The authority is read once per push through the
  `PushSession` seam (`evidence_store`, `evidence_git`):
  - `notes`: the Python helpers run unchanged; an unconfigured host never
    reads the bucket.
  - `paused`: nothing is reused (one advisory line); a validated run is
    staged as a pending bundle and not uploaded (`Validation::Paused`,
    advisory).
  - `r2`: reuse through `EvidenceClient::evaluate`, writing `accepted.json`
    and `rejected.json` byte-identical to Python's verifier for
    `--apply-to`; publication through `recording::record` then `publish`
    into the pushed branch's `branches/<digest>/` scope. A push to main or
    to another repository withholds (`MainDestination`,
    `UnverifiedDestination`). No `refs/notes/ci-local/<environment>` read
    remains on this path. Scope record and publication stay on Python and
    `refs/notes/ci-local/scope`.
  - Integration tests strip all eight `EVIDENCE_R2_*` variables.
- Launchers (C): new `scripts/ci/evidence_client.py` (binary from
  `BISCUIT_EVIDENCE_CLIENT`, else a fresh `cargo run`; `authority()`
  answers `notes` without launching when nothing is configured; any
  launch or protocol failure is `paused`; `run`, `verify`, and a command
  line with `authority`, `verify`, `exec`). `cross-check.sh`, `seed.py`, and
  `just ci-local --plan` follow the authority; `seed.py` stops fetching rig
  notes under `r2`; a failed preview verifier is now reported instead of
  swallowed. `just ci-evidence` runs `evidence-client inspect`.
- CLI producers (A2): `record-cells` (stages a bundle; prints
  `{"bundle","test"}`), `publish-receipt --kind hook|rig` (0/3/4 kept; a
  rig writes `main` only at a verified ancestor of `origin/main`),
  `retry-predecessor`, `retry-upload`. The hook's staging, JUnit counting,
  and receipts were ported into `recording/staged.rs`.

### Wire planner inspection

- CLI readers (A1): `verify` prints a `decision` v1 document with
  `accepted`, `rejections`, and `blocked` projections; the library builds
  it (`qualification::decision_document`, `accepted_text`,
  `rejections_file_text`), which `ci-push` reuses. `inputs`.
  `scope-record` and `scope-verify` (lib `scope`) reproduce all 12 frozen
  `verify_scope` cases and re-record both corpus receipts byte for byte.
  `inspect` (lib `inspection`) ports `evidence_index.py` and adds pending
  bundles. `GitHubForge` gains `pull_request` and `merged_pull_requests`.
- Planner (C): `affected_scope.inherited_blockers` reads the client's
  `blocked` projection under `r2`, `local_evidence.blocking_evidence` under
  `notes`, and blocks every inherited cell under `paused` or on an outage.
  `hosted_observations.gh_probe` is imported only under `notes`.
  `--apply-to` and constraint projection are unchanged.
- Renderers (C): `ci-rollup` and `ci-plan-render` render
  `r2:rb/<key>#<observation>` locators with an optional revision; the v1
  "not recorded" rendering and the off-run proof check are unchanged.

### Wire protected ingestion

- `hosted emit` (A2) writes envelopes byte-identical to Python's
  (`emitted_envelopes_are_byte_identical_to_the_python_emitters`, frozen
  under `evidence-client/tests/fixtures/hosted/emit/`). The workflows keep
  the Python emitter until cutover, because the notes publisher reads the
  same artifact.
- `hosted ingest` (A2, then the follow-up) validates the run, attempt,
  repository, workflow, event, pull request, head and tree, planned cell,
  archive digest, every zip member, and every report and proof digest
  against GitHub before writing. It builds `command_observation`s from
  lint/check `status-*` and `completion-*` artifacts. Same-repository
  pull-request runs go to `prs/<n>/`; `push`, `schedule`, and
  `workflow_dispatch` runs of `ci.yml` on `main` go to `main/`, only when
  the head is main's tip or its ancestor in the checkout's objects. Forks
  and other branches are refused. Recovery (`--recent N`) uses the same
  validator.
- Workflows (D): producers in `_package-ci.yml` and `_wsl-ci.yml` emit on
  every event (`!cancelled()`, no secrets). New `evidence-ingest.yml`
  (`workflow_run` on CI completion, default-branch checkout, fork guard,
  objects-only fetch of the pull-request head, writer secrets only in the
  protected `evidence-writer` environment) runs ingest, then anchor
  certification, then the release workflow. New `evidence-maintenance.yml`
  (schedule and dispatch only) runs `retention certify` for recently closed
  pull requests, then `retention sweep`.

### Connect postmerge execution

- `ci.yml` (D): pushes and the nightly share the queue group
  `ci-post-merge` with no cancellation (one running, one replaceable
  pending); pull requests still cancel per branch. Admission rereads
  main's tip. Under `r2`, the new `promote` job runs before `scope`,
  ingests recovery runs, and promotes; `scope` then reads `anchors read`
  and plans. Under `notes`, `certify-nightly` and `publish-observations`
  stay as they were, and `publish-observations` now also runs on push.
- `.github/ci/environments.json`: Windows and WSL2 also run on `push`, so a
  merge proves all four environments. A full-workspace `--event push` plan
  gives 176 Linux cells and 86 each on macOS, Windows, and WSL2; a pull
  request is unchanged.
- Release: new `release-publication.yml` on group `r2-release-publication`
  (no cancellation), called by ingestion after certification, by dispatch,
  and by nightly recovery. Its order is reconcile, request, plan,
  clean-tree check, App token, publish. `release-plz.yml` keeps only the
  read-only dry run. `release_path.py` loses `release-pr` and
  `select prepare` (7 driver cases removed); `select_publication` stays as
  historical verification. `distribute-binaries.yml` passes
  `--evidence-client` under `r2`.
- Maintenance commands (A3): `promote`, `anchors read` (with `--event`),
  `anchors certify`, `reuse check`, `reuse record`, `retention certify`,
  `retention sweep`, `release reconcile`, and `release distribution-proof`,
  which `distribution.py` now runs instead of `record-result`.
  `support::refuse_read_only` turns a read-only credential into exit 2 for
  the writer commands.
- CLAUDE.md "CI Structure", `docs/topics/ci-cd.md`, `docs/releases.md`,
  `docs/cicd/release-planning.md`, the new `docs/cicd/evidence-ingestion.md`,
  and the `rust-devops` skill describe the merge-triggered schedule, the
  nightly recovery, and the authority.

### Orchestrator follow-ups

- **Callers did not match the CLI that was built.** The workflows were
  written against assumed flags. Reconciliation fixed:
  - `promote --repository` (does not exist);
  - `anchors certify --run-id/--attempt` (it reads the `GITHUB_*` variables;
    the ingestion job overrides them for that one command to the completed
    CI run's values);
  - `release reconcile` without `--request`/`--plan`;
  - `verify` without `--output json`;
  - `hosted ingest --recent` without a count;
  - `cross-check.sh` without `--repo .`.
  An unset `AUTHORITY` in `ci.yml`'s scope step failed 29
  `WorkflowScopeStepTests` with "unbound variable". It now reads as
  `paused`, and the harness passes the authority.
- **Post-merge evidence never reached `main/`.** Ingestion took only
  pull-request runs, so anchors could never certify a merge's Windows/WSL2
  coverage. Fixed as described under protected ingestion.
- `EvidenceError::Unimplemented` was removed, with its test and its
  overview paragraph, because every operation and command now exists.
  `readiness::is_outage` no longer names it.
- `just fixtures-check`: the qualification corpus was regenerated. Besides
  the source hashes, one frozen case changed:
  `CertificationTests.test_the_command_writes_one_artifact_per_anchored_environment-001`.
  It freezes the real environment table, whose digest moved when `push`
  was added to Windows and WSL2. The Rust case reads its table from the
  case, so the corpus stays consistent.

### Gates

Run once after every subagent had finished.

- `just test` (evidence-client): 422 tests, 422 passed, "none at or above
  5.0s" (load average 8.4 at the start). After that, one test-only fix (the
  Windows separator below) was rerun in `readers::` (22 passed).
- `just lint` (evidence-client): exit 0, no warnings.
- `just check-tier-coverage evidence-client`: 0 stranded.
- `just fixtures-check`: the parity corpus (297 files) matches, and the
  regenerated qualification corpus is up to date.
- `repo-deps`: `cargo nextest run -p repo-deps --features local-tools --lib
  --test ci-push --bin ci-rollup`, 734 passed. `cargo clippy -p repo-deps
  --features local-tools --all-targets -- -D warnings` is clean.
- `test-toolkit`: the full `ci_workflow_contracts` binary passed 239 of
  239.
- Python:
  - `test_ci_local`, `test_evidence_client`, `test_seed`,
    `test_cross_check`, `test_resolved_plan`, `test_schema`: 525 OK.
  - `test_affected_scope`, `test_evidence_reuse`, `test_constraints`: 750
    OK. Together they take 17 minutes, so they ran in the background.
  - `test_distribution`: 215 OK (subagent, pinned venv).
- Scope calculator: `git status --porcelain --untracked-files=all | awk
  '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gives
  `packages` = `evidence-client, evidence-client-cli, repo-deps,
  test-toolkit, darkmatter, sniff` and `change_class` = `package`, so the
  gates ran. The narrowed `darkmatter` cell (2 shipped-schema tests) and
  `sniff` cell (2 lockfile tests) each passed.
- Cross-OS (Windows): `just cross-check evidence-client --os windows`
  first failed 1 of 379. `readers::every_recorded_listing_is_reproduced`
  compared native `\` listing paths with the corpus's POSIX paths. The
  production output is correct, because it prints native paths, so the
  test's normalization was fixed. The second run passed 379 of 379.
  `evidence-client-cli`: 41 of 41.

### Requirement → test mapping

| Requirement | Tests |
| --- | --- |
| evidence authority: unconfigured, absent, each state, outage, invalid document (field and document matrix) | `evidence-client` `cutover::*` (6); CLI `cutover::an_unconfigured_host_reads_the_notes_authority`, `a_partial_configuration_is_refused_with_exit_2_and_empty_stdout`; `test_evidence_client.AuthorityTests` |
| hook: notes unchanged, paused retains without upload, r2 reuse feeds `--apply-to`, publication only to the branch prefix, main/foreign withheld, outage schedules everything and constraints still refuse | `repo-deps` `ci_push::tests::bucket::*` (9), including `an_r2_outage_schedules_every_cell_and_local_constraints_still_refuse`; existing orchestration/parity suites unchanged |
| launchers follow the authority (cross-check, seed, ci-local preview, inherited blockers) | `test_cross_check` r2/paused/notes cases, `test_seed.AuthorityTests`, `test_ci_local.PlanPreviewEvidenceTests`, `test_affected_scope.InheritedBlockersAuthorityTests`, `test_ci_local.WorkflowScopeStepTests.test_an_unreported_authority_is_paused_and_reuses_nothing` |
| decision document and Python-shape projections | `readers::the_decision_document_binds_the_request_and_carries_every_cell_and_projection`, `the_projections_have_the_python_bytes`; CLI `readers::verify_*` |
| scope receipts byte-identical (rule 12) | `readers::every_recorded_scope_verification_is_reproduced`, `a_recorded_receipt_is_rerecorded_byte_for_byte`, `every_receipt_field_refuses_absent_null_wrong_type_and_empty_values` |
| local inspection of unpublished runs and unknown commits, plus pending bundles | `readers::every_recorded_listing_is_reproduced` and the ported `test_evidence_index` cases; `the_pending_upload_directory_is_not_a_run_and_its_bundles_report_acknowledgments` |
| R2 locators rendered; off-run check kept | `ci-rollup` `an_evidence_store_locator_is_rendered_with_its_revision`, `an_evidence_store_locator_still_needs_off_run_proof`; `ci-plan-render` `a_reused_cell_from_the_evidence_store_shows_its_locator_and_revision` |
| hosted emit byte-compatible; never changes a verdict | `hosted::emitted_envelopes_are_byte_identical_to_the_python_emitters`, `emit_refuses_what_must_earn_no_observation`; CLI `hosted::an_interrupted_gate_emits_nothing_and_removes_a_stale_artifact` |
| protected ingestion: wrong attempt, repository, fork, PR, head/tree, planned cell, zip member, archive digest, report digest, proof binding; command observations (rules 14, 27) | `hosted::a_run_is_refused_unless_github_reports_this_repositorys_ci_pull_request_run`, `an_envelope_not_bound_to_the_runs_plan_is_rejected`, `an_envelope_in_another_cells_artifact_is_rejected`, `a_zip_member_that_leaves_the_archive_is_rejected`, `an_archive_whose_bytes_are_not_githubs_digest_is_rejected`, `a_report_whose_bytes_differ_from_the_observation_is_rejected`, `a_completion_record_other_than_the_proofs_is_rejected`, `a_lint_status_that_does_not_bind_its_cell_is_rejected_and_the_rest_still_pass`, `archive_members_refuse_unsafe_and_oversized_members` |
| post-merge evidence reaches main only from main's history | `hosted::a_push_run_on_main_is_written_to_main_and_nothing_under_prs`, `a_schedule_run_on_main_is_written_to_main`, `a_main_run_whose_head_is_not_verified_as_mains_history_is_refused`, `a_push_or_schedule_run_of_another_branch_is_refused`, `recovery_lists_this_repositorys_pull_request_runs_and_mains_push_and_schedule_runs` |
| producers: rig refusals, main only at a verified ancestor, retry predecessor, exit mapping 0/3/4/7 | `producers::a_rig_run_is_rejected_for_another_tree_a_dirty_remote_or_a_filter`, `a_rig_receipt_is_one_complete_planned_l1_cell_on_a_rig_host`, `the_main_retry_predecessor_is_the_recorded_failure_at_this_head`; CLI `producers::*` (6) |
| certification by post-merge runs; anchor input bytes | `anchors::a_merge_triggered_push_run_certifies_and_a_nightly_advances_past_it`, `only_push_and_schedule_runs_certify_coverage`, `an_anchored_entry_lists_covered_cells_as_the_planner_read_them` |
| reconciliation and distribution proof | `release::reconciliation_records_each_prepared_batch_and_never_tags`, `an_untagged_batch_behind_main_is_reported_stale_and_kept`, `the_distribution_proof_binds_the_manifest_head_to_the_tag_and_its_release`; `test_distribution.GitHubR2ProofTests` |
| maintenance and release CLI wiring (exit 2 / exit 7 under notes) | CLI `maintenance::each_bucket_command_refuses_with_exit_7_while_the_authority_is_notes`, `invalid_input_is_refused_with_exit_2_and_empty_stdout`, `reuse_check_outside_a_push_to_main_decides_normal_ci_without_github`, `reuse_record_writes_the_receipt_of_the_checked_out_pull_request_head` |
| workflows: default-branch ingestion, no PR write credentials, no fork ingestion, queue without cancellation, promote before plan, ingest then certify then release, policy-free `ci-gate`, emission on every event, dry run without credentials | `ci_workflow_contracts::the_evidence_writer_credential_is_held_only_by_protected_jobs`, `evidence_ingestion_runs_only_trusted_default_branch_code`, `post_merge_ingestion_certifies_before_it_releases`, `the_post_merge_run_promotes_before_it_reads_anchors_and_plans`, `post_merge_work_is_queued_and_never_cancelled`, `ci_gate_folds_no_evidence_publication`, `evidence_maintenance_is_never_reached_by_a_pull_request`, `every_hosted_producer_records_and_uploads_its_cell_on_every_event`, `each_event_proves_its_environments`, release-group tests |
| Windows/WSL2 scheduled on push | `test_affected_scope.PostMergeSchedulingTests` |

The Input Robustness Matrix applies, because this phase adds readers: the
cutover document, scope receipts, inspection manifests, hosted run,
artifact, and envelope documents, staged hook records, the environment
table, GitHub event payloads, and the distribution proof. The rows are in
`evidence-client/docs/input-validation.md`. The deliberate fail-safe `.ok()`
calls in `scope.rs` and `inspection.rs` follow Python, where any Git error
is a scope miss and the listing tolerates what it cannot read. No
pre-existing or skipped failures remain.

### Not done in this phase

- The client setup action, the pin, the `evidence-writer` environment, the
  secrets, and distribution's `--bootstrap-certificate` path: Phase 6. Every
  `r2` job is guarded so that their absence never fails a `notes` run.
- `import-notes`, `export-notes`, and the operator's pause and activate
  writes: Phase 7.
- Callers still on Python by decision: scope-record/scope-verify,
  `ci-push`'s receipt staging, and the workflow emitter (until cutover).
  The two GitHub Actions clients (`cli/src/actions.rs`,
  `cli/src/reuse_actions.rs`) could be merged in Phase 8.
- In the `notes` state, Windows and WSL2 post-merge work still waits behind
  validation's 90-minute pull-request wait. Certification uses the whole
  run's `ci-gate` result, not each environment's own.
