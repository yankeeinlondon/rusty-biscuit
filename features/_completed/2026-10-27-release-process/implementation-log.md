---
spec: /Volumes/coding/rusty-biscuit/features/2026-10-27-release-process/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-10-27-release-process/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- sniff/lib/src/network/mod.rs
docs_updated_during_phase_1:
- schematic/fixes/2026-10-12-windows-aws-lc-entropy-abort/spec.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/os/macos.md
packages:
- sniff
- release
- release-guard
- test-toolkit
- repo-deps
- evidence-store
- evidence-client
- evidence-client-cli
source_files_during_phase_2:
- release/lib/src/lib.rs
- release/lib/src/manifests.rs
- release/lib/Cargo.toml
- release/lib/tests/contracts.rs
- release/lib/examples/version_bump_check.rs
- release/guard/src/main.rs
- release/guard/Cargo.toml
- release/guard/tests/committed.rs
- Cargo.lock
docs_updated_during_phase_2:
- release/docs/guard.md
- release/docs/dependencies.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
decisions_for_review:
- |-
  Split sniff's network test into an offline check and a separate live test.
  The plan did not ask for this. While I ran the sniff test gate, the existing
  test `network::tests::test_detect_network_returns_info` took 11.9 s in the
  package run and 24-39 s alone. A test that slow fails the gate. It was slow
  because it made a live HTTPS request to public WAN-IP services, and on
  macOS a debug build spends 10-40 s verifying certificates in that request.
  I changed that L1 test to fill sniff's in-process WAN-IP cache first. It
  still calls the same `detect_network()` function, and it now also checks
  that the cached WAN address comes back in the result. I moved the live
  request into a new test, `real_detect_network_looks_up_the_wan_ip`, which
  runs in the opt-in `real` tier (`just test-real`) and keeps the existing
  Windows `ignore` attribute. Alternatives: (a) remove the live request
  entirely, which loses the reproducer that a draft fix
  (2026-10-12-windows-aws-lc-entropy-abort) depends on; (b) pass the request
  to a local fake server through a new production hook, which is more code
  for the same coverage. I updated that fix's acceptance criterion to name
  the new test. If the reviewer prefers a different option, only these two
  tests in `sniff/lib/src/network/mod.rs` and that one sentence in the fix
  spec would change.
- |-
  The version-bump rehearsal also runs the release guard over the real
  repository. The plan asked the rehearsal to check only the lockfile change
  and to run the four test groups. I added a third check: the rehearsal
  commits the copied checkout before and after the bump in a scratch Git
  repository and runs the guard over those two commits. The guard must reject
  the bump for exactly one reason, `ineligible-package`, because the
  rehearsal includes ineligible packages; the guard first rejects `queue-cli`.
  `sniff-detection-cli` is eligible under the current release configuration. This is the only test that reads the real
  root manifest, all 82 member manifests, and the real `release-plz.toml`, so
  it shows the guard can parse them. The cost is a coupling: when the
  temporary release allowlist is lifted and `queue-cli` becomes eligible, the
  expected reason changes (to a rejection of the missing changelog, because
  the rehearsal writes none) and the rehearsal must be updated.
  Alternatives: (a) drop the check, which keeps the rehearsal to the plan's
  wording but leaves no test of the guard over real files; (b) expect any
  `rejected` verdict, which loses the proof that rejection happened for the
  right reason. Reversing it means deleting about ten lines in
  `release/lib/examples/version_bump_check.rs` and the matching item in
  `release/docs/guard.md`.
- |-
  The notes provider moved from Python to TypeScript, and the work is split
  across three commands. The plan asked for a TypeScript provider and a
  TypeScript splicer that "receives byte offsets", with
  `release_path.py draft-content` joining the results. The earlier code had
  the whole provider inside `release_path.py` and gave the provider key to the
  same step as the GitHub token. Now `notes.ts draft` (the only step with the
  key) writes a notes document, `notes.ts splice` (no credential) writes the
  notes at the offsets `draft-content` reported, and
  `draft-content --notes` checks that every changed byte is exactly the
  expected splice before committing and guarding. Python never starts Node.
  Alternative: have `draft-content` call the splicer itself, which keeps one
  command but makes the Python step depend on Node. Reversing it means moving
  the `splice` call from `action.yml` into `release_path.py`; the checks stay
  the same.
- |-
  When drafted notes fail validation, every drafted package falls back
  together, not only the one at fault. `draft-content --notes` checks the
  whole worktree and runs the guard once over the combined commit; if
  anything is wrong it restores release-plz's sections for all drafted
  packages and marks them `notes-rejected`. The plan says "failure ...
  restores the deterministic section" without saying how many. Alternative:
  map each guard violation back to its package and keep the others, which
  costs one more guard run per retry and more code. Reversing it touches only
  `_apply_notes` in `release_path.py` and two end-to-end tests.
- |-
  The draft description uses three reasons that the plan does not name:
  `not-requested` (no notes step ran, as in the dry run), `notes-unavailable`
  (the notes document was missing or malformed) and `notes-rejected` (the
  splice or the second guard failed). The notes step's own ten reasons are the
  plan's "fixed reason" list. Each reason has one plain-language sentence in
  the description. Renaming them touches `release_path.py` and the tests that
  assert them.
- |-
  The credential scan is narrower than the earlier Python version so that
  ordinary code does not force fallback. A quoted literal assigned to a name
  containing token, password, secret or api key still selects fallback unless
  it is a placeholder (`${...}`, `<...>`, `xxxx`, `changeme`, ...). An
  unquoted value counts only when it is a whole configuration line, the value
  contains a digit, and it is not a placeholder (`API_KEY=abc123...`). The
  old rule flagged lines such as `let token = request.token.clone();`, which
  this repository's evidence and release code contains often, so most
  packages would never get drafted notes. The trade-off is that a secret
  assigned unquoted inside source code without a digit would be sent.
  Provider prefixes (GitHub, OpenAI/Anthropic `sk-`, GitLab, Slack, Google,
  AWS), PEM private keys, bearer headers and secret-looking file names are
  always refused. Tightening it again is a change to `carriesSecret` in
  `notes.ts` and its tests.
- |-
  The draft report lists each boundary commit once. With the real tool, the
  tag commit and the registry's published commit were the same commit, and
  the report listed it twice. I changed the patch to deduplicate, keeping
  order. Alternative: keep the tool's raw list and let readers tolerate
  repeats. Reversing it removes five lines from the patch.
- |-
  The draft-report patch carries no new upstream unit test; the setup action
  still runs only the historical patch's upstream tests. The plan asked to
  "modify the setup action cache/test steps". The cache key already hashes
  both patch files. Instead of writing a release-plz unit test, I captured a
  report from the real patched tool and replay it in
  `release/guard/tests/draft_content.rs`, which runs in this repository's
  ordinary L1 suite. The trade-off: a patch edit that changes the report is
  caught only when someone recaptures the fixture, not when the action
  builds. Adding an upstream test means writing it into the patch and adding
  its name to the action's `cargo test` filter.
- |-
  The Node suite for the notes adapter runs in CI through six Rust tests in
  `test-toolkit` (one per `describe` group), and it is skipped with a message
  when the host's Node is older than 22.6 (no `--experimental-strip-types`).
  This matches how the release-path Python driver skips without Python.
  Alternative: register a separate companion suite that installs Node 22 on
  one runner, which guarantees it runs but adds a CI registry entry and a
  runner setup step. If the hosted runners' Node is older than 22.6, these
  six tests pass without running anything, so the reviewer may want the
  companion route.
- |-
  The dry run now builds `release-guard` (`cargo build --locked -p
  release-guard`) to guard and describe the calculated draft. That adds a
  debug build of the guard to each dry run, about a minute on a warm cache.
  Alternative: build it only when the calculation selected a package, which
  saves the build on empty selections but makes the step's behavior depend
  on the calculation.
- |-
  The release comparison now exists only in Rust. The plan asked for an
  `evidence-client release comparison` command. The tree already had a
  working Python version (`release_path.py comparison`), and keeping both
  would let them drift. I ported it to `evidence-client` and deleted the
  Python command and its helpers. The publication path in `release_path.py`
  (admission and `_compare_plan`) also used the Python function. It now runs
  the Rust command with `--event push` and checks the document it prints.
  Alternative: keep the Python copy for publication only, which avoids one
  process spawn but leaves two implementations of the same trust decision.
  Reverting means restoring `compare_release` and its driver test from Git.
- |-
  The `Release guard` check runs when the App-authorship prefilter matched
  AND the trusted comparison did not answer `ordinary`. The plan says to
  carry "the classified-PR flag from the trusted prefilter". Using the
  prefilter alone would turn the check red on main for a push whose PR
  lookup failed, even after the trusted comparison proved the change
  ordinary. A comparison that never ran (for example because the trusted
  build failed) still counts as classified, so the check still fails.
  Reverting changes one expression in `ci.yml`'s scope outputs and one
  contract test.
- |-
  A plan's `release_comparison` omits `pr` when the outcome is `unavailable`
  and the comparison never identified a pull request. Rule 15 lists `pr` as
  required. A push whose association lookup or forge call fails has no PR
  number to report. `conforming` and `rejected` always carry `pr`.
  Alternative: write a placeholder or refuse the plan, which would turn a
  forge outage into a planner error rather than an ordinary plan. Changing
  it touches `schema.py::_release_comparison` and two schema tests.
