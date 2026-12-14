---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-repo-relative-file-values/spec.md"
plan: "darkmatter/fixes/2026-12-05-repo-relative-file-values/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
    - biscuit-file/lib/src/file_reference/mod.rs
    - biscuit-file/lib/src/file_reference/resolve.rs
    - biscuit-file/lib/src/path_text.rs
    - biscuit-file/lib/src/lib.rs
    - biscuit-file/lib/tests/l1/main.rs
    - biscuit-file/lib/tests/l1/selected_target.rs
    - darkmatter/lib/src/markdown/compose/mod.rs
    - darkmatter/lib/src/markdown/compose/file_values.rs
    - darkmatter/lib/src/markdown/compose/file_values/tests.rs
    - darkmatter/lib/src/markdown/compose/context/mod.rs
    - darkmatter/lib/src/markdown/compose/context/shared_frontmatter.rs
    - darkmatter/lib/src/markdown/compose/context/request.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling.rs
    - darkmatter/lib/src/markdown/compose/context/launch_spelling/tests.rs
    - darkmatter/lib/src/markdown/compose/context/capture/changes.rs
docs_updated_during_phase_1:
    - biscuit-file/docs/topics/file-references.md
    - biscuit-file/docs/dependencies.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/biscuit-file/SKILL.md
    - .claude/skills/biscuit-file/references/api.md
    - .claude/skills/biscuit-file/references/architecture.md
packages:
    - biscuit-file
    - darkmatter
