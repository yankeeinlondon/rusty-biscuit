---
kind: canonical-documentation
---
# Shell Completions

Claudine ships dynamic shell completions for `bash`, `zsh`, and `fish`.
On every `<TAB>` the generated script invokes a hidden subcommand,
`claudine __complete`, which classifies the cursor position, dispatches
to a slot-specific completer, and prints one candidate per line on
stdout. Non-targeted slots produce no candidates, which lets each shell
fall back to its native file / flag completion. Fish uses an explicit
`__fish_complete_path` call inside the generated function so empty
engine output still surfaces path candidates.

This document is the canonical user-facing reference for the completion surface:
how to install it, what the root menu offers, how composition-command
completion behaves (per mode), how `@`-gated setter values work, why
PowerShell and Elvish wire in, and how
the engine hits its sub-100 ms target without an on-disk cache.

Key code:

- Engine entry point — [`claudine/cli/src/completion/engine/mod.rs`](../../../cli/src/completion/engine/mod.rs)
- Root menu — [`claudine/cli/src/completion/root_menu.rs`](../../../cli/src/completion/root_menu.rs)
- Composition pipeline — [`claudine/cli/src/completion/composition/mod.rs`](../../../cli/src/completion/composition/mod.rs)
- ENTER-path autocomplete UI — [`claudine/cli/src/completion/autocomplete_ui.rs`](../../../cli/src/completion/autocomplete_ui.rs)
- Default markdown glob — [`claudine/cli/src/completion/default_glob.rs`](../../../cli/src/completion/default_glob.rs)
- Setter-value completer — [`claudine/cli/src/completion/setter_value.rs`](../../../cli/src/completion/setter_value.rs)
- Scope resolution — [`claudine/cli/src/completion/scopes.rs`](../../../cli/src/completion/scopes.rs)
- Walker — [`claudine/cli/src/completion/walker.rs`](../../../cli/src/completion/walker.rs)
- Frontmatter gates — [`claudine/cli/src/completion/frontmatter.rs`](../../../cli/src/completion/frontmatter.rs)
- Fuzzy matcher — [`claudine/cli/src/completion/fuzzy.rs`](../../../cli/src/completion/fuzzy.rs)
- Shell scripts — [`claudine/cli/src/completion/bootstrap.rs`](../../../cli/src/completion/bootstrap.rs)
- `__complete` CLI contract — [`claudine/cli/src/commands/completions.rs`](../../../cli/src/commands/completions.rs)
- Interactive schema collection — [`claudine/cli/src/commands/schema_interactive/mod.rs`](../../../cli/src/commands/schema_interactive/mod.rs)

## Installation

`claudine completions <shell>` prints the registration script for the
requested shell. Redirect it into the shell's completion file once:

```sh
# Bash
claudine completions bash > ~/.local/share/bash-completion/completions/claudine

# Zsh — drop into any directory in $fpath
claudine completions zsh > "${fpath[1]}/_claudine"

# Fish
claudine completions fish > ~/.config/fish/completions/claudine.fish

# PowerShell — add this line to $PROFILE (see "PowerShell")
claudine completions powershell | Out-String | Invoke-Expression

# Elvish — a module, then `use claudine-completion` in rc.elv (see "Elvish")
claudine completions elvish > ~/.config/elvish/lib/claudine-completion.elv
```

Open a new shell (or re-source the rc file) and completion is live. The
zsh script autoloads and runs `compinit` on demand so `source <(claudine
completions zsh)` early in `.zshrc` still works.

**Why the scripts shell out to `__complete` on every `<TAB>`.** The
candidate set depends on filesystem state — which markdown files exist,
which ones have the right frontmatter, which scopes apply from the
user's cwd — so a statically generated completion script cannot
produce it. The generated script is static; the candidates are fresh on
every press.

## Root-level menu

When the cursor sits at the subcommand slot (argv position 1, or after
a run of global flags), the engine emits a curated, spec-ordered
subcommand list. The order is:

1. **Composition** — `compose`, `inline-compose`, `sequence`.
2. **Wrapped execution** — one catalog-derived token per compiled provider:
   `claude`, `codex`, `gemini`, `goose`, `kimi`, `opencode`, `qwen`, `kilo`,
   `pi`, `antigravity`.
3. **Shared resources** — `skills`, `commands`, `agents`, `mcp`.
4. **Hooks & actions** — `hooks`, `actions`.
5. **Administration** — `sync`, `uninstall`, `providers`, `logs`,
   `completions`, `config`.
6. **`setup`** — conditional; see below.

**Why this order.** Composition is the most-used subcommand surface in
daily Claudine use, followed by the provider wrappers. Shared resources
and hook machinery come next because users reach for them repeatedly
during setup. Administration is last because those commands are
typically run once per project.

### `setup` visibility rule

`setup` is elided from the root menu when **either**:

- a user-scope Claudine config exists at `~/.claudine/config.yaml`
  (also accepted: a legacy `config.json`, which the next load converts), **or**
- a repo-scope Claudine config exists at `<repo>/.claudine/config.yaml`
  (or a legacy `config.json`) when cwd is inside a detected git repo.

**Why.** A configured user rarely runs `setup` again (after an upgrade,
when `md` names it), so offering it on every root `<TAB>` crowds the menu;
`claudine setup` still runs, and `claudine --help` lists it. Presence-only checks (`fs::metadata`)
keep the rule fast — the configs are never parsed.

### `--help` rule

The **only** flag offered at the root level is `--help`. Typing `-`,
`--`, `-h`, or any `--h…` prefix resolves to `--help` as the sole
candidate. Any other flag-shaped partial returns zero candidates so the
shell stays silent rather than firing its generic flag completion.

**Why.** Global flags (`--verbose`, `--debug`, `--plain`) are fully
documented in `claudine --help`; offering them at every `<TAB>`
adds noise without improving discovery. `--help` is the one flag that
*is* useful from a cold start, so we keep it in the menu.

## Composition commands

`compose`, `inline-compose`, and `sequence` share one completion
pipeline, parameterised by a `ComposeMode`. Mode determines:

- which scopes are walked;
- which frontmatter gate files must pass;
- which additional directories (`docs/`, `skills/`) extend the scope
  set.

All three also share the partial-length progression, fuzzy matching
rules, file-reference resolution, `.gitignore` semantics, and the
`MAX_CANDIDATES = 500` budget.

### Scopes

The engine resolves a `ScopeSet` in priority order (earlier scopes win
on dedup). Two iteration orders are exposed: the **default** order used
by the empty / committed-directory pipelines, and the **magic-path**
order used when the typed partial begins with `@`.

Default iteration order (`ScopeSet::iter_scopes`):

1. **Repo root** — `<repo>/prompts/` when cwd is inside a detected
   git repo.
2. **Package-area root** — `<repo>/<area>/prompts/` when `<area>` is
   the enclosing monorepo area from `sniff` and is not the virtual
   `"root"` package.
3. **Package root** — `<pkg>/prompts/` when cwd is inside a discrete
   package.
4. **Repo Claudine scope** — `<repo>/.claudine/prompts/`.
5. **User Claudine scope** — `~/.claudine/prompts/`.
6. **Extras** — mode-specific (see below).

