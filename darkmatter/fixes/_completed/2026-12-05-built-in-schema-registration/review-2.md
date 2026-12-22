---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-11T11:50:23-08:00"
spec: 2026-12-05-built-in-schema-registration/spec.md
implemented: false
description: A **fix** review of `2026-12-05-built-in-schema-registration/spec.md`
fix: 2026-12-05-built-in-schema-registration/review-2.md
previous: 2026-12-05-built-in-schema-registration/review-1.md
---

# Review 2: built-in schema registration

The fix is **production ready**. All three previous findings are verified fixed,
including all 53 child instances in the repair ledger. There are no new findings,
partial repairs, regressions, blocked findings, or decisions requiring the author.

This review covers the committed implementation and the working-tree repair in
Darkmatter, Simplified Schema, and Claudine. The spec's two author rulings remain
in force: each selected event template owns its detail contract, and this work
follows the event-template implementation. The previous review contains no
additional human rulings. Its completion flags and repair results were treated
as claims; the evidence below comes from source inspection and checks run for
this review.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Built-in namespace registration and source relocation are not implemented | R1-F1.1–R1-F1.16: declarations, source roles, artifacts, consumers, navigation, and unused local types | **verified fixed** | Checked each instance below; namespace/public validation, baseline comparisons, generated-artifact checks, CLI invocations, and DMLS protocol tests pass. | Nothing. |
| R1-F2 — Public error schemas do not enforce the selected event contract | R1-F2.1–R1-F2.20: records, causes, integer facts, finite domains, active codes, inherited contracts, and producer facts | **verified fixed** | Checked each instance below; public schema results reject the invalid variants and preserve controls; producer and real cancellation tests pass. | Nothing. |
| R1-F3 — Runtime handler checks omit the event types used by editor checks | R1-F3.1–R1-F3.17: runtime/editor checks, referenced and inline containers, guards, and error locations | **verified fixed** | Checked each instance below; shared call checks, composition preparation, shipped CLI invocations, and DMLS protocol requests agree. | Nothing. |

The tables below account for every child row, including the five discovered late
in the repair. Rows previously marked clean were checked as preserved controls;
they are not newly reopened requirements. Every row's outcome is verified fixed.

### Source registration: all 16 instances

Darkmatter's [built-in namespace loader](darkmatter/lib/src/markdown/schemas/builtin_namespaces.rs)
assembles the six declarations through Simplified Schema's shared preparation.
Its [embedded source table](darkmatter/lib/src/markdown/schemas/embedded.rs)
keeps namespace inputs, named imports, aliases, and document-kind definitions
separate. The following tests exercise those public boundaries.

