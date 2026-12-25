---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Uppercase HTML blocks in containers expose fenced samples as references
      result: fixed
    - id: R1-F2
      priority: low
      description: Example validation errors lose their containing path
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-10T16:33:29-08:00
spec: 2026-12-04-dmls-hot-paths/spec.md
implemented: true
description: A **fix** review of `2026-12-04-dmls-hot-paths/spec.md`
fix: 2026-12-04-dmls-hot-paths/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-10T16:45:32-08:00"
next: 2026-12-04-dmls-hot-paths/review-2.md
---

# Review 1

The fix is **not production ready**. Shared event declarations, borrowed host
inventories, and the borrowed schema walk have appropriate regression checks.
The HTML parser adapter still changes code samples during composition. There
is also a small, preexisting error-location defect in the template reader.
Neither repair requires an author decision.

Reviewed the specification, implementation plan and log, implementation
commits beginning with `9c4adcdb7`, the affected library and DMLS consumers,
Claudine's inventory consumer, documentation, and recorded measurements. Two
independent readers gathered implementation decisions in parallel before the
comparison with the specification. This is the first implementation review;
there are no previous findings to close.

## Findings

### R1-F1 — high: Uppercase HTML blocks in containers expose fenced samples as references

**Authority: spec.** “Correct differences in the adapter” and “verify the
original source slices, raw-text masking, and composition output for the edge
cases” require preserving the reference readers' behavior through the parser
switch. The same paragraph specifically requires a tag inside inactive text
to be left alone. In the Darkmatter library,
[`collect_html_nodes_from`](darkmatter/lib/src/markdown/reference/html.rs:218)
repairs an overlong raw HTML block only when `depth == 0`. Inside a list or
quote, the parser can consume a following code fence before reaching the
container's end. Its tags then become references and composition rewrites
their destinations.

Defect class: a parser adapter repairs block termination at the document root
but leaves the same termination error active inside containers.

This is ordinary Markdown an author can write while documenting an HTML
example. Put this in `sub/child.md`, with both image files present, then
compose a root document containing `::file sub/child.md`:

````markdown
> <STYLE>
> body
> </STYLE>
>
> ```html
> <img src="./sample.png">
> ```
>
> <img src="./active.png">
````

`extract_document_references` reports both PNG targets. The public
`Markdown::compose_with` result changes the fenced line to
`> <img src="sub/sample.png">`. It should retain `./sample.png` verbatim
and rewrite only the active image after the fence. The lowercase version and
the top-level uppercase version both do that correctly.

The sweep used that input, substituting the container, raw element, or fenced
tag one at a time. The following tables include the clean paths. Child IDs
identify repair-ledger rows; “sample” always means the tag inside the fence.

| Child ID | Adapter shape tested | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F1.1 | Quote, `STYLE` | Sample image becomes a reference | Sample inactive |
| R1-F1.2 | Quote, `SCRIPT` | Sample image becomes a reference | Sample inactive |
| R1-F1.3 | Quote, `PRE` | Sample image becomes a reference | Sample inactive |
| R1-F1.4 | Quote, `TEXTAREA` | Sample image becomes a reference | Sample inactive |
| R1-F1.5 | List, `STYLE` | Sample image becomes a reference | Sample inactive |
| R1-F1.6 | List, `SCRIPT` | Sample image becomes a reference | Sample inactive |
| R1-F1.7 | List, `PRE` | Sample image becomes a reference | Sample inactive |
| R1-F1.8 | List, `TEXTAREA` | Sample image becomes a reference | Sample inactive |
| R1-F1.9 | All four lowercase elements, top level, quote, and list | Only the active PNG target is collected | Same; clean |
| R1-F1.10 | All four uppercase elements, top level | Only the active PNG target is collected | Same; clean |

Every HTML classifier in `GRAPH_CLASSIFIERS` was exercised through the
public extractor using the quoted `STYLE` input. Each sample produced a
record whose span starts inside the fence:

| Child ID | Graph classifier and sample | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F1.11 | Anchor, `<a href="./sample.png">x</a>` | Extra `HtmlAnchor` | No sample record |
| R1-F1.12 | Image, `<img src="./sample.png">` | Extra `HtmlImage` | No sample record |
| R1-F1.13 | Video, `<video src="./sample.png"></video>` | Extra `HtmlVideoTag` | No sample record |
| R1-F1.14 | Audio, `<audio src="./sample.png"></audio>` | Extra `HtmlAudioTag` | No sample record |
| R1-F1.15 | Source, `<source src="./sample.png">` | Extra `HtmlSourceTag` | No sample record |
| R1-F1.16 | Iframe, `<iframe src="./sample.png"></iframe>` | Extra `HtmlIframeTag` | No sample record |
| R1-F1.17 | Script, `<script src="./sample.png"></script>` | Extra `HtmlScriptTag` | No sample record |
| R1-F1.18 | Link, `<link rel="stylesheet" href="./sample.png">` | Extra `HtmlLinkTag` | No sample record |
| R1-F1.19 | Meta, `<meta name="author" content="Ada">` | Extra `HtmlMetaTag` | No sample record |
| R1-F1.20 | Style, `<style>b {color: red}</style>` | Extra `HtmlStyleTag` | No sample record |

The next checks followed the wrongly classified records into the decisions
that consume them. They used public APIs, including separate composition
runs with `.only(&[ComposeOperation::LinkResolve])` and
`.only(&[ComposeOperation::LinkNormalization])`:

| Child ID | Consumer and shape tested | Observed result | Expected result |
| --- | --- | --- | --- |
| R1-F1.21 | `link_resolve`; each of anchor, image, video, audio, source, iframe, link, script with a relative sample destination | Each sample changes; `link_resolves_applied == 1` | Sample unchanged; 0 rewrites |
| R1-F1.22 | `normalize_links`; each of those eight kinds with an absolute sample destination | Each sample changes; `link_normalizations_applied == 1` | Sample unchanged; 0 rewrites |
| R1-F1.23 | Composition, meta and style samples | Both samples unchanged | Same; these kinds are outside `COMPOSE_CLASSIFIERS`, clean |
| R1-F1.24 | DMLS `graph::index_document`, anchor sample | One `LinkFact` from the fence | No sample link |
| R1-F1.25 | DMLS `FileFacts::from_index`, same anchor sample | Sample link retained and its target added to `candidate_keys` | Neither stored link nor candidate |
| R1-F1.26 | DMLS `graph::index_document`, image sample | One file use from the fence | No sample file use |
| R1-F1.27 | DMLS projections, the other eight HTML kinds | No links, file uses, stored links, or candidate keys | Same; kind filters exclude them, clean |
| R1-F1.28 | DMLS stored facts, image sample | No stored link or candidate | Same; file uses are not persisted by this projection, clean |
| R1-F1.29 | Public `Markdown::inline_html_image_references`, all container/raw-element combinations above | Only the active image is returned | Same; independent reader, clean |

The DMLS projection is in
[`substrate.rs`](darkmatter/dmls/src/graph/substrate.rs:249); the stored-facts
projection is in [`facts.rs`](darkmatter/dmls/src/index_store/facts.rs:41).
The extra anchor therefore survives beyond extraction into the index used
by reference queries. This is not merely a difference in an unused record.

**Recommended repair:** preserve raw-block termination inside containers in
the HTML-node adapter, retaining the original container context and source
offsets when parsing what follows. Removing the depth check and parsing a
source suffix as a fresh top-level document would lose that context. Extend
the existing uppercase composition regression and complete-record fixtures
with quoted and listed cases. Keep the fix in the shared adapter; adding
filters independently to graph extraction, composition, and indexing would
leave several policies to maintain. No change to the chosen parser, public
reference format, or index format is needed.

### R1-F2 — low: Example validation errors lose their containing path

**Authority: defect.** In the Darkmatter library,
[`normalize_example`](darkmatter/lib/src/user_events/template/schema.rs:143)
and [`cause_severity`](darkmatter/lib/src/user_events/template/schema.rs:276)
propagate `required_text(..., "code")` failures with path `code`. An author
who leaves out an example code, clears it, or temporarily gives it a YAML
non-string value gets an error at byte 4, the template's `title`, instead of
the example being edited. This already existed before the optimization; the
implementation log noticed the empty-example case and left it unresolved.

I copied the shipped `interpolate/undefined-untyped` template, changing only
`example.code`, or adding a copy of its valid example as `example.cause` and
changing that copy's `code`. Both `PreparedTemplate::parse` and
`PreparedTemplate::parse_declaration` give these public results:

| Code shape | `example.code` | `example.cause.code` |
| --- | --- | --- |
| Absent | Error path `code`, offset 4 | Error path `code`, offset 4 |
| Null | Error path `code`, offset 4 | Error path `code`, offset 4 |
| Number | Error path `code`, offset 4 | Error path `code`, offset 4 |
| List | Error path `code`, offset 4 | Error path `code`, offset 4 |
| Empty string | Error path `code`, offset 4 | Error path `code`, offset 4 |
| Invalid nonempty classification string | Error at `example.code` | Error at `example.cause.code` |

All invalid shapes are rejected; the defect is where they are reported.
The original shipped template is a passing control. The detail-only reader
accepts each edit, correctly, because it does not judge examples. Collection
element shapes do not apply to the scalar code field. The existing loader
tests cover duplicate keys, invalid/trailing YAML, second documents, and
unclosed frontmatter; this defect occurs after loading.

**Recommended repair:** qualify helper errors at both example-code readers
and locate an absent code at its containing example mapping. Carry the cause
path through recursive example normalization as well; its currently
hard-coded `example.*` paths cannot identify the nested example. Add focused
path-and-offset assertions to the existing template tests. This is a small
diagnostic correction, with no new error code or input syntax.

## Implementation decisions (informational)

All seven `decisions-for-review` entries and the other choices found by the
two readers were assessed. None needs a human stop or a later request to
approve the recommendation.

- **Count actual detail compilations:** counting the shared reader, cause
  checking, and cause-field typing exposed repeated work. The latter two
  now borrow the cache. Keep the counters and their positive controls.
- **Stage location repairs after baseline capture:** separating capture from
  behavior changes was appropriate. The YAML loader's offset is now
  preserved. The remaining unqualified example path is R1-F2. The reported
  duplicate-key message uses the loader's own coordinates while the public
  byte offset identifies the enclosing mapping; preserving that refusal is
  not itself a missed acceptance criterion.
- **Remove unused private one-kind helpers:** six private HTML wrappers were
  removed and two Markdown wrappers became test-only. Production one-kind
  readers and public accessors remain available. These are inexpensive
  internal changes; retaining unused wrappers is unnecessary.
- **Share cause-detail typing despite the plan's file list:** the small
  changes to expression typing and completion remove a third compilation
  path and preserve their results. Keep them.
- **Preserve YAML loader locations:** keeping a known parser offset improves
  author feedback and leaves the error classification unchanged. Keep it.
- **Repair raw HTML termination around the chosen parser:** keep the
  top-level repair. The decision to omit container handling is incomplete,
  as R1-F1 demonstrates; extend it within the specification's parser ruling.
- **Retain five unusual parser differences:** excess table columns,
  indented text after an incomplete table row, the last newline of an
  unclosed contained raw block, tab-related span placement, and bare-CR
  line numbering remain documented in the implementation log. These do not
  establish an additional realistic wrong-result finding in this review.
  They do not justify the independently reproduced fenced-sample defect.
- **Preserve unclosed top-level raw bodies' line endings:** this exception to
  the plan's general trimming instruction preserves the old recorded body.
  The existing regression checks verify it. Keep it.
- **Omit inter-template schema interning:** the plan explicitly authorizes
  this when fewer than one third of templates repeat a complete declaration.
  The recorded census, 6 of 158, meets that condition. Per-template sharing
  remains implemented. No author approval is needed for the authorized
  departure or removal of the historical full-catalog timing target.
- **Choose `reason` for the cold handler test:** the plan explicitly permits
  selecting a scalar field from the completed template. `native_line` was
  removed by earlier work. The replacement still verifies typed completion.
- **Place lazy facts inside the shared declaration:** the plan permits this
  ownership arrangement. Caller-supplied text gets private entries and
  embedded storage stays bounded by compiled-in templates.
- **Snapshot full records and reconstruct CRLF in tests:** source slices and
  exhaustive destructuring preserve spans that serialization omits. Fixed
  fixtures and LF storage avoid host-dependent expected files. Keep them.
- **Fix diagnostic publication selection in the changed helper:** taking
  the newest buffered publication is appropriate. The log identifies similar
  drain loops in `document_user_events`, `schema_key_diagnostics`,
  `review_cycle_schema`, `expression_call_diagnostics`,
  `host_function_diagnostics`, `required_defaults`, `object_spread_editor`,
  and `lifecycle_host_profile`. Their deferral was based on phase boundaries.
  This review does not claim those helpers verify publication order or
  report an unobserved product failure from them.
