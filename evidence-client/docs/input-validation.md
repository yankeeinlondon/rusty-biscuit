# Input validation

This page is the map of how the evidence client rejects bad input. For every
document format it names the **loader** that turns bytes into a value, and
for every field whose value changes what the client reports or decides (a
**load-bearing field**) it names the **validator** that checks the field and
the **tests** that prove each shape of bad value is caught.

Read it before you add a field to an evidence document, add a new document,
or change a validator. A field that is not on this page has no proven
behavior for bad input, and the change that added it is unfinished.

## The robustness matrix

A field can arrive in a handful of *shapes*. The matrix is the set of cells
`{field, shape}`, each with a defined outcome and a test that observes it
through the crate's public API:

| Shape | Example, for a field that should be a list of strings |
|---|---|
| absent | the key is missing |
| explicit `null` | `"backends": null` |
| wrong type, whole field | `"backends": "tmux"` |
| wrong type, one element | `"backends": ["tmux", 1]` |
| wrong type, every element | `"backends": [1, 2]` |
| empty | `"backends": []` |

Only the shapes a field's type allows apply: a string field has no element
shapes, a number has no "empty". Document-level shapes (a duplicate key,
trailing bytes, malformed UTF-8) belong to the loader, so they are tested once
per loader, not once per field.

```mermaid
flowchart LR
    bytes[document bytes] --> loader{loader}
    loader -- refused --> lp[one located Problem]
    loader -- value --> validator{field validators}
    validator -- problems --> vp[every located Problem]
    validator -- valid --> typed[typed document]
    lp --> out[nothing launched, reused, or published]
    vp --> out
```

Each test starts from a real control document, checks that the unedited
control gives the positive result, and then edits **one** field per cell. The
cells live in tables in `evidence-client/lib/tests/l1/robustness.rs`; a cell
is cited below by its test and, in brackets, its name, for example
`robustness_cell_record_fields` [scope-null]. The frozen Python
answers in `evidence-client/tests/fixtures/parity/manifest.json` are cited as
`parity v-<case>`; they all run in
`parity::parity_validator_problem_strings_and_codes`.

## The default outcome

Unless a row below lists an exception, **an invalid shape is a located
error**: a `Problem` (or the `DocumentError::Invalid` list of them) with a
stable `code` and an RFC 6901 `pointer` to the offending value. A caller that
gets one launches no tests, reuses no cell, and publishes nothing. Every
submitted document, and every local file it references, is validated before
the first storage write. A remote object that fails validation is an explicit
invalid or unavailable result for its cell, never an empty collection.

```rust
use evidence_client::contracts::{CellIndex, Document};

let error = CellIndex::load(br#"{"kind":"cell_index","schema_version":1,"bytes":1}"#)
    .unwrap_err();
let located: Vec<_> = error.problems().iter().map(|p| (&*p.code, &*p.pointer)).collect();
assert_eq!(located, [("missing-field", "/revision"), ("missing-field", "/sha256")]);
```

Two families of validator produce those errors, with different rules:

- **Original generations** (collection 3, receipt 2, completion record 1,
  expected listing 2) are ports of `scripts/ci/schema.py` and its neighbors.
  Their problem strings, and their historical quirks, are frozen by the parity
  corpus. Where a quirk accepts a shape, this page says **frozen** and the
  outcome stays.
- **R2 documents** (cell record, command observation, attachment, cell index,
  main pointer, attachment manifest) are strict: `kind` and `schema_version`
  are read first, an unknown field is `unknown-field`, an absent required
  field is `missing-field`, and an explicit `null` is `null-field`, never
  absence. They inherit none of the original quirks.

## Loaders

| Loader | Formats | State |
|---|---|---|
| `canonical::load_strict(bytes, max_bytes)` | every JSON document: collections, receipts, proofs, R2 documents, command artifacts, and every later JSON request, plan, policy, configuration, or state document | built |
| producer JSONL recording loader | a producer's line-per-observation output | **planned** |
| JUnit XML recording loader | the report files a recording cites | **planned** |
| inspection diagnostic JSONL loader | local inspection history | **planned** |

### The strict JSON loader

