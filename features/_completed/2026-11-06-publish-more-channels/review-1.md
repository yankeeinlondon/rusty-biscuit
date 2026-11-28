---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (medium): Registry authorization ignores a newly set prerelease flag'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-25T12:07:57-08:00
spec: 2026-11-06-publish-more-channels/spec.md
implemented: true
description: A **feature** review of `2026-11-06-publish-more-channels/spec.md`
feature: 2026-11-06-publish-more-channels/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-publish-more-channels/log.md
implemented_by: claude/opus
next: 2026-11-06-publish-more-channels/review-2.md
---

# Review 1: Publish More Channels

The implementation is not ready for production. One shared authorization check can permit registry publication after a maintainer changes a stable GitHub Release to a prerelease. The repair is small and requires no author decision.

This review covers the feature's recorded source files, workflow changes, documentation, and tests in the current worktree. Unrelated uncommitted changes were excluded. No registry writes, approval changes, commits, or rollout-ledger changes were made.

## Findings

### R1-F1 (medium): Registry authorization ignores a newly set prerelease flag

**Authority: spec/design.** The spec requires stable versions only. The implementation plan's rule 3 expressly says “reject a GitHub Release flagged as prerelease” and applies the shared check “immediately before publisher commands.” Rule 11 requires fresh authorization immediately before registry writes. Together these require the current Release flag to prevent publication, not just the flag saved before the build.

**Defect class:** a publication decision uses a saved eligibility flag despite having fetched its current value.

In the `repo-deps` distribution tooling, [authorize_write](../../scripts/ci/distribution.py) validates `selection.record["prerelease"]`, then calls [check_release_identity](../../scripts/ci/distribution.py) to fetch the current Release. That second check rejects a draft but ignores the current Release's `prerelease` flag. Its returned Release state is not used to repeat the stable-release check. Both registry publishers therefore inherit the same gap.

A maintainer can mark a Release as a prerelease while the build or installer checks are running. With a stable tag and the originally saved `prerelease: false`, the final authorization accepts the changed Release. This is unusual, so the priority is medium; it does not require malformed input or an attacker.

**Reproduction and class sweep.** Started with the existing approved `biscuit-hash-cli` selection, complete base-chain ledger, and successful supporting-run fixtures in `scripts/ci/test_distribution.py`. Changed only the current forge Release's `prerelease` flag from `false` to `true`; the saved selection, tag, proof, approvals, and ledger remained unchanged. Both flags were tested as controls through the public functions. Publisher checks used the existing generated npm payload and four wheel fixtures from `scripts/distribution/test_registry_publish.py`, with fake registry transport and a fake npm writer; nothing was published externally.

| Instance | Site | Shape/state tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | `select_release`, npm and uv | Release already flagged before preflight | Refuses both channels; stable control selects | Clean |
| R1-F1.2 | `Selection.from_json`, npm and uv | Saved flag `true` | Refuses both; saved `false` control accepts | Clean |
| R1-F1.3 | `check_release_identity` → `authorize_write`, npm and uv | Fresh flag changes to `true`, saved flag remains `false` | Authorization succeeds and returns a Release with `prerelease=True` | Refuse registry authorization |
| R1-F1.4 | `registry_publish.publish_npm` | Same changed Release, final authorization wired to the real shared guard | Exit 0, receipt `complete`, one fake publish call, just as for the stable control | No publish call; refusal receipt |
| R1-F1.5 | `registry_publish.prepare_pypi` | Same changed Release, final authorization wired to the real shared guard | Exit 0, plan `publish`, four staged wheels, just as for the stable control | Refuse and leave stage empty |
| R1-F1.6 | GitHub Release reader and `FixtureForge.release` | Boolean flag read from Release JSON | Both preserve `true` and `false`; malformed shapes are refused | Clean: the value reaches the guard correctly |

The production `registry_authorizer` supplies this shared guard to both publishers. The npm first-publish and trusted-publishing steps use the same `publish_npm` function, so neither credential route adds a protection. PyPI's upload action runs when the returned plan stages wheels; it adds no Release-state check. Post-upload reconciliation only compares package bytes. Existing archive distribution may accept prereleases by design; this repair should apply the restriction to registry writes.

The core reproduction can be repeated inside the interpreter provided by `scripts/distribution/pinned-python.sh`:

```python
import json, sys
sys.path.insert(0, "scripts/ci")
import distribution as d
import test_distribution as t

for channel, name in (("npm", t.BH_NPM), ("uv", "biscuit-hash-cli")):
    selected = t.selected(**{channel: json.dumps(name)})
    forge = t.AuthorizeForge(selected, t.runs(t.LEDGER_RUN_ID))
    policy = t.policy(t.approve(t.POLICY_TEXT, "biscuit-hash-cli",
                               **{channel: json.dumps(name)}), "main")
    main = d.MainPolicy("0" * 40, policy, t.ledger(t.ledger_text([t.bh_entry()])))
    forge.releases[selected.tag] = t.release(selected.tag, prerelease=True)
    result = d.authorize_write(selected, forge, lambda: main, channels=(channel,))
    print(channel, result.prerelease)  # Both currently print True without refusing.
```