| Instance | Verification evidence |
| --- | --- |
| R1-F1.1 — Six namespace sources | `builtin_namespaces::the_namespace_files_are_the_built_in_catalog` checks all six sources, their order, and equality with the shipped catalog. `embedded_namespaces::*` checks shared preparation. |
| R1-F1.2 — Empty open `env` | `an_empty_env_is_an_open_object_naming_no_member` accepts arbitrary object keys; `an_empty_root_other_than_env_is_refused` checks all other roots. No fixed environment-member list is introduced. |
| R1-F1.3 — Embedded libraries | The table includes the moved partials; shipped-source and outside-checkout CLI tests resolve their imports without checkout fallback. |
| R1-F1.4 — Configuration/host aliases and list kind | `config` and `host` retain their alias targets. `list.yaml` remains a separate kind definition. Shipped-schema and shared-parser corpus tests pass. |
| R1-F1.5 — Callable catalogs and examples | Expression/effect catalog includes and their example paths use `registration/partials`; generator freshness and corpus checks cover their preparation. |
| R1-F1.6 — Artifact identity and fallback | `shipped.rs` uses `darkmatter:globals`, the six namespace source identities, and preparation revision 9. `shipped_artifacts::*` checks fresh generation, malformed/stale refusal, deterministic generation, and equivalent fallback. All three areas' artifact checks pass. |
| R1-F1.7 — Event-template trigger | The trigger imports `user_event_template@darkmatter:user-event-template`. CLI authoring and DMLS in-memory edit tests pass with the embedded contract. |
| R1-F1.8 — Permission comparison input | `.github/ci/permission-inputs.json` names the moved schema. Independently compared its bytes and the permission-default golden with pre-move commit `c99f67112`: both are unchanged. The schema's types are self-contained. `the_shipped_permission_defaults_are_unchanged` resolves the current defaults against that golden for both scopes, with absent and empty permissions. It passes. This does not claim the old base checker's move report resolves the new path. |
| R1-F1.9 — References and navigation | Active source/docs/skill scan finds no stale layout references; the remaining Claudine timeline entry is historical. `built_in_definitions::*` checks moved members, host extension members, and refusal to navigate into an unrelated same-named file. |
| R1-F1.10 — Base parity and aggregate API | `global_catalog::*`, `registration_baseline::*`, and Claudine `host_catalog::*` preserve the aggregate-reader API, document defaults, base `ctx`/`current`, and the host's two process members. |
| R1-F1.11 — Unused invalid namespace types | Public preparation now checks unused types; registration deliberately resolves first and performs its own single declared-type check. `kind_semantic_checks::*`, the CLI namespace rejection, DMLS located rejection, and registration-location test pass. |
| R1-F1.12 — Callable catalog documentation | `docs/topics/schemas/definition.md` names `registration/partials/functions.yaml`; `schema_validate_yaml` checks the documented output against the CLI. |
| R1-F1.13 — Call-check documentation | `docs/inline/call-check.md` names the six namespace files rather than the deleted aggregate. |
| R1-F1.14 — Context-library comment | The comment names the two namespace declarations. Regenerated artifact freshness checks pass. |
| R1-F1.15 — Content Policy watch guard | `content_policy_baseline` enables watching, requires the trigger directory, and excludes both registration inputs and Content Policy's shipped schema directory from discovery watches. Its protocol checks pass. |
| R1-F1.16 — Unused type refused before lowering | Independently ran the shipped `md schema validate` outside the checkout: a valid unused `string` type exits 0; unused `() -> string`, `enum()`, and `string(made-up)` each exit 1 at `types/u`, line 4. The shared parser refuses these before lowering. |

### Error contracts: all 20 instances

Darkmatter's [record validation](darkmatter/lib/src/user_events/contracts.rs)
checks the common record fields and selects detail by exact code. Its
[event type catalog](darkmatter/lib/src/user_events/inspection.rs) lends those
same declarations to handlers and the editor. The tolerant saved-record format
remains separate.