- |-
  Release-only forge reads sit on a separate `ReleaseForge` trait rather
  than new methods on the shared `Forge` trait. That trait covers the
  extended pull request facts, `/commits/{sha}/pulls` and `/users/{login}`.
  The change leaves 15 existing fake forges untouched.
  Alternative: add the methods to `Forge` with default bodies, which gives
  one trait but makes every fake look as if it supported release reads.
- |-
  On a pull_request event the comparison checks the live PR (App identity,
  head equal to the event's head, open, repositories, base ref) before it
  reads the proposal record. The Python version read the record first. As a
  result, a force-pushed head gets `association-mismatch` at once instead of
  waiting through the 2/4/8 s retries for a record. Also: `--pr` combined
  with `--event push` is an argument error (exit 2), where Python ignored it;
  the first-parent walk stops at 50,000 commits and then answers
  `comparison-unavailable`. Each is a small change in `comparison.rs` or
  `cli/src/release.rs`.
- |-
  When main moves after the draft Release PR is opened and recorded, the
  same run now closes that draft at once. The plan says "recheck main after
  the write and close a stale draft from verified provenance" without saying
  which run closes it. The run that opened and recorded the draft knows its
  provenance first-hand, so it closes it and posts a notice. Alternative:
  leave it open and let the next run's stale-draft sweep close it, which is
  one less API call but leaves a stale draft visible to the author until
  that run. Reverting removes four lines at the end of `_command_propose`
  in `scripts/ci/release_path.py` and changes one driver case.
- |-
  When writing the proposal record fails after the draft opened, the
  failing run raises and leaves the draft open; it does not try to close it.
  That draft has no record, so its Release guard check reads `unavailable`
  and publication refuses it. A rerun of the same commit (a new run attempt)
  closes it and opens and records a replacement. Alternative: catch the
  record error and close the draft in the same run, which tidies up sooner
  but makes a second GitHub write in a run whose storage or credentials just
  failed. Changing it touches `_command_propose` and the driver case
  `protected_draft_without_its_record_is_replaced_on_rerun`.
completed_phase: 5
source_files_during_phase_3:
- .github/actions/draft-release-notes/action.yml
- .github/actions/draft-release-notes/notes.ts
- .github/actions/draft-release-notes/notes.test.ts
- .github/actions/draft-release-notes/package.json
- .github/lib/strict-json/json.ts
- .github/lib/strict-json/loader.ts
- .github/lib/strict-json/package.json
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- scripts/ci/release_path.py
- prompts/release.md
- release/guard/tests/draft_content.rs
- release/guard/tests/fixtures/draft-report/report.json
- release/guard/tests/fixtures/draft-report/edit.json
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tools/evidence-store/src/contracts/json.ts
- tools/evidence-store/src/contracts/loader.ts
docs_updated_during_phase_3:
- docs/releases.md
- release/docs/guard.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/os/windows.md
source_files_during_phase_4:
- evidence-client/lib/src/release/comparison.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/tests/l1/release_comparison.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/release.rs
- scripts/ci/affected_scope.py
- scripts/ci/schema.py
- scripts/ci/release_path.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_local_evidence.py
- .github/ci/schemas/contract.json
- .github/workflows/ci.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_4:
- evidence-client/docs/release.md
- evidence-client/docs/cli.md
- evidence-client/docs/overview.md
- docs/cicd/schema-versions.md
- docs/releases.md
- docs/topics/ci-cd.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- scripts/ci/release_path.py
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_5:
- docs/releases.md
- docs/cicd/release-planning.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- evidence-client/docs/release.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/rust-devops/ci-cd.md
source_code:
- .github/actions/draft-release-notes/action.yml
- .github/actions/draft-release-notes/notes.test.ts
- .github/actions/draft-release-notes/notes.ts
- .github/actions/draft-release-notes/package.json
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/ci/schemas/contract.json
- .github/lib/strict-json/json.ts
- .github/lib/strict-json/loader.ts
- .github/lib/strict-json/package.json
- .github/workflows/ci.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/comparison.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/release_comparison.rs
- prompts/release.md
- release/guard/Cargo.toml
- release/guard/src/main.rs
- release/guard/tests/committed.rs
- release/guard/tests/draft_content.rs
- release/guard/tests/fixtures/draft-report/edit.json
- release/guard/tests/fixtures/draft-report/report.json
- release/lib/Cargo.toml
- release/lib/examples/version_bump_check.rs
- release/lib/src/lib.rs
- release/lib/src/manifests.rs
- release/lib/tests/contracts.rs
- scripts/ci/affected_scope.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- sniff/lib/src/network/mod.rs
- tools/evidence-store/src/contracts/json.ts
- tools/evidence-store/src/contracts/loader.ts
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
documentation:
- docs/cicd/evidence-ingestion.md
- docs/cicd/release-planning.md
- docs/cicd/schema-versions.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/docs/cli.md
- evidence-client/docs/overview.md
- evidence-client/docs/release.md
- release/docs/dependencies.md
- release/docs/guard.md
- schematic/fixes/2026-10-12-windows-aws-lc-entropy-abort/spec.md
phase_result:
  phase: 5
  status: complete
  checks:
  - command: just test test-toolkit
    outcome: passed
    evidence: 611 passed, 4 skipped, none at or above 5.0s
  - command: just _lint test-toolkit
    outcome: passed
    evidence: exit 0
  - command: just check-tier-coverage test-toolkit
    outcome: passed
    evidence: 0 stranded
  - command: just test repo-deps
    outcome: passed
    evidence: 1160 passed, 1 skipped, none slow
  - command: 'cargo nextest run -p darkmatter (narrowed cell: shipped_schema_corpus, 2 tests)'
    outcome: passed
    evidence: 2 passed
  - command: python3 tools/test-toolkit/tests/fixtures/release_path/driver.py (all cases)
    outcome: passed
    evidence: 51 ok
  - command: python3 scripts/ci/test_release_path.py; test_local_evidence.py; test_schema.py
    outcome: passed
    evidence: 7, 38 and 234 OK
  - command: just test (release area, rehearsal)
    outcome: passed
    evidence: 94 passed, none slow
  - command: cargo nextest run -p evidence-client -p evidence-client-cli -E 'test(release) | test(comparison) | test(proposal)'
    outcome: passed
    evidence: 83 passed
  - command: just cross-check test-toolkit --os windows
    outcome: passed
    evidence: 493 passed, 2 skipped; new cases at most 2.91s after the slow-case fix
implemented: true
---

# Implementation Log for 2026-10-27-release-process (5 phases)

## Phase 1

### Starting state

All four version repairs that Wave 1 asks for were already in committed history when this phase started:

- `5dc68729e` test(queue): `cli_shows_version` and `cli_short_version_works` compare `stdout.lines()` with exactly `queue <CARGO_PKG_VERSION>`, which ignores the line terminator.
- `5d8fed9fe` test(unchained-ai): `test_version` compares `stdout.lines()` with exactly `unchained <CARGO_PKG_VERSION>`.
- `b38406abf` test(sniff): `normalize_help_output` asserts that the banner equals `format!("sniff {}", CARGO_PKG_VERSION)`, replaces it with `sniff <version>`, and keeps the existing `Usage: sniff.exe` normalization for Windows. The snapshot `l1__snapshots__help_output.snap` contains `sniff <version>`.
- `cbda04d04` fix(tree-hugger): adds public `tree_hugger::PACKAGE_VERSION`, uses it in `shared/schema_v2/mod.rs::extractor_version`, and adds `normalize_extractor_version` to `cli/tests/symbols/golden.rs`. That function normalizes only `provenance.extractor_version`: on each `files[].symbols[]` record for JSON and on each JSONL `record`. It requires the library version prefix and a `+rev.` suffix. Both goldens store `"<version>+rev.55"` 94 times and no literal version.

I checked these against Rule 3 line by line. They need no source change, so this phase verifies them and records the results.

### Requirement-to-test mapping (Wave 1)

| Requirement (Rule 3) | Test | Result |
| --- | --- | --- |
| `queue --version` prints exactly `queue <CARGO_PKG_VERSION>` | `queue-cli::cli_integration cli_shows_version` | PASS 0.23 s |
| `queue -V` prints the same line | `queue-cli::cli_integration cli_short_version_works` | PASS 0.23 s |
| `unchained --version` prints exactly `unchained <CARGO_PKG_VERSION>` | `unchained-ai-cli::cli test_version` | PASS 0.53 s |
| sniff help banner equals `sniff <CARGO_PKG_VERSION>` and the snapshot stores `sniff <version>` | `sniff-detection-cli::l1 snapshots::help_output_snapshot` | PASS 2.37 s |
| Extractor version uses the library version and keeps `+rev.55` (JSON) | `tree-hugger-cli::symbols golden::json_symbols_over_multi_match_the_golden` | PASS 1.44 s |
| Same for JSONL | `tree-hugger-cli::symbols golden::jsonl_symbols_over_multi_match_the_golden` | PASS 1.44 s |

These are F3 process-boundary tests: each one runs the real binary.

The plan's `-E '…'` filter commands could not be passed through the area recipes (see `message_to_agent`). I ran the same tests by passing their names as positional filters to `just test`.

### Checkpoint 1: version-independent fields preserved

For each fixture, I compared the diff of the commit that last changed it after masking the version token:

- `symbols.json` @ `cbda04d04`: 94 removed and 94 added lines, all `"extractor_version": "V+rev.55"`, so they are identical once the version is masked.
- `symbols.jsonl` @ `cbda04d04`: the same, 94 and 94.
- `l1__snapshots__help_output.snap` @ `b38406abf`: one line, `sniff V`, which differs only in the version.

No other field changed. Before those commits, the bumped-version failure was demonstrated by spike S13a. The full bump rehearsal belongs to Phase 2.

### Gate decision

- Affected scope over this phase's own files (plan and log only, before the sniff fix): `packages: []`, `change_class: documentation`.
- Affected scope over the whole working tree, as the prompt specifies: `packages: [evidence-client, evidence-client-cli, repo-deps, test-toolkit, darkmatter, sniff]`, `change_class: package`. That list comes from uncommitted work outside this feature.
- Because the specified command was not empty, I ran `just test` and `just lint` in all four areas whose tests this phase covers. I ran them one at a time to limit host load.

### Slow test found and fixed: sniff `test_detect_network_returns_info`

The first sniff `just test` reported `🐌 1 of 3648` slow: `network::tests::test_detect_network_returns_info` at 11.853 s. The load average was 8.7 on 10 cores.

- Alone without the `network` feature it took 0.02 s. Alone with `--features network`, which the area recipe enables, it took 24.2 s, and a later run went past 25 s. The test itself is slow.
- `curl` reached both WAN endpoints in about 60 ms, and the installed release `sniff network` finished in 0.1 s. A `sample` of the debug test process showed the time inside `rustls_platform_verifier`'s Apple verifier (`SecTrust`). That call runs synchronously inside the handshake, so reqwest's 2 s timeout cannot interrupt it. I recorded this in the `os` skill (`macos.md`, host conditions).
- Fix in `sniff/lib/src/network/mod.rs` (test module only):
  - `test_detect_network_returns_info` fills `WAN_IP_CACHE` with `203.0.113.7` under the `network` feature, then calls `detect_network()`. It asserts the interfaces, as before, and now also asserts that `wan_ip_address` equals the cached value, or `None` without the feature. It no longer makes a TLS handshake, so the native-Windows `ignore` was dropped from it.
  - The new `real_detect_network_looks_up_the_wan_ip` keeps the live lookup and its Windows `ignore`. It runs through `just test-real`, which uses `--features network`, and asserts that a WAN IP was resolved.
  - The comment on `local_network()` now names both tests.
- Timings after the fix: L1 test 0.028 s with the feature and 0.023 s without it. The live `real_` test **timed out at 30 s on this macOS host** because of the stall described above, which matches the host trap. It is opt-in and not part of the L1 gate. Linux CI hosts are expected to pass it.
- The draft fix `2026-10-12-windows-aws-lc-entropy-abort` named the old test in its acceptance criteria. I updated that criterion to name the new `real_` test and left its dated evidence paragraph unchanged.
- No dependent-package tests were needed: the change is confined to `#[cfg(test)]`, so no dependent package compiles any changed code.
- No cross-OS check: the change uses only portable `cfg` and `Mutex` code in a test module, with no paths or processes. CI covers the other operating systems.

### Gate results

| Area | `just test` | `just lint` |
| --- | --- | --- |
| queue | 264 passed, none ≥ 5 s | exit 0 |
| unchained-ai | 374 passed (1 skipped), none ≥ 5 s | exit 0 |
| sniff (after fix) | 3648 passed (35 skipped), none ≥ 5 s | exit 0 |
| tree-hugger | 5827 passed, none ≥ 5 s | exit 0 |

- `just check-tier-coverage sniff`: 0 stranded.
- `just slow-tests fresh`: exit 0, and `target/slow-tests/current.md` describes the current tree.

### Pre-existing or skipped

- None of the gates failed.
- The plan's `-E` filter commands could not be passed through `just test`, so I ran positional name filters instead.
- `real_detect_network_looks_up_the_wan_ip` times out on this macOS host because of the host trap. It is an opt-in tier and was not run in any gate.
## Phase 2

### Starting state

Commit `faeaa6bd4` had already added a `release/` area: both crates registered in the workspace and lockfile, `publish = false`, area recipes, a README, a guard reference, dependency notes, `git.rs`, `manifests.rs`, `lockfile.rs`, `changelog.rs`, `release::check`, the `release-guard` binary with `check` and `changelog-section`, 27 tests, and a first draft of the rehearsal example. Its 27 tests passed (1.1 s). This phase compared that code against plan Rules 4–8 and the Phase 2 task list, fixed the gaps, and added the missing test cells.

### Changes

- `release/lib/src/manifests.rs`: a byte change to a member manifest that carries no version or requirement substitution now fails as `manifest-change` ("format-only manifest edit … is an ordinary change"), per Rule 6 and ruling `format-only-manifest-edit`. Before, it was rejected only by the generic path check, as `unsupported-path`.
- `release/lib/src/lib.rs`: a root `Cargo.lock` that is absent at the base or head is now `lockfile-change` (Rule 7: "Require an existing root lockfile"). A lockfile that is present but has the wrong mode is still `unsupported-path`.
- `release/guard/src/main.rs`: an error document (exit 2) now carries the `base`, `head`, or `commit` IDs it was given (Rule 4: "errors exit 2 … with available IDs"). Argument parsing is split out so the IDs are available even when the comparison fails.
- `release/{lib,guard}/Cargo.toml`: explicit `[package.metadata.ci.tests] tiers = ["L1"]`. `release` gains the development dependency `serde_json`, which the rehearsal uses to read `cargo metadata`.
- `release/lib/examples/version_bump_check.rs` (rehearsal), rewritten around the existing copy logic:
  - the root comes from `git rev-parse --show-toplevel`, and the target directory from `cargo metadata`, instead of a `canonicalize` of `CARGO_MANIFEST_DIR/../..` (which gives a `\\?\` path on Windows) and a hard-coded `target/`;
  - the copy is committed to a scratch repository before and after the bump. `release::check` then runs over the **real** workspace and release configuration and must reject only with `ineligible-package`, because the rehearsal includes ineligible packages and the guard first rejects `queue-cli`; `sniff-detection-cli` is eligible. This is the real-tool control for the TOML loaders;
  - the four groups run through their area `just test` with the plan's exact Nextest expressions passed in `BISCUIT_TEST_NARROW`. That variable is intersected with the tier filter inside the recipe, so the expression survives the recipe's shell layers, which the previous phase's message flagged. Each group must report its exact passing count (2, 1, 1, 2), because the recipes pass `--no-tests=pass` and a filter that matched nothing would otherwise pass;
  - `BISCUIT_SLOW_TESTS=off` keeps the copy's runs out of the author's slow-test log.
- Docs: `release/docs/guard.md` rewritten for a reader new to the repository (what a release edit may change, a worked example, the verdict and error documents, a table of the ten codes, the rehearsal's three checks). `release/docs/dependencies.md` notes the new development dependency.

The plan lists `serde_json` and `thiserror` for the library. The library needs neither: its error type is the shared `Violation`, and only the binary serializes. I did not add unused dependencies.

### Requirement-to-test mapping

All guard tests build real Git objects in temporary repositories with the `git` CLI. Matrix cells call `release::check` in-process (F2, library boundary over Git objects). CLI wiring tests spawn `release-guard` (F3, process boundary). Everything runs at L1.

| Requirement | Tests (`release-guard::committed` unless noted) |
| --- | --- |
| Rule 4: verdict binds exact commit/tree IDs; dirty checkout ignored | `generated_release_and_author_notes_bind_exact_trees` |
| Rule 4: CRLF checkout gives an identical verdict | `checkout_line_endings_do_not_change_the_verdict` (asserts that the checkout really has `\r\n`) |
| Rule 4: unreadable object is exit 2 with IDs | `unreadable_object_is_an_error_that_names_the_commits` |
| Rule 4: deletion, addition, rename, executable bit, symlink | `tree_edits::{deleted_file, added_file, renamed_file, executable_source, executable_changelog, linked_source, linked_changelog}` (index-level edits, so they are real on Windows too) |
| Rule 4: branch name is not evidence | `a_release_branch_name_is_not_evidence` |
| Rule 4: CLI wiring (no command, unknown command, missing/duplicate argument, equal IDs, missing repo) | `malformed_invocations_are_errors_without_a_verdict`, `abbreviated_or_missing_commit_is_an_error` |
| Rule 5: root and release config byte-identical | `root_manifest_stays_byte_identical`, `release_config_stays_byte_identical` |
| Rule 5: workspace and release-config field shapes | `workspace_policy::*`, `release_policy::*` (existing) |
| Rule 5: ineligible bump | `bump_of_a_package_release_config_disables_is_ineligible` |
| Rule 5: build-metadata-only edit; located rejection through the CLI | `located_rejections::{source_edit, stale_requirement, build_metadata_only, duplicate_version_key, misnamed_heading}` |
| Rule 6: renamed target dev requirement follows bump | `consumer_shapes::renamed_target_dev_requirement_follows_the_bump` |
| Rule 6: dev/build requirement excluding the bump | `consumer_shapes::{build_requirement_excluding_the_bump, dev_requirement_excluding_the_bump}` |
| Rule 6: inherited root requirement (admits / needs an ordinary root change) | `consumer_shapes::{inherited_requirement_admits_the_bump, inherited_requirement_needs_an_ordinary_root_change}` |
| Rule 6: path-only stays path-only; requirement removed; other attribute; unrelated field | `consumer_shapes::{path_only_stays_path_only, removed_requirement, other_dependency_attribute_changed, unrelated_package_field_changed}` |
| Rule 6: dependency field shapes (wrong type table/entry/path/requirement, empty, unparseable, wrong rename, name/version missing or wrong type, duplicate key, trailing garbage) | `consumer_shapes::*` (14 cells) |
| Rule 6: formatting within a bump allowed; format-only elsewhere rejected | `formatting_inside_a_bumped_manifest_is_part_of_the_release`, `format_only_edit_to_another_manifest_is_an_ordinary_change` |
| Rule 6/7/8: author version override | `author_version_override_moves_requirements_lockfile_and_heading_together` |
| Rule 7: source-qualified edges, field and shape mutations | `release::contracts lockfile_preserves_source_qualified_edges_and_other_fields` (existing, 23 mutations) |
| Rule 7: version-qualified edges beside a same-name registry entry; external version/source change; stale or ambiguous edge | `release::contracts version_qualified_edges_follow_only_the_local_same_name_entry` |
| Rule 7: exact base and head entry per bump | `release::contracts bump_needs_its_exact_local_entry_in_both_lockfiles` |
| Rule 7: external lock entry changed; lockfile missing | `modified_external_lock_entry_is_not_a_local_version_substitution`, `release_without_a_lockfile_is_rejected` |
| Rule 8: first creation, extra release, fenced heading | `first_changelog_refuses_an_extra_release_and_ignores_fenced_headings` |
| Rule 8: insertion preserves history; historical rewrite rejected; Unreleased edits rejected | `existing_notes_survive_insertion_and_reject_historical_edits`, `edited_unreleased_notes_are_not_release_content` |
| Rule 8: reference definitions | `reference_definitions_cannot_change_historical_links` |
| Rule 8: heading must name the version (override, `v` prefix, level 3, fenced, duplicate, none) | `release::contracts release_heading_must_name_the_new_version` |
| Rule 8: offsets with CRLF and multibyte text; `changelog-section` command | `release::contracts changelog_section_offsets_survive_crlf_and_multibyte_notes`, `generated_release_and_author_notes_bind_exact_trees` |
| Rule 8: shared changelog; sorted packages | `selected_packages_cannot_share_a_changelog`, `selected_packages_are_reported_in_name_order` |

The suite covers every code in Rule 4's list: `object-unavailable`, `invalid-input`, `unsupported-path`, `invalid-version`, `ineligible-package`, `manifest-change`, `dependency-requirement`, `lockfile-change`, `changelog-change` and `no-version-bump`.

The input matrix's code-smell search over the loaders found no load-bearing `serde(default)`, `unwrap_or_default()` or parse `.ok()` that collapses a shape. Both `filter_map` uses are deliberate: manifest discovery skips non-UTF-8 tree paths, which cannot match a member glob or a string `path`, and the rehearsal walks only table-valued dependencies. TOML has no null. An absent `release` defaults to release-plz's `true`, an absent `workspace` flag means not inherited, and absent lock `dependencies` means zero edges, all as the plan states.

### Slow test found on Windows and fixed

The first Windows cross-check passed all 69 guard tests, but `rejected_release_has_a_located_reason` took 7.999 s. It looped over five separate Git fixtures, each with a CLI spawn. On macOS it took 1.07 s. `root_policy_files_stay_byte_identical` (two fixtures in a loop) took 3.65 s. Both came from `faeaa6bd4`. I split the first into the `located_rejections!` macro, which generates one test per row with the same five rows and assertions. I split the second into `root_manifest_stays_byte_identical` and `release_config_stays_byte_identical`. In the second Windows run no test reached 5 s; the slowest took 2.35 s.

### Gate results

| Check | Result |
| --- | --- |
| `just test` in `release/` (macOS, load 4.5 on 10 cores) | 79 passed, none at or above 5 s |
| `just lint` in `release/` | exit 0 |
| `just check-tier-coverage release` | 0 stranded |
| `just slow-tests fresh` | exit 0 |
| `just -f release/justfile test-version-bumps` | exit 0 in 30 min 55 s, mostly compiling the four areas from the copy's path. Lockfile delta accepted (5 local entries). Real-workspace guard: `queue/cli/Cargo.toml: ineligible-package` over 6 changed paths. queue 2/2, unchained-ai 1/1, sniff 1/1, tree-hugger 2/2 passed at the bumped versions |
| `cargo tree --locked -p release-guard -e normal` | `release` and `serde_json` directly; 144 crates in total (`gix` and parsers), with no HTTP, async runtime, or evidence-client crate |
| Dependent `evidence-client-cli` (calls `release::check`) | `cargo nextest run -p evidence-client-cli -E 'test(/release/)'`: 4 passed. Its other 86 tests do not reach the changed code |
| `just cross-check release --os windows` | 5 passed |
| `just cross-check release-guard --os windows` | first run 69 passed with one 8.0 s test (above); after the fix, 74 passed with none at or above 5 s |

### Scope calculation

- Whole working tree (the specified command): `packages: [evidence-client, evidence-client-cli, release, release-guard, repo-deps, sniff, test-toolkit, darkmatter]`, `change_class: package`. Everything except `release` and `release-guard` comes from other uncommitted work in this worktree.
- This phase's files only: `packages: [release, release-guard, test-toolkit, sniff]`, `change_class: package`. `test-toolkit` and `sniff` appear because the shared `Cargo.lock` already held other work's changes. This phase added only the `serde_json` entry under `release`.
- The gates ran because both results are non-empty.

### Notes for later phases

- The rehearsal shares the invocation's target directory, as the plan asks. Because the copy builds the same workspace packages at other versions, the next ordinary build of queue, unchained-ai, sniff, and tree-hugger in the real checkout recompiles them.
- Pre-existing or skipped: none. All gates passed after the Windows slow test was fixed.
## Phase 3

### Starting state

Commit `faeaa6bd4` already held a draft of this phase: the draft-report patch, `release_path.py update --draft-report`, a `draft-calculate` command, a short `prompts/release.md`, and a **Python** notes provider inside `release_path.py` (`_notes_input`, `_request_notes`, `_apply_draft_notes`). The protected job passed `ZAI_API_KEY` into the same step as `GITHUB_TOKEN`. Rule 16 asks for a TypeScript adapter whose key lives in one step, and the spec adds no Python modules. This phase replaced the Python provider and kept the existing release-path module as the orchestrator.

### Defect found in the committed patch

Building the patched release-plz locally (download, apply both patches, then the same `cargo test -p release_plz_core --lib -- git_only_ workspace_lock_comparison_` that `.github/actions/setup-release-plz` runs before every uncached build) failed to compile: three test-only `Diff { … }` literals in `crates/release_plz_core/src/version.rs` lacked the patch's two new fields. On a cache miss, every release job would have stopped in "Build the patched release-plz". The patch now carries a `version.rs` hunk adding them. After the fix, the upstream tests pass: 21 passed, 173 filtered. Both patches apply cleanly to a fresh archive, and the tree they produce is identical to the one that was built and tested.

The first capture from the real tool also showed that `boundaries` listed the same commit twice (the tag commit and the registry's published commit coincide). The patch now deduplicates boundaries, keeping their order. The upstream walk was unaffected.

### What was built

- **Calculation export.** `release-plz-0.4.3-draft-report.patch`: the version.rs hunk and boundary deduplication above. `setup-release-plz/action.yml`: header comment rewritten for two patches (it said "one in-repo patch"), and the version banner names both. The cache key already hashes `release-plz-0.4.3-*.patch`, so both patches are in it. Draft-report mode is used only by `draft-calculate` (protected job) and the dry run's `update --draft-report`.
- **Real-tool fixture.** `release/guard/tests/fixtures/draft-report/{report.json,edit.json}` was captured from the locally built, patched 0.4.3 over a fixed history rebuilt by `release/guard/tests/draft_content.rs`. That history has fixed identities and dates, so its commit IDs are stable. It holds a tagged package with a later change and a reverted pair (`alpha`); a never-released package (`beta`, bumped `0.1.0 → 0.1.1`); a package renamed since its tag (`delta`, `legacy/delta` → `crates/delta`); and a dependency-only selection (`gamma`, zero commits). Setting `RELEASE_DRAFT_CAPTURE=<release-plz>` recaptures it. What the real tool reported: alpha retains all three commits (the reverted pair included); delta's retained history omits the move commit and keeps its later fix; gamma exports no synthetic commit.
- **Notes adapter.** `.github/actions/draft-release-notes/{action.yml,notes.ts,notes.test.ts,package.json}`. `notes.ts draft` is the only step with `ZAI_API_KEY`. It reads the prompt from `H:prompts/release.md` (committed bytes, not the worktree), and builds each package's input from `git show --first-parent --no-ext-diff --no-textconv` of the report's commits, limited to the report's paths. Each commit must be an ancestor of H. Inputs are capped at 256 KiB, and replies at 64 KiB with a 45 s deadline, no retry, `redirect: "error"`, and no tools. Replies go through the strict loader, both the completion and its nested content. It writes `{schema_version:1,packages:[{name,source,notes?,bump?,reason?}]}` with a fixed reason per fallback. `notes.ts splice` writes notes over the reported body span, starting from the committed blob at D. Git runs with a minimal environment that never carries the key.
- **Strict JSON loader moved** to `.github/lib/strict-json/{json.ts,loader.ts}`. Constructor parameter properties became explicit fields, because Node's type stripping rejects parameter properties; behavior is unchanged. `tools/evidence-store/src/contracts/{json,loader}.ts` now re-export it, so evidence-store's imports and `instanceof` checks are unchanged. Its `tsc` typecheck passes.
- **`release_path.py draft-content --repo --head H --report [--notes] --release-guard --output`** (in the existing module). Without `--notes`, it proves HEAD is a single conforming edit of H for exactly the report's packages and emits `{schema_version:1,base,head,packages:[{name,manifest,changelog,from,to,source,bump?|reason,section{heading_start,heading_end,body_start,body_end}}],body}`. With `--notes`, it validates the notes document strictly; a missing or malformed one gives `notes-unavailable`. It requires the changed paths to equal the drafted changelogs, with each file byte-equal to the expected splice. It then amends D, which stays rooted at H, guards again, and rechecks each section. On any failure it restores D (`reset --hard`, `clean -fd`) and marks the drafted packages `notes-rejected`. An empty report requires HEAD == H and a clean tree. The description lists versions, the notes source or a plain-language fallback reason, and a blob link to each changelog at the drafted commit, plus copies of each section. Copies past 60 KiB are omitted from the end and named.
- **`draft-calculate`** now stops at the guarded deterministic commit. **`propose`** reads `content.json` and refuses one whose `base`/`head` differ from H and the checked-out draft.
- **Workflows.** `release-publication.yml`: "Calculate the draft" (no key) runs `draft-calculate` and then `draft-content`. "Draft release notes" (`continue-on-error`) runs the action with the key. "Apply the drafted notes" runs `draft-content --notes`. All three come before the App token. `release-plz.yml` dry run: a new "Guard and describe the calculated draft" step commits the calculation locally, runs `draft-content` with a locally built guard, and writes the description to the summary and `draft-content.json` to the artifact. The private report stays outside the uploaded directory.
- **Prompt** `prompts/release.md` now asks, in order, for new functionality, changed public interfaces with migration steps, and fixes, plus one suggested bump.
- **Docs and skill.** `docs/releases.md` gains a "Drafted release notes" subsection with a diagram, and its dry-run step and artifact table are updated, as is the patch description. `release/docs/guard.md` describes how the draft path uses the guard. In `.claude/skills/rust-devops/ci-cd.md`, the draft-mode sequence now names each step.

### Requirement-to-test mapping

| Requirement | Test (tier L1 unless noted) | Fidelity |
| --- | --- | --- |
| Report from the real patched tool: sorted packages, first-release bump, tagged boundary, dependency-only zero commits, renamed manifest, edit limited to release files, every OID in the rebuilt history | `release-guard::draft_content the_real_tool_report_matches_the_rebuilt_history` | F3, real tool output and real Git |
| Deterministic content: guard conforming for exactly the report, spans locate each `## [to]` heading, description lists the fallback reason and links | `deterministic_content_describes_the_guarded_calculation` | F3: Python process, real guard binary, Git |
| AI success: new commit rooted at H, only alpha's changelog changed, notes at the span, versions unchanged despite `major` suggestion, body copies | `drafted_notes_are_committed_and_never_change_versions` (Checkpoint 3 "AI-success fixture") | F3 |
| Notes that rewrite an older entry are rejected by the second guard and D is restored | `notes_that_rewrite_an_older_entry_are_rejected_by_the_guard` | F3 |
| Spliced bytes ≠ notes; extra tracked file; extra untracked file → restored | `tampered_splices!` (3 tests) | F3 |
| Absent / wrong package set / unparseable / duplicate-key notes → `notes-unavailable`, draft still produced | `unavailable_notes!` (4 tests) | F3 |
| Empty selection → no draft; dirty tree with empty selection → error, no output | `an_empty_selection_proposes_no_draft` | F3 |
| Root-manifest change / changelog-only / ineligible package → calculation error, no output | `refused_calculations!` (2) + `an_ineligible_package_is_a_calculation_error` | F3 |
| Provider success request shape (endpoint, POST, no redirect, headers, no tools, model, stream false, prompt, full messages, root commit vs empty tree, out-of-package paths excluded, key not in input) | `notes.test.ts` "draft" group | F2, real Git, injected transport |
| Per-package fallback with successful siblings, one request each and no retry | "draft" › siblings | F2 |
| Missing key (absent/empty), prompt (absent/blank), history (zero commits) → no request | "draft" › missing key… | F2 |
| HTTP 401/404, network error, timeout, `length`/`content_filter` finish, oversize, non-JSON → fixed reasons | "draft" › provider failures | F2 |
| Reply validation: 19 refused shapes (h1/h2/indented/empty/setext headings, link definition, HTML, comment, control char, empty, bad/missing bump, extra member, wrong type, null, non-JSON, duplicate key, trailing content) plus the choice-count shapes | "reply validation" group | F1 |
| Credential in patch / message / secret path / `.env` path / whole-tree path → `unsafe-input`; binary never sent; out-of-H history, missing object, oversize → fallback; ordinary code naming tokens not flagged | "input confinement" group | F2 |
| Report loader matrix: control, empty selection, duplicate key, trailing content, version, missing/null/extra, null/empty name, bad version, escaping path, short OID, wrong whole/one element, empty paths, unsorted names | "report loader" group (18 tests) | F1 at the loader's public parse |
| Splice keeps CRLF and multibyte neighbors; reads committed bytes, not the worktree; writes only AI packages; content and notes loaders refuse malformed shapes | "splice" group | F2 |
| CLI wiring: trusted prompt read from H rather than worktree; malformed report → exit 2, located, no request, no output; bad arguments/command → 2; shipped prompt asks for the required sections | "command line" group | F3 in-process `main`, real Git |
| Python notes-document loader: 17 malformed shapes plus missing file and invalid UTF-8 → `None` (fallback) | `driver.py draft_notes_documents_fall_back_on_every_malformed_shape` | F1 |
| Description: source and reason text, blob link, copies, 60 KiB cap omitting from the end, every reason has text | `driver.py draft_body_names_sources_and_caps_copies` | F1 |
| `propose` refuses a description of another commit before any write | `driver.py protected_draft_is_idempotent_and_checks_main_after_readiness` (extended) | F2 |
| Key only in the notes step; that step holds no other credential, is `continue-on-error`, and runs before the App token; inside the action only `Draft` holds the key | `ci_workflow_contracts the_notes_provider_key_reaches_only_the_notes_step` | F1 workflow text |
| Dry run describes the guarded draft without notes or key; private report outside the artifact | `the_release_dry_run_describes_the_guarded_draft_without_notes` (+ existing `the_release_dry_run_holds_no_credential`) | F1 |
| The Node suite runs in CI | `notes_adapter_groups!` (6 tests, one per `describe`) + `notes_adapter_groups_cover_the_suite` guard | F3, spawns Node |
| Upstream patch builds and its unit tests pass | `cargo test -p release_plz_core --lib -- git_only_ workspace_lock_comparison_` on the patched archive: 21 passed | real tool |

Input-matrix code-smell search over the new loaders (`notes.ts`, `_draft_notes_document`, `draft_content`): no `serde(default)`; no absence-collapsing optional. The TypeScript readers use exact member sets, and `memberOf` keeps absent distinct from `null`, which every reader refuses. No `filter_map`, `unwrap_or_default` or `.ok()` sits on a load-bearing parse. One deliberate fallback: `_draft_notes_document` turns every malformed shape into `None` (deterministic notes), because a notes failure must never block the draft (ruling `ci-ai-release-notes`). Its matrix test covers every shape. JSON has no TOML-style dotted keys; duplicate keys and trailing content are refused by both strict loaders.

### Node availability

The Rust wrapper skips a Node suite group, with a message on stderr, when `node --experimental-strip-types` is unavailable (Node older than 22.6). This mirrors how the Python driver behaves without Python. The action itself installs Node 22 with `actions/setup-node@v6`.

### Cross-OS work (Windows)

The new tests read Git objects, spawn Python and Node, and write files, so I cross-checked both packages on `build-win`.

- **Defect found and fixed (production).** `notes.ts` set `GIT_CONFIG_GLOBAL` to Node's `os.devNull`. On Windows that is `\\.\nul`, which Git for Windows refuses (`fatal: unable to access '\\.\nul': Invalid argument`), so every Git call in the adapter failed and every package would have fallen back. It now uses `NUL` on `win32`. I recorded this in the `os` skill (`windows.md`, Environment and processes).
- **Slow tests found and fixed.** The first Windows run of `release-guard` passed all 89 tests, but 9 new `draft_content` tests took 5.7–8.0 s. The first Node run passed, but `release_notes_drafting` took 9.4 s. The fixes:
  - Fixture histories are written by one `git fast-import` stream, in Rust and TypeScript, instead of `add`/`commit`/`rev-parse` per commit. The commit IDs are unchanged, and the real-tool test still matches every captured ID.
  - The notes tests take alpha's span from one `release-guard changelog-section` call instead of a second Python run, and `an_ineligible_package…` no longer builds a second history.
  - Production `draft_content` caches section reads per (commit, path, version) within one run, and `_guard` resolves both trees in one `rev-parse`.
  - Production `packageInput` proves every commit exists and is in H's history with one `git rev-list <oids>^{commit} --not H`, instead of `cat-file` plus `merge-base` per commit.
  - The provider-failure matrix calls `requestNotes` directly, with no Git fixture, since that function maps failures to reasons. Siblings and success still go through the Git pipeline.
- **After the fixes**, Windows `release-guard`: 89 passed, slowest 3.7 s. Windows `test-toolkit` (positional filters `release_notes notes_adapter notes_provider release_path_stages dry_run`): 12 passed, slowest 3.2 s. On macOS, `draft_content`'s slowest test fell from 2.0 s to about 1.0 s, and the Node suite from 3.5 s to 1.5 s.
- `just cross-check … -E '…'` failed to parse the filter on the rig: nextest's parentheses break the rig's shell layers twice. Positional name filters work.

### Completion gates

| Gate | Result |
| ---- | ------ |
| `just test` (release) | 94 passed, none at or above 5.0 s |
| `just lint` (release) | exit 0 |
| `just check-tier-coverage release` | 0 stranded |
| `just test test-toolkit` | 600 passed, 4 skipped, none at or above 5.0 s |
| `just _lint test-toolkit` | exit 0 |
| Node suite (`node --test notes.test.ts`) | 53 passed |
| `python3 scripts/ci/test_release_path.py` | 7 OK |
| `release_path` driver cases | all ok |
| darkmatter skill-scanning tests (dependent via skills) | 19 passed |
| evidence-store vitest / typecheck (loader moved) | 979 passed, 1 failure that predates this phase (`parity-fixtures.test.ts`, the same with the original loader; `scope_identity` drift from other uncommitted work) / clean |
| Patched release-plz upstream unit tests | 21 passed |
| `just test repo-deps` (selected by scope) | 1160 passed, 1 skipped, none at or above 5.0 s |
| Windows cross-check `release-guard` | 89 passed, slowest 3.7 s |
| Windows cross-check `test-toolkit` (filtered) | 12 passed, slowest 3.2 s |

Final affected scope over this phase's files (`affected_scope.py` with the 24 paths in the phase frontmatter): `change_class: package`, packages `[release-guard, repo-deps, test-toolkit, darkmatter]`. Every one has a passing gate above. `repo-deps` has no source change in this phase and its suite passed. darkmatter's selection comes from its skill-scanning tests, which passed.
## Phase 4

### Starting state

The tree held a committed first draft of this phase (from the R2 rollout commits `b20d8408b` and `cd5defd9c`): a **Python** comparison (`release_path.py comparison` / `compare_release`), the planner hook `affected_scope.py::release_comparison` / `release_diff` with `--repo`, `--release-comparison` and `--release-guard`, an optional `release_comparison` field in `schema.py` with a shallow validator, a `local_evidence.py` refusal of a carried comparison, three planner tests, and a thin `Release guard` job that ran only when the outcome was not `ordinary`. Rule 12 calls for the comparison to be an evidence-client command, so this phase ported it to Rust and removed the Python copy. It also hardened the projection and its validator, and rewired the CI check.

The working tree also holds uncommitted work from an unrelated feature (`2026-11-06-os-failure-reports`: `evidence-client/*/failure_reports*`, `report_forge.rs`, `storage/meter.rs`, ...). Phase 3's files are uncommitted too. So the working tree is **not** only this phase's changes, and the frontmatter lists below name only the files this phase touched.

The work ran as three parallel slices: the Rust comparison (evidence-client), planner/schema hardening (Python), and workflow wiring with the Python retirement.

### What was built

- **Rust comparison (Rules 11–12).** New `evidence-client/lib/src/release/comparison.rs` and the `evidence-client release comparison` subcommand. `GitHubForge` gains a separate `ReleaseForge` reader with author login, id and type, state, base ref, sha and repository id, the paginated, bounded `/commits/{sha}/pulls`, and `/users/{login}`. Classification is ordinary only when the exact App account (login, numeric id and `Bot` type) did not author the PR. An App PR that was retargeted, comes from a foreign repository or has a deleted repository is `association-mismatch`.
  - pull_request event: live head, open state, record checks, current main equal to H, and merge-base H. A missing record is retried after 2, 4 and 8 s through an injectable pause.
  - push event: exactly one App PR that landed as A, A on main's first parent chain with H strictly below it, equal final trees, and the landing topology checked over the whole range (squash `[H]`, merge `[H, head]`, or a linear rebase compared tree by tree).
  - Error mapping: a storage error is `comparison-unavailable`, a malformed or foreign record is `record-invalid`, and an absent PR head on push is fetched from `refs/pull/<n>/head`.
  - The proposal record now validates its branch.
- **Fixed a latent defect.** `AcceptedRelease::verify_and_pin` compared the forge's `refs/heads/<branch>` with the record's bare branch, so publication of an accepted release could never pass. It now compares the full ref, and a regression test covers it.
- **Planner (Rules 13–15).** `affected_scope.py`:
  - `read_release_comparison` reads the comparison strictly, with the reason set per outcome and the field set per outcome.
  - The guard runs once, and its verdict is validated by the new `schema.release_verdict_problems`.
  - `changelog_input` checks the committed candidate tree through one `git cat-file --batch`, replacing one `git show` per file.
  - `release_diff` narrows the selection: an exact-H PR selects nothing, a push range or anchor at or below H selects only its range up to H, and full, incomparable or explicit-full plans stay as they are.
  - The change inventory still reports the event's actual diff (`inventory_changes`), and the planner validates its own projection before writing it.
  - `schema.py` adds `RELEASE_COMPARISON_REASONS` and the verdict field tables, and validates per outcome. `contract.json` was regenerated and `docs/cicd/schema-versions.md` documents the field.
- **Workflow.** In `ci.yml`, the scope job runs the trusted Rust client, built from fetched main in `$RUNNER_TEMP/release-trusted`. A client failure writes an `unavailable` document instead of failing the job. The scope job exports `release_classified`.
  - The `Release guard` job runs on `always()` for classified events. It downloads only the exact plan artifact. It fails when the plan is absent, the field is missing, the plan is stale against the validated head, the projection is unusable, or the outcome is not conforming.
  - It writes an escaped Markdown summary (fields, packages, and violations with path, code and detail) and escaped `::error` annotations.
  - `ci-gate` is unchanged and still includes the job.
- **Retired.** Removed from `release_path.py`: `compare_release`, `_command_comparison`, the `comparison` subcommand, `_tree`, `GitHubForge.fetch_pull_head` and the driver case `release_comparison_requires_the_live_app_and_record`. That case's coverage is now in the Rust tests.
- **Docs and skill.** `evidence-client/docs/{release,cli,overview}.md`, `docs/releases.md` (new section "The Release guard check" with a diagram), `docs/topics/ci-cd.md`, `docs/cicd/schema-versions.md` and `.claude/skills/rust-devops/ci-cd.md`.

### Coordination note

The planner subagent stopped while it waited on its own background suite run. That run had already exited, so the agent never sent a report. I stopped it, reviewed its diff, and ran its suites myself (results below). I also fixed one problem its work caused: the real-guard test class used `@unittest.skipUnless(shutil.which("cargo"))`, which breaks the contract `no_ci_python_suite_gates_a_host_tool_outside_the_shared_guard`. It now uses `require_tools("cargo", enforced_by=CARGO_ENFORCED_BY)`.

### Requirement-to-test mapping

| Requirement | Test (L1) | Fidelity |
| --- | --- | --- |
| Record conditional create, identical replay, different bytes refused | `release_comparison::proposal_record_is_created_once_and_replays_only_identical_bytes` | F2 memory store |
| Concurrent writers, lost response | `proposal_record_concurrent_writers_agree_only_on_equal_bytes` | F2 |
| Missing, foreign, malformed record (duplicate key, 8 bad branches, unsorted, duplicate or empty packages, head equal to base) | `proposal_record_missing_reads_as_absent`, `…_of_another_repository_or_pull_request_is_refused`, `…_malformed_is_refused_on_read_and_write` | F2 |
| First-read retries of 2, 4, 8 s, then `record-missing`; record found on the second read | `comparison_retries_a_missing_record_at_2_4_and_8_seconds`, `comparison_reads_a_record_that_appears_on_the_second_read` | F2 fake forge, real Git |
| App identity (id, type, login) → ordinary with no store read | `comparison_is_ordinary_unless_the_exact_app_account_authored_it` | F2 |
| Retargeted base, foreign or deleted repository | `comparison_refuses_a_retargeted_base_or_foreign_repository` | F2 |
| Current base verified; stale base; force-pushed or closed head; record names another bot, branch or base tree; invalid record; storage unavailable; no bot login; forge errors | `comparison_verifies_the_open_draft_at_the_current_base`, `…_refuses_a_stale_base`, `…_refuses_a_force_pushed_or_closed_head`, `…_refuses_a_record_of_another_account_branch_or_base_tree`, `…_classifies_a_malformed_or_foreign_record_as_invalid`, `…_storage_unavailable_is_comparison_unavailable`, `…_without_a_bot_login_asks_nothing`, `comparison_of_an_unknown_bot_account_is_comparison_unavailable`, `comparison_of_an_absent_pull_request_is_comparison_unavailable` | F2 |
| Squash, merge and linear rebase landings; rebase with a mismatched middle tree; accepted tree mismatch; a later tip never inherits | `comparison_verifies_a_squash_landing`, `…_merge_landing`, `…_linear_rebase_tree_for_tree`, `…_refuses_a_rebase_with_a_mismatched_intermediate_tree`, `…_refuses_an_accepted_tree_that_differs_from_the_draft`, `…_never_lets_a_later_tip_inherit_the_landing` | F2 real Git |
| Push: ordinary, exactly one landed App PR, no retries, absent head fetched (also with real `git fetch` from a local origin), reads only the proposal key | `comparison_push_*`, `comparison_git_fetch_makes_the_pull_request_head_readable`, `comparison_store_reads_stay_under_the_proposal_key` | F2/F3 |
| `verify_and_pin` compares the full ref of the recorded branch | `release::reviewed_release_verify_and_pin_compares_the_full_ref_of_the_recorded_branch` | F2 |
| CLI wiring: argument errors exit 2 with empty stdout; missing login → one `unavailable` document; unreachable forge → `unavailable` | `evidence-client-cli::l1 release::comparison_*` (3 tests) | F3 spawned binary |
| Conforming PR at H..head plans zero cells for the release edit | `test_affected_scope … test_a_conforming_pull_request_at_its_base_plans_nothing_for_the_release_edit` | F2 |
| Older range touching the same manifest is kept; exact-H, older and full anchors; reopened cell and policy correction survive; full recovery and explicit full dispatch stay untrimmed | `test_an_older_push_range_keeps_its_earlier_edit_to_the_released_manifest`, `test_each_anchor_owes_only_its_range_through_the_tested_base_and_a_full_anchor_is_untrimmed`, `test_a_policy_correction_and_a_reopened_cell_survive_an_exact_anchor`, `test_a_full_recovery_and_an_explicit_full_dispatch_are_untrimmed` | F2 real Git |
| Embedded or test-read changelog → rejected `changelog-input` with its path, selection untouched | `test_an_embedded_or_test_read_changelog_rejects_and_keeps_the_selection` | F2 |
| Guard runs once; rejection keeps its violations; package mismatch; malformed guard result or comparison → unavailable with ordinary selection; unavailable keeps its reason and PR; PR base binding; ordinary changes no byte; overlay keeps the field; command keeps it on a fresh event plan | the remaining `test_*` in `ReleaseComparisonTests` (see the class) | F2 |
| Real guard end to end (tiny workspace, H and conforming A, planner subprocess) | `ReleaseGuardProjectionTests.test_a_conforming_release_edit_projects_the_real_verdict` | F3 real `release-guard` |
| A scope receipt carrying the field is refused | `test_local_evidence … test_a_receipt_carrying_a_release_comparison_is_never_reused` | F2 |
| Inventory reports the actual diff when the selection is narrowed | `test_resolved_plan … ReleaseInventoryTests.test_a_narrowed_selection_still_reports_the_actual_release_diff` | F2 |
| Schema matrix: absent allowed, null and non-object refused, required and unknown fields, head binding, per-outcome reasons, `pr`/`base`/`path` shapes, applied environments only on conforming and inside the plan, verdict presence by outcome, verdict shape (sorted packages, paths and violations, SHAs), contract carries the reasons | `test_schema … ReleaseComparisonValidationTests` (10 tests) | F1 |
| Workflow: trusted source, exact SHA, client failure tolerated, credentials confined, classified `always()` condition, exact plan only, no unplanned work | `ci_workflow_contracts::release_comparison_tools_come_from_the_trusted_main_build`, `release_comparison_binds_the_validated_head_and_survives_a_client_failure`, `release_comparison_credentials_stay_on_their_steps`, `release_guard_runs_for_classified_events_from_the_exact_plan_only` | F1 workflow text |
| Checkpoint "rejection and success with a written plan and the same projected job result" | `release_guard_verdict_and_summary_follow_the_projection` runs the real step script under bash: conforming exits 0; rejected, absent, missing, stale, unusable and unavailable exit 1 with escaped rows | F3 real script |

Input-matrix code-smell search on the new loaders (`comparison.rs`, `github.rs` release readers, `read_release_comparison`, `_release_comparison`, `release_verdict_problems`): no `serde(default)`, `unwrap_or_default` or `.ok()` on a load-bearing parse. GitHub's documented nulls (a deleted head repository, an unmerged `merged_at`) are recognized explicitly. A present `release_comparison: null` is refused.

### Slow test found on Windows and fixed

`comparison_forge_errors_are_comparison_unavailable` took 4.1 s on `build-win`, close to the 5 s bar, because it built its Git fixture twice. I split it into `comparison_of_an_unknown_bot_account_is_comparison_unavailable` and `comparison_of_an_absent_pull_request_is_comparison_unavailable`: 0.80 s each on Windows and 0.09 s on macOS.

### Completion gates

| Gate | Result |
| ---- | ------ |
| `just test` (evidence-client) | 1168 passed, 2 skipped, none at or above 5.0 s (rerun after the split) |
| `just lint` (evidence-client) | exit 0, run again after the split |
| `just check-tier-coverage evidence-client` | 0 stranded |
| `python3 scripts/ci/test_affected_scope.py` | 723 OK (226 s); release classes rerun after the tool-guard fix: 18 OK |
| `python3 scripts/ci/test_schema.py` | 234 OK |
| `python3 scripts/ci/test_resolved_plan.py` | 141 of 142; 1 failure that predates this phase (see the handoff message): the untracked os-failure-reports test reads `.github/ci/environments.json` |
| `python3 scripts/ci/test_local_evidence.py` | 38 OK |
| `python3 scripts/ci/test_release_path.py` | 7 OK |
| `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts -E 'test(release) \| test(plan_schema)'` | 62 passed |
| `ci_workflow_contracts` (whole file) | 306 passed, after the tool-guard fix |
| `just test test-toolkit` / `just _lint test-toolkit` | 604 passed, 4 skipped, none slow / exit 0 |
| `just test repo-deps` (selected by scope) | 1160 passed, 1 skipped, none slow |
| darkmatter narrowed cell (selected by the skill edit) | 2 passed |
| Windows cross-check evidence-client (`comparison proposal verify_and_pin`) | 36 passed; then 2 passed after the split |

Scope over this phase's 29 files: `change_class: package`, packages `[evidence-client, evidence-client-cli, repo-deps, test-toolkit, darkmatter]`. Every one has a passing gate above.
## Phase 5

### Starting state

Most of this phase's surface already existed from the R2 rollout commits and Phases 3–4: the protected `release-publication.yml` job (admit → `draft-calculate` → notes → `draft-content --notes` → reconcile → App token → `propose` or `publish`), `maintain_drafts`, the proposal record, `_command_publish --reviewed` reading notes from the accepted changelog, and the Rust handoff (`AcceptedRelease::read` / `verify_and_pin`, release manifest v2 `approval`, `require_review` on every CLI `authorize`). The Rust side already had tests for the pinned base, recovery after the first tag, and refusal of unreviewed or stale requests (`evidence-client/lib/tests/l1/release.rs::reviewed_release_*`, `strict_publication_refuses_unreviewed_or_stale_requests_before_the_executor`). This phase audited that path against the plan's Phase 5 list and filled the gaps.

### Gaps found and closed

- **No recheck after the draft write.** `_command_propose` checked main before opening the draft but not after writing its record. A merge landing between those two moments left a recorded draft for a stale H open until the next run. It now reads main again after `put_proposal`, and if main moved it closes the draft this run just opened and recorded (verified provenance) with a notice. The next run at the new tip calculates afresh.
- **No fixture drove the accepted publication.** The driver had no case that ran `_command_publish --reviewed`, so nothing showed that the tag targets A, that the body comes from A's changelog section under the right version heading, or that the PR description is never read. Added five cases over a real Git history whose accepted commit carries author-edited sections above older entries.
- The existing protected-draft fixture was turned into a reusable `protected_draft_world` so the new draft cases share it; the original case's assertions are unchanged.

### Requirement-to-test mapping

| Requirement | Driver case (Rust test in `ci_workflow_contracts`) | Fidelity |
| --- | --- | --- |
| Same-H rerun preserves author edits; newer merge closes the verified stale draft; late main movement prevents opening | `protected_draft_is_idempotent_and_checks_main_after_readiness` (`release_path_stages_and_recovers_reviewed_drafts`), unchanged assertions | F2 in-memory forge and store |
| Stale calculation during the provider call writes nothing; main moving after the write closes the just-opened draft and keeps its record | `protected_draft_is_closed_when_main_moves_during_or_after_its_write` (`release_draft_is_closed_when_main_moves_around_its_write`) | F2 |
| A record error leaves an unrecorded draft that a same-H rerun closes and replaces | `protected_draft_without_its_record_is_replaced_on_rerun` (`release_draft_without_its_record_is_replaced_on_rerun`) | F2 |
| Tag and body use A; author edit from the correct version heading; older entries excluded; PR not read; `--accepted-plan` passed | `accepted_release_tags_its_commit_with_the_authors_changelog_section` (`accepted_release_is_tagged_at_its_commit_with_its_changelog_notes`) | F2 real Git, release-plz and client faked at the process boundary |
| Selection mismatch, rejected comparison (embedded/read changelog), main moved, unusable tag: refused before any client or release-plz call | `accepted_release_refuses_a_changed_selection_tag_or_comparison_before_any_write` (`accepted_release_refuses_a_changed_selection_tag_or_comparison`) | F2 |
| Conflicting or no longer qualifying evidence at H: the client refuses, no release-plz call, no tag | `accepted_release_is_refused_when_the_evidence_at_its_base_no_longer_qualifies` (same name) | F2 |
| Replay after the first authorized tag: stored batch, no new comparison, tag kept, accepted notes | `accepted_release_resumes_after_its_first_tag_with_the_accepted_notes` (`accepted_release_recovery_keeps_the_accepted_notes`) | F2 |
| Ready-for-review alone (main ordinary) only maintains drafts; `changelog-input`, `record-missing`, `association-mismatch` refuse admission; a conforming merge admits publish against H's plan | `admission_publishes_only_a_merged_conforming_release` (`release_admission_publishes_only_a_merged_conforming_release`) | F2 |
| Rust: pinned base and accepted commit, full-ref branch check, recovery after first tag, unreviewed/stale refused | existing `evidence-client` L1 `release::reviewed_release_*`, `strict_publication_refuses_unreviewed_or_stale_requests_before_the_executor` | F2 memory store |
| Candidate scripts cannot return an accepted guard result; a scope receipt carrying a comparison is refused | existing `release_comparison_tools_come_from_the_trusted_main_build`, `test_local_evidence … test_a_receipt_carrying_a_release_comparison_is_never_reused` | F1/F2 |

The case-group guard `release_path_case_groups_cover_every_driver_case` covers the new group, and a `const` assert pins its length to the seven generated tests.

### Slow tests found on Windows and fixed

The first Windows cross-check ran the accepted-publication and recovery cases at 5.04 s and 5.25 s, and the refusal case at 4.77 s, on `build-win` (all under 1 s on macOS). Each selected package costs a publication clone plus several Git reads, and Windows process spawns are slow. The publication and recovery cases now select one package (a multi-package batch is already covered by `a_partial_batch_resumes_idempotently`), and the client-refusal path moved into its own case. Second run on Windows: 2.45 s, 2.50 s, 2.91 s and 1.74 s; 493 passed.

### Other notes

- **First-release history.** For a package with no earlier tag, the draft report has no boundary commits and lists commits back to the root. The notes adapter then shows a root commit against the empty tree. Nothing changed in this phase.
- **r2 contract adjustments.** None in this phase. Phase 4 made the two adjustments (proposal branch validation and the `verify_and_pin` full-ref fix).
- **Docs.** A documentation pass brought `docs/releases.md` (new "How the draft is kept current" with a diagram, admission outcomes, publication proof, and "What a version change changes on purpose"), `docs/cicd/release-planning.md` (planning from H to A), `docs/cicd/evidence-ingestion.md`, `docs/cicd/schema-versions.md` (manifest v2 `approval`), `evidence-client/docs/release.md` and the rust-devops skill up to date. It also fixed drift it found, with the code taken as correct: there are no "nightly" release runs; CI writes the candidate file through `draft-calculate` or `admit`, not `request`; a stale draft is replaced only once the new tip qualifies; the skill now names both release-plz patches.
- **No live release.** No live release and no full-scope hosted CI were triggered.

### Completion gates

| Gate | Result |
| ---- | ------ |
| Scope of this phase's files (`affected_scope.py` on them) | `packages: [repo-deps, test-toolkit, darkmatter]`, `change_class: package` |
| `just test test-toolkit` | 611 passed, 4 skipped, none at or above 5.0 s |
| `just _lint test-toolkit` | exit 0 |
| `just check-tier-coverage test-toolkit` | 0 stranded |
| `just test repo-deps` | 1160 passed, 1 skipped, none slow |
| darkmatter narrowed cell (`shipped_schema_corpus::*`, two tests) | 2 passed |
| `cargo nextest run -p test-toolkit --test ci_workflow_contracts -E 'test(release) \| test(plan_schema)'` | 68 passed (before the split; the split case passed in the full run) |
| release driver, all cases | 51 ok |
| `python3 scripts/ci/test_release_path.py` / `test_local_evidence.py` / `test_schema.py` | 7 / 38 / 234 OK |
| `just test` (release area, rehearsal) | 94 passed, none slow |
| evidence-client release, comparison and proposal L1 tests (filtered, rehearsal) | 83 passed |
| Windows cross-check test-toolkit | 493 passed, 2 skipped; the new cases are at most 2.91 s |

Not repeated here: the pre-existing `test_resolved_plan.py` failure recorded in Phase 4 belongs to the os-failure-reports feature. This phase did not touch it.

### Implementation proof

Evidence for each Summary item:

| Summary item | Evidence |
| --- | --- |
| The four version-pinned test groups pass at current and bumped versions; an opt-in local recipe reproduces the bumped run in a temporary copy | Phase 1 "Checkpoint 1" and Phase 2's `release/lib/examples/version_bump_check.rs` rehearsal (bumped run in a scratch copy; the guard rejects it for exactly `ineligible-package`) |
| The guard gives the same verdict across checkout settings, reports exact bumps and located refusals; ordinary scheduling applies outside the edit | Phase 2 `release/guard/tests/committed.rs` and `release/lib/tests/contracts.rs` (CRLF/autocrlf, dirty worktree, per-code fixtures); this phase's rehearsal run of `just test` in `release/` (94 passed) |
| CI shows the guard result on the current Release PR head; a conforming PR and its accepted commit add zero test cells; earlier work, policy corrections, contradictory evidence and explicit full runs keep their behavior | Phase 4 planner and workflow tests (`test_a_conforming_pull_request_at_its_base_plans_nothing_for_the_release_edit`, the anchor and full-run cases, `release_guard_verdict_and_summary_follow_the_projection`) |
| Fixtures exercise draft creation, author edits, stale drafts, publication handoff, deterministic fallback and partial recovery; the released text comes from A's changelog and tags target A; nothing needs a live credential | Phase 3 draft-content and notes fixtures; this phase's seven handoff cases plus `protected_draft_is_idempotent_and_checks_main_after_readiness`, and the existing `a_partial_batch_resumes_idempotently` |

Example guard verdict: the documented shape in `release/docs/guard.md` (a rejected verdict naming `crates/app/src/lib.rs` with `unsupported-path`). The real binary produced the same shape for the conforming fixture in Phase 4's `ReleaseGuardProjectionTests`.

The examples below were produced by the shipped code (`scripts/ci/test_schema.py`'s fixture builder, checked by `schema.validate_resolved_plan`, and `release_path._draft_body` / `render_inventory`):

Valid conforming projection (validator problems: []):

```json
{
 "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
 "outcome": "conforming",
 "pr": 8,
 "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
 "applied_environments": [
  "macos-latest",
  "ubuntu-latest"
 ],
 "reason": "verified",
 "verdict": {
  "schema_version": 1,
  "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "base_tree": "dddddddddddddddddddddddddddddddddddddddd",
  "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
  "outcome": "conforming",
  "packages": [
   {
    "name": "alpha",
    "manifest": "alpha/Cargo.toml",
    "changelog": "alpha/CHANGELOG.md",
    "from": "0.1.0",
    "to": "0.1.1"
   },
   {
    "name": "beta",
    "manifest": "beta/Cargo.toml",
    "changelog": "beta/CHANGELOG.md",
    "from": "1.0.0",
    "to": "1.1.0"
   }
  ],
  "paths": [
   "Cargo.lock",
   "alpha/CHANGELOG.md",
   "alpha/Cargo.toml"
  ],
  "violations": []
 }
}
```

Rejected projection (validator problems: []):

```json
{
 "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
 "outcome": "rejected",
 "pr": 8,
 "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
 "applied_environments": [],
 "reason": "guard-rejected",
 "verdict": {
  "schema_version": 1,
  "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "base_tree": "dddddddddddddddddddddddddddddddddddddddd",
  "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
  "outcome": "rejected",
  "packages": [],
  "paths": [
   "Cargo.lock",
   "alpha/CHANGELOG.md",
   "alpha/Cargo.toml"
  ],
  "violations": [
   {
    "path": "alpha/src/lib.rs",
    "code": "unsupported-path",
    "detail": "outside the edit"
   }
  ]
 }
}
```

A rejected projection that claims applied environments is refused: `malformed-receipt: resolved plan release_comparison applies an rejected comparison to the selection`

Draft description, drafted notes:

```markdown
Review the proposed versions and changelog sections before merging. The changelog sections are published as the release notes; editing this description changes nothing that is released. The suggested bump is advice; only the versions in the manifests are released.

- `git-wt-cli` `0.1.0` → `0.2.0`: AI-drafted notes, suggested minor bump ([changelog](https://github.com/yankeeinlondon/rusty-biscuit/blob/ffffffffffffffffffffffffffffffffffffffff/git-wt-cli/CHANGELOG.md))

### git-wt-cli

- Adds `wt go --print`.
```

Draft description, deterministic fallback:

```markdown
Review the proposed versions and changelog sections before merging. The changelog sections are published as the release notes; editing this description changes nothing that is released. The suggested bump is advice; only the versions in the manifests are released.

- `git-wt-cli` `0.1.0` → `0.2.0`: release-plz notes (no provider key) ([changelog](https://github.com/yankeeinlondon/rusty-biscuit/blob/ffffffffffffffffffffffffffffffffffffffff/git-wt-cli/CHANGELOG.md))

### git-wt-cli

### Bug Fixes

- fix list caption
```

Publication inventory as rendered (dry-run shape):

```markdown
### Release publication inventory

- run: `fixture`
- head: `bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb`

| Package | Tag | State | Remote tag target | Release |
| --- | --- | --- | --- | --- |
| git-wt-cli | `git-wt-cli-v0.2.0` | new | `-` | - |
```

## Review correction — 2026-11-23

The rehearsal explanation above incorrectly said none of its five bumped
packages was release-eligible. The actual configuration explicitly enables
`sniff-detection-cli`; the combined rehearsal rejects at `queue-cli`, which
is ineligible. Both explanations were corrected in place. Verification:
read the five-package `BUMPED` list and `release-plz.toml`, then ran the
shipped `release-guard check` on two temporary Git commits containing a
`sniff-detection-cli`-only version bump, matching lockfile update, and new
changelog section, using the checkout's actual `release-plz.toml`. It exited
0 with `outcome: conforming` and `sniff-detection-cli` in `packages`. This
corrects the record; it changes no eligibility rule or implementation.
