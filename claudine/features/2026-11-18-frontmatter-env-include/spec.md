---
area: claudine
status: draft-spec
created: 2026-11-18
related:
  - 2026-11-13-r2-evidence
rulings:
  - id: property-name
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The frontmatter property is env-allow (frontmatter properties are
      dasherized; env alone would read as setting variables).
  - id: no-env-require
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      No property for required variables. A document that needs a variable
      checks {{ env.VARIABLE }} in its initialize lifecycle hook and returns
      an error when it is missing; env-allow only admits names and reports
      unset ones in preflight.
---

# Frontmatter `env-allow`: admit named variables past the sensitive-name filter

## Problem

Claudine strips every variable whose name looks like a credential (`*TOKEN*`,
`*KEY*`, `*SECRET*`, …) from a wrapped agent's environment. Today that filter
can be relaxed in only two ways:

1. **`--include <ENV_NAME>`** on each invocation
   (`cli/src/commands/wrap/flags.rs`, `cli/src/commands/compose/mod.rs`).
2. **A provider's `allowed_env_keys`**, a compiled-in, hand-ruled allowlist of
   the provider's *own* keys (`lib/src/provider/mod.rs`).

Neither one fits work that needs credentials only for one document. Running
the `2026-11-13-r2-evidence` plan, Phase 6 failed twice because
`CLOUDFLARE_API_TOKEN` and `GH_TOKEN` never reached the agent. With `GH_TOKEN`
gone, `gh` fell back to an invalid stored login, and the agent reported the
credentials as missing. The workaround is to remember five `--include` flags on
every resumed run of that plan. Widening `allowed_env_keys` would instead hand
those credentials to every session of that provider.

The document that needs the credentials should be the place that says so.

## Proposal

A composition document may declare `env-allow`, a list of environment-variable
**names** that the sensitive-name filter must not remove for this run:

```yaml
---
env-allow:
  - CLOUDFLARE_API_TOKEN
  - CLOUDFLARE_ACCOUNT_ID
  - GH_TOKEN
---
```

Frontmatter `env-allow` and `--include` do the same thing and are combined: a name in
either one is admitted.

## Rules

### What `env-allow` does and does not do

- **Admit only.** A listed name bypasses the sensitive-name filter if the
  variable is present in Claudine's own environment. `env-allow` never sets,
  overrides, or defines a value, and never removes a variable.
- **Names only.** Each entry is an exact variable name that matches
  `^[A-Za-z_][A-Za-z0-9_]*$`. Globs, prefixes, and regexes are refused, so a
  document cannot admit "everything ending in `_TOKEN`".
- **Absent variables are not errors.** A listed name that is not set is
  reported in preflight (see below) and otherwise ignored, just like
  `--include` today.
- **Non-sensitive names are allowed and have no effect.** Listing `HOME` admits
  nothing new, because the filter never removed it. That is not an error.

### Accepted shapes

| Value | Result |
|---|---|
| list of strings | each entry is a name |
| single string | one name (`env-allow: GH_TOKEN`) |
| `[]`, `null`, absent | no names |
| a name failing the grammar | `CompositionError` naming the entry and its position, before launch |
| number, boolean, object, or a non-string list entry | `CompositionError` (wrong type), before launch |

A duplicate name is not an error. Order carries no meaning.

### Templated values

`env-allow` may be templated, so a driver prompt can forward a plan's list:

```yaml
env-allow: "{{ frontmatter(plan, 'env-allow') || [] }}"
```

The early, pre-compose hint parse
(`composition::hints::parse_selection_hints_from_frontmatter`) recognizes only
literal values. A templated `env-allow` is resolved with the rest of the effective
frontmatter and must be resolved before the child environment is built. The
resolved value must then have one of the accepted shapes above.

### Scope: which documents contribute

- Only the **effective frontmatter of the document being run** counts.
  Frontmatter of transcluded files (`::file`) and of documents read with
  `frontmatter(…)` contributes nothing unless the running document forwards it
  explicitly, as in the template above. A transcluded snippet must not be able
  to admit a secret silently.
- Applies to `compose`, `inline-compose`, and `sequence` documents, and to
  every launch they make (each loop iteration and each sequence step).
- A sequence step does not declare its own `env-allow`. Steps inherit the document's
  set.
- A provider rebuild (failover to another provider during a run) admits the
  same names. Frontmatter `env-allow` joins `CredentialPolicyInputs::explicit_include`
  (`cli/src/commands/wrap/launch_plan.rs`), so it survives a rebuild exactly as
  `--include` does.

### The set is fixed when the run starts

The admitted set is resolved **once, before the first launch**, and does not
change for the rest of the run. If a later re-resolution (for example, the next
loop iteration re-reading a plan file) produces a different list, Claudine
keeps the original set and emits one warning naming the names that were added
or removed. It never prints their values.

