---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/anchors/history.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/operator/inventory.rs
- evidence-client/lib/src/run_records/contracts.rs
- evidence-client/lib/src/run_records/fixtures.rs
- evidence-client/lib/src/run_records/mod.rs
- evidence-client/lib/src/run_records/source.rs
- evidence-client/lib/src/run_records/storage.rs
- evidence-client/lib/tests/l1/anchor_history.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/run_record_contracts.rs
- evidence-client/lib/tests/l1/run_record_storage.rs
- evidence-client/cli/tests/l1/hosted.rs
- scripts/ci-build-archive.rs
- scripts/ci-build-archive-tests.rs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/fixtures/run-records/post-merge-record-v2.json
- scripts/ci/fixtures/run-records/replay/ (regenerated example records, bindings, and build-classification.json members)
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- .github/workflows/evidence-ingest.yml
docs_updated_during_phase_1:
- docs/cicd/schema-versions.md
- docs/cicd/evidence-ingestion.md
- .github/ci/schemas/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/operations.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/rust-devops/ci-cd.md
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
decisions_for_review:
- |-
  What "compatible-reuse" means for a build row. The plan names the outcome
  but not its trigger. I decided a build counts as compatible reuse when its
  bound status was uploaded by an earlier attempt's retained producer job
  (the binding's source attempt is earlier than the record's attempt), the
  binding verifies against the same plan digest, and the producer reported a
  built archive. A matching plan digest is taken as proof of the same
  producer, target and profile. Alternative: also accept a consumer's
  verified archive verdict from another producer, or compare the
  target/profile fields explicitly. Redo: the Python `build_rows` rule and
  its tests.
- |-
  Compile diagnostics use Cargo's plain JSON message format, not
  `json-render-diagnostics` as the brief suggested. With the render variant,
  Cargo renders the diagnostics itself and never passes the
  `compiler-message` records through, so a compile failure could not be
  proved from them. The producer copies each rendered diagnostic to stderr
  itself, so the job log still reads like a normal build. Alternative: run a
  second, render-only pass. Redo: `run_build` in `scripts/ci-build-archive.rs`.
- |-
  `evidence-client hosted ingest --source-receipt-out` requires both
  `--run-id` and `--attempt` (the plan only said it excludes `--recent`), so
  the receipt names an exact attempt even when GitHub cannot be read.
  Alternative: resolve the latest attempt from GitHub, which leaves no
  attempt to name when GitHub is unreachable. Redo: the CLI argument rules
  and the workflow call.
- |-
  A record that cannot be accepted leaves the stored set "incomplete", not
  "refused": the record names another run, attempt, mode or head, or has an
  unknown version. The start marker and the admission are kept, and the
  record is marked invalid in the receipt. "Refused" (nothing written) is
  kept for admission problems and for ingestion that cannot start.
  Alternative: refuse the whole attempt and drop the start marker, which
  hides an interrupted attempt from the admitted-commit index. Redo: the
  receipt state rules in `run_records/storage.rs` and their tests.
- |-
  When the record or plan artifact has expired, a replay uses the copy
  already stored in the bucket, so a late replay can still finish a set.
  The spec does not ask for this. Alternative: require the artifact on every
  replay. Redo: the replay fallback in `run_records/storage.rs`.
- |-
  The source receipt proves the scoped mode only from the admission
  (`mode_proof: admission`), by matching the admission against GitHub's facts
  of the attempt that wrote it. The receipt job has no Git history and no
  bucket access, so there is no check against main's history. The
  `job-marker` proof the plan mentions is never produced; such runs are
  reported with mode `unknown`, so they stay unattributed. Alternative: add
  a job-marker artifact to `ci.yml`. Redo: `run_records/source.rs` and a
  `ci.yml` producer.
- |-
  The ingestion `receipt` job runs only for `ci.yml` push or dispatch runs on
  main from this repository, and for dispatches that name a source run. Pull
  request CI runs get no source receipt, to avoid an extra job on every
  pull request; reporting does not use them. With no evidence-client pin (as
  today), the job exits 0 with a notice. A single-attempt manual replay is a
  successful manual dispatch, so the existing release call can follow it,
  unchanged. Redo: the job conditions in `evidence-ingest.yml`.
- |-
  `advance_anchor` now returns `AdvanceReport { outcome, history }` instead
  of `AdvanceOutcome`, so every caller sees a failed history write.
  Interruptions go into the existing `reasons` of the certify outcome, so the
  `outcome.json` schema is unchanged. The run's own certification is written
  before the pointer is read, so it is kept even when the advance ends
  Unchanged or Refused by ancestry. Alternative: keep the old return type and
  add a separate reporting call, which old callers could ignore. Redo: four
  call sites.
- |-
  Qualification projection (Rule 8). The surviving frontier is stored as
  positions in `CellObservations::qualified`, not as observation IDs, so it
  stays unambiguous if one ID appears at two commits. `ObservedCells` also
  embeds the full `VerificationResult` and keeps the read set in
  `result.consulted`, so decisions and observations come from one freshness
  window. Retained (older) index keys are checked at their own commit and
  never against the current plan. Blob versions are returned but not
  rechecked, because blobs are named by their content. Alternatives: an
  identifier frontier, a separate consulted list, checking retained keys
  against a synthetic plan. Redo: `qualification/{resolve,lookup}.rs` and
  `qualified_observations.rs` (small to medium).
- |-
  The JUnit reader uses `quick-xml` 0.38, as the plan says, even though the
  crate already depends on `roxmltree`, which by itself rejects duplicate
  attributes, DTDs and trailing content. Only `testsuite` may sit directly
  under the root, while unknown elements inside a suite or case are allowed.
  A case with both `<failure>` and `<skipped>` takes the first, as
  `ci-rollup` does. Flaky and rerun elements are ignored, so a test that
  passed on retry counts as passed. A zero slow period is accepted.
  Alternatives: roxmltree (one dependency fewer), or refusing mixed
  outcomes. Redo: `failure_reports/junit.rs` (about an hour; the tests stay).
- |-
  `slow-tests` now reports threshold errors with the library's located
  wording (for example `profile.default.slow-timeout: missing`) instead of
  `[profile.default] declares no slow-timeout`. A period that overflows to
  infinity is now an error. Only error paths changed, and no test or caller
  depended on the old text. Alternative: map each error back to the old
  sentences. Redo: the wrapper in `scripts/slow-tests.rs`.
- |-
  Render safety. Mentions, issue references and bare URLs are broken with
  an invisible U+2060 word joiner, because backslash escapes do not
  reliably stop GitHub autolinking; a reader who copies one also copies the
  joiner. Diagnostics go in a code fence longer than any backtick run they
  contain, with `{{`, `$(`, a leading `::` and `<!--` also broken. Inline
  evidence strings are capped at 512 bytes, which the spec does not ask for.
  An excerpt is withheld, and its failure class and source shown instead,
  when it is empty after cleaning or more than half of its printable bytes
  were redacted. Render downgrades a `Green` verdict that its counts do not
  support. Alternatives: entity-encode `@`/`#` instead, no 512-byte cap, a
  different withholding threshold. Redo: `failure_reports/render.rs` and
  the goldens (cheap).
- |-
  The generated spec's frontmatter is `kind: fix`, `name: {os}-failures[-N]`,
  `date`, `status: draft-spec`, and a hard-coded
  `related: [2026-11-06-os-failure-reports]`, with no `$schema` block. Its
  generated note says the spec is written once and that later status goes
  to the comment (Rule 11). Alternative: include the standard `$schema`
  status block. Redo: `fix_spec` and the goldens.
