---
title: "Pipeline Summary: 20 Specs Completed on feat/fix-sequence"
created: "2026-12-22"
branch: feat/fix-sequence
specs-completed: 20
---

# Pipeline Summary: 20 Specifications Completed on `feat/fix-sequence`

Between **December 3 and December 19, 2026**, this branch (`feat/fix-sequence`) carried out a large, multi-stage engineering pipeline covering **20 specifications** (**6 new features** and **14 fixes**) across **335 commits**. Starting on December 8, **17 consecutive specifications** ran back-to-back through an automated, resumable implement → review → repair → summarize loop over **9.9 calendar days**, reaching production-ready status with **zero blocking human interventions**.

This report explains what changed in plain language with concrete examples—assuming you are a software developer seeing this repository for the first time—followed by complete timing, review-cycle, and quality metrics across every specification.

---

## Quick Orientation: What This Repository Contains

Before diving into the changes, here is a five-tool map of the parts of the monorepo touched by this pipeline:

| Tool | Plain-English Role |
| --- | --- |
| **Darkmatter** (`md`) | A Markdown document engine. Authors add YAML frontmatter (the `---` settings header at the top of a Markdown file), embed expressions like `{{ name }}`, pull in other files (`::file`, `::code`), validate inputs against a schema, and attach lifecycle actions (run on startup, on success, or on failure). |
| **Simplified Schema** | A compact, human-readable schema notation written inside YAML (for example, `string(required)` or `number(integer)`) that compiles to JSON Schema for validation and editor autocomplete. |
| **DMLS** (`darkmatter-lsp`) | The Language Server Protocol (LSP) backend that powers editor features—red squiggles, hover documentation, go-to-definition, and autocomplete—for Darkmatter and Claudine files. |
| **Claudine** (`claudine`) | An AI coding-agent orchestrator built on Darkmatter. It runs single Markdown prompts or multi-step YAML workflows ("sequences"), manages shell command safety approvals, and handles retries or session resumes when an AI provider fails. |
| **Tree Hugger** (`hug`) | A Tree-sitter-based static code analyzer with a local SQLite cache. It parses source files, finds symbol declarations and references across packages, and determines which code and tests a Git change can affect. |

Two smaller shared libraries also appear below: **Biscuit Terminal** (renders framed, color-aware status boxes in terminals and HTML) and **Sniff** (detects Git state, operating systems, and package layouts).

---

## Executive Snapshot

