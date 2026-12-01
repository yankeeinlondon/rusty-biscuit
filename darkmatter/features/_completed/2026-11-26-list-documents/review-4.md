---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-01T19:45:15+00:00"
spec: 2026-11-26-list-documents/spec.md
implemented: false
description: "A **feature** review of `2026-11-26-list-documents/spec.md`"
feature: 2026-11-26-list-documents/review-4.md
previous: 2026-11-26-list-documents/review-3.md
---

# List documents review 4

The feature is production ready within the specification's scope. The
previous documentation finding is verified fixed at every required site.
No new finding, incomplete repair, regression, or decision requiring the
author was identified.

## Previous Finding Verification

The required instances below are the child rows of review 3's repair ledger,
including its additional caller-skill example. Its `result: fixed` claim
was verified by reading the current text and executing the examples, rather
than treating the ledger or its claimed earlier runs as proof.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1 — Both list guides show output their example templates do not produce | R3-F1.1 list guide; R3-F1.2 loading guide; R3-F1.3 canonical caller-skill example added to the repair ledger | verified fixed | All three templates use `dasherize(name)`. Each complete YAML example was copied without modification into an isolated fixture and rendered through `target/debug/md compose doc.md --output json`. Both guides produced their displayed complete rows, including `slug: "wezterm"`, `file: "wezterm.md"`, and ID `wezterm` for `WezTerm`. The caller-skill example produced the same filenames in its authored row order when the calling document supplied its required `owner`. All three commands exited 0 with empty stderr. | None |

R3-F1.3 was an additional consistency edit by the repair, not a newly found
defect: the caller skill had supplied no incorrect expected output. It is
verified here because the repair ledger includes it.

Review 2 verified R1-F1 through R1-F10 as fixed, and review 3 verified R2-F1
as fixed. No earlier finding remains open or blocked. The current source
and focused runs retain the repaired closed-state parity, declaring-checkout
resolution, guarded kind precedence, schema slots, declaration locations,
caller-schema restrictions, callback refusal propagation, obsolete-key
advice, registration preservation, and test-local roster reads. The depth
guide and public limit comment still describe refusal before rendering the
ninth list, after reading its source. There is no `## Human rulings` section
in an earlier review; no accepted decision was reopened.

## Unblocked Findings

None.

## Blocked Findings

None. No finding requires an author decision or an external prerequisite.

## Recurrence

None. No new instance or regression of an earlier defect class was found.

## Requirement verification and test level

These requirements need Level 1 verification: returned values, filesystem
effects, CLI reports, and headless language-server responses. The feature
promises no terminal-emulator rendering or keyboard, mouse, or focus behavior
requiring Level 2 or Level 3.

| User-facing requirement | Verification reviewed and executed |
| --- | --- |
| Built-in kind, closed root, row shapes, empty lists, reserved fields, and passive validation | Level 1 `list_rendering`, `list_yaml_validation`, registered-kind tests, CLI validation tests, and headless YAML editor cases; shared declaration validators inspected |
| Shorthand, explicit null, typed and ordered defaults, names, collisions, and validation on a copy | Level 1 complete-row assertions in `list_rendering`, `list_data`, and Claudine `sequence_list_parity`; renderer and ID allocation inspected |
| Caller values, isolation, file-value origins, declaring-file context, and inline/file equivalence | Level 1 foreign-checkout and sequence parity tests; shared caller lookup and source-context derivation inspected |
| Requirements before templates, schema references and slots, read grants, and no shell or actions during data reads | Level 1 requirement-shape, declaration-site, schema-slot, effect-refusal, callback, and sequence preflight tests |
| Fresh rendering per call over shared parsed data, read sets, cycles, depth, and iteration budget | Level 1 `list_data`, renderer guard tests, and registered-kind dependency tests; selection and preparation paths inspected |
| Authored origins through conversion and destination validation; specific codes and typed details | Level 1 data-location assertions, `list_error_catalog`, declaration-site tests, and headless `lifecycle_list_errors`; Claudine lifecycle-handler test |
| Conservative declaration typing, explicit contracts, open/closed rows, and changed, denied, missing, or stale observations | Level 1 `list_row_shapes` and headless `typed_list_editor`; declaration-only shape construction inspected |
| Format 3/4 compatibility, installed/embedded registration, kind shadowing, lazy loading, and upgrade preservation | Level 1 `registered_list_kinds`, shared metadata admission tests, and Claudine `registration_formats`; kind selection and deferred registration source inspected |
| ConEmu consumes the real roster and optional URL; the fleet retains its authored roster | All five Level 1 `conemu_roster` tests passed. The roster and fleet are unchanged by the latest repairs; the implementation record retains its isolated-home fleet dry-run evidence |
| Authoring, loading, permissions, diagnostics, registration, editor, and caller guidance | Affected guides and repo/caller guidance reviewed against implementation; all three repaired examples executed directly |

