---
spec: 2026-12-05-compose-prompts-only-for-eager-required/spec.md
created: 2026-12-14T12:11:45-08:00
written-by: claude/opus
---

# Summary: Compose Prompts Only For Eager Required

## What was built

`claudine compose` and `claudine inline-compose` now follow the same input timing. Before the provider starts, Claudine collects (or reports as missing) only top-level properties that are both `required` and `eager`. It still checks the type of any value supplied at launch. A required property that is not eager is deferred to the existing completion check, which runs after the provider finishes and before `success`. That means `start`, or a frontmatter mutation of the active document, can supply it. A document can put `null` in its own frontmatter as a launch placeholder for a later value. A `null` supplied by a caller still fails type checking.

For `compose`, a shared passive analysis refuses a run before the provider starts when it can prove completion will fail. The refusal uses the new registered `output/required-property` error, whose typed detail is `property`, `problem`, and `certainty`. When completion might fail but that cannot be proven, the analysis only warns. Inline prompts only get warnings, and only for a property that the authored `prompt` text does not name exactly. The same analysis feeds:

- the sequence-wide check that runs before the first task, and each task's own admission check
- `proxy` and `prep` targets
- `claudine … --dry-run` (exit codes 0, 1, and 2)
- DMLS
- `md schema validate`, which now uses the Claudine run view by default; `--composed` checks the stored completion state instead

Sequence and group containers keep requiring their own inputs up front. Shipped prompts under `prompts/` were migrated to `eager` where they need inputs at launch.

**Packages changed:** `simplified-schema` (phase projection of schema layers), `darkmatter` (launch layers, placeholder origins, the shared `prompt_completion` analysis, host selection, and the event catalog), `darkmatter-cli` (`md schema validate --composed` and the run view), `darkmatter-lsp` (DMLS prompt diagnostics), `claudine` (launch preparation, admission, and the sequence barrier in `sequence/preflight/completion.rs`), and `claudine-cli` (dry-run reporting, live admission, sequence task runs). The shipped prompts, docs, repo skills, and the `use-claudine`, `use-darkmatter`, and `use-dmls` caller skills were also updated.

## Departures from the spec

All of these are recorded in `decisions-for-review` in `implementation-log.md`. Review 1 accepted each as a safe or spec-aligned choice.

- **Self-targeted frontmatter writes are not resolved in the live check.** The spec says to "use known targets". The `claudine` library's live admission does not have the executor's target resolution before `start`, so it treats a `set_frontmatter`/`delete_frontmatter` aimed at the prompt itself as an unknown target. The result is a warning where a refusal was possible, for example when a self-targeted delete removes a valid value. This errs toward fewer refusals.
- **Recovery is over-approximated.** The spec blocks an early refusal only when a recovery path "could supply" the property. The implementation blocks it whenever any `retry`, `resume`, or `proxy` in `failure`/`finalize` still has budget. It also counts `retry`/`resume`/`defer` in `start` as possible early exits. This also errs toward fewer refusals.
- **Dry-run report for earlier writers.** When an earlier task or event might supply a property, `claudine sequence --dry-run` reports it as a `not checked: completion of x` row, not as the warning the spec's table calls for. Without this, every sequence whose earlier task publishes a later prompt's input would exit 1. This matches how the dry run already handles values known only at launch.
- **Additions beyond the spec:**
  - `md schema validate --composed` combined with a `key=value` assignment on a recognized prompt is refused with exit 2, using a new `parameters/invalid-value` reason, `composed_setter`.
  - An internal legacy diagnostic code, `composition.required_property`, backs the registered event.
  - The unused `unstaged: boolean(required)` in `prompts/finalize-spec.md` is now optional.
- **Plan-level departure:** the `use-claudine` caller skill summarizes the timing rules and links to `docs/` instead of transcluding them, because `::file` cannot select a single section of `composition.md`.

## The review/fix cycle

| Review | Reviewer | Findings | What the repair did |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 5 high | Fixed all 5 (94 ledger rows), about 5.5 h:<br>• Completion analysis discarded schema-union alternatives that a `start` write could still select.<br>• The sequence proof treated a shell task's unknown effects as "writes nothing".<br>• A document's `null` placeholder was rejected when a parent merely held the same key, instead of checking which value won.<br>• Live, union, and referenced-schema reports lost the declaration's location.<br>• The sequence-wide check skipped nested body steps and root referenced sequences. |
| 2 | codex/gpt-6.1-sol | 2 high (recurrence) | Fixed both, about 3.5 h:<br>• The barrier refused completion checks that an earlier conditional `stop`, or the prompt's own `initialize` `skip`/`proxy`, would bypass.<br>• Sequence prompt checks judged values from before the prompt's own `initialize` rewrote the file. Explicit prompt tasks now compose from the reread after `initialize`.<br>Raised one post-cycle human-review item about that reread. |
| 3 | codex/gpt-6.1-sol | 1 high (recurrence) | Fixed in about 40 min. The dry run reported a *certain* error for a `prep`/`proxy` that a non-literal conditional `stop` might skip, even though the live barrier correctly treated the call as uncertain. A class sweep found and fixed one more sibling: a call after a target whose schema could not be prepared. |
| 4 | codex/gpt-6.1-sol | none | Production ready. |