**Why:** the agent can edit the files the run reads. In the `implement-plan`
loop, the agent rewrites the plan's frontmatter every phase. If the set were
re-read each iteration, an agent could add `AWS_SECRET_ACCESS_KEY` to the plan
and receive it on the next iteration. Fixing the set at start keeps that
decision with the person who launched the run.

### Precedence and interaction

```mermaid
flowchart LR
  A[ambient sensitive variable] --> B{name in --include<br/>or frontmatter env-allow<br/>or provider allowed_env_keys?}
  B -- yes --> C[passed to the agent]
  B -- no --> D[removed]
```

- `--include`, frontmatter `env-allow`, and the provider's `allowed_env_keys` are all
  additive; none of them can remove a name another one admits.
- There is no way, from frontmatter or the CLI, to turn the filter off
  wholesale. That stays out of scope.

### Preflight and dry run

The preflight environment section (and `--dry-run`) lists every admitted
sensitive name with its source (`--include`, `frontmatter`, or `provider`) and
whether it is set. It never shows a value. A listed-but-unset name is shown as
`not set`, so a run like the failed Phase 6 shows the gap before the agent
starts:

```text
admitted  CLOUDFLARE_API_TOKEN   frontmatter   set
admitted  GH_TOKEN               frontmatter   not set
```

`--quiet` hides this section as it hides the rest of the environment details.
`--silent` hides it too.

## Changes

### Phase 1: Claudine library and CLI

- Parse `env-allow` alongside `agent`, `model`, `interactive`, and `yolo`: a new
  `EffectiveSelectionHints.env_allow` (`lib/src/composition/types.rs`) and parser
  (`lib/src/composition/hints.rs`), with `CompositionError` variants for wrong
  type and invalid name.
- Add `env-allow` to Claudine's trigger schemas so documents get it typed without a
  `$schema`.
- Merge the resolved names into `explicit_include` when the compose/sequence
  launch plan is built (`cli/src/commands/compose/prep.rs`, which already
  carries `shared.include`). Fix the set at the first launch, and warn on later
  drift as described above.
- Add the source and set/not-set columns to the preflight and dry-run
  environment rendering.

### Phase 2: Callers

- `prompts/_implement/implement-plan.md` forwards the plan's list:
  `env: "{{ frontmatter(plan, 'env-allow') || [] }}"`. Do the same for the sibling
  drivers in `prompts/_implement/` that launch agents against a plan.
- Add `env-allow:` to the frontmatter of `features/2026-11-13-r2-evidence/plan.md`
  with the names its remaining phases need: `CLOUDFLARE_API_TOKEN`,
  `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_METRICS_API_TOKEN`, `GH_TOKEN`, and
  `GITHUB_TOKEN`.

### Docs and skills

- `claudine/docs/topics/frontmatter-properties.md`: an `env-allow` row under
  Composition Core.
- `claudine/docs/topics/composition.md`: a section with the rules above,
  including the fixed-at-start rule and why.
- `claudine/docs/topics/execution-flow.md`: the "Affected by" table gains
  frontmatter `env-allow` next to `--include`.
- `claudine/docs/use-skills/use-claudine/composition.md`: add `env-allow` to the
  frontmatter key table, then `just publish-skills`.
- `.claude/skills/claudine/`: note where the merge into `explicit_include`
  happens.

## Tests (L1)

- Parsing: list, single string, empty, null, absent; each wrong type; invalid
  names (`FOO*`, `1FOO`, `FOO-BAR`, empty string); duplicates are accepted.
- Admission: a sensitive variable listed in `env-allow` reaches the child; one that
  isn't listed is still removed; `env-allow` together with `--include` admits the
  union; a listed but unset name admits nothing and shows as `not set`.
- Scope: `env-allow` in a transcluded file admits nothing; a templated `env-allow` that
  forwards `frontmatter(plan, 'env-allow')` admits the plan's names.
- Fixed set: a loop whose second iteration re-resolves `env-allow` to a larger list
  still passes only the original names, and emits one warning that names the
  added variable and does not contain its value.
- Rebuild: after a provider failover, the frontmatter names are still
  admitted.
- Redaction: no preflight, dry-run, warning, or log line contains an admitted
  variable's value.

## Out of scope

- Setting values from frontmatter (`env-allow: { FOO: bar }`). Values never belong in
  a document.
- Pattern-based admission.
- Any change to `allowed_env_keys` or the sensitive-name recognizer
  (`lib/src/secrets/`).
- Codex's own `shell_environment_policy`. If Codex filters the same names
  again inside its sandbox, that needs its own fix; this spec only makes sure
  Claudine passes the variables on.

## Open questions

1. **Name** (resolved: ruling `property-name`). The property is `env-allow`.
   Frontmatter properties are dasherized, and `env` alone would read as
   *setting* variables, as it does in GitHub Actions, Docker Compose, and MCP
   server definitions.
2. **Unset names** (resolved: ruling `no-env-require`). No required form: a
   document that needs a variable checks `{{ env.VARIABLE }}` in its
   `initialize` hook and returns an error when it is missing.