- **Use a fixed replacement tiny measurement fixture:** the plan authorizes
  it because the original fixture was not committed. The measurement report
  identifies the substitution and distinguishes inherited gains from this
  fix's gains.
- **Remove temporary measurement and comparison targets:** the retained
  fixtures, regression tests, scripts, and raw measurement outputs are the
  durable evidence. The census, fuzz comparison, and capture scaffolding
  need not remain permanent build targets.
- **Run tests without simultaneous skill publication:** publication rebuilds
  the shared CLI executable. Repeating the affected checks without that
  competing build is the appropriate response to the recorded interference.
- **Leave README overviews and update topic docs/skills:** consistent with
  repository conventions and the plan. Publication of caller skills is
  recorded. Keep it.
- **Refresh the next performance plan:** the plan authorizes updating stale
  source facts, test names, counters, shutdown checks, and validation order
  without changing that plan's decisions or scope. No additional author
  decision was identified.
- **Defer cross-OS runs until the final phase:** those runs are now recorded
  for all five affected packages. Their proof is not a readiness gate for
  this review. Separating Windows and WSL2 after contention was a useful
  diagnostic choice; it was not a production change.
- **Keep excluded work excluded:** private effective-schema ownership,
  refresh scheduling and queued edits, allocator tuning, timed CI benchmarks,
  and the template format stay outside this fix. The specification itself
  drops the proposed whole-analysis-cache measurement.

## Verification and requirement coverage

The requirements here concern pure library behavior and language-server
protocol responses. L1 is the appropriate verification level; none requires
terminal rendering, keyboard encoding, or OS input.

| Requirement | Strongest relevant evidence | Review result |
| --- | --- | --- |
| Detail selection, field order, complete schema and source independence | L1 catalog comparison with independently source-prepared templates; supplied-source and work-counter tests | Verified |
| Lazy full/facts preparation and reuse | L1 work counters with positive controls, first-use and concurrent-reader checks | Verified |
| Shared host inventories and unchanged artifact/CLI data | L1 map identity, host catalog and CLI inventory tests | Verified |
| Cold clean and guarded-handler opens, edits, reopen, typed completion | L1 in-process LSP tests, counters taken before fixture construction | Verified |
| State overrides and independent error/cause guards | L1 table identity/isolation tests and LSP completion/diagnostic cases | Verified |
| Rendered diagnostic laziness, range and payload | L1 warning publication test, selected preparation count and event payload comparison | Verified |
| One shared HTML scan and no scan without `<` | L1 work-counter tests for extraction and both composition stages | Verified for covered ordinary inputs |
| Record order, spans, IDs, CRLF, Unicode, raw text, CLI reports | L1 complete-record fixtures and CLI report baselines | Existing checks pass; container/uppercase combination missing, R1-F1 |
| Borrowed root/single-object schema walk, unions, recursion and dotted keys | L1 pointer identity and frontmatter classification tests | Verified |
| Invalid declaration and loader shapes through public readers | L1 shared matrix and CLI authoring checks | Rejection preserved; example error location needs R1-F2 |
| Local release performance targets | Recorded six-session release sample plus cold-index CPU measurement | All recorded targets met; no new timing gate imposed |

Review runs on Linux:

- 136 tests: catalog, template readers, work counters, registered error
  completion, cold sessions, and the two focused schema-walk tests; passed.
- 171 tests: HTML discovery, complete-record fixtures, and CLI reference
  report baselines; passed.
- 151 tests: HTML scanner, both link stages, known-code tables, and event
  occurrences across the library, CLI, and language server; passed.
- 20 Claudine tests: host catalog, lifecycle artifact, and `errors` command
  inventory/output comparisons; passed.
- `just user-event-catalog --check`: verified 158 embedded templates and
  172 active classifications.
- `just check-tier-coverage darkmatter`: no stranded tests.
- `md schema validate` accepted this review against `feature-review.yaml`;
  the finding inventory and metadata consistency checks also passed.

The initial combined slice was refused because it selected 292 tests, above
the recipe's 200-test limit. It was split before running. No test was skipped
to bypass a failure. The diagnostic probes deliberately printed their
observations by failing and were removed afterward; those are reproductions
of the findings, not passing regression tests. All temporary edits to source
and test files were restored. No measured review test reached 5 seconds.

