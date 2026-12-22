---
$schema: feature-review.yaml
ready: false
findings:
  - id: R5-F1
    priority: high
    description: Union defaults lose the selected declaration's file origin
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-16T00:37:08-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-5.md
previous: 2026-12-05-repo-relative-file-values/review-4.md
implemented-by: claude/opus
repaired-on: "2026-12-16T05:50:08-08:00"
next: 2026-12-05-repo-relative-file-values/review-6.md
---

# Review of repository-relative file values

The fix is **not production ready**. All three findings in review-4 are
verified fixed for their required instances. A new sibling remains: when
different union arms declare the same relative default from different files,
the selected arm can receive another arm's file. Whole-file schema references
inside root unions also lose their defaults' declaring origins. The wrong
origin affects composition, validation, editor diagnostics, shell approval
discovery, and Claudine launches.

One unblocked finding covers that class and its complete sweep below. No
author decision is needed.

## Previous Finding Verification

Read review-1 through review-4, including the repair ledgers. None contains
an author ruling. Review-1's four findings, review-2's R2-F1, and review-3's
R2-F2 were already verified closed; no earlier blocked finding remains.
The new cases below were absent from the previous required-instance lists;
they do not turn the verified repairs into partial repairs.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1 — Enforced root-union matches still reject imported defaults in CLI composition | Review-4 ledger: R3-F1.17, .19, .24–.43; earlier container/origin cases checked as controls | **verified fixed** | Enforced scalar/list/referenced-root CLI cases pass, as do direct/approved composition, Claudine launch, sequence, dry runs, completion, copied-default matches, later materialization, conversion, and typed-shell checks. Inspected every added context transfer. Details below. | None of the required instances. R5-F1 is a newly found sibling involving multiple declaring files or whole-file union arms. |
| R4-F1 — A receiver-side neighbor makes an invalid eager default succeed | R4-F1.1–.31, including clean controls and late additions | **verified fixed** | Receiver-only and declaring-directory matrices refuse the default from its declaring context. Reference and preflight readers do not follow the neighbor. CLI, editor, and Claudine controls pass with their established handling of optional invalid values and passive editor checks. | None of the listed instances. The new multiple-declaration and whole-file-arm cases are R5-F1. |
| R4-F2 — An unselected file arm changes validation of a plain-string default | R4-F2.1–.21, including setters and tuple additions | **verified fixed** | All selected-text/default controls pass. Inspected the shared arm-confirming walk and tuple provenance/traversal. The selected text remains `./note.md`, while its other eager leaf retains its binding. | None. R5-F1 concerns the origin of a selected file interpretation, rather than rewriting a selected string interpretation. |

These groups account for every child in review-4's ledger:

| Required instances | Verification evidence |
| --- | --- |
| R3-F1.17, .24–.25 | Actual `md compose` and `md schema validate` cases for enforced scalar, file-list, and referenced-root defaults pass in `file_value_cli`; public direct/approved counterparts pass in `file_value_composition`. |
| R3-F1.19, .32, .37–.39 | Actual Claudine compose/sequence and dry-run cases pass. `post_shell_validate`, `launch_control_refusal`, and completion pair selected operands with `EffectiveSchema::with_file_values`; completion's bound-default unit test passes. The live loop passes its bindings to completion. |
| R3-F1.26–.31, .33 | Direct composition, shell preflight, reference CLI, schema CLI, editor controls, inline/single-schema defaults, and nonmatching enforced controls pass. The nested single-schema match remains suggestion-only, as before. |
| R3-F1.34 | Inspected `pipeline/mod.rs`: the preflight source is captured before document default materialization, so the nested approval pass prepares the declaring origin itself. Approved composition tests pass. |
| R3-F1.35–.36, .40–.42 | Inspected operand/default verdict views and their occurrence scopes. Copied defaults, conversion, later eager leaves, and typed shell values pass their public composition tests. |
| R3-F1.43 | Printed composed copies have no saved bindings. Their lookup follows their own text and location, the specification's explicit printed-copy limit. No stronger guarantee is imposed. |
| R4-F1.1–.6, .10, .22, .24 | Six shapes × plain/union leaves, declaring-only/shadowed/rooted controls, receiver-only targets, and declaring-directory cases pass. Failed file selections retain their declaring context for the verdict. |
| R4-F1.7–.9, .11–.14, .23 | Referenced/newly matched trigger defaults, written null, transclusion readers, no-target attribution, shell approval discovery, and reference validation pass. The written-null problem remains at the authored value under the existing attribution contract. |
| R4-F1.15–.16, .29, .31 | Schema CLI refuses from `types/`, naming the default. DMLS reports the union-leaf failure at its import; its plain eager-file case retains the existing passive suppression, also used by the missing-everywhere control. A union failure need not acquire a new file-reference detail. Neither difference violates this spec. |
| R4-F1.17–.21, .28 | Prompt/container early validation does not accept the missing default; status is invalid and launch controls retain no valid default. Actual compose drops the invalid optional property with a warning; the sequence task refuses. Neither provider receives the neighbor. These preserve existing Claudine contracts. |
| R4-F1.25–.27, .30 | Inspected `DefaultFile::{Selected, Unselected, NotLocal}`, failed-selection occurrence binding, format checks, and document materialization. Embedded schemas have no disk declaration to preserve; the existing receiver context is appropriate there. |
| R4-F2.1–.8, .13–.16 | Seven selected-text shapes with and without a note, plus no-file-arm/authored/inline controls, pass. Six actual CLI shape tests accept in both validation and composition. |
| R4-F2.9–.12 | DMLS and Claudine prompt/container checks preserve the selected string default without diagnostics, invalid status, dropped optionals, or lost launch defaults. |
| R4-F2.17–.18 | Selected text plus a separate eager binding passes. Setter tests check nested, whole-key, and JSON `--set` forms and the selected-file control. |
| R4-F2.19–.21 | The imported tuple-position default selects `types/note.md` despite a neighbor. Inspected index entries in `atom_default_files` and `prefixItems` traversal in the shared rewrite walk. |