The relevant test modules are declared in their consolidated targets and
selected by L1. `just check-tier-coverage darkmatter claudine` reported zero
stranded tests. No verification-level mismatch was found.

### Input robustness matrix

The default for invalid list declarations is a located error with no
returned list. Exceptions are absent optional declarations, valid empty
rows or template/schema mappings, and ordinary-data treatment of an absent
or unrecognized kind. Authored row nulls remain data; null declarations or
rows properties are refused. Passive checks do not resolve external schemas
or evaluate templates.

| Shared validator or loader | Shapes and public evidence checked |
| --- | --- |
| Rows, names, and reserved keys | Public renderer and whole-YAML tests cover absent/null/wrong-type rows, empty arrays, mixed and wholly invalid rows, shorthand, absent/null/non-string/blank names, and reserved fields including null |
| Template and schema carriers | Public declaration, requirement, slot, renderer, and YAML tests cover absence, null, wrong types, empty mappings, malformed expressions on empty lists, blank references, invalid union elements, object-only caller requirements, and legal row-state unions |
| Registration metadata | Eight public `list_rendering_envelope` tests passed: block and required-field shapes, nonblank rows property, shared key-list shapes including mixed/all-invalid elements and empty lists, duplicate elements, cross-field constraints, and format restrictions. Darkmatter registration tests verify preparation and refusal locations |
| Local YAML data loader | Direct isolated-home CLI control returned rendered rows. Duplicate keys, a second YAML document, and invalid trailing content each returned exit 1 with `dm.data.malformed`, a location in `roster.yaml`, and no document |
| Whole-YAML and registration loaders | Existing loader/version tests and the shared strict admission were inspected; passive list and registered-kind tests passed. The latest repair adds no loader or configuration field |

The smell search covered list declarations, the manifest reader, and shared
member admission. Raw presence checks distinguish absence from null. The
constructor's empty-vector fallback follows successful strict rows validation;
the passive checker's `.ok()` retains failures through its report callback.
No silently dropped invalid list element or newly permissive default was found.

### Executed checks

| Command or scope | Result |
| --- | --- |
| Darkmatter `just test-slice 'test(/^(list_data\|list_rendering\|list_foreign_checkout\|list_declaration_sites\|list_requirement_shapes\|list_schema_slots\|list_yaml_validation\|registered_list_kinds\|typed_list_editor)::/)'` | 133 passed |
| Darkmatter `just test-slice` selecting `list_row_shapes`, `list_error_catalog`, renderer unit guards, lifecycle list diagnostics, and list-specific CLI/YAML editor cases | 41 passed |
| Claudine `just test-slice 'test(/^(sequence_list_parity\|conemu_roster\|registration_formats)::/)'` | 45 passed |
| Simplified Schema `just test list_rendering_envelope::` | 8 selected tests passed; the recipe then automatically ran its no-default-features suite: 2,301 passed |
| `just check-tier-coverage darkmatter claudine` | Zero stranded tests |
| Direct isolated-home CLI probes | Three repaired examples succeeded; YAML control and three malformed-document cases behaved as specified |
| `md schema validate` on reviews 4 and 3 | Both valid, with no problems |

All 227 selected feature tests and the automatic 2,301-test minimal-feature
run passed. None reached five seconds; the longest was 3.276 seconds. The
initial Simplified Schema `test-slice` attempt refused before running tests
because that area's recipe cannot reuse the slice build; the standard
recipe above supplied the evidence instead. These are focused review checks,
not a claim to have repeated the full Darkmatter or Claudine suites or
cross-OS CI. No Rust implementation changed in this review.

## Implementation record and review metadata

No additional false behavior statement was verified in the implementation
record that required correction. Its earlier dated corrections distinguish
historical observations from current behavior.

Only this review and review 3's `next` link were written. Review 3's
`implemented` and `implemented-by` claims are unchanged. The spec was not
edited, and no feature directory was moved.
