---
$schema: feature-review.yaml
ready: false
findings:
    - id: R3-F1
      priority: low
      description: Both list guides show output their example templates do not produce
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-01T19:38:23+00:00"
spec: 2026-11-26-list-documents/spec.md
implemented: true
implemented-by: claude/sonnet
repaired-on: "2026-12-01T19:44:53+00:00"
description: "A **feature** review of `2026-11-26-list-documents/spec.md`"
feature: 2026-11-26-list-documents/review-3.md
previous: 2026-11-26-list-documents/review-2.md
next: 2026-11-26-list-documents/review-4.md
---

# List documents review 3

The previous finding is verified fixed. Rendering, sequence integration,
registration compatibility, and editor behavior passed the focused checks.
One new documentation finding remains: both introductory list examples
show a file name their template does not produce. This needs a small example
correction, with no runtime change or human decision.

## Previous Finding Verification

The required instances are the child rows of review 2's repair ledger. Its
`result: fixed` claim was checked against the changed text, the runtime order,
a direct CLI reproduction, and re-executed tests.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — Nesting-limit documentation promises rejection before reading the ninth source | R2-F1.1 list guide; R2-F1.2 public limit comment; R2-F1.3 sibling wording in loading guidance and repo/caller skills | verified fixed | The guide now says “before the ninth renders” and explicitly includes its source in the read set. The public comment says the source has already been read. Searching the list implementation, Darkmatter and Claudine topic pages, and repo/caller skills found no remaining claim that this guard prevents the ninth read. A direct nine-file CLI chain returned exit 1, `dm.list.depth`, `/template/next` in the eighth list, and all nine files in `read_set`. Both the eight-list success and ninth-list refusal tests passed. | None |

Review 2 verified all ten findings from review 1 as fixed; none was left open
to carry forward. This review found no regression in those repairs. Current
tests reconfirm closed-state parity, declaring-checkout resolution, guarded
kind precedence, live schema slots, declaration locations, caller-schema
restrictions, callback refusal propagation, obsolete-key advice, and setup's
preservation of newer registrations. Review 1's test-input scheduling repair
remains unchanged. There are no author rulings under `## Human rulings` in
either earlier review.

## Unblocked Findings

### R3-F1 (low) — Both list guides show output their example templates do not produce