## Unblocked Findings

### R5-F1 — Union defaults lose the selected declaration's file origin

**Authority: spec.** “A caller setter resolves from the launch directory, a
document value or default from its source context”; “Apply the rule at each
selected file leaf, including lists, mappings, defaults, and selected union
arms”; and “Schema selection, `match(...)`, completion, and diagnostics keep
the original origin and use the selected path where needed.” Acceptance
criteria 2 and 3 require consistent selected-file spelling and access. A
discriminator selecting one of two imported document types is realistic
input: both types can naturally default a file beside their own definitions.

**Defect class:** default provenance is collapsed across schema alternatives
or omitted when an alternative is a file reference, before the selected
alternative can determine the default's file identity.

For example, create these files and a `note.md` beside each type file, with
different body text:

```yaml
# first/types.yaml
kind: schema
types:
    Tagged:
        kind: literal(first)
        spec: file(eager; default(./note.md))
```

```yaml
# second/types.yaml
kind: schema
types:
    Tagged:
        kind: literal(second)
        spec: file(eager; default(./note.md))
```

```markdown
---
$schema:
    paths: "Tagged@../first/types.yaml | Tagged@../second/types.yaml"
paths:
    kind: second
---
SPEC={{ paths.spec }}
::file {{ paths.spec }}
```

Save the prompt as `docs/prompt.md`, then run from the repository root:

```sh
md compose docs/prompt.md
```

Expected: `SPEC=second/note.md` and the second note's body. Actual: exit 0,
`SPEC=first/note.md` and the first note's body. Actual Claudine compose and
sequence commands deliver that same wrong file to a fake provider. This is
an incorrect selected identity, not merely a display difference.

Remove only `first/note.md`, leaving the selected second note present:

```sh
md schema validate docs/prompt.md --output json
```

It exits 1 and attributes the failure to `first/types.yaml`. Removing only
the selected `second/note.md` instead still permits composition using the
first note. The same value determines both erroneous acceptance and
erroneous refusal.

In the Simplified Schema package,
[`DefaultFiles` and `ImportEngine::default_files`](simplified-schema/lib/src/resolve.rs)
key origins only by value path and keep the first declaration. Inline root
arms likewise merge origins with `entry(path).or_insert(file)`. Both
root-union readers' file-reference branches merge definitions and imports
but omit the referenced defaults' provenance, including the arm file's own
defaults. The comments stating that the first arm wins describe the current
implementation; they are not an author decision allowing a selected second
arm to read the first arm's file.

In Darkmatter,
[`DefaultSites::origin` and `EffectiveSchema::complete`](darkmatter/lib/src/markdown/schemas/mod.rs)
choose the origin by value path without consulting the selected declaration.
[`DocumentFiles::select_default_leaves`](darkmatter/lib/src/markdown/compose/document_files.rs)
and `EffectiveSchema::select_default_files` then resolve from that origin.
The new arm-confirming walk can confirm that the value is a file, but cannot
recover the lost declaration. The resulting binding and diagnostic origin
are consistently wrong in later consumers.

For whole-file union arms, replace the prompt's schema with:

```yaml
$schema:
    - ../first/schema.yaml
    - ../second/schema.yaml
kind: second
```

Each referenced file declares `$schema: { kind: literal(first or second),
spec: file(eager; default(./note.md)) }`. Composition searches beside the
prompt, rather than beside `second/schema.yaml`. A `docs/note.md` makes it
succeed with that wrong file. When the union itself lives in
`types/union.yaml`, it searches `types/` instead. This is the same provenance
class through the two whole-file-arm readers.