`load_strict` returns one `Problem` and stops. Its codes are listed in
[contracts.md](contracts.md#loading-json). Every shape is tested once, in
`documents.rs` and by the 35 `loader` cases of the parity corpus:

| Shape | Code | Tests |
|---|---|---|
| duplicate key, root and nested | `duplicate-key` | `documents::loader_refuses_duplicate_keys_at_root_and_nested_depth`; parity `loader-duplicate-key`, `loader-duplicate-key-nested` |
| trailing or concatenated document | `trailing-content` | `documents::loader_refuses_trailing_and_concatenated_documents`; parity `loader-concatenated`, `loader-trailing-garbage` |
| malformed UTF-8, byte-order mark, empty input | `invalid-utf8`, `byte-order-mark`, `empty-document` | `documents::loader_refuses_malformed_utf8_bom_and_empty_input`; parity `loader-invalid-utf8`, `loader-overlong-utf8`, `loader-truncated-utf8`, `loader-bom`, `loader-blank` |
| raw control character, bad escape | `syntax` | `documents::loader_refuses_raw_control_characters_and_bad_escapes`; parity `loader-raw-control`, `loader-invalid-escape` |
| `NaN`, `Infinity`, a float past a double | `nonfinite-number` | `documents::loader_refuses_nonfinite_and_overflowing_numbers`; parity `loader-nan`, `loader-infinity`, `float-overflow` |
| `1` against `1.0`, large integers | accepted, lexeme kept | `documents::loader_keeps_the_integer_float_distinction`; parity `large-integers`, `floats` |
| lone and paired surrogate escapes | accepted, kept as written | `documents::loader_keeps_lone_surrogate_escapes_and_joins_pairs`; parity `lone-surrogates`, `loader-lone-surrogate-escape` |
| nesting past 1,000, input past `max_bytes` | `syntax`, `document-too-large` | `documents::loader_enforces_the_nesting_limit_without_recursion`, `documents::loader_enforces_the_caller_byte_limit_before_parsing` |
| comments, trailing commas | `syntax` | `documents::loader_refuses_comments_and_trailing_commas`; parity `loader-comment`, `loader-trailing-comma` |

The loader is wired into every public entry point that takes bytes, and each
wiring is tested once: `documents::every_new_document_loader_reports_loader_problems`
(R2 `Document::load`), `robustness_original_collection_parse_agrees_with_validation`
(`parse_collection`), `robustness_original_receipt_fields` (`parse_receipt`),
`robustness_completion_record_fields` and `robustness_expected_listing_fields`
(`proof_problems`, which reports a loader failure under the proof's own
code), and `robustness_command_artifact_bindings` (`command_artifact_problems`,
`status-unreadable`).

The embedded gate-input policy (`git_inputs::POLICY_JSON`) loads through
`GateInputPolicy::from_bytes`, on the same strict loader: duplicate keys,
trailing content, unknown members (other than `$comment`), a version other
than the integer `1`, and any list or table of the wrong shape are each a
located `invalid-policy` problem. `robustness_gate_input_policy_fields` walks
the shapes through the shared list validator and wires every other member
with one invalid shape.

### Planned loaders

These rules are decided; each loader's change adds its tests here.

- **Producer JSONL (recording).** Each non-blank line is one strict JSON
  document, and a problem names its line. Blank lines are ignored. A
  malformed line anywhere, including the last, invalidates the whole recording
  bundle.
- **JUnit XML (recording).** Tested once each: valid tool-produced XML,
  malformed and trailing XML, duplicate attributes, a forbidden DTD or
  external entity, and count and failure extraction.
- **Inspection JSONL (diagnostic).** Valid lines are kept and invalid or torn
  lines are reported explicitly. Inspection output is a diagnostic; it never
  supplies execution proof.
- **Object-store XML.** The S3 SDK decodes list responses. A malformed page or
  incomplete pagination is *unavailable*, never a complete empty listing.
- **Cargo TOML and deployment YAML** stay with the planner, release, and
  distribution loaders that already own them; new wiring extends their
  existing public-result tests rather than adding a parser here.

## Shared field validators

Fields that share a validator share its matrix. The validator's shapes are
walked once; each field wired to it then needs only its control and one
invalid shape, listed in the field map.

### Original-generation validators (`contracts::original`)

| Validator | Shapes walked | Tests |
|---|---|---|
| object shape, required and unknown fields | wrong type, empty object, absent required field, unknown field | parity `v-collection-array`, `v-collection-null`, `v-collection-empty-object`, `v-cell-empty-object`, `v-host-empty-object`, `v-cell-missing-package`, `v-collection-unknown-key`, `v-receipt-unknown-key` |
| vocabulary string (`ENVIRONMENTS`, `GATES`, `OUTCOMES`, `COMPLETIONS`, `PRODUCER_KINDS`, `REPORT_STORES`) | null, wrong type, empty, unknown | parity `v-completion-null`, `v-collection-environment-int`, `v-cell-outcome-unknown`; `robustness_original_collection_fields` [environment-null] [environment-empty] |
| 40-hex Git object ID | null, wrong type, empty, short, uppercase | parity `v-base-null`, `v-collection-tree-null`, `v-collection-head-short`, `v-collection-head-uppercase`; `robustness_original_collection_fields` [head-wrong-type] [tree-empty] |
| hex identity (8 to 64 hex, checked as `str(value)`) | null, float, boolean, list, empty, short, uppercase; **frozen**: an integer whose digits match passes | parity `v-scope-identity-null`, `-float`, `-true`, `-short`, `-uppercase`, `-int-digits`; `robustness_original_collection_fields` [scope-identity-empty] [scope-identity-list] |
| list of strings | null, wrong type, one element, mixed, every element; empty is valid | parity `v-backends-null`, `v-backends-string`, `v-backends-int-element`, `v-backends-all-invalid`, `v-failed-tests-empty`; `robustness_original_collection_fields` [cell-backends-mixed] |
| counts (`total` is the sum of the parts) | wrong type, null, empty object, missing total, negative, sum mismatch; **frozen**: booleans and floats sum, unknown keys pass | parity `v-counts-*` (12 cases) |
| non-empty string (host `os`/`kernel`, report `path`, proof strings, completion `run`/`package`) | null, wrong type, empty | parity `v-host-os-empty`, `v-host-kernel-int`, `v-report-path-empty`, `v-proof-digest-empty`; `robustness_original_collection_fields` [host-os-null]; `robustness_completion_record_fields` [package-null] [package-empty] [run-wrong-type] |
| positive integer (`attempt`) | null, zero, negative, float, string, boolean | parity `v-hosted-attempt-*`; `robustness_completion_record_fields` [attempt-null] [attempt-zero] [attempt-string] [attempt-float] |

### R2 readers (`contracts::document`)

| Reader | Shapes walked | Tests |
|---|---|---|
| `Fields::required` | absent: `missing-field`; null: `null-field` | `documents::documents_distinguish_absent_from_null`; `robustness_cell_index_and_main_pointer_fields` [sha256-absent] [sha256-null] |
| `Fields::optional` | absent: accepted; null: `null-field` | `documents::documents_distinguish_absent_from_null`, `documents::a_command_member_reads_its_own_version_first`; `robustness_command_observation_fields` [completion-null] |
| unknown member (`Fields::finish`) | `unknown-field`, at any depth | `documents::documents_refuse_unknown_fields`; `robustness_cell_record_fields` [cell-unknown-member]; `robustness_attachment_manifest_fields` [blob-unknown-field] |
| `kind`, then `schema_version` | absent kind or version: `missing-field`; null or other kind: `wrong-kind`; any other version, null included: `DocumentError::Incompatible` before any field | `documents::documents_read_their_version_before_any_field`; `robustness_cell_index_and_main_pointer_fields` [kind-null] [kind-absent] |
| `string` | wrong type, empty, lone surrogate | `robustness_cell_index_and_main_pointer_fields` [revision-wrong-type] [revision-empty] [revision-lone-surrogate] |
| `sha256` | wrong type, empty, uppercase, short, long, non-hex | `documents::wrapper_digests_are_strict_sha256_strings` |
| `git_object` | wrong type, empty, uppercase | `robustness_cell_index_and_main_pointer_fields` [head-wrong-type] [head-empty] [head-uppercase] |
| `hex_identity` | an integer of hex-looking digits, empty | `robustness_command_observation_fields` [gate-input-identity-integer] [gate-input-identity-empty] |
| `count` | negative, float, boolean, string, past `u64` | `documents::wrapper_digests_are_strict_sha256_strings` |
| `positive` | zero, string | `robustness_cell_record_fields` [repository-id-zero] [repository-id-string] |
| `one_of` | empty, wrong type, unknown | `robustness_cell_record_fields` [cell-environment-empty] [cell-environment-wrong-type] [cell-gate-unknown] |
| `array` | null, wrong type, one element, every element; empty is valid unless the field says otherwise; no element is filtered away | `robustness_attachment_manifest_fields` [attachments-null] [attachments-wrong-type] [attachments-mixed] [attachments-all-invalid] [attachments-empty] |
| `sorted_strings` | unsorted, duplicate, one element, every element | `robustness_command_observation_fields` [target-kinds-unsorted] [target-kinds-mixed] [target-kinds-all-invalid] [dependents-duplicate] |
| `nested` | wrong type | `robustness_cell_record_fields` [cell-wrong-type] |

## Field-to-validator map

Pointers are relative to the document named in each heading. *Control* means
the field's positive control is the unedited fixture of that test.

### Original evidence

Controls: `tests/fixtures/parity/v-control-hosted.json` (collection),
`v-receipt-control.json` (receipt), and
`tests/fixtures/hosted-cell/{completion/completion.json, junit/expected-L1.json}`
(proof documents, bound to the hosted-cell observation).

#### Collection (`validate_collection`, `parse_collection`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/schema_version` | `is_version` (integer 3) | any other value is `unknown-schema-version` | parity `v-collection-version-2`, `-float`, `-null`, `-string`, `-true` |
| `/environment` | vocabulary | | parity `v-collection-environment-unknown`, `v-collection-missing-environment` |
| `/head`, `/tree` | Git object ID | | parity `v-collection-head-short`, `v-collection-tree-null` |
| `/observations` | list | **empty is valid: no proof** | parity `v-collection-observations-null`, `-object`, `-all-invalid`, `collection-empty`; `robustness_original_collection_fields` [observations-mixed] [observations-empty] |
| `/observations/{i}` | observation | | parity `v-collection-observation-null`, `-scalar`, `-empty-object`, `v-graph-*` |

#### Version-4 note collection (`parse_note_collection`)

The members it shares with version 3 follow the table above. All tests are in
`tests/l1/command_records.rs`.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| the note | `load_strict`, a 1 MiB bound (`COMMAND_COLLECTION_SIZE_LIMIT`), then `is_version` (integer 4) before the field set | version 3 is refused here and version 4 by `parse_collection` | `a_note_is_loaded_strictly_and_within_its_limit`, `neither_generation_reads_the_other`, `the_collection_around_the_records_is_held_to_version_3` |
| `/commands` | required list | **empty is valid: no command evidence** | `commands_that_are_not_a_list_are_refused`, `a_note_may_hold_no_command` |
| `/commands/{i}` | closed object of `observation`, `proof`, `members` | | `a_bad_record_is_refused_at_its_own_location` |
| `/commands/{i}/observation`, `/proof` | `CommandObservation::read`, `AttemptProof::read`; the note's environment, head, and tree; a proof of the same run | | `a_problem_inside_a_document_of_a_record_is_located_through_it`, `a_record_belongs_to_its_note_and_its_proof_to_its_observation` |
| `/commands/{i}/members` | non-empty object of non-empty UTF-8 names to UTF-8 text | whether each cited digest has its member is not checked | `a_bad_record_is_refused_at_its_own_location` |
| record order | sorted by `observation_id`, unique | | `records_are_in_id_order_and_unique` |

#### Observation (`validate_observation`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `observation_id` | hex identity, then identity of the content | | parity `v-observation-id-int`, `-not-hex`, `-uppercase`, `-mismatch`, `v-observation-missing-id`; `robustness_original_collection_fields` [observation-id-null] [observation-id-empty] |
| `retry_of` | observation ID in the same cell | **absent is accepted** (control); present null is `observation-link-invalid` | parity `v-retry-of-null`, `-int`, `-not-hex`, `v-graph-retry-*`; `robustness_original_collection_fields` [retry-of-empty] |
| `base` | Git object ID | | parity `v-base-null`, `v-observation-missing-base`; `robustness_original_collection_fields` [base-wrong-type] |
| `scope_identity` | hex identity | **frozen**: integer digits pass | parity `v-scope-identity-*` |
| `completion` | vocabulary | | parity `v-completion-null`, `v-completion-unknown` |
| `features` | string | **absent is accepted** (control); **empty string is valid**; null is rejected | parity `v-features-empty`, `-value`, `-null`, `-list` |
| `producer` | object shape | | parity `v-producer-null`, `-string`, `-empty-object`, `-unknown-key` |
| `producer/kind` | vocabulary | | parity `v-producer-kind-null`, `-unknown`; `robustness_original_collection_fields` [producer-kind-wrong-type] [producer-kind-empty] |
| `producer/host/os`, `producer/host/kernel` | non-empty string | | parity `v-host-os-empty`, `v-host-kernel-int`; `robustness_original_collection_fields` [host-os-null] [host-kernel-absent] |
| `producer/host/label` | optional string | **frozen**: empty is valid | parity `v-host-label-int`; `robustness_original_collection_fields` [host-label-empty] |
| `producer/host/report_dir` | optional string, required by a `host-dir` report | | parity `v-host-report-dir-absent`, `-empty`, `-int`; `robustness_original_collection_fields` [host-report-dir-null] |
| `producer/workflow`, `producer/run_id`, `producer/seed_id` | optional string, required by kind | **frozen**: empty strings are valid | parity `v-hosted-missing-workflow`, `-run-id`, `v-hosted-workflow-int`, `v-hosted-run-id-int`, `v-seed-missing-seed-id`, `v-seed-seed-id-int`; `robustness_original_collection_fields` [producer-workflow-null] [producer-run-id-empty] |
| `producer/attempt` | positive integer, required by `hosted` | | parity `v-hosted-attempt-*`, `v-hosted-missing-attempt`; `robustness_original_collection_fields` [producer-attempt-null] |
| `proof` | object shape | **absent is accepted on a failure**; a pass by a non-hook producer needs one; a hook observation carries none | parity `v-proof-null`, `-empty-object`, `-unknown-key`, `v-hosted-without-proof`, `v-rig-fail-without-proof`, `v-hook-with-proof`; `robustness_original_collection_fields` [fail-proof-absent] |
| `proof/target`, `proof/nextest_version`, `proof/expected_listing_digest` | non-empty string | **frozen**: a digest is any non-empty string, hex or not | parity `v-proof-missing-target`, `-target-int`, `-digest-empty`, `-digest-not-hex`; `robustness_original_collection_fields` [proof-nextest-version-null] |
| `proof/completion_record_digest` | non-empty string, required on a pass | | parity `v-pass-without-completion-digest`, `v-fail-without-completion-digest`; `robustness_original_collection_fields` [proof-completion-digest-wrong-type] |
| `reports` | list of report objects | empty is valid unless the cell is complete | parity `v-reports-null`, `-string`, `-mixed`, `-all-invalid`, `-empty-complete`, `v-partial-no-reports` |
| `reports/{i}/path` | non-empty string, cited by `cell/report` | | parity `v-report-path-empty`, `-int`; `robustness_original_collection_fields` [report-path-null] |
| `reports/{i}/sha256` | strict SHA-256 | | parity `v-report-sha256-*`; `robustness_original_collection_fields` [report-sha256-null] |
| `reports/{i}/bytes` | non-negative integer | **frozen**: any size, past `u64` included | parity `v-report-bytes-*`; `robustness_original_collection_fields` [report-bytes-null] [report-bytes-beyond-u64] |
| `reports/{i}/store` | vocabulary | | parity `v-report-store-null`, `-unknown` |

#### Cell (`receipt_cell_problems`, inside an observation or a receipt)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `package`, `gate` | non-empty string, then `gate` vocabulary (`unknown-gate`) | | parity `v-cell-package-empty`, `-int`, `v-cell-missing-package`, `v-cell-gate-int`, `-unknown`; `robustness_original_collection_fields` [cell-package-null] [cell-gate-null] [cell-gate-empty] |
| `outcome`, `completion` | vocabulary | | parity `v-cell-outcome-unknown`, `v-cell-completion-unknown`; `robustness_original_collection_fields` [cell-outcome-null] |
| `exit_code` | integer token | any integer, negative included | parity `v-exit-code-*`; `robustness_original_collection_fields` [cell-exit-code-string] |
| `counts` | counts | **frozen**: see the counts validator | parity `v-counts-*` |
| `duration_s` | non-negative number, not a boolean | | parity `v-duration-*` |
| `gate_input_identity` | hex identity | **frozen**: integer digits pass | parity `v-cell-gate-input-identity-null`, `-int-digits`; `robustness_original_collection_fields` [cell-gate-input-identity-empty] |
| `backends` | list of strings | **empty is valid** (control) | parity `v-backends-*`; `robustness_original_collection_fields` [cell-backends-mixed] |
| `report` | string | | parity `v-cell-report-int`; `robustness_original_collection_fields` [cell-report-null] |
| `failed_tests` | list of strings, at most 20 | **absent means `[]`**; present null is rejected; empty is valid, but a complete failure must name a test or set `failure_detail_truncated` | parity `v-failed-tests-null`, `-int-element`, `-20`, `-21`, `-empty`, `v-complete-fail-no-detail`; `robustness_original_collection_fields` [failed-tests-string] [fail-failed-tests-absent] [fail-failed-tests-empty] |
| `failure_detail_truncated` | truthiness | **frozen**: never type-checked | parity `v-complete-fail-truncated`, `-truncated-false`, `-truncated-string`, `v-truncated-on-pass` |
| `build` | object of two hex identities | **absent is accepted** (control); present null is rejected; **frozen**: integer digits pass | parity `v-build-null`, `-unknown-key`, `-key-not-hex`, `-key-int-digits`, `-valid`; `robustness_original_collection_fields` [build-wrong-type] |
| `test_filter` | non-blank string; on an `L1` cell, or on an `L2` or `browser` cell of kind `test-code` | **absent is the unfiltered cell** (control); present null is rejected | parity `v-cell-test-filter-blank`, `-test-input-{l1,l2,browser}`, `-test-code-{l1,l2,browser,lint}`, `v-graph-retry-across-test-filter`; `robustness_original_collection_fields` [test-filter-null] |
| `filter_kind` | `test-input` or `test-code`, only beside `test_filter` | **absent is `test-input`** | parity `v-cell-filter-kind-alone`, `-unknown`, `v-graph-retry-across-filter-kind` |

#### Receipt (`validate_receipt`, `parse_receipt`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/schema_version` | `is_version` (integer 2) | version 1 is `v1-requires-exact-tree`, never adapted | parity `v-receipt-v1`, `-version-3`, `-version-float`, `-version-true`, `v-receipt-missing-version`; `robustness_original_receipt_fields` [schema-version-null] [schema-version-string] |
| `/environment` | vocabulary | | parity `v-receipt-environment-unknown` |
| `/base`, `/head`, `/tree` | Git object ID | | parity `v-receipt-tree-short`; `robustness_original_receipt_fields` [base-null] |
| `/scope_identity` | hex identity | **frozen**: integer digits pass | parity `v-receipt-scope-identity-int-digits`; `robustness_original_receipt_fields` [scope-identity-null] |
| `/completion` | vocabulary | | parity `v-receipt-completion-unknown` |
| `/host` | object of `os`, `kernel`, `report_dir` | **frozen**: keys only, never types; the adapter then needs a string `report_dir` | parity `v-receipt-host-null`, `-missing-report-dir`, `-os-int`, `-unknown-key`; `robustness_original_receipt_fields` [host-wrong-type] |
| `/cells` | non-empty list of cells | **empty is invalid**; identical duplicates are one cell | parity `v-receipt-cells-null`, `-empty`, `-all-invalid`, `-conflicting`, `-identical`, `v-receipt-cell-null`; `robustness_original_receipt_fields` [cells-wrong-type] [cells-mixed]; `robustness_empty_record_groups_and_collections` |
| `/cells/{i}/cargo_reports` | optional non-empty list of non-empty strings, none equal to the cell's `report` | removed before the rest of the cell is validated as an observation cell | `maintenance_evidence::a_receipt_cell_names_its_nextest_reports_only_as_a_non_empty_list_beside_its_report` |

#### Completion record (`proof_problems` with `ProofKind::CompletionRecord`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| the document | object shape | | `robustness_completion_record_fields` [not-an-object]; `documents::completion_records_validate_as_schema_py_does` |
| `/schema_version` | `is_version` (integer 1), read first | absent is a missing field; null or another value is `completion-manifest-schema` | `robustness_completion_record_fields` [schema-version-absent] [schema-version-null] [schema-version-string] |
| `/package`, `/run` | non-empty string, then bound to the cell | | `robustness_completion_record_fields` [package-null] [package-empty] [run-wrong-type] [bound-to-another-package]; `documents::hosted_proof_documents_bind_to_their_observation` |
| `/attempt` | positive integer, then bound to a hosted run | a hosted observation whose attempt no `u64` holds binds to no record | `robustness_completion_record_fields` [attempt-null] [attempt-zero] [attempt-string] [attempt-float] [bound-to-another-attempt]; `robustness_completion_binding_never_skips_an_unrepresentable_attempt` |
| `/environment`, `/gate` | vocabulary (`completion-cell-unknown`), then bound | | `robustness_completion_record_fields` [environment-null] [gate-empty] |
| `/head` | Git object ID, then bound for a hosted producer | a rig or seed record binds package, environment, and gate only | `robustness_completion_record_fields` [head-short] [bound-to-another-head] |
| `/complete` | exactly `true` | | `robustness_completion_record_fields` [complete-absent] [complete-false] [complete-string] |
| `/reports` | list of strings | empty is valid | `robustness_completion_record_fields` [reports-null] [reports-mixed] [reports-empty] |
| `/nextest_version` | non-empty string on a test tier | | `robustness_completion_record_fields` [nextest-version-absent] [nextest-version-null] [nextest-version-empty] |
| `/build`, `/gate_inputs`, `/companions`, `/backends` | known keys | **frozen**: never type-checked; nothing this client decides reads them | `robustness_completion_record_fields` [build-wrong-type] [gate-inputs-null] |

#### Expected listing (`proof_problems` with `ProofKind::ExpectedListing`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| the document | object | | `robustness_expected_listing_fields` [not-an-object] |
| `/schema_version` | `is_version` (integer 2) | | `robustness_expected_listing_fields` [schema-version-null] [schema-version-previous] |
| required and unknown members | `completion-manifest-provenance` | | `robustness_expected_listing_fields` [from-archive-absent] [selection-absent] [unknown-field] |
| `/target` | equal to the observation's `proof/target` | | `robustness_expected_listing_fields` [target-null] [target-other]; `documents::hosted_proof_documents_bind_to_their_observation` |
| `/environment`, `/tier` | equal to the cell's | | `robustness_expected_listing_fields` [environment-null] [tier-other] |
| `/nextest_version` | non-blank string | | `robustness_expected_listing_fields` [nextest-version-null] [nextest-version-blank] [nextest-version-wrong-type] |
| `/packages/{package}/{tests,ignored,excluded}` | present for the cell's package | the lists' contents are compared with a report by qualification, not here | `robustness_expected_listing_fields` [packages-null] [packages-empty] [package-listing-null] [package-tests-absent] [package-tests-null] |
| `/backends`, `/companion_suites` | optional | absent is accepted | `robustness_expected_listing_fields` [backends-absent] [companion-suites-absent] |
| `/from_archive`, `/selection` | required | contents are qualification's | as the required members above |

### Plans and requests

A resolved plan reaches the client through `qualification::Plan::from_bytes`
(or `Plan::from_value` for an already loaded document), and a request through
`VerificationRequest::new` / `VerificationRequest::every_cell`. Only the plan
fields qualification reads are validated here; the planner validated the whole
plan when it wrote it. Every bad member is reported, not just the first
(`robustness_every_bad_member_is_reported_not_just_the_first`). The validators
named below are private helpers in `qualification/plan.rs`, reached only
through those entry points.

Control: a recorded `verify_cells` plan from the qualification corpus. All
tests are in `tests/l1/qualification.rs`; the bracketed names are the edited
pointer of each cell of `robustness_every_validated_plan_field_is_refused_with_its_location`.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| the plan document | `load_strict`, an 8 MiB bound (`PLAN_SIZE_LIMIT`), then an object | | [(document)]; `robustness_plan_bytes_are_bounded_and_strictly_loaded`; `plan_generations::the_strict_loader_refuses_each_extension_and_names_the_input` |
| `/schema_version` | read before any other field: an integer from 7 to 15 (`PlanGeneration`; 10 through 15 are current, 7, 8, and 9 historical) | absent, another number, `"11"`, `11.0`, and `true` are refused at this pointer | `plan_generations::only_an_integer_known_generation_is_read` |
| `/reporting_environments`, `/reporting_requirements`, `/fresh_output_guards` | `plan/reporting.rs`: required in versions 11, 13, and 15 and historical 9, refused in 7, 8, 10, 12, and 14; closed field sets, sorted and unique, each row consistent with the dispatch view | `[]` is an explicit "none"; a version 7, 8, 10, 12, or 14 plan reads as `ReportingFacts::Unknown`, never empty | `plan_generations::the_reporting_arrays_are_required_in_version_11_and_refused_in_version_10`, `::each_reporting_array_refuses_null_a_wrong_type_and_wrong_members`, `::an_empty_selection_is_a_statement`, and the consistency tests beside them |
| `/packages/{i}/reporting_only` | versions 11, 13, and 15 and historical 9 only, and only `true` | a reporting-only package holds no dispatch cell | `plan_generations::the_reporting_arrays_are_required_in_version_11_and_refused_in_version_10` |
| `/packages`, `/packages/{i}` | `optional_list` of objects | absent means no closures, so only exact-tree evidence counts | [/packages] ×2, [/packages/0] |
| `/packages/{i}/package` | `required_string` | | [/packages/0/package] ×2 |
| `/packages/{i}/input_paths` | `strings` | absent or `[]` means exact-tree reuse only; null or a wrong type is an invalid plan | [/packages/0/input_paths] ×2, [/packages/0/input_paths/0]; `robustness_closures_and_narrowing_read_as_documented` |
| `/packages/{i}/selected_test_reads` | `strings` | absent means a pass of selected L1 tests counts on its exact tree only | `a_pass_of_selected_tests_qualifies_where_its_inputs_are_unchanged` |
| `/packages/{i}/dependent_seam/input_paths` | `strings` | absent means a check that compiles dependents counts on its exact tree only | `a_check_of_dependents_is_compared_by_their_files_too` |
| `/cells`, `/cells/{i}` | `required_list` of objects | `[]` is a successful no-op | [/cells] ×2, [/cells/0] |
| `/cells/{i}/package` | `required_string` | | [/cells/0/package] |
| `/cells/{i}/environment`, `/cells/{i}/gate` | `one_of` the environment and gate vocabularies | | [/cells/0/environment] ×2, [/cells/0/gate] |
| `/cells/{i}/reusable` | a required boolean | | [/cells/0/reusable] ×2 |
| `/cells/{i}/test_filter`, `/cells/{i}/build` | `optional_string`; `filter_kind` one of the two kinds, only beside a filter | `""` means not narrowed | [/cells/0/test_filter], [/cells/0/build]; `robustness_closures_and_narrowing_read_as_documented` |
| `/cells/{i}/backends`, `/target_kinds`, `/dependents` | `string_list` | | one cell each |
| `/cells/{i}/companions` | `read_companion` | | [/cells/0/companions], [/cells/0/companions/0], [/cells/0/companions/0/name] |
| `/builds/{i}` | `read_build` | | [/builds], [/builds/0/key], [/builds/0/identity] ×2, [/builds/0/identity/features] |
| a repeated `{package, environment, gate}` | `read_plan` | | [/cells/1] |
| request head, branch digest, unknown or repeated requested cell | `VerificationRequest::new` | an empty request is a successful no-op | `robustness_every_validated_request_field_is_refused` |

Not validated by the client, because qualification reads none of it:
accepted gaps and constraints, coverage anchors and contracts, and the plan's
repository identity, base, and tree (the request carries the repository and
head explicitly). Release readiness additionally reads each cell's `gap`
(an object with a boolean `governed` and an optional string `reason`; any
other shape is `InvalidInput`); see the release rows below. Coverage anchors and contracts are read
only when an anchor advances: `anchors::certification_document` reads the
plan's `coverage_anchors` entry for the environment (`required_cells`,
`inherited_cells`, `reopened_cells`) and each cell's `execution`, `state`, and
`test_filter`, and a missing or mistyped member is `InvalidInput`; see the
anchor envelope rows below.

