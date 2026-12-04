---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.1-sol"
recurrence: false
created: "2026-12-03T21:20:51+00:00"
spec: "2026-11-30-one-error-renderer/spec.md"
implemented: false
description: "A **feature** review of `2026-11-30-one-error-renderer/spec.md`"
feature: "2026-11-30-one-error-renderer/review-2.md"
previous: "2026-11-30-one-error-renderer/review-1.md"
---

# Review 2: One error renderer

The feature is **production ready** within the specification's rendering boundary. All three previous findings are verified fixed, including every child instance in the repair ledger. No new findings or decisions requiring the author were identified.

Reviewed the specification, implementation plan and log, the first review and its repair ledger, the implementation through `597e1a523`, and the current uncommitted repairs. The first review contains no human rulings. Its accepted implementation choices and the spec's exclusions remain in force: this review does not require new diagnostic classifications, rewritten existing messages, different check selection, or different cross-command verdicts.

## Previous Finding Verification

Required instances come from the first review's **Repair → Finding Ledger**, including additional routes discovered during repair. Completion claims were checked against code, rerun tests, and direct commands as detailed below.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Malformed compose baseline YAML bypasses the shared entry renderer | R1-F1.1–R1-F1.22: baseline loading, delivery boundaries, data compatibility, document decoding, stdin consumers, completion, and controls | **verified fixed** | Authored-input admission inspected; corpus and negative-admission tests rerun; 22 isolated CLI checks covered sibling routes and valid controls. All child instances are accounted for below. | Nothing |
| R1-F2 — Undeclared-property messages change published data field values | R1-F2.1–R1-F2.11: message production, four formats, both CLI consumers, literal rendering, identity, Windows spelling/normalizers, filtering, and DMLS | **verified fixed** | Restored producer tested against literal expectations; four-format and Claudine JSON regressions passed; corpus, policy, completion, and editor tests passed. Recorded Windows checks were compared with the current source. | Nothing |
| R1-F3 — The terminal color test rejects the valid indexed orange warning color | R1-F3.1–R1-F3.7: all severity predicates, valid representations, negative controls, and marker/bar agreement | **verified fixed** | Real-terminal module passed with `COLORTERM` removed and with `COLORTERM=truecolor`, each proving seven tmux executions. Executed controls accept orange 208, reject yellow and orange-as-red, and require exact marker/bar foreground equality. | Nothing |

### Document-error admission instances

The Darkmatter CLI marks failures at the authored-input read or parse boundary. Terminal admission recognizes that marker, while existing data projection still follows the original error chain, including later caller context. Negative controls continue to reject unrelated I/O and YAML errors, provider failures, usage errors, and already-reported exits.