New tests are declared by the existing `l1/main.rs` targets in packages with
`autotests = false`; their names remain in L1. Work-counter support is enabled
by test dependencies/features. The implementation records passing full-area
tests, lint, catalog verification, and tier coverage; this review uses focused
checks for the affected behavior rather than repeating the full-area run.

The input robustness matrix applies to the template frontmatter reader, not
to the Markdown parser adapter. The shared declaration tests exercise
absent, null, wrong-type, empty and valid envelopes; loader tests exercise
duplicate keys, trailing/invalid YAML, second documents, unclosed fences,
and quoted YAML. A source audit found no newly permissive declaration-field
fallback through `serde(default)`, `filter_map(as_str)`, `unwrap_or_default`,
or `.ok()`. Cause-type lookups retain their existing non-authoritative
fallback; full catalog verification remains the authority for malformed
embedded templates.

### Reported slow tests

These are carried from Phase 6's record, not measured on this review's Linux
host. They do not block readiness. The first combined Windows/WSL2 runs
recorded 2,193 slow results. The log supplies no individual durations for
that round. Its “Attempt 1” separated the operating systems, and “Attempt 2”
ran the remaining 19 tests separately. Neither changed code or tests: these
were diagnostic reruns, not optimization attempts under the review's
definition. The log's “alone” column is the 19-test run, not a separate
single-test process measurement for each row.

All names below are in `claudine-cli`. Times are seconds; “not recorded” is
a gap in the existing evidence, not an additional finding.

| Test | OS | Package run | Separate 19-test run |
| --- | --- | --- | --- |
| `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does` | Windows | 5.3 | 5.3 |
| `doctor::a_broken_repository_reference_without_a_claudine_file_is_a_located_error_in_both_formats` | Windows | 5.3 | 5.7 |
| `doctor::a_repaired_home_exits_zero_and_a_second_run_changes_nothing` | Windows | 5.1 | 5.7 |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | 6.2 | 7.2 |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | Windows | 5.1 | 6.6 |
| `dry_run_body_mode::removed_external_group_grammar_does_not_register` | Windows | 5.0 | 6.3 |
| `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | Windows | 5.1 | 6.3 |
| `dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | 5.7 | 6.3 |
| `dry_run_root_probe::kind_task_file::nonzero_completes` | Windows | 5.1 | 5.8 |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::finalize::matching` | Windows | 5.0 | 5.4 |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | WSL2 | 5.2 | 5.4 |
| `dry_run_body_mode::referenced_registering_group_respects_capacity` | WSL2 | 5.2 | 5.6 |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::initialize::matching` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `dry_run_task_turn_writes::a_catalog_entry_s_events_reach_the_following_sibling::start::matching` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `commands::errors::tests::inventory_equals_the_uncached_source_catalog` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `shell_options::tests::a_bypass_request_leaves_the_prompt_and_its_answers_unchanged` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `shell_options::tests::a_matching_exclusion_refuses_an_otherwise_allowed_command_in_either_state` | Windows | ≥5, exact time not recorded | <5, exact time not recorded |
| `agent_text_is_data::inline_agent_values_are_stored_as_data_and_read_back_exactly` | WSL2 | ≥5, exact time not recorded | <5, exact time not recorded |

Phase 4 also reports one unnamed Linux CLI test at 5.4 seconds while skill
publication rebuilt the executable, then 1.5 seconds without that competing
build. Its name is not recorded; the subsequent recorded full run had no
slow tests. This remains a record limitation, not a finding.

## Implementation record correction

Qualified the Phase 3 adapter-results table to say **top-level** and added a
dated note explaining the failing container case and the public APIs used to
verify it. The previous unqualified claim that uppercase raw blocks end at
the closing line was too broad. This record correction is separate from the
code defect in R1-F1. The specification and its frontmatter were not edited.

## Repair