Magic convention roots come from Claudine's shared `with_prompt_magic_roots`
registration, which adds them to the request snapshot before Darkmatter's
builder makes the completion context (the same builder call composition
uses), and are expanded by `FileReference::complete_partial_in_context`.
Claudine registers its prompt conventions around biscuit-file's intrinsic
roots, and biscuit-file orders every `@` root into two tiers: the **local**
tree is exhausted before anything home-based. `<local>` is the repository
root when the launch directory is inside one, and the launch directory itself
when it is not. The complete effective `@` order is:

**Local tier**

1. **Discrete package prompts** — `<pkg>/prompts/`.
2. **Package-area prompts** — `<repo>/<area>/prompts/`.
3. **Local prompts** — `<local>/prompts/`.
4. **Local Claudine scope** — `<local>/.claudine/prompts/`.
5. **Local document scopes** — `<local>/docs/`, then the agent-skill peers
   (`<local>/.claude/skills/`, `.codex`, `.gemini`, `.opencode`, `.goose`,
   `.qwen`, `.kimi`).
6. **Intrinsic local roots** — discrete package, package area, then
   `<local>`.
7. **Local Claudine fallback** — `<local>/.claudine/`.

**User tier**

8. **User Claudine scope** — `~/.claudine/prompts/`.
9. **Intrinsic home root** — `~`.
10. **User Claudine fallback** — `~/.claudine/`.

Runtime composition, the invocation context, and completion all register
this identical ordered list. The prompt directories (1–5, 8) serve the
concise `@plan.md` form. The path-shaped `@prompts/plan.md` form is served by
the bare roots: the intrinsic roots (6, 9) reach any `prompts/` under the
package, area, local root, or home, and the Claudine fallbacks (7, 10) reach
`<local>/.claudine/prompts/` and `~/.claudine/prompts/`, so the form also
works in a local tree with no `prompts/` directory and outside any
repository. Within each tier the fallback comes last so a closer `prompts/`
still wins; across tiers, every local match beats every user match.