### Storage and maintenance

Controls: the canonical documents under `tests/fixtures/robustness/`, written
by this client from the parity collections. `cell-index.json` and
`main-pointer.json` name `cell-record.json` by its real digest and length.

#### Cell record (`CellRecord`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/repository_id` | `positive` | | `robustness_cell_record_fields` [repository-id-zero] [repository-id-string] |
| `/scope` | `string`, then `main`, `prs/{n}` (no leading zero), or `branches/{sha256}` | | `robustness_cell_record_fields` [scope-null] [scope-pull-request] [scope-pull-request-zero] [scope-pull-request-padded] [scope-branch-not-a-digest] |
| `/cell` | `nested` | | `robustness_cell_record_fields` [cell-wrong-type] [cell-unknown-member] |
| `/cell/package` | `string` | | `robustness_cell_record_fields` [cell-package-empty] |
| `/cell/environment` | `one_of(ENVIRONMENTS)`, and every group's environment | | `robustness_cell_record_fields` [cell-environment-empty] [cell-environment-wrong-type] [cell-environment-other] |
| `/cell/gate` | `one_of(GATES)` | | `robustness_cell_record_fields` [cell-gate-unknown] |
| `/inputs` | input-key descriptor, bound to every observation | an unfiltered identity-keyed observation also proves its exact tree | `robustness_cell_record_fields` [inputs-not-a-descriptor] [inputs-exact-tree] [inputs-other-identity]; `documents::cell_record_binds_its_groups_to_the_cell_and_inputs`; `robustness_record_refuses_references_it_cannot_attach` [test-filter-lone-surrogate-under-identity-inputs] |
| `/groups` | `array` of collection groups | **an empty or compacted group is valid and proves nothing** | `robustness_cell_record_fields` [groups-null] [groups-wrong-type]; `robustness_record_exceptions_keep_history_but_prove_nothing`; `robustness_empty_record_groups_and_collections` |
| `/command_groups` | `array` of command groups, `lint` and `check` cells only | | `robustness_cell_record_fields` [command-groups-absent]; `documents::command_groups_keep_runs_apart_and_retry_links_resolve` |
| `/attachments` | `array` of attachments, exactly one per cited reference | | `robustness_cell_record_fields` [attachments-absent]; `documents::attachments_cover_exactly_the_cited_references` |
| a cited reference no attachment can name | the record | a report path or proof digest that is not valid Unicode is `invalid-field` at that reference; a report length past `u64` matches no blob (`integrity`) | `robustness_record_refuses_references_it_cannot_attach` [report-path-lone-surrogate] [completion-digest-lone-surrogate] [report-bytes-beyond-u64] |
| `/schema_version` | `1` or `2`, an integer | | `attempt_proofs::cell_record_loader_reads_versions_1_and_2_only_as_integers` |
| `/attempt_proofs` | version 2 only: an object keyed by retained observation ID (`sha256`), each value an attempt proof | **an empty map, or an ID without an entry, carries no supplemental proof**; in version 1 the member is `unknown-field`, even `{}` or `null` | `cell_record_proof_map_matrix` [map-absent] [map-null] [map-wrong-type] [one-entry-wrong-type] [every-entry-wrong-type] [malformed-key] [orphan-key]; `a_version_1_record_refuses_any_proof_map`; `cell_record_v2_with_an_empty_map_or_no_entry_carries_no_supplemental_proof` |

