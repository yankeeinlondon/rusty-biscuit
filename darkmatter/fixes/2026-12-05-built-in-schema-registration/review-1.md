---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: Built-in namespace registration and source relocation are not implemented
  - id: R1-F2
    priority: high
    description: Public error schemas do not enforce the selected event contract
  - id: R1-F3
    priority: high
    description: Runtime handler checks omit the event types used by editor checks
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-05T23:27:52+00:00
spec: 2026-12-05-built-in-schema-registration/spec.md
implemented: false
description: A **fix** review of `2026-12-05-built-in-schema-registration/spec.md`
fix: 2026-12-05-built-in-schema-registration/review-1.md
---

# Review 1: built-in schema registration

The fix is **not production ready**. The checkout still contains the aggregate
built-in catalog and the existing error-checking implementation. Both parts of
the specified fix remain incomplete. There are three high-priority findings;
none requires an author decision.

The requested fix directory contained only `spec.md` when review began. Two
independent agents read the spec and searched for its implementation log and
record in parallel; neither found one. There is no implementation decision list,
verification record, or factual statement in those records to correct. The
spec itself says `implemented: false`. This review evaluates the available code,
rather than assuming that an implementation exists elsewhere. Unrelated working
changes were left in place, and the spec was not edited.

## Implementation decisions (informational)

- No implementer decisions, author flags, or deferred work are recorded for this
  fix. Missing records do not constitute a request for a human ruling.
- The author already decided that each selected event template owns its closed
  detail contract, including facts retained for handlers through `detail-usage`.
  Keep that decision; no second declaration of detail types is needed.
- The author already required both parts to follow
  `2026-12-05-event-templates-own-their-messages`. This is required sequencing,
  not an implementer deferral or permission to omit either part.
- The spec supplies safe defaults: six compiled namespace declarations, an empty
  open `env` mapping, the existing passive event type catalog, and shared
  preparation at catalog or host lifetime. Internal organization is an ordinary
  implementation choice.
- Preserve the explicitly excluded changes: no installed `md` host bundle,
  third-party full-schema requirement, saved-diagnostic format change, broader
  guard-proof rules, additional UI tier, or new CI matrix.

## Findings

### R1-F1 — Built-in namespace registration and source relocation are not implemented

**Authority: spec**, acceptance criteria 1–3 and 8–9: “Every built-in source
formerly shipped from `darkmatter/schemas/` is represented in
`darkmatter/registration/`” and “Only the six namespace files supply declarations
for Darkmatter's globals.” The source-layout section also requires deleting the
aggregate source. `darkmatter/registration/` does not exist; the shipped catalog
still comes from `darkmatter/schemas/darkmatter.yaml`.

**Defect class:** the built-in source inventory and its consumers still implement
the old aggregate layout instead of the specified namespace registration.

The sweep followed each source role into its embedded reader, preparation,
artifact identity, and repository consumer. Missing source files were checked
directly; existing readers were inspected. The public catalog positive control
also proves that the old aggregate still prepares and equals the embedded view.
An absent namespace cannot be exercised through a new loading path because that
path has not been implemented.