The sweep used existing temporary-checkout fixtures with one changed schema
shape or one removed note per case. All probes called public composition,
validation, preflight, reference, or protocol results, or the actual CLI.
Controls keep the original single-import fixtures and explicitly select the
first arm. The source-origin projection and every affected decision within
the boundary are included below.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R5-F1.1 | Inline root-union imports | Two imported scalar defaults; `kind: second` | Binds `first/note.md` | Bind `second/note.md` |
| R5-F1.2 | Object-union imports | Two imported tagged objects | Binds first note | Bind selected second note |
| R5-F1.3 | List-item union | Same tagged object in `paths[0]` | Binds first note | Bind selected second note |
| R5-F1.4 | Dictionary-value union | Same object in `paths.main` | Binds first note | Bind selected second note |
| R5-F1.5 | Root-pattern union | Same object in root `main` | Binds first note | Bind selected second note |
| R5-F1.6 | Tuple-position union | Same object in tuple position 0 | Binds first note | Bind selected second note |
| R5-F1.7 | Referenced root schema with named-type imports | Union in `types/schema.yaml` | Binds first note | Bind selected second note |
| R5-F1.8 | Trigger payload with named-type imports | Matched trigger declares tagged object union | Binds first note | Bind selected second note |
| R5-F1.9 | Markdown root-union file-reference reader | Two whole-file arms, with/without receiver note | Without receiver note, false refusal from `docs/`; with one, binds `docs/note.md` | Bind second arm's note in both cases |
| R5-F1.10 | Standalone root-union file-reference reader | `types/union.yaml` references two whole-file arms | False refusal from `types/`, even with receiver note | Bind second arm's note |
| R5-F1.11 | Mixed inline/file-reference arms | Inline first default, referenced second default, with/without receiver note | False refusal from `docs/` or binding to `docs/note.md` | Bind second arm's note |
| R5-F1.12 | Default origin projection and final verdict | Missing first note; then missing second note, selected second in both | First missing: refuses and names first declaration. Second missing: accepts first note | Accept present selected note; refuse missing selected note and name its declaration |
| R5-F1.13 | Actual schema-validation CLI | First note absent, second present | Exit 1, default origin `first/types.yaml` | Exit 0 |
| R5-F1.14 | Actual composition and transclusion | Both notes present; direct typed transclusion | Exit 0, prints and reads first note | Print and read second note |
| R5-F1.15 | Shell approval discovery | Notes contain distinct `echo first` / `echo second` body commands | Offers `echo first` | Offer `echo second` |
| R5-F1.16 | Reference graph/validation | Notes contain distinct broken links; commands removed before reference check | Visits first note and reports `./first-gone.md` | Visit second note and report `./second-gone.md` |
| R5-F1.17 | DMLS diagnostics | File-or-literal default, first note absent, second present | False diagnostic naming first declaration | No default failure |
| R5-F1.18 | Claudine prompt/container pre-validation | First note absent, second present | Drops valid optional `/paths/spec` as an invalid default in both modes | Keep the valid default |
| R5-F1.19 | Claudine status decision | Same prompt/container inputs | Reports `Invalid` | Report valid/defaulted |
| R5-F1.20 | Claudine launch-control default decision | Same inputs, requesting `paths` controls | Omits the valid default | Retain it |
| R5-F1.21 | Claudine compose through completion/provider launch | Both notes present, fake provider | Provider receives first note | Provider receives selected second note |
| R5-F1.22 | Claudine sequence preflight/task/launch | Same prompt as a sequence task | Provider receives first note | Provider receives selected second note |
| R5-F1.23 | First-arm selected controls | All eight named-import shapes in .1–.8 with `kind: first` | Clean: binds first note | Same |
| R5-F1.24 | Single-import and inline-default controls | Existing declared-note/enforced-match cases | Clean: correct declaring file and binding | Same |
| R5-F1.25 | Selected ordinary-string arms and caller setters | Existing text-default and nested/whole-key/JSON setter cases | Clean: string remains raw; file control stays bound | Same |
| R5-F1.26 | Already selected values in later verdicts | Copied-default, typed-shell, later-leaf and completion controls | Clean: preserve the identity they received | Same; repair the originating selection rather than adding a consumer-specific rewrite |

Preserve origin per default declaration through union assembly, including
whole-file arms, and use the applicable declaration's context before
selecting and binding its file. Equal relative text from different files
must not erase that distinction. Keep existing behavior for genuinely
ambiguous alternatives and for selected ordinary strings. This addresses
the fault at its source; adding more downstream origin reconstruction would
leave the same harm in another consumer. Update the misleading first-arm
provenance comments alongside the repair. No new syntax, approval rule, or
file-access exception is required.

## Blocked Findings

None. R5-F1 can be repaired within the specification.

## Recurrence

R5-F1 is a **sibling missed by earlier sweeps**, principally review-3.md
R3-F1 and review-4.md R3-F1/R4-F1: those findings concerned defaults judged
from the wrong source context. Review-4's R4-F2 also exposed selection of an
unselected declaration, but its repaired file-versus-string cases remain
fixed. This review does not establish that the latest repair introduced the
new origin loss.

Those sweeps should have checked two imported declarations at the same value
path, with a discriminator selecting the later arm, and whole-file root-union
arms through both schema readers. They tested one declaring file against a
receiver, or a file declaration against a text alternative. The table now
includes all those origins, the remaining arm readers, and the later
acceptance, refusal, diagnostic, approval, and launch decisions.

This remains a bounded requirement: a selected file default resolves from
the declaration that supplies it. The finding uses ordinary existing schema
syntax and reads the wrong file, so high priority is warranted; no broader
protection layer or arbitrary-input guarantee is requested.

## Verification and requirement coverage

Used the Darkmatter, Rust testing, Just, biscuit-file, Simplified Schema,
Claudine, and OS guidance. All execution here was on Linux. The probes
extended declared L1 test modules, then all five touched Rust test files
were restored byte-for-byte to their original working-tree contents. No
production code, spec text, or spec frontmatter was changed by this review.

| Spec acceptance criterion | Appropriate verification level and evidence |
| --- | --- |
| 1 — Git-list spelling and dirty/clean comparisons | L1 public composition and actual `md`/Claudine CLI tests cover root/subdirectory and implicit/explicit/absolute references, staged/untracked/source lists and clean controls. |
| 2 — Caller/document/default/with spelling, nested/union selection, eager/lazy rules | L1 composition, setter, default, and CLI tests cover the repaired cases. R5-F1 is the remaining selected-default origin defect; its failures are measured at L1 public APIs and actual CLIs. |
| 3 — Bound readers, equal ordinary strings, missing lazy values, mutation containment | L1 file-value composition/transclusion controls cover bound versus ordinary lookup. Inspected existing read/effect tests for lazy neighbors and root refusal; no terminal input or rendering behavior is involved. R5-F1 shows a newly incorrect initial binding reaching the transclusion reader. |
| 4 — Parent/child transfer, sequences, isolation, retry/loop replacement | L1 transclusion tests plus Claudine file-value controls and source inspection of bound sequence senders and task states. Previously verified transfers remain intact; the new provider probes expose the upstream default selection error. |
| 5 — Launch checkout, outside/foreign files, aliases and platform separators | L1 composition controls cover no checkout, foreign/outside files, linked worktrees and Unix symlinks. Inspected the existing native-Windows test and prior recorded OS evidence. This review makes no new cross-OS claim; new cross-OS proof is left to CI. |
| 6 — Shell arguments and approval parity | L1 actual CLI argv-recorder tests pass for root/below-root and lifecycle commands; reviewed migrated `absolute()` call sites. R5-F1.15 identifies wrong command discovery caused by the new incorrect binding. |
| 7 — Stored structured references and rereads | Existing L1 `file_value_effects` tests and destination-resolution implementation cover unshadowed/shadowed/missing/foreign destinations, rereads and mutation boundaries. This review found no new stored-reference defect. |
| 8 — Printed frontmatter and data-report Markdown | Actual L1 CLI tests pass for both printed and data-report documents. |

