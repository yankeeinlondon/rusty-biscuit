# Implementation and review

Choose **one** entry point based on the files beside `spec.md`. Each
sequence runs the steps it needs and reads progress from disk on a rerun.

| Starting point | Run from the directory containing `spec.md` | Successful outcome |
| --- | --- | --- |
| Reviewed spec that needs a plan | `claudine sequence @prompts/complete.yaml spec=./spec.md` | Plan, implementation, review and repairs, then `summary.md` |
| Existing plan or interrupted implementation | `claudine sequence @prompts/implement.yaml spec=./spec.md` | Remaining phases, review and repairs, then `summary.md` |
| Implemented spec that needs review or repairs only | `claudine sequence @prompts/fix.yaml spec=./spec.md` | Numbered reviews and repairs until the spec is ready |

From a package area or the repository root, `just complete`, `just implement`
and `just fix` invoke the corresponding sequences. They pass arguments
unchanged, for example `just fix spec=features/demo/spec.md --dry-run`.
Use paths from the directory containing the selected justfile.
For interactive clarification, `just clarify` runs `claudine compose
@prompts/clarify.md` with `spec=` or `design=` and a provider such as `--codex`.

All three sequences require `spec=`. The old `implement.md` router and direct
implementation of standalone reviews are retired. For a standalone review,
group the accepted findings into feature or fix specs and keep the review
as supporting evidence. Numbered reviews belong to the repair cycle for
an implemented spec.

`@prompts/` starts at the repository root. The `spec=` path starts at the
launch directory. Check `git status` first. All three workflows can change
code. After a phase, the implementation prompt can stage and commit all
outstanding changes. Claudine can ask for shell approval during preflight
even when the implementation step will be skipped.

## Start from a reviewed spec with `complete.yaml`

`complete.yaml` checks `reviewed: true` on the spec. An unreviewed spec
produces a warning and skips the run. For an unimplemented spec with no
sibling `plan.md`, it calls `prompts/plan.md`. If planning stops for
rulings, resolve `required-rulings` in the spec and rerun the same command.

An existing plan is reused. An already implemented spec can resume without
a plan. In either case, `complete.yaml` delegates to `implement.yaml` once.
Only the author runs `just archive` to move the spec into `_completed`
after review closes. The YAML sequence leaves the directory in place.

## Run or resume a plan with `implement.yaml`

`prompts/_implement/implement-plan.md` checks for the plan when the
implementation step starts. A missing plan stops that step before it
creates a log or launches a provider. Check these files before resuming.

- **`spec.md`** — Resolve `needs-rulings: true`. Each `depends-on` entry
  that resolves must have `implemented: true`. The prompt searches active
  and completed features and fixes in the same package area, starting with
  the spec's own category. Check spelling because missing entries are
  skipped. `next-spec` tells you which spec to run next. The sequence
  handles one spec per invocation.
- **`plan.md`** — Set a positive `total-phases` (or `phases`) and resolve
  any `open-questions`. `phase` names the next phase to run, falling back
  to `start-phase` and then `1`. For example, `stop-before-phase: 3`
  allows phases 1 and 2 to finish.

If a hold leaves the spec unfinished, the sequence exits nonzero before
review. Check `implementation-log.md` and the plan, resolve the hold, and
repeat the command. Each successful phase saves the next `phase` in
`plan.md`. The sequence rereads `spec.md` before each subsequent step.
With `implemented: true`, it skips the phases and calls `fix.yaml`.
Once `ready: true`, `prompts/_implement/summarize.md` writes the outcome
and lessons learned to `summary.md`. Rerunning on an already ready spec
regenerates the summary.

## Review and repair with `fix.yaml`

`fix.yaml` rejects an unimplemented spec, skips a ready spec, and writes
no summary. It can edit code and ask the author for decisions.

Each pass of `prompts/_fix/cycle.yaml` reads the latest `review-N.md`.
With no prior review, it starts at step 3.

1. Collect pending `human-in-the-loop` rulings interactively. The review
   must record `human-resolved: true` before repairs can proceed.
2. Repair a review with `ready: false` unless that review already has
   `implemented: true`. On a review, `implemented` means the findings
   have been addressed.
3. Review the implementation against the spec. The reviewer writes
   `review-N.md` and updates `review-iterations` and `ready` on the spec.
   An interrupted review missing `ready` reuses its number.

Each round starts by clearing the previous `cycle-verdict`. If every
finding is blocked and no ruling is pending, the cycle stops early.
After five passes without a ready review, `prompts/_fix/handler.md`
records a `cycle-verdict` on the spec and explains it in the latest review.
`extend` starts another round, up to three rounds per invocation.
The run fails on `needs-human`, `stop`, a missing verdict, or exhaustion
of the three rounds. Address the reason in the review and rerun the same
command. The cycle resumes from the files on disk.

## Choose providers or preview a run

The planning step in `complete.yaml` uses the defaults in `prompts/plan.md`.
The implementation and review steps share the same defaults across entry points.

| Role | Default provider and model | Setters |
| --- | --- | --- |
| Create a missing plan | `codex` / `gpt-6.2-sol` | Defined by `prompts/plan.md` |
| Implement phases, collect rulings, repair findings, write the summary | `claude` / `opus` | `implement-agent`, `implement-model` |
| Review and decide round verdicts | `codex` / `gpt-6.1-sol` | `review-agent`, `review-model` |

For example, to change the implementer while keeping the default reviewer, run

```sh
claudine sequence @prompts/implement.yaml spec=./spec.md implement-agent=codex implement-model=gpt-6.2-sol
```

Append `--dry-run --json` to [preview a sequence](./topics/flow-control/sequences.md).
Previews of `implement.yaml` and `complete.yaml` can exit nonzero with
`output/required-property` warnings for `plan` and `total-phases` even
when the plan exists and supplies the phase count. Check `plan.md`
directly. A preview leaves files unchanged. In a live run, `complete.yaml`
can create the plan before the implementation step checks it.

## Check workflow changes

Run `just test-prompts` for the implementation and review checks. The
sequence test substitutes short task prompts and a local provider stub
to verify that an implemented spec resumes at repair, gets reviewed, and
produces one summary. Use `just test-prompts shipped_implementation::`
to run that group with a failing exit status on errors. Use
`just test-prompts review_fix_rehearsal::` to run the real `just fix`
wrapper and sequence against stub providers. The default and
`just test-prompts all` report failures without failing the command. See the
[test input guide](docs/cicd/test-inputs.md#the-internal-prompt-folders-are-never-test-inputs)
for the broader opt-in suite.