> **started at:** 2026-12-10T16:45:32-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Uppercase HTML blocks in containers expose fenced samples as references. **Class:** a raw HTML block's extent is taken from the parser's private end rule (the opener's own lowercase closer) instead of CommonMark's (first line with any of four closers, any case), and the correction is skipped, or reparses without document context, wherever that context matters. Scan: `grep -rnE "\bParser::new(_ext)?\(\|parse_mdast\(\|to_mdast\("` over the three `src` trees (57 lines; only `reference/html.rs` was changed by this spec) | fixed | `collect_html_nodes` (`reference/html.rs`) now reparses the whole document from an equal-length copy that ends the overrun block at its closer line, at any depth; node text comes from the original. It replaces the top-level suffix reparse, which lost link definitions (R1-F1.35). Text-only patching was chosen over reparsing a suffix or filtering in consumers. Cost: one extra parse per such block (a prototype took 0.24 s for 1,000 in 37 KB), none otherwise. Tests in `reference_html_discovery` unless named otherwise: `composing_leaves_a_code_sample_after_an_uppercase_closing_tag_alone` (top level, quote, list), `baseline_contained_raw_blocks` (LF and CRLF) |
| R1-F1.1 | Quote, `STYLE`: the fenced sample is not a reference; the active image is | fixed | `quoted_uppercase_style` (LF and CRLF) |
| R1-F1.2 | Quote, `SCRIPT`: the fenced sample is not a reference; the active image is | fixed | `quoted_uppercase_script` (LF and CRLF) |
| R1-F1.3 | Quote, `PRE`: the fenced sample is not a reference; the active image is | fixed | `quoted_uppercase_pre` (LF and CRLF) |
| R1-F1.4 | Quote, `TEXTAREA`: the fenced sample is not a reference; the active image is | fixed | `quoted_uppercase_textarea` (LF and CRLF) |
| R1-F1.5 | List, `STYLE`: the fenced sample is not a reference; the active image is | fixed | `listed_uppercase_style` (LF and CRLF) |
| R1-F1.6 | List, `SCRIPT`: the fenced sample is not a reference; the active image is | fixed | `listed_uppercase_script` (LF and CRLF) |
| R1-F1.7 | List, `PRE`: the fenced sample is not a reference; the active image is | fixed | `listed_uppercase_pre` (LF and CRLF) |
| R1-F1.8 | List, `TEXTAREA`: the fenced sample is not a reference; the active image is | fixed | `listed_uppercase_textarea` (LF and CRLF) |
| R1-F1.9 | Four lowercase elements at top level, quote, and list: only the active image | clean | `lowercase_raw_blocks_leave_only_the_active_image_in_every_container` |
| R1-F1.10 | Four uppercase elements at top level: only the active image | clean | `top_level_uppercase_{style,script,pre,textarea}` |
| R1-F1.11 | `GRAPH_CLASSIFIERS` anchor: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.12 | `GRAPH_CLASSIFIERS` image: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.13 | `GRAPH_CLASSIFIERS` video: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.14 | `GRAPH_CLASSIFIERS` audio: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.15 | `GRAPH_CLASSIFIERS` source: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.16 | `GRAPH_CLASSIFIERS` iframe: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.17 | `GRAPH_CLASSIFIERS` script: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.18 | `GRAPH_CLASSIFIERS` link: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.19 | `GRAPH_CLASSIFIERS` meta: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.20 | `GRAPH_CLASSIFIERS` style: no record from the sample | fixed | `every_kind_of_tag_is_inert_in_a_fence_and_active_after_it` |
| R1-F1.21 | `link_resolve`, eight kinds: sample unchanged, 0 rewrites | fixed | `link_resolution_rewrites_the_tag_after_a_fence_not_the_sample_in_it` |
| R1-F1.22 | `normalize_links`, eight kinds: sample unchanged, 0 rewrites | fixed | `link_normalization_rewrites_the_tag_after_a_fence_not_the_sample_in_it` |
| R1-F1.23 | Composition, meta and style samples: unchanged | clean | Meta and style cases of the two tests above |
| R1-F1.24 | DMLS `graph::index_document`, anchor: no sample link | fixed | `graph::substrate::tests::a_sample_after_a_contained_raw_block_is_not_indexed_while_an_active_tag_is` |
| R1-F1.25 | DMLS `FileFacts::from_index`, anchor: no stored link or candidate key | fixed | `index_store::facts::tests::a_sample_after_a_contained_raw_block_is_neither_stored_nor_a_candidate` |
| R1-F1.26 | DMLS `graph::index_document`, image: no sample file use | fixed | `graph::substrate::tests::a_sample_after_a_contained_raw_block_is_not_indexed_while_an_active_tag_is` |
| R1-F1.27 | DMLS projections, other eight kinds: nothing from the sample | clean | `graph::substrate::tests::a_sample_after_a_contained_raw_block_is_not_indexed_while_an_active_tag_is` and `index_store::facts::tests::a_sample_after_a_contained_raw_block_is_neither_stored_nor_a_candidate` |
| R1-F1.28 | DMLS stored facts, image: no stored link or candidate | clean | `index_store::facts::tests::a_sample_after_a_contained_raw_block_is_neither_stored_nor_a_candidate` |
| R1-F1.29 | `Markdown::inline_html_image_references`, all combinations: only the active image | clean | Asserted in every test of R1-F1.1 to .10 |
| R1-F1.30 | Other containers (ordered, task, footnote, quote in list, list in quote, nested quotes and lists): the block ends at its closer line | fixed | Eight `tag_in_a_fence_after_…_raw_block` container rows |
| R1-F1.31 | Mixed-case or mismatched closer (`<style>` … `</pre>`), closer on the opener's line, CRLF, two raw blocks: same | fixed | `tag_in_a_fence_after_…` closer rows; `every_raw_block_of_a_document_ends_at_its_own_closing_line` (unit) |
| R1-F1.32 | Follower tilde fence, indented code, code span: sample inactive | fixed | `tag_in_a_tilde_fence_after_a_quoted_uppercase_block`, `tag_in_{indented,inline}_code_after_a_{quoted,listed}_uppercase_block` |
| R1-F1.33 | Follower fence holding a lowercase closer or an unclosed `<textarea>`: the active tag after the fence is still found | fixed | `tag_after_a_fence_holding_{a_lowercase_closer,an_unclosed_textarea}`, `tag_after_a_listed_fence_holding_a_lowercase_closer` |
| R1-F1.34 | Lazy continuation after the closer: the paragraph's active image is found | fixed | `tag_on_a_lazy_line_after_a_quoted_uppercase_block` |
| R1-F1.35 | Top level: a link definition on the other side of the block still resolves, so a tag in image alt text stays inert | fixed | `tag_in_alt_text_whose_definition_{precedes,follows}_an_uppercase_block` and the two quoted rows |
| R1-F1.36 | `inert_ranges` and `blank_raw_text_bodies` after a contained block: code-span closers close nothing, active tags are not masked | fixed | Unit `a_contained_raw_block_ends_before_the_code_after_it`, `masking_a_contained_raw_body_leaves_the_code_and_tags_after_it` |
| R1-F1.37 | One-kind readers (`meta_tags`, `css_imports`, `set_meta_tag`, …): the fenced sample is neither read nor rewritten | fixed | `one_kind_readers_leave_a_sample_after_a_contained_raw_block_alone`, `setting_a_meta_tag_skips_a_sample_after_a_contained_raw_block` |
| R1-F1.38 | Markdown-native link and image readers: spec keeps their parser and behavior | clean | Not changed by this spec, whose text keeps their parser, options, and behavior |
| R1-F1.39 | `user_events/template/expressions.rs` parser: rejects at the first HTML event, whatever its end | clean | Refuses any HTML at its first event, so a block's end decides nothing |
| R1-F1.40 | Unclosed contained raw block's last newline: one of the five parser differences the review accepts | clean | Unchanged by this repair; accepted under "Retain five unusual parser differences" |
| R1-F2 | Example validation errors lose their containing path. **Class:** a check that reads a nested mapping reports its field by a name that is not the field's full, unambiguous path in the author's source. Scan: `TemplateError::(schema\|typed\|new)\(` (86), helper calls (43), and path rewrites (8) in `user_events/template/` and `catalog.rs`, all read | fixed | `normalize_example` carries its mapping's path, `required_text_at` qualifies a helper's error, `validation_error` keeps the undeclared key, and `locate_all` finds dotted keys and list elements through `build_position_map` (`YamlLocations` cannot place a mapping element or a flow-mapping key). No new code or syntax |
| R1-F2.1 | `example.code` absent: path `example.code`, offset at the containing mapping | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.2 | `example.code` null: path `example.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.3 | `example.code` number: path `example.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.4 | `example.code` list: path `example.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.5 | `example.code` empty string: path `example.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.6 | `example.code` invalid classification: path `example.code`, offset at the field | clean | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts. The review's passing control |
| R1-F2.7 | `example.cause.code` absent: path `example.cause.code`, offset at the containing mapping | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.8 | `example.cause.code` null: path `example.cause.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.9 | `example.cause.code` number: path `example.cause.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.10 | `example.cause.code` list: path `example.cause.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.11 | `example.cause.code` empty string: path `example.cause.code`, offset at the field | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts |
| R1-F2.12 | `example.cause.code` invalid classification: path `example.cause.code`, offset at the field | clean | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts. The review's passing control |
| R1-F2.13 | Cause with its own `severity` and an absent, non-text, or unregistered `code`: path `example.cause.code` | fixed | `user_event_templates::an_invalid_example_code_is_located_in_its_own_mapping`: exact path and offset in both readers; the detail-only reader accepts, cause with and without its own `severity` |
| R1-F2.14 | Cause with a bad `type`, `subtype`, `kind`, `app`, `at`, or `retry_at`, or no `at`: path `example.cause.<key>` | fixed | `user_event_templates::an_invalid_example_fact_is_located_in_its_own_mapping` |
| R1-F2.15 | `example_cause_code` (`PreparedCatalog::parse`): path `example.cause.code` | fixed | `user_event_catalog::an_invalid_cause_example_code_names_its_own_field` |
| R1-F2.16 | Unknown top-level key `body`: located at that key, not after the fence | fixed | `user_event_templates::a_dotted_or_body_key_is_located_at_the_key` |
| R1-F2.17 | Dotted keys (`a.b` at top level, in `detail-usage`, in `$schema.detail`): located at that key | fixed | `user_event_templates::a_dotted_or_body_key_is_located_at_the_key` |
| R1-F2.18 | Unknown key in `example.location`, `example.detail`, or `example.cause`: located at that key | fixed | `user_event_templates::an_undeclared_or_missing_example_key_is_located` |
| R1-F2.19 | List elements (`related.1.file`, `trail.0`): located at the element | fixed | `user_event_templates::an_invalid_example_list_element_is_located` |
| R1-F2.20 | JSON Pointer escapes in a validation path are decoded | fixed | `user_event_templates::a_validation_path_is_decoded` |
| R1-F2.21 | Catalog `verify` of a cause's own title or body: names `example.cause` | fixed | `user_event_catalog::a_cause_examples_failing_message_names_the_cause` |
| R1-F2.22 | Identity, optional-null, and cause-detail checks: already qualified by their callers | clean | `user_event_templates::passive_authoring_uses_the_cause_templates_detail_contract`, strengthened to an exact path and offset |
| R1-F2.23 | Detail-only reader, `check_detail`, `compile`, `facts_schema`, title/body/directive errors: full path already | clean | Every path starts at `$schema`, `title`, or `body`; `user_event_templates::declaration_refuses_imports_slots_defaults_and_missing_closure` |
| R1-F2.24 | Live event rendering: paths name event facts, no template source applies | clean | These errors never reach `locate` |
| R1-F2.25 | A bad prefix argument reports `code`: it comes from the file path, so no source field exists | clean | The reader's caller supplies the prefix; the template has no field to name |
| R1-F2.26 | Errors read from another shipped template's `severity`: reachable only when the shipped catalog is invalid, which its verifier refuses | clean | `just user-event-catalog --check` refuses an invalid shipped template first |
| R1-F2.27 | Found late: one mapping holding both a key `a.b` and a nested `a: {b: …}`: the error is placed on one of them | clean | An error path and a `detail-usage` key spell both fields `a.b`, so either position carries the reported name |

> **inventory complete:** 68 rows

### Outcome

**Complete** in about 1 hour. Findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row is open.

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` (Linux) | 20,374 passed, 0 slow |
| `just test` in `claudine/` (Linux) | 17,839 passed, 0 slow |
| `just lint` and `just user-event-catalog --check` in `darkmatter/` | Passed; 158 templates and 172 classifications |
| `just check-tier-coverage darkmatter` | No stranded tests |
| `just cross-check` of `darkmatter`, `darkmatter-lsp`, `darkmatter-cli` on macOS | 14,492, 2,490, and 3,373 passed, 0 slow |
| The same on Windows | 14,424, 2,485, and 3,350 passed |
| The same on WSL2 | 14,489 of 14,491, 2,489, and 3,371 passed |

The cross-OS check applied because more than three packages depend on the
change and it alters text with paths and line endings. Claudine ran on Linux only.

The Windows and WSL2 runs overlapped on what is usually one machine. Two
`mermaid_text_line_numbers` tests exceeded their 2 s render budget on WSL2,
and 189 tests (60 Windows, 129 WSL2) took 5 s or more. Rerun one OS at a
time, as selected tests rather than full suites, the two failures and all
189 passed under 5 s. No slow test remains, and the two failures are
load-sensitive and unrelated to the repair.