- |-
  Discovery reads sequentially, with a five-minute deadline per round
  (injected through `FailureReportRequest::round_deadline`), two rounds, and
  an ancestry walk capped at 512 commits (`MAX_WALK_COMMITS`). The plan asks
  for up to eight reads in flight; that needs a concurrency dependency the
  crate does not have. Alternative: bounded parallel reads through `futures`
  or tokio tasks. Redo: `failure_reports/discovery.rs` (medium).
- |-
  Reconciliation choices the plan leaves open:
  - With no plan at the tip, retained findings keep their status and the
    verdict is Incomplete.
  - A later passing build resolves a build failure only when it is ordered
    after it: the same run's later attempt, or strict ancestry of the
    admitted heads.
  - A build counts as removed only when no cell of the anchor's
    `required_cells` still consumes it.
  - A narrowed pass resolves a test only when its filter is a union of exact
    `test(=NAME)` terms naming that test; any other filter resolves nothing.
  - The first-observed gap is flagged when the origin is `prior-local`
    (inherited proof, so earlier history is not read).
  - A superseded failure that was never a retained finding produces no
    Resolved entry.
  - A malformed report on a passing observation makes its timings unverified
    work.
  Alternatives: Unverified for retained findings without a tip plan; a full
  filterset evaluator (high cost); resolving builds on any later pass. Redo:
  `failure_reports/reconcile.rs` and its tests (low cost each, except the
  filterset evaluator).
- |-
  `failure-report preview` pins main by reading `refs/remotes/origin/main`
  (then `refs/heads/main`) from the local repository without fetching, and
  reports the ref it used as `pinned_from`. It exits 0 for every verdict,
  including Incomplete, with `complete` and `events` carrying the state. It
  checks the store credential before opening Git, so a missing credential is
  named first. Alternatives: ask the GitHub API or `git ls-remote` for main;
  a nonzero exit for Incomplete. Redo: `cli/src/failure_reports.rs` (low).
- |-
  The Phase 2 checkpoint's two preview artifacts are golden files under
  `evidence-client/lib/tests/fixtures/failure_reports/preview/`, compared by
  tests and regenerated with `EVIDENCE_CLIENT_REGENERATE_PREVIEWS=1`. They
  are kept there rather than in the feature directory, so CI checks them.
  Alternative: copy them into the feature directory for review only. Redo:
  none; copying is optional.
- |-
  Every delivery stage is its own signed state commit (a first publication
  makes 5 state commits, a comment refresh 3, a repeat 0), and a consumed
  resume is saved in its own commit before the replacement is reserved.
  `complete` is never stored: completion is "no pending intent plus a
  delivered record". Alternative: fold `comment-verified` into the completion
  commit and the resume into the reservation (one fewer commit each). Redo:
  `failure_reports/delivery.rs` and the write counts in its tests (small).
- |-
  The proposal stores the spec rendered with the evaluation date and no
  suffix; delivery rewrites only the frontmatter `name:`/`date:` lines for
  the reserved episode. Alternative: re-render the spec at publish time, which
  needs the full evaluation, not just the proposal. Redo: `proposal.rs`
  `episode_spec` and the CLI publish path (moderate).
- |-
  Handoff is recorded per episode (so a new episode starts without it). A
  body edit is detected through a stored body digest; title edits are
  ignored, reading "title and body edits never affect identity" as allowing
  a retitle without handoff. Alternative: treat any title edit as handoff
  too. Redo: one comparison in `delivery.rs` plus a test.
- |-
  The state branch is created lazily on the first save, so a summary-only
  run writes nothing. Trust on the state branch extends back over App-signed,
  single-document commits only, stopping at the bootstrap commit or after
  512 commits. Rebuilding lost state sees only episodes whose report branch
  still exists, so the suppression of a closed episode whose branch was
  deleted is lost with the state document. Alternative: add a "pull requests
  by App author" forge read to rebuild from pull requests alone. Redo: one
  trait method, the transport call, and the rebuild path (medium).
- |-
  A report is "eligible" for a proposal when the evaluation read its
  evidence completely; whether there is anything to act on (`active > 0`) is
  decided by delivery, so a coverage-incomplete report can refresh an open
  episode only if `evaluation.complete` is true. An evaluation whose
  `complete` flag is false publishes nothing, including no comment refresh. History is bounded by truncation
  when written (16 earliest citations, 1 KiB texts, 512 findings, active
  first) and refused only when an oversize document is read back.
  Alternative: refuse oversize history instead of truncating. Redo:
  `FindingRecord::from_finding` (small).
- |-
  Publication requires `main` to still equal the evaluated head, both in
  `check-publication` and before every write. If `main` moved, the run is
  refused (exit 1, a red publish job) and the next ingestion's evaluation
  publishes. Delivery itself also accepts an older proposal on an open
  episode's refresh unless this recheck refuses it. Alternatives: accept a
  proposal whose head is still an ancestor of `main` when nothing newer was
  evaluated (needs a compare call), a dedicated green "stale" exit code, or a
  check inside delivery against the state's recorded evaluated head. Redo:
  `cli/src/failure_reports.rs` live checks, and optionally `refresh()` in
  `delivery.rs` (about an hour).
- |-
  GitHub transport mapping: a 5xx answer to a write is `Uncertain` (GitHub
  can complete the write and still answer 502), so delivery looks the result
  up before retrying; reads are retried once; writes never. `pull_commits`
  reads each commit separately for exact changed paths and refuses a pull
  request with 250 or more commits. The GraphQL error types and 422 phrases
  are matched from documentation and tested only against the loopback fake.
  Alternative: 5xx on a write as `Unavailable` (brief's wording). Redo: one
  line plus a test in `github/report_forge.rs`.
- |-
  The proposal travels as `proposal.json` plus a sibling `proposal.sha256`
  in this run's artifact; `check-publication` and `publish` require the file
  to be canonical and to match. The source receipt's archive digest is not
  rechecked in the CLI (zip CRCs and the strict loader guard it), to avoid
  adding `biscuit-hash` to the CLI crate. Failed attribution or an
  unreadable delivery state withholds the proposal, writes the summary with
  the reason first, and exits 0. Alternatives: embed the digest in the
  proposal; red exit 7 for attribution failure. Redo: CLI only (small).
- |-
  `check-publication` uses a dedicated exit code 3 for "publication is not
  enabled", which the workflow turns into a green read-only result; a
  disabled resume exits 1. The publish job's preview link comes from this
  run's Actions artifact listing (`expires_at`); if that read fails, the
  comment keeps a no-link line. Alternatives: pass `artifact-id` from the
  upload step; check the variable in the workflow script. Redo: workflow
  step and its contract test (small).
- |-
  `evaluate` also receives `OS_FAILURE_REPORTS_BOT_LOGIN`, because it reads
  the delivery state to carry earlier findings forward and can trust a state
  commit only by its App author. Actions are pinned by tag
  (`actions/create-github-app-token@v2`, `checkout@v5`), matching every other
  workflow here, not by SHA; `queue: max` is used on the concurrency group
  (valid per GitHub's docs, unused elsewhere in this repo, and unlinted here
  because `actionlint` is not installed). Alternatives: SHA pins; drop
  `queue: max`. Redo: a few workflow lines and the contract test allowlist.
- |-
  The Wave 7 checkpoint runs at the library's public API (fixture R2 + Git
  objects + the fake forge, through proposal serialize/parse), not by
  spawning the binary: the CLI has no fake R2/GitHub seam. The CLI's event
  and attribution decisions are unit-tested in the CLI crate, and the binary
  is spawned only for wiring. Alternative: wire a loopback GitHub and R2 fake
  through `GITHUB_API_URL` and the R2 endpoint and run the checkpoint through
  the binary (large).
