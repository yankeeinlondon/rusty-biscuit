---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-13-r2-evidence/spec.md
plan: features/2026-11-13-r2-evidence/plan.md
implemented_by: claude/opus
started_phase: 1
source_files_during_phase_1:
- darkmatter/cli/tests/l1/schema_validate_yaml.rs
docs_updated_during_phase_1:
- docs/cicd/schema-versions.md
- features/2026-11-13-r2-evidence/caller-ledger.md
- schemas/ci-evidence.yaml
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- darkmatter
- darkmatter-cli
- evidence-client
- evidence-client-cli
- queue-cli
- release
- release-guard
- repo-deps
- sniff-detection-cli
- test-toolkit
- tree-hugger
- tree-hugger-cli
- unchained-ai-cli
decisions_for_review:
- Placeholder operations return an error instead of panicking. The plan fixes the six core async methods of EvidenceClient, but they are built in Phases 2 to 4. Until then each one returns EvidenceError::Unimplemented, which the CLI maps to exit 7 ("unavailable"), so an unbuilt operation can never look like a finished evaluation that found nothing. The alternatives were todo!() panics, or leaving the methods out until their phase. The variant is deleted once the last operation lands. Picking another option means editing only lib/src/client.rs, lib/src/error.rs, and one test.
- 'The injected traits (GitObjects, Forge, LocalBytes, Clock) have small, provisional method sets: tree entry, blob, ancestry, and commit tree for Git; pull_request for the forge; a bounded native-path read for local bytes; now() for the clock. The plan names the traits but not their methods. The ObjectStore methods follow the plan exactly. The phase that implements each trait may extend it. Request and result types (PendingBundle, PromotionRequest, ReleaseRequest, and others) hold only the fields the rules already fix.'
- I added an `evidence-client compatibility` command and a version-1 "compatibility" document kind. The command prints the document-generation table as JSON. It is on the plan's fixed command list, but its output shape was not specified. Its purpose is to let a caller refuse a mismatched binary before handing it documents, which also serves Phase 6's version-specific binary checks. Changing the shape touches cli/src/main.rs and the compatibility test.
- The parity generator moved out of TypeScript. It was a Python program embedded in tools/evidence-store/cli/capture-parity.ts, so it would have been deleted with the Worker. I moved the program verbatim into evidence-client/tests/fixtures/parity_program.py and added a stdlib Python driver, capture_parity.py. The only byte that changed in the frozen corpus is the manifest's "generator" line. The alternative was keeping the TS generator until Phase 9, which leaves the Rust port's contract owned by code scheduled for deletion.
- The qualification corpus is about 8 MB across about 3,500 files, above the 5 MB the subagent aimed for. Case files are pretty-printed for review, and Git objects, files, and large values are already stored once by content address. Its generator runs only on POSIX hosts, inside a fixed /tmp sandbox, because recorded note blobs contain absolute report paths that observation IDs hash. The corpus itself is plain files that any OS can read. The alternatives were a smaller corpus (fewer recorded entry points) or compact JSON (harder to review). Shrinking it means regenerating it with capture.py.
- New packages are not marked `publish = false`, matching the rest of the workspace. Workspace-wide `release = false` in release-plz.toml already keeps them unreleased. They are listed in docs/deployment.yaml as unapproved with every channel false, and Phase 6 approves the bootstrap pin. Cargo's publish flag was left alone so that it does not interfere with release-plz tagging of evidence-client-cli-v0.1.0 later.
- Only the storage documents Phase 2 reads are implemented. Rule 5 lists 17 new version-1 documents. This phase built the shared machinery (version checked before fields, unknown fields refused, null distinct from absent) and, on it, cell_record, command_observation, attachments, cell_index, main_pointer, and attachment_manifest. The others (promotion_boundary, anchor_envelope, release_manifest, publication_result, retention_certificate, sweep_manifest, pending_bundle, migration_journal, cutover_state, decision, pin) are left to the phase that builds their operation, and are marked planned in the docs. The alternative was to define every document now, before any code reads or writes it, which risks fields that later work must change. Choosing that means adding types under lib/src/contracts/ and rows to schemas/ci-evidence.yaml; nothing built would need redoing.
- Three deliberate departures from the Python validators. A count part that is a string or null makes schema.py crash; Rust reports one malformed-receipt problem instead. A float such as 1e400, which Python loads as infinity and writes as Infinity, is refused as nonfinite-number. A document over the size limit gets a new loader code, document-too-large. The receipt adapter lists every problem instead of stopping at the first. Where schema.py and the Worker's TypeScript wording differ, schema.py's wording is used. The alternative was to reproduce the crash or the non-JSON output. Changing back touches lib/src/canonical/loader.rs and contracts/original.rs and their tests.
- The client validates only the plan fields qualification reads, not the whole resolved plan. Plan::from_bytes strictly checks packages and input paths, cells (environment, gate, reusable, filter, build, backends, target kinds, dependents, companions), and builds. The planner validated the full plan (schema.py::validate_resolved_plan, about 350 lines) when it wrote it. `packages` may be absent, meaning no closures and so exact-tree reuse only, because some recorded plans lack it. The alternative was to port the full validator, at a cost of about 1,000 lines duplicating the Python while the planner stays in Python. Choosing it means a new module behind Plan::from_bytes; callers would not change.
- 'How storage failures reach decisions. An authentication, transport, or incompatible-version failure fails the whole evaluation (exit 7 or 6) instead of marking single cells Unavailable, so no cell can be skipped on a partial read. A malformed or integrity-failing record or index makes the cell Rejected (code malformed-record), including a check cell whose L1 it affects, which is stricter than the Git-note reader. A version-1 legacy pass never stands in for a check cell. This follows the documented intent where the Python code is looser. New codes: equivalence-unproved, not-reusable, check-not-covered, narrowed-mismatch, malformed-record, command-invocation-mismatch, command-proof-missing. The alternative was per-cell Unavailable decisions, which suits callers that want partial reuse during an outage. Changing this is confined to lib/src/qualification/lookup.rs and the evaluate tests.'
- Gate-input identity is computed against the policy compiled into the binary, not the policy file at the requested commit. The library embeds scripts/ci/gate-input-policy.json with include_str! and reports policy_digest() in every result; a test checks that the embedded copy equals the file on disk. GixObjects::open takes an explicit repository path instead of discovering one through sniff. Trees, commits, and ancestry are parsed from gix's raw objects, so names and modes stay exact and a missing parent returns "unknown" instead of an error. Ancestry is a breadth-first walk with no commit-graph shortcut, so a "not an ancestor" answer walks the whole history. The alternatives were reading the policy through GitObjects at each head (reproducible per commit, but then the client and the Python planner can disagree about which policy applies), sniff-based discovery, and gix's own revision walk. Each change is local to lib/src/git_inputs/.
- Object-key layout details the spec leaves open. Revisions live at rb/revisions/{main | prs/<n> | branches/<digest>}/<package>/<environment>/<gate>/<inputs>/<sha256>.json. Superseded snapshots live at rb/superseded/<yyyy-mm-dd>/<original key without rb/>. A release record is rb/releases/<tag>/<package>/<environment>/<gate>/<inputs>.json. An empty key segment is an error. Identities, digests, and object IDs must be lowercase hex, so the three input-descriptor forms can never collide. Nothing has been written to a bucket yet, so changing any of these means editing lib/src/keys.rs and tests/l1/keys.rs only.
- Reader-scope rules. A pull-request reader must be verified through the Forge as a same-repository PR. A fork or unknown PR is invalid input, and the store is never called. The PR's current head does not have to equal the requested head, because candidates are qualified by ancestry. A Scope::Branch reader's digest is used as given; computing it is the caller's job through keys::branch_digest. A companion's identity is the SHA-256 of the plan's canonical record for that companion. The alternatives were to require the PR head to equal the requested head (stricter, but a PR evaluated right after a push would miss) and to derive the branch digest inside the request. Changing this touches lib/src/qualification/lookup.rs and plan.rs.
- How a cell record treats references it cannot bind. When an observation cites a report path or proof digest that is not valid Unicode, or a byte count too large for u64, the record refuses the observation outright instead of keeping it as unproven. Without that, a pass could look proven while missing an attachment. When attachments merge, an available attachment replaces an unavailable one for the same reference, and two different available ones are a conflict. Real report paths are ASCII, so no import is expected to hit the refusal. The alternative, keeping such observations with an explicit unattachable marker, keeps every bit of history at the cost of one more attachment state. That change lives in lib/src/contracts/cell_record.rs.
- Retries live in the client's own HTTP connector, not in the storage library's retry loop. That loop ignores Retry-After and always sleeps on the real timer, so tests could not skip its waits. The connector retries connection errors, timeouts, 429, and every 5xx (the plan says transport, 429, and 503), at most five attempts, with jitter up to a 30 s cap and Retry-After up to 60 s. Retrying writes is safe because every write is conditional. Timeouts are 60 s to connect and 60 s between reads, with no limit on a whole request, so a slow 64 MiB blob is not cut off. The alternative is the library's retry config, which loses Retry-After and the injectable delay. Changing it touches lib/src/storage/r2.rs and the transport tests.
- An append whose merged record would pass the 256 KiB revision bound fails with a new error, RecordFull (exit 7), and leaves the index unchanged and the pending bundle on disk. It is not reported as "unavailable", because retrying cannot help until retention compacts the record. The bundle stays and every replay fails the same way until then. The alternatives were Unavailable (which invites pointless retries) or dropping the bundle after one refusal (which loses local proof). Changing it touches lib/src/error.rs, storage/append.rs, and two tests.
- Append does not write main's latest.json pointer. Advancing it needs a "same or newer head" check against Git ancestry, which belongs with promotion and maintenance in the next phase. Nothing reads the pointer yet. Adding it later is a new step at the end of append; nothing built here changes.
- The host configuration is one owner-only JSON file, ~/.rusty-biscuit/evidence-client/config.json (kind evidence_client_config), that holds the endpoint, bucket, access level, and both key values. There is no separate credential file. The EVIDENCE_R2_* variables take precedence over it. Setting both the writer and the read-only variable families is refused, and the endpoint must be https. On Windows the file's owner must be the current user, so a file created from an elevated shell (owned by the Administrators group) is refused. Accepting that owner is a one-line change in lib/src/config.rs. The alternative layout, a config file that points to a separate credential file, adds a second permission check and a second document.
- 'Recording refuses rather than guesses. A cell missing from the plan refuses the whole recording, a branch scope must equal the source branch''s digest, and a local file over 64 MiB refuses the recording. Under a gate-input identity key, a record keeps only unfiltered observations whose recorded identity matches. Missing or mismatched local report bytes do not refuse: they become an explicit "unavailable" attachment, so a failure is kept and a pass can never prove. Recording takes only original version-3 collections. Producer JSONL, JUnit XML, and lint/check command observations are left to the hosted-ingestion phase. Each rule is in lib/src/recording.rs.'
- Retention defines "the latest qualifying pass per cell" per input key. Classification never compares passes across different input keys, because inputs often change and later revert (the spec's own warning), and an older key's pass becomes useful again when they do. A record keeps the resolver's survivors, its latest qualifying pass even when a later failure supersedes it, every unresolved failure and conflict with their retry predecessors, and anything unsettled, such as a pass with missing bytes or an incomplete run. Storage therefore grows with the number of distinct input keys a cell has seen. The alternative, one pass per cell across all keys, is smaller but loses reusable evidence on a revert. Changing it is confined to lib/src/retention/classify.rs and its tests.
- 'Closing a pull request is classified more strictly than a main sweep. It keeps only unresolved failures, conflicts, and their retry predecessors, and leaves anything that arrives during the request for the next one. A merged pull request is cleaned only when the request lists it as covered by a completed promotion. That list (RetentionRequest::promoted) is an explicit input for now, because promotion boundaries are written in the next phase. Without it, the request returns a cancelled certificate and touches nothing. One known cost: a branch prefix shared with a later pull request from the same branch can lose that branch''s passes on close. Failures are always kept, so the worst case is a rerun. Choosing to read the promotion boundaries directly means changing lib/src/retention.rs once that document exists.'
- Orphan revisions and blobs need two complete sweeps at least 24 hours apart. A revision no index names is deleted only when the previous complete sweep listed it with the same ETag and nothing in it needs keeping beyond what the index already has. It gets a grace copy only if it held something released. A blob is deleted only when it is unreferenced now and was unreferenced, with the same ETag, in the baseline sweep. A sweep within 24 hours of the last one deletes nothing and writes no manifest, and the first sweep only records. Any document that has no reader yet (release manifests, promotion boundaries, legacy envelopes) cancels all deletion, as does an unreadable record. That is safe but means nothing is deleted once such documents exist, until their readers land. Each rule is in lib/src/retention/.
- biscuit-hash gains Sha256Hasher, an incremental SHA-256 in its existing sha256 feature. It hashes a streamed blob of up to 64 MiB without holding it in memory, where the transport had added sha2 directly. This keeps the repository rule that hashing goes through biscuit-hash. The alternative was buffering whole blobs and calling sha256_hash_bytes. Reverting it touches biscuit-hash/lib/src/sha256.rs and evidence-client/lib/src/storage.rs.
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
- Provisioning only creates. `operator provision apply` creates a missing bucket, lifecycle rule, or token, and refuses the whole apply when anything existing differs (public access, wrong storage class, a foreign lifecycle rule, a wrongly scoped or extra token). It never deletes, revokes, or edits in place, and it sends each write once (a repeated token creation could leave a second token whose secret nobody holds). Cloudflare's exact default rule (abort unfinished multipart uploads after 7 days) is tolerated and kept. The alternatives were to converge our own rule in place, to treat the default rule as foreign, or to retry creates after a name check. Changing this touches lib/src/operator/provision.rs and its tests.
- The Cloudflare permission-group names for the tokens (Workers R2 Storage Bucket Item Read and Item Write, and account analytics read) and the GraphQL usage query shape were written from documentation knowledge, because this host has no live account access. They are untested against the real API. If Cloudflare's "Object Read & Write" maps to Item Write alone, existing tokens will be reported as drift on the first live inspect. The S3 secret is derived as SHA-256 of the token value, also from documentation. The first live run is where this gets confirmed or corrected (lib/src/operator/cloudflare.rs, provision.rs, usage.rs).
- 'Usage monitoring: storage is the sum of each bucket''s monthly peak (an upper bound on GB-month), allowances are decimal (10 GB), unknown operation types count as Class A, and an answer of 10,000 groups is treated as possibly truncated and reported unavailable. Exit 0 is ok, 1 is an alert at 70% or more, and 7 is unavailable. `provision inspect` exits 0 even when it finds drift, and is not journaled. The account ID is treated as a secret and is never printed. The alternatives were averaged storage, a dedicated drift exit code, and journaling reads.'
- 'The client''s first release takes two dispatches. First `distribute-binaries.yml` runs with mode `bootstrap` on main, which builds and smoke-tests the five archives into a publishable bundle without uploading. Then `evidence-client-bootstrap.yml` runs with that run''s id. It verifies Git-note evidence, writes the certificate naming the bundle''s archive digests, stores it, then tags and releases the client alone. Lint and check cells are proven by main''s successful push `ci.yml` run at the commit, because notes do not record those gates. An existing client tag is refused, not recovered (recovery is a `recover` run with the same certificate). Publishing uses a new `client-bootstrap` environment (main only) rather than `evidence-writer`, which holds a bucket credential this job does not need. `actions: read` was added to distribution''s preflight and upload jobs so they can read the bootstrap run. The alternatives were building inside the bootstrap workflow (nested workflow calls), rebuilding after tagging (bytes might not match the certificate), or reusing a non-publishable verify bundle (weakens the publishable guard).'
- 'Pin and installer: the pin format and its validator live in the action''s install.py, and the generator imports them, so the two cannot drift. The generator takes GitHub''s own per-asset `digest` from the Release JSON rather than re-hashing downloaded archives, and the peeled tag commit as a separate `--commit` argument. Downloads are not retried. A Windows ZIP may be flat or rooted (but not mixed), because dist''s ZIP layout could not be confirmed offline. Every installer failure exits 1, and the message''s first words name the failure. No schema entry was added under .github/ci/schemas/, because that README lists only documents defined in schema.py.'
- The live conditional-write check is one test, real_conditional_writes::r2_refuses_a_second_create_and_a_stale_etag_and_replaces_at_the_exact_one, a `real_` module inside the existing l1 test binary, run by a now-live `just test-real`. It skips without a read-write configuration, unless EVIDENCE_CLIENT_REAL_R2_REQUIRED=1, which turns the skip into a failure (one switch, after the per-package pattern of the rust-testing skill). It writes one key under rb/acceptance/<run-id>/ and deletes it before any assertion runs. It also requires R2's ETag to be in quoted form. The alternative was a separate `real` test binary; that adds a target for one test.
- The notes import keeps, for each lane (environment, package, gate, test filter), the newest result, the newest pass, and whatever those retry. Older records are "superseded-not-imported" when a retry link or commit ancestry replaces them. The spec says "each cell's latest qualifying pass"; running the full qualification resolver at main's tip would be more exact, but it needs every candidate to be resolvable. The differential comparison found no case where the heuristic kept the wrong record. Switching means changing lib/src/migration/import.rs and its tests.
- 'A version-2 receipt whose report bytes cannot be read is journaled "unavailable" and not imported, because the v2-to-v3 adapter is all-or-nothing, so that receipt''s failure history is lost. The spec wants failure history kept even without bytes. Alternative: let the adapter accept a partial report, so failures are kept and can never qualify. That touches contracts/adapter.rs and the import.'
- import-notes runs while the authority is "notes" or "paused" and refuses under "r2". Requiring "paused" would be stricter, but a trial import would then need the operator to pause every publisher first. A one-line check in migration/import.rs decides it.
- export-notes (the rollback) writes back only main/ collection observations, not command observations, because command observations have no note-era format. Exporting them would need a new note format that the old readers do not understand.
- 'import-notes fetches GitHub artifact bytes only when GITHUB_TOKEN or GH_TOKEN is set. Without a token, artifact-only bytes are journaled "unavailable", which is safe but loses passes. Alternative: require the token for a non-dry run. That changes cli/src/migration.rs.'
- The journal is one document at rb/control/migration.json (8 MiB read limit), next to the cutover document, saved after every write with ETag-conditional replacement. Alternatives were per-record journal objects (more requests, no size ceiling) or a local journal file (not shared between operator hosts).
- 'The differential comparison records a second expected-change class, "identity-keyed-lookup" (54 rejection diagnostics), in addition to the plan''s "durable blob availability" and "squash/rebase promotion". Python lists and rejects old evidence whose gate-input identity and tree both differ from the head''s. Rust''s point lookup never reads that evidence, by design, so it reports no rejection, and neither side ever accepts it. Alternatives: fold the class into "import rules", or treat it as a spec departure and make Rust list keys (which the storage design avoids). Changing it means editing tests/fixtures/differential/classify.py and regenerating expected/ and report.json.'
- 'The comparison uses bounded plans (four changed-file groups at two real main commits, plus a nightly and a pruned-reports scenario) instead of `--all` plans, which took about 30 s per test. It has no promotion fixture, because the real data contains no squash/rebase promotion; the Phase 4 promotion tests cover promotion. Alternative: add a synthetic squash commit with a fake GitHub to the fixture.'
- 'To keep the differential tests under the 5 s budget, the library gained a test-only `test-fixtures` feature (enabled by a self dev-dependency) and `PendingStore::open_unflushed`, which skips stable-storage flushes; production `open` is unchanged. macOS full drive flushes made up most of each test''s time. Rejected alternatives: plain fsync instead of F_FULLFSYNC in production (weaker power-loss durability for pending bundles), and serializing the tests in a nextest group (still about 6 s under load, and slower). The root Cargo.toml also gains `[profile.test.package.sha2] opt-level = 3`, which selects 3 packages in CI scope.'
- I reserved version 8 for the canonical resolved plan and version 1 for the new authority reading, inbox documents, protected Release PR proposal and guard verdict. The release manifest, authorization and sweep envelopes move to version 2. The plan specifies the compatibility behavior and several version bumps, but it leaves the remaining generation numbers and shared field groupings open. Version 8 is the integrated scheduling shape, including the previously assigned known-failure disposition, guard result and both evidence locators. A separate rollout would let the scheduling shape ship sooner. It would require a fresh version for the integrated plan and updates to its writers, readers, mirrors and fixtures. Any later downstream change to required fields needs a new generation if the integrated shape has already shipped.
- Hook observations keep their existing version and carry the selected listing as a member of the inbox manifest. The plan required selected-name proof, and the original hook observation format has no test-proof fields. A new observation generation could move the binding there, but would expand compatibility work. Changing the choice means revising the manifest, proof writers, and their readers and fixtures.
- The inbox reader gets Git tree metadata and then fetches the bounded raw members from GitHub. Fetching a full Git pack first would fetch candidate proof before the limits could be checked. Local submission creation still uses the Git object database and explicit Git leases. Choosing pack transport would require a bounded transport and validation fixtures that prove limits before accepting any object.
- A sealed grace copy of a v2 revision includes both the random attempt ID and the content digest in its key. The live index already carries the digest, but the grace copy can outlive that index reference. Using only the attempt ID would need a separate place to store and verify the digest during retention. Changing the choice affects grace-copy keys, readers, and retention fixtures.
- I kept the release comparison as an optional field in the current plan for the release-only change. The evidence spec places it in the next plan generation, which also introduces protected scheduling and failure reuse. A standalone version bump here would change every planner reader and fixture before that new scheduling exists. Moving it now would require changing the plan readers, fixtures, and hosted clients together. The later plan change should retain this comparison.
- I kept the live GitHub comparison in the existing release adapter. The release process plan also proposed a separate comparison command in the evidence client. The adapter already owns the App identity, commit association, and Git history checks. The client still reads the immutable proposal and reruns the Rust guard before authorizing. Moving the compare command into the client would require moving those forge checks and updating the two trusted callers and the fake-forge tests.
- I used the existing Python release adapter for optional notes. The release-process plan proposed a separate TypeScript action and moving the evidence-store JSON loader into a shared directory. Python already has a strict loader and keeps calculation, patch selection and deterministic fallback in one command. It keeps a smaller tooling footprint, while a separate action would give the provider call its own entry point. Changing this would move the provider call, its schema, and the fake-provider cases to that action.
- Late proof is compared against the latest completed promotion plan after verifying the original merge. The plan requires late data to stay eligible after a boundary completes and leaves the replay comparison point open. Recomputing scope from a newer tip during every ingestion could match a later input change, but would require building a second plan inside the protected workflow. To change the approach, supply the admitted plan explicitly to late reconciliation and keep the same history and input verification.
- The protected workflow stores an immutable hosted run audit as supplemental evidence while the separate post-merge report producer is unfinished. The plan calls for retaining failures even when the build produced no report and refers to the separate run-record contract. Waiting for that producer would leave those attempts without durable context. Once it lands, store and validate its named artifacts alongside the supplemental audit or use them in place of it.
- The runtime acceptance reads the setup receipt from an identified commit on main and checks a separately supplied digest. The plan called for an immutable reference and left its form open. An Actions artifact avoids adding a repository file but expires or can be deleted. To switch, change the acceptance input reader and the setup runbook. The resource checks and write acceptance would stay the same.
- Interrupted import recovery keeps the staged manifest and its members in the same private bucket, addressed by their content digests. The alternative is to keep runner-local staging or recover proof from an external artifact. Local storage disappears between dispatches and an external artifact can expire or expose the source reports. Switching back would change how import restores bundle bytes and how protected runners persist staging.
- The setup receipt provides a measured estimate for each named growth class and the cleanup cadence. Runtime acceptance adds those estimates to observed evidence-bucket storage. The account usage job keeps its separate billed usage report. Extrapolating billed usage would require a longer measurement history and can hide one category’s growth in a flat aggregate. A reviewer can replace the projection formula and inputs without changing credential checks or the migration.
- The protected comparison refuses every unexplained live difference and leaves the documented inbox, missing blob, and promotion changes in independent fixtures. A live allowance list would accept evaluated differences but would need immutable per-cell approvals and could conceal drift. Choosing it would change comparison receipts and the authorization runbook.
- |-
  The protected retirement dispatch reads the migration comparison run, R2
  recovery run, disabled demonstration workflow ID, and release-pin digest
  from a file committed to main. The plan required those proofs and left
  their transport open. Dispatch inputs would be simpler to enter once,
  while a committed file gives both operations the same reviewable inputs
  and makes interrupted apply repeatable. Switching to inputs would change
  the dispatcher, its receipt binding, and the operator guide.
- |-
  The cleanup keeps the cutover `import` operation and retires only
  `compare` and its `import-run-id` input. The plan keeps "explicit
  migration/export readers", and runbook step 5 rolls back by inventory and
  export. The staged patch had dropped `import` from the choices but kept
  its code. Removing `import` as well would leave the tree smaller, but no
  Rust-only reader could restore a paused rollback that needs re-import. If
  the reviewer wants `import` gone, delete `run_import`, its choice in
  `evidence-cutover.yml`, and its control test in
  `test_evidence_cutover.py`.
- |-
  On a scope-receipt hit, CI now derives the fan-out from the carried plan
  with a new `affected_scope.py --project-scope PLAN` flag. It does not
  trust the receipt's stored projection. The spec requires receipts to carry
  the reviewed plan. The removed Python verifier re-derived the projection,
  and `--apply-to` would also recompute `preflight_reason`. Trusting the
  stored projection is simpler, but a receipt written by an older planner
  could then steer the fan-out. Choosing that would remove the flag, its
  three tests, and the `projected` branch in the `ci.yml` scope step.
- |-
  The cleanup removes the inert whole-run-reuse plumbing from `ci.yml`: the
  constant `reuse` output, the `ci-reporting` reuse step, and `REUSED` in
  `permission-scope`. It renames `validation` to "Admit head and read
  evidence authority" with a 10-minute timeout, and reporting now has two
  modes. The plan did not mention these. Leaving them would keep a job name
  and outputs that describe work CI no longer does. Restoring them means
  reverting those workflow lines and the toolkit reporting contract tests.
- |-
  After the cleanup, the pre-push hook treats `notes` like `paused`. It
  stages a bundle and public proof, prints an advisory on every push, and
  uploads nothing. The plan deletes the Python notes writers but says
  nothing about the hook under a reverted `notes` authority. Refusing to
  push under `notes` would be stricter, but it would block every developer
  during a rollback the operators are running. Changing this means editing
  the advisory branch in `scripts/ci-push/evidence.rs` and its `ci-push`
  tests.
- |-
  The cleanup deletes the bootstrap workflow and its orphan copy under
  `scripts/ci/fixtures/`. Distribution keeps its lookup by workflow file
  name, which fails closed when the file is absent. The plan retires the
  bootstrap route once its provenance is recorded. Keeping a stub workflow
  would leave a dispatchable path to the notes writers. If the reviewer
  wants the stub kept, restore the file from the base and the two toolkit
  bootstrap tests the patch removes.
- |-
  The patch removes `just fixtures-check`, `just differential`, and `just
  differential-check`. Those recipes replayed the frozen corpora against the
  deleted Python. The capture scripts stay as provenance, and `differential-report`
  stays. The plan did not decide these recipes. Keeping them would
  leave recipes that can only fail, and porting the replay to Rust
  duplicates the existing Rust corpus suites. Restoring them means also
  keeping the five deleted modules.
- |-
  The hook's private receipt names its host as `evidence-client`'s recorder
  does. That is `Darwin`, `Linux`, or `Windows`, plus the kernel release
  from Sniff outside Windows. The staged patch had written Rust's `macos`
  and the CI environment name. Keeping Rust's names would need a mapping in
  every reader that compares a hook receipt with a client receipt. Changing
  this touches `receipt_system` and `receipt_kernel` and the two tests named
  in the log.
- |-
  The cleanup patch leaves the demo workflow's comment fix out, so
  `worker-retirement.patch` (which deletes that file) applies on top of it
  independently. The two patches stage separate transitions. Folding the
  comment fix in would make the cleanup patch block the retirement patch. If
  they should be one artifact, regenerate them as one diff from the
  rehearsal.
- |-
  Two evidence-client tests that read `.github/ci/evidence-authority.json`
  no longer assume it says `notes`. The cutover test serves a `notes`
  fixture, and the HTTP test compares the reading with the shipped
  document's own state. Before, the authority-only `r2` PR in the runbook
  would have failed both. Keeping the old assertions would let that PR edit
  them too, but then the authority PR would no longer be authority-only.
  Reverting means restoring the two `Authority::Notes` assertions.
source_files_during_phase_2:
- .github/ci/evidence-authority.json
- Cargo.lock
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/migration.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/src/support.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/config.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cutover_state.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/contracts/pointers.rs
- evidence-client/lib/src/contracts/promotion_boundary.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/inbox_objects.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/operator/private.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/pending/manifest.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/provenance/setup.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/public_proof.rs
- evidence-client/lib/src/recording/public_staging.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/src/storage/pointer.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/common/memory.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/inbox_git.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/pending.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/provenance.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- just/ci-local.just
- just/devops.just
- scripts/ci-build-archive-tests.rs
- scripts/ci-plan-render.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/evidence_client.py
- scripts/ci/seed.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
docs_updated_during_phase_2:
- docs/cicd/schema-versions.md
- docs/dependencies.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/operations.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- schemas/ci-evidence.yaml
docs_created_during_phase_2:
- evidence-client/docs/inbox.md
skills_files_updated_during_phase_2:
- .claude/skills/os/windows.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3:
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/ci/schemas/contract.json
- .github/workflows/ci.yml
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- Cargo.toml
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/release.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/release_manifest.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/release/reconcile.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/robustness.rs
- prompts/release.md
- queue/cli/tests/cli_integration.rs
- release/guard/Cargo.toml
- release/guard/src/main.rs
- release/guard/tests/committed.rs
- release/justfile
- release/lib/Cargo.toml
- release/lib/examples/version_bump_check.rs
- release/lib/src/changelog.rs
- release/lib/src/git.rs
- release/lib/src/lib.rs
- release/lib/src/lockfile.rs
- release/lib/src/manifests.rs
- release/lib/tests/contracts.rs
- schemas/ci-evidence.yaml
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/local_evidence.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_distribution.py
- sniff/cli/tests/l1/snapshots.rs
- sniff/cli/tests/l1/snapshots/l1__snapshots__help_output.snap
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tree-hugger/cli/tests/fixtures/golden/symbols.json
- tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
- tree-hugger/cli/tests/symbols/golden.rs
- tree-hugger/lib/src/lib.rs
- tree-hugger/lib/src/shared/schema_v2/mod.rs
- unchained-ai/cli/tests/cli.rs
docs_updated_during_phase_3:
- .github/ci/README.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/release.md
docs_created_during_phase_3:
- release/README.md
- release/docs/dependencies.md
- release/docs/guard.md
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_4:
- .github/ci/environments.json
- .github/ci/schemas/contract.json
- .github/workflows/ci-infra-retry.yml
- .github/workflows/ci.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/evidence-monitoring.yml
- .github/workflows/pr-health.yml
- .github/workflows/release-publication.yml
- evidence-client/cli/src/actions.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/historical.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/hosted/audit.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/inbox_git.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/provenance.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/release-plan/plan.json
- justfile
- schemas/ci-evidence.yaml
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/reuse_validation.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_4:
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-validation.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-cutover.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/evidence-monitoring.yml
- evidence-client/cli/src/migration.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/tests/fixtures/parity_program.py
- scripts/ci/affected_scope.py
- scripts/ci/evidence_client_pin.py
- scripts/ci/evidence_cutover.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_evidence_cutover.py
- scripts/ci/test_setup_evidence_client.py
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_5:
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/installation.md
- evidence-client/docs/operations.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_6:
- .github/workflows/evidence-retirement.yml
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/historical.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/operator.rs
- evidence-client/lib/src/operator/cloudflare.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/operator/retirement.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/operator.rs
- scripts/Cargo.toml
- scripts/ci/affected_scope.py
- scripts/ci/evidence_retirement.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_evidence_retirement.py
docs_updated_during_phase_6:
- .github/ci/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence-store.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/operations.md
- evidence-client/docs/overview.md
- evidence-client/docs/retention.md
- evidence-client/docs/scope.md
docs_created_during_phase_6:
- evidence-client/docs/retirement.md
skills_files_updated_during_phase_6:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_7:
- evidence-client/cli/tests/l1/common.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/tests/l1/differential.rs
- scripts/ci-push/integration/evidence_fixture.rs
docs_updated_during_phase_7: []
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
- .claude/skills/os/SKILL.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
source_files_during_phase_8: []
docs_updated_during_phase_8: []
docs_created_during_phase_8: []
skills_files_updated_during_phase_8: []
source_files_during_phase_9: []
docs_updated_during_phase_9: []
docs_created_during_phase_9: []
skills_files_updated_during_phase_9: []
completed_phase: 7
source_code:
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/ci/environments.json
- .github/ci/evidence-authority.json
- .github/ci/schemas/contract.json
- .github/workflows/ci-infra-retry.yml
- .github/workflows/ci.yml
- .github/workflows/distribute-binaries.yml
- .github/workflows/evidence-client-bootstrap.yml
- .github/workflows/evidence-cutover.yml
- .github/workflows/evidence-ingest.yml
- .github/workflows/evidence-maintenance.yml
- .github/workflows/evidence-monitoring.yml
- .github/workflows/evidence-retirement.yml
- .github/workflows/pr-health.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- Cargo.toml
- darkmatter/cli/tests/l1/schema_validate_yaml.rs
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/actions.rs
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/src/migration.rs
- evidence-client/cli/src/operator.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/src/support.rs
- evidence-client/cli/tests/l1/common.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/cutover.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/operator.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/Cargo.toml
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/historical.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/config.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cutover_state.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/contracts/maintenance.rs
- evidence-client/lib/src/contracts/pointers.rs
- evidence-client/lib/src/contracts/promotion_boundary.rs
- evidence-client/lib/src/contracts/release_manifest.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/inbox_objects.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/hosted/audit.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/migration/import.rs
- evidence-client/lib/src/migration/mod.rs
- evidence-client/lib/src/operator.rs
- evidence-client/lib/src/operator/cloudflare.rs
- evidence-client/lib/src/operator/private.rs
- evidence-client/lib/src/operator/provision.rs
- evidence-client/lib/src/operator/retirement.rs
- evidence-client/lib/src/pending.rs
- evidence-client/lib/src/pending/manifest.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/provenance.rs
- evidence-client/lib/src/provenance/receipt.rs
- evidence-client/lib/src/provenance/setup.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/public_proof.rs
- evidence-client/lib/src/recording/public_staging.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/authorize.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/release/reconcile.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/src/retention.rs
- evidence-client/lib/src/retention/scan.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/src/storage/pointer.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/common/memory.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/cutover.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/documents.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/inbox_git.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/pending.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/provenance.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/robustness.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/parity_program.py
- evidence-client/tests/fixtures/release-plan/plan.json
- just/ci-local.just
- just/devops.just
- justfile
- prompts/release.md
- queue/cli/tests/cli_integration.rs
- release/guard/Cargo.toml
- release/guard/src/main.rs
- release/guard/tests/committed.rs
- release/justfile
- release/lib/Cargo.toml
- release/lib/examples/version_bump_check.rs
- release/lib/src/changelog.rs
- release/lib/src/git.rs
- release/lib/src/lib.rs
- release/lib/src/lockfile.rs
- release/lib/src/manifests.rs
- release/lib/tests/contracts.rs
- schemas/ci-evidence.yaml
- scripts/Cargo.toml
- scripts/ci-build-archive-tests.rs
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/push.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/distribution.py
- scripts/ci/evidence_client.py
- scripts/ci/evidence_client_pin.py
- scripts/ci/evidence_cutover.py
- scripts/ci/evidence_retirement.py
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/local_evidence.py
- scripts/ci/release_path.py
- scripts/ci/reuse_validation.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_distribution.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_evidence_cutover.py
- scripts/ci/test_evidence_retirement.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/test_setup_evidence_client.py
- scripts/cross-check.sh
- scripts/distribution/build.sh
- scripts/distribution/test_inspect.py
- sniff/cli/tests/l1/snapshots.rs
- sniff/cli/tests/l1/snapshots/l1__snapshots__help_output.snap
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tree-hugger/cli/tests/fixtures/golden/symbols.json
- tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
- tree-hugger/cli/tests/symbols/golden.rs
- tree-hugger/lib/src/lib.rs
- tree-hugger/lib/src/shared/schema_v2/mod.rs
- unchained-ai/cli/tests/cli.rs
documentation:
- .claude/skills/os/SKILL.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence-store.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/dependencies.md
- docs/distribution.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/installation.md
- evidence-client/docs/operations.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/release.md
- evidence-client/docs/retention.md
- evidence-client/docs/retirement.md
- evidence-client/docs/scope.md
- evidence-client/docs/storage.md
- features/2026-11-13-r2-evidence/caller-ledger.md
- release/README.md
- release/docs/dependencies.md
- release/docs/guard.md
- schemas/ci-evidence.yaml
phase_result:
  phase: 7
  status: complete
  checks:
  - command: just test evidence-client evidence-client-cli repo-deps test-toolkit
    outcome: passed
    evidence: 2,080 passed on the final tree. Two repo-deps real-cargo-build tests were 5.36 s and 5.12 s at load ~15 on 10 cores; alone they took 3.58 s and 4.97 s (cleared under the loaded-host rule)
  - command: cd evidence-client && just test
    outcome: passed
    evidence: 555 passed, one live case outside L1, zero slow
  - command: just test release release-cli queue-cli unchained-ai-cli sniff-detection-cli tree-hugger-cli
    outcome: passed
    evidence: 3,935 passed, zero slow
  - command: just test-githooks && just test-pre-push-hook
    outcome: passed
    evidence: 1 + 335 + 82 passed, zero slow
  - command: cd evidence-client && just lint; just _lint repo-deps; just _lint test-toolkit; just _lint release
    outcome: passed
    evidence: Clippy clean for all four
  - command: python3 -m unittest test_affected_scope test_evidence_retirement test_evidence_cutover test_ci_local test_resolved_plan
    outcome: passed
    evidence: 525 + 4 + 10 + 113 + 104 passed
  - command: just distribution-test
    outcome: passed
    evidence: distribution suites OK; binstall reports passed
  - command: just check-tier-coverage evidence-client scripts tools/test-toolkit release
    outcome: passed
    evidence: zero stranded
  - command: YAML load of 22 workflows and bash -n of 96 workflow Bash steps
    outcome: passed
    evidence: zero errors
  - command: git apply --check of notes-cleanup.patch (working tree) and worker-retirement.patch (activated rehearsal tree)
    outcome: passed
    evidence: both apply
  - command: cargo nextest run -p evidence-client -p evidence-client-cli (17 rollout-sequence witnesses)
    outcome: passed
    evidence: 17 of 17 passed in 1.3 s
  - command: just cross-check evidence-client / evidence-client-cli --os linux,wsl,windows
    outcome: passed
    evidence: 'Linux 506 + 49 and WSL2 506 + 49 with zero slow (the WSL2 CLI 10 s stall is fixed). Windows 503 + 49 passed; 4 evidence-client tests are 5.4-5.7 s only in the parallel build-win run after three attempts (os_failing: windows stays set)'
  - command: 'just cross-check repo-deps --os wsl parity:: push:: process::'
    outcome: passed
    evidence: 403 passed (68 ci-push integration), zero slow
  - command: git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py
    outcome: passed
    evidence: change_class package; packages claudine, claudine-cli, darkmatter, evidence-client, evidence-client-cli, repo-deps, test-toolkit; gates run, not skipped
implemented: true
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

## Phase 6

### Outcome

The code half of Phase 6 is built and tested. The live half is **blocked**:
this host has no credential that can reach the production accounts.

- **Cloudflare:** the only token is the 2022 Wrangler v1 OAuth token in
  `~/.wrangler`, which expired. `CLOUDFLARE_API_TOKEN` and R2 credentials
  are absent. Only `CLOUDFLARE_ACCOUNT_ID` is set.
- **GitHub:** `gh auth status` reports the stored token is invalid.

Without those credentials none of these can be done from here:

- create the production bucket, its lifecycle rule, and its tokens, and
  journal their IDs;
- run the inventory and the usage read over real data;
- create the `evidence-writer`, `client-bootstrap`, and
  `evidence-monitoring` environments and their secrets;
- dispatch the bootstrap and publish `evidence-client-cli-v0.1.0` with its
  five assets;
- generate `.github/ci/evidence-client-pin.json` from those assets;
- run the `real_` conditional-write check against the production bucket.

Every piece of code they need now exists. What the operator runs is in
`evidence-client/docs/operations.md` and `docs/distribution.md`. The
authority is still `notes`, so CI behaves exactly as before.

### How the phase ran

Three foreground subagents worked in parallel on disjoint files:

- **A:** operator provisioning, monitoring, and `operations.md`.
- **B:** distribution, the bootstrap workflow, and approval.
- **C:** the setup action, the installer, and the pin generator.

The orchestrator then:

- moved C's new Python suite onto the shared tool guard (`require_tools`),
  which a workflow-contract test enforces;
- registered that suite as a `repo-deps` companion in three places:
  `SUITE_REGISTRY`, `EXPECTED_COMPANION_OWNERS`, and `scripts/Cargo.toml`;
- added the monitoring workflow to the schedule-distinctness contract and
  gave it its own contract test;
- recorded the dist 0.34.0 Windows digest. The upstream `.sha256` sidecar
  reproduced the already-pinned `x86_64-unknown-linux-gnu` digest
  byte-for-byte, and the downloaded zip hashed to
  `7bb53fbc…80c6`;
- fixed the docs that drifted.

The gates ran once, after all three subagents had finished.

### Provision R2 resources (code complete; live run blocked)

`evidence-client operator` gains these commands:

- `provision inspect` and `provision apply`, each with `[--host NAME]...`,
  `[--secrets-dir DIR]`, and `[--journal PATH]`;
- `usage`;
- `inventory`.

The library modules are under `lib/src/operator/`: `cloudflare`,
`provision`, `usage`, `inventory`, `journal`, and `private`.

- **Credentials.** Management credentials come only from
  `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`. The test seam is
  `CLOUDFLARE_API_BASE_URL`, which accepts only https, or http to a loopback
  address. No secret, and not the account ID, reaches stdout, stderr, or the
  journal.
- **Bucket.** It must be the private Standard bucket
  `rusty-biscuit-evidence`. Public access (an r2.dev URL or a custom domain)
  or the wrong storage class is drift, and apply refuses it with nothing
  changed.
- **Lifecycle.** One rule expires `rb/superseded/` after 14 days. Cloudflare's
  exact default rule (abort multipart uploads after 7 days) is tolerated.
  Any other rule is drift and is never deleted.
- **Tokens.** Writer, reader, metrics, and one per host. Their secrets are
  written only to owner-only files: 0600 on Unix, and an owner-only DACL on
  Windows (new `config::restrict_to_owner`). The S3 secret is the SHA-256 of
  the token value. A host's file is a ready `config.json`. Apply only
  creates; drift is never revoked.
- **Usage.** Account-wide, so every bucket counts toward the Free
  allowances. Exit 0 is ok, 1 is an alert at 70% or more, and 7 is
  unavailable. A read the API refuses, a malformed answer, and a transport
  failure are all unavailable.
- **Inventory.** Read-only, using object credentials. It counts release
  pins, mixed-outcome records, revisions and indexes, superseded grace
  bytes, sweep pages, and blobs, plus an estimate of report and proof GETs.
- **Journal.** Append-only JSON lines in
  `~/.rusty-biscuit/evidence-client/operations/journal.jsonl`, owner-only.
- **Monitoring.** `.github/workflows/evidence-monitoring.yml` runs daily at
  12:45 and by dispatch, on the default branch only. It uses the
  `evidence-monitoring` environment and holds no `EVIDENCE_R2_*` value. It
  skips with a notice while the pin is absent, and it is not part of
  `ci-gate`.

### Package client assets (code complete; assets not built)

- **Approval.** `docs/deployment.yaml` approves `evidence-client-cli` with
  every channel false. `.github/distribution/rollout.json` drops its
  `approval` entry and keeps `bootstrap`, which is now pending only on the
  dispatch.
- **`distribution.py`.** New commands `bootstrap-select`,
  `bootstrap-certificate`, and `bootstrap-run`, and Windows support in plan
  validation and config rendering. Other packages keep their four Unix
  targets.
- **`release_path.py`.** New commands `bootstrap-check` and
  `bootstrap-publish`.
- **`scripts/distribution/`.** `inspect_archive.py` refuses a ZIP member
  outside its allowlist, and refuses traversal, links, nested, duplicate,
  and encrypted members, plus a second executable and a non-x86_64 console
  PE. `build.sh` builds and smoke-tests Windows, and `install_check.sh`
  gains an `archive` mode.
- **`setup-dist`.** Finds Python on Windows, maps the MSVC host, and unpacks
  ZIP files.
- **Distribution workflow.** `distribute-binaries.yml` gains:
  - a `bootstrap` dispatch mode;
  - Windows build, smoke, and install legs;
  - a `bootstrap-certificate` job, for `evidence-client-cli-v0.1.0` only,
    that finds the bootstrap run through the GitHub API (never the Release
    body), and passes `--bootstrap-certificate` to preflight and upload;
  - a fix for upload rechecks of reused bundles, which kept a
    `distribution-bundle-run` artifact.
- **Bootstrap workflow.** New `.github/workflows/evidence-client-bootstrap.yml`:
  dispatch-only, on main, in group `r2-release-publication` with no
  cancellation. It has two jobs:
  - `Verify bootstrap evidence`: requires the `notes` authority, resolves
    the frozen plan, checks Git-note evidence with `local_evidence.py`,
    takes lint and check proof from main's push `ci.yml` run, checks the
    bundle, and uploads the certificate before any tag;
  - `Publish bootstrap release`: mints the App token in the
    `client-bootstrap` environment and makes one per-package release-plz
    call.

  Neither job runs the evidence client.
- **Installer.** `.github/actions/setup-evidence-client/` is a composite
  action whose `install.py` is stdlib-only Python. It:
  - maps the runner from `platform`, so WSL2 gets the GNU Linux asset;
  - downloads the asset and verifies its size and SHA-256 before
    extracting;
  - checks the archive's members against an allowlist;
  - installs atomically, recovering a partial install;
  - checks `--version` and `compatibility` against the pin;
  - exports `GITHUB_PATH` and `BISCUIT_EVIDENCE_CLIENT`.

  A missing pin is a visible failure.
- **Pin generator.** `scripts/ci/evidence_client_pin.py` has `generate` and
  `check`. The pin format is `evidence_client_pin` v1, documented in
  `evidence-client/docs/installation.md`. The pin itself was **not**
  created, because only the real release's assets can produce it.

### Prove native behavior

See "Cross-OS" under Gates.

### Publish bootstrap pin

Blocked, as described under Outcome. The `real_` live test was not added in
this phase. It runs only against the production bucket, which does not
exist yet, so the next phase that has credentials writes and runs it.

### Gates

All of these ran after every subagent had finished.

- **`just test` (evidence-client):** 458 tests, 458 passed, "none at or
  above 5.0s". The load average was about 5 on this 16+-core host. The new
  `real_` test was added afterwards. Without credentials it skips, run
  alone in 0.02 s. `test_layout` passed with it in place.
- **`just lint` (evidence-client):** exit 0, no warnings.
- **`just check-tier-coverage evidence-client`:** 0 stranded, both before
  and after `test-real` became a live recipe.
- **Qualification corpus:** `python3 -I
  evidence-client/tests/fixtures/qualification/capture.py` changed only the
  `scripts/ci/affected_scope.py` source hash in `manifest.json`. Then
  `just fixtures-check` passed: parity 297 of 297, and the qualification
  corpus is up to date.
- **`test-toolkit`:** the `ci_workflow_contracts` binary passed 244 of 244,
  including after the `build-images.json` change.
- **Distribution:** `just distribution-test` (which includes
  `test_distribution` and `test_inspect`) passed 499 tests.
- **Setup action:** `test_setup_evidence_client.py` passed 35 tests.
- **Planner:**
  `test_affected_scope.SuiteOwnershipRegistryTests` passed 13 tests; it is
  the class that pins the companion registry. The rest of that module was
  not run (over 10 minutes); its only edit is the one registry row this
  class checks.
- **`repo-deps`:** its Rust tests were not run. Its only change is
  `scripts/Cargo.toml`'s `companion-suites` metadata, which the class above
  validates, and no Rust code changed.

- **Scope calculator** (run on the final tree): `git status --porcelain
  --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py` gives `packages` = `evidence-client`,
  `evidence-client-cli`, `repo-deps`, `test-toolkit`, and `darkmatter`, with
  `change_class` = `package`, so the gates were required and ran.
  - `darkmatter` is a narrowed test-input cell: two shipped-schema tests
    read `docs/cicd/evidence-ingestion.md` and
    `.claude/skills/os/windows.md`. Both passed:
    `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively`
    and `shipped_markdown_named_type_references_resolve`.
- No pre-existing or skipped failures remain on macOS.

### Cross-OS (Prove native behavior)

This is runtime evidence on real hosts, not cross-compilation. Each leg ran
the focused L1 suite through `just cross-check`, which runs canonical
nextest on the declared `BUILD_*` hosts.

- **macOS (local):** `evidence-client` and `evidence-client-cli`, 458 of
  458.
- **Linux (`build-linux`):** `evidence-client` 411 of 411 (1 skipped: the
  `real_` test), and `evidence-client-cli` 47 of 47.
- **WSL2 (`build-wsl`):** `evidence-client` 411 of 411 (1 skipped: the
  `real_` test), and `evidence-client-cli` 47 of 47. The installer suite (35 tests: local asset server,
  archive allowlists, partial-install recovery, and quoted paths) passed in
  the guest with `env -i PATH=/usr/bin:/bin`, where `cargo` is absent. That
  is toolchain-free execution.
- **Native Windows (`build-win`): not run, because of rig storage.** The
  build and the test listing succeeded (408 tests expected). Then the
  repository's storage preflight refused the run: the `B:` volume had 48.1
  GiB free against its 50 GiB floor, and the automatic sweep freed nothing.
  `just cross-check-refresh --os windows --dry-run` found nothing it may
  retire. The space is held by other checkouts' clones (`shazam--*`, a
  4-day-old standalone `rusty-biscuit`) and by the kache store. The `os`
  skill says to free space or use another host, never to override the
  floor. No other Windows host exists, and nothing there is this session's
  to delete. A later read showed 49.2 GiB free.

  This is not a test failure, so `os_failing` is not set. The Windows-only
  code still unproven at runtime:
  - the new owner-only DACL in `config::restrict_to_owner`;
  - Windows paths in the operator's secret and journal files;
  - the MSVC archive and installer legs.

  The post-merge run covers it on Windows CI.

