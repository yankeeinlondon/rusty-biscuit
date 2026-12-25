---
title: Run specification workflows with Just and Claudine
description: Choose the right prompt to clarify, implement, or review a specification and resume interrupted work.
last_updated: 2026-12-25
---

# Run specification workflows with Just and Claudine

Run these recipes from the repository root or a package area. Choose the
entry point that fits your current files. For example, if you already have
a plan beside your spec, preview the implementation workflow with
`just implement spec=features/demo/spec.md --dry-run`.

| What you have | Example command | What runs |
| --- | --- | --- |
| Questions about a spec | `just clarify spec=features/demo/spec.md --codex` | Interactive clarification with `prompts/clarify.md` |
| Questions about a design | `just clarify design=features/demo/design.md --codex` | The same prompt using the design document |
| A reviewed spec | `just complete spec=features/demo/spec.md` | `prompts/complete.yaml` checks review status, creates a missing plan if needed, and calls the implementation workflow |
| A plan or partial implementation | `just implement spec=features/demo/spec.md` | `prompts/implement.yaml` runs remaining phases, calls the review workflow, and writes a summary |
| An implemented spec | `just fix spec=features/demo/spec.md` | `prompts/fix.yaml` reviews and repairs the implementation |

The recipes in `just/review.just` forward each argument to Claudine.
`clarify` uses `claudine compose`. The other three use `claudine sequence`.
The `@prompts/` prefix locates prompts at the repository root. Give
`spec=` and `design=` paths relative to the directory containing the
selected justfile, or use absolute paths. Quote paths containing spaces.

## Choose a provider

For clarification, pass a provider flag such as `--codex`. For the sequences,
omit provider settings to use the defaults. To use Codex for repairs with
the default Codex reviewer, run the following command.

```sh
just fix 'spec=features/demo case/spec.md' implement-agent=codex implement-model=gpt-6.2-sol
```

The former Bash loop's `--use-defaults` and `--just-codex` switches are
retired. The sequence accepts `review-agent`, `review-model`,
`implement-agent` and `implement-model` directly. Use a spec file path
in place of the old name filter.

## Resume work

Check `git status` before a live run. Implementation can stage and commit
outstanding changes. Add `--dry-run` to preview without launching a provider.
Previews of `implement` and `complete` can exit with status 1 for
`plan` and `total-phases` warnings. Check the plan beside the spec.
The standalone `md schema validate` command can flag missing launch inputs
and unevaluated expressions in these files. Use Claudine's `--dry-run`
with a real `spec=` or `design=` to check the invocation.

```mermaid
flowchart TD
    C["complete · reviewed spec"] --> P{"Needs a plan?"}
    P -->|Yes| Plan["Create plan"] --> I
    P -->|No| I["implement · resume phases"]
    I --> F["fix · collect rulings, repair, review"]
    F --> R{"Ready?"}
    R -->|No| Continue{"Another pass allowed?"}
    Continue -->|Yes| F
    Continue -->|No| Stop["Stop and report the reason"]
    R -->|Yes| End["Review complete"]
    End -->|Called by implement| Summary["Write summary.md"]
```

Rerun the same command after resolving a hold or interruption. The
implementation workflow consults the plan's next phase. The review workflow
reads the latest numbered review, collects outstanding rulings in a terminal
and repairs pending findings before the next review. A ready spec skips the
review cycle. After five passes without a ready review, a verdict can extend
the run to another round, up to three rounds total. A stop, unresolved
decision or exhausted limit ends the run with a failure.

## Archive reviewed work

`just complete` runs the workflow and leaves the directory in place.
Only the author runs `just archive` after review closes to move a feature
or fix into `_completed`. Run it from the area that owns the spec.