**Authority: defect in the examples' stated results.** Copying the complete
roster example from either the [list guide](darkmatter/docs/topics/list-documents.md#a-minimal-list)
or the [loading guide](darkmatter/docs/topics/loading-data.md#lists) and reading
it with `load_data` succeeds, but returns `slug: "wez-term"` and
`file: "wez-term.md"` for `WezTerm`. Both pages instead show `slug: "wezterm"`
and `file: "wezterm.md"`. A reader following the main authoring example gets
a different file name from the one documented.

The examples use `kebab_case(name)`, which inserts a word boundary inside
`WezTerm`. The generated ID uses the different list ID rule and correctly
remains `wezterm`. The runtime needs no repair.

| Instance | Site | Input checked | Observed result | Required correction |
| --- | --- | --- | --- | --- |
| R3-F1.1 | `darkmatter/docs/topics/list-documents.md:40`, expected output at line 61 | The complete first YAML example, copied without edits | Exit 0; `wez-term`, `wez-term.md`, ID `wezterm`; the Ghostty row agrees with the page | Make the template and displayed output agree |
| R3-F1.2 | `darkmatter/docs/topics/loading-data.md:1042`, expected output at line 1054 | The complete YAML example under “Lists,” copied without edits | The same mismatch for WezTerm; the Ghostty control agrees | Make the template and displayed output agree |

Change the two templates to `dasherize(name)`. That keeps the output the
pages already teach, matches the spec's example and the actual terminal
roster, and needs only two documentation edits. Re-running each copied
example with that single substitution produced the displayed slug and file
name. Changing the displayed output to `wez-term` would also be accurate,
but would teach a different naming rule from the roster these pages explain.

The related example in
`darkmatter/docs/use-skills/use-darkmatter/authoring.md` also uses
`kebab_case(name)`, but supplies no incorrect expected output; it is not a
failing instance. The checked Claudine sequence examples use literal suffixes
and correctly describe their output. No new runtime test or escaping layer
is needed for this wording repair.

## Blocked Findings

None. The recommended repair stays within the spec and requires no author
decision.

## Recurrence

None. R3-F1 is a mismatch between an example's string transformation and its
displayed output. R2-F1 concerned the timing of the depth guard relative to
source loading; that repair and all its required instances are complete.

## Requirement verification and test level

These requirements need Level 1: in-process results, filesystem effects,
CLI output, and headless language-server responses. The spec promises no
terminal-emulator rendering or keyboard, mouse, or focus behavior requiring
Level 2 or Level 3 evidence.

| Requirement | Verification checked |
| --- | --- |
| Built-in kind, closed root, invalid rows/declarations, reserved keys, empty lists, obsolete host rows key | Level 1 `list_rendering`, `list_yaml_validation`, registered-kind tests, CLI YAML-validation tests, and headless YAML editor diagnostics |
| Shorthand, explicit null, typed and ordered defaults, name checks, ID collisions, validation on a copy | Level 1 complete-row assertions in `list_rendering`, `list_data`, and Claudine `sequence_list_parity` |
| Caller values and isolation, declaring-file context, caller-bound file values, inline/file equivalence | Level 1 renderer and foreign-checkout suites, Claudine parity tests; inspection of shared caller lookup and retained file-origin handling |
| Caller requirements before templates, schema references/imports and slots, no actions or shell during a data read | Level 1 requirement, slot, denied-import/read, callback, shell-refusal, and Claudine launch/preflight tests |
| Per-call rendering over shared parsed sources, nested dependencies, cycles/depth and iteration budget | Level 1 `list_data`, renderer guard tests, registered-kind read-set tests; direct CLI depth/read-set probe |
| Authored origins through explicit conversion and destination validation; registered error codes and typed details | Level 1 data-read location assertions, declaration-site tests, error catalog, lifecycle error completion/validation, and Claudine blocked-handler test |
| Conservative declaration types, explicit contracts, open/closed rows, missing/denied/edited sources, stale observations | Level 1 `list_row_shapes` and headless `typed_list_editor`; source inspection confirms observations do not render templates |
| Format 3/4, embedded/installed registrations, shadowing, lazy loading, upgrade preservation | Level 1 `registered_list_kinds` and Claudine `registration_formats`; inspection of installed-format selection and publication |
| ConEmu consumes the real roster and optional URL; fleet keeps its authored roster | Level 1 five `conemu_roster` tests; checked the implementation record's fleet dry-run results and retained roster/fleet syntax |
| Authoring, loading, permissions, diagnostics, registration, editor and caller guidance | Reviewed affected guidance against the implemented paths; copied both introductory examples into CLI fixtures, exposing R3-F1 |

No verification-level mismatch was found. The selected tests ran from declared
targets. The tier-coverage check is recorded below.

### Input robustness matrix

The default for invalid list declarations is a located error with no returned
list. Explicit exceptions are absence of an optional declaration, valid empty
rows or template/schema mappings, and ordinary-data treatment of an absent or
unrecognized kind. Row values preserve authored nulls; a null declaration or
rows property is rejected. Passive validation leaves external schema references
unresolved and never evaluates templates.

| Shared validator or loader | Shapes and evidence checked |
| --- | --- |
| Rows and name validators | Missing/null/wrong-shaped rows; empty, mixed-invalid and invalid-only arrays; string shorthand; absent/null/non-string/blank names; authored generated keys including null. Public renderer and whole-YAML tests exercise the shared validators. |
| Template and schema-carrier validators | Absent/null/wrong-type/empty declarations, malformed expressions on empty lists, nonblank references, invalid union elements, and legal state unions. Public declaration-site, requirement-shape, schema-slot and renderer tests verify the outcomes. |
| Registration metadata admission | Inspected `list_rendering_envelope` and the shared member validator: required fields, null/wrong-type/blank rows-property, empty key lists, mixed/all-invalid elements, duplicates, and field wiring to the shared key-list validator. Current registered-kind tests exercise public registration and format restrictions. |
| Local YAML data loader | A copied valid list succeeded. Duplicate keys, a second YAML document, and malformed trailing content each returned exit 1, `dm.data.malformed`, and no document through the CLI. |
| Whole-YAML and manifest loading | Reviewed their located loader and version admission, plus existing duplicate/content/version tests. No new loader or configuration field was introduced by the latest repair. |

The required smell search covered the list modules, manifest reader and shared
member envelope. No new permissive default or silently discarded invalid field
was found. The list constructor's empty-vector fallback follows successful
strict rows validation; source-location fallbacks retain the failure, and the
editor's unknown shape is deliberately provisional rather than an executable
result.

### Executed checks

| Scope | Result |
| --- | --- |
| Darkmatter `just test-slice`: list data/rendering, foreign checkouts, declaration locations, requirement shapes, schema slots, whole-YAML validation, registered kinds, headless typed-list editor | 133 passed |
| Darkmatter `just test-slice`: row shapes, error catalog, renderer guards, lifecycle list diagnostics, list-specific CLI/YAML editor cases | 41 passed |
| Claudine `just test-slice`: sequence/list parity, actual ConEmu/roster, registration formats | 45 passed |
| `just check-tier-coverage darkmatter claudine` | Zero stranded tests |
| Direct isolated-home CLI probes | Nine-file depth/read-set behavior confirmed; both exact guide examples and their proposed one-function corrections executed; YAML control/duplicate/second-document/trailing-content cases checked |
| `md schema validate` on review 3 and the linked review 2 | Both valid; no problems |

All 219 selected tests passed. None reached five seconds; the longest was
2.980 seconds. These are focused review runs, not new full-area or cross-OS
results. The latest implementation repair changes one documentation line and
one source comment; no additional Rust implementation edit required a new lint
run.

## Implementation record corrections

Corrected two stale summaries in `implementation-log.md` in place: the Phase 2
description of directory-only context derivation, and the Phase 6 claim that
guarded kind lookup sees only shipped and registered definitions. Added a dated
note describing the false claims, current behavior, and the source/test evidence.
These record corrections are not findings or human review requests.

The spec was not edited. The previous review's `implemented` and
`implemented-by` claims are unchanged; only its `next` link was added.

## Repair

> **started at:** 2026-12-01T19:44:53+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Both list guides show output their example templates do not produce. Defect class: a documented example's template uses a string transformation whose result differs from the output shown beside it. | fixed | Both templates now use `dasherize(name)`; the sweep of `darkmatter/docs` found one more `kebab_case(name)` template (R3-F1.3). |
| R3-F1.1 | `darkmatter/docs/topics/list-documents.md:40` template matches displayed `wezterm` / `wezterm.md` | fixed | Template changed to `dasherize(name)`; the reviewer's single-substitution run produced the displayed slug and file. |
| R3-F1.2 | `darkmatter/docs/topics/loading-data.md:1042` template matches displayed output | fixed | Template changed to `dasherize(name)`; same substitution the reviewer verified. |
| R3-F1.3 | Sibling: `darkmatter/docs/use-skills/use-darkmatter/authoring.md:222` used `kebab_case(name)` with no displayed output | fixed | Changed to `dasherize(name)` so every roster example uses one rule. The installed skill copy was not republished from this session. |

### Outcome

**Complete.** Documentation-only repair; no Rust or runtime change, so no new tests were required.

- Parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0.
- Open IDs: none.
- Verification: `grep` shows no `kebab_case(name)` left under `darkmatter/docs`; the review's own copied-example probe with the `dasherize` substitution produced the displayed output. Full `just test` and `just lint` were not rerun because no code changed.