| Child ID | Required site and shape | Verification evidence and observed result | What remains |
|---|---|---|---|
| R1-F1.1 | Compose baseline YAML parser → local delivery → top-level suppression; malformed YAML | `malformed_compose_baseline_is_a_document_failure` passed. Direct command produced one `dm.compose.failure` entry with parser detail, empty stdout, and exit 1. | Nothing |
| R1-F1.2 | Missing compose baseline | Direct command produced one `dm.input.read_failure` entry and exit 1. | Nothing |
| R1-F1.3 | Compose baseline with `name: unknown_type` | Direct command produced one `dm.schema.prepare` entry and exit 1. | Nothing |
| R1-F1.4 | Schema validation with malformed baseline YAML | Direct command produced one `dm.schema.baseline` entry and exit 1. | Nothing |
| R1-F1.5 | Cleanup with the same malformed baseline | Direct command produced one `dm.compose.failure` entry and exit 1. | Nothing |
| R1-F1.6 | Malformed render style YAML and missing style file | Direct commands produced one `dm.data.malformed` or `dm.input.read_failure` entry respectively, empty stdout, and exit 1. | Nothing |
| R1-F1.7 | Malformed compose baseline in JSON | Regression checks the complete expected diagnostic. Direct command produced one parseable failure envelope, `dm.compose.failure`, empty stderr, and exit 1. | Nothing |
| R1-F1.8 | Valid baseline control in compose, schema validation, and cleanup | All three direct commands exited 0; compose retained its expected corpus warning. | Nothing |
| R1-F1.9 | Missing and invalid-type baselines in schema validation and cleanup | Direct commands retained `dm.schema.baseline` for schema validation, `dm.input.read_failure` for missing cleanup input, and `dm.compose.failure` for invalid cleanup schema, once each. | Nothing |
| R1-F1.10 | Invalid UTF-8 compose baseline | `unreadable_compose_baseline_is_a_document_failure` passed: one entry and the complete expected JSON diagnostic. | Nothing |
| R1-F1.11 | Invalid UTF-8 Markdown file in cleanup | Corresponding regression passed, including the existing null source in data. | Nothing |
| R1-F1.12 | Invalid UTF-8 stdin in cleanup | Corresponding terminal/data regression passed. | Nothing |
| R1-F1.13 | Shared compose/render stdin reader | Both regressions passed: one `dm.input.read_failure` entry per command and unchanged JSON fields. | Nothing |
| R1-F1.14 | Typed readers: compose, render, reference validation, graph, schema baseline, cleanup baseline | Direct invalid-UTF-8 commands retained one `dm.input.read_failure` entry for each Markdown reader, `dm.schema.baseline` for schema validation, and `dm.compose.failure` for cleanup baseline decoding. | Nothing |
| R1-F1.15 | Passive baseline completion and failure fallback | Selected-baseline and completion read-once tests passed, including `a_baseline_that_cannot_load_leaves_the_compiled_one` and `a_broken_document_or_schema_leaves_the_baseline_without_a_word`. | Nothing |
| R1-F1.16 | Invalid UTF-8 document in `hash --save` | Corresponding regression passed: one entry and the unchanged JSON diagnostic before saving. | Nothing |
| R1-F1.17 | Invalid UTF-8 on either stdin side of `delta` | Both regressions passed. JSON messages retain `Failed to read base file` and `Failed to read updated file`, respectively; each terminal output contains one entry. | Nothing |
| R1-F1.18 | Invalid UTF-8 stdin in `toc` | Corresponding terminal/data regression passed. | Nothing |
| R1-F1.19 | Invalid UTF-8 stdin in hash computation | Corresponding terminal/data regression passed. | Nothing |
| R1-F1.20 | Invalid UTF-8 stdin in `get` | Corresponding terminal/data regression passed. | Nothing |
| R1-F1.21 | Invalid UTF-8 stdin in `set` | Corresponding terminal/data regression passed. | Nothing |
| R1-F1.22 | `rm -` resolves a file argument rather than reading stdin | Direct command retained one typed `dm.input.read_failure` entry and exit 1. | Nothing |

### Published-message instances

The Darkmatter library's [undeclared-property message producer](darkmatter/lib/src/markdown/compose/unknown_identifiers.rs) again escapes paths and keys before storing the published message. Both CLIs consume that shared record. The [terminal entry renderer](darkmatter/lib/src/findings/presentation/entry.rs) draws its text literally; the location line remains an independently prepared path label. The repair needs no separate unescaping layer.