### Requirement → test mapping

| Requirement | Tests |
| --- | --- |
| bucket inspect/apply idempotent; public access or wrong class is drift, refused, nothing deleted | `operator::inspect_reports_an_empty_account_missing_and_sends_no_write`, `apply_creates_the_bucket_rule_and_tokens_and_a_rerun_writes_nothing`, `a_correct_account_is_a_no_op_for_apply`, `public_access_or_the_wrong_storage_class_is_drift_and_apply_changes_nothing` |
| lifecycle: only `rb/superseded/` at 14 days; foreign rule refused and kept | `an_absent_grace_rule_is_added_beside_the_tolerated_default_and_nothing_else`, `a_bucket_without_any_rule_gets_only_the_grace_rule`, `a_foreign_or_wrong_lifecycle_rule_is_drift_refused_and_kept` |
| separately revocable tokens; secrets only in owner-only files; derived S3 secret | `created_secrets_land_only_in_owner_restricted_files_with_the_derived_s3_secret`, `the_s3_secret_is_the_sha256_hex_of_the_token_value`, `wrongly_scoped_inactive_duplicate_or_extra_tokens_are_drift_and_never_revoked`, `a_secret_file_already_in_place_refuses_apply_before_any_write`, `a_failed_write_is_sent_once`; CLI `apply_writes_secrets_only_to_private_files_and_journals_ids` |
| account-wide usage, 70% alert boundary, unavailable state | `usage_below_seventy_percent_is_ok_and_aggregates_every_bucket`, `usage_alerts_at_exactly_seventy_percent_of_any_allowance_and_not_at_69_9`, `operations_are_classified_as_the_pricing_page_bills_them`, `unreadable_metrics_are_unavailable_never_ok`, `a_transport_failure_is_retried_with_the_injected_delay_and_then_unavailable`; CLI `usage_exits_0_ok_1_alert_and_7_unavailable` |
| capacity inventory | `the_inventory_counts_each_class_and_reads_every_indexed_record`, `an_unreadable_index_is_reported_not_counted`; CLI `inventory_without_object_credentials_exits_2` |
| durable redacted journal | `journal_lines_carry_ids_and_no_secret_in_an_owner_only_file`, `an_unprotected_journal_or_secrets_directory_is_refused` |
| management credentials never as arguments; missing → exit 2, nothing sent | `missing_or_invalid_management_credentials_are_invalid_input_naming_no_value`, `the_api_base_is_https_or_loopback_http_only`; CLI `missing_management_credentials_exit_2_with_empty_stdout_and_no_request`, `a_plain_http_api_base_off_loopback_is_refused` |
| monitoring workflow protected, metrics-only, not in `ci-gate` | `ci_workflow_contracts::evidence_monitoring_is_protected_and_holds_no_object_credential`, `scheduled_workflows_are_operationally_distinct` |
| approval with every channel false; no other package gains Windows | `test_distribution` approval and target cases (B) |
| archive member allowlist, traversal, links, wrong target/hash/version | `scripts/distribution/test_inspect.py` ZIP cases; `test_setup_evidence_client.ArchiveTests`, `InstallTests` wrong digest/size/target/version/compatibility |
| unavailable asset is a visible failure, never a skip | `InstallTests` 404 and unreachable host; `ActionTests` missing pin; `test_distribution` unavailable-asset cases |
| partial installation recovery; quoted paths | `InstallTests` partial and leftover cleanup, reuse of a complete install, a path with spaces and quotes |
| toolchain-free WSL2 execution | the installer suite on `build-wsl` without `cargo` (above) |
| bootstrap: dispatch-only, main-only, exact job names, certificate before tag, no evidence-client, shared no-cancel group | `the_client_bootstrap_is_a_default_branch_dispatch_on_the_shared_publication_group`, `the_client_bootstrap_certifies_from_notes_before_any_tag_is_written`, `distribution_reads_the_bootstrap_certificate_for_the_bootstrap_tag_only`, `release_path_bootstraps_the_client_once_without_the_evidence_client` |
| pin generated only from real immutable assets; strict pin loader | `GeneratorTests` (digest/target/version/tag/commit disagreement, round trip identical bytes), `PinLoaderTests` (field and document matrix) |
| live create-only / exact-ETag / stale-ETag check | `real_conditional_writes::r2_refuses_a_second_create_and_a_stale_etag_and_replaces_at_the_exact_one` (written, not yet run live) |

