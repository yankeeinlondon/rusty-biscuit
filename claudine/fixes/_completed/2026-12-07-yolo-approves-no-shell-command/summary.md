---
spec: "2026-12-07-yolo-approves-no-shell-command/spec.md"
created: "2026-12-10T07:18:49-08:00"
written-by: "claude/opus"
---

# Summary: YOLO approves no shell command

## What was built

YOLO now means one thing. `--yolo`, `-y`, `CLAUDINE_YOLO=true`, and
frontmatter `yolo: true` ask the agent provider to bypass its own tool
permissions. None of them approves a shell command that Claudine runs for a
document: `shell:` tasks, `::shell`, `$( … )`, and lifecycle `shell` or
shell-valued `set` actions. Those commands go through the normal approval
policy: the blacklist, exclusions, user or repository rules, and a terminal
prompt only when stdin and stderr are terminals. The CLI's automatic
allow-once handler is gone. A sequence's whole known graph is still audited
before any task runs. A target found later is checked only against the
approvals already recorded. If it needs a new one, it fails with
`shell/failed` and `approval_closed` before its initializer runs, even with
`--yolo` and a terminal.

Frontmatter `yolo` now passes from parent to child under the shared
state-passing rule. Sequence tasks, `proxy`/`prep` hand-offs, and
transclusion all inherit it. The child's own value, `with: { yolo: … }`, and
the sender's `yolo: boolean(isolated)` all still override that inheritance.
Live launches, retries, resumes, and dry-run previews read the same effective
value. The missing-approval refusal (`shell/not-approved/non-interactive`,
reason `approval_required`) keeps its code and remedies. When the check that
refuses the command already knows that YOLO was requested, it adds the
optional boolean `err.detail.provider_bypass_requested` and a sentence saying
YOLO covers only provider permissions. DMLS completes and type-checks that
field.

The internal prompts `prompts/_reviews/review-implementation.md` and
`prompts/_reviews/suggestion-review.md` now author `yolo: false` so they stay
supervised. A few direct prompt invocations now need saved approvals:
`_reviews/cycles.md` (`tsx`), `dependency-upgrade.md` (`python3 …/collect.py`),
`format.md` (`rust fmt` and a `cd`), and `blast-radius.md` (`rg`). The
implementation log has the full inventory. The audited `just` launch paths
need no new approvals.

**Packages changed:** `claudine` (library), `claudine-cli`, `darkmatter`
(event template and producer contract), and `darkmatter-lsp` (tests only).
Docs, the `claudine` repo skill, the `use-claudine` caller skill (published),
the generated shipped schemas, and five internal prompts also changed.

## Departures from the spec

1. **Dirty-tree `just pr` route clears `yolo` on the call instead of pinning
   children.** The spec asked for `yolo: false` in each supervised child that
   a `yolo: true` document reaches. The plan's trace said the PR diagnosis
   route had no `yolo: true` sender. In fact, `prompts/_pr/dirty.md` proxies
   to `commit.md` (`yolo: true`), which hands off to push → diagnose →
   interactive triage and fix. The implementation added `yolo: null` beside
   the existing `agent: null`/`model: null` in that proxy's `with:`. That makes
   the dirty-tree route behave like the clean-tree route, with one edit
   instead of four. Recorded in the implementation log under
   `decisions-for-review` and "Deviations from the plan's trace".
2. **Dry run reports "not checked" instead of a value.** The spec says a dry
   run predicts the same launch settings. This holds whenever the effective
   hints can be read. When they cannot be read, for example a malformed
   `yolo`, and no invocation flag is set, `env.YOLO` is reported "not checked"
   instead of guessing `false`. Recorded in `decisions-for-review`.

The pre-run sequence root probe does not add the optional bypass field. The
spec only requires it where the launch path already knows the request, so
this is a deliberate omission, not a departure. Plan-level choices are also in
`decisions-for-review`: shipped schemas generated in Phase 1 rather than
Phase 3, the new `PerSourcePolicy` type in `claudine`, two-repository tests
placed in the library, and test-row splits.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 1 low: caller guidance said every YOLO run refused for a missing approval carries `provider_bypass_requested` and the extra sentence. Early refusals, such as the known-graph audit and root-source approval, correctly omit both. | Reworded three sites: the `use-claudine` composition page, the preflight guide's handler advice, and the field's description in the Darkmatter refusal template. Checked five related sites, which were already correct. Republished the skill. No runtime change. Full Claudine and Darkmatter L1 and lint passed. |
| 2 | codex/gpt-6.1-sol | None. Verified all nine instances of the earlier finding fixed. | — |