| Instance | Verification evidence |
| --- | --- |
| R1-F2.1 — Finished event | `error_record_contracts::a_code_and_its_segments_agree` and `detail_follows_the_codes_own_declaration` reject mismatched segments, extra kind/detail, and fractional exit status; the CLI contract-rejection test also passes. |
| R1-F2.2 — Immediate cause | `an_immediate_cause_has_its_own_contract` checks independent selection, the same invalid variants, and rejection of a second immediate cause. |
| R1-F2.3 — Shell exit status | The selected template declares `number(integer)`; public validation accepts omission/integer and rejects fraction/string/null. |
| R1-F2.4 — Reporting application | Event/cause tests require `app`, accept `md`, `claudine`, and `dmls`, and reject other values. |
| R1-F2.5 — Optional location | The record tests distinguish omitted location from explicit null. General SimplifiedSchema null behavior is unchanged. |
| R1-F2.6 — Handler-facing detail | `error_contract_guards::*` and DMLS `record_types::*` select the same closed detail contract. The shared `err` namespace stays an object, as required. |
| R1-F2.7 — Cancellation and nested cancellation | The declared cancellation record has its actual fields and required group/leg/initiating record. Public validation plus Claudine's real container cancellation and nested sibling-failure tests pass. |
| R1-F2.8 — Serialization and inheritance controls | Record/template suites preserve segment derivation, presence rules, severity overrides, and child-template inheritance. |
| R1-F2.9 — Stored format and external names | Saved snapshot round-trip tests preserve facets, detail, and cause. `an_external_host_publishes_codes_and_names_only` and the DMLS external-host tests retain names-only/open compatibility. |
| R1-F2.10 — Direct integer facts | `every_declared_fact_has_a_precise_type` walks all active contracts and permits only its explicit exceptions. Producer declarations and the direct numeric fields agree. |
| R1-F2.11 — Nested integer grammar limits | The same recursive check reaches nested `keyword.limit` declarations; those declarations now require integer values. |
| R1-F2.12 — Finite detail domains | Darkmatter and Claudine `error_contract_domains::*` compare declared tokens with the producers' vocabularies. Both resolver spellings remain accepted where producers use both. |
| R1-F2.13 — Inactive classifications | `Classification::as_schema` filters code/segment values by active membership. DMLS tests check `user_event`, `user_event_cause`, and `err`; planned templates retain their separate authoring path. |
| R1-F2.14 — Host state-code parity | DMLS uses built-in contracts for built-in hosts; only external hosts merge published state codes. `lifecycle_host_profile::sequence_state_codes_do_not_type_a_built_in_hosts_error` and the external-state control pass. |
| R1-F2.15 — Producer proof and handling facts | The recursive precision check, per-code valid event/cause examples, producer occurrence checks, CLI detail checks, and catalog inventory check pass. `check_occurrence` validates finished event/cause records; `check_record` validates CLI rows' code/detail contract, since those rows omit the full common fields. |
| R1-F2.16 — Preparation-failure fallback | `user_event_catalog::preparation_failure_preserves_original_facts_and_severity` preserves error visibility if preparation refuses. This remains an intentional fallback, not an excuse to omit producer checks. |
| R1-F2.17 — Authored scalar conversion | `a_scalar_written_for_an_envelope_string_is_converted` preserves ordinary frontmatter conversion. Captured template facts and code-selected detail remain strictly validated; `facts_lists_nulls_closed_detail_and_derived_fields_are_checked` passes. |
| R1-F2.18 — Child constraints and resume-setting | `a_child_keeps_every_inherited_value_constraint` and the exact-child index test cover the parent, resume, shell, and resume-setting contracts. Equality with a parent code does not select children. |
| R1-F2.19 — Fractional runtime facts | Claudine's `a_fraction_where_an_integer_is_declared_is_dropped` passes; integer contracts retain integer JSON values rather than publishing a fractional fact that loses its rendered message. |
| R1-F2.20 — Producer `certain` facts | Both `darkmatter.icmp_refusal` and `darkmatter.expression_glob` claim `certain`; their occurrence checks exercise the supplied facts against the selected contracts. |

### Runtime/editor agreement: all 17 instances

Darkmatter's [lifecycle call checker](darkmatter/lib/src/lifecycle/validate.rs)
selects the built-in host's shared contracts. Claudine's
[container preparation](claudine/lib/src/composition/sequence/preflight/containers.rs)
also calls it for nested containers, retaining the file and property that wrote
the handler. DMLS recognizes nested stacks through their declared schema types.