- |-
  Two publishers that are not serialized could post two marked comments,
  because GitHub has no compare-and-swap for comments; delivery then stops
  for that environment until a person deletes one. Only the workflow's single
  concurrency group prevents it. Alternative: add a comment-delete forge call
  and let delivery remove its own duplicate. Redo: trait method, transport,
  delivery branch, test (medium).
- |-
  The plan asks the live preview to show "byte and operation counts", but no
  command reported them. I added a small library wrapper (ReadMeter) that
  counts bucket reads and bytes and refuses every write. `preview` and
  `evaluate` now print the counts, `evaluate` also adds them to the run
  summary, and `check-publication`/`publish` use the wrapper for their
  rechecks. Alternatives: report only the transport's request counters
  (no bytes, and no structural write refusal), or leave the counts out and
  have the operator read Cloudflare's account metrics (shared with every
  other reader). Redo: remove `storage/meter.rs`, its two tests, and the
  `reads` field in the CLI and docs.
- |-
  The runbook's rollout step recommends a ruleset on `ci/report-state`:
  block deletion and force-pushes, require signed commits, restrict updates,
  and let only the report App bypass. The plan said only "install the
  state-branch ruleset". A looser ruleset still works, because the reporter
  trusts only App-signed commits there; a stricter one could stop the App
  from creating the branch on its first run. Redo: the rollout paragraph in
  `docs/cicd/os-failure-reports.md`.
source_files_during_phase_2:
- evidence-client/lib/Cargo.toml
- Cargo.lock
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/failure_reports/mod.rs
- evidence-client/lib/src/failure_reports/model.rs
- evidence-client/lib/src/failure_reports/junit.rs
- evidence-client/lib/src/failure_reports/threshold.rs
- evidence-client/lib/src/failure_reports/render.rs
- evidence-client/lib/src/failure_reports/discovery.rs
- evidence-client/lib/src/failure_reports/reconcile.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/lineage.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/qualified_observations.rs
- evidence-client/lib/tests/l1/failure_report_inputs.rs
- evidence-client/lib/tests/l1/failure_report_render.rs
- evidence-client/lib/tests/l1/failure_reports.rs
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/summary.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/summary.md
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/failure_reports.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/failure_reports.rs
- scripts/slow-tests.rs
- scripts/slow-tests-tests.rs
docs_updated_during_phase_2:
- evidence-client/docs/qualification.md
- evidence-client/docs/cli.md
- evidence-client/docs/overview.md
- evidence-client/docs/dependencies.md
- docs/dependencies.md
docs_created_during_phase_2:
- evidence-client/docs/failure-reports.md
skills_files_updated_during_phase_2: []
completed_phase: 4
source_files_during_phase_3:
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/report_forge.rs
- evidence-client/lib/src/failure_reports/mod.rs
- evidence-client/lib/src/failure_reports/state.rs
- evidence-client/lib/src/failure_reports/proposal.rs
- evidence-client/lib/src/failure_reports/forge.rs
- evidence-client/lib/src/failure_reports/delivery.rs
- evidence-client/lib/src/failure_reports/fake_forge.rs
- evidence-client/lib/src/failure_reports/render.rs
- evidence-client/lib/src/failure_reports/reconcile.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/common/s3_fake.rs
- evidence-client/lib/tests/l1/failure_reports.rs
- evidence-client/lib/tests/l1/failure_report_state.rs
- evidence-client/lib/tests/l1/failure_report_delivery.rs
- evidence-client/lib/tests/l1/failure_report_rehearsal.rs
- evidence-client/lib/tests/l1/report_forge_transport.rs
- evidence-client/cli/src/forge.rs
- evidence-client/cli/src/failure_reports.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/tests/l1/failure_reports.rs
- .github/workflows/os-failure-reports.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- docs/cicd/schema-versions.md
- evidence-client/docs/cli.md
- evidence-client/docs/failure-reports.md
- evidence-client/docs/overview.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
- evidence-client/lib/src/storage.rs
- evidence-client/lib/src/storage/meter.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/cli/src/failure_reports.rs
docs_updated_during_phase_4:
- docs/topics/ci-cd.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- evidence-client/README.md
- evidence-client/docs/overview.md
- evidence-client/docs/cli.md
- evidence-client/docs/storage.md
- evidence-client/docs/qualification.md
- evidence-client/docs/operations.md
- evidence-client/docs/failure-reports.md
docs_created_during_phase_4:
- docs/cicd/os-failure-reports.md
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/rust-devops/ci-cd.md
source_code:
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/anchors/history.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/keys.rs
- evidence-client/lib/src/operator/inventory.rs
- evidence-client/lib/src/run_records/contracts.rs
- evidence-client/lib/src/run_records/fixtures.rs
- evidence-client/lib/src/run_records/mod.rs
- evidence-client/lib/src/run_records/source.rs
- evidence-client/lib/src/run_records/storage.rs
- evidence-client/lib/tests/l1/anchor_history.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/operator.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/run_record_contracts.rs
- evidence-client/lib/tests/l1/run_record_storage.rs
- evidence-client/cli/tests/l1/hosted.rs
- scripts/ci-build-archive.rs
- scripts/ci-build-archive-tests.rs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/fixtures/run-records/post-merge-record-v2.json
- scripts/ci/fixtures/run-records/replay/ (regenerated example records, bindings, and build-classification.json members)
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- .github/workflows/evidence-ingest.yml
- evidence-client/lib/Cargo.toml
- Cargo.lock
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/client.rs
- evidence-client/lib/src/failure_reports/mod.rs
- evidence-client/lib/src/failure_reports/model.rs
- evidence-client/lib/src/failure_reports/junit.rs
- evidence-client/lib/src/failure_reports/threshold.rs
- evidence-client/lib/src/failure_reports/render.rs
- evidence-client/lib/src/failure_reports/discovery.rs
- evidence-client/lib/src/failure_reports/reconcile.rs
- evidence-client/lib/src/git_inputs/mod.rs
- evidence-client/lib/src/git_inputs/gix_backend.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/lineage.rs
- evidence-client/lib/tests/l1/qualified_observations.rs
- evidence-client/lib/tests/l1/failure_report_inputs.rs
- evidence-client/lib/tests/l1/failure_report_render.rs
- evidence-client/lib/tests/l1/failure_reports.rs
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/windows-latest/summary.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/spec.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/comment.md
- evidence-client/lib/tests/fixtures/failure_reports/preview/wsl2-ubuntu/summary.md
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/failure_reports.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/failure_reports.rs
- scripts/slow-tests.rs
- scripts/slow-tests-tests.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/github/report_forge.rs
- evidence-client/lib/src/failure_reports/state.rs
- evidence-client/lib/src/failure_reports/proposal.rs
- evidence-client/lib/src/failure_reports/forge.rs
- evidence-client/lib/src/failure_reports/delivery.rs
- evidence-client/lib/src/failure_reports/fake_forge.rs
- evidence-client/lib/tests/l1/common/s3_fake.rs
- evidence-client/lib/tests/l1/failure_report_state.rs
- evidence-client/lib/tests/l1/failure_report_delivery.rs
- evidence-client/lib/tests/l1/failure_report_rehearsal.rs
- evidence-client/lib/tests/l1/report_forge_transport.rs
- evidence-client/cli/src/forge.rs
- .github/workflows/os-failure-reports.yml
- evidence-client/lib/src/storage.rs
- evidence-client/lib/src/storage/meter.rs
- evidence-client/lib/tests/l1/transport.rs
documentation:
- docs/cicd/schema-versions.md
- docs/cicd/evidence-ingestion.md
- .github/ci/schemas/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-identity.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/operations.md
- evidence-client/docs/retention.md
- evidence-client/docs/storage.md
- evidence-client/docs/qualification.md
- evidence-client/docs/overview.md
- evidence-client/docs/dependencies.md
- docs/dependencies.md
- evidence-client/docs/failure-reports.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- docs/cicd/os-failure-reports.md
phase_result:
  phase: 4
  status: complete
  checks:
  - command: just test (evidence-client)
    outcome: passed
    evidence: '1093 passed, 1 skipped; L1 run recorded: none at or above 5.0s'
  - command: just lint (evidence-client)
    outcome: passed
    evidence: clippy clean for evidence-client and evidence-client-cli
  - command: just check-tier-coverage evidence-client
    outcome: passed
    evidence: Stranded (0)
  - command: cargo nextest run -p test-toolkit --test ci_workflow_contracts; cargo clippy --locked -p test-toolkit --all-targets -- -D warnings
    outcome: passed
    evidence: 293 passed; clippy clean
  - command: cargo nextest run -p repo-deps --bin slow-tests; cargo clippy --locked -p repo-deps --all-targets -- -D warnings
    outcome: passed
    evidence: 18 passed; clippy clean
  - command: python3 scripts/ci/suite_runner.py test_post_merge_report.py / test_build_status.py
    outcome: passed
    evidence: 84 OK; 21 OK
  - command: node --test scripts/ci/artifacts/produce.test.cjs scripts/ci/artifacts/publish.test.cjs
    outcome: passed
    evidence: 23 passed
  - command: python3 scripts/ci/affected_scope.py --resolved-plan (report-only diff and code-fix control)
    outcome: passed
    evidence: 'report-only: documentation, 0 cells; report + code fix: same 7 cells as the code fix alone'
  - command: git diff --check
    outcome: passed
    evidence: clean