| Child ID | Required site and shape | Verification evidence and observed result | What remains |
|---|---|---|---|
| R1-F2.1 | Underscored document path in JSON, JSON5, YAML, and TOML | Four-format parsed-value regression passed; each message retains `doc\_under.md`. | Nothing |
| R1-F2.2 | Underscored frontmatter key in those formats | Same regression and producer unit test retain `name\_key`; the identifier inside backticks remains literal. | Nothing |
| R1-F2.3 | Claudine dry-run JSON with both spellings | Regression passed: one warning, both escaped spellings, exit 1, empty stderr, and no provider launch. | Nothing |
| R1-F2.4 | Punctuation-free control in both CLIs | Original corpus snapshots and JSON parity checks passed against established message expectations. | Nothing |
| R1-F2.5 | Display metadata, wire fields, equality, and identity | `display_metadata_changes_neither_the_wire_nor_equality` passed. Explicit serialization excludes display data; inspected finding-key merging remains independent of it. | Nothing |
| R1-F2.6 | Literal terminal text and underscored warning | Literal markup/link/control and underscored-path tests passed. The message retains published escapes; the location line shows its path without those message escapes. | Nothing |
| R1-F2.7 | Windows separator escaping and both corpus normalizers | Producer test pins the Windows-shaped string `C:\\Temp\\doc.md` on this host too. Inspected escaped aliases and retained path normalization in both CLIs; recorded native-Windows runs cover these current assertions. | Nothing |
| R1-F2.8 | Live compose, inline-compose, sequence, and dry-run warning consumers | Compose corpus and live warning/inline/sequence slices passed. Inspected the shared projection, both compose entrypoints' emitter, dry-run collector, and sequence advisory filter. Selection remains intact and each emitted warning uses the shared producer. The existing live-sequence filter still does not promise every preview warning. | Nothing |
| R1-F2.9 | DMLS's separate static wording and source projection | All seven `undeclared_property` tests passed, including one advisory beside a separate unknown-function error. Its static message builder remains independent of the runtime path-bearing message. | Nothing |
| R1-F2.10 | Warning selection, deny verdicts, and delivery identity | Unknown-identifier and combined-report tests passed: repeated reads deduplicate, supplied/required-name filtering remains, and deny policy preserves record severity. Inspected code/key-based decisions. | Nothing |
| R1-F2.11 | Windows-materializable tree for path-contract verification | Confirmed the three control-character probe paths are deleted in the repair's working changes and are not product inputs. Recorded subsequent Windows build/test execution reached the relevant tests. | Nothing |

### Terminal-color instances

The assertions check orange warnings, blue information, and red errors without conflating their indexed or RGB representations. Every captured body bar must match its marker's foreground exactly.

| Child ID | Required site and shape | Verification evidence and observed result | What remains |
|---|---|---|---|
| R1-F3.1 | Indexed orange warning marker and bars | Required-tmux run without `COLORTERM` passed the existing fixture; executed controls accept indices 202 and 208 and reject yellow 226. | Nothing |
| R1-F3.2 | Truecolor orange warning and basic-color downgrade | Truecolor required-tmux run passed the same fixture. Controls accept `(255, 105, 0)` and basic yellow and reject RGB yellow. | Nothing |
| R1-F3.3 | Blue information marker and bars | Both captures passed; controls accept basic 34, indexed 69, and RGB `(43, 127, 255)`. | Nothing |
| R1-F3.4 | Red error marker and bars | Both captures passed; controls accept basic 31, indexed 203, and RGB `(251, 44, 54)`. | Nothing |
| R1-F3.5 | Other migrated severity assertions and report routes | Reference, graph, compose, narrow-pane, and plain-output captures passed in both runs. Bounded search found no remaining use of the old warning predicate. | Nothing |
| R1-F3.6 | Exact bar/marker foreground agreement | Inspected the equality assertion in the capture helper; all styled captures passed it. Different foregrounds cannot satisfy it even if both pass a severity predicate. | Nothing |
| R1-F3.7 | Red predicate excludes orange | Executed controls reject indexed 202 and RGB `(255, 105, 0)` as red while retaining valid red encodings. | Nothing |

## Unblocked Findings

None. No previous defect remains partially fixed, and no new sibling defect was found.

## Blocked Findings

None. No prerequisite changed or author decision is needed.

## Recurrence

None. This review verifies the previous classes as repaired and reports no recurring instance.

## Spec coverage and verification level

This work changes rendering and projection of existing records, not configuration admission. The configuration input-robustness matrix therefore does not apply. Malformed baseline and decoding probes check delivery of existing parser/read failures, without establishing new parsing rules.