**Input-matrix cross-check.** For the affected boolean field, both the production Release payload reader and fixture reader reject absent, explicit null, numeric, string, empty string, list, and mapping values with a field location. Valid `false` and `true` are preserved. Preflight and saved-selection validation reject valid `true` for registry channels; final authorization is the failing decision, not the parser. The shared JSON loader's duplicate-key, trailing-content, and nonfinite-value rejection tests passed. Collection-element shapes do not apply to this scalar.

**Recommended repair:** after fetching the current Release in `authorize_write`, run the registry stability check against `state.prerelease` as well as the saved selection's version/flag. Keep prerelease handling for other channels. Add a stable control and a late `false` → `true` mutation through the shared authorization check and both publisher boundaries, asserting no npm write and an empty PyPI stage. This needs no new publication mechanism or protection layer.

## Verification and coverage

`just distribution-check` passed: 736 Python tests in 34.056 seconds and 14/14 Rust `distribution_*` workflow checks. The Rust checks took 0.094 seconds overall; their longest test was 0.074 seconds. The Python runner does not report individual durations, so its aggregate duration is not evidence about every test's five-second limit. The implementer's final recorded package run reports 1,775 passing tests with none at or above five seconds. No recorded slow-test failure was found in this feature's final evidence.

| Requirement | Strongest verification reviewed | Assessment |
| --- | --- | --- |
| Scoped npm names, canonical PyPI names, duplicate destinations, stable versions, two approval snapshots | Level 1 public policy/selection tests, YAML/JSON loader cases, CLI refusal checks | Appropriate; late Release-state change is R1-F1 |
| Exact-tag npm download, checksum before extraction, platform floors/refusal, cleanup/retry, argument and status forwarding | Level 1 Node execution against real generated package and archive bytes, plus real isolated npm fixture installs | Appropriate; these concern process behavior, not terminal rendering or key encoding |
| Wheels retain executable bytes, modes, license, source, notices, metadata, tags and complete RECORD | Level 1 wheel ZIP inspection and metadata validation; real uv fixture installation | Appropriate |
| Native-library audit and unsupported-wheel refusal | Level 1 public builder refusal tests with captured audit data; recorded real build audits and native fixture install/refusal transcripts | Appropriate for implementation acceptance |
| Existing upload conflicts, exact-byte reuse, partial retries, quota pending, revocation before writes | Level 1 public publisher/authorization functions with fake transport and writer, plus recorded scripted end-to-end fixture flow | Appropriate; R1-F1 identifies the omitted current-state case |
| Credentials, dependency order, bundle recovery, dry-run isolation, receipt completeness, rollout order | Level 1 workflow checks and public bundle/receipt/ledger tests | Appropriate |
| Public exact-version installs on all four targets, bh then bf | Production jobs implemented; live acceptance explicitly pending | Operational rollout remains pending under the plan; fixture receipts are not public-registry evidence |

No feature requirement involves terminal-emulator rendering, keyboard input, mouse input, or focus. Level 2 or Level 3 terminal tests would not improve evidence for these requirements. Cross-OS evidence is left to CI and the documented hosted verification matrix, as requested.

The new Python suites are registered in `run_suites.SUITES`, whose unlisted-suite check prevents accidental omission; the distribution companion suite runs them. The Rust workflow checks are in the declared `ci_workflow_contracts` test target and the focused nextest filter executed all 14. Reviewed package/feature test placement does not introduce a stranded tier.

## Input robustness

The default contract is a located error and no dependent build, install, or publication for invalid input. Reviewed the shared field validators and their wiring through policy parsing, saved selections, bundle validation, ledger/receipt readers, registry planning, and wheel creation. Searched the changed readers for permissive `.get` defaults, discarded parse errors, empty fallbacks, and filtered collection elements. No additional realistic-input defect was established.

The intentional exceptions are explicit: absent/false policy channels disable a route; `true` expands the Cargo name; an empty selection channel map is allowed; legacy bundles and ledger entries omit registry records; receipt fields such as a missing remote digest may explicitly be null; a 404 means no registry object; an existing npm package may omit `latest`; PyPI may have no stored releases/files; a compliant audit may have an empty external-library map. Present malformed values do not silently select those defaults.

The passing suite covers shared YAML/JSON document errors, channel-name and collection field shapes, generated npm container and metadata validation, wheel audits, registry metadata, receipts, and CLI loader wiring. The finding above follows the correctly parsed flag into every registry eligibility decision rather than treating reader agreement as proof of correct publication behavior.

## Implementation decisions (informational)

The two requested independent agent reads were completed in parallel and reconciled against the spec, plan, and code. None of these decisions needs a human ruling or a later approval request. The following accounts for the implementation log's review list, including choices the plan had already specified:

1. Verify and remove the raw dist npm wrapper's checksum line before checking the GitHub asset set. The raw wrapper is kept in the registry bundle, not advertised as a Release asset. Keep this choice.
2. Preserve generated formatting scripts and entrypoints; patch only the two installer JavaScript files. These development scripts do not run on installation. Keep.
3. Reject compatibility aliases outside the four exact targets. This preserves the agreed target boundary. Keep.
4. Require Cargo's license expression to already be canonical SPDX. This keeps selection and wheel metadata comparisons exact. Keep.
5. Reject a nonempty auditwheel external-library result instead of repairing or bundling libraries. This respects the wheel-source ruling. Keep.
6. Preserve existing name validation for brew, binstall, and pending ledger entries; validate expanded boolean names too. Keep.
7. Treat verification inputs as literal destination names and empty strings as disabled. The plan already specifies this. Keep.
8. Allow a stored registry destination to disappear during recovery only when fresh selection explicitly records its revocation. Reject unrelated identity changes. Keep.
9. Pass selection JSON as the optional sixth build-script argument. This is an inexpensive internal interface. Keep.
10. Install hash-pinned wheel tools in a temporary per-build environment. Keep.
11. Locate stable-version errors at the actual input field. Keep; R1-F1 adds the missing current-Release check.
12. Apply registry rollout gates at publication time so a missing registry prerequisite does not stop other channels. Keep.
13. Collect npm receipts in Phase 2 rather than postponing them to the PyPI phase. This preserves complete evidence throughout implementation. Keep.
14. Recheck policy before every GitHub asset upload, but fetch Release/tag/proof identity once before that upload sequence. Registry writes get their own full authorization. This is within the existing asset-upload contract. Keep.
15. Fetch canonical main into the existing separate `current` checkout and validate its policy against its Cargo workspace. Keep.
16. Split npm's read-only plan and its two publication credential routes into separate workflow steps. This limits the first-publish token to its intended step. Keep.
17. Provision pinned Node/npm through setup-dist using verified upstream archives. Keep.
18. Strip inherited npm configuration, replace both config files, poll all five times after a write failure, and reserve pending status for recognized authentication errors. Keep.
19. Reject duplicate or mismatching publication/install receipts; ignore fixture and WSL2 receipts for the four native rollout cells. The candidate performs full validation after the install job's lighter status check. Keep.
20. Treat a target/host mismatch and other invalid verifier inputs as exit 2 without an install receipt. Keep.
21. Check in the genuine detect-libc archive to make npm tests offline. Keep.
22. Use uv's supported `--no-build` option in place of the plan's unsupported `--only-binary` spelling. The intended wheel-only behavior is exercised. Keep.
23. Install hash-pinned uv wheels beside the distribution interpreter and resolve uv from that location. Keep.
24. Record a failed PyPI action with none of its staged wheels visible as pending setup; preserve partial publication separately and fail a reported-successful upload whose wheels never appear. Recovery still requires exact-byte checks. Keep.
25. Produce no PyPI plan/receipt for invalid initial input; after bundle verification, write a provisional failed/partial pre-upload receipt and replace it during reconciliation. Keep.
26. Repeat PyPI authorization only when there are staged wheels to upload. No second check is needed for a no-write result. Keep.
27. Apply PyPI per-file limits to missing wheels, count yanked files in project storage, use canonical override names, and preserve partial status when a pending plan has reused wheels. Keep.
28. Treat missing uv as invalid input and a wrong version as a recorded verification failure; use offline mode only for fixtures and remove inherited Python-tool settings and credentials. Keep.
29. Use `pypi-*` job/artifact names and retain `uv` channel flags. This matches the plan and is cheap to change. Keep.

The author's existing rulings remain in effect: wrap verified release binaries rather than rebuilding with maturin, and defer crates.io while leaving `install` disabled. Claudine stays off PyPI because its Linux ALSA dependency fails the required audit; the spec explicitly allows that boundary.

Deferred operational work is recorded without treating fixture evidence as live proof:

- Publish the real bh base chain, then npm bh → bf, then PyPI bh → bf through reviewed approvals and ledger updates. Existing approvals are disabled and the ledger has no verified entries; the plan explicitly places production acceptance after implementation review.
- Run hosted verification on all four native targets before registry enablement. Local evidence lacks native Intel macOS and final native arm64 Linux verifier receipts; native x86_64 pinned-container builds also await hosted execution because the configured x86_64 rigs lack Docker. Emulated builds and fixture receipts do not replace that evidence.
- Prove the real public GitHub archive download and public registry installs during rollout. Local npm fixture installs deliberately route the archive request to bundle bytes because the Releases do not yet contain these artifacts.
- Keep WSL2 evidence beside native Linux evidence, using the same Linux artifact. Native Windows distribution remains outside this feature's scope.

No historical statement in the implementation record was established to be false by these runs, so no in-place record correction was needed. The missing late-state check is a code finding, not a reason to rewrite the spec or the implementer's historical test results.