implemented: true
---

# Implementation Log for 2026-11-06-os-failure-reports (4 phases)

## Phase 1

### Prerequisites at phase start

- The prerequisite producers named by plan Rule 1 now exist on this branch:
  `ci.yml`'s advisory `post-merge-record` job, `scripts/ci/post_merge_report.py`
  (writer and strict reader of `ci_post_merge_record` v1), the `ci_admission`
  and `ci_artifact_binding` contracts in `evidence-client/lib/src/run_records.rs`,
  and frozen fixtures under `scripts/ci/fixtures/run-records/`. Phase 1 builds
  on them directly rather than on synthetic stand-ins.
- Unavailable live capabilities (checked only at deployment, per Rule 13): the
  R2 authority (`scripts/ci/evidence_client.py authority` reports `notes`
  here), the R2 writer/reader credentials, and a trusted production pin. The
  phase uses the scoped producer/attempt fixtures and the in-memory object
  store, as the plan prescribes.

### Wave 1 — record schemas

- Moved `evidence-client/lib/src/run_records.rs` to `run_records/mod.rs` (contents
  unchanged) and added `run_records/contracts.rs` with the strict documents:
  `PostMergeRecord` (`ci_post_merge_record`, generation 2, reads 1),
  `BuildClassification` (`ci_build_classification` 1), `RunRecordManifest`,
  `RunRecordStart`, `RunRecordReference` (`ci_run_record_manifest`/`_start`/`_ref`
  1), `RunRecordReceipt` (`ci_run_record_receipt` 1) and `IngestionSource`
  (`ci_ingestion_source` 1, `source.json`). All use `Document`/`Fields`
  (`canonical::load_strict` underneath): kind then version, unknown fields
  refused, `null` distinct from absent.
- A version-1 build row has no classification and never proves a build or a
  compile failure (`RecordBuildRow::{proves_build, compile_failure, interrupted}`);
  a v2 row proves a build only with `built`/`compatible-reuse`, an archive
  identity, and a completed `compile` stage.
- Keys added to the crate `Keys` builder (`keys.rs`): `run_member`,
  `run_index_prefix`, `run_index`, `parse_run_index`, `anchor_certification`,
  with `RUN_MEMBERS` and `RUN_INDEX_ENTRIES`. Positive decimal IDs and full
  object IDs only; `parse_run_index` accepts exactly what `run_index` builds.
  The new keys coexist with the existing `rb/runs/<run>/<attempt>/audit/…`.
- Generations registered in `contracts::INTRODUCED`, so `evidence-client
  compatibility` advertises them (Rule 13). The report-proposal format belongs
  to Phase 3 and is not advertised yet.
- Frozen `scripts/ci/fixtures/run-records/post-merge-record-v2.json`, derived
  from the v1 fixture by one edit per build row; the v1 fixture stays frozen.
- In-code builders `run_records/fixtures.rs` behind the existing
  `test-fixtures` feature, shared by the producer, importer and reporter tests.
- Docs: `docs/cicd/schema-versions.md` (summary rows and the attempt-bound
  table) and `.github/ci/schemas/README.md`.
- Tests: `evidence-client/lib/tests/l1/run_record_contracts.rs` (15 tests, all
  passing: both generations round-trip byte for byte, v1 rows prove nothing,
  Linux compile failure attributed to the WSL2 cells it blocked, unknown
  versions refused before any field, duplicate keys/trailing content refused
  once through the strict loader, one edit per shape for every v2 build field,
  plan presence rules, classification invariants, bounded diagnostic text,
  stored-set binding, exact keys, receipt states, ingestion attribution).
  `generations.rs` now asserts the advertised record version equals
  `post_merge_report.py::RECORD_SCHEMA_VERSION`.

### Wave 2 — build stages, stored attempts, anchor history

Three subagents ran in parallel with disjoint file scopes and scoped
verification; the phase gates ran once afterwards.

**Classify build stages.**
- `scripts/ci-build-archive.rs`: `produce_one` now returns a failure that names
  its stage (preflight, setup, compile, archive, manifest) and the stages it
  completed. Every record writes `<artifact>.classification.json`
  (`CLASSIFICATION_SCHEMA_VERSION = 1`).
- A compile-stage failure is `compile-failed` only when Cargo's JSON stream
  carried an error-level `compiler-message`. The first error's code and its
  sanitized rendered text are kept (≤20 lines, ≤4 KiB). Without a structured
  error the failure is `infrastructure`/`build-interrupted`.
- Departure from the brief: `json-render-diagnostics` hides `compiler-message`
  records, so the producer uses plain `--message-format json` /
  `--cargo-message-format json` and copies the diagnostics to stderr itself, so
  the job log reads like a normal build. Nextest's BUILD_FAILED (101) and
  ARCHIVE_CREATION_FAILED (103) were checked against nexte.st.
- The v1 status `stage` is `compile` only for a real compile failure, and
  `produce` for other producer failures.
- `publish.cjs` publishes `build-classification.json` inside the bound status
  artifact. It synthesizes classifications for upload failures and for records
  the owner never reached; the `setFailed` paths are unchanged.
- `post_merge_report.py` writes record v2 (`RECORD_SCHEMA_VERSION = 2`) and
  reads both v1 and v2. The replay fixtures were regenerated; the v2 fixture
  came out byte-identical to the Wave 1 file, and the v1 fixture is untouched.
- `ci.yml` needed no change.

**Store admitted attempts.**
- `run_records/storage.rs` stores one attempt with create-only writes, in this
  order: start marker, admission, record, plan, manifest, reference. The
  reference is written last, only over a finished set.
- Read-back: `list_head` (a complete listing, fails closed) and `read_attempt`,
  which returns `Absent`, `Unfinished`, `Finished` or `Invalid` after checking
  every digest and binding.
