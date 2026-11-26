# Qualification parity corpus

This directory freezes how the Python CI evidence code in `scripts/ci/`
currently decides whether evidence qualifies: `local_evidence.py`,
`observation_notes.py`, `reuse_validation.py`, `evidence_index.py`, and
`hosted_observations.py`, with `schema.py` underneath them. The Rust
`evidence-client` port is checked against it. Each case is one real call made
while the existing Python suites ran, stored with everything needed to make the
same call again without Python: the arguments, the answer, the Git repository
the call read, the files it could see, and the answers of every callback it
used.

Every case here is an **unchanged-parity** case. It records what the Python
does today, and the Rust port must give the same answer for the same input. The
corpus does not cover new behavior such as promotion or durable report
availability. Write separate fixtures for that.

## Regenerate, check, and self-test

Run these from any directory. They need a POSIX host with Python 3.9+ and Git,
and a checkout that still has the retired Python planner
(`scripts/ci/affected_scope.py`, last present at revision `41df3cce5`), which
the recorded suites import.

```sh
python3 -I evidence-client/tests/fixtures/qualification/capture.py           # rewrite the corpus
python3 -I evidence-client/tests/fixtures/qualification/capture.py --check   # exit 1 and list files that differ
python3 -I evidence-client/tests/fixtures/qualification/capture.py --replay  # rebuild every case and ask Python again
```

- The default mode runs the five suites in parallel and replaces `manifest.json`,
  `cases/`, `graphs/`, `snapshots/`, `values/`, `blobs/`, and `objects/`. It
  deletes stale files and leaves `capture.py` and this README alone. A run
  takes about 2.5 minutes, mostly in `test_evidence_reuse`.
- `--check` builds the corpus again in a temporary directory and compares it
  byte for byte with the checked-in copy. Run it after any change under
  `scripts/ci/`. The manifest records the Git blob id of every `scripts/ci`
  module the suites loaded (`sources`), so a change to any of them shows up as
  a manifest difference even when every case still matches.
- `--replay` rebuilds each case's repository and files from this directory
  alone, calls the real Python function with the recorded arguments, and
  compares the answer with the recorded one. It shows that the corpus is
  complete enough to replay, and it is the reference for the Rust harness. At
  the time of capture all 1365 cases replay exactly.

The script only runs inside the sandbox `/tmp/evidence-client-qualification/`,
which it holds with a lock. It never touches the real repository's refs or the
network, and it imports the Python under `scripts/ci/` and wraps it in memory
without editing it.

## What was run

The suites are `test_local_evidence`, `test_evidence_reuse`,
`test_hosted_observations`, `test_reuse_validation`, and `test_evidence_index`,
all from `scripts/ci/`, and all of their tests ran. `manifest.json` records
each test's outcome under `suite_results`. When the corpus was captured every
test passed: 31, 180, 44, 52, and 10, for 317 in total.

Calls to these entry points were recorded (`manifest.json` lists them under
`entry_points` and counts them under `case_counts`):

| Module | Entry points with cases |
| --- | --- |
| `local_evidence` | `verify_cells` (374), `gate_input_identity` (278), `cell_input_paths` (88), `record_cells` (27), `gate_global_inputs` (24), `verify_scope` (12), `verified_environment` (12), `cross_check_rejection` (10), `expected_evidence` (6), `blocking_evidence` (5), `_observation_refusal` (4), `candidate_commits` (3), `_resolve` (1) |
| `observation_notes` | `merge_observations` (115), `receipt_observations` (6), `retry_predecessor` (4) |
| `reuse_validation` | `resolve_anchors` (100), `find_validation` (29), `certification_document` (16), `check_validation` (9), `legacy_audits_passed` (6), `count_audits` (5) |
| `hosted_observations` | `load_envelopes` (115), `build_observation` (92), `recent_scheduled_runs` (16) |
| `evidence_index` | `collect` (8) |

Only the outermost recorded call is kept. `verify_cells` calling `_resolve`, or
`resolve_anchors` calling `run_certification`, is covered by the outer case.
The one exception is `gate_input_identity`, which is also recorded when an
outer entry point calls it. That nested case names its caller in `nested_in`.
Five wrapped entry points never run at the top level in these suites, so they
have no case of their own: `just_gate_inputs`, `run_certification`,
`eligible_runs`, `summarize_environment`, and the retired Python planner's
`check_evidence`.

