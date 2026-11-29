---
$schema: feature-review.yaml
ready: false
findings:
  - id: R10-F1
    priority: high
    description: Body steps reject prompts supplied entirely by document sections
    result: fixed
  - id: R10-F2
    priority: high
    description: Root body steps use the task-list file as their prompt in dry runs
    result: fixed
  - id: R10-F3
    priority: medium
    description: Loop cap refusals are repeated by the parser and owner schema
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T12:35:27+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-10.md
previous: 2026-11-22-better-errors-and-dry-run/review-9.md
next: 2026-11-22-better-errors-and-dry-run/review-11.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-28T12:45:48+00:00"
---

# Review 10 — Better errors and a diagnostic dry run

The feature needs another repair cycle. Two defects can make the dry run refuse a sequence that launches successfully. A third counts one invalid loop cap twice. All three findings have repairs within the existing contract.

## Previous Finding Verification

The required instances come from [review 9’s finding ledger](./review-9.md#finding-ledger). Earlier repairs have no outstanding findings or human rulings. The outcomes below cover the instances in that ledger.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R9-F1 — An unavailable sequence list hides independent root document findings | .1–.4, .S1–.S3 | **verified fixed** | The CLI’s missing/present target pairs verify all invocation inclusion forms with null and unavailable lists. Direct JSON probes confirmed that a null list retains its shape error and that creating a target clears only the inclusion error. The CLI and public graph tests verify schema evidence for direct, whole and nested owners, selected-data boundaries, permission deferrals, the malformed owner and readable sibling controls, and one removed-key row beside an unread list. The readable and unreadable owner fixtures retain their mode verdict beside a misplaced guard and retired read. [Root cases](claudine/cli/tests/l1/dry_run_root_independent.rs) · [Public graph cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) | The available body-step shortcuts in R10-F1 and R10-F2 are newly found paths. |
| R9-F2 — A mixed owner schema refusal counts the same malformed task twice | .1–.5, .S1–.S9 | **verified fixed** | The CLI cases exercise direct, inline nested, whole-file and nested-file tasks, group legs, raw and selected data, expression rows, and external task, group and catalog occurrences. The all-invalid and live baseline cases preserve authored order and the first typed refusal. The recurrence cases cover distinct occurrences, root lifecycle and retired reads, the authored list minimum, the duration field retained after projection, valid siblings, the listed grammar shapes, stronger group bounds, child keys, union evidence and body preview/launch-schema overlap. [Report assertions](claudine/cli/tests/l1/dry_run_root_independent.rs) · [Live preflight baselines](claudine/cli/tests/l1/sequence_preflight_baselines.rs) | The tested loop shape repairs hold. R10-F3 covers additional value constraints on the same validator. |
| R9-F3 — A failed preview discards schema defaults used by launch checks | .1–.6, .S1–.S6 | **verified fixed** | The CLI suite covers direct and referenced chained and inline prompts, root and nested body tasks, session flags and task overlays, the direct and sequence provider-tail routes, and the launch-free root probe. The valid/failed body pairs exercise prepared interactivity, model eligibility, hard and warning durations, and runaway guards. Unavailable defaults, a malformed or missing interactive value, and missing, malformed or denied schemas retain their own verdicts and dependent deferrals. The loopback denial tests assert zero requests. [Launch settings](claudine/cli/tests/l1/dry_run_launch_values.rs) · [Exact report assertions](claudine/cli/tests/l1/dry_run_one_row_per_cause.rs) · [Network fixtures](claudine/cli/tests/l1/dry_run_network_approval.rs) | None for the failed-preview default recovery. |

## Unblocked Findings

### R10-F1 — Body steps reject prompts supplied entirely by document sections

**Authority (spec).** [Severity](./spec.md#severity) reserves errors for proven failures. [What runs and what does not](./spec.md#what-runs-and-what-does-not) requires the dry run to check `prologue:` and `epilogue:` under the existing read policy, and to leave checks that depend on skipped lifecycle writes unchecked. [The checks table](./spec.md#checks) bases an empty-prompt error on the composition result or another independently proven passive outcome.

The defect class is judging the effective prompt from the raw body alone. Moving a prompt’s text into an admitted section must preserve the usable prompt. Removing the section target must change the reference verdict. If initialization supplies the target, the dry run must preserve the uncertainty about the prompt while leaving initialization passive.

The Claudine CLI tests raw body text in [`check_body_task`](claudine/cli/src/commands/document_check/tasks.rs#L957). For a blank Markdown body or a YAML invocation with no inline `prompt:`, it returns before checking sections, provider, inputs, or preview. For example, run `claudine sequence root.md --dry-run --json` on a document with `agent: goose`, `sequence: [{name: body}]`, `prologue: ./included.md`, and no Markdown body. With text in `included.md`, dry run exits 2 with `composition.no_executable`. The same live run feeds the section text to a fake Goose provider and exits 0. Removing the file gives the same dry-run error, and the live preflight’s consolidated report shows the empty-body claim while its selected typed cause identifies the missing section.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R10-F1.1 | Direct Markdown body step | Blank body with `prologue:` and then `epilogue:`. Compare existing and removed targets and a literal body. | Existing sections produce a false `composition.no_executable` and suppress the preview. The missing prologue produces the same false claim instead of the reference finding. Literal and body-directive controls reach composition. | Preview the section text when it exists. Report the missing section at its authored location and retain the existing live stop point. |
| R10-F1.2 | Direct YAML invocation | The same named body step and prologue in formal YAML, with and without the target. Remove the section as a control. | The dry run says a YAML file has no body whether the section exists or is missing. Live succeeds with the section, fails on the missing target, and refuses the truly empty prompt. | Judge the composed prompt. Preserve the task-specific no-executable finding for a bodyless source with no usable contribution. |
| R10-F1.3 | Inline and referenced nested sequences | Move the body step into an inline sequence or a referenced Markdown sequence. Keep the section and then remove its target in the referenced case. | Available section text still yields the false dry-run refusal. The live runs use the enclosing Markdown document and launch. The inline container’s root probe finds a missing section, then its body step adds the false empty verdict. The missing section in the referenced container is a live task-turn failure the dry run misses. | Check the sections on the live task’s document, keeping the child’s occurrence and the existing live failure boundary. |
| R10-F1.4 | Root task lists selected from data | Move the same row to raw YAML data or a YAML offset. Leave the prologue on the invocation document. | Both live runs compose the invocation’s section. Both dry runs falsely reject the prompt before reading it. | Retain the invocation document’s prompt checks when only the task rows move to data. |
| R10-F1.5 | Deferred write to a section target | Leave the file absent and add a root `initialize` action that creates it. | Live creates the section and launches. Dry run creates no file and launches no provider. It emits the empty-body error and only skips provider and inputs on that basis. | Report the file-dependent prompt verdict as unchecked with the existing write deferral. Preserve any independently known checks. |
| R10-F1.6 | Explicit executables and truly empty controls | Use a referenced prompt made entirely of a prologue, an explicit prompt task with a root prologue, a literal inline `prompt:`, and a group leg with no executable. Compare blank Markdown and YAML with no sections and a section containing only whitespace. | The first three paths reach prompt preparation. A group leg without an executable is refused by its own grammar. The empty and whitespace cases do fail live. | Keep these boundaries. For the whitespace section, establish emptiness after composition and report the proven cause. |
| R10-F1.7 | Caller setters and step overlays | Provide the same path only as a caller `prologue=…` or `epilogue=…` setter or a body task’s `with.prologue` value. | Both modes refuse the blank-prompt control. These layers do not create the section in the live path. | Preserve the live section eligibility rules. |

Let the existing reference and preview checks decide whether a document with sections can compose a usable prompt. Keep the early task-specific error where the structure proves there is no prompt contribution. Reuse the existing deferred-read verdict for initializer-supplied sections. This needs one shared change at the body-step gate, with paired CLI cases for an existing, missing, and deferred section.

### R10-F2 — Root body steps use the task-list file as their prompt in dry runs

**Authority (spec).** [Preflight and dry-run parity](./spec.md#parity) requires shared findings for the same provable inputs. [The preview](./spec.md#the-preview) requires a preview of what each task composed. The repository’s state-passing rule also requires an inline list and the same referenced list to run interchangeably.

The defect class is substituting the task row’s source for the document its body step composes. Moving only a top-level row into a whole-file list must preserve its prompt text and launch checks. Moving it into a nested sequence task changes which document supplies the prompt, so that route should still check the nested document.

The Claudine CLI’s [body-step check](claudine/cli/src/commands/document_check/tasks.rs#L957) uses the task row’s file to load the prompt, read the provider and model hints, and walk inclusions. The [live root-step runner](claudine/cli/src/commands/wrap/sequence/iterate.rs#L455) composes the invocation document and judges the whole-list owner’s state separately. The dry run also [probes the invocation document](claudine/cli/src/commands/document_check/tasks.rs#L1133), which can report a root failure alongside a preview of the wrong prompt.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R10-F2.1 | Whole Markdown list and root preview | Start with a body step in a root containing `Root body.` and move its row to `list.md`. Vary the source body between empty, `Source body.`, and an unresolved `::file`. Keep the root body fixed. | With an empty source the dry run refuses. With source text it previews only the list’s text on stdout. With a missing file in the source body it exits 2. Live feeds `Root body.` to Goose and succeeds for all three. | Compose the invocation body for the root step. Keep the list file as the authored location of the task and the owner of its own schema and state. |
| R10-F2.2 | Whole formal data file | Move the same root row into a formal YAML, JSON, or JSON5 sequence document. | Dry run exits 2 with “not a Markdown file” naming the list. Live launches Goose with the root prompt for each format. | Do not open a task-list data file as the body prompt. The root prompt and the data document’s own verdict both remain eligible. |
| R10-F2.3 | Provider, model and inline mode | Give the root `agent: goose` and the list `agent: opencode`, with no model. Separately give the root a literal inline `prompt:`. | Dry run requires an OpenCode model. Live selects Goose and succeeds. For the inline root it labels the task as composing the list’s body, while the live launch uses the root’s inline prompt. The fake provider then fails the live write-back postcondition. | Use the invocation prompt and effective launch identity for root-step selection, environment, input, timeout and model checks. Preserve caller input and list-owned state at their existing boundaries. |
| R10-F2.4 | Inverse reference and body controls | Put a missing inclusion in the invocation body, or leave the invocation blank while the list supplies text. | The separate root probe catches the missing reference and empty invocation even though the body check describes the list. Neither live run launches. | Report the invocation’s verdict once with the existing root or task attribution. Preview what the step actually composes. |
| R10-F2.5 | Nested owner, inline list, raw and selected data | Nest the same Markdown list as a task, or restore an inline list, raw list or offset selection. | The nested route correctly checks the nested body and reports the real OpenCode model failure. Inline and selected/raw rows use the invocation body. The section-only variant of those controls is R10-F1. | Preserve the nested prompt boundary and root data-selection semantics. |

Decide the prompt document from the task’s execution boundary before reading launch hints or composing a preview. A top-level body step uses the invocation. A nested body step uses its enclosing document. Preserve the separate whole-list schema verdict and the source positions of its task rows. Reuse the root step’s preview for its position rather than running a second probe under a different prompt identity.

### R10-F3 — Loop cap refusals are repeated by the parser and owner schema

**Authority (spec).** [The collector](./spec.md#the-collector) requires equivalent findings at the same authored location to be deduplicated. Independent schema findings and separate task occurrences must survive.

The defect class is overlapping parser and schema verdicts on one authored loop control. A block or flow mapping with `loop.max: 0` should produce one cap verdict. Changing only the value to `1` or an equivalent accepted interpolation must clear it while preserving a separate invalid `mode:` property. A stronger authored schema constraint may still add an independent verdict.

The [Claudine loop parser](claudine/lib/src/composition/looping/config.rs#L288) validates the positive cap. The [CLI owner projection](claudine/cli/src/commands/document_check/tasks.rs#L623) recognizes the same property when both passes reject its type. The shipped loop schema’s integer/minimum or interpolation union can instead refuse a value that has the right underlying JSON type. The generic union result survives reconciliation and can keep a whole owner preview blocked. A block-style root probe located both rows at the exact same `max:` value, including with no independent `mode:` error.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R10-F3.1 | Direct sequence owner and its body preview | Keep `mode: true` beside `max: 0`, `-1`, an empty string, or `banana`. Repeat zero in block form, as a body step, and with valid mode. | The cap occurs in both the grammar and schema verdicts. With valid mode the schema row still counts it twice and the body preview is unchecked because of that owner row. An array, null and a fraction each get one cap verdict at this site. A positive number and an accepted interpolation clear it. | Keep one located cap finding and keep the separate mode result. Use the remaining real blockers to decide the preview. |
| R10-F3.2 | Whole and nested referenced sequence owners | Move the block to a referenced Markdown owner and vary its cap. | Zero is repeated at both owner positions. A positive cap clears the cap verdict, and a fraction or array produces one cap verdict at each site. | Preserve one cap finding per owner occurrence, with the independent mode verdict. |
| R10-F3.3 | Inline nested sequence and inline group loop | Place the same cap under the nested task or group loop. | Zero, a negative number, a fraction, an empty string and `banana` are repeated. An array, null and a numeric string each produce one cap verdict here. A positive number and the accepted interpolation clear it. | Preserve one cap verdict at each authored property and retain independent schema evidence. |
| R10-F3.4 | External group and named catalog entry | Move the group loop to an external group or a selected catalog entry and vary the cap. | Zero, an array and a fraction each produce one parser verdict. The root’s mode error survives. Reading these entries does not project a competing owner cap verdict. | Preserve one result at the group or catalog occurrence. |
| R10-F3.5 | Referenced prompt and adjacent loop checks | Put the cap on a referenced prompt. Compare the sequence owner’s `while: []`, `action: 5` and `actions: []`. Compare a rejected rate-limit policy value with the valid spelling `abort` on a container. | The referenced prompt emits one cap schema verdict for each malformed control. Wrong guard and action types get one verdict, and the empty action list is accepted. The valid rate-limit policy still fails the independent container placement rule. | Keep those decisions distinct. Limit reconciliation to equivalent evidence for the same property and constraint. |

Match the shipped cap verdict to the parser’s typed cap rejection at the same owner occurrence. Keep unrelated or stronger authored constraints, including the existing stronger-bound and same-type union controls. Avoid a general suppression rule for union errors. This is a bounded reporting issue and the parser still rejects the bad cap.

## Blocked Findings

None.

## Recurrence

- **R10-F1** is a sibling of review 6’s **R6-F4**, review 7’s **R7-F1**, and review 9’s **R9-F1**, which restored independent reference checks at other early exits. Those sweeps covered explicit tasks, owner refusals and unavailable lists. The blank-body shortcut exits before the same reference walk. The body-step, data, nested, explicit and deferred controls are in the R10-F1 table.
- **R10-F3** is a newly found sibling of review 1’s **R1-F7**, review 8’s **R8-F4**, and review 9’s **R9-F2**. Review 9 exercised a wrong-type cap in an inline loop and preserved stronger constraints elsewhere. The same underlying value rejection was missed when the schema’s union included a value constraint. The R10-F3 table covers the owner, body preview, task, group and prompt callers of that decision. The recurring report-matching problem is why this finding is limited to the built-in cap and is medium priority.

## Input Robustness Matrix

The plan’s default is a located refusal for invalid input, with no execution or publication for it or its dependents. The public graph and CLI fixtures cover the following exceptions and wiring.

| Shared decision | Shapes and evidence |
| --- | --- |
| Sequence source and item validators | Absent source has its separate outcome, empty list is a zero-step plan, authored null and wrong whole types are errors, and a null returned by an expression keeps its existing resolved-list meaning. Mixed and all-invalid collections retain each authored position. String shorthand and admitted scalar rows keep their existing meaning. Ordinary absent executables may compose the enclosing document. Closed tasks and legs require an executable. The affected body routing is in R10-F1 and R10-F2. [Public graph cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Task fields, groups and loop caps | Tests cover absent vs. null fields, nonempty names, malformed mappings, empty overlays, list shape, mixed and all-invalid legs, and inline, external and catalog entry points. For the loop cap, omission leaves the cap to the existing default, valid integer and interpolation controls pass, and null, wrong type, fractional or nonpositive numbers, empty strings and malformed values are refused. The differing report counts are in the R10-F3 table. [Graph and grammar cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Loop validator cases](claudine/lib/src/composition/looping/config/tests.rs) |
| File loaders | The public result cases reuse one validator for YAML extensions, one for JSON and JSON5, and one for JSON Lines. Malformed/trailing, duplicate and multi-document cases refuse with source evidence. JSON5’s comments and trailing commas and blank JSON Lines lines retain their format meanings. Markdown frontmatter has its own location and parse cases. [Loader and recovery cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Configuration, permissions and schema fields | Absent configuration and schema-defined null values keep their defaults, explicit empty collections retain their meanings, and invalid policy leaves dependent checks unchecked. Phase 2 cases cover removed-key presence including null, opted-in advice and closed keys. Launch fixtures distinguish literal, defaulted, explicitly overridden, deferred, missing and invalid settings. [Configuration tests](darkmatter/lib/tests/l1/config_load.rs) · [Prerequisite checks](claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs) · [Schema parity](claudine/lib/tests/l1/claudine_schema_parity.rs) · [Launch values](claudine/cli/tests/l1/dry_run_launch_values.rs) |

I checked the parser and validator branches that use optional values, filtering, defaulting and error erasure. The new findings arise after the loaders return their values, when the report chooses a prompt document, rules out composition, or reconciles two refusals.

## Verification

| User-facing requirement | Level and evidence |
| --- | --- |
| Dry-run reports, stream separation, exit status, order, continuation and locations | Level 1 human and JSON fixtures, report snapshots, and malformed-source and recovery checks. Direct CLI probes reproduced the three findings. |
| Passivity, launch eligibility and state dependencies | Level 1 marker and loopback fixtures exercise skipped shell, lifecycle and provider work, read permission, no-write behavior, and deferred inputs. Paired live probes used disposable directories and fake providers to verify actual launch outcomes. |
| Existing live stop points, selected failure identity and persisted details | Level 1 live baseline tests, including task-order and failure-identity assertions. The refreshed-mode retry also passed under the Level 2 terminal harness. |
| Shared schema answers and legacy output | Level 1 graph and schema-projection cases, the Darkmatter combined-report cases, and review 9’s DMLS parity and legacy report fixtures. The prior parity suite covers the negotiated UTF-8 and UTF-16 positions and both line endings. |
| Terminal layout, color, links and attribution | Level 2 repository harness captures. The Claudine task stream slice exercised indexed and RGB colors, no-color output, and task attribution in tmux. The Darkmatter link case uses WezTerm. This feature has no OS keyboard requirement needing Level 3. |

Claudine passed 1,644 Level 1 dry-run tests, 71 public graph tests and 16 preflight baseline tests. Darkmatter passed 22 combined-report tests. None reached five seconds. The 15 Claudine task-stream captures, one refreshed-mode retry and two Darkmatter refusal captures passed with the Level 2 harness required. Tier coverage found no stranded tests in Claudine, Simplified Schema or Darkmatter. The broader release, lint and platform evidence remains in the implementation and repair records.

The implementation log’s statement about the root inclusion walk now records which cases changed in the review 9 repair and how review 10 verified them. [Implementation log](./implementation-log.md#2026-11-28-review-10-correction)

## Repair

> **started at:** 2026-11-28T12:45:48+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R10-F1 | A raw-body shortcut treats a prompt as empty before checking other contributions to the composed prompt. | fixed | An authored prompt or section goes through the shared reference and composition checks. The section regressions cover the raw-empty failure and the literal-body control. |
| R10-F1.1 | Direct Markdown prologues and epilogues contribute text and report missing targets at their authored location. | fixed | Paired prologue and epilogue cases verify exact preview and provider input. Missing targets produce one error at line 5. Literal body and body directive still compose. |
| R10-F1.2 | Direct YAML sections contribute text and truly empty tasks retain the task-specific error. | fixed | Top-level YAML previews and launches with the prologue. The missing target ties to the YAML file, whose existing synthetic document provenance is file-only. Blank YAML emits the task-specific error. |
| R10-F1.3 | Inline and referenced nested body tasks use their enclosing sections and preserve task-turn failure attribution. | fixed | Paired inline and referenced Markdown cases verify exact output. Missing inline sections retain independent root and nested subjects. Missing referenced sections point to the nested document and live stops at the task turn. |
| R10-F1.4 | Raw and selected YAML task rows preserve the invocation section. | fixed | Raw and offset-selected YAML row fixtures preview and deliver the invocation section text. |
| R10-F1.5 | An initializer-supplied section stays unchecked without writes or launches. | fixed | The initializer fixture reports one unchecked transclusion with no empty error, file write or provider launch. Live creates the file and sends its text. |
| R10-F1.6 | Explicit prompt, group-leg, literal, blank and whitespace controls preserve their distinct outcomes. | clean | Explicit prompt, literal inline prompt and root-section controls reach composition. Blank documents retain the task-specific error, whitespace composition emits the typed empty-body error, and the group leg fails its own grammar. |
| R10-F1.7 | Caller setters and task overlays alone cannot add sections. | clean | Caller prologue and epilogue setters and a task prologue overlay each preserve the blank-document refusal in both modes. |
| R10-F1.S1 | Earlier explicit-task, owner-refusal and unavailable-list inclusion walks keep checking independent references. | clean | The independent-reference, root-owner and live-baseline slices passed. They include both available and missing targets for explicit tasks, failed owners and unread lists. |
| R10-F1.S2 | A remote section requiring network approval leaves the prompt unchecked, with no empty-body error or network request. | fixed | Darkmatter passes the section key to the existing deferral consumer. CLI loopback records zero requests and no empty error. Darkmatter verifies directive and section provenance under allow, deny and ask. |
| R10-F1.S3 | An inline nested body inside a formal YAML invocation follows the nested prompt reader's Markdown eligibility rule. | fixed | Before repair, the nested YAML section could preview despite failing live. Paired inline and referenced YAML refusals now use the live Markdown reader, while Markdown nested and top-level YAML controls pass. |
| R10-F2 | A body step uses the task row's source for decisions that belong to its execution document. | fixed | The top-level composition source is the invocation, and the nested source is the enclosing document. Prompt routing, owner matching and per-position probes use that boundary. |
| R10-F2.1 | Whole Markdown lists preserve root previews and task-row attribution, regardless of the list body. | fixed | Blank, populated and unresolved list bodies all produce the root prompt in dry and live paired runs. The inverse blank-root control locates the task row in the list. |
| R10-F2.2 | Formal YAML, JSON and JSON5 lists preserve root previews and their own verdicts. | fixed | Formal YAML, JSON and JSON5 fixtures preview and deliver the same root text. A YAML task list also accepts an invocation whose text is supplied by a section. |
| R10-F2.3 | Provider, model, inline mode, environment, input and timeout checks use the invocation's effective launch identity and retain list state. | fixed | Goose and OpenCode fixtures verify selected provider, model, composed launch environment, caller inputs and timeout attribution. A separate inline fixture sends the root literal to the fake provider and reaches its write-back postcondition. |
| R10-F2.4 | Root missing-reference and empty-body verdicts appear once with correct attribution. | fixed | One missing inclusion points at the invocation on line 5. Raw blank input uses the same task-specific code as the inline-list route, with the source at the task row in the whole list. Both live runs refuse before launch. |
| R10-F2.5 | Nested and root inline, raw and selected-data routes keep their respective prompt boundaries. | clean | Nested Markdown uses its own prompt and model rule. The inline, raw YAML and offset-selected task lists use the invocation. Section and nested YAML recurrence cases pass. |
| R10-F2.S1 | Preview and launch schema reconciliation match the prompt document while keeping the list author's source positions. | fixed | A rejected list schema still leaves the invocation preview available. When both owners fail, both rows survive and the skipped preview links to the invocation schema. |
| R10-F2.S2 | Every top-level probe position has one consumer even when body and explicit steps share a plan. | fixed | The mixed fixture reports a shared missing reference once, while a position-specific explicit-step failure still appears and links to the authored list row. |
| R10-F2.S3 | Body preparation applies the same caller layers as live composition, including when a task row contains a `with:` value. | fixed | Live root and nested body preparation use document values. Both paired dry runs now do the same. Earlier launch-value tests retain explicit prompt overlays. |
| R10-F2.S4 | Nested body provider fallback uses the same enclosing ancestry and empty-agent-list rule as live selection. | fixed | Live and dry use the same nested-body hint rule. Both render the enclosing fallback as Goose, and an explicitly empty list yields one located refusal in dry run and no launch in live execution. |
| R10-F2.S5 | If every body position is rejected by task grammar, the invocation still reports independent references. | fixed | The all-invalid readable list fixture retains both its grammar failure and the independent missing invocation reference. |
| R10-F3 | Overlapping parser and schema refusals for one loop cap are counted as independent errors. | fixed | The report compares the parser rejection with typed failures from the shipped cap alternatives at the same authored occurrence. Scoped CLI, parser, and validator suites verify the regression and the positive controls. |
| R10-F3.1 | Direct owners and body previews count the built-in cap once and preserve separate mode errors and valid controls. | fixed | Block and flow cases report one located cap. Positive integer and interpolation controls leave only the separate mode error. A cap-only body links its skipped preview to the grammar row. |
| R10-F3.2 | Whole and nested referenced owners count one cap per occurrence. | fixed | Whole and nested owners report one cap at the authored value. Two instances of the same nested owner retain two task trails. |
| R10-F3.3 | Inline nested sequences and groups count one cap and preserve independent schema evidence. | fixed | Inline sequence and group tables cover zero, negative, fractional, empty, malformed, array, null and numeric-string caps. Positive integers and accepted templates clear only the cap. |
| R10-F3.4 | External groups and catalog entries retain their single parser verdict and independent root errors. | clean | External group and selected catalog fixtures each retain one parser cap and one independent root mode error for zero, arrays and fractions. |
| R10-F3.5 | Referenced prompts and adjacent guard, action and rate-limit checks retain distinct outcomes. | clean | Referenced prompt cap failures stay on their own schema path. Wrong guard and action types, allowed empty actions, and rate-limit value and placement stay distinct. |
| R10-F3.S1 | Stronger bounds and same-type unions preserve independent authored schema verdicts. | clean | Required authored minimum 5 and a distinct authored string pattern remain independent of the parser. Earlier group minimum, wrong-type and same-type union controls pass. |
| R10-F3.S2 | A wholly represented owner verdict cannot add a second preview, probe or launch-validation cap error. | fixed | A root cap blocks its body and explicit checks through the parser row once. A child-only cap leaves the explicit sibling’s division failure visible. Restoring the earlier raw-owner guard reproduced the missing failure. |
| R10-F3.S3 | The shared validator preserves scalar union branch operands and keeps independent union shape and required-key decisions available to callers. | fixed | Public validation tests assert typed expected types, exact numeric and pattern operands, and the existing required-key evidence. Unsupported branch failures retain the generic fallback. Both feature builds passed. |
| R10-F3.S4 | The cap regression module is selected by the L1 fixture configuration and the default build compiles without the fixture binary. | fixed | The first lint transport build found the fixture module was declared without its feature gate. The declaration now follows the existing fixture modules, and lint transport passed. The area L1 recipe enables the fixture feature and selects the cap cases. |

### Outcome

**Complete** in 1h 10m 51s. Parent findings totaled 3 (3 fixed, 0 already fixed, 0 blocked, 0 unresolved, 0 disputed). The ledger includes 29 instance and consumer rows. Remaining finding IDs · none.

- `just test` in Claudine, Darkmatter, and Simplified Schema passed. Claudine passed 14,993 tests on the final tree, including the 116 new CLI regressions. Darkmatter passed 18,602. Simplified Schema passed 2,653 with normal features and 2,229 with minimal features. Every selected L1 test finished under five seconds.
- `just lint` passed in Claudine, Darkmatter, and Simplified Schema. The final Claudine run verified the fixture feature gate and boxed provider hints.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just _test_l2 claudine-cli --features terminal-tests,test-fixtures level2_sequence_task_stream_capture:: level2_lifecycle_retry_launches_the_refreshed_mode_and_permission` passed all 16 tests.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just _test_l2 darkmatter-cli --features terminal-tests,test-fixtures level2_compose_refusal` passed both tests.
- `just check-tier-coverage claudine darkmatter simplified-schema` passed with zero stranded tests. Claudine's `just publish-skills` passed.
- Scoped whitespace checks passed. The whole-worktree check flagged a pre-existing trailing blank line in `claudine/lib/src/composition/schema/tests.rs`.