| Instance | Verification evidence |
| --- | --- |
| R1-F3.1 — Runtime outer error | Public preflight and `md compose` tests reject object-only `keys` on the guarded numeric column before initialization runs. |
| R1-F3.2 — Runtime cause | The corresponding independently guarded cause case is rejected by Darkmatter and Claudine preparation. |
| R1-F3.3 — Editor outer error | DMLS `record_types::the_calls_preflight_rejects_are_flagged` preserves the same rejection. |
| R1-F3.4 — Editor cause | That test and the integer hover/completion/call test verify the separately selected cause. |
| R1-F3.5 — Referenced sequence | `container_calls_tests` checks refusal and an accepting control at the authored location. The CLI live/dry-run test proves no task launches. |
| R1-F3.6 — Referenced group | The same placement matrix includes a group file and a selected group-catalog member. |
| R1-F3.7 — Inline containers | The placement matrix includes inline sequences, groups, and deeper group legs; both live graph preparation and check mode refuse the same impossible call. |
| R1-F3.8 — Nested editor handlers | DMLS `container_events::{reads,judged}` covers inline group/sequence, group/task files, and catalog forms. `a_key_named_like_an_event_is_no_stack` preserves ordinary user data. |
| R1-F3.9 — Called Markdown sequence | The runtime placement matrix includes a referenced Markdown child and checks its authored handler location. |
| R1-F3.10 — Shell-valued set | DMLS `an_error_read_in_a_preflight_shell_text_is_refused` matches the runtime's unavailable-global refusal for preflight shell text. |
| R1-F3.11 — Guard order | `the_order_of_true_conditions_does_not_matter` tests null-before-code, code-before-null, nested guards, and controls that prove no record. |
| R1-F3.12 — Shared family constraints | `user_events::inspection::tests` checks differing numeric/list/object rules, optionality, nullability, and unsupported incompatible alternatives. Only shared constraints survive. |
| R1-F3.13 — External/family protocol cases | DMLS's no-inventory request test preserves open behavior; the family guard test exposes only nested members every selected code declares. |
| R1-F3.14 — Loop conditions | Loop conditions do not bind `err`; registry/binding inspection confirms that DMLS and runtime cannot select error detail there. The container loop-gate test checks the action-call path separately. |
| R1-F3.15 — Other callers | Traced Darkmatter compose, Claudine compose/inline-compose, root sequence preparation, state/container loading, loop gates, and nested action operands to shared checking. Full suites also exercise these routes. Error contract selection does not depend on a referenced group's document schema. |
| R1-F3.16 — Rejection event location | `report_diagnostics/failure.rs` copies the rejection's source position. The CLI referenced-container test asserts the emitted line. |
| R1-F3.17 — Shell/on-error editor diagnostics | The preflight-shell request test covers `set`, `shell`, and `on_error`; DMLS reports the unavailable error read rather than silently omitting it. |

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

None. All previously reported classes, including their added sibling instances,
are closed. This review found no unchanged defective instance, repair regression,
or missed sibling to carry forward.

## Acceptance coverage and verification level

These requirements concern parsing, validation, composition preparation, and
editor protocol responses. Level 1 is appropriate throughout; none depends on a
terminal's rendering or keyboard encoder, browser behavior, or OS input.

| Spec requirement | Strongest relevant verification in this review |
| --- | --- |
| Source separation, namespace admission, unused types, preserved globals/defaults, permission defaults | Level 1 public API mutations, old-source comparisons, shipped CLI validation, and DMLS diagnostics. |
| Selected code/detail, common fields, causes, null handling, nested/list facts, inherited templates | Level 1 public schema results and real producer occurrence tests, plus CLI rejection wiring. |
| Guarded completion/hover, nested members, host boundaries, runtime/editor agreement | Level 1 DMLS protocol requests and actual runtime preparation/CLI invocations, including accepting controls and proof that refused tasks do not launch. |
| Cancellation and stored/external compatibility | Level 1 real cancellation execution, nested public-record validation, snapshot round trips, and external-host requests. |
| Artifact generation/fallback, moved definition locations, preparation reuse | Level 1 generator checks, malformed/stale artifact tests, matching/unrelated checkout navigation tests, and work counters enabled by the canonical recipes. |

### Input robustness

The invalid-shape default is a located refusal before execution; no invalid
namespace becomes an empty permissive declaration. Checked the actual shared
validators rather than multiplying tests for each namespace file.

- Namespace YAML: `builtin_namespaces` and `embedded_namespaces` cover mapping
  admission, duplicate keys, trailing/second documents, and absent/null/wrong-type/
  empty forms of the load-bearing header, schema, and local-type fields.
  Exceptions remain intentional: absent `extend` means declaration mode,
  `extend: false` is accepted, absent/empty local types are accepted, and only
  `env` admits the empty open schema. The ordinary whole-file reader now checks
  unused types too; CLI and DMLS tests prove its wiring and source location.
- Artifact JSON: `shipped_artifacts` covers provenance absence, null, wrong types,
  unknown members, invalid member positions, and fallback. Required nullable
  metadata uses the `present` deserializer rather than conflating null with an
  omitted field. Existing artifact admission checks identities and dependencies.
- Reviewed `serde(default)`, `Option`, `filter_map`, `unwrap_or_default`, and
  `.ok()` uses on the changed paths. The lenient provenance lookup affects only
  optional navigation; it does not admit invalid namespace contents. Contract
  preparation is checked by generator and public-result tests. No unchecked
  input-shape defect was found.