The Input Robustness Matrix applies to the Cloudflare API responses
(through the shared located reader `At`) and to the pin loader. Both state
the default outcome once: a located error, and nothing applied or
installed. The rows are in `evidence-client/docs/input-validation.md` and
in `PinLoaderTests`. Each loader tests duplicate keys and trailing content
once.

### Plan checkboxes

All four Phase 6 tasks stay unchecked, because none is fully done:

- "Provision R2 resources": the code is complete, but the live
  provisioning, inventory, and usage reads have not run.
- "Package client assets": the code is complete, but the five assets have
  not been built or published.
- "Prove native behavior": macOS, Linux, and WSL2 are proven; native Windows
  is not (rig storage, above).
- "Publish bootstrap pin": blocked on credentials.

### Rerun (2026-11-18): FAILED, still blocked

This run re-attempted Phase 6. Nothing changed since the first run, so the
live half is still blocked. Preconditions, checked at the start:

- `CLOUDFLARE_API_TOKEN` is unset. Only `CLOUDFLARE_ACCOUNT_ID` (plus the old
  Worker's `EVIDENCE_STORE_*` variables) is exported. The only Wrangler
  credential, `~/.wrangler/config/default.toml`, expired on 2022-05-15.
- `gh auth status`: "The token in default is invalid."
- `python3 scripts/ci/evidence_client.py authority` prints `notes`.
- `.github/ci/evidence-client-pin.json` and
  `~/.rusty-biscuit/evidence-client/` do not exist, so no provisioning has
  happened outside this session either.

The code for all four tasks was committed by the first run; the working tree
was clean at the start of this rerun. The only item not blocked by
credentials was the native Windows proof, which the first run lost to the
Windows rig's storage floor. This run retried it:

- `just cross-check evidence-client --os windows` failed before building:
  `ssh: connect to host 192.168.100.64 port 2222: Network is unreachable`.
  The route goes through the `utun4` VPN interface, and `nc -z` to the port
  also failed. The rig is offline from this host, so no Windows evidence was
  produced. This is not a test failure, so `os_failing` is not set.

No source, doc, or skill file was changed, and no Phase 6 task was checked
off; the reasons in "Plan checkboxes" above still hold. The
`*_during_phase_6` frontmatter keys keep the first run's values, which still
describe every file Phase 6 changed.

#### Gates for the rerun

Scope calculator over the working tree, after every edit in this rerun:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

Output: `"packages": []`, `change_class: documentation`. The only changed
files are this log and the plan's `phase:` key (set by the pipeline). So
`just test` and `just lint` were skipped, as the phase rules allow. The first
run's gates (458 passed, lint clean, 0 stranded) stand for the committed code.

#### What unblocks Phase 6

1. A Cloudflare API token (`CLOUDFLARE_API_TOKEN`, account-scoped for R2 and
   API tokens) exported on the operator host, and a valid `gh` login.
2. The Windows rig (`build-win`) reachable over the VPN, with at least 50 GiB
   free on its build volume.
3. Then rerun Phase 6: the operator steps in
   `evidence-client/docs/operations.md`, the bootstrap dispatch in
   `docs/distribution.md`, the pin generation, the `real_` conditional-write
   test via `just test-real`, and `just cross-check evidence-client --os
   windows` (and `evidence-client-cli`).

## Phase 7

### Preconditions at start (2026-11-15)

Phase 6's live half is still blocked on this host, re-checked at the start of
this phase:

- `CLOUDFLARE_API_TOKEN` is unset (only `CLOUDFLARE_ACCOUNT_ID` is exported);
  the only Wrangler credential is the expired 2022 OAuth token.
- `gh auth status`: "The token in default is invalid."
- `.github/ci/evidence-client-pin.json` does not exist;
  `scripts/ci/evidence_client.py authority` prints `notes`.

Wave 13 (coordinated activation) needs the production bucket, the pin, the
deployed retention certificate, and the capacity inventory, so it cannot run.
Wave 12 needs none of them. Its code is built and tested against the
in-memory store and Git fixtures, and its differential comparison runs over
this repository's real note refs (`refs/notes/ci-local/*`,
`refs/notes/ci-remote/*`).

### Wave 12: Implement resumable migration (complete)

Built by a foreground subagent, then reviewed and gated by the orchestrator.

- `lib/src/migration.rs` became `lib/src/migration/{mod,notes,originals,import,export}.rs`.
  `read_authority` is unchanged.
    - `notes` enumerates `refs/notes/ci-local/<env>` and `refs/notes/ci-remote/<env>`.
      It refuses `refs/notes/ci-local/scope`.
    - `originals` fetches report and proof bytes from the host directory or the
      GitHub artifact, checking digest and length.
    - `import` plans, checkpoints, writes through the recording/pending path, and
      resumes.
    - `export` (`NoteRepository`, `GitNotes`) is the rollback path.
- A new `migration_journal` v1 contract is stored at `rb/control/migration.json`
  with an 8 MiB read limit. It is saved create-only before the first write and
  ETag-conditional after every write; a lost condition stops the import as
  Unavailable.
- `recording.rs` was refactored with no behavior change: `CollectionRecords::records`,
  `bundle_manifest`, and a `pub(crate)` `with_predecessors`. The import builds
  bundles exactly as recording does.
- CLI: `import-notes` (with `--dry-run`, the read-only pre-cutover inventory) and
  `export-notes`, in `cli/src/migration.rs`.
- Tests: 15 L1 tests in `lib/tests/l1/migration.rs` and 5 in
  `cli/tests/l1/migration.rs`. The requirement-to-test mapping is below.
- No live import was run, because no store credential exists.

| Requirement | Test |
| --- | --- |
| v3 IDs and bytes kept; note refs unchanged; scope ref refused | `migration::import_keeps_collection_ids_and_bytes_and_leaves_every_note_ref_unchanged`, `migration::journal_refuses_each_broken_invariant_at_its_location` |
| v2 adapted exactly once | `migration::import_adapts_a_version_2_receipt_exactly_once` |
| v1 becomes an exact-tree `legacy/` record | `migration::import_writes_a_version_1_receipt_unchanged_as_an_exact_tree_legacy_record` |
| Missing bytes are `unavailable` and never a pass; failure history kept | `migration::import_journals_missing_report_bytes_as_unavailable_and_keeps_failure_history` |
| Every record reconciled; open-PR commits never imported; a rerun is a no-op | `migration::import_reconciles_every_source_record_and_never_imports_pull_request_commits` |
| Resume without duplicate effects | `migration::import_resumes_after_an_interrupted_write_without_repeating_an_effect` |
| Pending bundles reconciled separately | `migration::import_reconciles_local_pending_bundles_without_publishing_them` |
| The inventory writes nothing | `migration::import_dry_run_plans_the_inventory_and_writes_nothing`; CLI `migration::import_notes_dry_run_prints_the_inventory_and_writes_nothing` |
| Refused once the authority is `r2` | `migration::import_refuses_once_the_authority_is_r2` |
| Journal loader and field matrix | `migration::journal_round_trips_through_its_canonical_form`, `migration::journal_loader_refuses_duplicate_keys_trailing_content_and_other_versions`, `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location` |
| Export round trip into an isolated repository | `migration::export_writes_post_cutover_failures_back_to_notes_in_an_isolated_repository`, `migration::export_without_a_journal_is_missing` |
| CLI wiring | `migration::import_notes_refuses_a_plan_without_main_s_tip_with_exit_2_and_empty_stdout`, `migration::import_notes_without_a_store_refuses_to_write_with_exit_2`, `migration::export_notes_accepts_a_repository_and_then_needs_the_store`, `migration::export_notes_refuses_a_target_that_is_not_a_repository_with_exit_2` |

There is no CLI success test for `export-notes`. The store configuration
requires https, and the R2 retry ladder outlasts the 5 s budget. The library
test covers the success path through the same `GitNotes`.

### Wave 12: Compare verifier decisions (complete)

- The new fixture `evidence-client/tests/fixtures/differential/` (2.2 MB) holds:
    - `capture.py`, a stdlib-only driver with a `/tmp` sandbox that snapshots this
      repository's real env note refs and the needed objects into `objects.pack`,
      pins `affected_scope.py` plans, and records the Python verifier's decisions
      in `python.json`;
    - `classify.py`, which writes `expected/` only from causes it can prove;
    - the checked-in `report.json`.
- `lib/tests/l1/differential.rs` has 12 tests, one per scenario through
  `macro_rules!`, plus a guard test. Each rebuilds the fixture, imports through
  `import_notes` into the memory store, runs `EvidenceClient::evaluate`, and
  compares every dimension. A stale expectation fails the test.
- Recipes: `just differential`, `just differential-report`, and
  `just differential-check`; the check is also wired into `fixtures-check`.