These are filesystem, schema, and process contracts. L1 is the appropriate
level; the spec introduces no terminal-encoder, keyboard, or rendered-style
requirement needing L2 or L3.

Initial verification passed 143 composition tests, 103 schema/file-value CLI
tests, and 77 Claudine file-value/default/completion tests. The Claudine run
had the two reported slow tests below. All 11 existing DMLS default tests
also passed in the probe run. Independent failing probes and observation
probes established the new finding; their deliberate failures are not
claimed as passing validation. On the restored tree, the 182-test
setter/transclusion/editor slice passed with no slow tests. Its exact filter
was `test(/^file_value_transclusion::/) | test(/^required_defaults::/) | test(/^compose_setters::/)`.

Simplified Schema's 92 default/occurrence tests also passed with no slow
tests. That area's `test-slice` recipe cannot reuse its build, so the run
used its canonical `_test` recipe with the same `work-counters,terminal`
features and `BISCUIT_TEST_NARROW='test(/^required_defaults::/) | test(/file_match::tests::a_supplied_occurrence/)'`.
`just check-tier-coverage` reported zero stranded tests in Darkmatter,
Claudine, and Simplified Schema. Inspected their consolidated target/module
declarations and the recipe features; the relevant tests are compiled and
selected as L1.

### Input robustness matrix

No file-format loader or configuration field validator was added by this
repair. It changes the interpretation and origin of already parsed schema
defaults and template values. The configuration-array helper still uses the
existing validated default plan; it changes no field's admission rule.
Accordingly, no new format/field-shape matrix is required.

Checked the changed origin/default paths for `serde(default)`, permissive
`Option` handling, `filter_map(as_str)`, `unwrap_or_default()`, and discarded
parse results. The relevant defect is discarded/collapsed provenance, not
malformed-input admission. Existing default tests exercise absent/null,
wrong-type and explicit-empty behavior through the public shared validator.
Absence and null intentionally share defaulting behavior. R5-F1's matrix
instead varies both real declaring origins, selected arm, target existence,
container shape, and the decisions consuming the origin.

### Reported slow tests

These were previously reported and have recorded attempts. They are not
new findings, and no third speed attempt was made here.

| Test in `claudine-cli::l1` | OS | Earlier alone / package or module | Earlier attempts | This review's slice |
| --- | --- | --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Linux | 11.8 s / 13.1–16.5 s | Shared default-plan synchronization/scratch changes measured 11.83 s without improvement and were reverted; cheaper fixture still about 8.9 s, while the proposed Markdown-sequence alternative was refused | 12.407 s |
| `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` | Linux | 9.4 s / 13.3 s | Same recorded shared-cost attempts; earlier record does not provide a complete per-test before/after split | 9.942 s |

Other historical reports remain reports, not fresh measurements:

- Linux `preflight_execution_parity::{a_task_files_inline_body_step_runs_its_approved_command,a_task_files_inline_body_step_refuses_an_unapproved_command_before_the_run}`: about 7.2 s earlier, 8.433/7.522 s in review-4's slice. Complete alone/package splits are absent. The prior shared-cost attempts remain the record.
- Linux DMLS: the latest repair names seven unchanged tests at 5.06–6.08 s: `claudine_task_guards::{task_guards_group,task_guards_inline_sequence,task_guards_nested_lifecycle}`, `lifecycle_host_profile::resume_pacing::{resume_completes_delay_backoff_and_backoff_values,a_malformed_resume_delay_is_flagged_at_its_delay_key}`, and `registered_error_codes::container_events::reads::{inline_sequence,task_file}`. Earlier related families measured 3.9–4.9 s alone. No new speed attempt is claimed.
- Linux Claudine: latest full run reports 545 slow tests, within prior reports of 526–921 under load. Earlier named cases include the two inline-list tests above, `task_input_precedence::{a_present_setter_target_outranks_a_missing_task_file_with,a_missing_setter_target_outranks_a_task_file_with,a_task_file_with_decides_without_a_setter}` (8.0–8.8 s), `dry_run_body_mode::{admitted_standalone_task_group_registers,standalone_task_group_conflict_precedes_competing_group}` (11.2/10.9 s in-package, 8.9 s alone), and `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching` (10.0 s in-package, 8.2 s alone). The aggregate lacks complete individual timings. `with_file_provenance::a_task_file_with_resolves_from_the_task_file_in_another_directory` was reported at 3.9–5.7 s without a complete timing split.
- Native Windows: the latest repair split compose/sequence loops into separate tests. `file_value_an_enforced_match_default_passes_the_sequence_dry_run` measured 6.36 s after the split; `file_value_a_sequence_default_missing_beside_its_declaration_never_reads_the_receivers_note` 6.38 s. Their original combined tests were 9.07/7.67 s in-package. `file_value_an_enforced_match_default_runs_as_a_sequence_task` measured 6.59 s before, 7.03 s in-package and 5.43 s alone after the recorded attempts. The first two were not remeasured alone. Existing sequence controls measured 5.56/6.02 s. Earlier Windows and WSL reports, aggregate slow counts, and load-sensitive LSP timeouts remain in review-4's record; they do not establish a new readiness defect here.