## Layout

```text
qualification/
  manifest.json              every case, its sha256, suite results, source blob ids
  cases/<suite>/<Class>.<test>-<nnn>.json   one recorded call (pretty JSON)
  graphs/<sha256>.json       the Git object ids one test's repositories held
  objects/<oid>              one Git object, raw "<type> <size>\0<content>"
  snapshots/<sha256>.json    the files a call could see: path -> blob digest
  blobs/<sha256>             one file's exact bytes
  values/<sha256>.json       a large argument, result, or callback value
```

Case files use sorted keys, two-space indentation, and a trailing newline. The
content-addressed stores use the same sorted keys, without indentation.
`<nnn>` numbers a test's recorded calls in the order they were made, starting
at 000.

## Case schema

```json
{
  "schema": "qualification-case/v1",
  "suite": "test_evidence_reuse",
  "test_id": "ObservationCollectionTests.test_results_on_unordered_commits_conflict",
  "test_outcome": "pass",
  "id": "ObservationCollectionTests.test_results_on_unordered_commits_conflict-002",
  "entry_point": "local_evidence.verify_cells",
  "arguments": { "plan_path": "<root>/plan.json", "base": "…", "head": "…" },
  "defaulted": ["report_probe"],
  "result": { "$tuple": [[], ["conflicting-evidence: …"]] },
  "cwd": "<root>",
  "placeholders": { "<root>": "/tmp/evidence-client-qualification/test_evidence_reuse/t093-00", "…": "…" },
  "graph": { "repository": "<root>", "head": "ref: refs/heads/main", "refs": {}, "symrefs": {},
             "objects": "graphs/….json", "absent_objects": [] },
  "filesystem": { "file": "snapshots/….json" },
  "nested_in": null,
  "state_of": "…-002",
  "patched": { "reuse_validation.NIGHTLY_MAX_PAGES": 1 }
}
```

- `arguments` holds the arguments that were passed, by parameter name. Any
  parameter left out was defaulted and appears in `defaulted`.
- A call that raised has `raised: {type, message}` in place of `result`. The
  type is the fully qualified class name, such as `hosted_observations.HostedError`.
- `graph` is `null` when the call ran outside a Git repository, and
  `graph_absent` then gives the reason. `filesystem` is `null` when the call
  could name no sandbox file.
- `nested_in` names the caller's case id for a nested `gate_input_identity`.
  `state_of` names the case whose captured state this one shares, which for a
  top-level call is the case itself.
- `patched` appears only when the test replaced a module attribute before the
  call, for example with `unittest.mock.patch`. A constant is stored as its
  value. A function is stored as a callback tape, described below. Install the
  patch before you replay the call. A nested case marked `patched_in_outer`
  shares its caller's tapes and is replayed through that caller.

### Value encoding

Plain JSON values are stored as themselves. Other Python values are tagged:

| Tag | Meaning |
| --- | --- |
| `{"$tuple": [...]}` | a tuple, kept because Python compares `("a",) != ["a"]` |
| `{"$set": [...]}` | a set or frozenset, members sorted by their JSON form |
| `{"$map": [[k, v], ...]}` | a dict with non-string keys, such as the `(package, environment, gate)` keys from `blocking_evidence` |
| `{"$path": "..."}` | a `pathlib.Path` |
| `{"$bytes": "<base64>"}` | bytes |
| `{"$float": "nan"}` | a float that is not finite |
| `{"$dataclass": "RunContext", "fields": {...}}` | a dataclass instance |
| `{"$callable": "name", "tape": [...]}` | a callback; see below |
| `{"$value": "values/<sha256>.json"}` | a value whose pretty JSON is over 4 KiB, stored once |
| `{"$type": ..., "$repr": ...}` | any other object, kept only for reading |

A **callback tape** lists, in order, every call the function made to a callable
argument (`report_probe`, `api`, `fetch`, `download`, `is_ancestor`,
`environments_at`) or to a patched collaborator. Each entry has `args`, and
`kwargs` when there were any, plus either `result` or `raised`. To replay,
replace the callable with one that returns the recorded results in order.
`report_probe` tapes are how hosted report availability reaches qualification:
the probe's `true` or `false` answer for each `(report, observation)` pair is
the recorded availability.