- `run_records/source.rs` builds `source.json`.
- `hosted ingest --source-receipt-out FILE` needs `--run-id` and `--attempt`
  and cannot be combined with `--recent`. It writes the receipt even when
  ingestion fails, and adds `run_records` to the structured result.
- New `hosted source-receipt` command, which uses GitHub reads only.
- `evidence-ingest.yml`:
  - `ingest` passes the flag only when the pin advertises
    `ci_run_record_receipt`, and otherwise prints a named notice;
  - it keeps the receipt as an artifact;
  - a new `receipt` job runs with `always()`, outside `evidence-operator`, with
    read-only permissions, and uploads `ci-ingestion-source-<attempt>`;
  - new dispatch inputs `source_run_id`/`source_attempt` replay one exact
    attempt.
- The inventory reports the new key classes.
- A retention test proves a deleting sweep keeps every `rb/runs/` key and every
  plan.

**Preserve anchor history.**
- `anchors/history.rs` writes certifications to the durable history.
  `advance_anchor` now returns `AdvanceReport { outcome, history }`.
- The run's own certification is persisted before the pointer write, and a
  replaced pointer's certification before the `If-Match` replace. A failed
  history write never changes the pointer CAS; it appears in the certify
  outcome's `reasons`.
- The reader is `CoverageCitation::from_plan` + `EvidenceClient::cited_certification`.
  It verifies the digest, `Certification::parse`, the binding, certified
  status, the stored plan's identity and the head's ancestry. It accepts the
  current pointer only when that pointer matches both cited digests.

### Requirement → test mapping

- Schemas, keys, versions: `evidence-client/lib/tests/l1/run_record_contracts.rs` (15) and `generations::the_run_record_generations_are_advertised`.
- Build stages:
  - Rust `archive::tests::{a_structured_compiler_error_is_a_compile_failure_with_its_code_and_text, a_link_failure_is_a_compile_failure_of_the_linker, a_build_exit_without_a_structured_error_is_an_interrupted_build, an_archive_creation_failure_is_an_archive_stage_infrastructure_failure, a_setup_failure_is_classified_before_anything_compiles, failed_and_refused_keys_…}`;
  - Python `test_post_merge_report.py` (84 tests, including compatible reuse from a retained attempt, a stale retained status, an admitted head newer than the trigger, 7 malformed/mismatched classification cases, and v1/v2 reader rules);
  - Node `publish.test.cjs` (upload failure, never-reached record, sanitizer).
- Stored attempts: `run_record_storage::` (17 tests), covering:
  - write order;
  - duplicate and conflicting puts;
  - a lost write response;
  - replay after each of 5 interruption points;
  - a failed run with a plan;
  - a no-plan attempt;
  - a cited plan that is missing;
  - no admission;
  - a foreign repository/attempt/run;
  - unknown versions;
  - two attempts on one head (checkpoint);
  - a Linux compile failure linked to WSL2, readable after the artifacts expire (checkpoint);
  - a partial ingestion repaired by replay (checkpoint);
  - a stored set that does not verify;
  - the source receipt.

  Elsewhere: `retention::a_sweep_that_deletes_keeps_every_run_record_index_entry_certification_and_plan`, `operator::…inventory…`, CLI `hosted::{a_source_receipt_out_is_exact_attempt_only_…, source_receipt_validates_its_inputs_…}`, and `ci_workflow_contracts::evidence_ingestion_stores_run_records_and_publishes_a_source_receipt`.
- Anchor history: `anchor_history::` (15 tests), covering moving pointers, a failed CAS, idempotent writes, conflicting bytes, a store outage on write and on read, an absent or moved pointer, substitution (digest, environment, plan swap or tamper), the legacy current pointer, and ancestry (equal, not an ancestor, unknown).

### Gates (run once after all subagents finished; no subagent running)

- `just lint` (evidence-client): clean.
- `just test` (evidence-client): 880 passed, 1 skipped, none at or above 5.0s.
- Python suites: `test_post_merge_report.py` 84 OK, `test_build_status.py` OK, `test_runner_loss.py` OK.
- Node: `node --test scripts/ci/artifacts/produce.test.cjs scripts/ci/artifacts/publish.test.cjs`: 23 passed.
- `cargo clippy --locked -p repo-deps --all-targets -- -D warnings`: clean.
- `cargo nextest run -p test-toolkit --test ci_workflow_contracts`: 289 passed.
- `cargo nextest run -p repo-deps --features build-tools --bin ci-build -E 'test(archive::) & !test(/(^|::)slow_/)'`: 86 passed, none slow.
- `git diff --check`: clean.
- Cross-OS: `just cross-check repo-deps --os windows`: Nextest reported 1144 passed,
  but the L1 gate remains uncleared because of slow tests. The rig
  reports 21 tests at or above 5 s there. Five are `archive::tests` that drive
  real builds (5.9–8.1 s, including `failed_and_refused_keys_…`, which this
  phase extended); on macOS they run under 5 s. These are Windows-rig timings,
  not the macOS gate; they still count against the review
  speed requirement and need individual clearance or repair.

### Notes

- Not covered by a test: a `manifest-failed` classification (it needs a full
  build or an elaborate fake). The fake-tool producer tests are `#[cfg(unix)]`.
- `judge_inherited` still requires the current pointer to match the citation;
  switching inherited coverage to the history reader is reconciliation work
  for Phase 2.
- An external pipeline process staged and committed this phase's work while it
  ran (commits `7eecfdf8c`, `67a05ebea`, `8c245898a`). No agent of this phase
  ran `git add` or `git commit`.
## Phase 2

### Prerequisites at phase start

- Phase 1's fixture store, run-record readers (`run_records::storage::{list_head, read_attempt}`), source receipts, and the historical-certification reader (`EvidenceClient::cited_certification`) are present; Phase 2 builds on them and on fixture Git objects, as plan Rule 13 prescribes.
- Unavailable live capabilities (deployment-only, unchanged from Phase 1): R2 authority (`scripts/ci/evidence_client.py authority` reports `notes`), the `EVIDENCE_R2_READ_*` credential, a production evidence-client pin. None is needed for this phase's fixture checkpoints.

### Shared model

- Added `evidence-client/lib/src/failure_reports/{mod,model}.rs` first, so the three Wave 3 tasks and Wave 4 agree on one report model: `ReportEnvironment` (`windows-latest`/`wsl2-ubuntu`, slugs `windows`/`wsl2`), `FindingKey` (test: cell + kind + binary + exact test; cell failure; build: producer + package + target + profile + stage) with a persisted `stable()` text, `FindingStatus` (failing, conflicting, slow, resolved, no-longer-applicable, unverified), `EvidenceCitation` (validated IDs, bucket key, digest — never a URL), `Finding`, `UnverifiedWork`, `CoverageVerdict` (green, scope-clear, active, incomplete), `ThresholdState`, `EnvironmentReport`, `RunEvent`.

### Wave 3 (three subagents in parallel, disjoint files, scoped verification)

**Project qualified observations (Rule 8).**
- `Resolution.observations: BTreeMap<CellKey, CellObservations { qualified, frontier }>`: the qualified observations before order reduction, and their survivors.
- `QualifiedObservation` carries cell, environment, ID, origin, outcome, commit, exact-tree versus narrowed filter, source and locator, retry lineage, hosted attempt, execution mode and the recorded cell.
- `qualification::observation_supersedes` exposes the resolver's single ordering rule.
- `EvidenceClient::observe_cells(request, retained)` reads `main/` only, with the inbox off. It returns verified report and listing bytes with their ETags. Retained older index keys are read at their own commit and give no credit.
- The accepted and blocked projections, and the serialized verify output, are unchanged. This is guarded by the existing `parity`/`differential`/`qualification::replay_*` suites and by an `observed.result == evaluate(request)` assertion.
- Docs: `qualification.md`, "The observations behind a decision".