## Implementation record corrections

Corrected the implementation log's Phase 2 current-status statements that
still said enforced imported matches, receiver-only missing defaults, and
selected string defaults were broken after the latest repair. Added the
dated `Review-5 record correction — 2026-12-16` with the passing commands'
scope, slow timings, and the newly reproduced sibling. Historical dated
results remain historical. These factual corrections are not findings or
human-review requests. The spec was left unchanged.

## Cycle verdict

**Verdict: `stop`.** The finding count has fallen overall, but successive
repairs keep exposing another edge of the same default-origin problem,
including a regression introduced by one repair. The remaining defect is
well specified, yet the current provenance representation cannot express
the required distinction between two declarations at the same value path;
the approach needs reworking before another automated round is likely to
produce a ready review. No unresolved author decision would remove that
structural limitation.

The table counts parent findings, not reproduction rows. Repair counts are
the repair ledger's reported dispositions; the last column records what the
following review actually verified.

| Review | Findings by priority and subject | Repair reported fixed | Repair disputed / left open | Subsequent verification |
| --- | --- | ---: | --- | --- |
| 1 | **2 high:** eager leaves materialized too late; file identity lost across handoffs. **2 medium:** equal-text origin confusion; overlapping path-alias normalization. | 4 | 0 / 0 | All enumerated instances closed; default and setter siblings appeared in review 2. |
| 2 | **2 high:** nested defaults arrive after readers; computed-index setters lose identity. | 2 | 0 / 0 | Default instances closed; setter finding remained partially open because function-selected copies deliberately lost identity. |
| 3 | **2 high:** setter copies lack the original expression context; imported defaults judged from the receiver during union selection. | 2 | 0 / 0 | Setter finding closed; imported-default finding remained partially open for enforcing matches in real CLI/completion paths. |
| 4 | **2 high:** enforcing matches reject valid imported defaults; receiver neighbors satisfy invalid eager defaults. **1 medium:** an unselected file arm rewrites a string default. | 3 | 0 / 0 | All required instances closed in review 5; another default-origin sibling appeared. |
| 5 | **1 high:** union defaults lose the selected declaration's file origin. | 0 | 0 / 1 | No repair is recorded; the finding remains open. |

Thus the review-time totals are **4 → 2 → 2 → 3 → 1**, with high-priority
counts **2 → 2 → 2 → 2 → 1** and medium-priority counts
**2 → 0 → 0 → 1 → 0**. The numerical improvement is real, but it does not
show a steadily shrinking remainder within default handling. Reviews 2–5
all mark recurrence: default timing expanded into declaring-file lookup,
then union checks and later verdicts, then failed selections and non-file
alternatives, and now multiple declarations and whole-file union arms.
Earlier reproductions usually stay fixed while a new ordinary case replaces
them. In contrast, the handoff class did converge: after the repair stopped
reconstructing setter expressions and carried their original evaluated
bindings, reviews 4 and 5 found those required cases closed.

Source inspection confirms the distinction behind this verdict:

- In `simplified-schema/lib/src/resolve.rs`, `DefaultFiles` is a map from a
  value path to one file. `ImportEngine::default_files` and both inline
  root-union assembly loops retain the first file with `or_insert`, losing
  the selected later declaration. Both whole-file union-arm branches carry
  schemas and imports without carrying their default provenance.
- In `darkmatter/lib/src/markdown/schemas/mod.rs`,
  `EffectiveSchema::complete` assigns origin through `DefaultSites::origin`
  using only the applied value path. It cannot distinguish the selected
  declaration. The default engine's `AppliedDefault::pointer` also explicitly
  names the first declaration when defaults have equal values, so merely
  switching that lookup to the existing pointer would not establish the
  selected origin.
- `DocumentFiles::select_default_leaves` and
  `EffectiveSchema::select_default_files` consume that origin. The
  `retain_selected_defaults` walk checks whether a selected interpretation
  is a file, but cannot recover a declaration already discarded upstream.
  Conversely, current `bind_setter_files` reads the original bound result
  from `DataRanges`; the former restricted reevaluation is gone.

The latest review asks for one semantic invariant across its 26 instance
and control rows: choosing the second declaration must select the second
file, reject its absence, and attribute any failure to that declaration,
independently of a first-arm or receiver-side neighbor. This must also hold
for whole-file arms through both schema readers, and reach composition,
validation, editor diagnostics, approvals, and Claudine launches. That is a
clear boundary, but it spans schema assembly and default preparation rather
than one remaining consumer. Another local projection repair is not a
credible basis for predicting closure in one round.

No author ruling is pending. The function-call exception for setter copies
contradicted the spec and was removed. Review 2's request to confirm broader
early default preparation was resolved by review 3 against the existing
documented contract. The disputed raw directive scan was not established as
a file-identity defect; review 5 also accepted the passive editor handling
and optional-property warning behavior disputed or adjusted during review
4's repair. None of these disputes remains an unresolved choice.

Before restarting the cycle, rework provenance so each default declaration
retains its source through named-type expansion, whole-file union assembly,
layering, and application. The selected declaration must supply both the
file-resolution context and diagnostic origin before any binding is made;
equal relative text must not collapse distinct declarations. Keep the
spec's existing behavior for ambiguous alternatives and ordinary strings,
and establish this invariant with the latest review's selected-first/second,
missing-target, receiver-neighbor, and consumer controls while retaining the
earlier repaired cases. No spec relaxation is needed; the prerequisite is a
change to the provenance approach, rather than another downstream origin
reconstruction.

This verdict used the review history and source inspection. It adds no new
findings or repairs and claims no new test execution.

## Repair

