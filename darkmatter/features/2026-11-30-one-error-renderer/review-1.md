---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Malformed compose baseline YAML bypasses the shared entry renderer
      result: fixed
    - id: R1-F2
      priority: high
      description: Undeclared-property messages change published data field values
      result: fixed
    - id: R1-F3
      priority: high
      description: The terminal color test rejects the valid indexed orange warning color
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.1-sol"
recurrence: false
created: "2026-12-03T20:23:43+00:00"
spec: "2026-11-30-one-error-renderer/spec.md"
implemented: true
description: "A **feature** review of `2026-11-30-one-error-renderer/spec.md`"
feature: "2026-11-30-one-error-renderer/review-1.md"
next: "2026-11-30-one-error-renderer/review-2.md"
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-12-03T20:39:24+00:00"
---

# Review 1: One error renderer

The feature is **not production ready**. Three findings need repair: one document-error route still bypasses the renderer, one shared message change breaks the required data compatibility, and one new terminal test rejects a valid warning color. All three have a repair within the specification; none needs an author ruling.

Reviewed the implementation from its recorded starting commit, `00c8d9edb`, through `597e1a523`, including both phases, their tests, documentation, and implementation decisions. This is the first review, so there are no previous findings to verify.

## Findings

### R1-F1 — Malformed compose baseline YAML bypasses the shared entry renderer

**Priority: high. Authority: spec.** “Scope and output” includes document failures “including top-level command failures,” and “Building the records” requires reusing the CLI's existing failure diagnostics. A baseline schema supplied to validate a document is a document input. A routine YAML syntax error in that schema still produces a generic `Error:` report instead of the required rectangle entry.

**Defect class:** document-error admission recognizes selected typed errors but misses the raw YAML parser error returned by the compose baseline loader.

In darkmatter-cli, [compose_baseline](darkmatter/cli/src/commands/compose.rs) parses the baseline at lines 1484–1489. Its contextualized `serde_yaml_ng::Error` reaches [document_failure_records](darkmatter/cli/src/output/report.rs), whose admission test at lines 475–487 does not recognize it. Both the command's stderr delivery and the top-level catch therefore decline to render its existing diagnostic record.

Reproduction uses corpus case 01 as `doc.md`, in an isolated temporary directory, with this `baseline.yaml`:

~~~yaml
$schema:
  name: [
~~~

~~~sh
md compose doc.md --baseline-schema baseline.yaml
~~~

Observed exit 1, empty stdout, and:

~~~text
Error: Failed to parse baseline schema YAML: <fixture>/baseline.yaml
       ▸ did not find expected node content at line 3 column 1, while parsing a flow node
~~~

The identical command with `--output json` already produces one failure envelope with a `dm.compose.failure` diagnostic and empty stderr. The terminal route should draw that existing record as an entry. This finding does not request a new code, a more specific message, or different schema acceptance.

The bounded sweep covered the baseline loader's resolver, YAML parser, and schema-preparation failures; the terminal admission and data-delivery decisions that consume those failures; and the corresponding migrated schema, cleanup, and style routes:

| Instance | Site and shape tested | Observed result | Expected result |
|---|---|---|---|
| R1-F1.1 | Compose baseline YAML parser → stderr delivery → top-level admission; malformed YAML above | Generic error; no entry | One entry from the existing failure record |
| R1-F1.2 | Compose baseline resolver; `missing.yaml` | One `dm.input.read_failure` entry; exit 1 | Same; clean |
| R1-F1.3 | Compose schema preparation; `name: unknown_type` under `$schema` | One `dm.schema.prepare` entry; exit 1 | Same; clean |
| R1-F1.4 | `md schema validate doc.md --schema baseline.yaml`; same malformed YAML | One `dm.schema.baseline` entry on stderr | Same; clean |
| R1-F1.5 | `md clean doc.md --baseline-schema baseline.yaml`; same malformed YAML | One error entry on stderr; exit 1 | Same; clean |
| R1-F1.6 | `md render doc.md --style style.yaml`; malformed `margin: [` and a missing style file | Error entries on stderr; exit 1 | Same; clean |
| R1-F1.7 | Compose data-output sink; same malformed baseline | One JSON envelope, existing `dm.compose.failure`, empty stderr | Same; clean |

A valid baseline, `$schema: { name: string }`, was the positive control: compose succeeded and retained the corpus warning; schema validation and cleanup succeeded. Missing and invalid-type baselines were also checked on the schema-validation and cleanup routes. Raw captures are in `/tmp/renderer-review-pyv03sp_/baseline-sweep.json`.

**Recommended repair:** explicitly classify this loader's document failures for entry delivery, using the records the data path already publishes. Preserve the existing data code, message, fields, and exit status. Add an L1 command check for malformed custom-baseline YAML, paired with a valid control and the JSON route. Extending the existing classification is sufficient; a new error hierarchy is unnecessary.

### R1-F2 — Undeclared-property messages change published data field values

**Priority: high. Authority: spec.** “Scope and output” says JSON, JSON5, YAML, and TOML retain their “field values,” and the summary says the data contract stays stable. Removing escaping in the shared undeclared-property message producer changes those published values for ordinary filenames and frontmatter keys containing underscores.

**Defect class:** a terminal-presentation cleanup changes the shared record's serialized message rather than remaining a display change.

The darkmatter library's [message](darkmatter/lib/src/markdown/compose/unknown_identifiers.rs) builder at line 176 formerly escaped the path and frontmatter key before placing them in `Diagnostic.message`. This implementation removes that escaping. At the recorded base commit, the producer and its test explicitly require `doc\_under.md` and `name\_key`; current public CLI output contains `doc_under.md` and `name_key` instead. The change is acknowledged in the implementation log, but it is still a departure from the stated compatibility requirement.

Reproduction copies corpus case 01 to `doc_under.md` and runs:

~~~sh
md compose doc_under.md --output json
claudine compose doc_under.md --dry-run --json
~~~

Both current reports contain `doc_under.md` in the parsed message string, where the base producer emits `doc\_under.md`. For the key case, change the corpus's `name` field to `name_key: "{{ nmae }}"`; the message's frontmatter-key phrase changes in the same way. These are common authored names, not unusual inputs.

The sweep followed the shared producer into Darkmatter's warning projection, the four data serializers, and Claudine's dry-run projection. It also checked the distinction between display-only metadata and serialized fields:

| Instance | Site and shape tested | Observed result | Expected result |
|---|---|---|---|
| R1-F2.1 | Darkmatter message producer → compose warning → JSON, JSON5, YAML, TOML; `doc_under.md` | Path escapes removed from the published message | Preserve the base message value |
| R1-F2.2 | Same paths; frontmatter key `name_key` | Key escapes removed from the published message | Preserve the base message value |
| R1-F2.3 | Claudine dry-run JSON projection; both preceding edits | Publishes the same changed messages | Preserve its existing message values |
| R1-F2.4 | Both CLIs; original corpus content in `plain.md`, under a directory without punctuation requiring escaping | Message remains unchanged | Same; clean control |
| R1-F2.5 | Diagnostic display metadata → serialization/equality | Excerpts and display notes remain omitted and equality-neutral; focused tests pass | Same; clean |

The four Darkmatter formats use the same diagnostic wire projection, which serializes `message` directly; format quoting does not restore the old string value. The same producer change also affects Windows separators, as the implementation log notes; native Windows execution is not needed to establish the reproduced underscore case.

Captures are in `/tmp/renderer-review-pyv03sp_/message-sweep.json` and the punctuation-free control directory `/tmp/rendererreviewburduzb3control/message-sweep.json`. The base producer and its old assertion can be inspected with `git show 00c8d9edb:darkmatter/lib/src/markdown/compose/unknown_identifiers.rs`.

**Recommended repair:** restore the producer's pre-change serialized wording for this migration and keep drawing the record literally. The spec explicitly leaves existing wording cleanup outside this change. Add a compact compatibility check using a fixed underscored path and key; comparing two current routes alone cannot detect a shared change to both. No new escaping layer or expanded format matrix is necessary.

### R1-F3 — The terminal color test rejects the valid indexed orange warning color

**Priority: high. Authority: defect.** The new [Foreground::is_yellow](darkmatter/cli/tests/level2/level2_reference_report.rs) predicate at lines 74–79 omits palette index 208, while a real tmux capture of the test's existing fixture returns exactly that orange foreground. The spec explicitly asks for an orange warning marker and bar. The canonical L2 recipe therefore fails while the renderer displays the intended color.

**Defect class:** a terminal assertion accepts the truecolor form of a severity color but rejects its valid indexed-color representation.

Running `just test-l2 level2_reference_report::` in `darkmatter/` produced seven passing results and one failure, at line 276:

~~~text
level2_entry_color_follows_severity_and_a_hint_wraps_between_words
the entry at severities.md:4:5 is Indexed(208)
~~~

The existing fixture makes three references: an inserted missing hyperlink (warning), a `mailto:` reference (info), and a literal-glob missing hyperlink (error). No manufactured terminal input or production-source change was needed.

The sweep covered all three sibling severity predicates and both places each color appears, the marker and every body bar. Temporary diagnostic logging was used to inspect the same fixture and then removed:

| Instance | Site and shape tested | Observed result | Expected result |
|---|---|---|---|
| R1-F3.1 | Warning predicate; indexed tmux capture | `Indexed(208)` is rejected | Accept the valid orange representation |
| R1-F3.2 | Warning predicate; truecolor capture of the same fixture | `Rgb(255, 105, 0)` accepted; marker and every bar match | Same; clean |
| R1-F3.3 | Info predicate; same fixture | `Rgb(43, 127, 255)` accepted; marker and every bar match | Same; clean |
| R1-F3.4 | Error predicate; same fixture | `Rgb(251, 44, 54)` accepted; marker and every bar match | Same; clean |
| R1-F3.5 | Other migrated real-terminal color assertions | Search found no sibling use of this yellow predicate; the other reference-report captures passed their red-marker/bar checks | Retain those checks; clean |

The diagnostic truecolor run passed, but that does not clear the indexed-color failure: the assertion's accepted palette list still excludes the captured value. The original failure is in `/tmp/one-error-review-l2-darkmatter.log`; the all-severity capture is in `/tmp/one-error-review-l2-palette-full.log`.

**Recommended repair:** name and check the expected orange warning color, including its indexed representation, while retaining the requirement that the marker and all bars match. A small predicate correction and an in-process check for the observed indexed value are enough. Do not change the renderer to yellow or weaken the assertion to accept any foreground. Rerun the existing L2 module.

## Implementation decisions (informational)

The two requested readers independently inspected the spec and implementation log. The spec contains no additional bounded-autonomy clause; its explicit decisions already select two phases, existing report wording, one authored line, a rectangle marker, and unchanged uncoded per-file rows. The following decisions and deferrals do not require a human stop:

1. **Marker spacing:** omit the two old spacer rows in rectangle mode while retaining default icon-mode spacing. This matches the spec examples and is cheap to change.
2. **Catch points:** render compose failures locally with its warning-delivery state; render other command failures at the top-level catch. Keep shell execution, approval, and runtime failures on their own output. The internal placement is reasonable; R1-F1 identifies the missed baseline case.
3. **Denied warnings:** preserve each published record's severity. This keeps compose warnings labeled Warning, and retains the existing Error grade of denied render-style records. Deliver earlier held compose warnings before the stop, consistent with its data report.
4. **Old terminal wording:** remove redundant lifecycle-surface wording, inserted-text wording, a separately calculated directive column, the broad YAML appendix, binder prose, and the schema problem-kind word where the shared record does not carry them. Keep supplier, failure-class, property-path, reference, and data-location evidence as display notes. The spec deliberately selects existing record wording and a single source line; no request to restore those older wordings is needed.
5. **Reference evidence:** show a `failure: <class>` line whenever present, including reports whose old rows omitted it. The spec names this evidence.
6. **Standalone reference records:** retain their legacy data records and add reason, detail, supplier, and remedy only as terminal evidence. This preserves the command-specific contract.
7. **Corpus location:** compile fixtures directly from the active feature directory. The plan directs this, and no move is part of this implementation. Updating those paths remains necessary when the author later completes the feature.
8. **Retained schema source:** replace the boxed origin map with `ProblemOrigins`, retaining its map and shared source text. This supports excerpts while preserving existing default construction sites.
9. **Undeclared-property escaping:** removing old escaping makes the terminal wording easier to read. The serialized-field departure is handled by R1-F2, whose recommended repair follows the spec without needing a new decision.
10. **Live file-reference evidence:** retain known live location, remedy, event/property, resolver candidates, and failure class even where the older dry-run record lacks them. Keep dry-run JSON unchanged. The spec permits differences where a run has additional facts.
11. **Nearby-file suggestions:** retain the existing directory listing at terminal delivery, using the captured authoring directory and `FileReference` candidate plan. Moving it into the producer remains optional; the excerpt requirement forbids new source reads, not this existing suggestion lookup.
12. **Sequence fixtures:** preserve the historical Markdown inputs and add current YAML equivalents that reach the intended missing-prompt, missing-input, and missing-name mistakes. This preserves historical evidence and tests the intended behavior.
13. **Warning-only dry-run status:** keep exit 1, as implemented on the recorded base branch, rather than the older gallery's exit 2. The base `document_check` code explicitly returns 2 for errors and 1 for warnings. Preserving existing outcomes is the governing requirement. Keep real-preflight filtering of informational skipped checks; the dry-run route tests their grouped context.
14. **Excerpt presentation:** use visible control escapes, four-cell tab stops, and a clipped slice containing the caret. Fill missing host excerpts through `FindingReport::filling_excerpts`; retain a proven authored `prompt:` line without inventing a column. These are reasonable internal choices.
15. **Unavailable source text:** omit excerpts at sites that retain no authored text, including the listed `InclusionSite::new` callers, shell sources, and supplier-only locations. Do not reread files just to invent one.
16. **Test organization and timing:** split slow sequence corpus routes into separate tests without dropping assertions, and clear loaded-run timing outliers with individual measurements. The closing record provides the paired timings; no unresolved slow test was identified in that evidence or these review runs.
17. **Verification plumbing:** repair the encountered `test-slice` pipefail issue, use the supported canonical runner for the feature-bearing downstream check, and skip unrelated large consumer suites after checking API use. These choices do not need author reaffirmation.
18. **Existing differences left alone:** retain pre-existing warning omissions in failing envelopes, malformed-JSONL catch-all coding, cross-command schema verdict/code differences, and existing ignored/manual probes. These are documented as pre-existing and are outside the spec's rendering boundary. Later classification/templates, effective-value capture, and expanded cross-command agreement remain the follow-ups already identified by the spec.
19. **Environment evidence:** leave further cross-OS execution to CI. No human-only verification is required by this spec.

The implementation log's L2 success claim was qualified in place with a dated review correction describing the indexed-color failure, the truecolor control, and the WezTerm availability skip. That record correction is not an additional finding. The spec was not edited.

## Verification and coverage

The configuration input-robustness matrix does not apply: the feature changes renderers, record display metadata, and projection/delivery, rather than configuration admission. The malformed-baseline probe above tests routing of an existing parser failure.

| User-facing requirement | Strongest evidence reviewed | Assessment |
|---|---|---|
| Shared rectangle frame, severity label/code, default-header compatibility, literal authored text | L1 entry/excerpt tests and existing StatusBlock tests; L2 reference captures | Correct on exercised paths; R1-F1 is the routing exception and R1-F3 blocks the color gate |
| Corpus mistakes, real/dry behavior, successful warnings and fake-provider launch, existing exits and streams | L1 shipped-command corpus in both CLIs | Appropriate level, explicitly required by the spec; passed |
| Data envelopes, diagnostic order, empty data stderr, display metadata omitted | L1 corpus and warning-before-failure output checks; direct format sweep | Passed exercised contracts; R1-F2 identifies changed message values |
| Honest authored line, caret, tabs/wide characters, stale/supplied/inserted suppression, narrow excerpts | L1 excerpt/entry tests; L2 narrow reference captures | Appropriate coverage for the specified excerpt behavior |
| Failure emitted once before failure/finalize actions; unchanged typed handler selection | L1 lifecycle and effective-diagnostic command checks; Claudine mapping tests | Passed |
| Actual render and inline-compose routes; reference and combined report context | L1 render, combined-report, and inline-compose checks; L2 reference captures | Passed except the reported color assertion |
| Location hyperlinks and plain/NO_COLOR presentation | L1 location-link tests; recorded implementation L2 captures; reviewer L2 plain check | Reviewer WezTerm test availability-gated; earlier executed evidence retained |
| No additional source reads for excerpts | L1 `a_terminal_failure_entry_adds_no_source_reads` and retained-source projection tests | Passed |

Reviewer commands:

- Darkmatter `just test-slice 'test(/^diagnostic_entry::/) | test(/^diagnostic_excerpts::/) | test(/^error_renderer_corpus::/)'`: **43 passed**, no slow tests.
- Claudine `just test-slice 'test(/^error_renderer_corpus::/) | test(/^composition::report_diagnostics::/) | test(/^effective_diagnostic_render::/)'`: **43 passed**, no slow tests; longest corpus case 2.338 s.
- Darkmatter contract slice selecting lifecycle refusals, render-style warnings, warning-before-failure formats, source-read accounting, and combined reports: **114 passed**, no slow tests.
- Darkmatter `just test-l2 level2_reference_report::`: **failed**, 7 passing results and the R1-F3 failure; none over five seconds. The WezTerm-only case was availability-gated.
- Diagnostic L2 runs with temporary logging inspected all three severity colors; the full-module truecolor run passed its tmux checks. The logging was removed, and no production or test source edits remain.
- Direct, isolated CLI sweeps checked baseline failures, four data formats, underscored paths/keys, and the punctuation-free message control. They used the checked-out binaries and an isolated fake provider for Claudine discovery.

The implementation's full-area L1/lint and isolated timing evidence was reviewed; full suites were not duplicated for this review. No Level 3 requirement applies: the feature introduces no keyboard interaction.

## Repair

> **started at:** 2026-12-03T20:39:24+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Document-input read and parse failures with existing coded records fall through to generic stderr because terminal admission misses their untyped sources. | fixed | Admitted raw authored-input failures at their read and parse boundaries while retaining the existing error chain and record projection, including later `delta` context. The focused slice passed 149 tests without slow tests. The negative admission test keeps generic YAML, I/O, usage, and reported exits on their established routes. |
| R1-F1.1 | Malformed compose baseline YAML reaches local stderr delivery and the top-level catch exactly once as a coded entry. | fixed | The isolated CLI replay and `malformed_compose_baseline_is_a_document_failure` each found one `dm.compose.failure` entry, parser detail, exit 1, and empty stdout. The local marker prevents top-level redelivery. |
| R1-F1.2 | A missing compose baseline still renders one `dm.input.read_failure` error entry. | clean | The CLI replay matched one `dm.input.read_failure` entry and exit 1 for a missing baseline. |
| R1-F1.3 | An invalid compose baseline type still renders one `dm.schema.prepare` error entry. | clean | The CLI replay matched one `dm.schema.prepare` entry and exit 1 for `unknown_type`. |
| R1-F1.4 | Malformed YAML in schema validation still renders one `dm.schema.baseline` entry. | clean | The CLI replay matched one `dm.schema.baseline` entry and exit 1 for malformed YAML in schema validation. |
| R1-F1.5 | Malformed YAML in cleanup still renders one error entry. | clean | The CLI replay matched one `dm.compose.failure` entry and exit 1 for malformed YAML in cleanup. |
| R1-F1.6 | Malformed and missing render styles still render one error entry each. | clean | The CLI replay matched one `dm.data.malformed` entry for malformed style YAML and one `dm.input.read_failure` entry for the missing style, both exit 1. |
| R1-F1.7 | Malformed compose baseline YAML still produces one JSON envelope with the existing diagnostic and empty stderr. | clean | Parsed JSON matched the review capture field for field after replacing the temporary root. The run produced one failure value, exit 1, and empty stderr. |
| R1-F1.8 | A valid baseline still permits compose, schema validation, and cleanup. | clean | The CLI replay matched exit 0 for compose, schema validation, and cleanup. Compose emitted its one expected warning. |
| R1-F1.9 | Missing and invalid-type baselines in schema validation and cleanup retain their coded failure routes. | clean | The CLI replay matched `dm.schema.baseline` for schema validation, `dm.input.read_failure` for the missing clean baseline, and `dm.compose.failure` for its invalid type, once each. |
| R1-F1.10 | A compose baseline that fails UTF-8 decoding yields one `dm.input.read_failure` entry and retains its data fields. | fixed | `unreadable_compose_baseline_is_a_document_failure` pins one entry and the full diagnostic for invalid UTF-8. |
| R1-F1.11 | Markdown file decoding in cleanup yields one `dm.input.read_failure` entry and retains its data fields. | fixed | `unreadable_clean_file_is_a_document_failure` pins one entry, exit 1, and the existing source-null data diagnostic. |
| R1-F1.12 | Markdown stdin decoding in cleanup yields one `dm.input.read_failure` entry and retains its data fields. | fixed | `unreadable_clean_stdin_is_a_document_failure` pins one entry and the existing data diagnostic. |
| R1-F1.13 | The shared compose and render stdin reader delivers one `dm.input.read_failure` entry through the top-level catch and retains its data fields. | fixed | `unreadable_compose_stdin_is_a_document_failure` and `unreadable_render_stdin_is_a_document_failure` pin one entry and the existing data diagnostic per command. |
| R1-F1.14 | Existing typed file reads in compose, render, reference validation, and graph, and baseline reads in cleanup and schema validation, keep their coded entries for invalid UTF-8. | clean | Isolated CLI probes found exactly one `dm.input.read_failure` entry for invalid Markdown bytes on compose, render, reference validation, and graph. Invalid baseline bytes gave one `dm.schema.baseline` entry in schema validation and one `dm.compose.failure` entry in cleanup. |
| R1-F1.15 | Compose argument completion continues to handle baseline failure passively. | clean | The completion fallback discards baseline failure with `.ok()` and selects the compiled baseline without terminal delivery. The positive completion test still offers `status=custom` and reads the baseline once. |
| R1-F1.16 | Document decoding in `md hash --save` yields one coded input error entry and preserves the data record. | fixed | `unreadable_hash_save_file_is_a_document_failure` pins one entry and the unchanged data diagnostic before any save. |
| R1-F1.17 | Invalid UTF-8 on `md delta` stdin reaches stderr once as a coded entry and retains the outer context in the data record. | fixed | The base and updated stdin regressions each passed on Linux and native Windows. Each checks one `dm.input.read_failure` entry, the corresponding outer `Failed to read base file` or `Failed to read updated file` message in JSON, and empty JSON stderr. |
| R1-F1.18 | Invalid UTF-8 on `md toc` stdin reaches stderr once as a coded entry and retains its data record. | fixed | The focused CLI regression exercised `toc -` with invalid UTF-8 and checked one entry and the previous JSON fields. |
| R1-F1.19 | Invalid UTF-8 on `md hash` compute stdin reaches stderr once as a coded entry and retains its data record. | fixed | The focused CLI regression exercised `hash -` with invalid UTF-8 and checked one entry and the previous JSON fields. |
| R1-F1.20 | Invalid UTF-8 on `md get` stdin reaches stderr once as a coded entry and retains its data record. | fixed | The focused CLI regression exercised `get - name` with invalid UTF-8 and checked one entry and the previous JSON fields. |
| R1-F1.21 | Invalid UTF-8 on `md set` stdin reaches stderr once as a coded entry and retains its data record. | fixed | The focused CLI regression exercised `set - name world` with invalid UTF-8 and checked one entry and the previous JSON fields. |
| R1-F1.22 | `md rm -` retains its typed file-resolution failure. | clean | `rm -` treats `-` as a file argument and reports one existing typed no-match entry before reading input. |
| R1-F2 | Presentation changes alter message values shared by terminal output and published data. | fixed | Restored legacy escaping at the shared warning producer. The sibling sweep found no other published message that lost escaping. Darkmatter’s 72-test and Claudine’s 37-test focused slices passed, along with the native Windows compatibility cases for both CLIs and the library. |
| R1-F2.1 | Darkmatter compose preserves underscores escaped in authored paths in JSON, JSON5, YAML, and TOML messages. | fixed | The pre-fix regression failed on the filename spelling. The repaired `output_envelope::undeclared_property_message_preserves_the_published_escapes_in_each_format` parses JSON, JSON5, YAML, and TOML and finds the legacy `doc\_under.md` suffix in each. |
| R1-F2.2 | Darkmatter compose preserves underscores escaped in authored frontmatter keys in those same messages. | fixed | The same parsed-value regression requires `name\_key`, and the producer unit test separately checks the escaped key while preserving the literal identifier inside backticks. |
| R1-F2.3 | Claudine compose dry-run JSON preserves both serialized spellings. | fixed | Claudine’s focused slice passed `undeclared_property_dry_run_json_preserves_the_published_escapes`. It finds one warning with both legacy spellings, exit 1, empty stderr, and no provider launch. |
| R1-F2.4 | A punctuation-free filename and key preserve their established wording in both CLIs. | clean | Direct CLI probes matched both pre-fix punctuation-free diagnostics. The original compose corpus snapshots passed in both CLIs. |
| R1-F2.5 | Display-only excerpts and notes remain outside the diagnostic wire format and deduplication identity. | clean | `display_metadata_changes_neither_the_wire_nor_equality` passed. The wire serializer excludes display metadata and finding identity, and deduplication still uses the existing `FindingKey`. |
| R1-F2.6 | Terminal entries continue to display record text literally. | clean | The focused Darkmatter slice passed the literal-markup/control test and the underscored warning’s terminal regression. Both still draw `DiagnosticEntry` from literal text nodes. |
| R1-F2.7 | Native Windows separators retain the legacy serialized escaping, and both CLI corpus normalizers recognize the published path spelling. | fixed | The native Windows library test pins `C:\\Temp\\doc.md`. Darkmatter CLI’s native corpus and four-format wire check passed. Claudine CLI’s native corpus and JSON check also passed using the escaped fixture path aliases. |
| R1-F2.8 | Live compose, inline-compose, and sequence warning delivery and dry-run collection retain their filters and use the shared warning record wherever emitted. | clean | The live and dry compose corpus passed. Direct probes found one warning in inline-compose live and dry reports and in sequence dry-run JSON with its task trail. A successful live sequence kept its preflight filter, so it showed zero of these warnings. |
| R1-F2.9 | DMLS retains its separate static diagnostic wording and source projection. | clean | DMLS builds its advisory from `undeclared_property_message` in its expression overlay. Its L1 undeclared-property tests passed, including the one warning and separate unknown-function error. |
| R1-F2.10 | Warning selection, the deny verdict, and delivery deduplication remain based on the established codes and identities. | clean | The focused slice verified one warning for repeated reads, suppression for supplied and required names, and the deny verdict. The shared projection still bases identity and policy on code and root, independent of message text. |
| R1-F2.11 | The native Windows checkout can materialize the tree required to verify the path-message contract. | fixed | The first `build-win` run stopped on three tracked probe files with an escape sequence in their paths. No code referenced them. Removed those paths from the checkout and retained a temporary backup. The retry checked out a clean tree and reached Cargo compilation. |
| R1-F3 | A terminal assertion rejects a valid indexed representation of a severity color. | fixed | Corrected the severity predicates and compared the captured foreground of each body bar with the marker. The Darkmatter L2 module passed. Backend proof recorded seven tmux executions, and the WezTerm-only check was availability-gated. |
| R1-F3.1 | Warning marker and bars accept the captured indexed orange and share the same foreground. | fixed | The severity test accepts indexed orange 208 and 202 and rejects indexed yellow 226. Its real tmux capture passed with each warning bar matching the marker. |
| R1-F3.2 | The truecolor orange warning still passes the marker and body-bar checks. | clean | The severity test verifies the captured warning RGB `(255, 105, 0)` and rejects yellow RGB. The basic-color check retains the valid yellow downgrade. |
| R1-F3.3 | The blue info entry still passes the marker and body-bar checks. | clean | The blue predicate accepts basic 34, indexed 69, and the captured RGB `(43, 127, 255)`. The capture verifies the Info heading and its foreground. |
| R1-F3.4 | The red error entry still passes the marker and body-bar checks. | clean | The positive controls still accept basic 31, indexed 203, and the captured RGB `(251, 44, 54)`. The capture verifies the Error heading and its foreground. |
| R1-F3.5 | Other migrated terminal assertions retain their severity and marker/bar checks. | clean | The sweep found no other warning predicate. The existing reference, graph, compose, narrow-width, and plain tmux checks passed. |
| R1-F3.6 | The capture assertion rejects a body bar whose foreground differs from its marker, even if both individually resemble the expected severity. | fixed | The capture helper checks each bar for exact equality with the colored marker. All styled entries in the seven tmux cases passed. |
| R1-F3.7 | The red severity predicate rejects orange RGB and indexed foregrounds while accepting the legitimate red encodings. | fixed | The old red predicate accepted indexed 202 and RGB `(255, 105, 0)`. The new positive and negative controls assign those only to orange and retain the red cases. |

### Outcome

Cycle **complete** in 41m 4s.

Parent findings total 3. Fixed 3, already fixed 0, blocked 0, unresolved 0, disputed 0. No finding or instance IDs remain open.

- Darkmatter `just test` passed all 19,366 selected L1 tests with no slow tests.
- Claudine `just test` passed all 16,598 selected L1 assertions. `dry_run_schema_key_occurrences::a_failed_occurrence_does_not_make_the_next_one_a_cycle` took 5.162 s at a 1-minute load average of 30.45 on 16 cores. It passed in 2.858 s when run alone with `NEXTEST_TEST_THREADS=1 just test-slice 'test(=dry_run_schema_key_occurrences::a_failed_occurrence_does_not_make_the_next_one_a_cycle)'`, clearing the L1 timing gate.
- Darkmatter `env -u COLORTERM BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2 level2_reference_report::` passed with seven verified tmux runs. The WezTerm case was availability-gated.
- `just lint` and `just build` passed in Darkmatter and Claudine. `just check-tier-coverage darkmatter claudine` and `git diff --check` passed.
- `just cross-check darkmatter-cli --os windows error_renderer_corpus:: compose_unknown_identifiers:: output_envelope::undeclared_property_message_preserves_the_published_escapes_in_each_format` passed 40 tests on native Windows.
- `just cross-check darkmatter --os windows unknown_identifiers::tests:: diagnostic_entry::` passed 11 tests on native Windows.
- `just cross-check claudine-cli --os windows error_renderer_corpus::corpus_01_undeclared_property error_renderer_corpus::undeclared_property_dry_run_json_preserves_the_published_escapes` passed two tests on native Windows.