#### Attempt proof (`/attempt_proofs/{id}`, `attempt_proof` version 1)

Controls: a version-2 record built from `cell-record.json` (proving its pass)
and from `command-record.json`, by the `attempt_proofs` suite.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `kind`, `schema_version` | read first, as any nested document | | `cell_record_proof_map_matrix` [entry-empty-object] [proof-kind-other] [proof-version-2] [proof-version-string] |
| unknown member | `unknown-field`, at any depth | | `cell_record_proof_map_matrix` [unknown-field-in-proof] [unknown-field-nested] |
| `binding` | `nested`; cell, head, tree, and original context equal to the keyed observation's | | `cell_record_proof_map_matrix` [binding-cell-other] [binding-head-other] [binding-tree-other] [binding-collection-other]; `attempt_proof_command_coverage_shapes` [binding-run-other] [binding-collection-on-a-command] [binding-environment-other] [binding-tree-other]; `attempt_proof_field_shapes` [binding-absent] [binding-head-short] |
| `binding/original` | exactly one of `collection_id` (`sha256`) or `run` | | `attempt_proof_field_shapes` [original-both] [original-neither]; `attempt_proof_command_coverage_shapes` [binding-run-attempt-zero] |
| `checkout` | `nested`; `isolation` `one_of`; `before`, `after` each six `one_of(pass, fail, unchecked)` | **a failed or unchecked check, or a shared checkout, is valid and cannot prove a pass** | `attempt_proof_field_shapes` [checkout-null] [isolation-unknown] [isolation-shared] [before-wrong-type] [before-head-unknown] [after-ignored-absent] [before-tracked-failed] [after-untracked-unchecked]; `a_failed_or_shared_checkout_is_retained_but_cannot_prove_a_pass` |
| `execution/mode`, `execution/archive` | `one_of(native, archive)`; `archive` required in archive mode, refused in native mode | | `attempt_proof_field_shapes` [mode-unknown] [archive-mode-without-archive] [archive-mode-with-archive] [archive-rejected-verdict] [native-with-archive] [native-archive-null] [archive-digest-empty] [archive-build-key-empty] |
| `execution/platform` | `os` `one_of`, `wsl2` boolean (only on `linux`), `architecture`, `target` `string` | | `attempt_proof_field_shapes` [os-empty] [os-wrong-type] [wsl2-wrong-type] [wsl2-off-linux] [wsl2-on-linux] [architecture-empty] [target-empty] |
| `execution/tools` | `rust` `string`; optional `nextest` `string`, required on a test observation; `others` sorted by name, never `rust` or `nextest` | empty `others` is valid | `attempt_proof_field_shapes` [rust-empty] [nextest-null] [nextest-absent-on-a-test] [others-empty] [others-one-wrong-type] [others-every-wrong-type] [others-names-rust] |
| `execution/build` | `profile`, `linker` `string`; `features` `sorted_strings`; `flags` list of `string`; `config_sha256` `sha256` | empty `features` and `flags` are valid | `attempt_proof_field_shapes` [features-empty] [features-unsorted] [flags-empty] [flag-empty] [config-digest-empty] [linker-empty] [profile-absent] |
| `coverage/selection` | `kind: tests` with `listing` naming a reference and optional `filter`, or `kind: command` with non-empty `argv` and the invocation's `target_kinds`; the kind must match the observation | **a command never carries a test listing or filter** | `attempt_proof_field_shapes` [selection-kind-unknown] [filter-set] [filter-empty] [filter-null] [listing-empty] [listing-unknown] [command-selection-on-a-test]; `attempt_proof_command_coverage_shapes` [argv-empty] [argv-member-empty] [argv-null] [argv-absent] [target-kinds-unsorted] [target-kinds-other] [test-listing-on-a-command] [test-filter-on-a-command] [test-selection-on-a-command] |
| `coverage/backends`, `coverage/companions` | `sorted_strings`; companions sorted by name, each with an `outcome` and sorted, non-empty references naming coverage references | **an empty list asserts none** | `attempt_proof_field_shapes` [coverage-empty] [backends-empty] [backends-null] [backends-unsorted] [backends-wrong-member] [companions-empty] [companions-one-wrong-type] [companions-every-wrong-type] [companion-outcome-unknown] [companion-reference-unknown] [companion-references-empty] |
| `coverage/references` | sorted by name, each `{name, sha256, bytes}`, each bound by exactly one `attempt-proof-member` attachment of the same length | an unavailable member attachment is kept and proves no pass | `attempt_proof_field_shapes` [references-one-wrong-type] [reference-digest-empty] [reference-name-empty] [reference-length-other] [references-empty]; `a_proof_reference_needs_exactly_one_member_attachment` |

#### Collection group (`/groups/{i}`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `collection_id`, `collection_sha256` | `sha256` | | `robustness_cell_record_fields` [group-collection-id-not-a-digest] |
| `collection_bytes` | `count`, at most 262,144 | past the bound is `document-too-large` | `robustness_cell_record_fields` [group-collection-bytes-over-bound] [group-collection-bytes-string] |
| `retained_sha256` | `sha256`, the identity of the retained subset | | `robustness_cell_record_fields` [group-retained-digest-other] |
| `environment`, `head`, `tree` | `one_of`, `git_object` | | `robustness_cell_record_fields` [group-head-short] |
| `observations` | list, each through the original observation validators (relocated under the group) | empty is a compacted group | `robustness_cell_record_fields` [group-observations-wrong-type] [group-observation-outcome-unknown] |

#### Command group and command observation (`/command_groups/{i}`, `.../observations/{j}`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| group `environment`, `head`, `tree`, `run` | as the observation's, and equal to every member's | | `robustness_command_observation_fields` [group-environment-other] [group-head-short] [group-run-attempt-zero] |
| group `observations` | non-empty, sorted by ID | | `robustness_command_observation_fields` [group-observations-empty] |
| `kind`, `schema_version` | member header | another version is `incompatible-version` | `robustness_command_observation_fields` [kind-other]; `documents::a_command_member_reads_its_own_version_first` |
| `repository_id` | `positive` | | `robustness_command_observation_fields` [repository-id-zero] |
| `environment`, `head`, `tree` | `one_of`, `git_object` | | `robustness_command_observation_fields` [environment-empty] [head-wrong-type] [tree-null] |
| `run/workflow`, `run/run_id`, `run/attempt` | `string`, `positive` | | `robustness_command_observation_fields` [run-workflow-empty] [run-id-wrong-type] [run-attempt-null] |
| `package` | `string` | | `robustness_command_observation_fields` [package-empty] |
| `gate` | `one_of(COMMAND_GATES)` | | `robustness_command_observation_fields` [gate-test-tier]; `documents::a_command_pass_needs_its_completion_and_its_attachments` |
| `gate_input_identity` | `hex_identity` | **strict**: the original integer coercion is not inherited | `robustness_command_observation_fields` [gate-input-identity-integer] [gate-input-identity-empty] |
| `invocation/command` | `string` | | `robustness_command_observation_fields` [invocation-command-absent] |
| `invocation/target_kinds` | `sorted_strings` | | `robustness_command_observation_fields` [target-kinds-unsorted] [target-kinds-mixed] [target-kinds-all-invalid] |
| `invocation/dependents` | `sorted_strings`, `check` only | **empty is valid** | `robustness_command_observation_fields` [dependents-empty] [dependents-duplicate]; `documents::a_command_pass_needs_its_completion_and_its_attachments` |
| `invocation/companions` | `array` of `{name, identity}` sorted by name | empty is valid | `robustness_command_observation_fields` [companions-unsorted] [companion-identity-integer] |
| `outcome` | `one_of(OUTCOMES)` | | `robustness_command_observation_fields` [outcome-unknown] |
| `status`, `completion` | `nested` `{reference, sha256, bytes}` | `completion` may be absent only on a failure | `robustness_command_observation_fields` [status-reference-empty] [status-bytes-string] [completion-absent-on-pass] [completion-null] |
| `retry_of` | optional `sha256`, resolved within the record and run | | `robustness_command_observation_fields` [retry-of-not-an-id]; `documents::command_groups_keep_runs_apart_and_retry_links_resolve` |
| `observation_id` | `sha256`, the identity of the content | | `robustness_command_observation_fields` [observation-id-absent] [observation-id-uppercase] [dependents-empty]; `documents::command_observation_id_binds_its_content` |

#### Command artifacts (`command_artifact_problems`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| the artifact bytes | length and SHA-256 against the observation | | `documents::command_artifacts_bind_status_and_completion_bytes` |
| `status.json` document | strict loader, an object | | `robustness_command_artifact_bindings` [not-an-object] |
| `status.json` `package`, `job`, `environment`, `result` | equal to the observation's | | `robustness_command_artifact_bindings` [package-null] [job-other] [environment-absent] [result-null] |
| `status.json` `dependents` (`check`) | a list of strings equal to the planned dependents | absent, null, wrong type, or a non-string member is never read as an empty list | `robustness_command_artifact_bindings` [dependents-absent] [dependents-null] [dependents-wrong-type] [dependents-mixed] [dependents-other] |
| completion record | as the completion record above, bound to the hosted run | | `robustness_command_artifact_bindings` [run-other] [attempt-other] [complete-false] [head-other] |

#### Attachments (`Attachment`, `AttachmentManifest`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/attachments` | `array`, sorted and unique | **empty is valid** | `robustness_attachment_manifest_fields` (array cells and the reversed list) |
| `observation_id` | `hex_identity` | | `robustness_attachment_manifest_fields` [observation-id-not-an-identity] |
| `reference_kind` | `one_of` | `attempt-proof-member` only inside a version-2 cell record; an `attachment_manifest` refuses it | `robustness_attachment_manifest_fields` [reference-kind-unknown]; `attempt_proofs::an_attachment_manifest_refuses_attempt_proof_members` |
| `original_reference` | `string` | | `robustness_attachment_manifest_fields` [original-reference-empty] |
| `original_digest` | `string` | **a historic proof digest need not be hex**; only an unavailable attachment can carry one | `robustness_attachment_manifest_fields` [original-digest-wrong-type] [unavailable-historic-digest] [available-digest-differs-from-blob] |
| `availability`, `blob`, `reason` | `one_of`; `blob` exactly when available, `reason` exactly when unavailable | **an unavailable attachment keeps its metadata and proves no pass** | `robustness_attachment_manifest_fields` [availability-unknown] [available-without-blob] [available-with-reason] [unavailable-with-reason] [unavailable-without-reason] [unavailable-reason-empty]; `robustness_record_exceptions_keep_history_but_prove_nothing`; `documents::an_unavailable_attachment_keeps_its_metadata_but_proves_no_pass` |
| `blob/key`, `blob/sha256`, `blob/bytes` | `blobs/sha256/{sha256}`, `sha256`, `count`; length equal to the report's | | `robustness_attachment_manifest_fields` [blob-key-not-named-by-digest] [blob-sha256-uppercase] [blob-bytes-negative]; `documents::attachments_cover_exactly_the_cited_references` |