## Placeholders

Paths in case files are normalized so a reader sees structure rather than temp
names. `placeholders` in each case maps each placeholder to the absolute path
used at capture time.

| Placeholder | Meaning |
| --- | --- |
| `<root>` | the directory the test had `chdir`-ed into (its repository root) |
| `<home>` | `$HOME`, pinned to `<tmp>/home` |
| `<tmp>` | the suite's sandbox, `/tmp/evidence-client-qualification/<suite>` |
| `<repo>` | this monorepo's checkout (paths the suites read from `scripts/ci`) |
| `<mtime>` | an `evidence_index` `recorded` file time that was the capture's wall clock |
| `0x<addr>`, `id='<id>'` | memory addresses and mock ids inside a `$repr` or `$callable` |

Paths inside the Git objects are **not** normalized. Notes embed `report_dir`,
and an observation's id is the digest of its content, so rewriting a path would
break the ids. The sandbox path is therefore fixed, temp names are
deterministic (`t<test index>-<n>`), and the corpus is byte-identical on every
POSIX host. To replay without placeholder substitution, rebuild under the same
`/tmp/evidence-client-qualification/<suite>` path. A harness that rebuilds
elsewhere must replace that prefix in both the files and the note blobs, and
must then expect different observation ids.

Other pinned inputs: Git author and committer are `CI Test <ci@example.com>`
at `2026-01-01T00:00:00Z`, `GIT_CONFIG_NOSYSTEM=1`, `HOME` is inside the
sandbox (so no global Git config applies), and `TZ=UTC`, `LC_ALL=C.UTF-8`, and
`PYTHONHASHSEED=0` are set. `manifest.json` lists them under `pinned_environment`.
Bare `object()` sentinels in the suites, such as `ABSENT` in
`test_hosted_observations`, are swapped for named sentinels. Otherwise their
address-bearing repr would leak into test labels and into directory names
derived from those labels.

## Git graph format and how to replay it

Each case's `graph` describes the repository at the moment the call began.

- `graphs/<sha256>.json` (`qualification-objects/v1`) lists every object id that
  any repository in the test held during any recorded call. One test shares one
  list.
- `absent_objects` names the ids from that list that did not exist yet at this
  call. Leave them out.
- `objects/<oid>` holds each object in Git's canonical form,
  `"<type> <size>\0<content>"`. Its SHA-1 is the object id, and objects are
  shared across the whole corpus.
- `refs` maps each ref, including `refs/notes/ci-local/*` and
  `refs/notes/ci-local/scope`, to its object. `symrefs` maps symbolic refs such
  as `refs/remotes/origin/HEAD` to their targets. `head` is `"ref: <name>"`, a
  detached object id, or `null`.

This keeps unreachable objects that a ref-based export would drop, such as
amended commits or a tree a test names by id. To replay a case:

1. `git init` the directory at `repository`, with the placeholders replaced.
2. Write each listed object that is not in `absent_objects` as a loose object:
   zlib-compress the `objects/<oid>` bytes into `.git/objects/<oid[:2]>/<oid[2:]>`.
3. Run `git update-ref` for every entry in `refs` and `git symbolic-ref` for
   every entry in `symrefs`, then set `HEAD`.
4. Check out `HEAD` into the worktree with `git read-tree HEAD` followed by
   `git checkout-index -a -f`.
5. Overlay the snapshot. A `{sha256, bytes, mtime?}` entry is written from
   `blobs/<sha256>`, and its `mtime` is set only when the test pinned one. An
   `{absent: true}` entry is a file in `HEAD` that had been deleted, so remove
   it. `{directory: true}` is an empty directory, and `{symlink: target}` is a
   symlink.
6. `chdir` to `cwd`, set `HOME` to `<home>`, install `patched`, and call the
   entry point.

The snapshot covers every top-level sandbox directory the call could name:
its working directory, any path in its arguments, and any path inside a note
blob (`report_dir`, proof directories, and `~/.rusty-biscuit` under `<home>`).
That makes report and proof availability on disk part of the case. Files
identical to the `HEAD` tree are left out, because step 4 restores them.
`Replay.build` in `capture.py` is the reference implementation of these steps.