It took **two reviews** to reach production ready. The author did not have to
rule on anything.

## Lessons learned

1. **A conditional fact was summarized as if it were unconditional, and the
   docs copied the summary.** This was the only review finding. The spec, the
   plan's Rule 6, and the code all limit the bypass field to checks that
   already know the launch request. The implementation log's closing summary
   said "under YOLO the field is true", and the caller skill repeated it. One
   paragraph of the preflight guide stated the condition correctly; another
   did not. A test asserting the field's absence already existed
   (`a_known_graph_refusal_keeps_the_ordinary_guidance` in `claudine-cli`).
   No one cross-checked the docs against it. *What worked:* sweeping every
   mention of the field and rewording to name when it is absent.
   *Prevention:* when a spec or plan introduces optional or conditional
   output, its doc task should restate the condition and list the paths that
   omit the output. Add that rule to the way plans are written. Also add a
   docs-pass check to `prompts/_implement/implement-plan.md`: every claim
   about an optional field must say when the field is absent.

2. **Process-heavy test rows were slow on Windows and WSL2, which forced a
   second Phase 4 attempt.** This was not a finding, but it cost the most time.
   Matrix rows in `claudine-cli`'s `yolo_shell_approval` and
   `dry_run_launch_identity` each ran two or three `claudine` processes back
   to back, up to 9.9 s on Windows. The Windows and WSL2 legs also share one
   physical host and ran at the same time, which inflated timings. The first
   Phase 4 attempt stopped before the cross-OS checks and had to be resumed.
   There were also infrastructure stalls: a stale clone lock, a full WSL disk,
   and a dropped SSH connection to the macOS host. *What worked:* splitting
   each row into one test per process run (`::dry`/`::real`,
   `::refused`/`::approved`), measuring alone before fixing anything, and
   running `just sweep` on the WSL host. *Prevention:* add a rule to the
   `rust-testing` skill: a matrix row that spawns the CLI runs one process per
   test. The `os` skill already gained the note about overlapping legs.

3. **Changing inheritance needs a route audit, not a static file trace.** The
   plan's prompt audit missed the dirty-tree `just pr` route. On that route,
   `yolo: true` reaches an interactive triage through a success-overlay
   `proxy`. The implementation caught it only because it followed hand-offs
   by hand. *Prevention:* when a spec makes a property start passing down,
   the plan should enumerate the routes, including lifecycle overlays and
   `with:` clears, not just the files. A `claudine sequence --dry-run`-style
   route listing for the internal prompts would make this mechanical. This
   belongs in the way specs and plans are written.

4. **The plan scheduled generated artifacts after the edits that make them
   stale.** About 80 freshness tests failed in Phase 1 until the shipped
   schemas were regenerated, so Phase 1 had to do work the plan assigned to
   Phase 3. *Prevention:* plans should regenerate generated artifacts in the
   same phase as their source edit. This belongs in the plan-writing
   guidance.

## Follow-up work

- **`just cross-check` cannot forward a nextest filterset.** The root and
  remote recipes splice arguments unquoted, so `test(...)` breaks the shell
  on `(`. Positional name filters work. Fix the quoting in the `cross-check`
  recipes and `scripts/cross-check.sh`.
- **macOS path spelling in an L2 test is unproven.** `claudine-cli`'s
  `level2_ac28_lifecycle_lazy_roots.rs` builds an exact rule from
  `fixture.repo.canonicalize()`. On macOS that may be `/private/var/…` while
  `ctx.repo_root` is `/var/…`. Run that L2 test on macOS and normalize if it
  fails.
- **Unexecuted tiers.** The edited L3 Ctrl-C tests
  (`level3_sequence_ctrl_c.rs` on macOS, `level3_windows_sequence_ctrl_c.rs`
  on Windows) and the `prompt-tests` rows in `level2_lifecycle_control.rs`
  compile but were not run. Run them on their next opportunity.
- **`just design` points to a missing `prompts/design.md`.** This gap
  predates the fix. Either restore the prompt or remove the recipe.
- **Installed caller-skill links are rewritten to repository-root paths**
  when `just publish-skills` composes them. This predates the fix and should
  be checked for whether the paths resolve outside this repository.
- **Optional:** the pre-run sequence root probe could add
  `provider_bypass_requested` by calling `mark_provider_bypass` at its
  `approve_document_shell` in `claudine-cli`'s `wrap/sequence/jit.rs`. The
  spec does not require this.
- **User migration, not code:** anyone running `_reviews/cycles.md`,
  `dependency-upgrade.md`, `format.md`, or `blast-radius.md` unattended must
  first save the approvals listed above.