| Instance | Site and shape checked | Observed result | Required result |
| --- | --- | --- | --- |
| R1-F1.1 | `fm`, `ctx`, `current`, `env`, `err`, and `timing` in the [Darkmatter catalog loader](darkmatter/lib/src/markdown/schemas/catalog.rs) and [embedded table](darkmatter/lib/src/markdown/schemas/embedded.rs) | All six still originate in the aggregate; none has a registration file. | Six namespace sources, shared passive preparation, preserved order and source positions. |
| R1-F1.2 | `env` admission in the [Darkmatter catalog kind check](darkmatter/lib/src/markdown/schemas/catalog.rs) | The source uses primitive `object`; the kind check rejects an empty inline shape before accepting open objects. | Accept `$schema: {}` for `env`, while rejecting empty shapes for roots requiring named members. |
| R1-F1.3 | Embedded libraries: `fm`, `style`, `context-variables`, `classification`, `user-event-template`, `user-event`, `error`, `timing`, `lifecycle`, and `md-lifecycle` | Every virtual path and compile-time include still names `schemas/partials/`. | Move these sources and embedded paths to `registration/partials/`; preserve reserved imports without disk fallback. |
| R1-F1.4 | `config` and `host` aliases and the separately loaded `list` kind in the [Darkmatter embedded table](darkmatter/lib/src/markdown/schemas/embedded.rs) | Still load the three definitions from `schemas/`. | Move the definitions while preserving alias behavior and the list definition's separate role. |
| R1-F1.5 | [Darkmatter expression catalog](darkmatter/lib/src/markdown/compose/expression/catalog/mod.rs), effect catalog, and four file-backed examples (`as_line_separated`, `as_ordered_list`, `as_tsv`, `as_unordered_list`) | Sources remain under `schemas/partials/`; the shipped source inventory still records that layout. | Relocate callable sources and examples without changing their independent loading roles. |
| R1-F1.6 | Generation, runtime acceptance, and fallback in the [Darkmatter shipped artifact module](darkmatter/lib/src/markdown/schemas/shipped.rs) | Catalog identity and preparation still use `DARKMATTER_CATALOG_PATH`, whose value is the aggregate file path. | Use logical identity `darkmatter:globals`, record all six real namespace identities, update preparation revision and dependencies, and regenerate dependent artifacts. |
| R1-F1.7 | [Repository event-template trigger](darkmatter/schemas/user-event-template.trigger.yaml) | Extends `user_event_template@./partials/user-event-template.yaml`. | Keep the matcher and import `user_event_template@darkmatter:user-event-template`. |
| R1-F1.8 | [Permission comparison inputs](.github/ci/permission-inputs.json) | Default schema still points at `darkmatter/schemas/darkmatter-config.yaml`. | Point at the moved source and verify equal resolved defaults using each revision's own layout; retain an unknown base-checker comparison if encountered. |
| R1-F1.9 | Navigation provenance, corpus fixtures, guides, and skills | They still describe or embed the old inventory; there is no moved declaration to navigate to. | Update active references and prove navigation to moved built-ins and the host's `current` extension, including embedded provenance outside a matching checkout. |
| R1-F1.10 | Existing base `ctx`/`current` parity and standalone aggregate API | Positive-control tests pass. | Preserve these working behaviors while changing the built-in loading path; the standalone aggregate API remains supported. |

**Repair:** implement the specified relocation and shared namespace preparation
as one consistent source-inventory change, then update consumers and generated
artifacts. Add the specified namespace admission, provenance, fallback, and
before/after parity tests. A compatibility copy of the aggregate is expressly
excluded by the spec.

### R1-F2 — Public error schemas do not enforce the selected event contract

**Authority: spec**, acceptance criteria 4–7: a record with classification
segments from another code must fail, detail members must follow the selected
closed contract, and “`shell/failed` rejects `exit_code: 1.5`.” The lifecycle
error-fields section also requires strict optional-null handling and a separate
contract for historical cancellation. These requirements are not satisfied by
the current shared error declarations.

**Defect class:** error validation uses broad common field types without the
required correlation between an exact code and its complete record contract.

The [Darkmatter `err` declaration](darkmatter/schemas/partials/error.yaml) still
uses strings for `subtype` and `kind`, an open object for `detail`, and optional
declarations for several always-present classified fields. The
[shared event and cause declarations](darkmatter/schemas/partials/user-event.yaml)
likewise leave classification segments and detail independent. The
[shell failure template](darkmatter/user-events/shell/failed/event.md) declares
`exit_code: number`, so even its stricter selected-template validator accepts a
fractional exit status.

The reproduction used Darkmatter's public `DarkmatterSchemas::validate` with
`user_event(required)@darkmatter:user-event` and
`user_event_cause(required)@darkmatter:user-event`. The positive record was:

```json
{"code":"shell/failed","type":"shell","subtype":"failed","severity":"error","app":"md","at":"2026-12-05T00:00:00Z","title":"Command failed","message":"Command exited.","origin":"environment","disposition":"correctable","trail":[],"related":[],"detail":{"exit_code":1}}
```