**Validate report inputs (Rule 9).**
- `failure_reports/threshold.rs` was extracted from `scripts/slow-tests.rs`, which now calls it through its existing optional `evidence-client` dependency. It has located errors, both TOML forms, and `is_slow` (`>=`, unrounded).
- `failure_reports/junit.rs` is a strict `quick-xml` Nextest reader:
  - it requires one root;
  - it refuses duplicate identities and attributes, trailing content, a second root, a truncated report and bad nesting;
  - it ignores setup-script suites (`@setup-script:`);
  - an absent or invalid `time` means unknown duration.
- `quick-xml = "0.38"` was added; recorded in both dependency docs.

**Render report text.**
- `failure_reports/render.rs` produces `fix_spec`, `comment_body` (60 KiB cap, versioned marker), `job_summary` and `preview_files`.
- `sanitize_excerpt` strips ANSI/OSC/controls, normalizes line endings, redacts before bounding, and caps at 20 lines and 4 KiB on a UTF-8 boundary.
- `inert` escapes Markdown, HTML, workflow and Darkmatter syntax and breaks mentions.
- Links are built only from validated IDs. Green appears only for proven coverage; a clear scope uses the spec's scoped wording.

### Wave 4 (one subagent, foreground)

- `failure_reports/{discovery,reconcile}.rs` and `EvidenceClient::evaluate_failure_report`, covering Rules 6–10:
  - discovery starts from the tip's by-head prefix;
  - it walks the boundary ancestry with the new `GitObjects::commit_parents` (gix implementation), or pages the sparse index during full recovery;
  - every listing is rechecked, with at most two rounds and an injected per-round deadline;
  - obligations are the union of required and planned cells;
  - inherited proof comes from `cited_certification`, which closes Phase 1's open item: the reporter never trusts the live pointer alone;
  - findings come from frontiers, JUnit, the slow threshold and build rows;
  - retained findings are resolved, removed or left awaiting verification;
  - the verdict is green, scope-clear, active or incomplete.
- CLI `evidence-client failure-report preview [--repo] [--head] [--environment] --out`. It checks authority first and names missing credentials; it is read-only.
- `evidence-client/docs/failure-reports.md` (new), and `cli.md`/`overview.md` rows.
- Checkpoint previews (one Windows, one WSL2) are golden files under `evidence-client/lib/tests/fixtures/failure_reports/preview/{windows-latest,wsl2-ubuntu}/`. After the subagent finished, I moved their `include_str!` literals from module consts into each `#[test]`, so CI's test-input index maps each file to its own test.

### Requirement → test mapping

- Rule 8 projection: `qualified_observations::` (11 tests). Exact-tree versus narrowed, the v8 inherited proof, unordered frontier, explicit retry, expired attachments, index swap, no ancestry, retained key without credit, main-only, hosted attempt.
- Threshold and JUnit inputs: `failure_report_inputs::` (64 tests: one row per shape from one real-shaped fixture), and `repo-deps` `slow-tests` `tests::the_threshold_is_the_one_failure_reports_read`.
- Rendering: `failure_report_render::` (24 tests). Sections, green/scoped/incomplete wording, accepted gap, one diagnostic for failing-and-slow, ANSI/OSC/CRLF, the 20-line and 4 KiB caps on multibyte text, redaction, withholding, inert escaping, validated links only, the 60 KiB comment cap, notes outside the generated markers.
- Reconciliation: `failure_reports::` (34 tests). Every acceptance case in the plan's Wave 4 task and spec Phase 1:
  - test, cell and Linux→WSL2 build failures;
  - the slow boundary, failing-and-slow, conflict, retry;
  - an older notification discovering a later attempt, a lost notification;
  - an unfinished attempt, no tip plan, a listing change, the deadline;
  - expired evidence, a removed test, a threshold change, a malformed config;
  - overlapping plans, a scoped pass, an accepted gap, scope-clear versus green;
  - inherited verified versus moved, interruptions;
  - one control and one invalid case per loader (JUnit, TOML, run record);
  - the two golden previews.
- CLI wiring: `evidence-client-cli` `failure_reports::` (4 tests): bad head, bad environment, paused authority, missing store credential. All four assert that nothing was written.

### Gates (run once after every subagent finished; none running)

- `just lint` (evidence-client): clean.
- `just test` (evidence-client): 1017 passed, 1 skipped; "L1 run recorded: 1017 test(s), none at or above 5.0s".
- `just check-tier-coverage evidence-client`: nothing stranded.
- Dependent package `repo-deps`: `cargo nextest run -p repo-deps --bin slow-tests` 18 passed; `--lib -E 'test(/ci_push/)'` 388 passed (41 skipped); `cargo clippy --locked -p repo-deps --all-targets -- -D warnings` clean.
- `git diff --check`: clean.
- Not affected: `test-toolkit` (unchanged this phase).

### Notes