> **started at:** 2026-12-16T05:50:08-08:00

### Finding Ledger

An earlier, unrecorded attempt left an implementation (`simplified-schema/lib/src/resolve/default_origins.rs`, contested-default lookup in Darkmatter's `DefaultSites`) and some tests in the tree. This ledger re-verifies that work row by row; it does not carry the earlier claim over.

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F1 | Union defaults lose the selected declaration's file origin. **Class:** a default's declaring-file provenance is keyed only by value path, so alternatives that declare the same path from different files collapse to the first, or a whole-file alternative contributes none, before the selected alternative can decide which declaration supplies the file. Sweep: `grep -rn "default_files\|contested\|DefaultSites\|default_file_at\|or_insert"` over `simplified-schema/`, `darkmatter/`, `claudine/` (read-only sweep subagent), 34 rows below | fixed | All 35 child rows closed below (26 fixed, 9 clean). Core: `ResolvedSchema::contested_defaults` keeps each declaration with its arm schema (`simplified-schema/lib/src/resolve/default_origins.rs`), carried through `ImportEngine::default_files`, both inline root-union loops and both whole-file-arm readers (`join_root_union`); Darkmatter `DefaultSites::origin` picks the arm the completed value matches. This cycle added the conversion re-attribution (.28), the matched-arm pointer (.29) and its per-plan validator memo, plus consumer tests for every row |
| R5-F1.1 | Inline root-union imports: two imported scalar defaults, `kind: second` → bind `second/note.md` | fixed | `scalar imports` shape added to `tagged_shapes` (fixture `Note` type); `file_value_union_default_resolves_beside_the_matched_arms_declaration` binds `{kind}/note.md` for both kinds, in `darkmatter/lib/tests/l1/file_value_composition.rs` |
| R5-F1.2 | Object-union imports → bind selected second note | fixed | `object` shape of the same test, both kinds: passes |
| R5-F1.3 | List-item union `paths[0]` → second note | fixed | `list` shape (`paths[0].spec`), both kinds: passes |
| R5-F1.4 | Dictionary-value union `paths.main` → second note | fixed | `dictionary` shape (`paths.main.spec`), both kinds: passes |
| R5-F1.5 | Root-pattern union `main` → second note | fixed | `root pattern` shape (`main.spec`), both kinds: passes |
| R5-F1.6 | Tuple-position union → second note | fixed | `tuple` shape (`paths[0].spec`), both kinds: passes |
| R5-F1.7 | Referenced root schema with named-type imports (union in `types/schema.yaml`) → second note | fixed | `referenced root` shape (`$schema: ../types/schema.yaml` holding the tagged union), both kinds: passes |
| R5-F1.8 | Trigger payload with named-type imports (tagged-object union) → second note | fixed | New `file_value_trigger_union_default_resolves_beside_the_matched_arms_declaration`: a trigger payload holding the tagged union binds `first/note.md` / `second/note.md` per kind (previously checked only by hand) |
| R5-F1.9 | Markdown root-union whole-file arms, with and without a receiver note → second arm's note | fixed | `whole files` shape binds the second arm's note with the receiver `docs/note.md` present (shape test) and absent (new `file_value_union_default_binds_the_matched_arms_note_without_a_receiver_note`, which also prints `{kind}/note.md`) |
| R5-F1.10 | Standalone root-union file (`types/union.yaml`) referencing two whole-file arms → second arm's note | fixed | `union file` shape (`$schema: ../types/union.yaml` with two whole-file arms) in both tests above: binds `{kind}/note.md`, no refusal from `types/` |
| R5-F1.11 | Mixed inline/file-reference arms, with/without receiver note → second arm's note | fixed | `root arms` shape (inline first arm, referenced second) in both tests: `kind: second` binds `second/note.md` with and without a receiver note; `kind: first` binds the document's own `docs/note.md`, its declaring file |
| R5-F1.12 | Default origin projection and final verdict: missing first note accepts; missing second note refuses and names second declaration | fixed | `file_value_union_default_is_judged_and_attributed_by_the_matched_arm`: first note missing → composes `second/note.md`; second missing → refusal names `second/types.yaml`, never `first/types.yaml` |
| R5-F1.13 | Actual `md schema validate --output json`, first note absent → exit 0 | fixed | New `file_value_cli::file_value_union_default_validation_judges_the_matched_arms_note` (`darkmatter/cli/tests/l1/file_value_cli.rs`), actual `md schema validate --output json`: first note absent → exit 0; second absent → exit 1 naming `second/types.yaml` only |
| R5-F1.14 | Actual `md compose` and direct typed transclusion → print and read second note | fixed | New `file_value_cli::file_value_union_default_composition_reads_the_matched_arms_note`, actual `md compose`: prints `SPEC=second/note.md` and the second note's distinct body through `::file`, never the first's |
| R5-F1.15 | Shell approval discovery → offer `echo second` | fixed | New `file_value_union_default_preflight_offers_the_matched_arms_command`: `approval_set()` is exactly `["echo second"]` |
| R5-F1.16 | Reference graph/validation → visit second note, report `./second-gone.md` | fixed | New `file_value_union_default_reference_validation_visits_the_matched_arms_note`: issues name `second-gone.md`, never `first-gone.md` |
| R5-F1.17 | DMLS diagnostics, file-or-literal default, first note absent → no default failure | fixed | New DMLS `required_defaults::a_union_file_default_is_judged_beside_the_selected_arms_type_file` (`darkmatter/dmls/tests/l1/required_defaults.rs`): file-or-literal default, first note absent → no `schema_default` diagnostic; second absent → one, naming `second/types.yaml` |
| R5-F1.18 | Claudine prompt/container pre-validation, first note absent → keep valid optional default | fixed | New `composition::schema::defaults_tests::a_union_default_is_judged_beside_the_matched_arm` (`claudine/lib/src/composition/schema/defaults_tests.rs`): prompt and container `pre_validate` keep `/paths/spec`, `dropped_optionals` empty. Converse `a_union_default_missing_beside_the_matched_arm_is_dropped_and_names_it`: second note absent → both modes drop `/paths/spec`, its `NoMatch` resolved from `second/`. No production change was needed in Claudine: it reads Darkmatter's effective-schema defaults |
| R5-F1.19 | Claudine status decision → valid/defaulted | fixed | Same tests: status state for `paths` is valid/defaulted in both modes; `Invalid` in the converse case |
| R5-F1.20 | Claudine launch-control default decision → retain default | fixed | Same test: `authored_launch_controls(…, &["paths"], …)` has no refusal and its defaults include `paths.spec` in both modes |
| R5-F1.21 | Claudine compose through completion/provider launch → provider receives second note | fixed | `file_value_contract::file_value_a_union_default_launches_beside_the_matched_arm` strengthened: distinct note bodies plus `::file {{ paths.spec }}`; the fake provider's prompt holds `spec=second/note.md` and the second body, never the first (0.85 s) |
| R5-F1.22 | Claudine sequence preflight/task/launch → provider receives second note | fixed | `file_value_contract::file_value_a_union_default_runs_beside_the_matched_arm_as_a_sequence_task`, same strengthened assertions through `sequence` (2.83 s) |
| R5-F1.23 | Control: all named-import shapes with `kind: first` → first note | clean | Shape tests above run every named-import shape with `kind: first` and bind `first/note.md` (the mixed shape binds the document's own `docs/note.md`) |
| R5-F1.24 | Control: single-import and inline-default cases keep their declaring file | clean | Full Darkmatter L1 (21730 passed), including every `file_value_enforced_match_*`, declared-note and inline-default test |
| R5-F1.25 | Control: selected ordinary-string arms and caller setters unchanged | clean | `file_value_transclusion::`, `required_defaults::`, `compose_setters::` slice 183/183 passed and the full suites above: text defaults stay raw; nested/whole-key/JSON setters stay bound |
| R5-F1.26 | Control: copied-default, typed-shell, later-leaf, completion verdicts keep received identity | clean | Copied-default, typed-shell, later-leaf and completion controls pass in the full Darkmatter and Claudine suites; the repair is at the originating selection, and no consumer rewrites a received identity |
| R5-F1.27 | Sweep: `build_default_files` merges root-pattern (`<…>`) entries across layers into `files` and `contested` separately, each first-wins, so a lower layer's contested entry can override a higher layer's single declaration → both tables for a pattern path come from one layer | clean | Unreachable: `<…>` paths come only from root pattern keys, and a trigger payload root (and each root-union payload arm) must pass `validate_simple_object_root`, which refuses `patternProperties` and object `additionalProperties`; only the document layer can hold one, so both tables come from one layer. Pinned by new `trigger_discovery_recovery::a_root_pattern_payload_is_not_mergeable` (`<string>`, `<starting::m>`, union arm with `<string>` all refused with `TriggerPayloadNotMergeable`) |
| R5-F1.28 | Sweep: `EffectiveSchema::converted_candidate` keeps origins of defaults applied before conversion, judged against the unconverted candidate; a discriminator conversion (`version: "2"` → `2`) changes the matched arm → origin from the final candidate | fixed | `EffectiveSchema::converted_candidate` (`darkmatter/lib/src/markdown/schemas/mod.rs`) now re-places early defaults in the converted value and copies their pointer and origin back. New `file_value_union_default_follows_the_arm_conversion_selects` (`version: "2"` converted to `2`): fails with the change disabled (binds `first/note.md`), passes with it |
| R5-F1.29 | Sweep: `AppliedDefault::pointer` names the first of equal declarations, so a refusal pairs the matched arm's file with the first arm's schema location → pointer of the matched arm's declaration | fixed | `simplified-schema/lib/src/defaults.rs`: equal declarations keep each site with its owning object schema, and `finish` names the first site whose object schema accepts the completed holder. New `file_value_union_default_refusal_names_the_matched_arms_schema_location` (fails with the change disabled) and library `an_equal_default_on_several_arms_names_the_matched_arms_declaration`. Found late: as first written it rebuilt a standalone validator for every insertion (about 486 per compose against the shipped baseline), so `lifecycle_traces::proxy_hop_limit{,_after_launch}` hit the 30 s timeout (30.0 s alone). Fixed with a per-plan memo of owner validators (`DefaultPlan::owners`): 2.4/2.8 s in the slice; alone, A/B against a bypass of the new paths measured identical times (1.37 s, 6.9 s, 8.1 s on three tests) |
| R5-F1.30 | Sweep: empty provenance tables for embedded/compiled/prepared schemas (`darkmatter/lib/src/config/schema.rs`, `markdown/schemas/shipped.rs`, `simplified-schema/lib/src/triggers/prepared.rs`, `resolve.rs` raw-JSON/embedded, Claudine `shipped.rs` reader) | clean | Each empty table belongs to a schema with no declaring file on disk (compiled-in config schema, shipped kinds, prepared embedded bundles, raw JSON, embedded namespaces); the field docs state "empty for an embedded or prepared payload". The Claudine reader's empty table is guaranteed by the writer's refusal (.31) |
| R5-F1.31 | Sweep: Claudine registered-artifact writer (`claudine/lib/src/composition/schema/shipped.rs` `prepare_registered`) refuses a payload with contested defaults | clean | `prepare_registered` returns an error for a payload whose `contested_defaults` is non-empty, so a registered artifact never silently drops a contested declaration |
| R5-F1.32 | Sweep: `simplified-schema` `SchemaSource` layering (`schema/layer.rs`) drops `default_files`/`contested_defaults` | clean | `SchemaSource` layering never sets `AppliedDefault::origin` (the crate leaves it `None` by contract; hosts supply it), so no provenance is consumed there |
| R5-F1.33 | Review instruction: misleading first-arm provenance comments updated with the repair | fixed | Updated the `AppliedDefault::pointer` doc, the `contested_default_at` doc (states its fallback), the `EffectiveSchema::complete` comment, and `darkmatter/docs/inline/schema-validation.md` §file (refusal names the matched arm; when the first declaration applies); `just publish-skills` republished `use-darkmatter`/`use-dmls`. Confirmed accurate: `ResolvedSchema::default_files` doc (first file, pointing to `contested_defaults`), `default_origins::tables`, the "unguarded, which keeps arm order" comment; `document_files.rs` has none |
| R5-F1.34 | Sweep: `contested_default_at` falls back to the first declaration when no arm accepts the completed value | clean | Decision (ledger only): keep the first-declaration fallback. An instance that no arm accepts is refused by validation anyway, and the conversion case is now .28. The remaining valid case is a third arm that declares no default (`kind: third`), which binds `first/note.md`. That is the documented rule "a default declared on one arm fills the property whichever arm then matches", and the same behavior as a default only one arm declares, so it is the spec's existing behavior for alternatives that select no declaration. Alternative rejected: refusing it as ambiguous would need a new registered error code, and it would refuse documents that work today |

> **inventory complete:** 35 rows

### Outcome

**Complete.** Elapsed: 4 h 53 min (05:50 to 10:43 PST).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All 35 child rows are closed (26 fixed, 9 clean). No finding or child row remains open.

Final verification on Linux, after the last code change:

| Command | Result |
| --- | --- |
| `just test` in `simplified-schema/` | 2371 passed, none slow |
| `just test` in `darkmatter/` | 21730 passed, 10 skipped, 36 slow |
| `just test` in `claudine/` | 18255 passed, 16 skipped, 976 slow |
| `just lint` in all three areas | exit 0, rerun on the final tree |
| `just check-tier-coverage` for `simplified-schema`, `darkmatter`, `claudine` | 0 stranded |
| `just publish-skills` in `darkmatter/` | `use-darkmatter` and `use-dmls` published |

The first full run had two failures in `darkmatter-lsp` and `claudine-cli`, and both runs stopped early:

- `claudine_editor_parity::depth4_start_else_branch_completes_generated_verbs_and_parameters` failed under load and passed alone (14.0 s).
- `lifecycle_traces::proxy_hop_limit` and `lifecycle_traces::proxy_hop_limit_after_launch` timed out at 30 s, even alone. That was this cycle's regression, recorded in R5-F1.29. After the fix they took 2.4 s and 2.8 s.

Cross-OS check: the change alters diagnostic text that contains paths, and `simplified-schema` has more than three dependent packages. Each package ran on its own with `just cross-check <package> --os <os>`:

| Package | macOS (`bolt`) | native Windows (`build-win`) | WSL2 (`build-wsl`) |
| --- | --- | --- | --- |
| simplified-schema | 2859 passed | 2858 passed | 2859 passed |
| darkmatter | 15491 passed | 15400 passed | 15490 passed |
| darkmatter-cli | 3479 passed | 3452 passed | 3477 passed |
| darkmatter-lsp | 2741 passed | 2721 passed, 13 failed | 2718 passed, 22 failed |
| claudine | 8394 passed | 8295 passed | 8394 passed |
| claudine-cli | 9539 passed | incomplete: 4946 of 8097 ran, 0 failed | incomplete: 2548 of 9540 ran, 0 failed |

- **darkmatter-lsp:** every failure on Windows and WSL2 was a harness wait that hit its 10 s timeout (`startup incomplete within 10s`, `presentations still outstanding after 10s`). Rerun alone, all 13 passed on Windows and all 22 passed on WSL2. The first WSL2 rerun never reached its tests: the rig could not restore its build directory after the killed job. The second rerun passed. These failures are load-sensitive.
- **claudine-cli:** the Windows and WSL2 runs reached the 2-hour background-command limit and were stopped. They were not restarted, because they were already at the maximum timeout. The remaining tests on those two OSes are left to CI.
- The spec's `os-failing` value was not changed.

Slow tests: none of the tests added or changed here takes 5 s or more. All of the following were slow before this cycle:

- **Darkmatter:** 36 DMLS editor tests, all on Linux, in `claudine_editor_parity`, `claudine_schema_discovery`, `claudine_task_guards`, `lifecycle_host_profile::resume_pacing` and `registered_error_codes::{cold_sessions,container_events::reads}`. These families appear in review-5's record. No new attempt was made.
- **Claudine:** 976 slow on Linux, 960 of them in its last `just test` run. This is above review-5's reported range of 526–921.
    - Attempt 1 found this cycle's per-insertion validator rebuild and memoized it.
    - An A/B comparison against a bypass of all new default-origin paths then gave identical times alone: `proxy_hop_limit` 1.37 s against 1.37 s; `dry_run_schema_key_occurrences::markdown_catalog_keys::live_keeps_shared_keys_and_original_refusal` 6.9 s against 6.9 s; `dry_run_missing_inputs::a_referenced_task_names_the_file_that_accepts_its_missing_input` 8.1 s against 8.1 s. So the remaining count does not come from this repair.
    - No second attempt was made on that pre-existing population. Review-5's named cases are unchanged: `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` took 13.05 s and `file_value_an_inline_lists_call_supplies_its_body_steps_input` took 11.20 s, both in slice runs.