- Docs: a new `evidence-client/docs/differential.md`.
- Mismatches found:
    - **Rust defect, fixed.** One observation filed under both its gate-input
      identity key and its exact-tree key came back as two candidates, so each
      rejection was reported twice. `merge_duplicates` in `qualification/lookup.rs`
      fixes it. The regression test
      `evaluate::one_observation_found_under_two_keys_is_one_candidate` fails
      without the fix.
    - **`durable-blob-availability` (24 expected entries).** These are intended.
    - **`identity-keyed-lookup` (54 entries, all rejection diagnostics).** Python
      rejects evidence that Rust's point lookup never reads, and neither side
      accepts it. This class is not among the plan's named causes, so it is a
      decision for review.
- Final `report.json` counts: 0 unexplained, 0 stale.

| Dimension | Compared | Agreed | Expected |
| --- | --- | --- | --- |
| accepted | 9 | 1 | 8 |
| selected | 1 | 1 | 0 |
| rejections | 68 | 6 | 62 |
| conflicts | 0 | 0 | 0 |
| blockers | 4 | 4 | 0 |
| scope | 142 | 134 | 8 |
| certification | 2 | 2 | 0 |
| whole-run reuse | 7 | 7 | 0 |

The real data has no conflicts and no squash/rebase promotion, so neither has
a fixture here; the promotion tests from Phase 4 still cover promotion.

#### A slow test, fixed at its cause

The first area gate recorded
`differential::differential_main_tip_claudine_decisions_match_the_python` at
5.914 s on a quiet host (load 3.3 on 10 cores) and 4.42 s alone.

- Instrumenting the test showed the import taking about 3.9 s for 7 writes.
- `sample <pid>` put `__fcntl` (`F_FULLFSYNC`) at about 611 of roughly 900 busy
  samples.
- The fix is a test-only seam: a new `test-fixtures` feature, enabled through a
  self dev-dependency, adds `PendingStore::open_unflushed`. Production `open`
  still flushes every file and directory. The differential tests use the seam,
  and each now takes 1.1–1.9 s.
- The subagent's serialized nextest group (`max-threads = 1`) was removed, so
  `.config/nextest.toml` is unchanged from HEAD. The `os` skill's macOS page
  records the flush cost and the fix.
- Kept from the subagent's speed work:
    - a memoized Just gate-entry cache in `git_inputs/identity.rs`, keyed by the
      Just files' blob listing, with no behavior change;
    - `[profile.test.package.sha2] opt-level = 3` in the root `Cargo.toml`.
      `affected_scope.py Cargo.toml` alone selects 3 packages, not the workspace.

### Wave 13: blocked (not started)

"Switch all publishers" and "Exercise recovery paths" were not attempted. The
activation CAS requires a pin and portability report, a deployed retention
certificate, a capacity inventory, and a reachable production bucket. None of
them exists, because Phase 6's live steps never ran (no Cloudflare API token,
and an invalid GitHub token). Writing `rb/control/cutover.json` or moving the
authority would also break every hosted job that installs the client from the
nonexistent pin. The authority stays `notes`.

### Gates

- `just test` (evidence-client area), final run: 491 passed, 1 skipped,
  "none at or above 5.0s" (load average 5.6 on 10 cores).
- `just lint` (evidence-client): clean.
- `just check-tier-coverage evidence-client`: 0 stranded.
- `just differential-check`: Python replay matches; 12 passed.
- Dependent package `repo-deps` (its `ci-push` uses the library), with
  `-E 'test(/bucket::|orchestration::|ci_push.*evidence/)'`: 87 passed.
