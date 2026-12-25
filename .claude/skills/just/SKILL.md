---
name: just
description: >
  Reference for `just`, the command runner. Use when working in a project with
  a `justfile` or when the user mentions `just` or `justfile`.
---

# Just


## Discovery

- `just --dump` Print justfile
- `just --evaluate` Print variable values
- `just --help` Print detailed command-line syntax help
- `just --list` Print recipes with descriptions
- `just --groups` List the groups in the current scope
- `just --list --group testing` Show one group without running any recipes
- `just --show <RECIPE>` Print recipe source
- `just --summary` Print recipes without descriptions

## Execution


- `just` Run default recipe
- `just <RECIPE>` Run specific recipe
- `just <RECIPE> <ARG1> <ARG2` Run recipe with arguments

## Syntax

```just
executable := 'main'

# Compile main.c
[group("development")]
compile:
  cc main.c -o {{ executable }}

# Run main
[group("development")]
run: compile
  ./{{ executable }}

# Run a named test
[group("testing")]
test name: compile
  ./bin/test {{ name }}

# Start a web server
[group("development")]
serve port='8080':
  python -m http.server {{port}}

# Publish the current tag
[group("release")]
publish:
  #!/usr/bin/env bash
  set -euxo pipefail
  tag=`git describe --tags --exact-match`
  ./bin/check-tag $tag
  git push origin $tag
```

## Notes

Every public recipe needs a group and a short description. Put a single
`# Summary` immediately above `[group("testing")]`. For a block of design
notes, finish with an explicit summary so the last comment line cannot
become a partial sentence in the listing.

```just
[group("testing"), doc("Run L1 source tests")]
test *args="":
    @just _test my-package {{ args }}
```

Use double quotes and keep groups lowercase with hyphens. Check the parsed
listing with `just --list` and run `just check-canonical` at the root.
The latter checks public metadata in the root, shared files and tracked
area justfiles. The 12 required recipes apply only to curated areas.
Private helpers start with `_` or carry `[private]`.

By default, each line of a recipe runs in a fresh shell. Recipes whose bodies
start with `#!` are written to a file and executed as a script.

Commonly used commands and scripts should be turned into `just` recipes.

## In this Monorepo

Run `just --list` for local and imported recipes. From an area such as
`schematic/`, use `just --justfile ../justfile --list` to see repository
commands. Nested areas such as `claudine/gen/` use `../../justfile`.
The default help screens print the correct command. Keep `default` private
with `[private]` so the listing contains only the commands it describes.
For specialized tools use `--list` directly because their first recipe can
execute a check.

Use `just --list --group operations` for `build`, `commit`, `install` and `lint`.
Use `just --list --group agentic` for agent shortcuts.
The `testing` group includes the opt-in `test-prompts` recipe.

- there is a `justfile` at the root of the monorepo
- there is a `justfile` in each "package area" in the mono repo (run `sniff repo package-areas`) for a list of package areas
- the justfile's leverage a set of shared recipes that live in the `just/*` directory:
    - `ai.just` provides provider shortcuts and `just test-prompts` for the core implementation and review workflows. Use `just test-prompts all` for the broader checks or `just test-prompts shipped_implementation::` to filter Claudine's prompt tests.
    - `devops.just` provides useful devops commands like `commit`, `_build`, `_lint`, `_install`, and many more
    - `lifecycle.just` provides `schedule` to activate unscheduled work and `archive` for the author to move reviewed work to `_completed`. Agents never run `just archive`.
    - `notify.just` provides ways to inform the user of status including:
        - `_speak` provides TTS services to allow the host to speak a message
        - `_play` and `_play_background` provides a set of sound effects which the user can choose from to indicate some sort of event
        - etc.
    - `review.just` passes arguments directly to Claudine. Use `just clarify spec=path/to/spec.md --codex` or `design=path/to/design.md` for interactive clarification. Use `just complete spec=…` to start with a reviewed spec, `just implement spec=…` to run a plan, or `just fix spec=…` for review and repairs. See the [workflow guide](claudine/docs/moving-away-from-just-fix-recipe.md).
    - `spec.just` provides `just feature` and `just design`.
    - `util.just` provides a number of utility recipes that the other `.just` files leverage

## Memory

### Starting a Task

When you start your work read the memory/just.md file (if it exists) as it provides useful context that has been learned over time.

### Completing a Task

If you feel like you learned something novel about `just` and not within your normal training set that is worth remembering then you should append that learning to the `memory/just.md` file (create the file if it doesn't exist).


## Parameters

[Recipe Parameters](https://just.systems/man/en/recipe-parameters.html) documentation.