- One Wave 4 subagent run used `--no-fail-fast` once, locally, against the brief; no gate used it.
- A formatter hook outside this session rewrote some newly written files while the subagents worked; the on-disk state was kept, and lint and test ran on it.
- `claudine/fixes/2026-11-23-opencode-v2-plugin-bridge/spec.md` appeared in the working tree during this phase; it is not this phase's work.
- Cross-OS: `just cross-check evidence-client --os windows`: 944 passed, 1 skipped, none at or above 5.0s on the Windows rig. The tests reached Windows: new Git `commit_parents`, CLI output paths, LF golden files (the repo's `.gitattributes` forces `eol=lf`). The rig tested a pre-patch tree, so no evidence was published.
## Phase 3

### Prerequisites at phase start

- Phase 2's reader (`EvidenceClient::evaluate_failure_report`), read set, and renderers are present; Phase 3 builds on them with a fake installed App and fake GitHub repository, as plan Rule 13 prescribes.
- Unavailable live capabilities (deployment-only): the feature GitHub App (`OS_FAILURE_REPORTS_APP_ID`, `OS_FAILURE_REPORTS_APP_PRIVATE_KEY`, `OS_FAILURE_REPORTS_BOT_LOGIN`), the `ci/report-state` branch and its rulesets, `EVIDENCE_R2_READ_*`, R2 authority (`notes` here), a production pin, and `OS_FAILURE_REPORTS_ENABLED`. None is needed for the fixture checkpoints.

### Work order

- Wave 5a (library delivery core) and Wave 6 (workflow) ran in parallel with disjoint files; Wave 5b (GitHub transport and CLI) followed on the library API; Wave 7 (rehearsal) last.

### Wave 5 — delivery (library core, then transport and CLI)

- `failure_reports/state.rs`: `DeliveryState` (`ci_failure_report_state` v1), one document per environment on `ci/report-state`; episode naming helpers (`ci/os-failures/{os}/{date}[-N]`, `fixes/{date}-{os}-failures[-N]/spec.md`); `FindingRecord` ↔ `RetainedFinding`; canonical bytes round-trip.
- `failure_reports/proposal.rs`: `ReportProposal` (`ci_failure_report_proposal` v1) built from the evaluation; `content_digest`; comment digest ignores the transient artifact link. Both kinds added to `contracts::INTRODUCED`, so `compatibility` advertises them.
- `failure_reports/forge.rs`: `ReportForge` trait and `ForgeError {Conflict, Refused, Uncertain, Unavailable}`.
- `failure_reports/delivery.rs`: `deliver` runs `reserved → spec-verified → draft-verified → comment-verified → complete`, each verified boundary saved by signed state CAS; lost responses are looked up before retry; sticky handoff; suppression and resume; merge ends an episode; two-round cap; `Revalidate::before` called before every outward write. `load_state` reads state without rebuilding.
- `failure_reports/fake_forge.rs` (`test-fixtures`): in-memory Git/PR/comment model with fault injection and mutation counters.
- `lib/src/github/report_forge.rs`: `GitHubReportForge` over REST + GraphQL `createCommitOnBranch`; App token only for ref, spec/state commit and draft; workflow token for every read and the one comment; in-process name/path/size validation; error mapping.
- CLI `failure-report evaluate | check-publication | publish` (exit codes 0 OK, 1 refused/stopped, 2 invalid input, 3 publication disabled, 7 unavailable/authority). `evaluate` writes `proposal.json` + `proposal.sha256` (not for preview), `summary.md`, and the preview files; attribution failures give a summary only.
- `render::artifact_line` is now `pub(crate)` and used directly by the proposal (Wave 5a had worked around it).

### Wave 6 — trusted workflow

- `.github/workflows/os-failure-reports.yml`: `workflow_run` of `Evidence ingestion` (any conclusion) and `workflow_dispatch` (`mode`, `environment`, `head`, `closed_pr`); `permissions: {}`; one `os-failure-reports` concurrency group, never cancelled, `queue: max`; trusted main checkout with no persisted credentials and full history; authority gate; compatibility gates on the pinned client; `evaluate` (read scopes) uploads `os-failure-report-<run_attempt>` for 30 days; `publish` (`pull-requests: write`) downloads that exact artifact, runs `check-publication` (exit 3 = disabled → read-only result; disabled resume fails), then mints the App token and passes it only to `publish`. No operator environment or R2 writer secret.

### Wave 7 — rehearsal

- Checkpoint `failure_report_rehearsal::failure_report_rehearsal_publishes_refreshes_hands_off_and_resolves_both_environments`: both environments from fixture R2 + Git objects through proposal serialize/parse and the fake forge; first publication, comment-only refresh, developer commit and body edit kept with handoff, incomplete evaluation visible and repaired by replay, zero active findings at the end; exactly 2 branch commits, 2 drafts, 2 comments. It runs at the library API, not through the spawned binary (see decisions).
- Defect found and fixed: the fake forge accepted a second open draft for the same head/base; GitHub refuses it (422), which the transport maps to `Conflict`. Fixed in `fake_forge.rs`; proven by `competing_publishers_of_one_environment_converge_on_one_draft_and_comment`.
- Known limit, documented in `failure-reports.md`: GitHub has no compare-and-swap for comments, so two unserialized publishers could post two marked comments; delivery then stops visibly (`a_duplicate_marked_comment_from_an_unserialized_publisher_stops_delivery_visibly`). The single concurrency group prevents it.

### Requirement → test mapping

- State/proposal documents (round trip, loader matrix, load-bearing field shapes, digest stability, artifact-link insensitivity): `failure_report_state::` (8).
- Delivery protocol (first publication, idempotent repeat, comment-only refresh, zero-active refresh, incomplete-only, lost response at each of 10 mutation points × 2 fault kinds, CAS restart and two-round cap, unsigned/foreign commits, foreign branch commit, handoff by commit/ready/body edit, suppression and resume, resume without work, merge then regression, state reconstruction and ambiguity, refused write names its step, revalidation stops the write, ineligible proposal): `failure_report_delivery::` (30, 20 + 10 from Wave 7: competing publishers at 9 interleave points, duplicate comment, stale proposal, refused write at each mutation, lost response during refresh, state lost between draft and comment, unexpected ref content, spoofed marked comments, resume-merge-regression, expired preview link with zero writes).
- Rehearsal: `failure_report_rehearsal::` (2: the checkpoint, and `adversarial_diagnostics_stay_inert_through_the_whole_proposal_path`).
- Transport: `report_forge_transport::` (11) and 3 inline unit tests (`github::report_forge`).
- CLI wiring: `evidence-client-cli` `failure_reports::` (14 spawned: event refusals, dispatch validation, check-publication digest/disabled/resume/mode, publish without App token) and 5 inline attribution tests (every ingestion conclusion, pinned preview, missing/expired/duplicated receipt, spoofed/unscoped receipt incl. full dispatch, replayed older attempt).
- Workflow: `ci_workflow_contracts::os_failure_reports_*` (4).

### Gates (run once after every subagent finished; none running)

- `just lint` (evidence-client): clean.
- `just test` (evidence-client): 1090 passed, 1 skipped; "L1 run recorded: 1090 test(s), none at or above 5.0s". Load average 3.6 at start.
- `just check-tier-coverage evidence-client`: nothing stranded.
- `cargo nextest run -p test-toolkit --test ci_workflow_contracts`: 293 passed; `cargo clippy --locked -p test-toolkit --all-targets -- -D warnings`: clean (test-toolkit has no `lint` recipe).
- Dependent `repo-deps`: `cargo nextest run -p repo-deps --bin slow-tests`: 18 passed (only consumer of the library; nothing it uses changed this phase).
- `git diff --check`: clean.
- Cross-OS check not run: the new code is in-memory state logic and HTTPS transport with no filesystem path handling or OS-specific APIs; CI covers the other environments.
- `actionlint` is not installed on this host; the workflow is checked only by the contract tests.

### Notes

- Skills (`.claude/skills/rust-devops/`) and the operations runbook are Phase 4 Wave 8 work and were not changed here.
- Nothing ran against real GitHub. The GraphQL error types and 422 message phrases are matched from GitHub's documented behavior and tested only against the loopback fake; bootstrap, signing and draft creation need the first live run.
## Phase 4

### Prerequisites at phase start

- Phases 1–3 are committed. Live deployment prerequisites (feature App and its three settings, `ci/report-state` ruleset, `EVIDENCE_R2_READ_*`, R2 authority, a production pin advertising the failure-report kinds, the workflow on `main`, `OS_FAILURE_REPORTS_ENABLED`) remain unavailable; this phase documents them and runs no live operation, as the plan prescribes.

### Wave 8 — documentation

- Code gap found while documenting the rollout: the plan's live preview must show "byte and operation counts", but neither `preview` nor `evaluate` reported any. Added `evidence_client::storage::meter::{ReadMeter, ReadCounts}` (a store wrapper that forwards and counts `get`/`head`/`list_page` plus returned body bytes, and refuses every write and delete before the wrapped store sees it). Both CLI commands now read through it and report `reads` in JSON, one sentence in prose, and (for `evaluate`) one line at the end of `summary.md`, so the workflow summary of a pinned preview shows the bucket cost. The refusal also makes "the reporter writes nothing to R2" structural rather than a convention.
  - Tests: `transport::a_read_meter_counts_each_read_class_and_the_bytes_of_returned_bodies`, `transport::a_read_meter_refuses_writes_and_deletes_before_the_store_sees_them` (library, F2 against the loopback S3 fake with the production `R2Store`), and the inline CLI test `failure_reports::tests::the_read_account_names_every_counted_class_and_no_write` (documented JSON shape and sentence).
- The plan's ingestion replay command omits `expected-main`, which `evidence-ingest.yml` requires; the runbook gives `-f expected-main="$(git rev-parse origin/main)"` as well.
- `check-publication` and `publish` now recheck the read set through a `ReadMeter` too, so every reporter command reads the bucket through a store that refuses writes.
- Docs: new runbook `docs/cicd/os-failure-reports.md` (ingestion-to-delivery Mermaid diagram, what a report proves and does not — inherited coverage, partial proof, verdicts —, the branch/comment ownership table, local and CI preview, reconcile, ingestion replay, resume, working on a report, applying a regenerated spec between the generated markers, the stopped-delivery recovery table, stop publishing, retention and cost, supported versions, the ordered after-review rollout with the diagnostic each missing prerequisite shows, and known limits). Pointers and updates: `docs/topics/ci-cd.md` (new "Windows and WSL2 failure reports" subsection), `docs/cicd/evidence-ingestion.md` ("What reads them"), `docs/cicd/schema-versions.md` (supported versions link), `evidence-client/README.md`, `evidence-client/docs/{overview,cli,storage,qualification,operations,failure-reports}.md`. `docs/dependencies.md` and `evidence-client/docs/dependencies.md` already record `quick-xml`, the only crate this feature added; no change needed.
- Skills: `.claude/skills/rust-devops/SKILL.md` (routing row) and `ci-cd.md` (reporter workflow invariants).

### Wave 9 — scoped contract checks

- Planner (`scripts/ci/affected_scope.py --resolved-plan`, run on this tree): a report-only diff (`fixes/2026-11-23-windows-failures/spec.md`, and the suffixed `fixes/2026-11-23-wsl2-failures-2/spec.md`) is `change_class: documentation` with 0 cells; the code-fix control (the same spec plus `evidence-client/lib/src/storage.rs`) plans the same 7 cells (`evidence-client`, `test-toolkit`) as the code file alone, so ordinary policy applies. No `[package.metadata.ci.tests]` declares a `fixes/` path as a test input. (A first attempt passed both paths as one argument because zsh does not word-split a variable; the rerun passes them separately.)
- Static checks: `os-failure-reports.yml` names only `EVIDENCE_R2_READ_*` secrets, no `environment:` deployment (the only `environment:` is the dispatch input), no Cloudflare token; nothing in `ci.yml` or the release workflows names the reporter, and `ci.yml` documents that publication stays out of `ci-gate`'s `needs`. `contracts::INTRODUCED` lists `ci_failure_report_state` 1 and `ci_failure_report_proposal` 1, matching `docs/cicd/schema-versions.md` and the workflow's `jq` compatibility gates (`.introduced.ci_failure_report_proposal == 1` before `evaluate`, `.introduced.ci_failure_report_state == 1` before `check-publication`). Default-branch fencing: both jobs check out `github.event.repository.default_branch`; the dispatch path requires `refs/heads/main`; the `workflow_run` path requires same-repository head and the `evidence-ingest.yml` path. No reporter-side R2 write is possible: every reporter command reads through `ReadMeter`, which refuses writes.

### Requirement → test mapping

- Read metering (counts gets, heads, list pages and body bytes; an absent object adds no bytes; head and listing sizes are not bytes read): `evidence-client` `transport::a_read_meter_counts_each_read_class_and_the_bytes_of_returned_bodies` (F2, production `R2Store` over the loopback S3 fake).
- No reporter write can reach the bucket (put-create, put-match and delete are refused, and nothing is sent): `transport::a_read_meter_refuses_writes_and_deletes_before_the_store_sees_them`.
- Documented `reads` JSON shape and summary sentence: `evidence-client-cli` inline `failure_reports::tests::the_read_account_names_every_counted_class_and_no_write`. A spawned CLI run cannot reach the store in L1, because the authority comes from GitHub, so the JSON wiring is covered by this unit test plus the compiled call sites.
- Report-only diff schedules nothing, and a code fix keeps ordinary scope: checked with the planner (see Wave 9 above).

### Gates (run once after all edits; no subagent was used)

- `just test` (evidence-client area): 1093 passed, 1 skipped; "L1 run recorded: 1093 test(s), none at or above 5.0s"; exit 0. Load average 29 at the end, from other processes.
- `just lint` (evidence-client): clean. `just check-tier-coverage evidence-client`: nothing stranded.
- `cargo nextest run -p test-toolkit --test ci_workflow_contracts`: 293 passed. `cargo clippy --locked -p test-toolkit --all-targets -- -D warnings`: clean (test-toolkit has no `lint` recipe).
- `cargo nextest run -p repo-deps --bin slow-tests`: 18 passed. This is the only part of repo-deps that uses the library, and nothing it calls changed. `cargo clippy --locked -p repo-deps --all-targets -- -D warnings`: clean.
- `python3 scripts/ci/suite_runner.py test_post_merge_report.py`: 84 OK. `test_build_status.py`: 21 OK. `node --test scripts/ci/artifacts/produce.test.cjs scripts/ci/artifacts/publish.test.cjs`: 23 passed.
- `git diff --check`: clean.
- Cross-OS check not run. The new code is an in-memory store wrapper with no paths or OS APIs; CI covers the other environments.
- Not run, by design: no live preview, no live writer, no full-matrix dispatch. Still outstanding for deployment (after review): the live preview's receipt, plan and record reads and its `Evidence bucket:` counts; App installation; the state-branch ruleset; a pinned client advertising both reporter kinds; the workflow on `main`; `OS_FAILURE_REPORTS_ENABLED`. `actionlint` is still not installed on this host. No producer corrections were needed this phase.
## Review verification corrections — 2026-11-23

- The Phase 1 Windows run reported Nextest passes alongside 21 tests at or
  above five seconds. It was previously described as “1144 passed” without
  classifying the speed gate. The recorded durations are not a cleared L1
  gate under this review's rules. No loaded-host measurement and individual
  clearance is recorded. The original `/tmp/xcheck-win.log` was subsequently located: Nextest run
  `35f0a83b-8586-4a5b-9e60-75e4fc8da19a` confirms all 21 names and
  durations, now inventoried in review-1. This correction follows the
  original measurements; it does not claim a new Windows measurement.
- Clarified the delivery eligibility decision: coverage incompleteness and
  `FailureReportEvaluation.complete == false` differ. The latter always
  returns `SummaryOnly`, even with an existing report. A temporary public-API
  reproduction first published a report, then delivered a proposal with
  `complete = false` and a new verified finding: zero writes, unchanged
  comment. Verified with Nextest run
  `8c67a736-6879-4201-9265-88cef8ba52e1`; the temporary probes were removed
  after review. The earlier wording could incorrectly imply that such an
  evaluation refreshes the existing comment.

## Review 1 repairs — 2026-11-23

These departures from the decisions recorded above were made while repairing
review 1. The full ledger is in `log.md`.

- **Eligibility (decision 22):** the global `evaluation.complete` publication
  veto is gone. The proposal no longer carries `eligible`/`reason`. An
  incomplete evaluation refreshes an open report's comment with its partial
  results and the interruption. A new draft opens only for findings
  established by a report that read a plan
  (`EnvironmentReport::established_active`). The correction note above,
  which says an incomplete evaluation makes zero writes, describes the
  behavior before this repair.
- **State history:** `FindingRecord` now persists slow measurements, typed
  retained sources (`cell-index` or `run-record` with its head), and counts of
  omitted impacted cells and resolving IDs. State and proposal version 1 were
  amended in place because nothing has been published.
- **Retained build records:** an open build finding's run record is reread by
  key and validated even outside the current coverage boundary. It provides
  history only and never grants current coverage.
- **State recovery (decision 21):** reconstruction now finds owned episodes
  from the App's pull requests into `main`, so a closed report keeps
  suppressing a replacement after its branch is deleted. When state is lost
  behind an open report that already has a published comment, delivery stops
  with a recovery diagnostic instead of replacing its history. The limit
  "deleted-branch suppression is lost" no longer applies.