| Metric | Value |
| --- | --- |
| **Total specifications completed** | **20** (6 features, 14 fixes) |
| **Branch span (first to last commit)** | **15.9 days** (`2026-12-03 15:35 UTC` → `2026-12-19 04:43 PST`) |
| **Automated 17-spec pipeline span** | **9.9 days / 237 hours** (`2026-12-08 11:22 PST` → `2026-12-18 08:20 PST`) |
| **Commits on branch** | **335** |
| **Diff size (`main..HEAD`)** | **2,867 files changed**, **+402,875 / −34,097 lines** *(Rust & Cargo: 1,709 files, +203,335 / −25,260; Docs, skills & prompts: 575 files, +65,798 / −4,911; Schemas, templates & fixtures: 128 files, +22,617 / −1,850; Specs, plans, reviews & logs: 301 files, +105,919 / −597)* |
| **Plan phases executed** | **103** across 20 specs (average 5.2 phases/spec) |
| **Independent review passes** | **55** (median **2.0** reviews/spec; mean **2.75**; range **1–7**) |
| **Repair rounds** | **37** |
| **Total review findings resolved** | **105** (**88 high**, **9 medium**, **8 low**) |
| **Clean on first review (0 findings)** | **2 specs** (`2026-12-06-log-entries-leftovers`, `2026-12-06-blast-radius-search-loops`) |
| **Recorded review + repair + summary time** | **121 h 05 m** *(across the 19 specs with closed review timestamps; Spec #2's repair end was unlogged)* |
| **Estimated implementation time (Specs 5–20)** | **~150 h 15 m** *(back-to-back handoff windows; includes overnight/lock pauses on Specs #7 and #13)* |
| **Blocking human rulings during review** | **3 rulings on 1 spec** (Spec #3); **0** across the entire 17-spec automated pipeline |

### How the Pipeline Worked

Each specification followed the same workflow (`prompts/implement.yaml` and `prompts/fix.yaml`):

```mermaid
flowchart LR
    A["1. Plan & Implement (claude/opus)"] --> B["2. Independent Review (codex/gpt-6.1-sol)"]
    B --> C{"Production ready?"}
    C -- "No (findings listed)" --> D["3. Repair & Retest (claude/opus)"]
    D --> B
    C -- "Yes (0 blockers)" --> E["4. Write Spec Summary & Next Spec"]
```

```mermaid
flowchart TD
    T1["Wave 1: Unified Error & Event System (Specs 1, 2, 3, 8)"] --> T2["Wave 2: Safer AI-Agent Execution (Specs 4, 5, 6, 7)"]
    T2 --> T3["Wave 3: Editor Speed — DMLS (Specs 9, 10)"]
    T3 --> T4["Wave 4: Authoring, Schemas & File Paths (Specs 11–16)"]
    T4 --> T5["Wave 5: Code & Change Impact Analysis (Specs 17–20)"]
```

---

## Detailed Summary of Changes (By Theme)

Below, all 20 completed specifications are grouped into five themes. Each entry explains the problem, what changed, concrete examples, and its exact review and timing metrics.

---

### Theme 1: Clearer, Consistent Error Messages and Event Templates

Four specifications overhauled how errors and warnings are structured, authored, formatted, and tested across the entire toolchain.

#### 1. One Renderer for Author-Facing Errors (`2026-11-30-one-error-renderer`)
- **Problem:** The exact same mistake in a document looked completely different depending on which command you ran—dry runs printed compact `✗` lists, live runs drew `⤫` boxes, warnings printed single `⚠` lines, and many renderers formatted raw Rust errors instead of reading the structured diagnostic records already used for JSON output.
- **What changed:** Unified all terminal errors and warnings in Darkmatter and Claudine onto one framed status block built in Biscuit Terminal (`■` header marker and aligned `┃` sidebar, avoiding emoji alignment quirks), reading from the same structured records as JSON/YAML output and showing the exact authored source line with a caret.
- **Example:** For a typo `Hello {{ upper(name }}.` on line 4 of `e.md`, `md compose`, `claudine compose`, and `claudine compose --dry-run` now all render the exact same box:
  ```text
  ■ Error (dm.expression.parse_failure)
  ┃ interpolation of `upper(name` failed: parse error: Expected ')', found
  ┃ '<EOF>' at position 10
  ┃
  ┃ e.md:4:7
  ┃ 4 │ Hello {{ upper(name }}.
  ┃   │       ^
  ┃
  ┃ hint: review the expression and the values it references
  ```
- **Metrics:** 2 phases · 2 reviews (1 repair; 3 high findings) · 57 m 08 s recorded review/repair time (Repair 1: 41 m 04 s) · 7 packages.

#### 2. Unified Structured Log Entries (`2026-11-30-log-entries`)
- **Problem:** Error codes were opaque internal strings (like `dm.expression.undeclared_property`), terminal/HTML/JSON/editor surfaces could disagree on fields or timestamps for the same failure, and error prose was scattered across Rust source files.
- **What changed:** Introduced a single canonical `UserEvent` record shared across terminals, HTML, JSON/YAML/TOML output, editor hover, and failure handlers (`err.*`). Replaced internal codes with readable hierarchical codes (`type/subtype[/kind]`, such as `interpolate/undefined-untyped` or `agent/plan-capped/weekly`—167 active classifications backed by 153 embedded Markdown templates) and added consistent timestamps (always shown in Claudine, opt-in `--timestamps` in `md`).
- **Example:** One failure now produces matching terminal output, JSON, and error-handler fields:
  ```yaml
  # Handling the error inside a document's failure hook:
  failed:
      - when: "err.code == 'interpolate/undefined-untyped'"
        then:
            - info: "Check the spelling of {{ err.detail.name }}."
  ```
  ```text
  ■ Error: Agent Exited Unsuccessfully (agent/exited)           02:34:00 -07:00
  ┃ The agent process ended with an unsuccessful exit status.
  ```
- **Metrics:** 8 phases · 1 review (1 repair; 12 high, 2 low findings; closed with `os-failing: windows` and handed off remaining cleanup to Specs #3 and #8) · 8 packages.

#### 3. Event Templates Own Their Messages (`2026-12-05-event-templates-own-their-messages`)
- **Problem:** An audit after Spec #2 revealed that 152 of 154 shipped templates still printed prose sentences built in Rust (`detail.reason`, `detail.hint`), 150 declared huge copy-pasted union schemas (median 46 declared fields vs. 5 actually used), and code excerpts were bolted on mechanically as a single numbered line.
- **What changed:** Rewrote all **156** embedded event templates (170 classifications) and their Rust producers so Rust passes *only* typed facts (names, tokens, counts) while Markdown templates own all human wording. Added a bidirectional schema verifier, rich pure template blocks (`::block`, `::map`, `::code`), multi-line context excerpts (`context=2` with `▶` markers and no fragile line-number gutter), two new lifecycle refusal codes (`lifecycle/not-allowed/resume` and `lifecycle/not-allowed/shell`), and five automated source-guard tests accounting for all 84 located diagnostic constructors across the codebase.
- **Example (`parameters/removed`):**
  ```markdown
  <!-- Template body -->
  The `{{ err.detail.name }}` key was removed. Use the `initialize` or `start`
  lifecycle event instead.

  ::code {{ err.location }} context=2
  ```
  ```text
  ■ Error: Removed Parameter: pre_checks (parameters/removed)
  ┃ The `pre_checks` key was removed. Use the `initialize` or `start`
  ┃ lifecycle event instead.
  ┃
  ┃ doc.md:2
  ┃   ---
  ┃ ▶ pre_checks:
  ┃     - command: test
  ┃   ---
  ```
- **Metrics:** 6 phases · **5 reviews** (5 repair runs; 15 high findings) · **34 h 35 m** review/repair wall-clock (~33 h 16 m active repair) · **3 in-review human rulings** (on Review 4, closing slow-test jitter and establishing the 84-site guard boundary) · 7 packages.

#### 8. Log Entries Follow-Up Cleanup (`2026-12-06-log-entries-leftovers`)
- **Problem:** Zero production bugs remained, but native Windows tests still had unverified timing failures (the slowest case took `7.2 s`, over the 5 s per-test budget), several CLI contracts (exit codes, stdout/stderr separation, `--deny` severity preservation) lacked pinned unit/integration tests, and a terminal-component docs page linked into a stale feature folder.
- **What changed:** Zero production code changed. Added shared content-hashed test fixture staging in DMLS tests, split multi-process CLI tests so each test runs one process, verified all five native Windows suites cleanly (36,158 tests total, 0 failures; the `7.200 s` case dropped to `2.397 s`), pinned 10 public CLI contracts in tests, and rewrote the stale Biscuit Terminal docs intro.
- **Example (pinned CLI contract):** Running `md compose doc.md --deny interpolate/undefined-untyped --output json` on `Hello {{ nmae }}` exits with code `1`, writes nothing to stderr, sets `document: null`, and keeps the diagnostic's severity as `"warn"`.
- **Metrics:** 3 phases · **1 review (0 findings — clean on first pass!)** · ~4 h 20 m est. implementation · **5 m 26 s** review + summary · 5 packages (tests & docs only).

---

### Theme 2: Safer and Smarter AI-Agent Execution

Four fixes eliminated workflow-stopping bugs and security/permission footguns in Claudine's AI-agent orchestration.

#### 4. Inline Shell Template False Refusal (`2026-12-07-inline-shell-template-false-refusal`)
- **Problem:** Claudine approves shell commands up front before a multi-step workflow starts, then re-checks nested files when they run so nothing can sneak in an unapproved command mid-flight. A bug caused an *unchanged* shell command inside a nested inline step list to fail with *"nested source introduced a template after sequence approval closed."*
- **What changed:** The upfront scan only loaded a file's schema if it was the root file, typing a placeholder `{{ input }}` as `string`; when the nested file later ran, it loaded its own schema and typed the same placeholder as `file`, causing a false mismatch. Unified schema ownership lookup across discovery, dry-run, and runtime reread, and tracked schema-file changes on inline parallel groups.
- **Example:** Given `root.yaml` calling `nested.yaml`, which defines `input: file(required)` and an inline step `shell: "echo inner {{ input }}"`:
    - **Before:** Step 1 ran, then step 2 aborted with `approval_closed`.
    - **After:** Both upfront discovery and runtime reread type `{{ input }}` using `nested.yaml`'s schema; saved rules matching either `template echo inner {{ file }}` or `template echo inner {{ string }}` pass cleanly.
- **Metrics:** 3 phases · 2 reviews (1 doc-only repair; 1 low finding) · **30 m 24 s** review/repair/summary (Repair 1: ~17 m) · 2 packages.

#### 5. One Rule for Passing State from Parent to Child (`2026-12-06-one-state-passing-rule`)
- **Problem:** Passing settings from a parent document to a child document followed three conflicting rules: Markdown file inclusions let the child keep its own values and fill gaps from the parent; workflow steps let the parent overwrite the child; and lifecycle handoffs (`proxy` / `prep`) dropped all ordinary parent settings (like `agent` or `model`) unless repeated in `with:`.
- **What changed:** Consolidated every parent-to-child call in Claudine into one shared builder matching Darkmatter's rule. Precedence from highest to lowest is now:
    1. Command-line setters (`key=value`, `--set`, `--model`)
    2. Explicit call inputs (`with:`)
    3. The child document's own settings (with `null` yielding to the parent)
    4. The parent's live settings (unless marked `isolated` in the *parent's* schema)
    5. Fallbacks (`default-values`, then schema defaults)
- **Example:** A router file `router.md` setting `agent: codex`, `model: gpt-6.2-sol`, `topic: auth` and calling `proxy: "./target.md"`:
    - **Before:** `target.md` received none of those values and prompted interactively or failed.
    - **After:** `target.md` inherits all three automatically; if `target.md` explicitly declares `agent: claude`, its own choice wins unless `router.md` overrides it via `with: { agent: "{{ agent }}" }`.
- **Metrics:** 6 phases · 4 reviews (3 repairs; 7 high, 2 medium, 1 low findings) · ~10 h 10 m est. implementation · **6 h 50 m** review/repair/summary (~5 h 57 m active repair) · 3 packages.

#### 6. Resumed AI Sessions Keep Their Permissions and Settings (`2026-12-07-resume-keeps-permission-bypass`)
- **Problem:** Triggered by a real Claude run that hit HTTP `529 Overloaded` 31 minutes into a repair: when Claudine resumed an interrupted AI session, it dropped launch flags like `--dangerously-skip-permissions`, `--model`, and `--append-system-prompt-file`, causing the resumed agent to get permission-denied and exit `0` silently. In addition, `resume` had no `delay`/`backoff` options, `retry` silently treated typos like `delay: "2 mins"` as zero delay, and enclosing workflows lost the specific failure cause behind generic `agent/exited`.
- **What changed:**
    - All 10 supported AI provider profiles now declare which flags to replay on resume; unsupported resume settings fail cleanly before launch (`lifecycle/not-allowed/resume-setting`).
    - Added validated `delay` and `backoff` (`fixed` or `exponential`) to `resume`, and made both `resume` and `retry` reject malformed/zero durations with `lifecycle/invalid-value/duration` (plus instant Ctrl-C cancellation for prompt waits).
    - Classified Claude `529 Overloaded` responses as transient `system/network/error-response` (`provider_overloaded`) and attached the inner failure to enclosing workflow errors as `err.cause`.
- **Example:**
  ```yaml
  failure:
      - when: "err.type == 'system' && err.subtype == 'network' && err.detail.reason == 'provider_overloaded'"
        then:
            - resume:
                  message: "The provider was overloaded. Continue where you left off."
                  max_attempts: 3
                  delay: "2m"
                  backoff: exponential # waits 2m, then 4m, then 8m
  ```
- **Metrics:** 4 phases · 2 reviews (1 repair; 1 high, 1 low findings) · ~5 h 12 m est. implementation · **37 m 26 s** review/repair/summary (Repair 1: 23 m) · 4 packages.

#### 7. YOLO Approves No Shell Command (`2026-12-07-yolo-approves-no-shell-command`)
- **Problem:** Passing `--yolo` (or `CLAUDINE_YOLO=true`) is meant to tell the AI agent to skip confirmation prompts for its own tools—yet it also installed a bypass that silently auto-approved *every* local shell command written inside a prompt or workflow, even bypassing the security lock for mid-run discovered tasks. Meanwhile, setting `yolo: true` in a workflow file's YAML was blocked from inheriting into child prompts.
- **What changed:** Completely separated AI-provider permission bypass from Claudine's shell approval policy. Shell commands always require matching saved rules (or interactive approval while the window is open), even under `--yolo`. Removed `isolated` from `yolo` so setting `yolo: true` on a parent workflow inherits into child prompts (and any child can opt out with `yolo: false`). Added an optional `provider_bypass_requested: true` detail field on refusals explaining that YOLO covers only AI-provider tools.
- **Example:**
  ```yaml
  # Parent workflow: child inherits yolo: true unless it opts out
  kind: sequence
  yolo: true
  sequence:
      - name: implement
        prompt: ./implement.md       # inherits yolo: true
      - name: rulings
        prompt: ./rulings.md         # writes yolo: false -> stays supervised
      - name: summary
        prompt: ./summary.md
        with: { yolo: false }        # explicit override -> stays supervised
  ```
  Running `claudine sequence sequence.yaml --yolo </dev/null` on an unapproved `shell: "git --version"` now exits `1` instead of executing the command.
- **Metrics:** 4 phases · 2 reviews (1 doc-only repair; 1 low finding) · ~18 h 50 m wall-clock window *(included an overnight pause after a stale WSL lock)* · **34 m 38 s** review/repair/summary (Repair 1: 22 m) · 4 packages.

---

### Theme 3: Faster, Smarter Editor Support (Language Server)

Two back-to-back performance specifications transformed DMLS from noticeably sluggish in large repositories to responsive on every keystroke.

#### 9. Reduce Document Open, Indexing, and Editing Costs in DMLS (`2026-12-04-dmls-hot-paths`)
- **Problem:** Opening any file prepared all ~158 error message templates just to look up autocomplete names; indexing parsed every Markdown file 10–12 separate times to find HTML references; and looking up a frontmatter schema deep-cloned the schema tree on every keystroke.
- **What changed:** Made full error template preparation lazy (reading only lightweight field metadata for autocomplete), replaced 10–12 HTML scans with one `pulldown-cmark` pass (skipping HTML parsing altogether when a file has no `<`), and replaced schema cloning with a zero-copy borrowing walk.
- **Measured before vs. after (Linux release build, median of 2 sessions):**

  | Workload | Before | Spec Target | After | Improvement |
  | --- | ---: | ---: | ---: | ---: |
  | First diagnostics (tiny workspace, 14 lines)* | 700 ms | 120 ms | **65.8 ms** | **10.6× faster** |
  | Resident RAM after first open* | 232 MB | 90 MB | **71 MB** | **−69% RAM** |
  | Keystroke (tiny workspace) | 4.7 ms | 3.5 ms | **1.6 ms** | **2.9× faster** |
  | Keystroke (90 KB large document) | 140 ms | 30 ms | **18.7 ms** | **7.5× faster** |
  | Cold index of repo (7,266 Markdown files) | 153 CPU-s (19 s wall) | 8 CPU-s | **4.60 CPU-s (0.80 s wall)** | **33× less CPU / 24× wall** |
  | Completion (23 KB lifecycle document) | 27 ms | 6 ms | **3.3 ms** | **8.2× faster** |
  | Semantic tokens (23 KB lifecycle document) | 14 ms | 6 ms | **2.6 ms** | **5.4× faster** |

  *\*Part of the tiny-workspace open/RAM drop was already delivered by Spec #3's lazy catalog work before Spec #9 started.*
- **Metrics:** 6 phases · 2 reviews (1 repair; 1 high, 1 low findings) · ~4 h 48 m est. implementation · **1 h 18 m** review/repair/summary (Repair 1: ~1 h) · 5 packages.

#### 10. Do Each Piece of Editor Work Once (`2026-12-04-dmls-perf-part2`)
- **Problem:** Typing one character with 20 documents open refreshed all 20; 20 rapid keystrokes ran 20 full refreshes because the transport couldn't see queued edits or cancellations; every hover/completion rebuilt the document from scratch; saving *any* file cleared repository-wide caches; and host registration built its bundle twice before publishing first diagnostics.
- **What changed:**
    - Refreshes only the edited file and open files that actually depend on it.
    - Added a read-ahead inbox that coalesces burst keystrokes (capped at a 500 ms wait under continuous streaming) and short-circuits already-canceled requests while preserving exact message order.
    - Reuses the edit's parsed overlay and diagnostics for subsequent hover, completion, folding, symbol, and code-action requests.
    - Invalidates repository context only when package-discovery files (like `Cargo.toml` or `pnpm-workspace.yaml`) change, while tracking schema file and recursive `%` search dependencies per cache.
    - Defers hover-wording preparation to a background job so first diagnostics appear immediately, and retired the unused `diagnostics.debounce_ms` setting.
- **Verified impact (spec baseline → prototype targets, verified via deterministic work counters in automated unit tests):**

  | Scenario (20 open documents in this repo) | Baseline | Target | Verified After |
  | --- | ---: | ---: | --- |
  | Single keystroke | 187 ms (19 publishes) | < 65 ms | **1 overlay build, 1 publish** (edited doc only) |
  | Keystroke + 5 follow-up editor requests | 270 ms | < 70 ms | **0 extra overlay builds or diagnostic runs** |
  | 20 rapid edits | 0.9–1.0 s (20 publishes) | < 150 ms | **≤ 2 refresh batches** |
  | Saving an unrelated file | 370–386 ms (32 context builds) | < 20 ms | **0 context builds, 0 publishes** |

- **Metrics:** 8 phases · 2 reviews (1 repair; 2 high findings—one fixing recursive `%` schema cache invalidation and one fixing broken neighboring links in published caller skills) · ~4 h 36 m est. implementation · **1 h 52 m** review/repair/summary (Repair 1: 1 h 36 m) · 6 packages.

---

### Theme 4: Cleaner Authoring Syntax, Schemas, and File Paths

Six specifications removed sharp edges from Darkmatter and Claudine's document syntax, validation, and path handling.

#### 11. Built-In Schema Registration and Typed Error Contracts (`2026-12-05-built-in-schema-registration`)
- **Problem:** Darkmatter's built-in global variables (`fm`, `ctx`, `current`, `env`, `err`, `timing`) lived in one monolithic YAML file mixed with repo-local schema triggers. Worse, `err.detail` in failure handlers was an untyped open object, and runtime checks didn't use the same event-type catalog as the editor—so DMLS and runtime preflight disagreed.
- **What changed:** Moved Darkmatter's shipped schemas into `darkmatter/registration/` as six individual `kind: namespace-schema` files embedded in the binaries. Gave `err` and `err.cause` (one level deep) strongly typed closed `detail` contracts derived directly from each event template, shared identically by `md schema validate`, DMLS, and runtime preflight.
- **Example:** In a guarded handler:
  ```yaml
  failed:
      - when: "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null"
        then:
            - warn: "The command exited with {{ err.cause.detail.exit_code }}."
  ```
  DMLS now knows `err.cause.detail.exit_code` is strictly an integer (rejecting `1.5` or `"1"`), and flags impossible checks like `err.severity == 'fatal'`.
- **Metrics:** 6 phases · 2 reviews (1 repair; 3 high findings from an early Dec 5 review run before implementation) · ~7 h 55 m est. implementation · **3 h 55 m** Dec 11 repair/review/summary (Repair 1: 3 h 36 m) · 6 packages.

#### 12. Schema-Driven `ctx` Context Categories (`2026-12-05-ctx-namespace`)
- **Problem:** `claudine context` (which lists all 100 built-in `ctx.*` environment variables) used a hardcoded Rust lookup table with awkward subsection labels that split a single category into multiple tables (for example, wedging **File Changes — Conflicts** between two **File Changes** tables).
- **What changed:** Added general `categories:` list support and validation (`schema/unknown` with `undeclared_category`) to any `kind: namespace-schema` document in Simplified Schema. Deleted the Rust table; `darkmatter/registration/ctx.yaml` now lists the 11 categories in display order and each variable carries a `category(...)` annotation. `claudine context`, `md schema about`, and generated docs all read that single source of truth.
- **Example:**
  ```yaml
  # darkmatter/registration/ctx.yaml
  kind: namespace-schema
  namespace: ctx
  categories: [Invocation, Document, Date and Time, Repository, File Changes, ...]
  ```
  ```yaml
  # darkmatter/registration/partials/context-variables.yaml
  merge_conflicts: "string[](generated; required; category(File Changes)) -> Repository-relative paths in an unresolved Git index state."
  ```
  Moving or adding a context variable is now a YAML-only edit.
- **Metrics:** 6 phases · 2 reviews (1 repair; 1 high finding) · ~6 h 00 m est. implementation · **1 h 22 m** review/repair/summary (Repair 1: 1 h 01 m) · 6 packages.

#### 13. Guarded Inclusion Targets (`2026-12-04-guarded-inclusion-targets`)
- **Problem:** Writing a conditional file include like `::file "{{focus}}" when="focus && file_exists(focus)"` crashed with `Directive target cannot be empty` when `focus` was `null`, and `::file ./absent.md when="false"` crashed with `File not found`, because Darkmatter evaluated and probed the target path *before* checking the `when=` guard.
- **What changed:** Guards (`when=` on the directive or an enclosing block/filter) now run *before* target evaluation or file/URL lookup across composition, reference checks, and dry runs. Unguarded quoted empty targets (`::file "{{focus}}"`) now emit the same `transclude/missing` warning as unquoted ones instead of crashing. Security approval discovery stays condition-blind (so shell commands cannot hide behind a false guard) while skipping missing local targets cleanly. Literal constant-false guards (`when="false"`) now emit a typed `condition/always-false` warning.
- **Example:**
  ```markdown
  <!-- focus is null: previously crashed; now composes cleanly with no warning -->
  ::file "{{focus}}" when="focus && file_exists(focus)"

  <!-- previously crashed with File not found; now composes with a condition/always-false warning -->
  ::file ./absent.md when="false"
  ```
- **Metrics:** 5 phases · 4 reviews (3 repairs; 5 high, 3 medium findings) · ~21 h 58 m wall-clock window *(included a ~16.5 h pause between Phase 5 commit and Review 1)* · **5 h 50 m** review/repair/summary (~5 h 11 m active repair) · 5 packages.

#### 14. Function-Call Syntax for Lifecycle Actions (`2026-12-05-lifecycle-call-form`)
- **Problem:** `claudine context --side-effects` displayed lifecycle actions in natural call notation like `set_frontmatter(file, prop, value)`, yet writing that in a document failed with *"call syntax was removed"* and suggested a broken YAML rewrite. Authors had to wrap every argument in awkward `{{ ... }}` strings.
- **What changed:** Restored function-call syntax for lifecycle actions using Simplified Schema's expression parser—so `[]` is a real array, `{status: 'ready'}` is a real object, and `spec` is a variable—working as list items or whole-stack roots (`finalize: info('done')`) alongside existing YAML mapping forms. Kept safety strict: `set('ready', true)` requires a literal key name (`lifecycle/invalid-value/set-destination`), and `shell(...)` calls use exact-byte approval (refusing late-bound values like `seq.index` with `lifecycle/not-allowed/shell-call` pointing to the mapping form). Added DMLS completions and identical diagnostics across `md`, Claudine, and DMLS.
- **Example:**
  ```yaml
  # Before (awkward quoting required):
  initialize:
      - set_frontmatter: ["{{ spec }}", "open-rulings", "{{ [] }}"]

  # After (natural call form):
  finalize: info('done')
  initialize:
      - set_frontmatter(spec, 'open-rulings', [])
      - "merge_frontmatter(spec, {status: 'ready', labels: ['review']})"
      - set('ready', true)
  ```
- **Metrics:** 5 phases · 2 reviews (1 repair; 2 high findings) · ~9 h 21 m est. implementation · **3 h 43 m** review/repair/summary (Repair 1: 3 h 21 m) · 5 packages.

#### 15. Prompt Launch Collects Only Required Eager Properties (`2026-12-05-compose-prompts-only-for-eager-required`)
- **Problem:** In Claudine schemas, `required` means a property must exist when an AI prompt *finishes*, whereas `eager` means it is needed *before launch*. While `inline-compose` respected this, `claudine compose` demanded every `required` property up front—failing even when a `start:` hook was about to compute it.
- **What changed:** Unified `compose` and `inline-compose` so only top-level `required` + `eager` properties are collected at launch; non-eager `required` properties are checked at completion, and a document's own `null` works as a launch placeholder. Added a shared static analyzer that proves before launching an AI provider whether a deferred required property will definitely be missing (`output/required-property` error) or might be missing (warning). Updated `md schema validate` to use this run view by default and added `--composed` to validate finished end-state files on disk.
- **Example:**
  ```yaml
  $schema:
      revision: string(required)   # not eager -> populated in start:, checked at completion
  start:
      - set:
            revision: "ready"
  ```
    - **Before:** `claudine compose --dry-run ./prompt.md` failed with missing `revision`.
    - **After:** Dry run traces the `start:` writer and passes; `md schema validate --composed finished.md` still verifies every `required` property is present on disk.
- **Metrics:** 6 phases · 4 reviews (3 repairs; 8 high findings) · ~13 h 20 m est. implementation · **10 h 21 m** review/repair/summary (~9 h 28 m active repair) · 6 packages.

#### 16. Repository-Relative Spelling for File Values (`2026-12-05-repo-relative-file-values`)
- **Problem:** When a schema typed a property as `file`, passing `spec=darkmatter/docs/x.md` resolved it to a machine-specific absolute path (`/home/me/repo/darkmatter/docs/x.md`), while Git context variables (`ctx.dirty_files`) used repository-relative paths (`darkmatter/docs/x.md`). As a result, `contains(ctx.dirty_files, spec)` always returned `false`. Simply storing plain relative text would break child documents in subdirectories that happened to contain a same-named file.
- **What changed:** Every schema-selected `file` value now travels as a pair:
    1. **Spelling:** Git-style repository-relative text with `/` separators (`darkmatter/docs/x.md`) used in prose, comparisons, shell placeholders, and output.
    2. **Identity:** The actual resolved file and its origin, carried invisibly through copies, nested objects/lists, `with:`, `proxy`/`prep`, sequences, inclusions, retries, and loops. File operations (`file_exists()`, `absolute()`, `load_data()`, `::file`) use the true identity even if a child directory has a same-named neighbor. Writing a bound file into another document via `set_frontmatter` chooses a valid reference for that destination (or fails cleanly with `system/file/unrepresentable-reference`).
- **Example:**
  ```yaml
  $schema:
      spec: file(required;eager)
  dirty: "{{ contains(ctx.dirty_files, spec) }}"
  start:
      - shell: 'wc -l -- "{{ absolute(spec) }}"'
  ```
    - **Before:** `spec` was `/home/me/repo/sub/mod.md`; `dirty` was `false`.
    - **After:** `spec` spells `"sub/mod.md"` so `dirty` is `true` from any launch directory, while child documents in `docs/` still open `/home/me/repo/sub/mod.md` even if `docs/sub/mod.md` exists.
- **Metrics:** 5 phases · **7 reviews (6 repair rounds — the longest review cycle in the pipeline; 10 high, 3 medium findings, including a `stop` verdict at Review 5 that prompted structural provenance rework)** · ~15 h 05 m est. implementation · **35 h 34 m** review/repair/summary (~28 h 50 m active repair) · 8 packages.

---

### Theme 5: Change Impact ("Blast Radius") and Code Analysis

The final four specifications built a complete system for answering: *"Given my Git changes, which symbols changed, which exact tests should I run, and which documentation files might now be stale?"*

#### 17. Bound Blast-Radius Search Work (`2026-12-06-blast-radius-search-loops`)
- **Problem:** Running Tree Hugger's dependency search (`hug blast-radius --depth 2`) on a large monorepo change took **440.7 seconds** across 7 packages (**291.5 s** in `darkmatter/lib` alone) because ~70% of runtime went to two `O(files × changed_symbols)` loops: one SQLite lookup per `(file, symbol)` pair and re-scanning every file's imports and references once per changed symbol.
- **What changed:** Pure internal speedup with byte-for-byte identical output. Replaced per-pair queries with one batched set-based SQLite lookup per search level, and built one per-file evidence index per level so each changed symbol checks only matching name buckets.
- **Measured before vs. after (frozen 2,618-file diff, 17,663 symbol changes, warm cache, 4 threads):**

  | Package | Warm Before | Warm After | Speedup |
  | --- | ---: | ---: | ---: |
  | `darkmatter/lib` | 291.47 s | **99.57 s** | **2.93×** |
  | `claudine/lib` | 69.6 s | **19.6 s** | **3.55×** |
  | `claudine/cli` | 39.1 s | **13.1 s** | **2.98×** |
  | All 7 packages combined | **440.67 s** | **148.57 s** | **2.97×** |

- **Metrics:** 4 phases · **1 review (0 findings — clean on first pass!)** · ~1 h 18 m est. implementation · **3 m 13 s** review + summary · 2 packages.

#### 18. Report Reached Tests as Runnable Names (`2026-12-04-runnable-test-dependents`)
- **Problem:** `hug blast-radius` previously listed dependent functions, but couldn't distinguish real runnable tests from test helpers in `#[cfg(test)]`, didn't follow references through helpers to tests, and reported source-relative names instead of the Cargo target + module path needed by `cargo nextest` (the fast Rust test runner used in this repo).
- **What changed:** Added `visibility.is_runnable_test` (detecting `#[test]`, `#[tokio::test]`, and `#[rstest]`), walked references through helpers to reached tests with explicit coverage counters (separating *"not searched"* from *"searched, found nothing"*), and mapped each placed Rust test to a ready-to-run `nextest` filter (while transparently marking custom harnesses or incomplete module graphs as `unplaced` with typed reasons).
- **Example (`hug blast-radius` output):**
  ```text
  Modified (body)
    public function helper(x: u32) -> u32  src/lib.rs:1:1
      Tests (depth 1)
        - src/lib.rs#tests::plain 10:5 reference path, 1 step, established
          nextest: package(=demo) & kind(lib) & binary(=demo) & test(=tests::plain)
        - src/lib.rs#tests::family 17:5 reference path, 1 step, established
          nextest: package(=demo) & kind(lib) & binary(=demo) & test(/^tests::family($|::)/)
        - tests/custom.rs#custom_case 6:1 reference path, 1 step, resolved
          unplaced: unsupported_harness in test custom
  ```
- **Metrics:** 5 phases · 4 reviews (3 repairs; 5 high, 1 low findings) · ~3 h 04 m est. implementation · **2 h 06 m** review/repair/summary (~1 h 36 m active repair) · 2 packages.

#### 19. A Symbol Index Design for Tree Hugger (`2026-12-06-symbol-index`)
- **Problem:** Answering cross-file queries like *"give me all public symbols for editor autocomplete in under 200 ms"* previously forced Tree Hugger to walk, read, and hash every source file in a package. It was also unclear whether storing cross-file call/usage edges in SQLite would fit within the 2 GB cache budget and 30-second rebuild ceiling.
- **What changed:** Delivered a **measured architecture, executable SQLite layout-2 specification, and 5-stage delivery plan** (no shipping CLI changes yet), verified by **27 continuously compiled tests** that execute the design document's SQL fences directly against SQLite. Three empirical spikes settled the key design tradeoffs:

  | Question | Bar | Measured Result | Decision |
  | --- | --- | --- | --- |
  | Full repo cache size | ≤ 2,000 MB | **1,632 MB** declarations-only (**1,924 MB** with links) | Store declarations, public names, and 5,000-row suggestion projections |
  | Full cross-file link rebuild | ≤ 30 s | **234.3 s** (exceeded 180 s timeout) | **Do not persist cross-file links**; resolve on demand with a bounded LRU cache |
  | Warm suggestion query (`claudine/lib`, 5,000 rows) | ≤ 200 ms | **6.6 ms median** (0 source file reads) | Keep stored suggestion projection |
  | Cold first-use editor suggestions (`claudine` area) | ≤ 2 s | **484 ms** for first 32-file batch (74 names); 11.64 s full area | Publish root-first in 32-file batches |

- **Metrics:** 5 phases · 3 reviews (2 repairs; 6 high, 1 medium findings) · ~3 h 47 m est. implementation · **42 m 08 s** review/repair/summary (~19 m active repair) · 1 package (design docs + executable SQL test suite).

#### 20. `claudine blast-radius`: What a Change Can Affect (`2026-12-04-blast-radius`) — *Pipeline Capstone*
- **Problem:** Developers and AI agents had no single command to compute which tests to run across the repo's three test brackets (nearest changed-symbol tests → changed packages → dependent packages) or which docs and skills might need updating after a code change.
- **What changed:** Delivered end-to-end repository blast-radius reporting across **9 packages**:
    - **`claudine blast-radius`** (human report + `--json`, also exposed to Markdown documents as `blast_radius()`): compares the working tree against a Git base and reports changed packages/declarations, three ordered test brackets (including cross-package Cargo dependencies and static file reads like `include_str!`), potentially stale documentation (via explicit `blast-radius:` frontmatter lists or inferred links/code spans), and coverage limits.
    - **`claudine blast-radius select-tests`**: reconciles bracket-1 candidates against real `cargo nextest` test listings under one **200-test repository-wide budget** (cleanly splitting parameterized test families—e.g. a 214-case test yields 200 selected + 14 overflow) without running tests.
    - **Markdown symbol functions & editor completion:** Added `get_symbols()`, `find_symbol()`, and `get_public_symbols()`, registered the `blast-radius` frontmatter schema so DMLS autocompletes public symbol names, and split Tree Hugger's language grammars into Cargo feature tiers (`core` ~6 MB for `md`/`dmls`/`claudine` vs. `extended` ~30 MB for `hug`).
    - *Note on prerequisites:* Because Spec #19 delivered a design (not layout-2 code) and `2026-12-06-cache-eviction` is not implemented yet, Review 1 repair fulfilled the no-file-walk requirement using Tree Hugger's existing `package`/`file` cache tables and added lightweight 30-day idle eviction.
- **Example:**
  ```yaml
  # Inside any documentation file, declare the code it describes:
  blast-radius:
      - UserEvent
      - UserEvent::title
      - darkmatter/lib/src/user_events/record.rs#UserEvent
  ```
  ```text
  $ claudine blast-radius
  Bracket 1: tests of the changed symbols
  • `app` (`app/lib/Cargo.toml`, area `app`): proposed, narrowed
      - distance 0, changed test (`app/lib/tests/it.rs`):
        `just test-slice` from `app/`: `package(=app) & kind(test) & binary(=it) & test(=app_calls)`
      - file read (`app/lib/tests/it.rs`):
        `just test-slice` from `app/`: `package(=app) & kind(test) & binary(=it) & test(=reads_the_fixture)`

  Bracket 2: changed packages
  • `sig` (`sig/lib/Cargo.toml`, area `sig`): proposed, full package — shared interface changed

  Documents
  • `docs/sig.md` — link `../sig/lib/src/lib.rs` at line 9 column 21
  ```
  *Measured speed:* 52–57 ms warm on a 3-package test workspace; 16–18.6 s warm for a 2-file change across this 78-package monorepo (3 m 52 s for a 95-file change).
- **Metrics:** 6 phases · 3 reviews (2 repairs; 7 high findings) · ~20 h 23 m est. implementation · **10 h 03 m** review/repair/summary (~9 h 30 m active repair: 4 h 49 m + 4 h 41 m) · 9 packages.

---

## Complete Metrics & Timing Table (All 20 Specifications)

> **How timings were measured:** Every review (`created` timestamp), repair (`started at` / `repaired-on` and logged elapsed duration), and summary (`created` timestamp) is recorded with exact wall-clock timestamps. Initial implementation logs record calendar dates rather than start clocks, so for Specs #5–#20 (which ran back-to-back in the automated pipeline) **Est. Impl Window** is the wall-clock gap from the previous spec's `summary.md` to this spec's `review-1.md`—which includes any idle or overnight pauses (noted with `†`).

| # | Specification | Kind | Phases | Reviews | Repairs | Findings (H/M/L) | Est. Impl Window | Exact Review + Repair + Summary | Active Repair Time | In-Review Rulings | Packages |
| ---: | --- | :---: | ---: | ---: | ---: | :---: | ---: | ---: | ---: | ---: | ---: |
| 1 | `2026-11-30-one-error-renderer` | Feature | 2 | 2 | 1 | 3 / 0 / 0 | — | 57 m 08 s* | 41 m 04 s | 0 | 7 |
| 2 | `2026-11-30-log-entries` | Feature | 8 | 1 | 1 | 12 / 0 / 2 | — | unlogged* | unlogged | 0 | 8 |
| 3 | `2026-12-05-event-templates-own-their-messages` | Fix | 6 | 5 | 5 | 15 / 0 / 0 | — | 34 h 35 m* | ~33 h 16 m | **3** | 7 |
| 4 | `2026-12-07-inline-shell-template-false-refusal` | Fix | 3 | 2 | 1 | 0 / 0 / 1 | — | 30 m 24 s | ~17 m | 0 | 2 |
| 5 | `2026-12-06-one-state-passing-rule` | Fix | 6 | 4 | 3 | 7 / 2 / 1 | ~10 h 10 m | 6 h 50 m | ~5 h 57 m | 0 | 3 |
| 6 | `2026-12-07-resume-keeps-permission-bypass` | Fix | 4 | 2 | 1 | 1 / 0 / 1 | ~5 h 12 m | 37 m 26 s | ~23 m | 0 | 4 |
| 7 | `2026-12-07-yolo-approves-no-shell-command` | Fix | 4 | 2 | 1 | 0 / 0 / 1 | ~18 h 50 m† | 34 m 38 s | ~22 m | 0 | 4 |
| 8 | `2026-12-06-log-entries-leftovers` | Fix | 3 | **1** | **0** | **0 / 0 / 0** | ~4 h 20 m | **5 m 26 s** | 0 m | 0 | 5 |
| 9 | `2026-12-04-dmls-hot-paths` | Fix | 6 | 2 | 1 | 1 / 0 / 1 | ~4 h 48 m | 1 h 18 m | ~1 h 00 m | 0 | 5 |
| 10 | `2026-12-04-dmls-perf-part2` | Fix | 8 | 2 | 1 | 2 / 0 / 0 | ~4 h 36 m | 1 h 52 m | 1 h 36 m | 0 | 6 |
| 11 | `2026-12-05-built-in-schema-registration` | Fix | 6 | 2 | 1 | 3 / 0 / 0 | ~7 h 55 m | 3 h 55 m‡ | 3 h 36 m | 0 | 6 |
| 12 | `2026-12-05-ctx-namespace` | Feature | 6 | 2 | 1 | 1 / 0 / 0 | ~6 h 00 m | 1 h 22 m | 1 h 01 m | 0 | 6 |
| 13 | `2026-12-04-guarded-inclusion-targets` | Fix | 5 | 4 | 3 | 5 / 3 / 0 | ~21 h 58 m† | 5 h 50 m | ~5 h 11 m | 0 | 5 |
| 14 | `2026-12-05-lifecycle-call-form` | Fix | 5 | 2 | 1 | 2 / 0 / 0 | ~9 h 21 m | 3 h 43 m | 3 h 21 m | 0 | 5 |
| 15 | `2026-12-05-compose-prompts-only-for-eager-required` | Fix | 6 | 4 | 3 | 8 / 0 / 0 | ~13 h 20 m | 10 h 21 m | ~9 h 28 m | 0 | 6 |
| 16 | `2026-12-05-repo-relative-file-values` | Fix | 5 | **7** | **6** | 10 / 3 / 0 | ~15 h 05 m | **35 h 34 m** | ~28 h 50 m | 0 | 8 |
| 17 | `2026-12-06-blast-radius-search-loops` | Fix | 4 | **1** | **0** | **0 / 0 / 0** | ~1 h 18 m | **3 m 13 s** | 0 m | 0 | 2 |
| 18 | `2026-12-04-runnable-test-dependents` | Feature | 5 | 4 | 3 | 5 / 0 / 1 | ~3 h 04 m | 2 h 06 m | ~1 h 36 m | 0 | 2 |
| 19 | `2026-12-06-symbol-index` | Feature | 5 | 3 | 2 | 6 / 1 / 0 | ~3 h 47 m | 42 m 08 s | ~19 m | 0 | 1 |
| 20 | `2026-12-04-blast-radius` | Feature | 6 | 3 | 2 | 7 / 0 / 0 | ~20 h 23 m | 10 h 03 m | ~9 h 30 m | 0 | 9 |
| **Total** | **20 Specifications** | **6F / 14Fix** | **103** | **55** | **37** | **88 / 9 / 8 (105)** | **~150 h 15 m** | **121 h 05 m** | **~106 h 24 m** | **3** | — |

*\*Specs #1 and #3 had no `summary.md`, so recorded review+repair time ends at the final review's creation timestamp. Spec #2's Review 1 ran Dec 4 18:07 UTC and its repair started 19:36 UTC, but no repair-end timestamp or Review 2 was recorded.*
*†Specs #7 and #13 include long pauses (~14 h overnight wait after a stale WSL lock on Spec #7; ~16.5 h gap between Phase 5 commit and Review 1 on Spec #13).*
*‡Spec #11 had a premature Review 1 on Dec 5 before implementation began; its Dec 11 repair + Review 2 + summary window was 3 h 55 m.*

### Review-Cycle Distribution

| Reviews Needed | Count of Specs | Which Specs |
| :---: | :---: | --- |
| **1 review** (clean on first pass, or closed on R1) | **3** | `2026-12-06-log-entries-leftovers` (0 findings), `2026-12-06-blast-radius-search-loops` (0 findings), `2026-11-30-log-entries` (closed on R1) |
| **2 reviews** (1 repair round) | **9** | Specs #1, #4, #6, #7, #9, #10, #11, #12, #14 |
| **3 reviews** (2 repair rounds) | **2** | `2026-12-06-symbol-index`, `2026-12-04-blast-radius` |
| **4 reviews** (3 repair rounds) | **4** | Specs #5, #13, #15, #18 |
| **5 reviews** (5 repair runs) | **1** | `2026-12-05-event-templates-own-their-messages` (34 h 35 m) |
| **7 reviews** (6 repair rounds) | **1** | `2026-12-05-repo-relative-file-values` (35 h 34 m) |

**Key takeaway:** **60% of specs (12 of 20)** closed in 1–2 reviews, typically taking under 2 hours of review/repair time. Just **two specs** (`2026-12-05-event-templates-own-their-messages` and `2026-12-05-repo-relative-file-values`) accounted for **58% of all recorded review/repair time** (70.1 of 121.1 hours).

---

## Recurring Engineering Lessons Learned

Across the 17 post-spec summaries and 55 independent reviews, five recurring root causes explained almost every multi-round repair cycle:

1. **Reconstructing provenance after the fact instead of carrying it from the source.** Specs #5 (`one-state-passing-rule`), #16 (`repo-relative-file-values`), and #18 (`runnable-test-dependents`) all suffered 3–6 rounds of repair when downstream consumers tried to guess a value's origin or identity by comparing strings or parse-local indices. Carrying `(value, origin)` directly from the producer eliminated the entire bug class.
2. **Treating "found nothing" the same as "nothing is affected" (or "nothing writes this").** Specs #13 (`guarded-inclusion-targets`), #15 (`compose-prompts-only-for-eager-required`), and #20 (`blast-radius`) all hit multi-round bugs whenever an incomplete search or unknown side effect (such as a shell command or conditional `stop`) was collapsed into a boolean "safe/empty" result. Modeling uncertainty explicitly as a separate state fixed all three.
3. **Logging known spec conflicts or missing prerequisites instead of resolving them up front.** In Specs #5, #10, #13, #16, and #20, implementers noted known gaps in a "decisions for review" section or proceeded past a prerequisite that had delivered only a design (`2026-12-06-symbol-index`). In every case, the reviewer rejected the gap, triggering the largest repair round of that spec.
4. **Unbounded review rules and missing guard tests.** In Spec #3, an open-ended *"every located diagnostic keeps its source"* rule triggered four consecutive sweeps until a human ruling replaced it with an explicit automated guard test listing all 84 sites and 8 accepted exceptions.
5. **Cross-OS test-rig contention.** Running native Windows and WSL2 validation suites simultaneously on the same physical test machine caused massive slowdowns (thousands of false >5 s slow-test flags on Specs #3, #8, #9, and #11). Running one rig at a time—and splitting multi-process CLI matrix tests into single-process tests—eliminated the noise.

---

## Repository Housekeeping Notes

- **All 20 specs completed in this pipeline are now in `_completed/`.** Four (`2026-11-30-one-error-renderer`, `2026-11-30-log-entries`, `2026-12-07-inline-shell-template-false-refusal`, and `2026-12-06-one-state-passing-rule`) were already archived earlier on this branch; the remaining 16 were moved alongside this report.
- **Two older pre-branch specs** (`2026-10-25-pipeline-improvements` and `2026-11-22-better-errors-and-dry-run`) were also archived to `_completed/` on December 9, but were implemented prior to this branch and are excluded from the 20-spec totals above.
- **Two specs touched on this branch remain active (unimplemented) and were not moved:**
    - `2026-12-07-list-member-projection` (draft spec for dot-access projection over lists in Darkmatter)
    - `2026-12-06-cache-eviction` (planned spec for 2 GB size-capped SQLite cache eviction in Tree Hugger)