#### Cell index and main pointer (`CellIndex`, `MainPointer`)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/revision` | `string` with parsed revision coordinates and a UUIDv4 attempt ID or v1 content digest | | `robustness_cell_index_and_main_pointer_fields` [revision-wrong-type] [revision-empty] [revision-lone-surrogate] [revision-not-content-named] [revision-absent] |
| `/sha256` | `sha256`; `verify` compares downloaded bytes | | `documents::wrapper_digests_are_strict_sha256_strings`, `documents::an_index_verifies_the_revision_it_names` |
| `/bytes` | `count`, from 1 to 262,144 | | `robustness_cell_index_and_main_pointer_fields` [bytes-zero] [bytes-over-bound] [bytes-string] |
| `/head` (pointer) | `git_object` | | `robustness_cell_index_and_main_pointer_fields` [head-empty] [head-wrong-type] [head-uppercase] |
| `/inputs` (pointer) | input-key descriptor | | `robustness_cell_index_and_main_pointer_fields` [inputs-not-a-descriptor] [inputs-exact-tree] [inputs-narrowed] [inputs-narrowed-short-digest] |

#### Retention documents (`InventoryPage`, `PlanSupersessionPage`, `SweepManifest`, `SweepPointer`, `StoredCertificate`)

These are the documents a retention request writes under
`rb/maintenance/`; [Retention](retention.md) explains what each one is for.
Each is a control document of at most 1 MiB. A list that could outgrow
that bound is stored as content-addressed pages and named by page
references. The sweep manifest is written at version 3 and read at 1, 2,
and 3; the certificate is written at version 2 and read at 1 and 2.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| page `/entries` | non-empty `array` of `{key, etag?}`, sorted and unique by `key` | a list with no entries has no pages, so an empty page is invalid | `robustness_retention_document_fields` [entries-null] [entries-absent] [entries-wrong-type] [entries-empty] [entries-mixed] [entries-all-invalid] [entries-unsorted] [entries-duplicate]; `documents::inventory_pages_partition_a_list_within_the_bound` |
| page `/entries/{i}/key`, `/etag` | `string`; `etag` optional | **an absent `etag` records an absent object**; a null or empty one is invalid | `robustness_retention_document_fields` [key-absent] [key-empty] [etag-absent] [etag-null] [etag-empty] [etag-number] [entry-unknown-field] |
| page reference `sha256`, `bytes`, `entries` | `sha256`; `positive` up to 1,048,576; `positive`; `verify` compares downloaded bytes, digest, and entry count | | `robustness_retention_document_fields` [page-sha256-uppercase] [page-bytes-zero] [page-bytes-over-bound] [page-entries-zero] [page-entries-absent] [page-unknown-field] |
| manifest `/repository_id`, `/time`, `/certificate` | `positive`, `count` (Unix seconds), `sha256` | | `robustness_retention_document_fields` [repository-id-zero] [time-null] [certificate-absent] |
| manifest `/previous` | optional `sha256` | **absent on the first sweep**; null is invalid | `robustness_retention_document_fields` [previous-absent] [previous-null] [previous-short] |
| manifest `/unindexed`, `/unreferenced` | `array` of page references, no page repeated | | `robustness_retention_document_fields` [unindexed-absent] [unindexed-null] [unindexed-wrong-type] [unindexed-empty] [unindexed-mixed] [unindexed-all-invalid] [unreferenced-null] |
| pointer `/sweep`, `/bytes`, `/time` | `sha256`; `positive` up to 1,048,576; `count`; `verify` checks the manifest's digest, length, time, and generation (a version-2 pointer names a version-2 or version-3 manifest, a version-1 pointer only a version-1 one) | | `robustness_retention_document_fields` [sweep-not-a-digest] [sweep-null] [bytes-zero] [bytes-over-bound] [time-absent] [time-negative] [time-float] [time-string] [unknown-field] |
| certificate `/request` | nested `{kind, number?, merged?}`; `kind` is `sweep` (no other field) or `pull_request_closed` (both `number`, `positive`, and `merged`, boolean) | | `robustness_retention_document_fields` [request-null] [request-kind-unknown] [request-pull-request] [request-pull-request-without-merged] [request-merged-string] [request-number-zero] [request-sweep-with-number] [request-unknown-field] |
| certificate `/rounds`, `/complete`, `/time` | `positive`; boolean; `count` | | `robustness_retention_document_fields` [rounds-zero] [complete-string] [complete-null] [complete-number] [time-negative] |
| certificate `/cancelled` | `array` of non-empty strings, sorted and unique | **an incomplete certificate names at least one reason, and a cancelled one deleted nothing** | `robustness_retention_document_fields` [incomplete-without-a-reason] [incomplete-with-a-reason] [cancelled-null] [cancelled-unsorted] [cancelled-mixed] [cancelled-yet-deleted] |
| certificate `/consulted`, `/preserved`, `/compacted`, `/sealed`, `/deleted` | `array` of page references, no page repeated | | `robustness_retention_document_fields` [consulted-page-repeated] [consulted-absent] [preserved-null] [compacted-wrong-type] [sealed-mixed] [deleted-absent] |
| certificate `/plans` (version 2) | nested `{withheld, lookups, bytes, conflicts}`: `withheld` an `array` of strings, sorted and unique; `lookups` `{retained, superseded, protected, deleted}` and `bytes` `{cited, unreferenced, protected, deleted}`, each a `count`; `conflicts` a `count`; unknown members refused | **required on a version-2 sweep certificate, refused on a pull-request cleanup and on version 1** | `retention_plans::plan_retention_documents_refuse_invalid_shapes`; `retention_plans::a_plan_supersession_survives_in_the_stored_sweep_and_certificate` |
| manifest `/plans` (version 3) | nested `{unreferenced, superseded}`, each an `array` of page references | **required in version 3, refused in versions 1 and 2**; `unreferenced` is empty when a plan reference was unknown | `retention_plans::plan_retention_documents_refuse_invalid_shapes` |
| supersession page `/entries` | non-empty `array` of `{context, successor, started_at}`, sorted and unique by `context` | a list with no entries has no pages | `retention_plans::plan_retention_documents_refuse_invalid_shapes` |
| supersession page `/entries/{i}/…` | `sha256`, `sha256` other than `context`, `positive` (Unix seconds); unknown members refused | | `retention_plans::plan_retention_documents_refuse_invalid_shapes` |

#### Promotion boundary (`PromotionBoundary`, `promotion_boundary` version 1)

The document promotion writes create-only at `rb/promotions/<head>.json`
once every merged pull request it covers was processed;
[Promotion](promotion.md) explains each field. It is read back when the next
promotion looks for its previous boundary and by
`promotion::covered_pull_requests`. It uses the shared strict loader, so
document-level shapes are not repeated here.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/repository_id` | `positive` | | `robustness_promotion_boundary_fields` [repository-id-zero] |
| `/head` | `git_object` | | `robustness_promotion_boundary_fields` [head-short] |
| `/previous` | optional `git_object`, never equal to `head` | **absent on the first boundary**; null is invalid | `robustness_promotion_boundary_fields` [previous-absent] [previous-null] [previous-is-head] |
| `/plan_sha256` | `sha256` | | `robustness_promotion_boundary_fields` [plan-uppercase] [plan-absent] |
| `/pull_requests` | `array` of `{number, head_repository_id, head_ref, head_sha, merge_commit}`, sorted and unique by `number` | **empty for a direct push** (and then no source can exist) | `robustness_promotion_boundary_fields` [pulls-absent] [pulls-null] [pulls-wrong-type] [pulls-empty] [pulls-mixed] [pulls-all-invalid] [pulls-duplicate] |
| `/pull_requests/{i}/…` | `positive`, `positive`, `string`, `git_object`, `git_object`; unknown members refused | | `robustness_promotion_boundary_fields` [pull-number-zero] [pull-head-ref-empty] [pull-merge-commit-absent] [pull-merge-commit-null] [pull-unknown-field] |
| `/cells` | `array` of `{package, environment, gate, outcome}`, sorted and unique by cell; `environment` and `gate` with `one_of`; `outcome` is `promoted` or `missing` | **empty when no cell was requested** | `robustness_promotion_boundary_fields` [cells-null] [cells-empty] [cell-outcome-unknown] [cell-environment-unknown] [cells-unsorted] |
| `/sources` | `array`, sorted and unique by cell, inputs, and scope | **empty when nothing was found** | `robustness_promotion_boundary_fields` [sources-null] [sources-empty] [sources-mixed] |
| `/sources/{i}/pull_request`, `/scope` | `positive`, naming a covered same-repository pull request; `scope` is its `prs/{number}` or its source branch's `branches/{digest}` | | `robustness_promotion_boundary_fields` [source-uncovered-pull] [source-fork-pull] [source-other-scope], and the branch-scope control in the same test |
| `/sources/{i}/inputs`, `/revision`, `/sha256`, `/index`, `/etag` | input-key descriptor; `string` with parsed revision coordinates and a UUIDv4 attempt ID or v1 content digest; `sha256`; `string`; `string` (the exact ETag, quotes included) | | `robustness_promotion_boundary_fields` [source-inputs-not-a-descriptor] [source-revision-not-content-named] [source-etag-empty] [source-etag-absent] |
| `/sources/{i}/contexts` | non-empty `array`, sorted and unique by origin, environment, head, and tree | | `robustness_promotion_boundary_fields` [contexts-empty] [contexts-duplicate] |
| `/sources/{i}/contexts/{j}/…` | exactly one of `collection_id` (`sha256`) or `run` (`{workflow, run_id, attempt}`); `environment` with `one_of`; `head`, `tree` with `git_object`; `outcome` is `promoted`, `inputs-differ`, or `inputs-unproved` | | `robustness_promotion_boundary_fields` [context-two-origins] [context-no-origin] [context-run-attempt-zero] [context-outcome-unknown] [context-outcome-null] |
| `kind`, `schema_version`, unknown members | shared header | | `robustness_promotion_boundary_fields` [version-other] [unknown-field] |

The forge's merged pull requests are validated before promotion reads any
evidence: a listed pull request without a merge commit, with a head or merge
commit that is not a full commit ID, without a number, head repository, or
head branch, or listed twice with different facts is `Malformed`, and a page
that cannot be read or a cursor that does not advance is `Unavailable`
(`promotion::forge_facts_that_cannot_be_verified_leave_no_boundary`,
`promotion::a_forge_page_that_cannot_be_read_leaves_no_boundary`). None of
them completes a boundary.

#### Anchor envelope (`AnchorEnvelope`, `anchor_envelope` version 1)

The document `advance_anchor` writes at `rb/anchors/<environment>.json`;
[Coverage anchors](anchors.md) explains each field. It uses the shared
strict loader, so document-level shapes are not repeated here. A stored
envelope that does not load resolves the environment to full recovery
(`policy-uncertified`), never to an empty change range.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/environment` | `one_of` the environments; the certification's own | | `robustness_anchor_envelope_fields` [environment-absent] [environment-null] [environment-unknown] [environment-not-certified] |
| `/head` | `git_object`; the certification's own `head` | | `robustness_anchor_envelope_fields` [head-short] [head-not-certified] |
| `/certification` | `string`, then the strict loader and the port of `schema.validate_certification`; certified with every audit passed | **the bytes are kept exactly as the run wrote them** | `robustness_anchor_envelope_fields` [certification-absent] [certification-null] [certification-number] [certification-empty] [certification-not-json] [certification-other-version], plus the uncertified and duplicate-key controls in the same test; every field of the certification itself: `anchors::frozen_certification_matrix_edits_never_anchor` |
| `/certification_sha256` | `sha256`, equal to the SHA-256 of the certification's bytes | | `robustness_anchor_envelope_fields` [certification-sha256-uppercase] [certification-sha256-other] |
| `/plan_sha256` | `sha256`; on read the plan must exist, hash to it, and have the certification's `plan_identity` | | `robustness_anchor_envelope_fields` [plan-absent] [plan-short]; `anchors::the_cited_plan_must_exist_and_match` |
| `/evidence` | `array` of `{package, gate, identifier}`, sorted and unique by cell, each a covered cell | **empty is valid** (every covered cell inherited, or none reusable) | `robustness_anchor_envelope_fields` [evidence-absent] [evidence-null] [evidence-wrong-type] [evidence-empty] [evidence-mixed] [evidence-all-invalid] [evidence-duplicate] [evidence-uncovered-cell] |
| `/evidence/{i}/…` | `string`, `one_of` the gates, `string`; unknown members refused | | `robustness_anchor_envelope_fields` [evidence-gate-unknown] [evidence-identifier-empty] [evidence-unknown-field] |
| `kind`, `schema_version`, unknown members | shared header | | `robustness_anchor_envelope_fields` [version-other] [unknown-field] |