Each variant changed one field. Separately, the public prepared catalog selected
the real `shell/failed` template; its own example was cloned and only
`detail.exit_code` changed before calling `validate_facts`.

| Instance | Site and shape tested | Observed result | Required result |
| --- | --- | --- | --- |
| R1-F2.1 | Finished `user_event`: unchanged control; then wrong `subtype`, extra `kind`, fractional `detail.exit_code`, or an undeclared detail member | Control and all four invalid variants accepted. | Control accepted; each invalid variant rejected by the selected code's contract. |
| R1-F2.2 | Immediate `user_event_cause`: same control and four one-field variants | Same incorrect acceptance as the outer event. | Apply the cause's own selected contract and segment rules. |
| R1-F2.3 | Selected shell template: absent, integer, fractional, string, and null `exit_code` | Its unedited example without the field and integer `1` accepted; `1.5` also accepted; string and null rejected. | Keep omission and integer acceptance and the existing refusals; reject fractions. |
| R1-F2.4 | Finished event and immediate cause: omit `app`, or set it to `other` | Both rejected on both surfaces; clean controls. | Preserve required `app` and its finite domain. |
| R1-F2.5 | Finished event and immediate cause: optional `location` omitted versus explicitly null | Both forms accepted. | Omission accepted; explicit null refused unless the event declaration explicitly permits it. Do not change general SimplifiedSchema null semantics. |
| R1-F2.6 | Handler-facing `err` schema | Source inspection: `detail` remains open, `subtype`/`kind` remain strings, and required classified members are not modeled separately from historical records. | Share the selected event contract and the correlated classified envelope with validation and expression checking. |
| R1-F2.7 | Historical `composition.cancelled` and nested `detail.cause` | Source inspection: cancellation still uses the broad `err` detail object; no separate typed cancellation contract is supplied by the shared declarations or event type catalog. | Preserve the producer's public record while typing required `group`, `leg`, and the initiating record, including nested cancellation through shared references. |
| R1-F2.8 | Existing record serialization and template inheritance | L1 tests for segment derivation, facet pairing, immediate-cause depth, common record validation, and child contract preservation pass. | Keep these controls; extend them to active-code selection, strict detail and null checks, and all producer handling facts. |
| R1-F2.9 | Saved diagnostic format and external names-only metadata | Code inspection: the saved snapshot retains string facets and opaque detail; external metadata still has its names-only path. No format migration was found. | Preserve these compatibility boundaries; tighten live built-in contracts without requiring new external metadata or a saved-format change. |

**Repair:** prepare the spec's shared code-to-contract index from the selected
templates and active producer inventory, and use it at live and authoring
validation boundaries. Tighten declarations where producer types establish
integer values. Add the separate cancellation contract and the acceptance tests
for common presence, finite domains, nested detail, inherited templates,
inactive codes, and producer facts. Keep the tolerant stored format intact.

### R1-F3 — Runtime handler checks omit the event types used by editor checks

**Authority: spec**, “Guarded editor and runtime checking” and acceptance
criterion 6: “Composition preflight and DMLS agree on the handler's type errors.”
The spec explicitly identifies the runtime omission and requires carrying the
selected host's prepared contracts into that check. The identified omission is
still present.

**Defect class:** two callers of the shared passive checker provide different
type information, so an invalid handler is rejected in the editor but accepted
by runtime preparation.

In Darkmatter, [the runtime lifecycle checker](darkmatter/lib/src/lifecycle/validate.rs)
passes `None` to its catalog-aware implementation, and the rejection entry point
calls that wrapper. [DMLS handler diagnostics](darkmatter/dmls/src/diagnostics/frontmatter.rs)
instead supply the host's event types. The reproduction parsed a normal `failed`
handler with Darkmatter's public `md_host::parse_lifecycle`, then compared
`lifecycle_call_checks` against `lifecycle_call_checks_with_event_types` using
the selected real `data/malformed` template's detail schema. `keys` requires
an object; the guarded column is numeric.