The two `~/.claudine` rows are registered explicitly as user tier, so they
stay behind the local tree even when the launch directory or repository *is*
`$HOME`. A prompt loaded from `~/.claudine` or another repository that
itself contains `@` references resolves them against the same launch tree
first (see [Local Wins](./compose-prompt-rules.md#local-wins)). The default
non-magic pipeline retains its separate display-oriented scope ordering.

**Why a single scope resolution per invocation.** `sniff::detect_repo_structure`
can shell out to `cargo metadata` on first call. Threading a single
`ScopeContext` through the pipeline keeps that cost bounded at one
shell-out per `<TAB>`, not one per scope.

### Prefix-length progression

| Partial length | File matching (high-profile scopes) | Directory matching (repo / CWD walk) |
|---|---|---|
| 0 chars (empty, `@`, committed directory) | Enumerate files only — no fuzzy matching | No directory suggestions |
| 1–2 chars | Fuzzy subsequence match on filenames in high-profile scopes | Case-insensitive **starting-substring (prefix)** match on directory names across the repo (or CWD if not in a repo) |
| 3+ chars | Fuzzy subsequence match on filenames in high-profile scopes | Case-insensitive **fuzzy subsequence** match on directory names across the repo (or CWD if not in a repo) |

The directory walk is repo-wide: it scans the repo root (or CWD when
not inside a git repo) regardless of the high-profile scope set. Files
continue to come from high-profile scopes only — directories come from
anywhere in the project.

**Why a repo-wide directory walk.** Restricting directories to
high-profile scopes (`prompts/`, `.claudine/prompts/`, etc.) makes
short partials nearly useless for anything other than the canonical
prompts roots. Letting users drill into any directory before switching
to committed-directory mode keeps `<TAB>` useful as a navigational
tool across a monorepo, not just inside curated prompt folders.

**Why prefix at 1–2 chars and fuzzy at 3+.** With only one or two
characters typed, fuzzy subsequence matching on directories produces
too many incidental hits (every name containing those letters in
order). Prefix matching at short lengths keeps the candidate list
tight; once the user has typed three characters they have committed
enough that fuzzy matching becomes useful again.

### Fuzzy vs. prefix matching

File matching against high-profile scopes is always **subsequence
fuzzy** on the filename stem (case-insensitive), at every non-empty
partial length. Directory matching against the repo-wide walk uses
prefix matching at 1–2 characters and fuzzy matching at 3+ characters
(see the table above). Empty partial and committed-directory forms
skip matching entirely and emit everything in the walked scope.

**Why subsequence for files.** Users routinely type prompts by
abbreviation (`@omp` → `prompts/omnipotent.md`). Strict prefix matching
would force them to remember the exact leading characters of every
file.

### Magic `@` resolution

A partial beginning with `@` is a magic path — a **filename search**. The
engine builds one `FileResolutionContext` from the request snapshot the
`claudine` binary took at startup (its launch directory, HOME, and
environment), asks
`FileReference::complete_partial_in_context` for the ordered roots and rendered
prefix, and emits that prefix plus each matching basename. A bare partial emits
`@<basename>`; a path-shaped partial retains its scope. The `@` stays because it
is a runtime-resolution marker — at launch the composition pipeline resolves
the committed value through the identical ordered roots
(see [Composition](../composition.md) and the prompt-magic search roots in
`claudine::composition::resolve`).

```text
claudine compose @plan<TAB>
→ @plan.md
```

Candidates are **deduped by basename** across all magic scopes, so a
filename present in several scopes (e.g. both `<repo>/prompts/plan.md` and
`~/.claudine/prompts/plan.md`) surfaces once. The closest scope (iterated
first) owns the candidate's sort rank; runtime resolution independently
picks the closest file on disk.

**Why keep the sigil.** The whole point of `@` is to defer the concrete path
decision to the shared ordered roots. Bare searches stay concise as
`@<basename>`; an authored scope remains present so completion does not discard
syntax that the shared parser classified.

#### Path-shaped form: `@prompts/plan`

A `/` in the magic body constrains the **walk** to that subdirectory (the
portion before the last `/`) and remains in the emitted candidate.
Multi-segment paths are supported (`@a/b/c`).

```text
# Walk is constrained to the shared roots' prompts/ children
claudine compose @prompts/plan<TAB>
→ @prompts/plan.md
```

When the path-shaped `dir` does not exist under a particular scope, that
scope is silently skipped — only scopes whose joined walk root resolves to a
real directory contribute candidates.

#### No directory candidates in magic mode

Magic mode is purely a filename search: it **never** surfaces directory
candidates, at any prefix length (`@<TAB>` lists prompt filenames only).
Directory drilling is a Word-mode (non-`@`) behavior — type a bare path like
`prompts/` to navigate directories. This keeps the `@` surface clutter-free.

#### Magic-path priority

Magic resolution uses the full local-tier → user-tier order documented under
[Scopes](#scopes).

The user tier is **last**. The basename dedup keeps the closest
occurrence, so a repo-local `plan.md` owns the `@plan.md` candidate's rank
over a `~/.claudine/prompts/plan.md` of the same basename. Filenames that
exist **only** in a lower-priority scope (e.g. a global-only prompt) still
surface — the union across scopes is offered, just deduped by basename.

**Runtime closest-resolution.** The committed magic value is resolved at
launch by registering these same directories as magic search roots,
closest-first; `biscuit_file::FileReference` returns the first existing
candidate, so the nearest prompt wins. This mirrors the completion scope
set, so anything the engine offers under `@` is resolvable at launch.

### Repository `&` and `^` resolution

Repository-root partials (`&...`) enumerate exactly the repository root.
Repository-scoped partials (`^...`) enumerate the current package root, then
the package-area root, then the repository root. Both preserve their sigil in
the emitted value and apply the same repository-containment rules as execution.
Unlike `@`, neither form consults convention roots or the user's home directory.

### Committed directory

A partial ending in `/` (or preceded by any path segment) is a committed
directory — the user has narrowed to a specific subtree. The walker
stays inside that subtree and enumerates everything the mode contract
accepts.

The subtree is looked up where composition looks for the committed
token: under the launch directory first, then under the repository
root. From a nested package, `prompts/<TAB>` therefore offers the
package's own `prompts/` files ahead of the repository's, and a name both
hold is offered once, for the file composition would open.

```text
claudine compose prompts/<TAB>
→ prompts/plain.md
→ prompts/plan.md
→ prompts/sequence.md
```

**Why.** Committed directories are intentional scope narrowing. Walking
outside them would surprise the user by mixing files from scopes they
did not ask for.

### Per-mode contracts

#### `compose`

- **Scope extras:** none.
- **Frontmatter gate:** extension is `.md` / `.markdown`
  (case-insensitive); the file must be readable, valid UTF-8, and at
  most `MAX_FRONTMATTER_BYTES` (1 MiB). No `prompt` or `sequence`
  key required.
- **Files with a `prompt` key are excluded** so the composition pipeline
  does not accidentally run them as an inline-compose.
- **Oversized, unreadable, and non-UTF-8 files are rejected** —
  identical to the contract enforced by `inline-compose` and
  `sequence`. This is a uniform read/size gate across all three
  modes.

**Why exclude `prompt`-bearing files.** `compose` runs the body as-is,
but a file whose frontmatter has `prompt` is an inline-compose source
document — running it through `compose` would emit the unrendered body
instead of the generated content. Dropping them from completion steers
the user to `inline-compose` for those files.

**Why uniform size/read rejection.** Earlier behavior accepted
oversized or unreadable files for `compose` (on the theory that the
extension gate had already passed) but rejected them for
`inline-compose` and `sequence`. That asymmetry surfaced expensive or
noisy candidates that the runtime would never accept. A single
uniform contract — every size or read failure is a rejection —
prevents `<TAB>` from suggesting files that the composition runtime
itself would refuse.

#### `inline-compose`

- **Scope extras:** `<repo>/docs/`; agent-skill peer directories
  with `follow_links = false`:
  `.claude/skills/`, `.codex/skills/`, `.gemini/skills/`,
  `.opencode/skills/`, `.goose/skills/`, `.qwen/skills/`,
  `.kimi/skills/`. The same seven peers are enumerated in
  `cli/src/completion/scopes.rs::SKILL_PEER_DIRS` — that constant is
  the source of truth; if it changes, this list and the spec must
  change with it.
- **Frontmatter gate:** the file must have a non-empty string `prompt`
  key.

**Why the extras.** Inline-compose sources often live under `docs/` as
spec drafts or design documents, and agent-skill files are prime inputs
for inline generation. Skipping symlinks in agent-skill scopes avoids
duplicates from Claudine's own cross-provider linker.

#### `sequence`

- **Scope extras:** same as `inline-compose` (`docs/` + agent-skill
  peers, `follow_links = false`).
- **Frontmatter gate:** the file must have a `sequence` key (markdown
  candidate) or a top-level `sequence` key (raw `.yaml` / `.yml`
  candidate). Presence-only — the validator does not resolve external
  references; see the "Why presence-only" note below.

**Why presence-only validation for sequence frontmatter.** The
completion validator accepts a `sequence:` markdown candidate so
long as the `sequence` key is present in frontmatter — it does
**not** resolve external `sequence` references (`sequence:
steps.yaml`) at completion time. The runtime composition pipeline
is the authority on whether a given sequence file actually runs.
Resolving externals in the validator would have to re-implement
the runtime resolver, double the per-candidate cost in the
frontmatter parse path, and still not catch every runtime failure
mode. Completion is content to surface the candidate and let
runtime fail loudly if the external is missing.

### `.gitignore` honored

The walker uses `ignore::WalkBuilder` (same crate `ripgrep` builds on),
which honors `.gitignore` / `.git/info/exclude` / global git ignore
rules at every depth. Ignored markdown never surfaces.

**Why.** `.gitignore` is the project's own declaration of "this file
is noise." Overriding it in completion would second-guess the
project's own author.

### `_`-prefixed files and directories are elided

Filenames and directories that begin with an underscore (`_completed/`,
`_draft.md`) are dropped from completion even if `.gitignore` does not
cover them.

**Why.** The `_` prefix is the repo convention for archived/in-progress
artifacts; listing them in completion
would cause the user to open stale documents more often than fresh
ones.

### Symlinks

Generic scopes follow symlinks (`follow_links = true`). Agent-skill
peer scopes do not.

**Why the split.** Claudine's linker symlinks a shared skill body into
every provider's skill directory (`.claude/skills/`, `.codex/skills/`,
etc.). Following those symlinks would make the same file appear 7×
under 7 different paths. Suppressing symlink follow in the agent-skill
scopes keeps each skill single-entry.

### Candidate budget

The walker stops at `MAX_CANDIDATES = 500` entries per invocation.

**Why.** Beyond ~500 candidates no shell UI is usable anyway. Stopping
early caps the wall-clock cost of pathological inputs (a user typing
`<TAB>` in a repo with 10 000 markdown files).

## Setter values

Inside a composition subcommand, a token of shape `name=value` is a
frontmatter setter override. The completer triggers on the setter value
when the value begins with `@` (or a quote followed by `@`). Any other
leading character returns zero candidates.

### Trigger shape

```text
claudine compose file.md spec=@d<TAB>
→ spec='docs/plan.md'
→ spec='docs/spec.md'
```

The completer walks `docs/`, `features/`, `fixes/`, and `reviews/`
**under the invoking `cwd`** — the launch area, i.e. the directory the
user was in when they pressed `<TAB>`.

**Why only four subdirs.** These are the directories a composition
frontmatter setter realistically points at: documentation, planning
artefacts, fix drafts, review outputs. Offering the entire repo would
drown the candidate list.

**Why anchored on the `cwd`, not the repo root.** A frontmatter file
reference resolves at runtime against the **launch area** (captured as
`launch_cwd` and threaded into the read-side resolver as
`file_ref_fallback_dir`). The completion process is never `chdir`'d, so
its `cwd` *is* that launch area. Anchoring here keeps every offered path
byte-identical to what the runtime resolver accepts; a repo-root-relative
candidate would resolve to a non-existent `<launch_cwd>/<repo-relative>`
path at launch.

### Markdown-extension gate

Only files with a `.md` or `.markdown` extension (case-insensitive)
are surfaced as setter-value candidates. The case-insensitive gate
accepts both `docs/PLAN.MD` and `docs/README.MARKDOWN`. Files with
any other extension — `.txt`, `.yaml`, `.yml`, `.json`, etc. — are
rejected, as are extensionless files, regardless of basename match.

```text
# Given:
#   docs/spec.md       ← surfaced
#   docs/spec.txt      ← rejected
#   docs/notes.yaml    ← rejected
#   docs/extless       ← rejected
#   docs/PLAN.MD       ← surfaced (uppercase ok)

claudine compose file.md spec=@<TAB>
→ spec='docs/PLAN.MD'
→ spec='docs/spec.md'
```

**Why Markdown only.** The setter value is contractually a
Markdown-document reference — composition frontmatter overrides treat
the resolved path as a Markdown source for body inlining. Surfacing
non-Markdown files would suggest documents the runtime cannot use,
which makes the candidate list misleading. Restricting the gate to
the same extension list that the composition file slot already uses
keeps the two surfaces consistent.

### Quote normalisation

A leading `"` or `'` on the typed value is stripped for classification.
The emitted candidate always wraps the resolved value in single quotes.

```text
claudine compose file.md spec="@d<TAB>
→ spec='docs/plan.md'
```

**Why normalise to single quotes.** The shell word-splits on double
quotes but preserves single quotes literally, so a single-quoted
candidate is safe regardless of how the user started the value. That
also matches the repo convention for YAML-like setter values in
Markdown frontmatter overrides.

### Non-`@` values emit nothing

A setter whose value does not start with `@` is treated as a literal
and produces zero candidates.

**Why.** Setter values are often small strings (booleans, numbers,
short identifiers) that completion cannot meaningfully suggest. Leaving
that slot to the shell's default lets the user type freely without
spurious popups.

## Schema-aware setter completion

When the cursor sits on a setter slot of `claudine compose`,
`claudine inline-compose`, or `claudine sequence` AND a positional
prompt-file argument is already committed, the completer consults the
prompt's `$schema` declaration via Darkmatter before falling back to the
shell default. Implementation lives in
[`completion/schema_completion/mod.rs`](../../../cli/src/completion/schema_completion/mod.rs).

### Which prompt supplies the schema

The committed prompt argument is located exactly as `claudine compose`
locates it: through the shared file-reference grammar and the same
request context (launch directory, repository, package area, package,
home, and Claudine's prompt roots). Every form composition accepts works,
including the token the positional completer just emitted:

```text
claudine compose @pro<TAB>                 → @prompt.md
claudine compose @prompt.md zebra=<TAB>    → zebra='red'  zebra='blue'
claudine compose &prompt.md z<TAB>         → zebra=
claudine compose ~/prompt.md zebra=<TAB>   → zebra='red'  zebra='blue'
```

Bare, `./`, absolute, `&`, `^`, `@`, and `~/` arguments all follow their
composition meaning. In particular `./prompt.md` names only the file in
the launch directory: from a nested package with no `prompt.md` of its
own, it offers nothing, even when the repository root has one. A prompt
argument that composition would reject yields no schema candidates.

A `$schema: <file>` reference inside the prompt is read the same way, in
the prompt document's context, so the authored property order (below)
survives `$schema: '&schemas/order.yaml'` as well as
`$schema: ./order.yaml`.

A prompt in another repository gets the context composition gives it. Its
own repository anchors `&`, `^`, and a bare path's root lookup, while `@`
keeps searching the tree you launched from. Launched from `~/work/app`:

```text
claudine compose ~/work/lib/prompts/p.md zebra=<TAB>
  $schema: '&schemas/order.yaml'   → ~/work/lib/schemas/order.yaml
  $schema: '@order.yaml'           → ~/work/app/order.yaml (launch tree first)
```

### Property names (before `=`)

Required properties are emitted first in declaration order, then
optional properties in declaration order. Names already present in the
current command line are filtered out so the user is never offered to
re-set the same key. Each candidate carries a trailing `=` so accepting
it leaves the cursor positioned to start typing the value.

```text
claudine compose @plan.md <TAB>
→ topic=         # required (declared first)
→ tier=          # required
→ draft=         # optional
→ cover=         # optional
```

A partial before `=` is matched with the same case-insensitive fuzzy
subsequence rule the rest of the engine uses, so `des<TAB>` completes
to `description=`.

### Property values (after `=`)

`property=<TAB>` consults Darkmatter's completion metadata for the
property and dispatches by `CompletionKind`:

- **`enum` → enum members** as `property='value'`. Prefix-insensitive
  match when a value partial is typed; all members surface when the
  partial is empty.
- **`file(match(…))` → the files the globs admit.** A property with
  several `match(...)` groups — for example a reused file type
  `doc: "file(match('*.md'))"` used as `doc(match('guide*'))` — offers
  only files **every** group admits (`guide-intro.md`, not `notes.md` or
  `guide.txt`); each group's `!` exclusions apply to its own positives
  only, and groups that admit nothing in common offer nothing. Each
  pattern is a glob reference, so its prefix picks where it searches,
  exactly as a single file reference does:

  | Pattern | Searched, in order |
  |---------|--------------------|
  | `**/*spec*.md` (bare) | the launch directory, then the repository root |
  | `./**/*spec*.md` | the launch directory only |
  | `&**/*spec*.md` | the repository root |
  | `^**/*spec*.md` | the package, the package area, then the repository root |
  | `~/notes/*.md`, `@prompts/*.md`, `/abs/*.md` | home, the `@` roots, the path as written |

  A file is offered once, from the first of those folders that contains
  it, and only when `match()` validation would accept it there, so a
  `!fixes/**` exclusion judged from the package is not undone by the
  repository-root pass. The walk shares the scope walker's exclusion
  rules — hidden files and directories, `.gitignore`, plus the
  `_`-prefix and curated skip-list (`target`, `node_modules`, …) — so
  archived `_completed/` artefacts never surface. These rules only
  shape the suggestions: validation still accepts a hidden, ignored, or
  `_`-prefixed file you type. The walk also skips every folder the
  patterns cannot reach, which changes no suggestion: `DOCS/*.md`
  launched from your home folder, outside any repository, reads `DOCS/`
  alone rather than the whole home folder, while `**/*.md` still searches
  all of it. A file symlink that a bare, `./`, or `../`
  pattern matches and whose target leaves the file tree is left out
  silently; completion reports no warning for it.

  Candidates keep the search order (nearest folder first, then
  shallowest, then by path component); they are not re-sorted
  alphabetically. Each is spelled so that it resolves back to the same
  file from where you are: a file under the launch directory keeps its
  plain relative path (`fixes/…/spec.md`, never `./fixes/…/spec.md`),
  and any other file takes the first of `../x.md` or `../sibling/x.md`,
  `&path`, `~/path`, or the absolute path that does. A `{{VAR}}`
  spelling is never offered, because a placeholder reads oddly in a
  shell argument. The typed value partial is a
  case-insensitive substring (`*partial*`) over that spelling, so a
  directory fragment like `spec=features/real` narrows candidates that
  share a basename. An empty `match(...)` list falls back to the
  default markdown glob under the launch directory (see the ENTER-path
  note below).
- **`url`, `email`, `date`, `datetime`, `time` (hint-only)** emit no
  candidates. The `__complete` stdout protocol does not carry a
  description channel today, so the hint string from
  `property_value_hint` is reserved for future protocols that support
  descriptions.

```text
claudine compose @plan.md tier=<TAB>
→ tier='small'
→ tier='medium'
→ tier='large'

claudine compose @plan.md cover=<TAB>          # schema: file(match('*.png'))
→ cover='assets/cover.png'
→ cover='assets/dark/cover.png'

# launched from packages/web, schema: file(match(^**/*spec*.md))
claudine compose @plan.md spec=<TAB>
→ spec='fixes/login/spec.md'                 # under the launch directory
→ spec='&fixes/logout/spec.md'              # the repository root's, two levels up
```

### Root-level unions

A `$schema:` declared as a YAML sequence is a **root union** (the
frontmatter is valid if it satisfies any one arm). Property-name and
property-value completion merge the inline arms rather than declining:

- **Names** — the union of every arm's completable property names,
  deduplicated in first-seen (arm) order. A `spec`-or-`design` union
  offers both `spec=` and `design=`.
- **Values** — for a property that appears in more than one arm, when
  every contributing arm is a `file`, each arm is judged on its own and
  the candidate set is the union of the arms' matches (a file two arms
  admit is offered once). One arm's `!` exclusions never hide another
  arm's files. Otherwise the first completable arm wins. Unresolved
  file-reference arms are skipped.

There is no authored property-order hint for a root union, so names come
out in arm declaration order.

### Template schemas

A schema can be a **template**: a `{{ … }}` slot fills part of a
definition when the prompt is composed. A slot inside a constraint is a
*template constraint* (`enum({{ load_data("./os.yaml", "string[]") }})`);
a slot standing for a whole type is a *template type*
(`'{{ load_data("./status.yaml", "{ type: string }").type }}'`).
Completion treats name and value requests differently:

| You press Tab on | What completion does |
|------------------|----------------------|
| a setter name (`stat<TAB>`) | Lists names from the template as written. No slot runs. |
| the value of a property with no slot (`kind=<TAB>`) | Completes from the written declaration. No slot runs. |
| the value of a property holding a slot (`os=<TAB>`, `status=<TAB>`) | Resolves the template, then completes from the resolved type. |

```text
claudine compose doc.md stat<TAB>     → status=
claudine compose doc.md status=<TAB>  → status='draft'  status='published'
claudine compose doc.md kind=<TAB>    → kind='a'  kind='b'    # kind: enum(a, b)
```

Resolving a template reads files, so completion uses only the read
permissions that never need a question: the files your Darkmatter
`permissions.file-read` configuration pre-approves (by default, files with a
common data or text extension beside the schema or anywhere in its
repository), and URLs your configured `network: allow` permits. See
[Darkmatter permissions](../../../../darkmatter/docs/topics/permissions.md).

A Tab never asks and never prints. When a read is not pre-approved (a file
`file-read` does not match or a `!` entry excludes, a URL without network
consent), or the template fails to resolve, the property gets no schema
candidates and the shell's own completion takes over.
`claudine compose` itself still asks for approval when you run it.

The template resolves as a whole. If any slot in it cannot resolve, every
property that holds a slot offers nothing, while properties with no slot
keep completing from their declarations.

```mermaid
flowchart TD
    T["property=&lt;TAB&gt;"] --> S{"does the property hold a slot?"}
    S -->|no| D["complete from the written declaration"]
    S -->|yes| R["resolve the template with pre-approved reads only"]
    R -->|resolved| V["complete from the resolved type"]
    R -->|"read not pre-approved, or failed"| F["no schema candidates: the shell falls back"]
```

Names are ordered without resolving anything. A template type's place in
the required-first order comes from its written suffix:
`'{{ … }}(required)'` sorts with the required properties, a bare
`'{{ … }}'` with the optional ones.

### When the schema is unavailable

If `$schema` cannot be loaded (missing file, unparseable schema, raw
JSON Schema without typed metadata) the schema completer returns no
candidates and the slot falls through to the existing `@`-gated setter
completer described above. The exception is a line with a provider switch
after the file: ownership then needs the schema's parameter names, and an
unreadable schema offers nothing (see
[Provider arguments after the composition file](#provider-arguments-after-the-composition-file)). Completion is strictly side-effect free: no
shell directives are executed, no provider sessions are launched, no
on-disk caches are written.

**Why best-effort.** Completion has a sub-100 ms wall-clock budget; a
malformed schema or a transient filesystem failure must not break
`<TAB>` for the entire command. Returning nothing keeps the shell's
own completion alive in those edge cases.

## Provider arguments after the composition file

A composition command can carry arguments for the agent after its file
(`claudine compose plan.md --codex -c model_reasoning_effort=low`). Which
words are Claudine's setters and positionals and which belong to the
agent is decided by type-aware ownership (see
[Type-aware ownership](../argv-normalization.md#type-aware-ownership)).
Completion asks the same code the same question, with the word under the
cursor as the last argument, so it never offers a setter for a word the
agent would receive.

What you can expect, with a `plan.md` whose `$schema` declares `phase`
(a number) and `mode` (`enum(fast, slow)`):

| You type | Offered | Why |
| --- | --- | --- |
| `compose plan.md --codex -c low ph<TAB>` | `phase=` | `-c` took `low`; `ph` is Claudine's |
| `compose plan.md --codex -c low mode=<TAB>` | `mode='fast'`, `mode='slow'` | the setter value completes as usual |
| `compose plan.md --codex -c <TAB>` | nothing | the word is `-c`'s value: it belongs to Codex |
| `compose plan.md --codex -c ph<TAB>` | nothing | an unfinished value of `-c`, not a setter name |
| `compose plan.md --codex -c phase=2 ph<TAB>` | nothing | `phase=2` is a declared parameter, so `-c` has no value and the command would fail |
| `compose plan.md -c low ph<TAB>` | nothing | no agent named: Claude's `-c` takes nothing and Codex's takes a value, so `low` is ambiguous |
| `compose plan.md --codex -c low --mod<TAB>` | `--model` | the words before the flag read cleanly |
| `compose plan.md --codex -c phase=2 --mod<TAB>` | nothing | `-c` still has no value; a new flag cannot repair it |
| `compose plan.md -c low --mod<TAB>` | nothing | `low` is ambiguous, whatever the cursor shape |
| `compose plan.md --codex -c low --exclude co<TAB>` | `codex` | a Claudine option's value; the words before the option read cleanly |
| `compose plan.md --codex -c phase=2 --exclude co<TAB>` | nothing | `-c` still has no value; an option's value cannot repair it |
| `compose plan.md -c low --on-rate-limit <TAB>` | nothing | `low` is ambiguous |
| `compose plan.md -c low --codex --on-rate-limit <TAB>` | `pause`, `abort`, `continue` | the later `--codex` names the agent, so `low` is `-c`'s value |
| `compose plan.md -- ph<TAB>` | nothing | everything after `--` is forwarded to the agent untouched |

The rules:

- **Same candidates as execution.** The provider named on the command line
  (`--codex`, `--provider codex`), else the file's literal `agent`, else
  every provider. A caller setter such as `agent=codex` does not narrow
  them. Add `agent: codex` to the file, or name the provider, and
  `compose plan.md -c low ph<TAB>` offers `phase=` again.
- **A word an open switch takes is the agent's.** Nothing is offered for
  it, empty or partial. Once the switch's value is complete, the next word
  is Claudine's again.
- **A line execution would reject offers nothing.** An ambiguous word, a
  missing value the provider requires, a `$schema` that cannot be read
  when a provider switch makes it matter, or an `argv=` setter. Completion
  never prompts (an interactive run asks which agent the arguments are for;
  completion does not) and never reports an error. This holds for every
  cursor shape: a setter, a bare word, a flag, or a Claudine option's value
  (`--provider`, `--exclude`, `--on-rate-limit`, `--debug`, and every other
  value-taking option or alias).
- **A flag is judged by the words before it.** A partial flag such as
  `--mod` may become a Claudine option, so it is not itself read as a
  forwarded switch; the words before it must read cleanly for any flag to
  be offered.
- **Nothing after an authored `--`.** No setter, file, or flag candidates,
  and no clap fallback either, for composition and wrapper commands alike.
- **No provider switch, no file read.** Without a forwarded switch every
  word after the file is Claudine's, so `compose new.md spec=@<TAB>` keeps
  working for a file that does not exist yet.
- **Claudine options keep their own slots.** A Claudine option's value
  (`--model <TAB>`, `--step-timeout <TAB>`) goes to clap's completion,
  never to the setter or file completers, once the words before the option
  read cleanly. The option and its unfinished value are left out of that
  check, so `--on-rate-limit a<TAB>` still offers `abort`. Which options
  take a value comes from the same clap definitions the argument partition
  reads, so the two cannot disagree.
- **Provider switches are not completed.** `--codex -c` is never offered
  as a candidate; the flag completer offers Claudine's own options and the
  `--<provider>` selection switches.

```mermaid
flowchart TD
    A["word under the cursor"] --> B{"after an authored --?"}
    B -->|yes| N["offer nothing"]
    B -->|no| C{"after the composition file?"}
    C -->|no| S["slot completer (file, setter, flag)"]
    C -->|yes| D{"a flag, or a Claudine option's value?"}
    D -->|"yes: judge only the words before it"| E
    D -->|"no: judge the word as well"| E{"any provider switch after the file?"}
    E -->|no| F["ownership without reading the file"]
    E -->|yes| G["read the file's agent and literal $schema"]
    G -->|unreadable| N
    G --> F
    F -->|error: ambiguous, missing value, ...| N
    F -->|the agent's word| N
    F -->|Claudine's word| S
```

Ownership needs the composition file and its literal `$schema` only;
it runs no templates, shell, lifecycle actions, or provider, and writes
nothing.

## ENTER-path autocomplete

Runtime operation-file recovery distinguishes three outcomes for
`claudine compose <file>`, `claudine inline-compose <file>`, and
`claudine sequence <file>`:

1. **Omitted positional** — argument parsing rejects the command before
   operation-file recovery runs.
2. **Unresolved bare discovery name** — a single-component implicit name
   such as `access` or `access.md` is eligible for the interactive picker.
   A name containing `*`, `?`, or `[` (such as `*.md`) is not: it is
   reported as an explicit miss, because a file reference reads those
   characters literally.
3. **Unresolved explicit reference** — a typed path or reference such as
   `./docs/access.md`, `~/access.md`, or `@access.md` reports the existing
   `parameters/malformed-path`, `parameters/missing-file`, `system/file/not-readable` typed no-match diagnostic without
   opening a picker. Repository-local basename suggestions, when present,
   are advisory and do not select or retry another file. Their repository walk
   examines at most 20,000 entries: unreadable entries and other per-entry
   errors consume that budget but are skipped, so later matches and matches
   already found within the bound remain available. An unusable repository root
   still produces no suggestions.

Each of these errors ends with the `failure: <class>` row Darkmatter renders for
a failed file reference, so a script can tell why the argument did not resolve
without parsing the message. An explicit miss is `failure: no-match`, and a
reference that cannot be used as written (a `../` that leaves the repository)
is `failure: invalid-reference`. A bare name whose picker cannot open, finds
nothing, finds too much, or is cancelled is also `failure: no-match`, because
the picker runs only after the name matched no file. The classes are listed in
[File Reference Failures](../../../../darkmatter/docs/errors/file-reference-failures.md).

An explicit miss whose reference contains `*`, `?`, or `[`
(`claudine compose --dry-run 'docs/*.md'`) also explains that a file
reference reads those characters literally and that a set of files needs a
form that accepts a glob reference, such as `::file-links`. A plain missing
name (`docs/missing.md`) and a failure other than `no-match` carry no such
hint.

Interactive file collection also applies to **missing `$schema`
properties**: when a frontmatter schema declares
a property typed `file` or `file[]`, the value can be supplied
interactively at runtime.

Both the bare-name picker and missing-property prompt use the same gates:
stdin and stderr must be TTYs, `--silent` must be off, and
`prompt_for_missing` must be true in config. If any gate is closed,
Claudine prints the non-interactive remediation block instead.

### Type-driven chooser

- A property typed `file` (or an eligible bare operation-file name) uses
  a single-select `ChooseOne` chooser.
- A property typed `file[]` uses a multi-select `ChooseMany` chooser:
  press `Space` to toggle items, then `Enter` to submit the set.

Candidates come from the schema's `match(...)` globs when present,
searched and ordered exactly as TAB completion's are (see *Property
values* above), and listed in that order;
otherwise the bare `file`/`file[]` fallback walks the invoking `cwd`
(the launch area — the runtime missing-property chooser runs *before*
the wrapper's `switch_process_cwd`, so its `cwd` is still the launch
area) for markdown files, excluding prompt directories so composition
prompts do not leak into generic file values. Both walks share the scope walker's exclusion rules —
`.gitignore`, the `_`-prefix elision, and the curated skip-list
(`target`, `node_modules`, …) — and the `match(...)` walk also skips
hidden files and directories.

### Layout

When more than one candidate exists, the chooser renders a two-pane
layout:

- **Wide terminals** (`width >= height`) — candidate list on the left,
  live detail pane on the right.
- **Tall terminals** (`width < height`) — detail pane above the
  candidate list.

Each candidate in the list is labeled by its **cwd/repo-relative path**
(with extension), not the bare file stem — `match(...)` candidates
routinely share a basename (every `**/*spec*.md` hit is `spec`), so the
path is the only thing that distinguishes them.

The chooser runs in an **inline viewport** sized to its content (one row
per option, floored so the detail pane stays readable and capped so a
large candidate set scrolls), not the full alternate screen.

The detail pane shows the file badge, name, description (or
"no description"), the `$schema` value rendered as YAML, and an OSC8
path link.

### Single-match shortcut

When only one candidate resolves, Claudine shows a lightweight
`Use this file? (Y/n)` prose dialog instead of the full chooser.
Press `Y` or `Enter` to accept; `n` or `Esc` to cancel.

### Cancellation

Pressing `Esc` in the chooser or dialog cancels interactive collection
and bubbles back as the original `MissingProperties` error, so the CLI
still surfaces the non-TTY remediation block.

## Other commands

Every non-composition subcommand — `skills`, `commands`, `hooks`,
`mcp`, `logs`, wrappers, everything — falls through to the shell's
default completion. The engine emits zero candidates so each shell
renders whatever its native completion produces (file names on
bash/zsh/fish).

Option values on `--append-system-prompt` / `--replace-system-prompt`
are **not** covered by the new engine. They resolve to the shell's
native file completion.

**Why.** The spec intentionally scopes the curated completion surface
to composition commands. Extending it to every wrapper flag would grow
the maintenance cost without a proportional discovery win — wrappers
already document their flag sets, and a curated candidate list here
would frequently mismatch what the user actually wants to type.

## Performance optimization

The engine targets **≤100 ms wall-clock** from `__complete` entry to
last byte of stdout. The default path does not use an on-disk cache;
every press is a fresh scan.

### Lazy scope resolution

Scopes are discovered in priority order. `sniff::detect_repo_structure`
runs exactly once per `__complete` invocation and its result is
threaded through `ScopeContext`, so repeated scope queries do not
re-shell to `cargo metadata`.

### Extension gate first

Every file is checked by extension (`.md` / `.markdown` /
`.yaml` / `.yml`) before any frontmatter parse. The bulk of files the
walker sees never get opened.

### 1 MiB frontmatter cap

Files larger than `MAX_FRONTMATTER_BYTES = 1 MiB` skip frontmatter
parsing. This protects against pathological inputs (a 50 MB generated
document under `docs/`) without penalising legitimate markdown sources.

### Uniform size/read rejection across modes

Oversized, unreadable, and non-UTF-8 Markdown files are rejected
uniformly across `compose`, `inline-compose`, and `sequence`. No mode
is permissive on read failures. This avoids a class of silent bugs
where `compose` would surface candidates that the runtime later
refused to parse, and keeps the per-`<TAB>` cost bounded — a 50 MB
generated Markdown document never blocks the walker on size, never
gets parsed for frontmatter, and never appears in the candidate list.

### Candidate budget

`MAX_CANDIDATES = 500` bounds the walker's work regardless of repo
size.

### Profiling

Set `RUST_LOG=claudine::completion=trace` to capture per-phase timing
spans. The engine emits `tracing::trace_span!` markers at the
top-level dispatch (`completion::run`), each slot-specific arm
(`completion::root_menu`, `completion::composition`,
`completion::setter_value`), and every walker invocation
(`completion::walk_scope`). Spans are emitted on the existing CLI
`tracing-subscriber` so wiring is automatic — no separate logger to
configure. Optionally set `CLAUDINE_COMPLETION_PROFILE=1` to flag the
run as a profiling capture; the variable is reserved for future
file-based sinks (shells swallow stderr on completion and stdout is
reserved for candidates).

For end-to-end latency, the harness at
[`claudine/cli/tests/l1/completion_perf.rs`](../../../cli/tests/l1/completion_perf.rs)
spawns a fresh `claudine` process per iteration against a fixture
that mirrors the rusty-biscuit scale (~48 packages, ~2000 markdown
files). Run it explicitly:

```sh
# in claudine/; --no-capture also runs the cases one at a time
just test-cli completion_perf:: --release --run-ignored only --no-capture
```

The harness records p50/p95/p99 across `compose`, `compose pla`, and
`inline-compose` partials and asserts `p95 ≤ 100 ms`. A `p95` between
100 ms and 150 ms emits a warning; above 150 ms the harness fails so
CI forces the team to implement the fallback cache from §8.3 of the
tech design.

### No cache today

The engine does not persist candidates between invocations. As of the
2026-04-24 perf harness run on the reference monorepo fixture, the
default no-cache path measures `p95 ≤ 19 ms` across all three
scenarios — well inside the 100 ms target. A stale-while-revalidate
cache is reserved for future activation if profiling ever shows a
`p95 > 150 ms` on representative hardware.

## PowerShell

PowerShell 7 and Windows PowerShell 5.1 get the same engine as bash, zsh,
and fish. Add one line to `$PROFILE`:

```powershell
claudine completions powershell | Out-String | Invoke-Expression
```

The script registers a native argument completer for `claudine` (and
`claudine.exe`). On each `<TAB>` it rebuilds argv from the command line up
to the cursor and calls `claudine __complete`, so every rule on this page
applies:

```text
PS> claudine compose slow<TAB>
PS> claudine compose prompts/slow.md
```

When the engine returns nothing, PowerShell falls back to its own path
completion.

### Shortcut functions

A function that wraps a subcommand can complete as if you typed the full
command. Register it after loading the script, giving the words the
function supplies as `-Prefix`:

```powershell
function compose { claudine compose @args }
function inline-compose { claudine inline-compose @args }
Register-ClaudineShortcutCompletion -Name compose -Prefix compose
Register-ClaudineShortcutCompletion -Name inline-compose -Prefix inline-compose
```

`compose slow<TAB>` then completes to `prompts/slow.md`.

### Known limitation

Windows PowerShell 5.1 does not call a native completer when the word
under the cursor is exactly `-` or `--`, so `claudine compose --<TAB>`
lists nothing there. Type one more character (`--c<TAB>`) or use
PowerShell 7, which has no such gap.

## Elvish

The Elvish script is a module. Write it into Elvish's library directory
and load it from `rc.elv`:

```sh
# macOS / Linux
claudine completions elvish > ~/.config/elvish/lib/claudine-completion.elv
# Windows
claudine completions elvish > $E:APPDATA/elvish/lib/claudine-completion.elv
```

```elvish
# rc.elv
use claudine-completion
```

`claudine compose slow<TAB>` then completes to `prompts/slow.md`. When the
engine has no candidates, the completer falls back to Elvish's filename
completion.

### Shortcut functions

A function that wraps a subcommand completes as if you typed the full
command once it is registered with the words it supplies:

```elvish
fn compose {|@a| claudine compose $@a }
claudine-completion:shortcut compose compose
```

### Effect on Elvish's matcher

Elvish filters each argument candidate through `edit:completion:matcher`,
which by default keeps only candidates that start with the typed word. That
would discard the engine's fuzzy matches, so the module wraps the
`argument` matcher. When the Claudine engine has just answered a `<TAB>`,
every candidate it returned is shown. Every other completion, including
other commands' arguments, goes through the matcher that was installed
before the module loaded (`edit:match-prefix` when none was). If you
replace the `argument` matcher in `rc.elv`, do it before
`use claudine-completion` so the module wraps yours.

## Upgrading from the old bootstrap

Earlier releases installed a one-line bootstrap for PowerShell and Elvish:

```text
& { $env:COMPLETE="powershell"; claudine } | Out-String | Invoke-Expression
eval (E:COMPLETE=elvish claudine | slurp)
```

Those lines still work, but they reach only clap's subcommand and flag
names, with no Markdown, setter, or provider-aware completion. Replace them
with the installation shown above.

## Examples

### Root menu from cold

```text
$ claudine <TAB>
compose        inline-compose  sequence
claude         codex           gemini          goose
kimi           opencode        qwen            kilo
pi             antigravity
skills         commands        agents          mcp
hooks          actions
sync           uninstall       providers       logs
completions    config
```

### Root menu when no configs exist

Add `setup` to the end of the list above.

### Partial `com` at the root

```text
$ claudine com<TAB>
compose        commands        completions
```

### Composition with a magic path

```text
# Filename-only: the @ is kept, the closest plan.md resolves at launch
$ claudine compose @plan<TAB>
→ @plan.md
```

### Composition with a path-shaped magic prefix

```text
# The path constrains the search and remains in the emitted token
$ claudine compose @prompts/plan<TAB>
→ @prompts/plan.md

$ claudine compose @prompts/drafts/plan<TAB>
→ @prompts/drafts/plan.md
```

### Non-magic repo `.claudine` scope

```text
# Given <repo>/.claudine/prompts/plan.md exists
$ claudine compose .claudine/prompts/plan<TAB>
→ .claudine/prompts/plan.md
```

### Non-magic package scope

```text
# Given <repo>/<pkg>/prompts/plan.md exists and cwd is inside <pkg>/
$ claudine compose plan<TAB>
→ prompts/plan.md
```

### Non-magic user-global scope

```text
# Given ~/.claudine/prompts/plan.md exists and no repo-local match
$ claudine compose plan<TAB>
→ ~/.claudine/prompts/plan.md
```

### One-character partial surfaces repo directories

```text
# Given repo layout: claudine/, biscuit-speaks/, prompts/plan.md
$ claudine compose c<TAB>
→ claudine/                  # prefix dir match (repo-wide walk)
→ prompts/plan.md            # fuzzy file match (high-profile scope)
```

### Three-character partial allows fuzzy directory matching

```text
# Given repo layout: documentation/
$ claudine compose dcm<TAB>
→ documentation/             # fuzzy dir match — d-o-c-u-m has subseq d-c-m
```

### Inline-compose pulling from `docs/`

```text
$ claudine inline-compose @spec<TAB>
→ docs/spec.md
→ docs/feature-spec.md
```

### Inline-compose bare magic is filename-only and deduped

```text
# Given:
#   <repo>/docs/plan.md           ← has `prompt:` frontmatter
#   ~/.claudine/prompts/plan.md   ← has `prompt:` frontmatter

$ claudine inline-compose @plan<TAB>
→ @plan.md     # one entry; repo-local owns the rank, resolves closest at launch
```

### Sequence against an external YAML

```text
$ claudine sequence @re<TAB>
→ prompts/release.md        # has `sequence: steps.yaml`
```

### Setter override with a quote

```text
$ claudine compose file.md spec="@p<TAB>
→ spec='docs/plan.md'
→ spec='features/plan.md'
```

### Setter override only surfaces Markdown

```text
# Given:
#   docs/spec.md       ← surfaced
#   docs/spec.txt      ← rejected (non-Markdown)
#   docs/notes.yaml    ← rejected (non-Markdown)
#   docs/extless       ← rejected (no extension)

$ claudine compose file.md spec=@<TAB>
→ spec='docs/spec.md'
```

### Wrapper passthrough

```text
$ claudine claude --<TAB>
# → shell native completion (filenames, clap-exported flags)

$ claudine claude -- --<TAB>
# → nothing: everything after `--` belongs to the agent
```

### Provider arguments after the file

```text
# plan.md declares `phase` in its $schema
$ claudine compose plan.md --codex -c low ph<TAB>
→ phase=

$ claudine compose plan.md --codex -c ph<TAB>
# → nothing: the word is the value of Codex's `-c`
```

## Architecture

```mermaid
flowchart TD
    A["<TAB>"] --> B["Generated shell script"]
    B --> C["claudine __complete --current N -- argv..."]
    C --> D["engine::classify_completion_target"]
    D -->|Root| E["root_menu::render"]
    D -->|CompositionPositional| F["composition::run"]
    D -->|SetterValue / SetterName / Other| O{"engine/ownership.rs: Claudine's word?"}
    D -->|CompositionProviderFlag| P{"engine/ownership.rs: words before the flag read cleanly?"}
    P -->|no| H2
    P -->|yes| H3["--provider switches + clap flags"]
    H3 --> M
    O -->|no| H2["emit nothing"]
    O -->|yes, SetterValue| G["setter_value::run"]
    O -->|yes, Other| H["clap fallback or nothing → shell fallback"]
    D -->|Declined: after --| H2
    F --> I["scopes::resolve_compose_scopes"]
    G --> I
    I --> J["walker::walk (.gitignore-aware)"]
    J --> K["frontmatter gate (mode-specific)"]
    K --> L["fuzzy matcher"]
    L --> M["stdout: one candidate per line"]
    E --> M
```

| Module | Role |
|---|---|
| [`engine/mod.rs`](../../../cli/src/completion/engine/mod.rs) | Entry point; classifies the cursor slot and dispatches. |
| [`engine/ownership.rs`](../../../cli/src/completion/engine/ownership.rs) | Asks type-aware ownership whether the word after the composition file is Claudine's, and, for a flag or a Claudine option's value at the cursor, whether the words before it read cleanly. |
| [`root_menu.rs`](../../../cli/src/completion/root_menu.rs) | Curated subcommand menu + `setup` visibility. |
| [`composition/mod.rs`](../../../cli/src/completion/composition/mod.rs) | Shared compose/inline-compose/sequence pipeline. |
| [`setter_value.rs`](../../../cli/src/completion/setter_value.rs) | `@`-gated file completion inside `name=value` setters. |
| [`scopes.rs`](../../../cli/src/completion/scopes.rs) | Monorepo-aware scope resolution (one `sniff` call per run). |
| [`walker.rs`](../../../cli/src/completion/walker.rs) | Bounded, `.gitignore`-aware walker over a scope set. |
| [`frontmatter.rs`](../../../cli/src/completion/frontmatter.rs) | Mode-specific frontmatter gates (`prompt`, `sequence`). |
| [`fuzzy.rs`](../../../cli/src/completion/fuzzy.rs) | Subsequence matching with prefix-length progression. |
| [`bootstrap.rs`](../../../cli/src/completion/bootstrap.rs) | Shell scripts for bash, zsh, fish, PowerShell, and Elvish. |
| [`commands/completions.rs`](../../../cli/src/commands/completions.rs) | `claudine completions` and the hidden `__complete`. |
| [`schema_completion/mod.rs`](../../../cli/src/completion/schema_completion/mod.rs) | Schema-aware property-name and property-value completion for setter slots. |
| [`autocomplete_ui.rs`](../../../cli/src/completion/autocomplete_ui.rs) | ENTER-path chooser / confirmation dialog rendering. |
| [`default_glob.rs`](../../../cli/src/completion/default_glob.rs) | Bare `file`/`file[]` markdown candidate gatherer. |
| [`commands/schema_interactive/mod.rs`](../../../cli/src/commands/schema_interactive/mod.rs) | Interactive collection of missing `$schema` properties. |