An advance request (`AnchorAdvance`) is validated before any write: the
certification against the environment's table row (workflow, a `push` or
`schedule` event, `environments_digest`, policy version), the plan bytes with the
strict loader and an 8 MiB bound, the plan's identity against
`plan_identity`, the certification against the one its plan yields, and the
head against Git. Each failure is `InvalidInput`
(`anchors::a_certification_for_another_policy_or_head_is_invalid_input`,
`anchors::an_accepted_gap_never_counts_as_coverage`,
`anchors::the_cited_plan_must_exist_and_match`).

#### Planned storage fields

These have no document yet. Each follows the R2 reader rules (required,
optional, null, unknown) and adds its rows here with its document:

- **ETags** are opaque strings echoed back for conditional writes; a missing
  ETag on a response that must carry one is unavailable, never "no
  precondition".
- **Source versions** are exact strings; a different version is
  `Incompatible`, never coerced.
- **Release pins** are SHA-256 digests read with `sha256`.

### Operational state

Operational state is what a host keeps between commands: the pending
bundles a recording leaves for upload and the configuration that says which
bucket to use and with what credentials. Every field is a load-bearing input,
so the rule for all of them is the R2 reader rule: absent required, null,
wrong type, and empty are located errors before any network call or storage
write, and nothing gets a default. [Recording and publication](recording.md)
describes the files these documents live in.

#### Pending bundle (`PendingManifest`, `pending_bundle` version 1)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/segment` | `string` | | `robustness_pending_state_and_host_config_fields` [segment-null] |
| `/repository_id`, `/source/repository_id` | `positive` | | `robustness_pending_state_and_host_config_fields` [repository-id-zero] |
| `/scope` | `main`, `prs/{number}` without a leading zero, or `branches/{sha256}` | | `robustness_pending_state_and_host_config_fields` [scope-pr-leading-zero] [scope-branch-name] [scope-branch-digest] [scope-pr] |
| `/source/ref` | `string` beginning with `refs/` | | `robustness_pending_state_and_host_config_fields` [source-ref-short] |
| `/source/head`, `/source/tree` | `git_object` | | `robustness_pending_state_and_host_config_fields` [source-head-short] [source-unknown-field] |
| `/collection`, `/members/{i}`, `/targets/{i}/record` | `sha256` and `count` up to the member limit; the collection and every target record must be members | | `robustness_pending_state_and_host_config_fields` [collection-absent] [collection-not-a-member] [member-over-limit] [member-sha-uppercase] [target-record-not-a-member] [target-record-absent] |
| `/members` | sorted by digest, unique | | `robustness_pending_state_and_host_config_fields` [members-unsorted] [members-duplicate] |
| `/targets` | sorted by cell then inputs, unique | **empty is valid** (a run of no cells) | `robustness_pending_state_and_host_config_fields` [targets-empty] [targets-unsorted] |
| `/targets/{i}/cell`, `/targets/{i}/inputs` | `one_of` for environment and gate; an input-key descriptor | | `robustness_pending_state_and_host_config_fields` [target-environment-unknown] [target-gate-unknown] [target-inputs-latest] |
| member bytes on disk | each member's SHA-256 and length; the manifest's own digest is the bundle ID | | `pending::different_bytes_under_a_bundle_id_are_an_integrity_error` |
| target records | each record's header matches its target, scope, and repository; its groups cite the bundle's collection; every available blob is a member | | `recording::an_invalid_run_is_refused_before_anything_is_staged` |

#### Inbox submission cell (`InboxCell`, `inbox_submission` versions 1 and 2)