| Instance | Site and shape tested | Observed result | Required result |
| --- | --- | --- | --- |
| R1-F3.1 | Runtime outer error: guard `err.code == 'data/malformed' && err.detail.data_location.column != null`, then `warn: "{{ keys(err.detail.data_location.column) }}"` | Zero rejection diagnostics. | Reject the object-only call on the guarded numeric field. |
| R1-F3.2 | Runtime cause: guard `err.code == 'lifecycle/failed' && err.cause.code == 'data/malformed' && err.cause.detail.data_location.column != null`, then the corresponding call on `err.cause.detail.data_location.column` | Zero rejection diagnostics. | Independently select the cause's contract and reject the call. |
| R1-F3.3 | Catalog-aware checker used by DMLS: same outer-error handler | One rejection diagnostic; clean control. | Preserve the rejection and make runtime preparation agree. |
| R1-F3.4 | Catalog-aware checker used by DMLS: same cause handler | One rejection diagnostic; clean control. | Preserve independent cause narrowing and make runtime preparation agree. |

**Repair:** pass the selected host's shared prepared contracts through runtime
preflight and its rejection entry point. Test both outer and cause handlers
through composition preparation and DMLS protocol requests, including the spec's
integer `exit_code` hover and invalid object-only call. Preserve complete nested
definitions, constraints, union alternatives, and nullability in the shared
index; existing top-level type labels alone are not the required compatibility
proof. Retain existing exact equality, conjunction, and independent-cause rules.

## Verification and acceptance coverage

The review ran these canonical L1 slices in `darkmatter/`:

```sh
just test-slice 'test(/^global_catalog::the_shipped_files_load_from_texts_alone_and_equal_the_embedded_catalog$/) | test(/^global_catalog::ctx_and_current_share_one_shape_projected_by_the_context_descriptors$/) | test(/^user_event_records::/) | test(/^user_event_catalog::child_preserves_inherited_detail_types_and_presence$/)'
just test-slice 'test(/^overlay::error_codes::tests::classification_guards_intersect_reachable_detail_and_keep_cause_independent$/) | test(/^overlay::error_codes::tests::nested_partial_guards_keep_only_common_compatible_children$/) | test(/^overlay::error_codes::tests::scope_projects_the_guarded_detail_from_the_host_templates$/)'
```

All 15 selected tests passed on Linux. The first slice's longest test was 0.086
seconds; the DMLS slice's longest was 1.429 seconds. None was slow. The tests are
compiled into the declared library or L1 integration targets and selected by
the normal L1 recipe. The DMLS tests additionally confirm existing independent
cause guards, nested common-member selection, and catalog-aware call rejection.
A temporary public-API example produced the validation and handler-check results
above and was removed after execution.

| Requirement group | Appropriate verification | Available evidence and remaining gap |
| --- | --- | --- |
| Namespace admission, source separation, baseline/default parity, provenance, artifacts, and reserved imports | L1 public APIs, generator checks, CLI invocations, and DMLS protocol requests | Existing aggregate and base-shape controls pass. The replacement namespace sources, move comparisons, and corresponding evidence are absent: R1-F1. |
| Selected classified record contracts, immediate causes, cancellation, producer handling facts, and external compatibility | L1 schema and producer APIs, including the real cancellation path | Existing common record controls pass; public reproductions demonstrate the selected-contract gaps: R1-F2. No completed per-producer contract proof exists for this fix. |
| Guarded completion, hover, nested compatibility, and runtime/editor agreement | L1 expression APIs, composition preparation, and DMLS protocol requests | Existing catalog-aware checker rejects the reproduced invalid calls; runtime checking does not: R1-F3. The full acceptance cases still need end-to-end protocol and preparation evidence. |

No new file/configuration reader was implemented in the reviewed work, so there
is no new loader robustness matrix to certify. The public event validation
variants above are evidence of the missing contract, not a claim that the full
required field/document matrix has passed. That matrix belongs with the actual
shared validators when implemented.

The full affected-area test/lint and artifact-generation checks have not been
established for this fix. Running generators against the unchanged layout would
not prove the required migration. No L2/L3 terminal or browser checks are needed
for these requirements, and cross-OS proof remains part of normal CI. There are
no previous review findings and no recorded unresolved slow tests for this fix.