| User-facing requirement | Verification level and evidence | Assessment |
|---|---|---|
| Rectangle entry per finding, recorded severity/code, default-header compatibility | L1 entry tests and 51 StatusBlock tests; L2 severity/reference captures | Meets the contract |
| Twelve corpus mistakes, established real/dry verdicts, successful warnings and fake-provider launch | L1 shipped-command corpus in both CLIs, with separate live sequence cases | Meets the spec's explicit L1 command requirement |
| Data envelopes, messages, omissions, order, empty stderr, terminal/data agreement | L1 corpus, four-format compatibility, warning-before-failure, and complete input-diagnostic checks | Meets the contract |
| Literal text and controls, honest excerpts, caret alignment, narrow widths, stale/supplied/inserted suppression | L1 entry/excerpt and mapper tests; L2 narrow reference captures | Meets the contract |
| Severity colors and marker/bar agreement; plain and NO_COLOR output | L1 component controls; L2 indexed-color and truecolor captures | Meets the contract |
| Proven location links | L1 location-link test passed; implementation's earlier executed headless-WezTerm capture retained | This review's WezTerm case was availability-gated and is not counted as a new hyperlink capture |
| Failure appears once before failure/finalize actions; typed handler selection survives | L1 lifecycle refusal, effective-diagnostic, mapper, and walker checks | Meets the contract |
| Actual render/inline-compose routes, sequence preflight context, non-document output isolation | L1 render warnings, actual inline-compose, preflight-boundary and provider-runtime controls; L2 report routes | Meets the contract |
| No extra source reads for excerpts | L1 source-read accounting and retained-source projection checks | Meets the contract |

No Level 3 requirement applies: this feature adds no keyboard, mouse, paste, or input-encoder behavior. Cross-OS execution remains CI's responsibility and is not a readiness gate for this review.

## Review commands and results

All following canonical runs passed. Every selected L1 test was below five seconds; the longest was 2.389 seconds. Selections overlap, so counts represent executions rather than distinct tests. Full filter expressions are retained in each run's log.

| Area and command selection | Result | Log |
|---|---|---|
| Darkmatter `just test-slice`: entries, excerpts, corpus, four-format compatibility, output admission | 66 passed | `/tmp/one-error-review2-darkmatter-l1.log` |
| Claudine `just test-slice`: corpus, shared mapper, effective diagnostics, error walker | 64 passed | `/tmp/one-error-review2-claudine-l1.log` |
| Darkmatter `just test-slice`: lifecycle refusals, render warnings, combined/data reports, source-read accounting, admission, undeclared properties | 143 passed | `/tmp/one-error-review2-contracts.log` |
| biscuit-terminal `just test-slice 'test(/^components::status_block::tests::/)'` | 51 passed | `/tmp/one-error-review2-status-block.log` |
| Darkmatter `just test-slice`: warning producer, DMLS undeclared properties, baseline completion | 41 passed | `/tmp/one-error-review2-producer-editor.log` |
| Claudine `just test-slice`: recovered warnings, inline-compose mismatch, inline shell preflight, sequence preflight boundaries | 52 passed | `/tmp/one-error-review2-claudine-routes.log` |
| Darkmatter `env -u COLORTERM BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2 level2_reference_report::` | Seven verified tmux executions; WezTerm availability-gated | `/tmp/one-error-review2-darkmatter-l2.log` |
| Darkmatter `COLORTERM=truecolor BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2 level2_reference_report::` | Seven verified tmux executions; WezTerm availability-gated | `/tmp/one-error-review2-darkmatter-l2-truecolor.log` |
| Root `just check-tier-coverage darkmatter claudine biscuit-terminal` | Zero stranded tests | `/tmp/one-error-review2-tier-coverage.log` |
| Isolated direct `md` probes | 22 route/control checks passed | `/tmp/one-error-review2-t55tn1gg/results.json` |
| `git diff --check` | Passed | No whitespace errors |

Confirmed the corpus/excerpt modules are declared in their consolidated L1 targets, the canonical recipes enable the command tests' fixture feature, and the real-terminal module belongs to the running L2 target. Captures used detached tmux through the canonical runner with no focus-taking input.

The repair's full-area test/build/lint, Windows, and isolated timing evidence was reviewed rather than duplicated. Its reported 5.162-second Claudine case occurred at load 30.45 on 16 cores and was cleared by the recorded 2.858-second isolated measurement, as testing policy permits. Earlier loaded outliers have paired isolated timings in the implementation log. No unresolved slow test was identified in that evidence or these review runs.

## Implementation record correction

Corrected the implementation log's frontmatter decision and Phase 1 message paragraph in place, each with a dated explanation. They still described the abandoned removal of path/key escaping as final behavior and characterized retained data escapes as wrong. The current producer and passing compatibility tests prove the repair restored those values; the spec requires preserving them. This is a record correction, not a finding or a request for human review.

The specification and its frontmatter were not changed. The previous review's `next` field points here; its repair results, `implemented`, and `implemented-by` claims remain intact.