A cell of an inbox submission's `manifest.json` names the listings a hook
observation, which carries no proof, is checked against. Both members are
`{sha256, bytes}` references read with `MemberRef::read`, and the
[inbox](inbox.md#maintenance-case-files) describes which observation each
binds.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/cells/{i}/expected_listing` | `Fields::optional`, `MemberRef::read`; must name an attachment | **absent is accepted** (no hook-bound selected listing); present null is rejected | `inbox::maintenance::a_legacy_case_listing_member_of_the_wrong_shape_is_refused_at_its_pointer` (control) |
| `/cells/{i}/case_listing` | `Fields::optional`, `MemberRef::read`; must name an attachment other than the selected listing, in a version-1 submission only; binds only a hook observation's own case results | **absent is accepted** (control); present null, a string, an array, a missing digest, a string size, an unknown field, a non-attachment, and a version-2 submission are refused at the pointer | `inbox::maintenance::a_legacy_case_listing_member_of_the_wrong_shape_is_refused_at_its_pointer`, `inbox::maintenance::a_legacy_case_listing_outside_its_binding_is_refused` |

#### Acknowledgments (`Acknowledgments`, `pending_acknowledgments` version 1)

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/bundle` | `sha256`, equal to the bundle ID it sits in | | `robustness_pending_state_and_host_config_fields` [bundle-not-a-digest] |
| `/acknowledged` | sorted by index, unique; every index one of the bundle's targets | **empty is valid** (nothing published yet) | `robustness_pending_state_and_host_config_fields` [acknowledged-empty] [acknowledged-duplicate] |
| `/acknowledged/{i}/index`, `revision`, `etag` | `string`; the entity tag is opaque | | `robustness_pending_state_and_host_config_fields` [index-null] [etag-absent] |

#### Host configuration (`HostConfig`, `evidence_client_config` version 1)

No configuration problem repeats a value it read, so an error message never
carries a credential.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/access` | `read-write` or `read-only` | | `robustness_pending_state_and_host_config_fields` [access-read-only] [access-unknown] |
| `/endpoint` | `https://` host with an optional port, no path | | `robustness_pending_state_and_host_config_fields` [endpoint-http] [endpoint-path] [endpoint-port] |
| `/bucket` | 3 to 63 of `a-z`, `0-9`, `-`, without an edge hyphen | | `robustness_pending_state_and_host_config_fields` [bucket-uppercase] [bucket-edge-hyphen] [bucket-short] |
| `/access_key_id`, `/secret_access_key` | non-empty printable ASCII without spaces | | `robustness_pending_state_and_host_config_fields` [access-key-id-number] [secret-empty] [secret-space] [secret-absent] [credential-file-field]; `pending::an_invalid_host_file_never_quotes_its_secrets` |
| the file itself | a regular file owned by the current user: on Unix no group or other mode bits and never on a WSL drvfs volume; on Windows a DACL granting only the owner, `SYSTEM`, and `Administrators` | an absent file is no configuration | `pending::a_host_file_readable_by_others_is_refused_and_an_owner_only_one_is_read`, `pending::a_host_file_behind_a_symbolic_link_or_not_a_file_is_refused`, `pending::drvfs_is_recognized_from_the_mount_table`, `pending::a_host_file_whose_acl_reaches_beyond_the_owner_is_refused` |
| `EVIDENCE_R2_*` and `EVIDENCE_R2_READ_*` variables | the same value rules; a family is all four or none; both families at once is refused; an empty value is invalid | | `pending::the_variable_families_name_a_writer_or_a_reader`, `pending::variables_outrank_the_host_file_and_an_absent_file_is_no_configuration` |
| `BISCUIT_CI_EVIDENCE_DIR` | an absolute path | empty is unset | `pending::the_evidence_directory_comes_from_an_injected_environment` |

#### Release documents

The documents of [release readiness and authorization](release.md). The
request is caller input; the manifest, pin pages, and publication results
are stored and read back before any decision; the authorization is the
document a publication executor acts on. All use the R2 reader rule, and
each cross-field rule is a located `invalid-field`.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `release_request` `/head` | `git_object` | | `robustness_release_document_fields` [head-short] |
| `release_request` `/candidates` | sorted by package, unique | **empty is valid** (nothing to release) | `robustness_release_document_fields` [candidates-empty] [candidates-repeated] [candidates-null] [candidates-absent]; `release::an_empty_scope_is_a_successful_no_op_that_reads_nothing` |
| candidate `/package` | ASCII letters, digits, `-`, `_` | | `robustness_release_document_fields` [package-with-a-slash] |
| candidate `/version` | SemVer characters, leading digit | | `robustness_release_document_fields` [version-not-semver] |
| candidate `/tag` | exactly `<package>-v<version>` | | `robustness_release_document_fields` [tag-not-derived] [candidate-tag-not-derived] |
| candidate `/previous_tag` | an earlier `<package>-v*` tag, not the tag itself | absent for a first release | `robustness_release_document_fields` [previous-tag-other-package] [previous-tag-is-the-tag] [previous-tag-null] [previous-tag-absent] |
| request `/repository_id` | equals the client's repository | | `evidence-client-cli` `release::an_invalid_request_is_refused_with_exit_2_and_empty_stdout` |
| plan `lint` cells | any environment; each needs its own proof | | `release::each_planned_lint_needs_its_own_proof` |
| `release_manifest` `/batch` | non-empty, sorted by tag, one per package | | `robustness_release_document_fields` [batch-empty] [batch-unsorted] |
| `release_manifest` `/batch/{i}/previous_target` | `git_object`, present exactly when `previous_tag` is | | `robustness_release_document_fields` [previous-target-without-tag] [previous-target-absent] [previous-target-short] |
| `release_manifest` `/lead_tag` | the batch's first tag | | `robustness_release_document_fields` [lead-tag-not-first] |
| `release_manifest` `/pins`, `/consulted` | page references; pins non-empty; no page twice | `consulted` may be empty | `robustness_release_document_fields` [pins-empty] [pins-repeated] [consulted-empty] |
| `release_manifest` `/required_cells` | `positive`, equal to the pin pages' entries | | `robustness_release_document_fields` [required-cells-not-the-pins] [required-cells-zero] |
| `release_manifest` `/authorization` | `main_head` equals `/head`; `rounds` `positive`; `time` `count` | | `robustness_release_document_fields` [main-head-not-the-head] [rounds-zero] [time-null] |
| `release_manifest` `/plan`, `/policy_digest` | `sha256` and `positive` length | | `robustness_release_document_fields` [plan-sha256-short] [plan-bytes-absent] [policy-digest-null] |
| stored manifest | names the tag it is stored at and the client's repository; every tag of a batch holds identical bytes | | `release::authorization_pins_exact_records_and_creates_one_manifest_per_tag` |
| `pin` `/pins` | non-empty, sorted by cell | | `robustness_release_document_fields` [pins-empty] (pin table) |
| pin `/observation`, `/index_etag`, `/snapshot`, `/record`, `/cell` | `hex_identity`, `string`, object key, content reference, cell key | | `robustness_release_document_fields` [observation-not-hex] [index-etag-absent] [snapshot-null] [record-bytes-zero] [cell-gate-absent] [pin-unknown-field] |
| pin `/blobs` | sorted by digest, unique | empty is valid (a pass may rest on no blob) | `robustness_release_document_fields` [blobs-repeated] [blobs-empty] |
| a pin page read by a manifest | digest, length, and entry count match the reference | | `robustness_release_document_fields` (recount) |
| `publication_result` `/entries` | non-empty, in time order | | `robustness_release_document_fields` [entries-empty] [time-out-of-order] |
| entry `/state`, `/release_id` | `tagged` or `published`; `release_id` present exactly when published | | `robustness_release_document_fields` [state-unknown] [tagged-with-a-release] [published-without-a-release] [release-id-null] |
| entry `/tag_target` | equals `/head` | | `robustness_release_document_fields` [tag-target-elsewhere] |
| stored result | names the tag, head, and manifest it is recorded for | | `release::a_publication_result_is_appended_once_per_state_and_never_rewritten` |
| `release_authorization` `/outcome`, `/basis`, `/candidates/{i}/state` | `one_of` the published lists | | `robustness_release_document_fields` [outcome-unknown] [basis-unknown] [state-unknown] |
| `release_authorization` `/basis`, `/manifest` | `basis` present exactly when authorized, then `manifest` required | | `robustness_release_document_fields` [basis-absent] [manifest-absent] [refused-with-basis] |
| `release_authorization` `/reasons` | strings; empty exactly when authorized or nothing-to-release | | `robustness_release_document_fields` [authorized-with-reasons] [refused-without-reasons] [reasons-mixed] [nothing-to-release] |
| plan `gap` | an object with a boolean `governed` and an optional string `reason` | | `release::an_accepted_capability_gap_does_not_count_for_release`, `release::a_malformed_gap_is_invalid_input` |

#### Staged hook runs (`recording::staged`)

A staging directory is written by the hook on the same host a moment
earlier, but it is still read strictly: a malformed line refuses the whole
run with its file, line, and field, and nothing is staged.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `manifest.jsonl`, `backend-executions.jsonl`, `gate-backends.jsonl` lines | each non-blank line one strict JSON object | **a blank line is skipped**; an absent file has no lines | `producers::staged_records_skip_blank_lines_and_other_tiers`, `producers::a_malformed_staging_record_is_refused_at_its_line_and_field` |
| manifest `/tier` | `string`; a tier other than `L1`, `L2`, `browser` skips the record | | `producers::a_malformed_staging_record_is_refused_at_its_line_and_field` |
| manifest `/package`, `/xml`, `/environment` | `string` | | `producers::a_malformed_staging_record_is_refused_at_its_line_and_field` |
| manifest `/exit_code` | integer | | `producers::a_malformed_staging_record_is_refused_at_its_line_and_field` |
| manifest `/duration_s` | number, carried as written | | `hosted::emitted_envelopes_are_byte_identical_to_the_python_emitters` |
| manifest `/report_present` | boolean | **absent reads as `true`** (older hooks never wrote it) | `producers::staged_records_skip_blank_lines_and_other_tiers` |
| JUnit report | well-formed XML with integer `tests`, `failures`, `errors`, `skipped` | **not an error**: a report that is not well-formed (a DTD or entity, a duplicate attribute, trailing content) or counts non-integers has no counts and makes its cell `partial` | `producers::junit_counts_sum_suites_and_name_failing_cases`, `producers::a_report_that_is_not_well_formed_or_counts_non_integers_has_no_counts` |
| prior receipt (`--prior-receipt`) | a valid version-2 receipt with the current receipt's schema, environment, base, head, tree, scope identity, completion, and host | | `producers::a_prior_same_head_receipt_contributes_the_cells_this_run_did_not_execute` |
| retained reports | every complete cell's report is under `--report-dir` | | `producers::a_receipt_refuses_an_unretained_report_and_a_run_that_staged_nothing` |
| rig leg | a rig environment, a planned L1 cell, a usable report, tested tree equal to the head's, a clean remote, no filter | an empty `--tested-tree` is `<unknown>` and rejected | `producers::a_rig_run_is_rejected_for_another_tree_a_dirty_remote_or_a_filter`, `producers::a_rig_receipt_is_one_complete_planned_l1_cell_on_a_rig_host` |
| rig leg (`publish-receipt --kind rig`) | before and after capture sessions for this cell, plan, and tree; a capture that is not smoke; an unchanged checkout; a verified archive for an archive leg; a planned L1 cell and a usable report | a version-1 record (`--proof-writes legacy`) still needs `wsl2-ubuntu` or `windows-latest` | `producers::a_rig_leg_is_judged_by_its_captured_facts_not_by_its_producer`, `producers::an_incomplete_remote_capture_publishes_nothing`, `producers::a_smoke_capture_never_publishes_and_a_native_wsl2_leg_is_smoke`, `producers::only_the_planned_narrowing_of_a_cell_can_publish_a_filtered_rig_leg` (CLI) |
| rig expected listing (`expected-L1.json`) | strict JSON object when present | absent leaves the certifier to report it | — |
| `record-cells` output (`publish-receipt --receipt`) | strict JSON object whose `/bundle` is a 64-digit lowercase hex ID | | `producers::a_hook_publish_refuses_a_receipt_that_is_not_record_cells_output` (CLI) |

#### Migration journal (`MigrationJournal`, `migration_journal` version 1)

Read at `rb/control/migration.json` with an 8 MiB bound; see
[cutover.md](cutover.md). A failure is the stored object's error, so an
import or export stops rather than starting over.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| `/kind`, `/schema_version` | `migration_journal`, version 1; duplicate keys and trailing content refused | | `migration::journal_loader_refuses_duplicate_keys_trailing_content_and_other_versions` |
| `/state` | `in-progress` or `reconciled`; `reconciled` only when every write is `complete` | | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location`, `migration::journal_refuses_each_broken_invariant_at_its_location` |
| `/main_tip`, `/plan_sha256` | `git_object`; `sha256` | | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location` |
| `/refs/{i}/ref`, `/oid` | a `refs/notes/ci-local/` or `refs/notes/ci-remote/` prefix and a known environment; `git_object`; sorted by ref, unique | **empty is valid** (no note refs); `refs/notes/ci-local/scope` is refused | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location`, `migration::journal_refuses_each_broken_invariant_at_its_location` |
| `/records/{i}` `id`, `ref`, `commit`, `note`, `environment`, `generation`, `disposition`, `justification` | identity, `string`, `git_object`, `git_object`, a known environment, one of the generations, one of the dispositions, `string`; sorted by ref, commit, and ID, unique | | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location` |
| `/records/{i}` `package`, `gate`, `outcome`, `test_filter`, `filter_kind`, `write` | `package`, `gate`, and `outcome` together, `test_filter` only with them; `write` names an existing write, required by `imported` and `unavailable`, refused by `duplicate`, `rejected`, and `superseded-not-imported`; `filter_kind` only beside `test_filter`, and only written for `test-code` | absent on a record that names no observation | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location`, `migration::journal_refuses_each_broken_invariant_at_its_location` |
| `/writes/{i}` `id`, `kind`, `state`, `targets`, `acknowledged` | a bundle's ID is a `sha256`, a legacy write's targets are exactly its ID; `targets` a non-empty `sorted_strings`; each acknowledgment's `index` one of the targets, sorted, unique; `complete` exactly when every target is acknowledged | | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location`, `migration::journal_refuses_each_broken_invariant_at_its_location` |
| `/pending/{i}` `bundle`, `scope`, `head`, `targets`, `acknowledged` | `sha256`, `string`, `git_object`, count, count no greater than `targets`; sorted, unique | | `migration::journal_refuses_each_absent_null_wrongly_typed_or_empty_field_at_its_location`, `migration::journal_refuses_each_broken_invariant_at_its_location` |

#### Planned operational state

These have no validator yet. Each is **planned** and adds its rows here with
its document:

| Field | Rule |
|---|---|
| asset target, version, source, hash, schema capabilities | target and version are exact strings, the hash a `sha256`, capabilities a `sorted_strings` list; an unknown capability is refused |
| cutover state | a kind-and-version document |

A missing local inspection root is an empty inspection; a missing bucket
object is a reuse miss; an authentication, transport, or invalid-JSON failure
is unavailable or an error, never a miss.

### Hosted ingestion

`hosted ingest` reads GitHub's answers and the archives of a pull-request
run or a `main` run (see [hosted.md](hosted.md)). A GitHub response field that is wrong
refuses the run before anything is written, located as
`GitHub <path>: <pointer> is absent|is null|must be …|is empty`; a problem
inside one artifact rejects that artifact only.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| run `/id`, `/run_attempt`, `/repository/id`, `/head_repository/id` | positive integer | | `hosted::a_run_document_field_is_located_when_absent_null_mistyped_or_empty` |
| run `/path`, `/event`, `/status`, `/head_sha`, `/head_branch` | non-empty `string` | | `hosted::a_run_document_field_is_located_when_absent_null_mistyped_or_empty` |
| run `/pull_requests/{i}` | object with `number`, `head.sha`, `head.ref`, `base.repo.id` | | `hosted::a_run_document_field_is_located_when_absent_null_mistyped_or_empty` |
| commit pull requests `/{i}`, read when the run names none | as `/pull_requests/{i}`; entries of another head or branch are passed over | | `hosted::a_run_whose_pull_request_already_merged_is_matched_by_its_head_commit` |
| run bindings | the requested ID and attempt, `ci.yml`, `pull_request` (or `push`, `schedule`, `workflow_dispatch` of `main`), completed, this repository, not a fork, one matching pull request, GitHub's tree equal to the local one | | `hosted::a_run_is_refused_unless_github_reports_this_repositorys_ci_pull_request_run`, `hosted::a_push_or_schedule_run_of_another_branch_is_refused` |
| `main` tip `/git/ref/heads/main` `/object/sha`, `/object/type` | a full object ID of type `commit` | | `hosted::a_push_run_on_main_is_written_to_main_and_nothing_under_prs` |
| `main` run head | the local objects show it is `main`'s tip or one of its ancestors | **unverifiable (missing objects) is refused** | `hosted::a_main_run_whose_head_is_not_verified_as_mains_history_is_refused` |
| plan `/head` | the run's head; for a `main` run, also a descendant of the run's head that is `main`'s history | | `hosted::a_main_run_that_tested_mains_later_tip_is_written_at_that_tip` |
| recent-runs `/workflow_runs/{i}/head_branch` | `main` for a `push`, `schedule`, or `workflow_dispatch` entry | absent or `null` is not `main`; the entry is skipped | `hosted::recovery_lists_this_repositorys_pull_request_runs_and_mains_push_and_schedule_runs` |
| artifact listing `/total_count`, `/artifacts` | a non-negative integer of at most 10,000 (100 pages of 100: several full-scope attempts, each at least 1,144 artifacts); a list of at most 100 per page | **the listing is complete when it holds `total_count` artifacts**, so a full last page is not followed by another request; a short page before that, more artifacts than the count, or a count above the cap refuses the run as unlisted, never a partial listing | `hosted::a_full_scope_runs_inventory_is_listed_completely_and_its_cells_still_import`, `hosted::an_artifact_listing_ends_at_its_total_count_and_its_page_cap`, `hosted::an_incomplete_or_miscounted_artifact_listing_is_refused` |
| artifact `/id`, `/name`, `/size_in_bytes`, `/expired`, `/workflow_run/id`, `/workflow_run/head_sha` | typed as GitHub documents them | | `hosted::an_artifact_digest_may_be_absent_or_null_and_is_otherwise_strict` |
| artifact `/digest` | `sha256:` and 64 lowercase hex digits | **absent or `null` is accepted**: the computed digest is used and reported with `verified_by_github: false` | `hosted::an_artifact_digest_may_be_absent_or_null_and_is_otherwise_strict`, `hosted::a_run_without_a_digest_records_the_computed_one_and_a_listing_failure_is_unlisted` |
| artifact run and head | GitHub lists it under the run's ID and head SHA | | `hosted::an_artifact_github_lists_under_another_run_or_head_is_rejected` |
| an artifact name listed more than once | the imported attempt's upload, by the envelope's producer attempt, the recorded digests, the status binding and exact-attempt job listing, or the attempt a completion record or command proof names | **an upload of another attempt is passed over**; two attributed to the attempt, or one whose attempt cannot be read (an unbound status), are refused | `hosted::each_repeated_name_is_read_from_the_upload_of_the_attempt_being_imported`, `hosted::uploads_no_verified_identity_tells_apart_are_refused_never_chosen`, `hosted::a_command_proof_is_read_from_the_attempt_it_proves`, `replay::a_failed_producer_rerun_ingests_each_attempts_own_evidence_and_qualification_weighs_both` |
| a pull-request run's `ci-resolved-plan` listed more than once | identical plan bytes are one plan; otherwise the upload every claim of the imported attempt accepts: its own envelopes' `scope_identity` and its own bound statuses' `plan_sha256` | **no claim, no accepted upload, or accepted uploads with different bytes refuse the plan**, and nothing of the run is imported | `hosted::a_repeated_unsuffixed_plan_is_read_from_the_upload_the_imported_attempt_is_bound_to`, `hosted::a_repeated_unsuffixed_plan_no_binding_of_the_attempt_tells_apart_is_refused` |
| archive bytes | GitHub's digest; a zip archive | | `hosted::an_archive_whose_bytes_are_not_githubs_digest_is_rejected`, `hosted::archive_members_refuse_unsafe_and_oversized_members` |
| archive members | plain files; relative, `/`-separated names that stay inside the archive; unique; at most 4096; each within the member limit | directories are skipped | `hosted::archive_members_refuse_unsafe_and_oversized_members`, `hosted::a_zip_member_that_leaves_the_archive_is_rejected` |
| envelope | strict JSON, version 1 or 2, a known environment, the run's tested head (the plan's), producer `hosted` with the run's ID, attempt, and workflow, a valid observation | | `hosted::an_envelope_in_another_cells_artifact_is_rejected`, `hosted::emit_refuses_what_must_earn_no_observation` |
| envelope `/attempt_proofs` | version 2 only, required; keys are observation IDs; each value an attempt proof bound to its observation, citing a top-level file of the cell's `junit-` artifact or its `completion.json` with the recorded digest and size; equal proofs across envelopes collapse | **an empty map carries no proof**; in version 1 the member is refused | `hosted::hosted_proof_map_shapes_and_members_are_refused_per_envelope`, `hosted::an_equal_duplicate_hosted_proof_collapses_and_a_conflicting_one_is_rejected`, `hosted::emit_refuses_a_proof_that_does_not_supplement_its_envelope` |
| envelope plan binding | `scope_identity` and `base` of the run's `ci-resolved-plan`; a cell of that plan named by its artifact | | `hosted::an_envelope_not_bound_to_the_runs_plan_is_rejected` |
| cited reports, expected listing, completion record | the bytes the observation recorded | | `hosted::a_report_whose_bytes_differ_from_the_observation_is_rejected`, `hosted::a_completion_record_other_than_the_proofs_is_rejected` |
| `status.json` `/result` | `string` | **a result other than `success` or `failure` records no command observation** | `hosted::a_lint_status_that_does_not_bind_its_cell_is_rejected_and_the_rest_still_pass` |
| `status.json` and `completion.json` bindings | the cell's package, job, environment, and run | | `hosted::a_lint_status_that_does_not_bind_its_cell_is_rejected_and_the_rest_still_pass` |
| `hosted emit` inputs | a plan cell of a recordable gate, a `success` or `failure` gate outcome, the plan's head checked out, a completion record of this cell, run, and attempt for a pass | | `hosted::emit_refuses_what_must_earn_no_observation` |
| run-record admission (`--source-receipt-out`) | the exact-attempt `ci-admission` upload; `ci_admission` version 1 verified against GitHub's facts of the attempt that wrote it and `main`'s history; this repository and run, an attempt no later than the stored one | **no upload the selection allows is `not-admitted`**: nothing is written, not even an index entry; any other failure is `refused` | `run_record_storage::an_attempt_that_admitted_nothing_writes_no_index_entry`, `run_record_storage::a_foreign_admission_or_a_record_of_another_attempt_or_run_is_refused`, `run_record_storage::unknown_admission_and_record_versions_are_refused` |
| run-record `post-merge-record.json` | the exact-attempt `ci-post-merge-record` upload; version 1 or 2; the admission's repository, run, heads, and mode, and `/github/attempt` the stored attempt | **missing or invalid leaves the set `incomplete`**; on a replay whose artifact expired, the copy already stored is used | `run_record_storage::a_foreign_admission_or_a_record_of_another_attempt_or_run_is_refused`, `run_record_storage::a_partial_ingestion_is_repaired_by_replay_without_another_ci_run` |
| run-record plan | the plan collection validated, whose SHA-256 is the record's `plan_sha256` and whose `head` is the admitted head | **a record with `plan_unavailable_reason` completes with the plan `absent`**; a cited plan that is unavailable leaves the set `incomplete` | `run_record_storage::a_pre_planning_failure_completes_with_an_absent_plan`, `run_record_storage::a_cited_plan_whose_bytes_are_unavailable_stays_incomplete` |
| `hosted source-receipt` inputs | positive run IDs and attempts, an ingestion event of `workflow_run` or `workflow_dispatch`, job outcomes of `success`, `failure`, `cancelled`, `skipped`, or `unknown`, and a `--receipt` of the same repository, run, and attempt that does not contradict the admitted head | refused, before any request except the admitted-head check, and nothing is written | `run_record_storage::a_source_receipt_refuses_a_receipt_of_another_attempt_or_head_and_an_unknown_outcome`, `hosted::source_receipt_validates_its_inputs_before_reading_github_and_writes_nothing_on_failure` |