It took **four reviews** to reach production ready. The author did not have to rule on anything during the cycle. The two spec rulings (the container input contract and `md schema validate --composed`) were settled on 2026-12-06, before planning. Review 2 flagged one item for human review: a sequence `prompt:` step now composes its body from the reread after its own `initialize`, which reverses an earlier boundary. Review 3 found that this follows the spec's read order ("initialize and stabilized read → validate → compose") and did not escalate it. You may still want to confirm it.

## Lessons learned

### 1. "Prove failure" was built one case at a time, with uncertainty dropped along the way (5 findings, 3 reviews, 2 recurrences)

**What happened.** The sequence-wide barrier refuses only when completion failure is certain. Each review found another way the run could avoid or change the checked state that the proof did not model:

- shell effects, which were treated as "no writes"
- nested bodies and referenced roots, which were excluded outright
- a conditional `stop` before a call, and the prompt's own `initialize` `skip`/`proxy`/rewrite
- finally, call reachability that fed the barrier's decision field (`Reach.guaranteed` in the `claudine` library) but not the field that grades the dry-run finding (`Reach.route`)

Each repair fixed the reported shapes. The next review found a sibling on another path into the same proof. Review 3's sibling slipped through because the review-2 test asserted only that the call was "not decisive" and never checked the reported certainty.

**What finally worked.** Review 3's repair made two changes:

- It enumerated every site that constructs or weakens `Reach` (11 sites found by grep) and every consumer: the live barrier, `handoff_rows` in `claudine-cli`, and per-task admission.
- It required each consumer to agree on the same three-state reach, with a test per placement × event × verb that fails on the reverted code.

**Prevention.**

- **How plans are written:** when a spec says "refuse only if proven", the plan should list the bypass and earlier-write sources the spec names (`stop`, `skip`, `proxy`, `initialize` writes, shell, guards, recovery). It should then require a placement × source × consumer test matrix in the analysis wave, not after review.
- **Agent skill:** add a rule to the `claudine` repo skill's sequence-preflight notes. An unknown effect must be represented explicitly, never as an empty set. Any uncertainty fact must reach both the decisiveness and the grade.
- **Tests:** any test that covers an uncertainty fact should assert every consumer: the barrier decision *and* the dry-run severity and certainty.

### 2. A cheap stand-in replaced the fact the spec named (2 findings, review 1)

**What happened.** The spec said to follow "the winning value's recorded origin" and to keep "every still-viable alternative". The implementation used shortcuts instead:

- In the `darkmatter` and `claudine` classifiers, it treated key presence in any inherited layer as the origin.
- In `darkmatter`'s `prompt_arms`, it pruned union alternatives using the discriminant at launch.

Both shortcuts agree with the real fact in simple cases. The tests covered only those cases.

**What worked.** The repair recorded the null origin in `merge_underlay` (`darkmatter`) and pre-walked writes before selecting union arms.

**Prevention.** In the **plan's test lists**, pair each "must follow X" sentence in the spec with a case where the shortcut and X disagree. Examples: an inherited non-null under a document expression that yields `null`, and a `start` that rewrites the discriminant.

### 3. Each report surface built its own declaration locator (1 finding, review 1)

**What happened.** The live reports, dry run, `md schema validate`, and DMLS each looked up `$schema/<property>` on their own. They assumed an object root, so live reports were file-only and unions and references lost their positions. The existing `located_diagnostic_guard` tests check how a location is constructed, not whether it is complete.

**What worked.** Findings now carry their supporting alternative and declaration, and every surface reuses that projection.

**Prevention.** Have **the plan** name one location projection, with a shared object, root-union, and referenced-schema fixture that every report surface's test uses. Note this in the `darkmatter` repo skill's diagnostics guidance.

### 4. The implementation record claimed full coverage before review

Phase 6 marked every Definition of Done bullet as covered, and review 1 had to correct that. A requirement-to-test map that lists the shapes the spec names (union, reference, nested, inherited) would have exposed lessons 2 and 3 before review. That map belongs in the shared implementation prompt under `prompts/_implement/`.

## Follow-up work

- **Slow dry-run tests (simplified-schema).** Each `claudine sequence --dry-run` process spends about 0.8 s compiling the `sequence` kind's default plan in `DefaultPlan::compile`. This predates the fix but now affects about 480 slow `claudine-cli` tests on Linux and more than 2,000 on Windows and WSL2. The fix is to precompile default plans into the shipped schema bundle or to speed up the compiler.
- **Duplicate schema judgment (claudine).** A prompt is now judged both unphased and at launch, which adds about 100 ms per `compose` and about 380 ms per sequence dry run in a debug build. Doing the key check on the launch candidate alone would save 70–130 ms, but it can change which union arm reports an unknown key, so the dry-run snapshots need review.
- **Second barrier walk (claudine-cli).** `completion_barrier` rereads the sequence graph. Attaching findings while the preflight graph is loaded would avoid that.
- **Sharper refusals (claudine and darkmatter).** Expose the lifecycle executor's target resolution so literal self-targeted frontmatter writes become known targets. Model whether a recovery path actually supplies the property. Both would turn some warnings into refusals.
- **`prompts/finalize-spec.md`.** `untracked: "{{ !contains(ctx.untracked_files, spec) }}"` looks inverted: a tracked spec takes the "commit it" branch. This was left alone because it changes routing.
- **Caller-skill drift (claudine docs).** Split the timing sections out of `claudine/docs/topics/composition.md` so `use-claudine` can transclude them instead of summarizing.
- **Host configuration.** `md schema validate` on the live `prompts/` reports generic missing-required failures on hosts whose `md` config does not register the `claudine` host bundle. Recognition is tested only with an installed host fixture.