## Which cases cover which behavior

Case files are `cases/<suite>/<Class>.<test>-<nnn>.json`. All of these are in
`test_evidence_reuse` unless another suite is named.

| Behavior | Tests (class.test) |
| --- | --- |
| Newer failures hide older passes, and a later pass restores reuse | `SuccessiveReceiptTests.test_a_newer_complete_failure_shadows_an_older_pass`, `…test_a_newer_pass_shadows_an_older_failure_too`, `…test_a_newer_partial_receipt_does_not_hide_an_older_one`, `…test_a_malformed_newer_note_does_not_hide_an_older_one`, `ObservationCollectionTests.test_a_newer_failure_beats_an_older_pass_of_equivalent_inputs`, `…test_a_later_passing_commit_restores_reuse_over_an_older_failure`, `RigFailureAndIncompleteTests.test_a_completed_failure_is_published_and_blocks_an_older_pass`, `BlockingEvidenceTests.*`; in `test_hosted_observations`, `DiscoveryTests.test_a_delayed_pass_from_an_earlier_run_does_not_hide_a_newer_failure` and `…test_a_failure_still_blocks_an_older_pass_though_its_artifacts_are_gone` |
| Same-head linked retries (`retry_of`) | `ObservationCollectionTests.test_a_retry_that_passes_supersedes_the_failure_it_names`, `…test_a_retry_that_fails_supersedes_the_pass_it_names`, `…test_a_dangling_retry_link_rejects_the_whole_collection`, `…test_a_retry_across_cells_is_rejected`, `…test_an_incomplete_observation_neither_credits_nor_supersedes`, `PublicationTests.test_a_retry_naming_its_predecessor_supersedes_it`, `…test_the_predecessor_is_the_cells_one_unsuperseded_observation_at_retry_start` (`retry_predecessor`), `ReceiptRecordingTests.test_a_same_head_retry_replaces_its_cell_and_preserves_prior_cells`; hosted re-run attempts in `test_hosted_observations` `DiscoveryTests.test_a_rerun_attempt_*` (`merge_observations`) |
| Unlinked conflicts | `ObservationCollectionTests.test_unlinked_disagreeing_observations_on_one_commit_conflict`, `…test_unlinked_agreeing_passes_credit_the_cell_once`, `DuplicateEvidenceTests.*`, `PublicationTests.test_a_delayed_pass_published_after_a_newer_failure_is_not_its_retry`, `RigFailureAndIncompleteTests.test_a_delayed_pass_does_not_retry_a_failure_published_while_it_ran` |
| Divergent ancestry and the coverage boundary | `ObservationCollectionTests.test_results_on_unordered_commits_conflict`, `…test_the_coverage_boundary_commit_is_a_candidate`, `…test_a_changed_gate_input_on_the_boundary_is_refused`, `PartialRecoveryTests.test_an_unordered_rig_and_hosted_disagreement_executes_until_a_later_commit_settles_it`, `BootstrapDiscoveryTests.*` (all-zero base, non-ancestor proof, note-bounded search) |
| Gate-input equivalence | `GateInputIdentityTests.*`, `JustRecipeIdentityTests.*`, `GateGlobalInputTests.*` (`gate_global_inputs`), `PartialRecoveryTests.test_a_later_main_commit_reuses_unchanged_inputs_and_reruns_changed_ones`; `test_local_evidence` `BatchedGitReadTests.*` (batched `ls-tree`, with `LS_TREE_BATCH` and `git_optional` patched) |
| Check/L1 restrictions | `ReceiptRecordingTests.test_lint_and_check_are_never_published_from_a_local_run` (`record_cells`). **Not covered:** a `check` cell satisfied through the package's L1 (the retired Python planner's `check_evidence`) |
| Feature, build, and backend mismatches | `ObservationReportTests.test_features_other_than_the_plans_are_refused`, `…test_an_observation_that_misses_a_planned_backend_is_refused`, `RecorderPublicationTests.test_a_hook_observation_carries_the_feature_arguments_its_package_ran_with`, `BackendProofTests.*`, `CrossCheckPublicationTests.test_a_verified_archive_run_records_the_build_it_actually_ran`, `…test_a_run_that_named_no_archive_records_no_build` |
| Unavailable proofs and reports | `ObservationReportTests.*` (missing or altered bytes, another host's directory, artifact probe, rig proof recheck), `PartialRecoveryTests.test_a_hosted_pass_whose_artifacts_expired_executes_while_the_rig_pass_stays_reusable`, `RigQualificationTests.test_retained_proof_that_was_altered_is_not_credited`, `ObservationMatrixTests.*`; in `test_hosted_observations`, `DiscoveryTests.test_altered_expired_or_missing_artifacts_earn_no_credit`, `…test_a_retrievable_unaltered_report_earns_credit_and_costs_one_download`, `…test_the_probe_never_raises`, and `EmitTests.*` (`build_observation` refusals) |
| Narrowed test-input filters | `NarrowedEvidenceTests.*`, `ReceiptRecordingTests.test_a_narrowed_test_input_run_is_recorded_with_its_filter` |
| Legacy exact-tree version-1 notes | `LegacyReceiptTests.*`, `SuccessiveReceiptTests.test_a_v1_note_on_the_head_is_not_overridden_by_an_older_v2_note`, `…test_an_older_v1_note_does_not_claim_a_cell_a_newer_v2_note_resolved`; `test_local_evidence` `LocalEvidenceTests.*` (`verified_environment`, `expected_evidence`) |
| Scope receipts | `test_local_evidence` `ScopeReceiptTests.*` (`verify_scope`) |
| Environment and revision attachment | `NoteAttachmentTests.*`, `ObservationCollectionTests.test_a_note_filed_under_the_wrong_environment_is_credited_to_neither` |
| Anchors and certification | `test_reuse_validation` `NightlyAnchorTests.*` (`resolve_anchors`, including the 86-row certification input matrix), `CertificationTests.*` (`certification_document`, `count_audits`), `AuditJobNameTests.*` (`legacy_audits_passed`), `ValidationTests.*` (`find_validation`, `check_validation`) |
| Evidence index | `test_evidence_index` `EvidenceIndexTests.*` (`collect`) |
| Hosted envelope loading | `test_hosted_observations` `PublishTests.*`, `ObservationFieldMatrixTests.*`, `RecoveryTests.*` (`load_envelopes`, `recent_scheduled_runs`) |

## Gaps

These are findings about current test coverage. Nothing was invented to fill
them.

- **Dependent seams.** No case exercises `dependent_seam`. Its tests live in
  the retired `scripts/ci/test_affected_scope.py`, which was not one of the
  five suites.
- **Companion counts.** No test in the five suites exercises companion-suite
  counts. The plans carry only `"companion_suites": []`.
- **Check covered by L1.** The retired Python planner's `check_evidence`, which lets a
  package's passing per-cell L1 stand in for its `check` cell, is never called
  by the five suites. Its coverage was in the retired `test_affected_scope.py`.
- **Rig recording through the CLI.** `RigQualificationTests`,
  `RigFailureAndIncompleteTests`, `RigProducerToReuseTests`, and some
  `PublicationTests` record rig and receipt evidence by running
  `observation_notes.py` in a subprocess. Decisions made in that child process,
  such as `record_rig_cell` refusals ("publishes nothing"), are not recorded.
  The `verify_cells` calls the tests then make in-process are recorded, so the
  qualification outcome of what was published is still frozen.
- Tests that call no wrapped entry point have no case, though their outcome is
  still in `suite_results`. There are 38: CLI and printing tests,
  vocabulary-membership checks, `prefetch_revisions` tests, the
  `OrchestrationExclusionTests` (which called the Python planner directly),
  `PendingWaiterTests`, and the subprocess-only rig tests above.
- **Not covered by design.** New promotion or durable report-availability
  scenarios. This corpus freezes existing behavior only.
- **Size.** The corpus is about 8 MB across about 3,500 small files, above
  the 5 MB aim. Most of it is the 1365 pretty-printed case files (4.8 MB). The
  repeated material, which is Git objects, file bytes, and large plans, is
  already stored once by content.