### Cloudflare API responses

The `operator` commands read Cloudflare's answers (see
[operations.md](operations.md)). Every body goes through `load_strict`, and
every member a command reads goes through one shared reader
(`operator::cloudflare::At`): absent is `is absent`, `null` is `is null`, a
wrong type is `must be a string|boolean|list|object|non-negative
integer`, and an empty string where text is required is `is empty`. The
error is `Malformed`, located as `Cloudflare <METHOD> <path>: <pointer>
…`, with the account ID written as `{account}`. Members a command does not
read are ignored, since the API adds fields. For provisioning the default
outcome holds: every read happens before the first write, so a refused
answer leaves nothing applied. For usage the outcome is the
`unavailable` state (exit 7), never `ok`.

| Field | Validator | Exception | Tests |
|---|---|---|---|
| envelope `/success` | boolean; `false` is unavailable | | `operator::the_envelope_is_strict_json_with_a_success_flag` |
| envelope body | `load_strict`: duplicate key, trailing content | | `operator::the_envelope_is_strict_json_with_a_success_flag`, `operator::unreadable_metrics_are_unavailable_never_ok` |
| bucket `/result`, `/result/name`, `/result/storage_class` | object; non-empty string, the name equal to the bucket requested | | `operator::bucket_and_public_access_fields_are_located_when_absent_null_mistyped_or_empty` |
| managed domain `/result/enabled` | boolean | | `operator::bucket_and_public_access_fields_are_located_when_absent_null_mistyped_or_empty` |
| custom domains `/result/domains`, `/result/domains/{i}/domain` | list of objects; non-empty string | **empty is valid** (no custom domain) | `operator::bucket_and_public_access_fields_are_located_when_absent_null_mistyped_or_empty` |
| lifecycle `/result/rules`, `/result/rules/{i}` | list of objects | **empty is valid** (the grace rule is missing) | `operator::lifecycle_rule_fields_are_located_and_an_empty_list_is_valid` |
| rule `/id`, `/enabled`, `/conditions/prefix` | non-empty string; boolean; string | **the prefix may be empty** (every object) | `operator::lifecycle_rule_fields_are_located_and_an_empty_list_is_valid` |
| rule `/deleteObjectsTransition`, `/abortMultipartUploadsTransition` `/condition/type`, `/condition/maxAge` | optional objects; non-empty string; integer for `Age` | **absent is valid** (the rule does not take that action) | `operator::lifecycle_rule_fields_are_located_and_an_empty_list_is_valid` |
| permission groups `/result/{i}/name`, `/id` | non-empty string; exactly one group of each required name | | `operator::token_and_permission_group_fields_are_located` |
| token page `/result`, `/result_info/count`, `/result_info/total_count` | list of objects; integers; `count` equal to the page's length | | `operator::token_and_permission_group_fields_are_located`, `operator::every_token_page_is_read_and_other_host_tokens_are_recognized` |
| token `/id`, `/name`, `/status`, `/policies/{i}/effect`, `/resources`, `/permission_groups/{j}/id` | non-empty strings; an object; a list of objects | | `operator::token_and_permission_group_fields_are_located` |
| created token `/result/id`, `/result/value` | non-empty strings | a missing value is unavailable and names the token ID to revoke | `operator::apply_creates_the_bucket_rule_and_tokens_and_a_rerun_writes_nothing`, `operator::a_created_token_answered_without_its_value_is_unavailable_and_names_the_token` |
| analytics `/errors` | a non-empty list is unavailable | **absent, `null`, and `[]` all mean no error**, as GraphQL spells it | `operator::unreadable_metrics_are_unavailable_never_ok` |
| analytics `/data/viewer/accounts` | a list of exactly one object | | `operator::unreadable_metrics_are_unavailable_never_ok` |
| `r2StorageAdaptiveGroups`, `r2OperationsAdaptiveGroups` and each group's `/dimensions/bucketName`, `/dimensions/actionType`, `/max/payloadSize`, `/max/metadataSize`, `/sum/requests` | lists of objects, fewer than 10,000; non-empty strings; non-negative integers (never floats or strings) | an unknown `actionType` is counted as Class A and listed; an operations group's `bucketName` may be `""`, an account-level operation (`ListBuckets`) counted under `account_operations`; a storage group's may not | `operator::unreadable_metrics_are_unavailable_never_ok`, `operator::operations_are_classified_as_the_pricing_page_bills_them`, `operator::account_level_operations_with_an_empty_bucket_name_count_toward_the_meters` |

## Exceptions to the default

Every exception in one place; the rows above link each to its tests.

| Input | Outcome |
|---|---|
| original `retry_of`, `features`, `build`, `proof`, `test_filter` absent | accepted where the frozen validator accepts it; present `null` follows that validator (rejected for each of these) |
| original `failed_tests` absent | read as `[]`; present `null` is rejected |
| inbox cell `expected_listing`, `case_listing` absent | accepted: the cell binds no such hook listing, and an observation that needs one is refused; present `null` is rejected |
| original identities (`scope_identity`, `gate_input_identity`, `build`) | **frozen** `str()` coercion: an integer of hex-looking digits passes. R2 documents (`hex_identity`, `sha256`) accept strings only |
| original proof digests | any non-empty string; an attachment for a non-hex digest can only be unavailable |
| empty `features`, `backends`, `failed_tests` | valid; a complete failure still needs a named test or `failure_detail_truncated` |
| empty version-3 `observations`, compacted record groups | valid, and prove nothing |
| empty version-2 `cells` | invalid |
| an unavailable attachment | valid; keeps its audit metadata; proves no pass |
| a JUnit report that is not well-formed, a blank staging line, an absent `report_present` | a `partial` cell, skipped, and `true`; see [staged hook runs](#staged-hook-runs-recordingstaged) |
| a GitHub artifact without a digest; a command status other than `success`/`failure` | the computed digest, reported as unverified; no command observation; see [hosted ingestion](#hosted-ingestion) |
| Cloudflare members a command does not read; an analytics `errors` that is absent, `null`, or `[]`; an empty lifecycle prefix, rule list, or custom-domain list | ignored; no error; valid; see [Cloudflare API responses](#cloudflare-api-responses) |
| original fields the frozen validator never type-checks (`failure_detail_truncated`, receipt host values, completion `build`/`gate_inputs`/`companions`/`backends`) | accepted as the corpus records; nothing this client decides reads them as a type |

## Adding a field

1. Read it with an existing reader where one fits, so it inherits that
   reader's walked shapes.
2. Add its control and one invalid shape as a cell in `robustness.rs`, plus
   any exception the field has.
3. Add its row here. If the field needs a new reader, walk every shape the
   type allows through it first.
4. Before calling it done, search the change for `#[serde(default)]`,
   `unwrap_or_default()`, `.ok()`, `filter_map(... as_str)`, and an `Option`
   that cannot tell absent from null on a load-bearing value. Each is either
   replaced with explicit presence tracking or documented here as a
   legitimate default.

### Protected recovery inputs

The main re-check overlay accepts a strict JSON decision for the exact
carried plan. The plan digest, main scope, head, and decision version are
required. The failure list must be present. An empty list means there
are no verified failures to apply. Invalid fields or duplicate cell
coordinates refuse the overlay, and the workflow keeps its original
plan. A failure whose filter differs from the carried cell leaves that
cell scheduled.

The inbox refusal receipt uses the same strict control-document loader
and exact lifetime validator as ingestion receipts. Its timestamp and
reason identify a terminal refusal. Missing, unreadable, or conflicting
durable receipts leave the ref queued.
