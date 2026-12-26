# Future merge notes: `feat/fuzz-infra-release` ← `main`

Preview taken 2026-11-25 with `git merge-tree` (working tree untouched).

- branch `8c245898a`, `origin/main` `e94a4a2ea`, merge base `360973489`
- 107 commits ahead, 118 behind
- the preview with uncommitted tracked changes included (`git stash create`)
  gives the **same four conflicts** as committed `HEAD`; no untracked file
  collides with a path `main` adds
- commit or stash the uncommitted work before merging

## Ruling

**kebab-case is correct.** `main`'s `d2912ffc9` (`chore(repo): migrate
workflow inputs to kebab-case`) wins on naming everywhere. Our branch wins on
structure (the resumable phase driver from `896ad6508`, `34a581e8f`,
`fe431ea46`). When resolving, keep our content and spell every key in
kebab-case, **including keys this branch introduced** (`commit-phase`,
`commit-message`, ...).

Hyphenated names in expressions are safe: Darkmatter lexes an inner `-`
followed by an identifier character as part of the name, so
`spec && pending-review` reads the `pending-review` key
(`darkmatter/docs/topics/darkmatter-expressions.md`, "Identifiers are
letters, digits, `_`, and inner `-`"). The flip side: subtraction from a
name needs spaces (`phase - 1`, never `phase-1`). Check any arithmetic you
touch while renaming.

## Conflicts (4 files)

### `docs/dependencies.md` — 1 hunk, trivial

Both sides appended entries at the same spot. Keep **both**: our
`release` / `repo-deps` / `evidence-client` entries and `main`'s
`tools/test-toolkit` (`syn`, `proc-macro2`) entry from `1e24d9cb4`.

### `prompts/implement.md` — 2 hunks

- frontmatter: keep our `log: null`, `commit_phase`, `commit_message`
  inputs, renamed to `commit-phase`, `commit-message`; keep `pending-review`
- `initialize`: keep our `when: "plan"` → `proxy` block to
  `./_implement/implement-plan.md`, renaming its `with:` keys
  (`commit-phase`, `commit-message`) and `pending_review` references to
  `pending-review`

### `prompts/_implement/implement-feature.md` — 2 hunks

Our side rewrote this down to a thin entry point. Take ours, then kebab-case
its keys (`commit-phase`, `commit-message`; any `start_phase` →
`start-phase`).

### `prompts/_implement/implement-plan.md` — 12 hunks, the real work

Take ours throughout and rename. Keys seen in the hunks:

| ours (snake_case) | resolve to |
| --- | --- |
| `pass_icon` | `pass-icon` |
| `commit_phase` | `commit-phase` |
| `commit_message` | `commit-message` |
| `total_phases` | `total-phases` |
| `start_phase` (frontmatter lookup) | `start-phase` |
| `depends_on` (comment + lookups) | `depends-on` |
| `required_rulings` | `required-rulings` |
| `needs_rulings` | `needs-rulings` |
| `open_questions` | `open-questions` |

Also:

- keep our `dirname(absolute(...))` path expressions and `env-allow` line
  (`main` still has bare `dirname(...)`)
- keep our removal of `ensure_file: "{{log}}"` (`main` still has it)
- **`area:` differs in meaning, not just name.** Ours:
  `ctx.area ? ctx.area : ctx.is_monorepo ? 'monorepo-root' : 'repo-root'`;
  `main`: `ctx.area ? '**area:** ' + ctx.area + ', ' : ''`. Decide which the
  body expects; ours is load-bearing for the drift guard below, so check
  where `{{ area }}` is used in the body before picking
- our side fixed the "metedata" → "metadata" typo that `main` still has;
  keep ours and apply the `total-phases` rename in that error string

After resolving, grep the three files for leftover snake_case keys:

```sh
grep -nE "\b(pass|commit|total|start|depends|required|needs|open|pending)_[a-z]+" \
  prompts/implement.md prompts/_implement/implement-feature.md prompts/_implement/implement-plan.md
```

## Not a conflict, but breaks after the merge

These merge silently and will go red (or go stale) once the prompts use
kebab-case:

1. **Prompt drift guard** —
   `claudine/cli/tests/prompts/shipped_prompt_route_drift.rs`
   - `LOAD_BEARING_PLAN_KEYS` lists `total_phases`, `pass_icon`,
     `commit_phase`, `commit_message`; rename to kebab-case
   - both fixture copies must be refreshed to match the resolved prompts:
     `claudine/cli/tests/fixtures/shipped_implement_route/` and
     `claudine/cli/tests/fixtures/frozen_prompts/shipped_implement_route/`
   - then re-pin the hashes in `shipped-hashes.json`:
     `CLAUDINE_UPDATE_SHIPPED_PROMPT_HASHES=1 just test-prompts shipped_implement`
     (from `claudine/`)
2. **L2 shipped-route test** —
   `claudine/cli/tests/level2/level2_lifecycle_control.rs:4972` stages a plan
   with `total_phases:` / `start_phase:` frontmatter. Once the prompt reads
   `frontmatter(plan, 'total-phases')`, change the staged plan to
   `total-phases:` / `start-phase:`.
3. **Claudine lib unit tests** that use `total_phases`, `pass_icon`,
   `start_phase` (`claudine/lib/src/composition/looping/...`) are
   self-contained templates and do not read the shipped prompts; leave them
   unless you want them to model the convention.
4. **Existing plans** in `*/features/*/plan.md` and `*/fixes/*/plan.md`
   that still carry `total_phases` / `start_phase` will not be found by the
   renamed lookups. `d2912ffc9` did not migrate them; check any active plan
   you intend to run with `implement`.

## Auto-merged (17 files) — sanity-check only

`.claude/skills/claudine/SKILL.md`, `.claude/skills/os/windows.md`,
`CLAUDE.md`, `Cargo.lock`, `justfile`, `just/devops.just`,
`claudine/README.md`, `claudine/docs/topics/flow-control/lifecycle.md`,
`claudine/docs/use-skills/use-claudine/lifecycle.md`,
`claudine/cli/tests/bin/fake_goose/main.rs`, `claudine/cli/tests/l1/main.rs`,
`sniff/cli/tests/l1/snapshots.rs`, `tools/test-toolkit/Cargo.toml`, and the
uncommitted-side files.

- `Cargo.lock`: confirm with `cargo metadata --format-version 1 >/dev/null`
  (or a build) after the merge
- `claudine/docs/.../lifecycle.md` and the `use-claudine` skill both changed
  on each side; read them for snake_case examples of the implement inputs and
  run `just publish-skills` in `claudine/` if the skill changed

## Verification after the merge

- `just test claudine` (L1) and the prompt tests above
- `just test-l2` in `claudine/` for the shipped-route row
- `just ci-local --plan` before pushing