decisions-for-review:
    - |-
        The spelling projection is public API on ComposeRequest (`spell_selected_path`, with `SelectedSpelling`, `LaunchRootAliases`, `UnrepresentableSelectedPath` exported from `markdown::compose`) instead of crate-private. The plan placed it in `context/request.rs` without saying whether hosts can call it. Public: Claudine's own handoffs (Phase 4) can spell a file the same way, and nothing needs a temporary dead-code allowance. Crate-private: a smaller public surface, but Claudine would have to go through some other Darkmatter entry point. Reverting means making the method and three types `pub(crate)` and removing the re-exports; no caller exists yet.
    - |-
        The projection takes the selecting context's checkout root (`Option<&Path>`) rather than the whole `FileResolutionContext`. The plan said to "qualify an origin's checkout"; only its root is read, and an `Option<&FileResolutionContext>` parameter is a site the context-construction guard test rejects. Alternative: keep the context and add a guard allowance. Changing it back touches only `spell_selected_path`, `launch_spelling::spell`, and their tests.
    - |-
        `SelectedLocalTarget::probe_file()` returns the existing `ProbeDisposition` (only `Matched`, `Missing`, `NonFile` are produced; I/O failure is an error) instead of a new three-variant enum. Alternative: a dedicated enum makes the impossible variants unrepresentable at the cost of one more public type. Switching changes the return type and the probe call sites added in later phases.
    - |-
        For a Git list entry that is not valid Unicode, the lossy fallback now also uses `/` separators on Windows (before: lossy native text). The plan said to keep the existing replacement behavior; U+FFFD replacement is kept, but the separator follows the same convention as every other entry so a list never mixes separators. Reverting is one line in `capture/changes.rs::git_list`.
    - |-
        A checkout nested inside the launch checkout makes its entries absolute only once the request knows that checkout (an admitted source, an observed root, or the selecting context's root). An entry under a nested checkout the request has not visited still spells launch-relative, because the spec forbids new checkout walks for the projection. A reviewer who prefers to always detect nested checkouts would need a nearest-root lookup per projected entry (a filesystem walk per value).
message-to-agent: |-
    Phase 1 landed the building blocks only; nothing in composition calls them yet.
    - biscuit-file: `SelectedLocalTarget` (path/provenance/reference + private owned boundary; `check_containment()`, `probe_file()`), `DetailedResolution::selected_local_target()`, `FileReference::plan_local_target(&ctx)`, `faithful_path_text(&Path)`.
    - darkmatter `markdown::compose`: `FileValue`, `FileValueBindings`, `FileValueMode`, `EvaluatedValue` (file_values.rs); `SharedFrontmatter::{insert_evaluated, evaluated, snapshot, bindings}` (plain insert/remove/get_mut drop bindings); `ComposeRequest::spell_selected_path(origin_checkout: Option<&Path>, selected, LaunchRootAliases::{Known, Discover})`. Use `Discover` only for eager values during execution; passive/lazy must use `Known`.
    - `file_values::deep_merge` (tracked version of `effective_state::deep_merge`) carries `#[allow(dead_code, reason = …)]`; remove the allow when Schema Binding wires it into the effective-state merge.
    - JSON Pointers must come from `simplified_schema::coercion::json_pointer` (the schema-language ownership guard rejects a second implementation); `file_values::pointer_of` converts `ValuePathSegment` paths for it.
    - Any new `Option<&FileResolutionContext>` parameter in darkmatter production code fails `context_construction_guard` unless it gets an Allowance.
    - Not done yet (planned for later phases): `CallerFileOrigins` replacement, `context-variables.yaml` descriptions + shipped-schemas regeneration, darkmatter/claudine docs and the OS skill's native-path statement. biscuit-file docs and skill already describe the new API.
    - The worktree also holds uncommitted changes from `2026-12-05-compose-prompts-only-for-eager-required` (claudine and some darkmatter files); this phase did not touch them.
---

# Implementation Log for 2026-12-05-repo-relative-file-values (5 phases)

## Phase 1

### Selected Path API (biscuit-file) — done

- `biscuit_file::SelectedLocalTarget` (in `file_reference/mod.rs`): absolute, lexically normalized entry path (symlink names kept), `RootProvenance`, raw reference, and a private owned copy of the selecting context's containment rule (`resolve::SelectionBoundary`, decided after `{{VAR}}` expansion). `check_containment()` reruns `validate_containment` on that rule; `probe_file()` checks containment then probes, returning `ProbeDisposition::{Matched, Missing, NonFile}` (I/O failures are `FileReferenceError::Io`).
- `DetailedResolution::selected_local_target()` — the boundary is now carried on `CoreResolution`/`DetailedResolution` for direct and recursive selections; the direct and recursive cores reuse the one computed boundary instead of calling `candidate_boundary` per check. A recursive match takes the provenance of the search root that holds it.
- `FileReference::plan_local_target(&FileResolutionContext)` — no probe; first `Source` candidate else first candidate (the `AuthoringBaseFirst` order); lexical checks only (via the shared `candidate_plan_with_boundary`); rejects `%` (InvalidSyntax) and URLs (`RemoteNotLocal`). `plan_target` and `candidate_plan_with_order` untouched.
- `biscuit_file::faithful_path_text(&Path) -> Option<String>` in `path_text.rs`: Unix native text verbatim; Windows `dunce`-reduced disk paths with `/`, irreducible prefixes native; `None` only for non-UTF-8. `to_forward_slash_string` untouched.
- Tests: new `lib/tests/l1/selected_target.rs` (10 tests: lexical winner + provenance, no-match, missing/wrong-kind probe, authoring-base planning over a later shadow, normalization + `&`, recursive/URL/lexical-escape rejections, boundary after interpolation, recursive provenance, Unix symlink name + boundary recheck after retargeting); 6 `path_text::tests::faithful_*` unit tests (Unix backslash, non-UTF-8, Windows disk/verbatim/irreducible). Slice: 12/12 pass; existing resolver slice (`detailed_resolution|launch_lookup|magic_local_roots|value_spelling|boundary_containment|implicit_relative|precedence_flip`) 96/96 pass.

### Occurrence State (darkmatter) — done

- New `darkmatter/lib/src/markdown/compose/file_values.rs`, re-exported from `markdown::compose`: `FileValue` (Arc'd: `SelectedLocalTarget`, captured `FileResolutionContext`, property path, optional `Supplier`, `FileValueMode::{Eager, PlannedLazy}`), `FileValueBindings` (sparse `BTreeMap<Vec<ValuePathSegment>, FileValue>`: `insert` drops displaced ancestor/descendant bindings, `remove_subtree`, `select`, `prefixed`, `replace`, `retain`, `reindex(list, sources)`, `pointers()`), `EvaluatedValue` (`new` keeps only bindings at string leaves; `plain`, `file`, `select`, `set_at`, `remove_at`, `append_items`, `prepend_items`, `filter_items`), and `json_pointer` (RFC 6901 escaping). A crate-private tracked `deep_merge` mirrors `effective_state::deep_merge` with each leaf's binding taken from its winning side; it carries a temporary `#[allow(dead_code, reason = …)]` until Phase 2 wires it into the effective-state merge.
- `SharedFrontmatter` holds root-keyed bindings: `insert_evaluated`, `evaluated(key)`, `snapshot()`, `bindings()`; ordinary `insert`, `remove`, `get_mut`, and `get_or_insert_with` drop the bindings under that key; equality includes bindings; clones stay independent. `CallerFileOrigins` is not replaced yet — Rule 1's replacement lands with the Schema Binding task (Phase 2), which owns its callers.
- Tests: 11 in `file_values/tests.rs` (pointer escaping, string-leaf filtering, member/item selection, equal-text replacement, failed write changes nothing, container-over-leaf, removal renumbering, append/prepend indexing, filter/reorder with equal strings, merge winners incl. null-yield and exact JSON parity with the untracked merge) and 3 in `shared_frontmatter.rs` (bound write read-back + snapshot, unbound writes drop identity, independent branch clones). Slice 25/25 pass.

### Checkout Spelling (darkmatter) — done

- `context/request.rs`: `SourceRepositories` now seeds its memo from the frozen launch scope as well as the request directory, and gains `known_roots()`, `root_spellings(root)`, `canonical_root(root)` (computed once per request, then recorded as an alias), and `record_alias`. `other_repository` records a nearest-root spelling that `names_another_repository` found to be the same checkout as an alias, so source admission's canonical comparison is reused without new probes.
- New `context/launch_spelling.rs` with public `ComposeRequest::spell_selected_path(origin, selected, LaunchRootAliases) -> Result<SelectedSpelling, UnrepresentableSelectedPath>` (types re-exported from `markdown::compose`). Uses the launch scope's root (never the source context), strips it with `PathIdentity::strip_prefix` against every known spelling and keeps the selected path's own suffix (entry names, case, link names); `Known` matches only memoized spellings (no I/O), `Discover` canonicalizes the launch root once and then the entry's ancestors (never the entry) and remembers the alias it found. A known checkout deeper than the matched root (admitted source, observed root, or the origin context's root when it contains the entry) makes the spelling absolute; outside the launch root, or no launch checkout, is absolute (`faithful_path_text`). Empty suffix, literal `.`/`..` names (Windows verbatim) fall back to absolute; non-UTF-8 is `UnrepresentableSelectedPath`.
- `capture/changes.rs`: the four Git lists render through `faithful_path_text` (lossy fallback kept for non-UTF-8 names, with `/` on Windows); dirty source-code entries are filtered by the original `Path` before formatting; sort unchanged.
- Tests: 10 in `launch_spelling/tests.rs` (root and subdirectory launch, outside path, no checkout, linked worktree root, known nested checkout via origin and via admission plus sibling, Unix link entry name, alias discovered once then remembered, canonical entry under an alias-spelled launch root — verified the Discover branch is the one exercised, non-UTF-8 refusal, Unix backslash name, Windows drive-case/verbatim forms) and 4 in `capture/changes.rs` (ordering + source filtering, Unix backslash, non-UTF-8 lossy, Windows separators). Slice with `context::request::` tests: 20/20 pass.

### Gate fixes found by the full run

The first full darkmatter run had 2 failures, both guards over this phase's code:

- `schema_language_ownership_guard`: `file_values.rs` defined a second `json_pointer`. Now `file_values::pointer_of` maps `ValuePathSegment` onto `simplified_schema::coercion::PathSegment` and calls `simplified_schema::coercion::json_pointer`; the public `json_pointer` re-export was dropped.
- `context_construction_guard`: an `Option<&FileResolutionContext>` parameter on the projection. `spell_selected_path` now takes `origin_checkout: Option<&Path>` (the only part it read).

### Verification (Linux, this host)

- Bracket 1: `hug blast-radius` in `biscuit-file/lib` lists only the new declarations and their own tests (`selected_target`, `boundary_containment` name-only uses). Slices: biscuit-file `selected_target` + `path_text::tests::faithful*` 12/12; resolver regression slice 96/96; darkmatter `file_values|shared_frontmatter` 25/25; `launch_spelling|capture::changes|request` 20/20; guards + all phase modules 42/42 after the fixes.
- Bracket 2: biscuit-file `just test --no-fail-fast` 1366/1366 passed. darkmatter `just test --no-fail-fast` (lib, cli, dmls): first run 21422/21424 (the 2 guard failures above); after the fixes 21424/21424 passed. `just lint` clean in both areas; `just check-tier-coverage` reports 0 stranded for both.
- Bracket 3 (Claudine, the dependent outside the darkmatter area): exports were only added, and the one observable output change is the Git-list separator on Windows. Ran the Claudine tests that read `ctx.dirty_files`/`staged_files`/`untracked_files` or the context commands: `ctx_per_run`, `loop_startup_source`, `implement_plan_commit_message`, `commands::context::tests`, `invocation_context::tests`: 120/120 passed.
- Scope calculator: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gave `packages: [biscuit-file, claudine, claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, test-toolkit]`, `change_class: package`. The list includes the uncommitted claudine changes of `2026-12-05-compose-prompts-only-for-eager-required` that share this worktree. Gates were required and were run.
- Slow tests (Linux, darkmatter package run): pre-existing, load-sensitive DMLS tests in code this phase does not touch, already recorded 34 times at HEAD before this work. Run 1: `claudine_task_guards::task_guards_group` 5.11 s, `registered_error_codes::container_events::reads::task_file` 5.05 s, `…::reads::inline_sequence` 5.30 s. Alone: 3.80 s, 4.46 s, 4.05 s. Run 2: `claudine_task_guards::a_misplaced_group_when_stays_unknown` 5.03 s, `…::reads::inline_sequence` 5.25 s, `…::reads::task_file` 5.53 s, `…::reads::inline_group` 6.07 s. No attempt was made: they are under 5 s alone, slow only under package-wide load, and outside this phase's code.

### Cross-OS check (required: path handling and `#[cfg(windows)]` code)

Ran `just cross-check biscuit-file --os <os>` then `just cross-check darkmatter --os <os>`, with the three OSes concurrent:

- Windows (build-win): biscuit-file 1286/1286 passed; darkmatter package 15142/15142 passed (66 skipped). No slow tests.
- macOS (bolt): biscuit-file 1296/1296; darkmatter package 15231/15231 (70 skipped). No slow tests.
- WSL2 (build-wsl): biscuit-file 1296/1296; darkmatter package 15230/15230 (66 skipped). After the tests, the rig ran out of disk ("No space left on device") while building the slow-test recorder and copying the JUnit report, so `cross-check` reported FAIL. Every test passed. Running `just sweep build-wsl` will recover the rig. No observation was published because the remote tree was a patched working tree.
- `cross-check darkmatter` runs the `darkmatter` package (lib and its L1 binaries), not darkmatter-cli or DMLS; those ran only on Linux here.

Phase 1 status: implementation complete; all three plan tasks are checked off.