Error-record payloads are data rather than a new configuration format. Their
required-field, null, type, list-element, segment, and selected-detail checks are
verified separately by the public record tests above. Frontmatter's existing
scalar-to-string conversion is preserved; captured detail facts are strict.

### Checks run

All commands ran on Linux in this session. Focused slices used the area's
canonical `just test-slice`; the shared-parser area does not support that recipe,
so its full `just test` supplied both default and minimal-feature coverage.

| Check | Result |
| --- | --- |
| Darkmatter source/namespace/artifact slice | 190 passed. |
| Darkmatter error-contract/DMLS slice | 93 passed. |
| Darkmatter CLI/navigation/authoring slice | 146 passed. |
| Darkmatter registration/producer/family-guard sweep | 116 passed. |
| Claudine host/call/cancellation/CLI slice | 29 passed. |
| Claudine container placements, nested cancellation, snapshot round trips | 9 passed. |
| `just test` in `simplified-schema/` | 2,827 default-feature tests and 2,349 minimal-feature tests passed; none slow. |
| `just test` in `darkmatter/` | 20,664 passed, 10 skipped; none slow. |
| `just test --no-fail-fast` in `claudine/` | 17,851 passed, 16 skipped; none slow. |
| `just lint` in all three areas | Passed, including Claudine's source-guard tests and the Zed WASM compile check. |
| `just shipped-schemas --check` in all three areas | Passed. |
| Darkmatter `just user-event-catalog --check` | Passed: 158 templates, 172 active classifications. |
| `just check-tier-coverage` for all three areas | Passed: no stranded tests. |

The first full Claudine run stopped after 8,559 passing tests and six failures
in `completion_delayed`. I had run `just lint` concurrently: its
`lint-transport` prerequisite runs `_test claudine-cli` without `test-fixtures`,
replacing the shared `target/debug/claudine` executable while the full suite
expects those features. The missing-fixture control unexpectedly succeeded,
confirming the wrong binary was running. Rebuilding through the canonical slice
made all six pass (0.031–1.582 seconds). The final full run passed sequentially,
with no concurrent Cargo builds. This was review orchestration interference, not a
source defect or a repaired finding.

The changed/new tests are declared in their consolidated targets and selected by
live L1 recipes. Work-counter features are enabled. No new L2/L3/browser tier or
cross-OS execution is needed for this review; normal CI supplies cross-OS proof.

### Reported slow tests

The previous repair records a Linux test,
`registered_error_codes::container_events::a_container_handler_reads_the_error_like_a_root_one`,
at 5.2 seconds in the package and 3.9 seconds alone. Its recorded attempt split
the placements into the current `reads` and `judged` tests. The recorded largest
replacement was 3.0 seconds alone; subsequent recorded package runs had none
slow. The focused runs and all three areas' full runs in this review also have
no test at five seconds.

The previous repair additionally reports Windows `claudine-cli` with 279 slow
tests and WSL2 with 423. It attributes these to rig load and records an isolated
Windows run of `dry_run_task_turn_writes`: 240 tests in 87 seconds, with the first
ten at 5.1–5.4 seconds versus package figures of 11.3 and 8.9 seconds. Individual
names for those ten and the remaining slow tests, complete per-test before/after
figures, and isolated WSL2 times were not supplied. Those figures remain
unavailable in this review; this is reported evidence, not a new local timing
claim or an open finding. The record also reports the Windows doctor test
`doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing`
improved from 5.80 to 2.90 seconds alone after overlapping independent fixture
loads. Cross-OS measurements were not repeated here.

## Implementation record correction

Corrected the implementation log's statement that numeric facts named `minimum`,
`maximum`, `limit`, `used`, `requested`, `target`, and `version` remain `number`.
The repaired templates constrain their integer-valued occurrences; explicitly
fractional schema minimum facts remain allowed. The dated note in that paragraph
names the declarations and passing precision test used to verify the correction.
This is record maintenance, not a finding or a request for human review.

The spec was not edited. The previous review's `implemented` and `implemented-by`
claims were preserved; only its `next` link was added by this review.