- Scope calculator over the working tree
  (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`):
  `change_class: package`, with packages evidence-client, evidence-client-cli,
  repo-deps, test-toolkit, darkmatter, simplified-schema, and sniff. The tree
  still holds Phase 6's uncommitted edits, so the gates were required and ran.
- `just cross-check evidence-client --os windows`: **not run.** The Windows rig's
  Cargo storage preflight refused to start, because its volume has 41.6 GiB free
  against a 50 GiB minimum and the automatic sweep freed nothing. The guard was
  not overridden. No Windows test failed; no Windows evidence exists for this
  phase. Post-merge CI runs Windows.

### Rerun (2026-11-18): FAILED, Wave 13 still blocked

This run re-attempted Phase 7. Wave 12 is complete and committed
(`b495263ce`, `b2a34b4dc`), so the only open work is Wave 13. Wave 13 cannot
start. Preconditions, checked at the start of this run:

- `CLOUDFLARE_API_TOKEN` is unset. The environment exports only
  `CLOUDFLARE_ACCOUNT_ID` and the old Worker service's
  `EVIDENCE_STORE_ENDPOINT` and `EVIDENCE_STORE_ACCEPTANCE_REPO`. The R2
  client reads none of these, and none of them is a bucket credential. The
  only Wrangler credential, `~/.wrangler/config/default.toml`, expired on
  2022-05-15.
- `gh auth status`: "The token in default is invalid."
- `python3 scripts/ci/evidence_client.py authority` prints `notes`.
- `.github/ci/evidence-client-pin.json` does not exist.

"Switch all publishers" gates the activation CAS on five inputs: the pin and
its portability report, zero-mismatch parity, a completed import
reconciliation against the production bucket, a deployed retention
certificate, and a capacity inventory. Only parity exists (Wave 12's
`report.json`). "Exercise recovery paths" injects failures around that same
CAS and replays protected ingestion against the live workflow, so it depends
on the switch. Two shortcuts were rejected:

- Faking the activation against the in-memory store would prove nothing that
  the existing L1 tests do not already prove.
- Writing `rb/control/cutover.json` or the pin by hand would point every
  hosted job at a client release that does not exist.

The authority stays `notes`. No source, doc, or skill file was changed, and
neither Wave 13 task was checked off. The `*_during_phase_7` frontmatter keys
keep the first run's values, which still describe every file Phase 7 changed.

#### Gates for the rerun

Scope calculator over the working tree, after every edit in this run:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

Output: `"packages": []`, `change_class: documentation`. The only changed
files are this log and the plan (Phase 6's uncommitted rerun log plus the
pipeline's `phase:` key). So `just test` and `just lint` were skipped, as the
phase rules allow, and no cross-OS check was needed. The first run's gates
(491 passed, lint clean, 0 stranded, differential check passing) stand for
Wave 12's committed code.

#### What unblocks Wave 13

The same steps that unblock Phase 6:

1. Export `CLOUDFLARE_API_TOKEN` (account-scoped for R2 and API tokens) and
   restore a valid `gh` login.
2. Make `build-win` reachable, with at least 50 GiB free on its build volume.
3. Run Phase 6's live steps (`evidence-client/docs/operations.md`,
   `docs/distribution.md`), then Phase 7 Wave 13, then Phases 8 and 9.

## Phase 8

### Result: FAILED, blocked before any work (2026-11-15)

Phase 8 consolidates callers onto R2 and deletes the old Python verifier. The
plan allows that only after Phase 7's Wave 13 has made R2 the sole authority,
and Wave 13 has not run. Preconditions checked at the start of this phase:

- `python3 scripts/ci/evidence_client.py authority` prints `notes`.
- `CLOUDFLARE_API_TOKEN` is unset.
- `gh auth status`: "The token in default is invalid."
- `.github/ci/evidence-client-pin.json` does not exist.

The five modules Wave 14 deletes are still the live notes-authority path:

| Module | Live callers outside its own tests |
| --- | --- |
| `local_evidence.py` | `.github/workflows/ci.yml`, `evidence-client-bootstrap.yml`, `just/ci-local.just`, `scripts/ci-push/*`, `affected_scope.py`, `seed.py`, `evidence_client.py` |
| `observation_notes.py` | `scripts/cross-check.sh`, `scripts/ci-push/evidence.rs`, `local_evidence.py`, `hosted_observations.py` |
| `hosted_observations.py` | `.github/workflows/{ci,_package-ci,_wsl-ci}.yml`, `affected_scope.py` |
| `reuse_validation.py` | `.github/workflows/{ci,_area-ci}.yml`, `affected_scope.py`, `schema.py` |
| `evidence_index.py` | `just/ci-local.just` |

Deleting them now would break hosted CI and the pre-push hook. Rewriting the
current docs (`docs/cicd/evidence*.md`, the skills, `CLAUDE.md`) to describe
R2 as the authority would make them describe behavior that does not exist.
Wave 15 validates Wave 14's result, so it has nothing to validate. No file
outside this log and the plan's frontmatter was changed, and no Phase 8 task
was checked off.

### What unblocks Phase 8

1. A Cloudflare API token and a valid `gh` login on the operator host.
2. Phase 6's operator steps (listed in the Phase 6 section).
3. Phase 7 Wave 13: build the operator pause/activate commands, then run the
   final import (re-recording the differential fixture if `main`'s notes have
   moved) and the activation CAS to `r2`.
4. A rerun of Phase 8 from the start.

### Gates

Scope calculator over the working tree, after every edit in this phase:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

Output: `"packages": []`, `change_class: documentation`. The only changed
files are this log and the plan. So `just test` and `just lint` were skipped,
as the phase rules allow, and no cross-OS check was needed.

### Rerun (2026-11-18): FAILED, still blocked

This rerun came right after the Phase 7 rerun, which also failed: Wave 13 did
not run. I checked the preconditions again at the start, and none has changed:

- `CLOUDFLARE_API_TOKEN` is unset.
- `gh auth status`: "The token in default is invalid."
- `python3 scripts/ci/evidence_client.py authority` prints `notes`.
- `.github/ci/evidence-client-pin.json` does not exist.

The modules that Wave 14 deletes are still the live notes path. A recount of
files that reference each module (outside the module itself and `test_*`
files, under `scripts/`, `.github/`, `just/`, and the root `justfile`) gives:
`local_evidence` 23, `observation_notes` 10, `hosted_observations` 7,
`reuse_validation` 6, `evidence_index` 1. `.github/workflows/ci.yml` and
`evidence-client-bootstrap.yml` still import them. The table and reasoning in
the first run above still apply. I did not delete code, rewrite current docs,
or check off any task. Deleting code would break hosted CI and the pre-push
hook while the authority is `notes`. Rewritten docs would describe R2 behavior
that is not live. Wave 15 would have nothing to validate. No decision was
made for review.

To unblock, follow the same order as before: the credentials, then Phase 6's
operator steps, then Phase 7 Wave 13, then Phase 8 from the start.

Gates: I ran the scope calculator over the working tree after this edit. It
reported `"packages": []` and `change_class: documentation`, because the only
changed file is this log. So `just test`, `just lint`, and the cross-OS check
were skipped.

## Phase 9

### Result: FAILED, blocked before any work (2026-11-15)

Phase 9 retires the old Cloudflare Worker service and deletes its package. The
plan allows that only after Phase 8's checkpoint (live callers no longer use the
Worker or the old Python) and with R2 as the sole authority. Phase 8 failed
without starting, and Phase 7's Wave 13 has still not run. Preconditions checked
at the start of this phase:

- `python3 scripts/ci/evidence_client.py authority` prints `notes`.
- `CLOUDFLARE_API_TOKEN` is unset, so no Cloudflare resource can be listed or deleted.
- `gh auth status`: "The token in default is invalid."
- `.github/ci/evidence-client-pin.json` does not exist.
- `operator retire-worker-store` is not implemented;
  `evidence-client/lib/src/operator.rs` says cutover and retirement are not
  there yet.

Why neither wave could be done offline:

- **Wave 16 (retire the Cloudflare service).** The command must assert the
  `r2` cutover, reconciled migration and pending state, and zero live references
  before it deletes anything. None of these holds. Deleting the resources needs
  the Cloudflare API. Building the command alone, with nothing true for its
  preconditions to check, would be speculative. A run that "succeeds" in this
  state is exactly what the plan forbids.
- **Wave 17 (delete the Worker package).** `tools/evidence-store/` is still
  referenced by the root `justfile`, `pnpm-workspace.yaml`, and
  `.github/workflows/evidence-store-demo.yml`. Its configuration is also where
  the exact resource inventory for retirement comes from. The plan says never
  to claim retirement from code deletion alone. Deleting the package first would
  also lose the record of what has to be retired.

No file outside this log and the plan's frontmatter was changed, and no Phase 9
task was checked off. The plan, log, and spec are not marked `implemented`.

### What unblocks Phase 9

1. A Cloudflare API token and a valid `gh` login on the operator host.
2. Phase 6's operator steps (listed in the Phase 6 section).
3. Phase 7 Wave 13: activation to `r2`.
4. A rerun of Phase 8 from the start.
5. A rerun of Phase 9 from the start.

### Gates

Scope calculator over the working tree, after every edit in this phase:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

Output: `"packages": []`, `change_class: documentation`. The only changed
files are this log and the plan. So `just test` and `just lint` were skipped,
as the phase rules allow, and no cross-OS check was needed.


## Phase 1

### Revised plan attempt f2484fd5-6639-484e-a735-58cf20c3dad3

The November 19 seven-phase sequence starts from the already implemented Rust
client. Live bootstrap, cutover, and retirement belong to the production
rollout. The older phase entries and evidence remain above.

#### Requirement-to-test mapping

| Requirement | Boundary and verification |
| --- | --- |
| Preserve hosted, hook, rig, seed and legacy inputs, including v1/v2 receipts and v3 observations | F1/L1 synthetic validator cases and F3/L1 for the captured Python document formats and bytes (`parity_receipt_adapter_matches_observation_notes`, `parity_collections_parse_with_frozen_identities`, qualification and differential replay, `hosted::the_emitted_fixture_reads_as_an_envelope`). The caller ledger pins their Git trees and the byte-preserving attributes. |
| Describe planned interfaces while retaining active version numbers | F1/L1 existing compatibility and schema changelog checks, plus the registry's existing shipped schema corpus test. F2/L1 `schema_validate_yaml::the_ci_evidence_schema_validates_and_locates_a_malformed_type` runs the real `md schema validate` against the repository schema and a copy with the planned revision declaration replaced by a numeric value. It asserts the accepted document and a located nonzero refusal. |
| Preserve bootstrap and retirement identities | Compare ledger paths, Git attributes and settings against the tracked bootstrap action, workflows and Wrangler configuration. Runtime mutations are outside this phase. |

The schema is descriptive. No runtime loader, field validator, persistence
writer or proof reader changes in this phase. Existing strict-document and
YAML loader suites cover the supported syntax, duplicate keys, trailing
content and value shapes. The new CLI case exercises declaration wiring
with the unedited artifact and one malformed shape. It writes and rereads
each test input in a temporary fixture and performs no external operation.

#### Baseline and gate results

- `python3 scripts/ci/evidence_client.py authority` returned `notes`.
  `evidence-client compatibility` reported collection 3, receipts 1/2,
  resolved plan 7, and generation 1 for the current pointer, sweep and
  release envelopes.
- All eight fixture Git tree pins matched HEAD and their worktree bytes.
  `git check-attr` and `git ls-files --eol` confirmed the byte attributes and
  stored line endings in the ledger. The schema version table now identifies
  both the Rust and Python certification readers.
- `cd evidence-client && just test` passed 492 tests with zero slow tests.
  The one skipped test was the opt-in live R2 check.
  `cd evidence-client && just lint` passed for both crates.
- `cd evidence-client && just fixtures-check` matched all 297 parity files
  and all 1,365 qualification cases. The pinned differential corpus replayed
  its recorded decisions with current Python.
- `just _test darkmatter-cli --features test-fixtures` passed all 2,642
  tests with zero slow tests. The new CLI test passed at 3.103 s alone and
  0.142 s in the full suite. The root single-package recipe initially lost its
  package argument with the feature spec; the package-level recipe ran the
  full L1 selection and the exact nextest-filtered check. The macOS linker
  emitted its compact-unwind size warning during the rebuild.
- `md schema validate schemas/ci-evidence.yaml` accepted the actual shipped
  schema. `python3 -m unittest test_schema.SchemaChangelogVersionTests`
  passed all three checks from `scripts/ci`.
- `just _lint darkmatter-cli` passed.
- The required working-tree scope command was
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`.
  It selected `claudine`, `claudine-cli`, `darkmatter-cli`, `test-toolkit`,
  `darkmatter`, `repo-deps`, and `simplified-schema` with
  `change_class: package`. The same command at entry selected every name in
  that list except `darkmatter-cli`. Passing only Phase 1 paths selected
  `darkmatter-cli` source, `darkmatter`'s narrowed document tests, and
  `test-toolkit`'s archive-path lint companion. It also listed
  `claudine-cli` as a reverse dependency, whose imports use CLI approval
  code. The changed test module exports nothing to that consumer. Testing
  stayed on the phase-owned package and exact artifact and archive seams.
- The bootstrap and retirement catalog describes the recorded inventory.
  This phase uses no live Cloudflare access, forge mutation, runtime
  activation or cross-OS rig. Integrated acceptance and production rollout
  have their own evidence gates.
- The narrowed Darkmatter library gate passed the two scope-selected
  Markdown schema checks, the shipped YAML registry test, and the schema
  lowering test. Four passed, zero slow.
- `cd tools/test-toolkit && BISCUIT_ARCHIVE_GUARD_PLAN=/tmp/rb-r2-phase1-owned-plan.json just archive-path-guard`
  passed both tests. The scoped scan checked the one changed Rust file and
  found zero violations. The full allowlist maintenance check also passed.
- `just check-tier-coverage evidence-client darkmatter` listed both areas
  and reported zero stranded tests.


### Previous implementation attempt

```json
{"outcome":"advance verified","phase_attempt":{"phase":1,"id":"f2484fd5-6639-484e-a735-58cf20c3dad3"},"phase_result":{"phase":1,"id":"f2484fd5-6639-484e-a735-58cf20c3dad3","status":"complete","checks":[{"command":"git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py","outcome":"passed","evidence":"change_class package; whole-worktree and Phase 1-only selections recorded below."},{"command":"cd evidence-client && just test","outcome":"passed","evidence":"492 passed, one opt-in live R2 test skipped, zero slow."},{"command":"cd evidence-client && just lint","outcome":"passed","evidence":"Both client crates passed Clippy."},{"command":"cd evidence-client && just fixtures-check","outcome":"passed","evidence":"297 parity files, 1,365 qualification cases, and differential Python replay match."},{"command":"git diff --exit-code HEAD -- evidence-client/tests/fixtures tools/evidence-store/tests/fixtures/hosted-cell","outcome":"passed","evidence":"Eight verified fixture tree pins and historical fixture bytes match the starting tree."},{"command":"BISCUIT_TEST_NARROW='test(=schema_validate_yaml::the_ci_evidence_schema_validates_and_locates_a_malformed_type)' just _test darkmatter-cli --features test-fixtures","outcome":"passed","evidence":"The shipped schema passed and the malformed revision declaration raised a located exit-1 error in 3.103 seconds."},{"command":"just _test darkmatter-cli --features test-fixtures","outcome":"passed","evidence":"2,642 passed, zero skipped, zero slow."},{"command":"just _lint darkmatter-cli","outcome":"passed","evidence":"Clippy passed for the changed CLI test package."},{"command":"BISCUIT_TEST_NARROW='test(shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively) | test(shipped_schema_corpus::shipped_markdown_named_type_references_resolve) | test(shipped_schema_corpus::every_kinded_schema_artifact_passes_its_definition_through_the_registry) | test(shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower)' just _test darkmatter --features effects-instrumentation,work-counters","outcome":"passed","evidence":"Four artifact consumers passed, zero slow."},{"command":"cd tools/test-toolkit && BISCUIT_ARCHIVE_GUARD_PLAN=/tmp/rb-r2-phase1-owned-plan.json just archive-path-guard","outcome":"passed","evidence":"Both tests passed; one changed source path scanned, zero violations."},{"command":"just check-tier-coverage evidence-client darkmatter","outcome":"passed","evidence":"Both areas listed, zero stranded tests."},{"command":"cd scripts/ci && python3 -m unittest test_schema.SchemaChangelogVersionTests","outcome":"passed","evidence":"Three changelog and compatibility tests passed."},{"command":"md schema validate schemas/ci-evidence.yaml","outcome":"passed","evidence":"The shipped kinded schema passed its built-in definition."},{"command":"for doc in plan implementation-log; do md get \"features/2026-11-13-r2-evidence/$doc.md\" source_files_during_phase_1 docs_updated_during_phase_1 docs_created_during_phase_1 skills_files_updated_during_phase_1 packages; done","outcome":"passed","evidence":"Darkmatter parsed every edited key and returned the same live attempt phase and UUID."}]}}
```


### Phase 2 attempt 389df650-7da4-4279-81eb-0b97d37c8ef3

## Phase 2

### Test mapping before implementation

- Authority (L1/F2 injected main plus native disk): select each allowed
  state, bind reads to canonical main despite a different candidate commit,
  refuse malformed live states even with a cache, and round-trip two live
  writes through the same cache before simulating disconnection. The shipped
  initial document is one of the inputs. Missing and denied live reads and
  hosted outages must pause.
- Configuration (L1/F1): hosted empty secrets provide no capability. A partial
  populated family names the missing field, and writers refuse absent writer
  capability.
- Inbox (L1/F2 Git objects and scripted transport): canonical manifest identity,
  exact parent and tree, member and projection bounds, attachment bindings,
  and ambiguous create reconciliation. Include rejected payloads and preserve
  original private bytes.
- Provenance (L1/F2 injected forge and loopback HTTP): paged activity, eligible
  and revoked actors, missing permission, ambiguous or recreated lifetimes,
  ref movement, and cumulative discovery limits.
- Durable storage (L1/F2 scripted store and loopback S3): old and new pointer
  envelopes, independent revision identity, bounded append and lost response,
  exact ETags, compaction to earlier bytes, two completed sweeps, and
  preservation of live citations during concurrent writes.

### Independent revision identity

The focused append, retention, pointer, key, document, promotion, transport,
robustness, and migration-replay run passed 171 tests, with a longest runtime
of 0.693 seconds. `/tmp/rb-r2-p2-revisions-nextest.log` preserves the result.
New cases cover independent attempt key and digest round-trips, exact S3
index ETags, attempt expiry, read-only replay of historical revisions,
cross-cell key refusal, compaction back to earlier bytes, the immediate
index recheck, historical sweep compatibility, live legacy and promotion
citations, and repeated keys across listing pages. Existing append and
retention tests cover lost responses, partial sweeps, and post-CAS blob repair.

### Public inbox and attribution

- `cargo nextest run -p evidence-client -E 'test(inbox) | test(public_proof)'`
  passed 10 tests before integration. The longest took 0.405 seconds. This
  exercised canonical manifest round trips, projection of frozen nextest
  proof, exact Git parents, traversal refusal, report/count bindings,
  pending bundle validation, lost create response, and the bare-remote lease.
- `cargo nextest run -p evidence-client -p evidence-client-cli -E 'test(provenance) | test(inbox_activity)'`
  passed 14 tests before the GitHub adapter was moved into the shared
  library. The longest took 0.024 seconds. The test log is
  `/tmp/rb-r2-phase2-provenance-tests.log`. The fake forge and loopback HTTP
  fixtures covered current admin, revoked and unknown roles, paginated
  activity, restricted rule facts, shifted and recreated refs, and verified
  ingestion receipt replay. The shipped evidence schema validated.

### Canonical main authority

The committed signal is initially notes. The shared resolver checks the
repository ID, requests the exact main ref, and verifies the pinned file
and its Git blob identity. It caches only validated readings and only a
local disconnection can use that cache. Bucket reader and protected writer
capabilities are independent.

The targeted nextest run passed 75 tests for authority, inbox, provenance,
migration, producers and maintenance. The later isolated run passed the
shipped-authority HTTP fixture and the cross-source failure ordering
regression. Authority coverage includes candidate-versus-main binding,
full commit IDs, live malformed and missing data, empty hosted secrets,
missing writer capability, offline with and without cache, and repeated
native cache round trips. See `/tmp/rb-phase2-focused.log` and
`/tmp/rb-phase2-new-targeted.log`.
### Cross-source qualification and producer wiring

- L1/F2 in-process qualification proves ordering through the decision API.
  `inbox_pass_cannot_hide_a_newer_durable_failure_and_pending_failures_stay_visible`
  checks the newest unresolved failure in both source directions.
  `inbox_pass_waits_for_the_source_push_and_a_readable_durable_lane`
  proves source reachability and distinguishes verified absence from an
  unreadable lane. `acknowledged_inbox_race_uses_the_durable_revision_and_keeps_narrowed_reuse_scoped`
  proves the disposition and locators remain sufficient across acknowledgment,
  including an exact narrowed selection.
- L1/F2 real bare Git and scripted forge fixtures prove Git ref and storage
  boundaries. `inbox_pending_replay_uses_exact_staged_bytes_and_refuses_replaced_members`
  exercises retry with exactly the same staged bytes and used-ref replay
  after removal. `inbox_activity_uses_ref_filtered_cursor_reads_and_exact_permission`
  exercises the typed GitHub HTTP request and response; companion tests
  reject invalid response fields and a continuation that changes the
  bound request. The provenance fixtures count refs and bytes across
  discovery rounds.
- L1/F2 the normal pre-push entry point proves the gate result and that one
  test run stages original private reports and publishes public proof over
  Git. `inbox_publication_keeps_private_reports_and_never_writes_to_the_bucket`
  checks the pushed ref, private pending bytes, and store calls.
  `r2_publication_failures_are_advisory_and_keep_the_reports::case_1_inbox_transport_failure`
  proves a failed publication preserves the successful gate and the reports.
  The two `paused_accepts_nothing_and_retains_a_bundle_without_uploading_it`
  cases preserve both passing and failing ordinary gate results. All 13
  pre-push tests passed in the first package run.
- L1/F2 the shipped `.github/ci/evidence-authority.json` is loaded through
  the normal GitHub HTTP path in
  `authority_http_pins_the_shipped_document_to_the_exact_main_commit`.
  The field and loader mutations in the authority, inbox, public-proof,
  GitHub response, revision document and sweep fixtures keep an unedited
  positive control. Invalid shapes produce located errors and cannot
  authorize publication. Defined exceptions include empty credential
  environment variables, which provide no capability, and optional
  fields whose absence is part of their wire contract.

### macOS gates and existing test corrections

- `NEXTEST_TEST_THREADS=2 just test repo-deps` passed 937 tests, with one
  opt-in case skipped and zero tests at or above five seconds. The final
  pre-push tests ran in that gate. `just _lint repo-deps` passed. The root
  recipe owns this tooling package; it is also the Rust consumer of the
  evidence-client library added by this implementation.
- The first repo-deps run had one deterministic fixture failure and four
  slow tests, at load 24.71 on ten cores. The capability fixture now
  resolves a closing feature in either its active or completed directory.
  `the_shipped_capability_table_names_what_closes_its_l2_gaps` passed in
  isolation in 0.010 s. The two feature-attribution cases took 5.307 and
  5.182 s in that run and 4.868 and 4.909 s alone. They passed unchanged
  in the final package gate. The bare combined Cargo fixture took 9.902 s
  in the package and 8.018 s alone; disabling the ambient compiler
  wrapper for this fixture reduced its isolated test to 0.739 s. The
  three canonical recipe checks now share an archive and run as individual
  L1 tests, each under two seconds in the focused invocation. The separate
  relocation test still hides the producer's target directory.
- `cd scripts/ci && python3 -m unittest test_evidence_client test_ci_local.PlanPreviewEvidenceTests test_cross_check.RigPublicationRunTests test_seed`
  passed 75 tests with the built checkout client selected. The first run
  exposed a seed test that inherited the host's canonical authority.
  The fixture now explicitly selects notes and still verifies that an
  unsupported higher tier leaves the seed incomplete without running a
  rig for already proved L1 cells.
- `just check-tier-coverage evidence-client` listed both client packages
  with zero stranded tests. The three renamed archive checks were
  selected by the root L1 run.
- `cd evidence-client && just fixtures-check` verified 297 parity files,
  1,365 qualification cases, and the differential Python replay.
  `git diff --exit-code HEAD -- evidence-client/tests/fixtures tools/evidence-store/tests/fixtures/hosted-cell`
  verified the fixture bytes. `md schema validate schemas/ci-evidence.yaml`
  accepted the shipped schema. Scope continues to treat the documented
  plan version 8 as planned.
- The requested whole-working-tree scope command returns
  `change_class: package`. Its `packages` are claudine, claudine-cli,
  darkmatter-cli, evidence-client, evidence-client-cli, repo-deps,
  test-toolkit, darkmatter, simplified-schema, and sniff. The checkout
  already contained changes in other areas when this attempt began.
  The gates above cover the two evidence client packages and the
  changed tooling and library consumer, repo-deps.

### Exact added or renamed test entry points

- `evidence-client/cli/tests/l1/cutover.rs`
  - `hosted_empty_secrets_do_not_select_authority`
  - `hosted_partial_secrets_do_not_select_authority`
- `evidence-client/cli/tests/l1/hosted.rs`
  - `ingest_on_an_unconfigured_host_requires_the_writer_credential`
- `evidence-client/cli/tests/l1/maintenance.rs`
  - `each_bucket_command_refuses_without_the_required_capability`
- `evidence-client/cli/tests/l1/producers.rs`
  - `a_hook_publish_without_a_bundle_keeps_authority_unavailable`
  - `inbox_submit_refuses_when_authority_is_unavailable`
- `evidence-client/cli/tests/l1/readers.rs`
  - `verify_with_unavailable_authority_exits_7_and_writes_no_rejections`
- `evidence-client/lib/src/github.rs`
  - `inbox_activity_continuation_cannot_change_the_bound_request`
  - `inbox_activity_token_uses_the_workflow_identity_or_host_precedence`
  - `inbox_activity_typed_fields_reject_wrong_shapes`
  - `inbox_activity_uses_ref_filtered_cursor_reads_and_exact_permission`
- `evidence-client/lib/src/migration/authority/github.rs`
  - `authority_http_pins_the_shipped_document_to_the_exact_main_commit`
- `evidence-client/lib/tests/l1/append.rs`
  - `a_lost_revision_response_reconciles_only_the_current_attempt`
  - `a_retry_after_a_crash_before_indexing_creates_a_new_attempt`
  - `an_expired_revision_is_never_indexed_even_when_its_bytes_match`
  - `an_index_cannot_read_a_valid_attempt_key_for_another_cell`
  - `append_writes_the_attempt_key_and_exact_index_etag_over_s3`
  - `replay_of_an_indexed_historical_revision_does_not_republish_its_key`
- `evidence-client/lib/tests/l1/cutover.rs`
  - `a_pull_request_cannot_select_its_own_authority`
  - `an_abbreviated_ref_never_selects_authority`
  - `authority_document_refuses_invalid_fields_with_locations`
  - `cache_round_trips_and_updates_only_after_valid_live_reads`
  - `empty_hosted_credentials_are_absent_and_cannot_supply_writer_capability`
- `evidence-client/lib/tests/l1/documents.rs`
  - `pointers_round_trip_attempt_keys_with_independent_content_digests`
- `evidence-client/lib/tests/l1/generations.rs`
  - `introduced_documents_advertise_their_current_generations_and_names_are_unique`
- `evidence-client/lib/tests/l1/inbox.rs`
  - `acknowledged_inbox_race_uses_the_durable_revision_and_keeps_narrowed_reuse_scoped`
  - `inbox_manifest_rejects_invalid_shapes_at_their_pointer`
  - `inbox_pass_cannot_hide_a_newer_durable_failure_and_pending_failures_stay_visible`
  - `inbox_pass_waits_for_the_source_push_and_a_readable_durable_lane`
  - `inbox_pending_replay_uses_exact_staged_bytes_and_refuses_replaced_members`
  - `inbox_reconciles_lost_create_and_matching_replay_without_replacement`
  - `inbox_rejects_a_traversal_tree_and_requires_a_single_exact_parent`
  - `inbox_rejects_original_report_or_count_bindings_that_do_not_match_the_projection`
  - `inbox_shipped_proof_round_trips_and_keeps_the_tested_commit_reachable`
  - `public_proof_command_projection_binds_status_to_fixed_invocation_without_retaining_process_data`
  - `public_proof_projects_shipped_nextest_listing_junit_and_completion`
  - `public_proof_rejects_unlisted_cases_and_strips_private_output_without_changing_failures`
- `evidence-client/lib/tests/l1/inbox_git.rs`
  - `inbox_git_creation_is_create_only_and_fetch_leaves_tracking_refs_alone`
- `evidence-client/lib/tests/l1/operator.rs`
  - `an_existing_host_writer_is_reported_as_drift`
- `evidence-client/lib/tests/l1/provenance.rs`
  - `provenance_confirms_the_exact_creation_and_capabilities`
  - `provenance_distinguishes_unavailable_and_conflicting_permissions`
  - `provenance_ingestion_receipt_replays_and_refuses_conflicting_bytes`
  - `provenance_inspects_setup_policy_separately_from_runtime_attribution`
  - `provenance_rechecks_a_ref_after_payload_validation`
  - `provenance_refuses_a_confirmed_revoked_role`
  - `provenance_refuses_to_use_conflicting_creation_facts`
  - `provenance_requires_canonical_repository_and_branch_restrictions`
  - `provenance_shares_retry_round_ref_and_byte_budgets`
  - `provenance_uses_the_latest_lifetime_and_detects_same_commit_recreation`
- `evidence-client/lib/tests/l1/retention.rs`
  - `retention_compaction_writes_a_fresh_key_even_when_the_record_reproduces_earlier_bytes`
  - `retention_holds_the_exact_revision_and_blobs_cited_by_a_promotion`
  - `retention_preserves_a_valid_legacy_receipt_while_pruning_uncited_blobs`
  - `retention_rechecks_the_index_immediately_before_pruning_a_revision`
  - `retention_v1_sweep_is_readable_but_requires_two_fresh_observations`
- `evidence-client/lib/tests/l1/transport.rs`
  - `retention_refuses_a_key_repeated_across_listing_pages`
- `scripts/ci-build-archive-tests.rs`
  - `the_canonical_headless_web_recipe_runs_the_fixture_archive_without_rebuilding_it`
  - `the_canonical_l1_recipe_runs_the_fixture_archive_without_rebuilding_it`
  - `the_canonical_l2_recipe_runs_the_fixture_archive_without_rebuilding_it`
- `scripts/ci-push/tests/bucket.rs`
  - `an_unusable_store_configuration_keeps_r2_authoritative`
  - `inbox_publication_keeps_private_reports_and_never_writes_to_the_bucket`
- `scripts/ci/test_evidence_client.py`
  - `test_without_storage_configuration_it_uses_canonical_main`

Whether or not it was renamed, every Rust test above ran in a declared L1
target. The shell and Python boundary fixtures also ran using the stated
commands. The former CLI forge unit tests moved with the shared GitHub
adapter and ran in the library gate.

The final `cd evidence-client && just test` ran 531 tests on macOS,
with zero slow tests and one live R2 test excluded by the L1 tier.
`cd evidence-client && just lint` passed both client packages.
The local transport case passed in 0.019 s. The two split hosted
credential cases ran separately and both passed in 1.036 s during
the focused run. The first Windows pass identified the closed-port
wait and the two-case accumulation that prompted these fixture changes.

### Native Windows verification

The explicit Windows archive legs passed 483 library, 44 CLI, and 926
repo-deps assertions on the build rig. The library and repo-deps each
excluded one opt-in test. The initial runs surfaced timing failures,
including four client library cases and one CLI case. The library's
transport fixture originally took 6.038 s across three closed-port
connections. A loopback listener now counts each request and drops it
before responding. The split CLI tests retain both original credential
inputs.

On the focused single-worker Windows library rerun, the transport case
took 0.029 s. The three differential cases took 3.332, 3.119 and
2.822 s, down from 5.540, 5.573 and 5.156 s respectively. Native Windows
focused runs pass positional names to the remote recipes because those
recipes reparse filter expressions. Their listing command rejects the
run-only worker flag. The timing checks use the actual focused nextest
result and are never published as CI observations.

The focused Windows CLI rerun passed the two split cases in 2.952 and
2.083 s, clearing the original combined case's 5.119 s result.

The focused repo-deps rerun passed all 35 assertions. Seven cases still
exceeded five seconds. Three exercised the shared offline pre-push proxy.
On the native rig, a TCP connect to loopback port 1 waited about two
seconds, whereas Winsock rejected port 0 immediately. The offline
fixtures now use port 0, including the CLI cases. The Windows skill
records this option for fixtures that need a transport error.

The archive relocation case took 10.361 s in the Windows full suite and
5.467 s alone. Its assertions now run in three L1 cases with a private
build and the producer target hidden in each case.
`scripts/ci-build-archive-tests.rs` declares these additional entry points:

- `relocated_archive_runs_l1_without_a_compiler`
- `relocated_archive_runs_l2_without_a_compiler`
- `relocated_archive_runs_headless_web_without_a_compiler`

On the final macOS tree the full L1 recipe passed 939 repo-deps tests,
replacing the earlier 937-test measurement, and all 531 evidence-client
area tests. Both runs recorded zero slow tests, and all three packages
passed their lints. The two L1 exclusions were the opt-in live R2
conditional-write case and the opt-in real-package archive case. The
three new relocation cases passed the focused macOS run in 3.884,
4.019, and 4.202 seconds.

The final focused Windows repo-deps run passed all nine assertions. The
three pre-push cases cleared the timing limit at 3.104, 2.322, and
3.096 s. The relocated headless-web case cleared it at 4.905 s. Five
timing failures remained on the third attempt, so the spec records
`os_failing: windows` under the allowed Windows exception.

| Test | Full suite, seconds | Serial rerun, seconds | Final focused run, seconds |
| --- | ---: | ---: | ---: |
| `a_consumer_reports_its_extraction_apart_from_its_identity_checks` | 8.636 | 5.321 | 5.159 |
| `relocated_archive_runs_l1_without_a_compiler` | 10.361 (combined) | 5.467 (combined) | 5.891 |
| `relocated_archive_runs_l2_without_a_compiler` | 10.361 (combined) | 5.467 (combined) | 5.085 |
| `a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared` | 8.016 | 5.713 | 6.780 |
| `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations` | 8.232 | 5.922 | 5.992 |

The full and focused Windows logs are at
`/tmp/rb-phase2-windows-repo-deps*.log`. Windows timings remain an
open verification issue. The macOS gates include the corresponding
tests with the final fixture changes.

The final Windows CLI archive run passed 45 tests with no exclusions and
zero tests at or above five seconds. The full and focused client logs
are at `/tmp/rb-phase2-windows-evidence-client*.log`. All rig commands
exited and all three implementation agents returned their results.

All five Phase 2 plan tasks are checked off. The applicable macOS gates
and hermetic fixture checks passed. The spec carries the Windows timing
exception, and the plan and log hold the complete Phase 2 file inventory.


### Previous implementation attempt

```json
{"outcome":"advance verified","phase_attempt":{"phase":2,"id":"389df650-7da4-4279-81eb-0b97d37c8ef3"},"phase_result":{"phase":2,"id":"389df650-7da4-4279-81eb-0b97d37c8ef3","status":"complete","checks":[{"command":"git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py","outcome":"passed","evidence":"change_class package and ten packages in the whole-worktree calculation. Phase 2's three packages ran their gates."},{"command":"cd evidence-client && just test","outcome":"passed","evidence":"531 passed, zero slow. One live R2 case is outside L1."},{"command":"cd evidence-client && just lint","outcome":"passed","evidence":"Both evidence client packages passed Clippy."},{"command":"NEXTEST_TEST_THREADS=2 just test repo-deps","outcome":"passed","evidence":"939 passed, zero slow. One real-package archive case is outside L1."},{"command":"just _lint repo-deps","outcome":"passed","evidence":"Clippy passed for the root tooling package."},{"command":"just check-tier-coverage evidence-client","outcome":"passed","evidence":"One area listed with both packages and zero stranded tests."},{"command":"cd evidence-client && just fixtures-check","outcome":"passed","evidence":"297 parity files, 1,365 qualification cases, and the Python differential replay match."},{"command":"git diff --exit-code HEAD -- evidence-client/tests/fixtures tools/evidence-store/tests/fixtures/hosted-cell","outcome":"passed","evidence":"Frozen fixture bytes match the starting tree."},{"command":"cd scripts/ci && BISCUIT_EVIDENCE_CLIENT=/Volumes/coding/rusty-biscuit/target/debug/evidence-client python3 -m unittest test_evidence_client test_ci_local.PlanPreviewEvidenceTests test_cross_check.RigPublicationRunTests test_seed","outcome":"passed","evidence":"75 tests passed."},{"command":"md schema validate schemas/ci-evidence.yaml","outcome":"passed","evidence":"The shipped kinded schema passed validation."},{"command":"git diff --check","outcome":"passed","evidence":"No whitespace errors."},{"command":"just cross-check evidence-client --os windows","outcome":"passed","evidence":"483 assertions passed, one opt-in case excluded. The four timing cases cleared five seconds in the focused rerun."},{"command":"just cross-check evidence-client-cli --os windows","outcome":"passed","evidence":"The final full Windows run passed 45 tests, zero skipped and zero slow."},{"command":"just cross-check repo-deps --os windows","outcome":"failed","evidence":"926 full-run and nine final-focused assertions passed, but five final individual timings exceeded five seconds; the L1 timing gate failed. os_failing records implementation-phase advancement, not review readiness. Corrected during review on 2026-11-21."},{"command":"md get features/2026-11-13-r2-evidence/spec.md os_failing","outcome":"passed","evidence":"Darkmatter parsed the Windows timing exception."},{"command":"md get <plan or implementation log> source_files_during_phase_2 docs_updated_during_phase_2 docs_created_during_phase_2 skills_files_updated_during_phase_2 packages","outcome":"passed","evidence":"The five edited keys parsed in both documents and their values match."},{"command":"md get features/2026-11-13-r2-evidence/implementation-log.md decisions_for_review message_to_agent phase_attempt","outcome":"passed","evidence":"The review decisions, handoff and live phase 2 attempt parsed."}]}}
```


### Phase 3 attempt 0eacfe04-9b5b-4cb7-90de-70eb2c127546

## Phase 3

### Verification design

This attempt implements the release approval boundary. The earlier numbered
section records storage work and is retained as history.

- CLI versions and structured symbol goldens use the existing subprocess
  tests (F2/L1). The temporary-copy rehearsal runs those same tests with the
  version fields changed, the original failing input from the version spike.
- The guard's F2/L1 temporary Git history exercises a valid generated release,
  first changelog, format changes, renamed target dependency, lock graph and
  edited notes. One-input mutations cover Cargo and release config parsing,
  excluded requirements, third-party resolutions, historical notes, and
  unrelated inputs. The CLI asserts exit codes and exact object citations.
- The planner's public JSON and the release path's fake forge cover
  qualification at H, exact A, conservative scope on refusal, immutable
  proposal selection, and tag/Release inventory before and after interruption.
  Distribution tests check that the selected accepted revision reaches the
  downstream proof. Invalid records must fail before publication writes.


### Draft proposals

The draft lifecycle tests pass. A ready base opens a single App draft and
stores a create-only proposal keyed by PR number. Same-base retries preserve
author edits. An obsolete recorded draft closes, a late main advance
prevents opening a draft, and a declined notes request preserves the
deterministic section. Both release-plz patches compiled against the pinned
source. The read-only dry run writes its retained history report outside the
uploaded diagnostics.


### Release guard

The guard CLI passed seven committed-history tests on macOS and native
Windows. The library's lock graph matrix checks source-qualified edges and
malformed or changed lock data, and its changelog range test checks CRLF and
multibyte content. The opt-in temporary copy accepted the Cargo.lock
substitution and passed all six selected assertions after bumping five
packages. The patched release-plz executable also calculated an initial
release in a temporary repository. Its report, retained commit, and
guard verdict agreed on the path and the increment from 0.1.0 to 0.1.1.


### Accepted releases

The trusted planner keeps the admitted commit and original environment
anchors, while recomputing the incremental diff only through H where that
anchor can credit H. The release guard report reads that plan's verdict.
The guard's parsed approval cannot exempt an embedded changelog.

The evidence client verifies the recorded proposal and exact H/A
comparison. Its pins hold the complete revision key, independent digest,
and snapshot. A batch can replace its conditional selection before the
first tag. After a matching tag it recovers the selected attempt at A.
Distribution follows the selected manifest and matches the recorded
GitHub Release. No production forge or bucket writes were used in testing.

### Requirement-to-test mapping

- Version independence uses `cli_shows_version`, `cli_short_version_works`,
  `test_version`, `snapshots::help_output_snapshot`,
  `json_symbols_over_multi_match_the_golden`, and
  `jsonl_symbols_over_multi_match_the_golden`. The opt-in rehearsal bumped
  five packages in a separate copy, updated its lockfile, and ran these six
  assertions there.
- The committed Git CLI cases are
  `generated_release_and_author_notes_bind_exact_trees`,
  `existing_notes_survive_insertion_and_reject_historical_edits`,
  `rejected_release_has_a_located_reason`,
  `modified_external_lock_entry_is_not_a_local_version_substitution`,
  `abbreviated_or_missing_commit_is_an_error`,
  `first_changelog_refuses_an_extra_release_and_ignores_fenced_headings`,
  and `reference_definitions_cannot_change_historical_links`. The public
  library check also runs through committed TOML in the eight
  `workspace_policy` cases and ten `release_policy` cases in
  `release/guard/tests/committed.rs`. Each named row checks the outcome
  and the location through the public check. The library tests `lockfile_preserves_source_qualified_edges_and_other_fields` and
  `changelog_section_offsets_survive_crlf_and_multibyte_notes` cover the
  lockfile graph and changelog byte ranges through their public results.
- The toolkit's `release_path_stages_and_recovers_reviewed_drafts` runs
  `protected_draft_is_idempotent_and_checks_main_after_readiness`,
  `declined_release_notes_preserve_the_deterministic_section`, and
  `release_comparison_requires_the_live_app_and_record`. The notes case
  also refuses a committed JSON credential field with no request and
  preserves the proposed version after a successful response. A separate run of
  the patched, pinned release-plz checked the real update launcher, retained
  history report, and guard verdict in a temporary Git repository.
- Planner regressions are
  `test_anchor_debt_keeps_earlier_changes_to_the_same_manifest_and_preserves_full`,
  `test_selection_mismatch_preserves_the_original_range`, and
  `test_committed_consumer_of_changelog_forces_normal_scope`. The last
  test puts the changelog read in a committed Rust consumer and verifies
  the complete comparison range still reaches the planner.
- The evidence client tests
  `reviewed_release_pins_the_proven_base_and_publishes_the_accepted_commit`,
  `reviewed_release_replaces_unstarted_selection_and_recovers_after_first_tag`,
  and `strict_publication_refuses_unreviewed_or_stale_requests_before_the_executor`
  check the two revisions, guard digest, independent cell revision and
  record digests, exact snapshot bytes, changed selection, missing proposal,
  and final-tip refusal through the public release flow. Existing readiness
  and release-flow cases cover missing environment cells, capability gaps,
  conflicts, unavailable evidence, failed pins, and wrong tags. Distribution's
  `test_the_reviewed_proof_cites_the_guard_and_proven_base` checks the
  proof and rejects malformed approval fields. Existing distribution cases
  exercise mismatched tag and Release identities.
- The normal planner, CLI, and distribution readers exercise the shipped
  schema and fixtures. Their malformed-value assertions cover strict loading,
  duplicate JSON members, accepted data shapes and rejection before forge
  writes. Stored proposals, attempts, and distribution proof are read again
  through the public path across retries.

### Local gates

| Area or suite | Tests passed | Excluded by L1 tier | At or above 5 s |
| --- | ---: | ---: | ---: |
| Release guard and library | 27 | 0 | 0 |
| Evidence client and CLI | 534 | 1 | 0 |
| Queue | 264 | 0 | 0 |
| Unchained AI | 374 | 1 | 0 |
| Sniff | 3,648 | 34 | 0 |
| Tree Hugger | 5,827 | 0 | 0 |
| Repository tooling | 939 | 1 | 0 |
| Test toolkit | 584 | 4 | 0 |
| Distribution (Python) | 500 | 0 | — |
| Planner and schema, focused (Python) | 242 | 0 | — |

The corresponding Rust lints passed. Tier coverage reported zero stranded
tests. The distribution and planner companion runs passed their scoped
assertions. The shipped evidence schema validated with Darkmatter, and the
changed workflow and action YAML parsed with Ruby.

An earlier full repository-tooling run hit a compiler-cache process identity
error. Two tests also went above five seconds. Each was rechecked on its own
before the serial package run. The two timing cases each initially took over
five seconds alone, and the isolated compile-attribution case timed out on the
loaded host. The final run with two nextest workers and two Cargo build jobs
passed all 939 tests below five seconds, including the compile-attribution
case at 2.276 seconds. Earlier guard, evidence-client, toolkit and distribution
assertion failures were reproduced in scoped cases and corrected before the
passing gates. Stale assertions in the toolkit now exercise the workflow's
current boundary and preserved merge gate.

The affected-scope command returned `change_class=package` and 17 packages
for the whole dirty worktree. Its report includes modifications present
before this attempt. No Phase 3 package gate was exempted. The full area runs
also cover the changed libraries' dependent CLIs, and the repository tooling
run exercises its evidence-client dependency.

The optional full planner and schema sweep exposed tests that read live
canonical authority even though their synthetic histories exercised Git notes.
The first anchor failure also reproduced with the baseline planner. The
inheritance fixture passed all six cases when run with notes authority.
Both fixture helpers now select notes for their own scope calculations,
and the focused 242-test suite passed after that change. The optional full
sweep was stopped during the repository-wide
`RealWorkspaceTestInputTests.test_every_declared_source_input_is_read_by_its_declarer`
scan after eight minutes; it did not produce a full-suite verdict.

### Native Windows checks

The final native release library run passed its two tests. The focused
Native Windows runs passed the two Queue version cases, the Unchained AI
version case, the Sniff help snapshot, all 11 Tree Hugger schema cases, both
Tree Hugger CLI goldens, 25 evidence-client release cases, four evidence CLI
release cases, and two toolkit release workflow cases. The strengthened
exact revision pin also passed in a separate native run. These package
checks use temporary snapshots from the current worktree.

The first guard run passed seven tests with zero slow. The next run passed
all nine assertions, but its combined Cargo member and release policy
matrix tests took 6.204 s and 7.285 s. Each previously created several
Git histories inside one test. Both matrices now use named cases with one
history per test, which also makes a failing input visible in nextest.

The final native guard run used two test workers and passed all 25 tests
with zero slow. Its longest test took 3.291 s, and each matrix case took
less than one second. Both focused native planner-reader cases passed
with zero slow. The rig checks left local pending bundles because live
evidence authority for these runs was paused.


### Previous implementation attempt

```json
{"outcome":"advance verified","phase_attempt":{"phase":3,"id":"0eacfe04-9b5b-4cb7-90de-70eb2c127546"},"phase_result":{"phase":3,"id":"0eacfe04-9b5b-4cb7-90de-70eb2c127546","status":"complete","checks":[{"command":"git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py","outcome":"passed","evidence":"change_class package; 17 packages in the whole-worktree result, including edits present at phase start."},{"command":"just check-tier-coverage release evidence-client queue unchained-ai sniff tree-hugger scripts tools/test-toolkit","outcome":"passed","evidence":"Each changed area was checked; zero tests behind a stubbed tier."},{"command":"just -f release/justfile test-version-bumps","outcome":"passed","evidence":"Clean temporary-copy rehearsal ran six passing assertions after five manifest and lockfile bumps."},{"command":"python3 scripts/ci/release_path.py update --draft-report (pinned release-plz 0.4.3 fixture)","outcome":"passed","evidence":"The built patch reported the retained commit and a first release from 0.1.0 to 0.1.1. The committed guard agreed."},{"command":"cd scripts/ci && python3 -m unittest test_affected_scope.InheritedCoverageEvidenceTests test_affected_scope.CoverageAnchorTests test_affected_scope.ReleaseComparisonTests test_affected_scope.ReleasePlanTests test_schema","outcome":"passed","evidence":"242 passed, including both notes-backed anchor fixtures and the release scope cases."},{"command":"just distribution-test","outcome":"passed","evidence":"500 distribution assertions passed."},{"command":"cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts -E 'test(=release_path_stages_and_recovers_reviewed_drafts)'","outcome":"passed","evidence":"One focused group passed after adding safe and rejected provider input cases."},{"command":"cargo nextest run --locked -p evidence-client --test l1 -E 'test(=release::reviewed_release_pins_the_proven_base_and_publishes_the_accepted_commit)'","outcome":"passed","evidence":"The reviewed-release case bound four full version 2 revision keys and independent digests to snapshot bytes."},{"command":"md schema validate schemas/ci-evidence.yaml","outcome":"passed","evidence":"The shipped kinded schema passed validation."},{"command":"ruby -ryaml -e 'ARGV.each { |path| YAML.parse_file(path) or abort(path) }' <changed workflow and action files>","outcome":"passed","evidence":"All five changed GitHub workflows and the setup action parsed."},{"command":"md get <plan and implementation log> source_files_during_phase_3 docs_updated_during_phase_3 docs_created_during_phase_3 skills_files_updated_during_phase_3 packages","outcome":"passed","evidence":"Both files parsed, and all five values agreed."},{"command":"md get features/2026-11-13-r2-evidence/implementation-log.md decisions_for_review message_to_agent phase_attempt","outcome":"passed","evidence":"Review decisions, handoff, and current attempt parsed."},{"command":"git diff --check","outcome":"passed","evidence":"The worktree diff passed whitespace checks."},{"command":"cd release && just test","outcome":"passed","evidence":"27 passed, zero excluded and zero slow"},{"command":"cd release && just lint","outcome":"passed","evidence":"Clippy passed for release and release-guard."},{"command":"cd evidence-client && just test","outcome":"passed","evidence":"534 passed, one live R2 case outside L1 and zero slow"},{"command":"cd evidence-client && just lint","outcome":"passed","evidence":"Clippy passed for evidence-client and evidence-client-cli."},{"command":"cd queue && just test","outcome":"passed","evidence":"264 passed, zero excluded and zero slow"},{"command":"cd queue && just lint","outcome":"passed","evidence":"Clippy passed for Queue."},{"command":"cd unchained-ai && just test","outcome":"passed","evidence":"374 passed, one tier exclusion and zero slow"},{"command":"cd unchained-ai && just lint","outcome":"passed","evidence":"Clippy passed for Unchained AI."},{"command":"cd sniff && just test","outcome":"passed","evidence":"3,648 passed, 34 tier exclusions and zero slow"},{"command":"cd sniff && just lint","outcome":"passed","evidence":"Clippy passed for Sniff."},{"command":"cd tree-hugger && just test","outcome":"passed","evidence":"5,827 passed, zero excluded and zero slow"},{"command":"cd tree-hugger && just lint","outcome":"passed","evidence":"Clippy passed for Tree Hugger."},{"command":"NEXTEST_TEST_THREADS=2 CARGO_BUILD_JOBS=2 just test repo-deps","outcome":"passed","evidence":"939 passed, one real-tier exclusion and zero slow"},{"command":"just _lint repo-deps","outcome":"passed","evidence":"Clippy passed."},{"command":"NEXTEST_TEST_THREADS=2 CARGO_BUILD_JOBS=2 just test test-toolkit","outcome":"passed","evidence":"584 passed, four tier exclusions and zero slow"},{"command":"just _lint test-toolkit","outcome":"passed","evidence":"Clippy passed."},{"command":"just cross-check release --os windows","outcome":"passed","evidence":"2 release-library assertions passed with zero slow."},{"command":"just cross-check queue-cli --os windows cli_shows_version cli_short_version_works","outcome":"passed","evidence":"Both native version cases passed with zero slow."},{"command":"just cross-check unchained-ai-cli --os windows test_version","outcome":"passed","evidence":"The native version assertion passed with zero slow."},{"command":"just cross-check sniff-detection-cli --os windows snapshots::help_output_snapshot","outcome":"passed","evidence":"The native help snapshot passed with zero slow."},{"command":"just cross-check tree-hugger --os windows schema_v2","outcome":"passed","evidence":"11 native schema cases passed with zero slow."},{"command":"just cross-check tree-hugger-cli --os windows golden::json_symbols_over_multi_match_the_golden golden::jsonl_symbols_over_multi_match_the_golden","outcome":"passed","evidence":"Both native goldens passed with zero slow."},{"command":"just cross-check evidence-client --os windows release::","outcome":"passed","evidence":"25 native release cases passed with zero slow."},{"command":"just cross-check evidence-client --os windows reviewed_release_pins_the_proven_base_and_publishes_the_accepted_commit","outcome":"passed","evidence":"The exact version 2 revision pin assertion passed in 0.027 seconds."},{"command":"just cross-check evidence-client-cli --os windows release::","outcome":"passed","evidence":"Four native CLI release cases passed with zero slow."},{"command":"just cross-check repo-deps --os windows the_published_scope_receipt_binds_this_plan_generation every_build_record_the_shipped_planner_writes_round_trips_through_this_reader","outcome":"passed","evidence":"Two native planner-consumer tests passed with zero slow."},{"command":"just cross-check test-toolkit --os windows release_path_stages_and_recovers_reviewed_drafts the_release_workflow_token_only_reads","outcome":"passed","evidence":"Two native release workflow checks passed with zero slow."},{"command":"just cross-check release-guard --os windows --test-threads 2","outcome":"passed","evidence":"25 native assertions passed with zero slow; the longest took 3.291 seconds."}]}}
```


### Phase 4 attempt 4f643858-4686-47d6-bbab-5f7e9c3cdc48

## Phase 4

The starting worktree contains prior implementation and unrelated changes. Phase
4 extends those files in place and uses the live attempt record above.

### Verification design

- CI admission, dispatch selection, trust and permission boundaries use L1
  contracts against the shipped workflows (F1), with shell execution against
  controlled GitHub responses where the admission or queue branch matters (F2).
- Inbox durability and lifetime disposition use L1 store/forge fault injection
  (F1) and an isolated Git remote to exercise lease behavior (F2).
- Historical recovery uses the existing Actions audit job and run fixtures
  (F1), including incomplete pagination and policy at the historical commit.
- Hosted ingestion and certification use the existing archive and Git-object
  fixtures through the public CLI/library boundaries (F1/F2). Production
  GitHub and R2 capability evidence is part of the later cutover rehearsal.

### Protected inputs and audit recovery

- The inbox drain verifies records and proof bytes before acknowledging an
  exact lifetime. It reports pending age and bytes, leaves unavailable refs
  recoverable, and permits terminal refusal after 14 days on an exact-main
  recovery. Refusal and success receipts survive replay. Git applies the
  exact deletion lease after receipt and lifetime readback.
- Late accepted data can replay the relevant prior merge against the last
  completed promotion plan. The original boundary stays immutable.
- Hosted ingestion records validated run-attempt and environment outcomes
  even when a lost runner or failed build left no report. The audit is
  supplemental to the separate post-merge report producer contract.
- Historical schedule discovery reads committed policy and both audit
  spellings through bounded API pages. It rejects a legacy inference when
  any scheduled environment has a certification. It reports historical
  context without lending coverage to R2.

### Canonical CI integration

- Main pushes and default re-check dispatches share one non-cancelling queue
  and admit current main. Explicit full dispatch keeps its selected revision.
  Native Windows and WSL2 seeding now selects the post-merge event table.
  PR health excludes inbox refs while keeping ordinary branch pushes.
- Before selecting final work, the R2 path validates recent hosted inputs
  on re-check, drains eligible inbox proof, and promotes merged evidence.
  The v8 plan preserves an unresolved verified failure without starting a
  producer for it. The area audit and `ci-gate` still fail on that cell.
- The Release PR guard folds into `ci-gate`. Protected release evaluation
  follows ingestion even when anchor certification failed. The pre-pin
  notes bootstrap still looks up an exact successful CI push at the
  bootstrap SHA and verifies notes at that same revision.
- Historical audits, protected output receipts, and deployment controls were
  exercised with repository fixtures. No live full-scope GitHub run was
  dispatched.

### Requirement-to-test mapping

| Boundary | Targeted coverage |
|---|---|
| Inbox attribution, refusal age, retries, moved refs, and durable reread | Evidence client L1 `refusal_expiry_is_inclusive_and_each_creation_gets_its_own_receipt`, `a_closed_ref_retries_only_after_a_durable_refusal_of_its_last_creation`, `acknowledgment_retains_a_moved_ref_and_a_ref_whose_receipt_cannot_be_read`, `inbox_acknowledgment_waits_for_durable_hook_listing_bytes`, and the pending, narrowed, and unresolved-failure inbox cases |
| Git's exact push/delete lease | L1 `inbox_git_creation_is_create_only_and_fetch_leaves_tracking_refs_alone` against a bare Git remote, also run on native Windows |
| Hosted artifact validation, failed builds, runner loss, and late same-repository inputs | L1 `an_expired_observation_reports_missing_proof_and_preserves_other_outputs`, `audit_receipt_retains_failed_build_and_runner_loss_without_reports`, `a_late_same_repository_import_replays_a_completed_merge_boundary`, plus hosted fork and attempt binding cases |
| Historical and independent current certification | L1 `historical_audits_require_a_nonempty_complete_successful_audit_set`, `historical_schedule_context_requires_its_committed_policy_and_no_certification`, `a_recheck_certifies_a_completed_environment_when_another_build_fails`, `push_recheck_and_historical_schedule_can_certify_coverage` |
| Real v8 planner, audit, and seed selectors | Python `test_main_failure_decision_removes_only_its_producer_and_round_trips`, `test_seeding_uses_post_merge_environment_policy`, and Rust `an_omitted_known_failure_keeps_the_area_audit_red` |
| Queue admission, permissions, PR exclusions, bootstrap, and release ordering | `ci_workflow_contracts` including `ci_recheck_and_full_dispatch_have_distinct_admission`, `pr_health_and_ci_agree_on_which_pull_requests_are_in_scope`, `evidence_ingestion_runs_only_trusted_default_branch_code`, and `post_merge_ingestion_certifies_before_it_releases`. The shipped Bash admission bodies also ran against a fake GitHub response for four event/mode cases and three protected dispatch cases. |

### Completion checks

- `cd evidence-client && just test` passed 544 tests with zero slow tests.
  The live conditional-write case in `real_conditional_writes` is outside L1.
  `just lint` passed for the library and binary.
- `NEXTEST_TEST_THREADS=2 CARGO_BUILD_JOBS=2 just test repo-deps` passed 940
  tests with zero slow tests. Its real archive relocation case
  `slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout`
  is outside L1. `just _lint repo-deps` passed. The earlier four-thread run
  measured `a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations`
  at 5.158 seconds. It was 4.762 seconds alone and below the threshold in
  the final full package run.
- `NEXTEST_TEST_THREADS=2 CARGO_BUILD_JOBS=2 just test test-toolkit` passed
  585 tests with zero slow tests. Its two live kache tests and the ignored
  `slow_fixture_for_nextest_verification` and
  `cargo_nextest_flags_slow_test_in_output` fixtures are outside L1.
  `just _lint test-toolkit` passed.
- Native Windows passed the selected Git lease test, client generation
  compatibility test, known-failure rollup test, and workflow admission
  contract. They ran serially through `just cross-check` on the Windows rig.
- The scoped Python companion run passed 489 tests. It covered planner
  capacity, event selection, anchors, inherited evidence, release planning,
  failure-decision round trips, schema, hosted observations, seeding, the
  client launcher, and runner-loss handling. An extra broad Python run was
  interrupted after about ten minutes in the repository-wide
  `test_every_declared_source_input_is_read_by_its_declarer` scan. The
  interrupt traceback and CPU sample pointed to module scanning in
  `scripts/ci/test_inputs.py`. The two updated schedule expectations from
  that broad run passed individually and in the scoped companion run.
- Tier coverage reported zero stranded tests. The shipped evidence schema,
  release-plan fixture, all eight workflow YAML files and their Bash scripts
  validated. The shipped Bash admission fixture passed seven cases.
- Affected scope returned `change_class = package` with 17 packages from
  the whole dirty worktree, including work already present at phase start.
  The phase's directly changed Rust packages were `evidence-client`,
  `evidence-client-cli`, `repo-deps`, and `test-toolkit`. The schema check
  ran through Darkmatter's shipped `md schema validate` command.


### Previous implementation attempt

```json
{"outcome":"advance verified","phase_attempt":{"phase":4,"id":"4f643858-4686-47d6-bbab-5f7e9c3cdc48"},"phase_result":{"phase":4,"id":"4f643858-4686-47d6-bbab-5f7e9c3cdc48","status":"complete","checks":[{"command":"git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py","outcome":"passed","evidence":"change_class package, 17 whole-worktree packages; no gates exempted"},{"command":"cd evidence-client && just test","outcome":"passed","evidence":"544 passed, one live conditional-write case outside L1, zero slow"},{"command":"cd evidence-client && just lint","outcome":"passed","evidence":"Clippy passed for the library and CLI"},{"command":"NEXTEST_TEST_THREADS=2 CARGO_BUILD_JOBS=2 just test repo-deps","outcome":"passed","evidence":"940 passed, one real archive case outside L1, zero slow"},{"command":"just _lint repo-deps","outcome":"passed","evidence":"Clippy passed"},{"command":"NEXTEST_TEST_THREADS=2 CARGO_BUILD_JOBS=2 just test test-toolkit","outcome":"passed","evidence":"585 passed, four existing excluded cases, zero slow"},{"command":"just _lint test-toolkit","outcome":"passed","evidence":"Clippy passed"},{"command":"just check-tier-coverage evidence-client scripts tools/test-toolkit","outcome":"passed","evidence":"zero stranded tests"},{"command":"cd scripts/ci && python3 -m unittest test_affected_scope.CapacityGuardTests test_affected_scope.EventSchedulingTests test_affected_scope.PostMergeSchedulingTests test_affected_scope.CoverageAnchorTests test_affected_scope.InheritedCoverageEvidenceTests test_affected_scope.InheritedBlockersAuthorityTests test_affected_scope.ReleasePlanTests test_affected_scope.ReleaseComparisonTests test_resolved_plan.ChangeInventoryEndToEndTests.test_main_failure_decision_removes_only_its_producer_and_round_trips test_schema test_reuse_validation test_hosted_observations test_seed test_evidence_client test_runner_loss","outcome":"passed","evidence":"489 passed; log /tmp/r2-phase4-python-companions.log"},{"command":"python3 /tmp/r2-phase4-workflow-fixture.py","outcome":"passed","evidence":"four CI event/mode admission cases and three protected dispatch cases passed through shipped Bash"},{"command":"ruby YAML load and bash -n for eight changed workflows","outcome":"passed","evidence":"all eight workflows and their Bash bodies parsed"},{"command":"md schema validate schemas/ci-evidence.yaml","outcome":"passed","evidence":"shipped kinded schema validated"},{"command":"python3 -I evidence-client/tests/fixtures/release-plan/capture.py --check","outcome":"passed","evidence":"shipped v8 release plan matches the generated fixture"},{"command":"just cross-check evidence-client --os windows inbox_git_creation_is_create_only_and_fetch_leaves_tracking_refs_alone","outcome":"passed","evidence":"one Git exact-lease assertion passed in 1.857 seconds"},{"command":"just cross-check evidence-client-cli --os windows compatibility_prints_the_library_generation_table","outcome":"passed","evidence":"one compatibility assertion passed in 1.244 seconds"},{"command":"just cross-check repo-deps --os windows an_omitted_known_failure_keeps_the_area_audit_red","outcome":"passed","evidence":"one area-audit assertion passed in 0.045 seconds"},{"command":"just cross-check test-toolkit --os windows ci_recheck_and_full_dispatch_have_distinct_admission","outcome":"passed","evidence":"one workflow admission contract passed in 0.015 seconds"},{"command":"md get plan.md and implementation-log.md phase 4 inventories and packages","outcome":"passed","evidence":"all five values parsed and matched; also read phase_attempt, decisions_for_review and message_to_agent"},{"command":"git diff --check","outcome":"passed","evidence":"no whitespace errors"}]}}
```


### Phase 5 attempt 39ebcd53-9a4a-4a23-a4e8-f33a84e3be24

## Phase 5

### Verification map

- Bootstrap pin: the shipped installer and fake release/archive suite cover the five target identities, version and compatibility mismatches, rejected members, and incomplete cache recovery. The generator's command-line round trip rejects missing, truncated, and same-size altered downloads without replacing an existing pin (filesystem F2).
- Protected operations: test the dispatched workflow contract and the coordinator's public CLI with fake GitHub run/job and artifact records. Reject incorrect run identities, stale refs and heads, mismatched lineage, and invalid setup receipts before reaching a write. The single live conditional-write test is reserved for the protected runtime credential (R2 F3).
- Migration: use the Git fixture, conditional store fake and frozen Python/Rust comparison to cover interruption and incremental reconciliation, legacy isolation, failure qualification and export. Exercise the actual authority document across Git ref changes, plus the coordinator's comparison output and refusal on a decision mismatch (Git and storage F2).

### Bootstrap

The 35 installer and generator tests passed. The generator verifies every downloaded archive before replacing its output. The distribution smoke job now captures the binary's compatibility document. The bootstrap runbook separates build, publication, verified installation, and the pin merge. The production pin and live receipts remain outstanding.

### Protected operations

- Added the default-branch-only cutover dispatch. The protected steps check
  the run, exact admitted SHA, resource identities, lineage, and credential
  family before effects. Acceptance checks the inherited setup receipt and
  records the single conditional-write check and capacity projection.
- Author apply verifies the account-owned management token's scoped policy
  and Analytics read before it opens a journal. Monitoring reports actual
  account-wide usage and explicitly unavailable metrics. Retention's sweep
  requires successful dispatch admission and pinned client installation.
- The setup receipt, five asset and platform checks, protected live R2
  conditional-write check, monitoring, retention, and all production cutover
  operation IDs are outstanding. This phase ran only hermetic acceptance.

### Rehearsal

- Git-backed tests walk notes → paused → R2 → paused → notes. The frozen
  Python/Rust suite still has zero unexplained mismatches and keeps the inbox,
  blob availability, and promotion differences in separate fixture files.
- The fresh-runner test reproduced the loss of staging, then resumed the
  interrupted private-bucket migration with the same final evidence and
  unchanged ETags for objects already written. A second regression showed a
  newer pass with missing proof dropping the earlier qualifying pass. The
  corrected import retains both source records and qualifies the earlier pass.
- A moved note ref now refuses a stale inventory without any bucket writes.
  The refreshed inventory performs only the incremental import. The isolated
  export fixture demonstrates that an R2-only failure keeps a cell scheduled
  and survives an export and repeat export without changing source refs.
- Targeted Rust: 82 passed across cutover, migration, differential, and
  operator cases. The opt-in production conditional-write test is outside L1.
- Targeted Python: 10 cutover checks and 35 installer/pin checks passed.
  Distribution companion: 501 passed, including the archived command's
  compatibility success and failure inputs.
- After correcting the bootstrap check, the full toolkit rerun passed all
  585 L1 assertions with zero slow tests. Its four exclusions were the two
  live Kache tests and the two ignored nextest timing fixtures. The client
  gate passed all 548 L1 assertions with zero slow tests, excluding the one
  real R2 check. Client, repo-deps, and toolkit Clippy gates passed.
- The tier audit found zero stranded tests. All five workflows parsed as
  YAML and all 49 Bash steps passed syntax validation before the final
  pre-pin bootstrap guard, which also passed its exact workflow contract.
- Supplemental capture exposed a fixture drift from Phase 4's plan v8.
  The hosted parity generator used the current schema to recapture a
  historical v7 plan and changed the scope and observation IDs. Pinning
  that historical input restored all 297 frozen files byte for byte.
- The optional full legacy regeneration still reports two inherited problems.
  The qualification generator produced 1,365 cases with drift in 2,712
  corpus files. The differential generator rejects its frozen v7 plans at
  the current v8-only plan overlay. Neither generator rewrote the corpus.
  A focused replay of the current Python qualification path with the
  historical-plan reader accepted the original plan and proof bytes and
  matched all ten scenarios. The Rust differential report has 78 classified
  differences, zero stale expectations, and zero unexplained differences.
- Production setup, release assets and the pin, installed macOS/Linux/native
  Windows/WSL2 smoke receipts, and live monitoring, retention, acceptance,
  migration, and rollback receipts are outstanding. The phase used macOS for
  its local gates and synthetic archives for platform selection.
- Scope command `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` reported `change_class: package` and `packages: ["evidence-client", "repo-deps", "test-toolkit", "darkmatter"]`. The root result includes concurrent worktree changes. No owned gates were scope-exempt.

## Phase 6

### Verification map

- Staged source removal crosses the checkout, dependency lock, and workflow boundaries (F2, offline). Apply each actual patch to a disposable copy. Prove the activation copy starts with R2 authority, removed paths have no runtime callers, and the remaining workspace accepts its frozen lock.
- Retirement crosses the Actions admission and Cloudflare API boundaries (F2 with a local fake). Exercise exact IDs, prior absence, changed ownership, shared tokens, nonempty buckets, interrupted retry, and survival of the protected resources. Malformed inventories must fail before mutation. Replay an inventory through the same command interface used by the workflow.
- Scope receipt, audit discovery, and history are Git/filesystem boundaries (F2). Use the shipped Rust CLI and its frozen parity fixtures to check scope replay, coverage results, and local history without the old Python entry points.

### Operator documentation

- The current CI, schema, release, distribution, pre-push, and operations
  guides now link to the R2 paths. Added inbox acknowledgment, sweep/CAS,
  and release H-to-A flows. The cleanup patch preserves the evidence-store
  guide URL and changes it to the production R2 guide after activation.
- `AGENTS.md` points to `CLAUDE.md`; updating the target corrected the
  shared nightly and manual re-check guidance. The evidence-client area
  has no caller skill publication recipe or source to update.
- The migration comparison stays available on the bootstrap tree. The
  staged cleanup preserves explicit Git-note export and the stand-alone
  scope ref. Production credentials and resource mutations are outside
  this implementation rehearsal.

### Scope receipt regression

The staged scope workflow failed its real Git receipt round trip with
`scope-schema: scope receipt carries a version 8 plan, this tool reads 7`.
The planner was emitting its shipped generation. The targeted regression
uses that v8 plan, the real Rust CLI, and the actual workflow scope step.
The CLI tests also check a stale v7 note produces a miss with no output
files. Frozen v7 verification and byte replay remain available in the
library tests.

### Retirement implementation and rehearsal

- The protected workflow checks the exact current main commit, installed
  release pin, protected comparison and recovery runs, and disabled
  demonstration workflow. Apply rechecks main and the exact successful
  inventory attempt and digest before invoking the Rust operator.
- The loopback Cloudflare tests
  `retirement_replays_exact_inventory_and_resumes_after_partial_delete`,
  `retirement_refuses_rebound_worker_before_any_write`, and
  `retirement_preserves_a_token_that_gained_another_bucket_after_inventory`
  cover exact deletions, initially absent and previously deleted resources,
  a nonempty bucket, a failed D1 deletion followed by replay, and survival
  of the production bucket, unrelated D1 database, and shared credentials.
- `retirement_inventory_rejects_invalid_shapes_and_document_boundaries`,
  `retirement_apply_refuses_malformed_inventory_before_network_or_journal`,
  and `retirement_never_uses_the_management_token_as_a_fallback` cover
  the strict document and credential boundaries with no accidental writes.
  The protected dispatch tests exercise the shipped Bash missing-input
  refusal, an incorrect or forked inventory origin, a tampered artifact,
  and main moving between verify and apply.
- Applied `worker-retirement.patch` in an exported checkout. pnpm 10.34.9
  regenerated the lock and accepted the result with
  `install --frozen-lockfile --lockfile-only --ignore-scripts`. The frozen
  Rust parity fixtures compare byte for byte. Two retired Worker test
  blobs had local line-ending variance, so the deletion uses the committed
  bytes. The clean checkout needed no whitespace override.
- Production setup, activation, R2 recovery, and retirement require the
  live receipts in the rollout guide. This session used stand-ins and
  performed no Cloudflare deletion or GitHub variable changes.

### Caller cleanup rehearsal and remaining work

- `notes-cleanup.patch` applies in the exported R2 checkout. Its staged
  Rust hook compiles. The Python import audit found no runtime imports of
  the five removed modules. Scope receipts still use
  `refs/notes/ci-local/scope`. The migration comparison stays on the
  bootstrap tree and the explicit import and export commands still read
  historical environment notes. The whole-run reuse commands and legacy
  WSL2 audit discovery are covered by the Rust reader and replay tests.
- Sixteen isolated preview, seed, and registry checks passed. Four shipped
  scope workflow checks passed after the fixture migration, covering the
  v8 receipt round trip and the accepted, rejected, and crashed verifier
  dispositions. The v7 replay and local history assertions passed in the
  client suite. The workflow falls back to the planner when the scope CLI reports a v7 note.
- The staged tree still fails the toolkit's
  `notes_recheck_certification_requires_the_final_gate_and_is_read_only`
  contract because it looks for the removed `certify-nightly` job. Other
  notes-specific toolkit and pre-push fixtures still encode the prior
  workflow and helper names. The patch remains a review artifact and the
  caller-consolidation checkbox stays open. Update those tests to witness
  the R2 certification and pre-push paths before landing the cleanup.

### Active-tree gates

- Client area `just test` passed 555 L1 tests with zero slow cases. The
  intentionally live conditional-write test was outside L1. Both client
  Clippy gates passed. The focused readers filter passed 29 tests and the
  repo-deps scope receipt bridge passed after the generation correction.
- `just test repo-deps` passed 940 L1 tests with zero slow cases. The
  real archive case was outside L1. `just _lint repo-deps` passed.
- `just test test-toolkit` passed 585 L1 tests with zero slow cases. The
  four exclusions were two live Kache tests and two ignored timing
  fixtures. `just _lint test-toolkit` passed. The scope-selected Darkmatter
  schema corpus passed 11 tests with zero slow cases.
- The 27 focused Python companion assertions passed. Workflow YAML and
  Bash parsing, the tier audit, and whitespace validation passed. Changes
  reuse the existing Git, HTTP, and filesystem transport, and this local
  rehearsal used macOS.
- Scope command `git status --porcelain --untracked-files=all | awk '{print
  $NF}' | xargs python3 scripts/ci/affected_scope.py` reported
  `change_class: package` and packages `evidence-client`,
  `evidence-client-cli`, `repo-deps`, `test-toolkit`, and `darkmatter`.
  The scope calculator narrowed Darkmatter to the Markdown schema inputs.

### Phase 6 completion: caller cleanup patch

This pass finished the open "Consolidate Python callers" task. The staged
`notes-cleanup.patch` had migrated the hook and workflow sources but not
their tests. Applied to a disposable export of the working tree, it failed
18 toolkit workflow contracts, 86 `repo-deps` hook tests (40 library, 46
`ci-push` integration), and seven Python companion modules. The patch was
rebuilt in a rehearsal copy (`/tmp/rb-p6-final`: `base` is the exported
working tree, `cleanup` is the patch, and a top commit switches
`.github/ci/evidence-authority.json` to `r2`). It was regenerated from
`base..cleanup` and applies cleanly to the working tree with
`git apply --check`. Stat: 78 files, 1,574 insertions, 15,740 deletions.

Defects found in the earlier patch and fixed in it:

- `seed.py` printed an undefined `warning` under any non-`r2` authority,
  which made `just ci-seed` crash and left its `paused` branch unreachable.
  `notes` and `paused` now share one "nothing is reused or published"
  warning.
- `Bucket::scope_receipt` opened the checkout directly instead of the
  session's Git objects, so in-process scope recording could not be tested.
  It now resolves commits through the session.
- The hook staged public proof only when the authority was not `notes`, but
  `notes` now stages a bundle like `paused`. The proof is now staged whenever
  the gates get the reviewed plan.
- The hook's private receipt named the host `macos` and used the CI
  environment as its kernel. It now names the host as `evidence-client`'s
  recorder does (`Darwin`, `Darwin <release>`).
- On a scope-receipt hit, CI published the receipt's stored projection, which
  an older planner may have written. The removed Python verifier re-derived it
  from the carried plan. A new planner flag, `affected_scope.py
  --project-scope PLAN`, prints `legacy_scope_document(plan)` without
  selecting. The scope step uses it whenever no evidence overlay re-derived
  the projection, so an empty or stale `scheduled_areas` can no longer drive
  the fan-out.
- The cutover script dropped `import` from its choices but kept the code,
  while its tests still named `compare`. `import` is restored, because it is a
  Rust-only migration reader and the plan keeps those. Only `compare` (which
  imported the deleted modules) and its `import-run-id` input are removed.
- `ci.yml` kept inert whole-run-reuse plumbing: a constant `reuse: "false"`
  output, a reporting step reading the removed `run_id` output, and
  `REUSED` in `permission-scope`. These are removed. The `validation` job is
  now "Admit head and read evidence authority" with a 10-minute timeout, and
  `ci-reporting` has two modes.
- Blank-line residue was left in `SUITE_REGISTRY` and the
  `companion-suites` list, along with an orphan copy of the bootstrap
  workflow under `scripts/ci/fixtures/` that nothing read.
- `just fixtures-check`, `just differential`, and `just differential-check`
  replay the frozen corpora against the deleted Python, so they can only
  fail. They are removed from the patch. `differential-report` stays, since
  it needs only the Rust tests, `classify.py`, and `capture.py --report`. The
  Rust `fixture_corpora`, parity, qualification, and differential suites
  still read every frozen file.
- The post-cutover documentation was swept: CI topics, `.github/ci` READMEs,
  the rust-devops and os skills, `docs/cicd/*`, distribution, and the
  evidence-client docs. Comments and help text in `scripts/ci/*.py`,
  `cross-check.sh`, `_area-ci.yml`, and `distribute-binaries.yml` were also
  updated. Provenance mentions of the ported Python stay, in the past tense.
  The demo workflow's one comment fix was left out, so the retirement patch,
  which deletes that file, still applies on top.

Pre-existing failures in the working tree, fixed here:

- `test_ci_local.WorkflowScopeStepTests` failed 33 of its cases on the
  committed tree. Since the R2 rollout the scope job runs the Release PR
  probe (`set -u` on `$BOT`), passes `--repo "$GITHUB_WORKSPACE"`, and reads
  `RUNNER_TEMP` and `DISPATCH_MODE`. The fixture now drops the three Release
  PR steps by name, since no Release App is configured and they would skip,
  and fails if any of them disappears. It points `GITHUB_WORKSPACE` at the
  real checkout, as the planner's default `--repo` used to, and supplies
  `RUNNER_TEMP` and full-mode `DISPATCH_MODE`.
- `test_resolved_plan.SuiteOwnershipCorpusTests.test_each_tooling_trigger_selects_exactly_its_owner`
  failed because the test-input index attributed `.github/ci/environments.json`
  to an evidence-client test. That test only names the path as a fake Git
  tree entry and reads no repository file. The path is now one library
  constant, `evidence_client::anchors::ENVIRONMENTS_PATH`, which the
  historical reader and the test both use. The planner now gives the file to
  `test-toolkit` alone.
- `cutover::a_pull_request_cannot_select_its_own_authority` and
  `authority_http_pins_the_shipped_document_to_the_exact_main_commit`
  asserted that the committed `.github/ci/evidence-authority.json` says
  `notes`. The authority-only `r2` PR in the runbook changes that file alone,
  so both would fail on that PR. That is how the activated rehearsal found
  them. The cutover test now serves main a `notes` fixture, and still checks
  that main's state wins over the PR's `r2`. The HTTP test still serves the
  shipped bytes and checks that the reading equals that document's own state
  from `CanonicalMain`. Both pass under `notes` and `r2`.

Patch checkpoint: with the authority set to `r2`, the rehearsal tree passes
the gates listed below. `worker-retirement.patch`,
using the committed CRLF bytes of the active tree's copy, applies on top of the
cleanup. With both applied, `tools/evidence-store/` is gone and nothing under
`.github/workflows`, the root `justfile`, `just/`, `pnpm-workspace.yaml`, or
`.gitattributes` names it or `EVIDENCE_STORE_ENDPOINT`. pnpm accepted the lock
with `install --frozen-lockfile --lockfile-only --ignore-scripts`.

### Phase 6 completion: verification

Requirement to test:

| Requirement | Witness |
| --- | --- |
| Five Python modules deleted; no runtime importer | rehearsal Python sweep (19 modules, 1,465 tests) and Rust suites with the patch applied |
| Scope receipts stay on `refs/notes/ci-local/scope` | `test_ci_local.WorkflowScopeStepTests` (receipt hit, rejection, crash), `repo-deps` `ci-push` scope-receipt tests |
| Receipt hit fans out from the carried plan | `test_affected_scope.ProjectScopeCliTests` (3), `test_ci_local` receipt-hit assertions on `--project-scope` |
| `notes` reuses and publishes nothing after cleanup | `test_seed.test_notes_and_paused_reuse_nothing_and_fetch_nothing`, `test_ci_local.test_notes_authority_does_not_preview_reuse_after_cleanup`, `test_affected_scope.InheritedBlockersAuthorityTests`, hook advisory tests |
| Import and export readers kept; `compare` retired | `test_evidence_cutover.test_the_notes_comparison_and_its_import_run_input_are_retired`, evidence-client migration suite |
| R2 certification and reporting contracts | toolkit `ci_workflow_contracts` (246) in the rehearsal |
| Hook receipt host names | `a_receipt_names_its_host_as_the_client_recorder_does`, `parity::a_staged_receipt_names_retained_readable_reports` |
| Authority tests survive activation | the two cutover tests, run in both trees |
| Retirement patch applies after the cleanup | `git apply` in `/tmp/rb-p6-retire` plus the reference sweep and pnpm lock check |

Rehearsal (`/tmp/rb-p6-final`, authority `r2`):

- Python: every `scripts/ci/test_*.py` module except `test_distribution`
  and `test_inputs` passed, including `test_affected_scope` (522 in 930 s),
  `test_ci_local` (113), and `test_resolved_plan` (104).
  `test_distribution` needs the `semver` package, which only
  `just distribution-test` installs. The patch doesn't touch distribution
  code, so it was not run. `test_inputs` reports no tests.
- `just test test-toolkit`: 583 passed. `just test evidence-client-cli`:
  49 passed. `just test evidence-client`: 553 of 555 passed before the
  authority-test fix above. After it, the two tests passed in the rehearsal.
- `just test repo-deps`: 920 of 932 passed. All 12 failures were
  `feature-attribution` fixture builds. Run from the `/tmp` symlink path,
  they report zero divergent configurations. Run from `/private/tmp`, 11
  pass and one exceeds its timeout at a load average near 14. The patch
  touches no feature-attribution file, and the same 22 tests pass in the
  working tree.

Working-tree gates, run serially with no subagent running:

- `cd evidence-client && just test`: 555 passed, one live case outside L1,
  zero slow. `just lint` passed.
- `just test evidence-client-cli`: 49 passed, zero slow.
- `just test repo-deps`: 940 passed, one outside L1. One slow case,
  `feature-attribution a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared`
  at 5.08 s, a real cargo build at a load average near 11. It is within the
  loaded-host allowance and not touched by this phase. `just _lint
  repo-deps` passed.
- `just test test-toolkit`: 585 passed, four outside L1, zero slow.
  `just _lint test-toolkit` passed.
- `python3 -m unittest test_ci_local` (113) and `test_resolved_plan` (104)
  passed.
- `just check-tier-coverage evidence-client scripts tools/test-toolkit`:
  zero stranded.
- `git apply --check features/2026-11-13-r2-evidence/notes-cleanup.patch`
  passed.
- The scope command reported `change_class: package` with packages
  `evidence-client`, `evidence-client-cli`, `repo-deps`, `test-toolkit`,
  `claudine`, `claudine-cli`, and `darkmatter`. The Claudine and Darkmatter
  entries come from the Claudine prompt and fixture edits, which were
  already modified when this session started and are not part of this
  phase.
- No Windows cross-check was run. The changes are test fixtures, a planner
  flag, and workflow Bash. The one Rust behavior change (receipt host
  naming) maps `windows` to `Windows` without a kernel suffix, and its unit
  test covers that branch on every host.
## Phase 7

Phase 7 verifies the integrated implementation and closes the record. No
production resource was touched. Every check below ran against this
checkout, fixture repositories, the loopback S3 and Cloudflare fakes, and
the cross-check rigs.

### Wave 12: integrated acceptance

#### macOS gates (final tree, run serially, no subagents)

| Command | Result |
| --- | --- |
| `just test evidence-client evidence-client-cli repo-deps test-toolkit` | 2,080 passed, 6 outside L1. Two `repo-deps` real-cargo-build tests were over 5 s at load ~15 on 10 cores (see below) |
| `just test release release-cli queue-cli unchained-ai-cli sniff-detection-cli tree-hugger-cli` | 3,935 passed, 1 outside L1, zero slow |
| `cd evidence-client && just test` (after this phase's test edits) | 555 passed, 1 live case outside L1, zero slow |
| `just test-githooks` / `just test-pre-push-hook` | 1 + 335 + 82 passed, zero slow |
| `cd evidence-client && just lint`, `just _lint repo-deps`, `just _lint test-toolkit`, `just _lint release` | all passed |
| `python3 -m unittest test_affected_scope` | 525 passed (915 s) |
| `python3 -m unittest test_evidence_retirement test_evidence_cutover test_ci_local test_resolved_plan` | 4 + 10 + 113 + 104 passed |
| `just distribution-test` | passed (binstall reports `passed`) |
| YAML load of all 22 workflows; `bash -n` of 96 Bash steps in the evidence, release-publication and `ci.yml` workflows | zero errors (actionlint is not installed on this host) |
| `just check-tier-coverage evidence-client scripts tools/test-toolkit release` | zero stranded |
| `git apply --check notes-cleanup.patch` on the working tree | applies (78 files, +1,574 / -15,740) |
| `git apply --check worker-retirement.patch` on the activated rehearsal tree `/private/tmp/rb-p6-final` (cleanup commit + `r2` authority) | applies (476 files, -40,924) |

Slow-test clearance on macOS (loaded host, 10 s allowance; a 5-10 s test is
cleared only by measuring it alone at 5 s or less):

- `repo-deps ci-build archive::tests::a_real_external_dynamic_dependency_is_discovered_and_refused_when_removed`:
  5.005 s and 5.361 s in the package runs, 3.600 s and 3.583 s alone (load 18.8, 14.7).
- `repo-deps feature-attribution tests::a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared`:
  5.141 s and 5.118 s in the package runs, 4.933 s and 4.968 s alone (load 18.8, 14.3).
- `repo-deps feature-attribution tests::a_wrapped_fixture_build_compiles_exactly_the_predicted_configurations`:
  5.102 s in the first package run, then 5.040 s, 4.790 s and 5.151 s alone (load 18.8 to 11.5). It was
  under 5 s in the final package run. It sits at the bar. It is a real cargo build, this feature does not
  touch it, and Phase 6 recorded the same borderline timing.

The `syspolicyd` daemon (Gatekeeper scanning freshly built binaries) was the
largest CPU consumer during the loaded runs; no subagent was running.

#### Cross-OS legs (`just cross-check <pkg> --os <os>`, archive mode)

| Package | Linux | WSL2 | native Windows |
| --- | --- | --- | --- |
| `evidence-client` | 506 passed, zero slow | 506 passed, zero slow | 503 passed; 4 slow after three attempts (below) |
| `evidence-client-cli` | 49 passed, zero slow | 49 passed, zero slow after the fix (was 7 at 10.0 s) | 49 passed, zero slow |
| `repo-deps` (`parity:: push:: process::`) | not run | 403 passed (68 `ci-push` integration), zero slow | not run |
| `evidence-client` `differential::` after the setup change | 12 passed, zero slow | 12 passed, zero slow | in the full run below |

Defect found and fixed (WSL2, 10 s per test). Seven CLI tests took exactly
10.0 s on WSL2: `cutover::hosted_{empty,partial}_secrets_do_not_select_authority`,
`maintenance::each_bucket_command_refuses_without_the_required_capability`,
three `producers::` authority-unavailable cases and
`readers::verify_with_unavailable_authority_exits_7_and_writes_no_rejections`.
They route HTTPS through `http://127.0.0.1:0` so the authority read fails
fast. On `build-wsl` (`networkingMode=mirrored`, `firewall=true`), a SYN
to a closed IPv4 loopback port is dropped, not refused. `curl -x
http://127.0.0.1:0` and `:9` both waited the full 15 s, and `[::1]:9`
refused in 2 ms. The authority reader then waited its 10 s timeout. The
new shared `cli/tests/l1/common.rs::offline_proxy` serves a loopback
listener that accepts and closes each connection, and the four CLI helpers
use it. WSL2 went from 10.3 s to 0.38 s for the package, and the asserted
outcome (`source: unavailable`, exit 7) is unchanged. The same trick in
`scripts/ci-push/integration/evidence_fixture.rs::offline_authority` (also
added by this feature) got the same fix. Its pre-fix WSL2 timing was not
measured; after the fix its 68 integration tests are under 5 s there.
The `os` skill records the fact (`wsl.md`, a symptom row in `SKILL.md`,
and a correction to the Windows note that recommended `127.0.0.1:0`).

Windows slow tests (`os_failing: windows` stays set on the spec; Phase 2 set it):

1. First full run: 17 slow, among them 10 `append::` tests at 5.2-7.4 s and 6 `differential::main_tip_*`
   at 5.6-6.8 s. The `append::` tests take 0.014 s on macOS and 0.72 s alone on Windows. A trivial test in
   the same binary took 0.013 s, so this is not process start. They use only the in-memory store.
2. Second full run on the now-scanned binary: 7 slow. Every `append::` test was under 5 s, which fits
   Defender's first-launch scan of a freshly extracted test binary (the `os` skill's Defender note). The
   six `main_tip` differential tests (5.2-6.4 s) and
   `migration::import_reconciles_every_source_record_and_never_imports_pull_request_commits` (5.35 s)
   remained. Alone, a differential test takes 3.3 s on Windows (1.9 s on macOS, 1.3 s on WSL2) and the
   migration case 2.7 s. A macOS `sample` of one differential test put 1.2 s of 1.87 s in the full
   notes import (`import_notes`). SHA-256 is already optimized for tests, and the hashing is the pending
   store's verify-on-read contract. Next came the per-cell justfile parsing, which `just_gate_inputs`
   already memoizes. The fixture rebuild cost 440 ms on Windows, 280 ms of it for seven `git update-ref`
   spawns.
3. Batched the seven `update-ref` spawns into one `git update-ref --stdin` in `differential.rs::rebuild`.
   Third full run: 4 slow, `differential_main_tip_{claudine,terminal,workspace}` at 5.4-5.7 s and the
   migration import at 5.46 s. All four pass alone well under 5 s. They are over the bar only in the
   parallel package run on `build-win`, where Defender takes about a quarter of the CPU (hosted
   `windows-latest` disables it). The remaining cost is the deliberate full-history import that the
   differential comparison exists to replay. Splitting it further would change what the tests prove.

#### Rollout-sequence rehearsal (fake forge, test Git refs, S3/memory and Cloudflare fakes)

One focused run of the witnesses in rollout order passed 17 of 17 in 1.3 s:

| Rollout step | Witness |
| --- | --- |
| Setup and notes authority: a PR cannot pick its own authority | `cutover::a_pull_request_cannot_select_its_own_authority` |
| Paused inventory and import (dry run, reconciliation, resume, pending bundles kept) | `migration::import_dry_run_plans_the_inventory_and_writes_nothing`, `import_reconciles_every_source_record_and_never_imports_pull_request_commits`, `import_resumes_after_an_interrupted_write_without_repeating_an_effect`, `import_reconciles_local_pending_bundles_without_publishing_them` |
| Activation and rollback follow only committed main | `migration::cutover_and_rollback_follow_only_the_committed_main_ref` |
| Inbox acknowledgment and crash replay | `inbox::inbox_acknowledgment_waits_for_durable_hook_listing_bytes`, `pending::replay_after_a_crash_between_the_store_and_the_acknowledgment` |
| Manual re-check certification | `anchors::a_recheck_certifies_a_completed_environment_when_another_build_fails`, `anchors::push_recheck_and_historical_schedule_can_certify_coverage` |
| Retention and CAS | `retention::two_complete_sweeps_a_day_apart_seal_then_delete_and_blobs_need_two_more` |
| H-to-A release | `release::reviewed_release_pins_the_proven_base_and_publishes_the_accepted_commit`, `release::a_prepared_release_whose_head_went_stale_before_any_tag_is_retained` |
| Rollback export | `migration::export_writes_post_cutover_failures_back_to_notes_in_an_isolated_repository` |
| Exact retirement | `operator::retirement_replays_exact_inventory_and_resumes_after_partial_delete`, `retirement_refuses_rebound_worker_before_any_write`, `retirement_preserves_a_token_that_gained_another_bucket_after_inventory` |

#### Installed CLI, Unicode and permissions

- `cargo install --debug --locked --path evidence-client/cli --root /private/tmp/p7/inst`. The installed
  binary, run outside the checkout, printed `evidence-client 0.1.0` and the `compatibility` generation
  table (exit 0). `export-notes --repo "/private/tmp/p7/répertoire 日本"` refused with
  `invalid input: /private/tmp/p7/répertoire 日本 is not a Git repository` and exit 2. The path survived
  intact.
- Unicode witnesses: `keys::every_byte_outside_the_unreserved_set_is_percent_encoded` (`é` → `%C3%A9`)
  and `qualification::new_a_filter_that_is_not_unicode_still_narrows_and_covers_no_full_tier_cell`.
  Permission witnesses: `pending::a_host_file_readable_by_others_is_refused_and_an_owner_only_one_is_read`
  (0o644, 0o640, 0o604, 0o620) and `operator::an_unprotected_journal_or_secrets_directory_is_refused`.
  The WSL drvfs mode refusal is in `config.rs` and runs on the WSL2 leg.

#### Input robustness matrix audit

- `#[serde(default)]` appears nowhere in `evidence-client/lib/src` or `cli/src`.
- The two `filter_map(.. as_str)` sites (`recording/staged.rs:670`, `qualification/resolve.rs:955`) read
  documents already validated by their contract validators. In `resolve.rs` a dropped backend counts as
  missing and refuses reuse, so the error is conservative.
- `unwrap_or_default()` and `.ok()` sites on JSON reads in `hosted.rs` (envelope, reports, cell, plan
  head) follow `validate_observation`, `validate_completion_record` or `Plan::from_value`. The envelope's
  environment falls back to `""` and then fails the `ENVIRONMENTS` membership check, a located refusal.
  The numeric `.parse().ok()` sites return `None` into callers that refuse.
- No load-bearing fallback on unvalidated input was found. Per-loader shape coverage is the suite
  recorded in Phases 2-6 (`robustness::`, `documents::`, `operator::retirement_inventory_rejects_invalid_shapes_and_document_boundaries`).
- Test-input ownership: Phase 6 moved `.github/ci/environments.json` to `test-toolkit` alone.
  `test_resolved_plan.SuiteOwnershipCorpusTests` (part of the 104 above) passes.

#### Scope

`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
reported `change_class: package` with packages `claudine`, `claudine-cli`, `darkmatter`,
`evidence-client`, `evidence-client-cli`, `repo-deps` and `test-toolkit`. Phase 6 is not yet committed,
so the working tree holds Phases 6 and 7. The Claudine and Darkmatter entries come from prompt and
fixture edits that predate this session. Gates were run, not skipped.

### Wave 13: implementation closure

Each wave's checkpoint, with its scope and results, is in that phase's section of this log (Phases 1-6
above). The Phase 6 checkpoint (both staged patches apply after the transition they serve, the
bootstrap tree supports notes, and the activated rehearsal tree has no environment-note caller or Worker
dependency) was rechecked here. The cleanup patch applies to the working tree, and the retirement patch
applies on top of the cleanup and `r2` commit in `/private/tmp/rb-p6-final`.

Evidence reused versus recorded: nothing was reused. Every result above was recorded in this session,
locally or on the rigs. No CI run was dispatched.

Deliberate differences from the superseded implementation (the earlier Phase 1-9 sections of this log)
are listed in `decisions_for_review` and in each phase's narrative. The structural one: the note-reader
removal and Worker retirement ship as staged patches, not tree changes. That keeps the bootstrap
tree notes-capable until the activation receipt exists.

Review artifacts:

- Staged patches: `features/2026-11-13-r2-evidence/notes-cleanup.patch` (lands after R2 activation and
  recovery) and `features/2026-11-13-r2-evidence/worker-retirement.patch` (applies on top of the
  cleanup). Rehearse them as described in the Phase 6 handoff.
- Diagrams: inbox acknowledgment, retention/CAS and the H-to-A release flow, as Mermaid in
  `docs/cicd/evidence-ingestion.md`, `docs/cicd/evidence-store.md`, `docs/releases.md` and
  `evidence-client/docs/{operations,retention,cutover}.md`.
- Migration comparison report: produced by the protected `operation=compare` run. The fixture
  differential report is `evidence-client/tests/fixtures/differential/report.json`, which the
  differential suite asserts is current.
- Retirement inventory: produced by the protected `evidence-retirement.yml` `operation=inventory` run.
  Its strict shape is `operator::retirement_inventory_rejects_invalid_shapes_and_document_boundaries`.

Protected dispatch inputs, as the workflows declare them:

| Workflow | Inputs |
| --- | --- |
| `distribute-binaries.yml` | `mode` = `verify`, `recover` or `bootstrap`; `tag`, `bundle-run-id`, `package`, `brew`, `binstall` |
| `evidence-client-bootstrap.yml` | `bundle-run-id` (the distribution run) |
| `evidence-monitoring.yml`, `evidence-ingest.yml`, `release-publication.yml` | `expected-main` |
| `evidence-cutover.yml` | `operation` = `acceptance`, `export-rehearsal`, `inventory`, `import`, `compare` or `export`; `expected-main`, `setup-receipt-ref`, `setup-receipt-sha256`, `inventory-run-id`, `import-run-id` (the cleanup patch removes `compare` and `import-run-id`) |
| `evidence-retirement.yml` | `operation` = `inventory` or `apply`; `expected-main`, `inventory-run-id` |

Outstanding production receipts, all author actions after review (plan, "Production rollout after review"):

1. Setup receipt: repository, account and private bucket, the 14-day sealed lifecycle rule,
   environments, ruleset, scoped credentials and three positive identity reads. Bootstrap main SHA.
2. Bootstrap: the `ci.yml` main push with four-environment notes proof, the `distribute-binaries.yml`
   `mode=bootstrap` and `evidence-client-bootstrap.yml` run IDs, the certificate, the
   `evidence-client-cli-v0.1.0` tag, five asset digests, compatibility checks on all four OSes, and the
   pin PR.
3. Post-pin acceptance: the `evidence-monitoring.yml` run and `evidence-cutover.yml`
   `operation=acceptance`, the credential, retention, capacity and conditional-write receipts, one
   protected `EVIDENCE_CLIENT_REAL_R2_REQUIRED=1 just test-real`, and `operation=export-rehearsal`.
4. Paused: inventory, import and compare run IDs with note refs and digests.
5. R2 activation: the replay and manual re-check run, an R2-only unresolved failure, per-environment
   certifications and an independent release-guard check. Then the cleanup patch, then the retirement
   inventory and apply.

None of these exists yet. Rehearsal checkpoints pass, and the implementation is ready for review.
The Windows L1 timing failures recorded here were subsequently cleared by the second repair
cycle and verified in review 3; see the dated review 4 correction below.
Production acceptance stays open until these receipts exist. The feature stays in its active directory.

### Requirement to test (Phase 7 changes)

| Change | Boundary and rung | Test |
| --- | --- | --- |
| CLI offline proxy fails fast on every OS | process to loopback TCP, F2 | the 7 named CLI tests: macOS 49/49, WSL2 49/49 at 0.38 s, Windows 49/49 |
| `ci-push` offline authority fails fast | process to loopback TCP, F2 | `just test-pre-push-hook` (82 integration tests), WSL2 68 integration tests, zero slow |
| Differential rebuild writes refs in one process | Git CLI, F2 | `differential::` 12/12 on macOS, Linux and WSL2; Windows full run 503/503 |

The outcome assertions of these tests did not change. These changes only remove waiting, so no new
assertion was added; the asserted outcomes (exit 7, `source: unavailable`, the report sections) prove
the same branch fires.

### Review correction (2026-11-21)

The Phase 2 machine-readable checkpoint labeled the Windows repo-deps gate
`passed`, and the final closure said implementation checkpoints passed. Those
claims did not account for the required L1 duration gate. The log's own Phase 2
full/individual timing table records five unresolved Windows cases above five
seconds individually; Phase 7 additionally records four evidence-client package
timings above five seconds without the measured-load clearance required by the
review rules. Assertion success and `os_failing: windows` do not clear that gate.
The checkpoint and closure wording above are corrected; the original counts and
timing measurements are preserved. Verification: compared the Phase 2 timing
table and Phase 7 Windows results with the review's explicit slow-test rule;
no new Windows run is claimed. See review-1.md, R1-F3, for the complete inventory.

The review separately ran `cd evidence-client && just test`: 555 assertions
passed, one opt-in live case was outside L1, zero tests reached five seconds,
and nextest execution took 8.886 seconds on macOS. That result does not clear
the recorded Windows timings.

### Review 4 record correction (2026-11-21)

The implementation closure still described the Windows timing gate as failing,
although the later repair had cleared it. That statement described the original
implementation, not the repaired state, and is updated above. Verification:
rechecked the second repair's Finding Ledger in `log.md`, review 3's instance
verification, and `/tmp/r1f3b-win-pkg3.log`, `/tmp/r1f3b-win-alone2.log`, and
`/tmp/r1f3b-winload-pkg3.txt`. The sampled package run has 934 assertion passes;
its over-five-second cases remain below ten seconds and have individual
measurements below five seconds, satisfying the loaded-host rule. The two
split feature tests measure 3.904/4.573 seconds in the package and
2.693/3.070 seconds individually. This corrects the current closure statement;
the original failed measurements and historical correction remain intact.
