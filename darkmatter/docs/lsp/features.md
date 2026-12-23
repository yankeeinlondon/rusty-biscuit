---
last_updated: 2026-11-21
---
# Darkmatter LSP Proposed Features

This document inventories a probable set of feature we will want in the Darkmatter DSL and translates each feature into the concrete Language Server Protocol (LSP) capabilities required to support it inside an editor.


## 1. DSL Surface Area

Darkmatter's compose pipeline runs in four phases (`Inline Pre`, `Transclusion`, `Inline Post`, `Finalization`). The LSP must understand every textual artifact that authors can write inside the document — both inside the YAML frontmatter and inside the Markdown body.

> **Note:** the _compose_ functionality that Darkmatter's library provides can convert any Markdown document into it's completed form which is always a valid Markdown document

### 1.1 Frontmatter Surface

::file frontmatter.md

### 1.2 Body Surface

The body is CommonMark + GFM augmented with Darkmatter directives. Every line that begins with `::` is a candidate directive; some directives have a paired `::end-block` form.

#### Directive families

| Family                  | Inline form            | Block form                                                                                  |
|-------------------------|------------------------|---------------------------------------------------------------------------------------------|
| Conditional region      | —                      | `::block when="…"` … `::end-block` (nest to arbitrary depth).                               |
| Single shell command    | `::shell <command>`    | —                                                                                           |
| Multi-line shell script | —                      | `::shell-block` … `::end-block` (line-continuation via trailing `\`, key=value parameters). |
| Markdown transclusion   | `::file <path> [opts]` | —                                                                                           |
| Code transclusion       | `::code <path> [opts]` | —                                                                                           |
| Remote transclusion     | `::url <uri> [opts]`   | —                                                                                           |
| TOC-linking             | `::toc-linking <path>` | —                                                                                           |

#### Inline expressions

| Construct       | Example                            | Notes                                                                                                                                                                             |
|-----------------|------------------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Variable        | `{{ name }}`                       | Pulled from the effective frontmatter state.                                                                                                                                      |
| Nested path     | `{{ user.email }}`                 | Dotted access into objects.                                                                                                                                                       |
| Runtime context | `{{ ctx.today }}`                  | `ctx.now`, `ctx.utc`, `ctx.today`, `ctx.yesterday`, `ctx.tomorrow`, `ctx.dow`, `ctx.dow_abbr`, `ctx.year`, `ctx.month`, `ctx.month_name`, `ctx.month_name_abbr`. Captured lazily. |
| Environment     | `{{ env.HOME }}`                   | Reads `std::env`.                                                                                                                                                                 |
| Fallback chain  | `{{ a \|\| b \|\| "default" }}`        | First truthy value wins.                                                                                                                                                          |
| Ternary         | `{{ active ? "on" : "off" }}`      | Uses condition truthiness rules.                                                                                                                                                  |
| Comparison      | `{{ count > 0 ? "has" : "none" }}` | Operators `==`, `!=`, `>`, `>=`, `<`, `<=`. `==`/`!=` are strict (`5 == "5"` is false); ordering coerces numeric strings.                                                         |
| Helpers         | `{{ length(items) }}`              | `length`, `number(x, fallback)`, `round(x, fallback)`.                                                                                                                            |

Inline code spans (single backticks) are interpolated by default. Fenced/indented code blocks are skipped unless `interpolate_code_blocks: true`.

#### Directive options vocabulary

A directive line such as `::file ./doc.md when="draft" set.title="Override" exclude="## Appendix" replace=true quotation=true disclosure="Click"` may carry these keys:

- `when="<expr>"` — boolean DSL evaluated against effective state
- `set=<json5-object>` — object-form frontmatter override (middle layer of the three-layer merge)
- `set.<NAME>=<json5-value>` — property-form frontmatter override (top layer; preserves directive order for last-write tracing)
- `replace=true` | `replace=false` | `replace={…}` — replacement-map inheritance: `true` makes the parent's `replace` map win over the child's, `false` (the default) keeps the default inheritance, and a JSON object is a one-off map for this transclusion only
- `quotation=true` | `quotation="caption"` — wrap output in a blockquote; every option needs `=value`, so a bare `quotation` is a parse error
- `disclosure=true` | `disclosure="summary"` — wrap output in a `<details>` block
- `exclude="## Heading A"` (repeatable) — drop that heading's section from the transcluded markdown; the pattern names the heading level as the child writes it, so `exclude="Heading A"` matches nothing. `"## Heading*"` matches by prefix and `"!prelude"` drops the content before the first heading
- Shell-block parameters: `when_error="…"`, `when_exit_code=<int>`, `stderr_contains="…"`, `timeout=<seconds>`

#### Horizontal-rule attribute blocks

```markdown
--- { style: waves, width: "50%", color: "#88c0d0" }
```

YAML flow-mapping syntax appended to a CommonMark thematic break. Unknown enums or keys fall back to defaults and emit `tracing::warn!`.

### 1.3 Cross-document Graph

Transclusions form a directed graph. Cycle detection runs on ancestry. Heading levels are re-leveled into the host document. `::toc-linking` reads from a referenced file's *raw source* headings, not its composed output.

### 1.4 File Reference Resolution

Every path the LSP follows resolves the way `md compose` resolves it from the repository root, through one file-resolution context per repository, never through a textual join of the path onto the document's folder. Every reference form is supported: `./`, bare, `&`, `^`, `@`, `~`, `{{VAR}}`, and absolute.

```markdown
[setup](^setup.md)            <!-- link, definition, and hover follow the package's setup.md -->
[api](&docs/api.md#errors)    <!-- anchor completion and checks use the repository root's docs/api.md -->
::toc-linking @guides/index.md
```

This applies to document links, go-to-definition, hover, the link graph, link and transclusion diagnostics, anchor completion, the create-missing-file code action, and schema `file` validation. A `::toc-linking <file>` target gets the same document link, definition, and broken-path diagnostic as a `::file` or `::code` target; a `::toc-linking "a.md | b.md | false"` fallback chain resolves to its first existing alternative, and a chain ending in `false` that matches nothing is never reported as broken. The link graph prefers a workspace document (a Markdown file in the workspace file list, or an open buffer), so a link to an unsaved open document resolves, but it asks the file resolver whenever the list has no answer, so an existing file outside the workspace folder is a link target, never a broken link. Anchors are checked only in workspace documents, which are parsed for the check. Link, transclusion, and wiki-link findings are published once the startup file list is ready; other findings publish immediately. A document whose context cannot be built resolves nothing and carries one `dm.context.build_failure` diagnostic instead. A `$schema` string is the exception to the ordinary rules: a bare name searches only the [schema roots](../topics/schemas/definition.md#schema-roots), the link, definition, hover, and validation select the same file, and a link to a missing schema file opens the path it would be created at (the first existing schema root for a bare name, else beside the document) without creating it. A well-formed `file(...)` value whose file is missing is explained by its hover rather than diagnosed, even when `eager`; `md` still enforces `eager` at run time. See [DMLS: File References in the Editor](../topics/dmls.md), [How DMLS Resolves File References](../../dmls/docs/file-references.md) and [LSP Architecture](./architecture.md#file-resolution-contexts).

## 2. Author Pain Points the LSP Must Solve

Translating the surface area above into authoring needs:

1. **Discoverability** — There are many directive keywords, option keys, and `ctx.*` names. None of them are obvious from a blank document.
2. **Validation** — Misspelled directives, malformed expressions, unknown frontmatter keys, broken transclusion paths, cycles, exceeded depth, unapproved shell commands, and timeouts must surface as diagnostics, not as silent leftover `{{ … }}` literals.
3. **Live feedback** — Authors want to see the resolved value of `{{ user.email }}`, the output of an `::shell` directive, or the contents of a transcluded file without leaving the editor.
4. **Navigation** — Jump from `::file ./chapter.md` to the file. Jump from `{{ user.email }}` to the frontmatter key that defines `user`. Find every place that transcludes the current file.
5. **Refactor safety** — Renaming a frontmatter key should rename every interpolation that refers to it. Moving a transcluded file should fix every directive that points at it.
6. **Schema conformance** — When a `$schema` is declared, frontmatter must be validated continuously, with errors anchored to the offending byte range.
7. **Security visibility** — Shell expansion runs commands. The author must see which commands are about to run, which are blacklisted, which need approval, and what timeouts apply.
8. **Formatting** — Inline Post normalization (cleanup, heading levels) should be available on demand without leaving the editor.
9. **Preview** — Authors should be able to preview the fully composed document (all phases applied) without invoking the CLI.

## 3. Required LSP Capabilities

The following table maps each LSP capability to the DSL feature(s) that motivate it. Capability names follow LSP 3.17 conventions.

| LSP capability                                             | DSL features served                                                                                                                                                                                                                              | Required behaviour                                                                                                                                                                                                                                                                                                                                                                               |
|------------------------------------------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `textDocument/didOpen`, `didChange`, `didClose`, `didSave` | All.                                                                                                                                                                                                                                             | Incremental sync; maintain a Virtual File System keyed by URI; preserve byte→(line, character) tables for translating `pulldown-cmark` ranges.                                                                                                                                                                                                                                                   |
| `textDocument/publishDiagnostics`                          | Frontmatter parse, schema validation, expression parsing, condition DSL, directive parsing, transclusion resolution, cycle detection, depth limits, shell policy, shell timeouts, horizontal-rule attribute warnings.                            | Continuous publish on every doc change. Diagnostic source: `darkmatter`. Severity tiers: `Error` for structural failures (cycles, max depth, schema violations, shell denial), `Warning` for fail-fast=false fallbacks (downgraded set-override errors, unknown option keys, hr attribute fallbacks), `Information` for shell timeouts converted to empty strings.    |
| `textDocument/completion`                                  | Interpolation expressions, `ctx.*`, `env.*`, frontmatter paths, directive keywords, directive option keys, shell-block parameter keys, hr attribute keys/values, `replace:` keys (when authoring substitutions), schema-driven frontmatter keys. | Trigger characters: `{`, `.`, `:`, `=`, ` ` after `::`, `$` for `$schema`. Item kinds: `Variable` for FM/ctx/env paths, `Keyword` for directives, `Property` for option keys, `Value` for enum option values, `Constant` for ctx values. Completion item documentation: type, sample resolved value when available.                                                                              |
| `textDocument/hover`                                       | Interpolation expressions, transclusion targets, shell directives, frontmatter keys, hr attributes, schema-described keys.                                                                                                                       | For `{{ expr }}`: show parsed AST, current resolved value, resolution path (FM key, ctx, env). For `::file/::code/::url`: show resolved absolute path, character/byte size, transitive depth. For `::file-links`: show matched file count, target directory, and depth. For `::shell`: show effective command line, policy verdict, last cached output (if cache hit). For frontmatter keys: schema description and type. For a `$schema` value: the target's description, the first 10 lines of its definition, and where it resolves, or which locations were searched and why nothing resolved. For a `file(...)`-typed value: where it resolves, or whether the missing file is required at run time. For a body link to a Markdown document: its title, path, heading, and frontmatter summary (`excerpt`, `summary`, `description`, or `about`).                                                  |
| `textDocument/definition`                                  | Frontmatter path interpolation, transclusion and `::toc-linking` directives, `prologue`/`epilogue`.                                                                                                                                                          | `{{ user.email }}` → frontmatter location of `user.email`. `::file ./x.md` → file URI. `prologue: ./header.md` → file URI.                                                                                                                                                                                                                                                                       |
| `textDocument/declaration`                                 | Same as definition for transclusions; reserved for future "schema declares this key" jumps.                                                                                                                                                      | —                                                                                                                                                                                                                                                                                                                                                                                                |
| `textDocument/references`                                  | Frontmatter keys referenced by interpolation; transclusion targets.                                                                                                                                                                              | Forward and reverse: from a frontmatter key, list every `{{ … }}` referencing it; from a file, list every directive that transcludes it.                                                                                                                                                                                                                                                         |
| `textDocument/rename`                                      | Frontmatter keys; nested paths; `set.NAME=` overrides.                                                                                                                                                                                           | Rename across the whole workspace, traversing the dependency graph. Refuse rename when the new name shadows a `ctx.*`/`env.*` reserved root.                                                                                                                                                                                                                                                     |
| `textDocument/documentSymbol`                              | Markdown headings, `::block` regions, `::shell-block` regions, transclusion sites.                                                                                                                                                               | Hierarchical: headings as the spine; directives nested under their containing heading; option keys exposed as child symbols of their directive.                                                                                                                                                                                                                                                  |
| `workspace/symbol`                                         | Headings and directives across all open files.                                                                                                                                                                                                   | —                                                                                                                                                                                                                                                                                                                                                                                                |
| `textDocument/documentLink`                                | Transclusion targets (`::file`, `::code`, `::url`, `prologue`, `epilogue`, `::toc-linking`, `::file-links`); standard markdown links/images (delegated to base markdown logic).                                                                                  | Provide both target URI and a tooltip showing transclusion options (`when=`, `exclude=`, etc.).                                                                                                                                                                                                         
                                                                                          |
| `textDocument/codeLens`                                    | Transclusion sites; shell directives; page-block sites; schema-validated frontmatter.                                                                                                                                                            | "Compose preview", "Run with approval", "Cache hit/miss", "Skipped (when=false)", "Reference count: N".                                                                                                                                                                                                                                                                                          |
| `textDocument/inlayHint`                                   | Interpolation resolved values; ctx values; resolved transclusion target paths; resolved shell command stdout (truncated); page-block evaluation outcome.                                                                                         | Position hints at the closing `}}` of an expression, end of a directive line, after `::block` opening. Toggleable per category through configuration.                                                                                                                                                                                                                                            |
| `textDocument/codeAction`                                  | Schema gap fixing; shell approval; cycle/depth resolution; permissive `set=` recovery; horizontal-rule attribute correction; cleanup application; heading normalization; "extract section into transclusion" / "inline transclusion".            | Quick fixes for: missing required schema keys, unknown option keys (suggest closest), unapproved shell commands (open approval), invalid `set=` (downgrade flag), broken transclusion path (create-file action). Refactors: extract paragraph → new file + `::file`, inline `::file` content. Source actions: `darkmatter.cleanup`, `darkmatter.normalizeHeadings`, `darkmatter.composePreview`. |
| `textDocument/formatting`                                  | `md clean`'s cleanup transaction over the unsaved buffer: frontmatter repair plus body formatting under `style.markdown`, then workspace `formatting.markdown`, then the built-in defaults. | Implemented. One whole-document edit, or none when the buffer is already clean. When cleanup declines (`clean.fidelity-fallback`) or the frontmatter cannot be read, returns no edits and shows one `window/showMessage` warning naming the line and column. Never composes, executes, or fetches. Range and on-type formatting are not offered. |
| `textDocument/foldingRange`                                | YAML frontmatter, `::block`/`::end-block`, `::shell-block`/`::end-block`, transclusion directives spanning multiple lines, code fences.                                                                                                          | Fold by directive boundaries, not just blank lines.                                                                                                                                                                                                                                                                                                                                              |
| `textDocument/documentHighlight`                           | Block-pair matching (`::block`↔`::end-block`, `::shell-block`↔`::end-block`); frontmatter key ↔ interpolation usages; transclusion path ↔ other usages of the same path.                                                                         | Highlight matching pairs as the cursor moves between them.                                                                                                                                                                                                                                                                                                                                       |
| `textDocument/selectionRange`                              | Expression-aware selection: token → operand → operator → full expression → enclosing `{{ … }}` → enclosing line → enclosing block.                                                                                                               | —                                                                                                                                                                                                                                                                                                                                                                                                |
| `textDocument/semanticTokens`                              | Directive keywords, option keys, expression operators, ctx/env namespaces, frontmatter keys vs values, shell command bodies, horizontal-rule attribute blocks.                                                                                   | Token types: `keyword` (directives), `property` (options/frontmatter keys), `variable` (interpolation roots), `namespace` (`ctx`, `env`), `operator` (\`                                                                                                                                                                                                                                          |
| `textDocument/diagnostic` (pull diagnostics, 3.17)         | Same set as `publishDiagnostics`, for editors that prefer pull.                                                                                                                                                                                  | —                                                                                                                                                                                                                                                                                                                                                                                                |
| `workspace/willRenameFiles`, `didRenameFiles`              | Transclusion targets.                                                                                                                                                                                                                            | Auto-edit `::file`/`::code`/`::url`/`prologue`/`epilogue`/`::file-links` references when files are renamed in the editor.                                                                                                                                                                                                                                                                                       |
| `workspace/didChangeWatchedFiles`                          | Transclusion graph; schema files referenced by `$schema`; shell-policy files; package manifests, workspace files, and `.git/config` (drop cached file-resolution contexts).                                                                                                                                                          | Re-validate downstream documents when ancestors change on disk.                                                                                                                                                                                                                                                                                                                                  |
| `workspace/configuration`, `didChangeConfiguration`        | Schema mappings; cache directory; permissive flags (`--allow invalid-frontmatter-assignment`, `--allow reassigned-frontmatter-property`, `--allow shell-timeout`); inlay-hint categories.                      | Pull settings from the editor; hot-reload.                                                                                                                                                                                                                                                                                                                                                       |
| `workspace/executeCommand`                                 | Custom DSL operations beyond LSP standards.                                                                                                                                                                                                      | Required commands: `darkmatter.composePreview`, `darkmatter.renderTransclusion`, `darkmatter.approveShellCommand`, `darkmatter.runShellNow`, `darkmatter.invalidateCache`, `darkmatter.normalize`, `darkmatter.cleanup`, `darkmatter.graph` (open dependency-graph view), `darkmatter.toggleInlayCategory`.                                                                                      |
| `window/showMessage`, `showMessageRequest`, `logMessage`   | Shell approval prompts; first-run config diagnostics; schema fetch failures.                                                                                                                                                                     | Use `showMessageRequest` for the approve/deny flow on `::shell`.                                                                                                                                                                                                                                                                                                                                 |
| `window/workDoneProgress`                                  | Initial workspace scan; transitive graph build; remote `::url` fetches; shell command execution.                                                                                                                                                 | Required for responsive UX during long composes.                                                                                                                                                                                                                                                                                                                                                 |
| `textDocument/signatureHelp`                               | Helper function calls (`length(x)`, `number(x, fallback)`, `round(x, fallback)`); future user-defined helpers.                                                                                                                                   | Trigger characters: `(`, `,`. Show full signature, active parameter, return type, and a one-line example. Reuse the same docs surfaced by hover and completion-resolve.                                                                                                                                                                                                                          |
| `textDocument/linkedEditingRange`                          | Paired directive openers/closers: `::block`↔`::end-block`, `::shell-block`↔`::end-block`. Paired interpolation delimiters `{{ … }}`. Paired YAML flow-mapping braces in hr attribute blocks.                                                     | When the cursor is in one half of the pair, return the matching range so editors can synchronize edits (e.g., renaming the `name="…"` of a future labelled block).                                                                                                                                                                                                                               |
| `textDocument/onTypeFormatting`                            | Auto-close `}}` when `{{` is typed; auto-insert `::end-block` after a newly opened `::block`/`::shell-block` line; auto-indent option-key continuation; auto-close YAML flow `}` for hr attribute blocks.                                        | Trigger characters: `{`, `\n`, ` `, `}`. Behaviour must respect existing closers (no double-insertion) and must be toggleable via `darkmatter.editor.autoPair`.                                                                                                                                                                                                                                  |
| `textDocument/prepareRename`                               | Frontmatter keys, nested paths, transclusion targets, headings (when used as `exclude=` or anchor targets), shell-policy alias names.                                                                                                            | Required so editors can show the renameable token range and reject renames over reserved roots (`ctx`, `env`) before the user commits to a new name.                                                                                                                                                                                                                                             |
| `$/cancelRequest`                                          | Long-running operations: `darkmatter.composePreview`, `::url` fetches, `::shell`/`::shell-block` execution, full workspace re-validation, transitive graph rebuild.                                                                              | Every async operation must be cancellation-aware: drop work as soon as the client cancels and return `RequestCancelled` (`-32800`). Shell processes that have already started should be killed via `child.kill()` with their group.                                                                                                                                                              |
| `client/registerCapability`, `unregisterCapability`        | Schema-conditional capabilities (e.g., enabling stricter completion only when a `$schema` is bound); shell-policy-conditional capabilities (e.g., disabling `runShellNow` when no policy file is configured); preview-mode capability surfacing. | Register dynamically rather than hard-coding everything in `InitializeResult` so the editor only sees commands/code actions that will actually do something. Re-register on `didChangeConfiguration`.                                                                                                                                                                                            |
| `$/progress` partial results                               | `workspace/symbol`, `references`, `documentSymbol`, `workspace/diagnostic`.                                                                                                                                                                      | Stream large result sets so Quick Open / Find All References stays responsive on large workspaces.                                                                                                                                                                                                                                                                                               |

## 4. Feature → Capability Matrix

This matrix lists every individual Darkmatter feature and the LSP capabilities that must be implemented to support it end-to-end. "—" marks capabilities that do not apply.

### 4.1 Frontmatter

| Feature                              | Diagnostics                                                 | Completion                             | Hover                                   | Definition / References                       | Inlay                                 | Code Action                                           | Other                                 |
|--------------------------------------|-------------------------------------------------------------|----------------------------------------|-----------------------------------------|-----------------------------------------------|---------------------------------------|-------------------------------------------------------|---------------------------------------|
| YAML parse                           | parse errors with precise spans                             | YAML key/value scaffolding             | key documentation when schema available | —                                             | —                                     | "Convert flow ↔ block"                                | semantic tokens for keys/values       |
| `$schema` resolution                 | unreachable schema, invalid JSON Schema                     | schema URL completion (registry)       | value: target description, definition preview (≤10 lines), resolved path; or searched roots and the creation path | Definition → schema document, or its creation path when missing | —                                     | "Bind workspace schema for this folder"               | `didChangeWatchedFiles` for schema    |
| Schema validation                    | type/required/enum/pattern violations                       | schema-driven keys, enum values        | schema description for any key          | —                                             | hint with expected type next to value | "Add missing required key", "Coerce to expected type" | progress for big schemas              |
| `file(...)`-typed values             | invalid reference syntax; a missing file is not an editor diagnostic, even when `eager` | —                                      | value: where it resolves, or whether the missing file must exist at run time | Definition → target file                      | —                                     | —                                                     | document link                         |
| Frontmatter Interpolation            | unresolved expressions, parse errors                        | FM/ctx/env paths inside scalar literal | resolved value when known               | Definition → referenced FM key                | inlay showing resolved value          | —                                                     | semantic tokens inside scalar         |
| Frontmatter Shell Expansion `$(cmd)` | malformed substitution (hard error), policy denial, timeout | shell aliases from policy file         | policy verdict and command preview      | Definition → policy entry                     | inlay showing trimmed stdout          | "Approve command", "Add to whitelist"                 | `executeCommand: runShellNow`         |
| `replace:` map                       | non-scalar values (info), conflicting keys (warn)           | nothing (literal authoring)            | —                                       | References → every literal occurrence in body | —                                     | "Convert long replacement chain to interpolation"     | rename refactors literals across body |
| `prologue` / `epilogue`              | path missing, cycle, depth                                  | path completion                        | resolved path, file size                | Definition → file                             | —                                     | "Inline content", "Convert to `::file`"               | document link                         |
| `style.hr` defaults                  | unknown enum, unknown key                                   | enum values, attribute keys            | resolved style/color                    | —                                             | inlay color swatch when `color` set   | "Pick from palette"                                   | semantic tokens                       |
| `interpolate_code_blocks`            | type mismatch                                               | boolean                                | —                                       | —                                             | —                                     | —                                                     | —                                     |

Frontmatter coverage notes:

- The frontmatter model descends into **sequences**. Each list item is its own entry. Diagnostics, hover, completion, and navigation reach the keys and values inside list items (a lifecycle item's `when`, its `then`/`else` bodies, action operands, `proxy … with` values), and a schema problem inside an array ranges the failing element rather than the whole sequence. The synthetic item marker and index stay silent.
- Inside md's lifecycle event values (`initialize`, `composed`, `failed`, `cancelled`, `finalize`), every expression — a `{{ … }}` span at any depth, a `when` condition, or an expression-typed value — is validated, hovered, and completed with that event's binding view rather than the baseline's.
- Frontmatter **string scalars** are scanned for interpolation spans, but only on the surfaces a diagnostic owns. The nested-span rule applies only to Claudine's single-pass lifecycle values and predicates, never to mixed strings or arbitrary whole-value keys.
- Exact source projection exists only for untagged **plain, single-quoted, and double-quoted** scalars (plus literal `|` blocks for the nested-span rule). Folded `>` blocks, tagged scalars, and aliases keep the generic schema diagnostic or a whole-scalar range and are never given a fabricated expression range or an edit.

### 4.2 Page Blocks

| Feature                 | Diagnostics                                                                    | Completion                                        | Hover                           | Inlay                              | Code Action                                               | Other                                                                            |
|-------------------------|--------------------------------------------------------------------------------|---------------------------------------------------|---------------------------------|------------------------------------|-----------------------------------------------------------|----------------------------------------------------------------------------------|
| `::block when="<expr>"` | unmatched pairs, condition parse errors, undeclared properties (advisory)      | condition DSL identifiers (FM/ctx/env), operators | parsed AST + current evaluation | inlay `=> rendered` / `=> skipped` | "Wrap selection in block", "Remove block (keep contents)" | document highlight pairs `::block`↔`::end-block`, folding range, semantic tokens |
| Lazy child evaluation   | informational diag noting that children of a skipped parent were not evaluated | —                                                 | —                               | —                                  | —                                                         | —                                                                                |
| Code-fence protection   | none (informational)                                                           | —                                                 | —                               | —                                  | —                                                         | —                                                                                |

### 4.3 Interpolation

| Feature                             | Diagnostics                                                                      | Completion                                              | Hover                                                      | Definition / Refs                                               | Rename                  | Inlay                   | Code Action                                               |
|-------------------------------------|----------------------------------------------------------------------------------|---------------------------------------------------------|------------------------------------------------------------|-----------------------------------------------------------------|-------------------------|-------------------------|-----------------------------------------------------------|
| `{{ var }}` / `{{ a.b.c }}`         | undeclared document property (advisory), missing nested path, type mismatch in operations | every key in effective state, drill-down on `.`         | resolved value, resolution path, type                      | Def → FM site; Refs → every other `{{ … }}` using the same path | rename across workspace | resolved value          | "Move to fallback", "Wrap in ternary"                     |
| `ctx.*`                             | unknown ctx key                                                                  | full ctx catalogue                                      | description + sample value                                 | —                                                               | —                       | resolved value          | —                                                         |
| `env.*`                             | warn on missing env (non-fatal)                                                  | env names from a configurable allowlist (privacy guard) | resolved value (masked when name matches a secret pattern) | —                                                               | —                       | resolved value (masked) | "Inline current value (constant)"                         |
| Fallback `\|\|`                       | malformed chain                                                                  | —                                                       | first truthy operand                                       | —                                                               | —                       | resolved branch         | —                                                         |
| Ternary `?:`                        | malformed expression                                                             | —                                                       | parsed AST                                                 | —                                                               | —                       | resolved branch         | —                                                         |
| Comparisons                         | type mismatch warning                                                            | operators                                               | —                                                          | —                                                               | —                       | resolved boolean        | —                                                         |
| Helpers `length`, `number`, `round` | wrong arity, wrong type                                                          | function names + signatures                             | doc + return type                                          | —                                                               | —                       | resolved value          | —                                                         |
| Code-block opt-in                   | warn when `{{ }}` appears in fenced block but `interpolate_code_blocks` is false | —                                                       | —                                                          | —                                                               | —                       | —                       | "Enable `interpolate_code_blocks`", "Escape literal `{{`" |
| Nested `{{ }}` in a quoted literal  | `interpolate/not-allowed` on single-pass lifecycle values and predicates only, one per expression at its first nested span | — | — | — | — | — | "Rewrite with + concatenation" from a typed, versioned diagnostic payload; offered for plain, quoted, and literal-block scalars, not for folded or tagged scalars or a literal that spans lines |

Expression diagnostics follow one severity policy:

> A **warning** means the construct **might** be wrong. An **error** means it **will never work**.

| Code | Severity | Why |
|------|----------|-----|
| `expression/malformed`, schema-typed frontmatter value with exact projection | Error | The schema declares the value is an expression, so a parse failure never evaluates. |
| `expression/malformed`, document-body span | Warning | A body `{{ … }}` is only *inferred* to be an expression; it may be foreign template syntax. Authors can opt out with `\{{`. |
| `interpolate/undefined-untyped` or `condition/undefined-untyped` | Warning | Advisory: the undeclared document property is valid and `null` unless supplied at runtime. Inside a lifecycle stack of the document's host (md's, or a host's from its lifecycle artifact) the event's binding view declares `err` and `timing`; a global a host catalog declares (Claudine's `seq`, `loop`, `group`) is never reported. |
| `interpolate/undefined-untyped` or `condition/undefined-untyped` | Warning | Advisory: a member the value's known object type does not declare (`server.nmae` for `{ name: string }`) reads `null`. Checked in every branch and callback body, under both `expressions.strict` settings, and against the unresolved schema while its slots are pending; `md compose` reports only the reads it evaluates. Not checked in lifecycle stacks; there an `err.detail.<field>` (or `err.cause.detail.<field>`, or bracket `err.detail['<field>']`) read that the proven codes do not declare is `expression/unknown` instead. |
| `expression/unknown` | Error | The function catalog is closed, so compose fails on the call. |
| `expression/unknown` | Error | A dotted `current` read names a member the document's host does not have (`current.claudine_pidd`, or `current.claudine_pid` outside Claudine), so the read fails when it is evaluated. Bare `current` and the placeholder selectors `(current).x` and `current['x']` are never reported. |
| `expression/not-allowed` | Error | Inside a lifecycle stack of the document's host, the event declares the global unavailable (`err` in md's `composed` or Claudine's `start`), so the read fails when the stack runs. |
| `expression/unknown` | Warning | A string compared with a member of `err` is not a value that member can have. For `err.code` and `err.cause.code` that is a code outside the selected host's active surface. Built-in `md` and Claudine have closed inventories; completion offers only their active codes. `detail.reason: unknown_error_code` identifies the invalid selector, `detail.name` holds it, `detail.host_registered` says whether it was compared with the host's registered codes, and `detail.suggestion` names the nearest active code when one is close. For any other member that lists its values (`err.severity`, `err.type`, a guarded `err.detail.reason`) it is `detail.reason: unknown_event_value`, with the member as written in `detail.member`. An `err.detail.<field>` read that the codes a guard proves (or the event schema) do not declare is `expression/unknown` with `detail.reason: undeclared_event_member` and the read as written in `detail.name`; it reads `null`. Conditions on `type`, `subtype`, and `kind` narrow fields shared by reachable templates, independently for error and cause. External hosts retain their published code metadata and the open fallback when none is supplied. See [Error codes in a handler](darkmatter/docs/topics/lifecycle/host-artifact.md#error-codes-in-a-handler). |
| `expression/not-allowed` | Error | On a single-pass surface the braces are never interpolated, and Claudine refuses the document. |
| `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` | Error | Darkmatter's design-time call check proves no value of the argument's type can bind (or the argument count is wrong), so `md compose` rejects the document. |
| `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` | Warning | The argument may not convert to the parameter's type for some values; with `expressions.strict`, also an argument that may be `null` or whose type is unknown. |
| `lifecycle/unknown` | Warning | A root key is a lifecycle event only a registered host has, but that host does not identify the document, so the key is data here; the message names the host. |
| `lifecycle/invalid-value/duration` | Error | A `retry` or `resume` `delay` literal is not a positive duration (`"2 mins"`), so the host refuses the document; ranged at the `delay` key. |
| `integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown`, `integration/always-true`, `integration/ambiguous` | Warning | A registration cannot be used, or two registered hosts identify the document; analysis continues as `md`. |

The authoritative per-code list is [DMLS diagnostics — Severity](../../dmls/docs/diagnostics.md#severity). A new diagnostic takes its severity from this policy rather than from a neighboring code.

### 4.4 Shell Expansion (`::shell`)

| Feature                 | Diagnostics                                                     | Completion                        | Hover                                          | Definition          | Inlay          | Code Action                                             | Custom command                                             |
|-------------------------|-----------------------------------------------------------------|-----------------------------------|------------------------------------------------|---------------------|----------------|---------------------------------------------------------|------------------------------------------------------------|
| Single command          | malformed line, unapproved, blacklisted, timeout, non-zero exit | known shell aliases, common flags | resolved command, policy verdict, exit history | → policy file entry | trimmed stdout | "Approve", "Add to whitelist", "Convert to shell-block" | `darkmatter.runShellNow`, `darkmatter.approveShellCommand` |
| Approval flow           | —                                                               | —                                 | —                                              | —                   | —              | —                                                       | `window/showMessageRequest` for prompt                     |
| `--allow shell-timeout` | downgraded to warning when flag is on                           | —                                 | —                                              | —                   | "(timed out)"  | toggle the flag                                         | —                                                          |

### 4.5 Shell Blocks (`::shell-block`)

| Feature                                | Diagnostics                                                                   | Completion                                                                                                 | Hover                                         | Inlay                    | Code Action                                                       |
|----------------------------------------|-------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------------------|-----------------------------------------------|--------------------------|-------------------------------------------------------------------|
| Multi-line script                      | unmatched `::end-block`, missing line continuation, malformed key=value param | parameter keys (`when_error`, `when_exit_code`, `stderr_contains`, `timeout`), values for enum-like params | per-command policy verdict, total output size | per-line stdout snippets | "Split into separate `::shell` calls", "Add `when_error` handler" |
| Pre-execution policy check             | every command's verdict                                                       | —                                                                                                          | —                                             | —                        | "Approve all"                                                     |
| Partial-output preservation on failure | informational                                                                 | —                                                                                                          | error preview shows partial output            | —                        | —                                                                 |

### 4.6 Transclusion

| Feature                                        | Diagnostics                                                                                                | Completion                                                                                                                                              | Hover                                                       | Definition / Refs                                | Rename                         | Inlay                                                             | Code Action                                                                                                                        | Document Link |
|------------------------------------------------|------------------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------------------------|-------------------------------------------------------------|--------------------------------------------------|--------------------------------|-------------------------------------------------------------------|------------------------------------------------------------------------------------------------------------------------------------|---------------|
| `::file <path>`                                | missing file, cycle, depth exceeded, parse error in target                                                 | path completion (relative to current file), `when=`/`exclude=`/`replace=`/`set=`/`set.NAME=`/`quotation=`/`disclosure=` keys, enum values for `replace` | absolute path, file size, transitive depth, options summary | Def → file; Refs → every directive pointing here | rename via `willRenameFiles`   | resolved heading-level offset, post-merge effective state preview | "Inline content", "Replace with `::code`", "Add `when=` guard", "Move to `prologue`"                                               | yes           |
| `::code <path>`                                | missing file, unknown language inferred                                                                    | path completion, language hint                                                                                                                          | inferred language, byte size                                | Def → file                                       | rename target                  | first/last line preview                                           | "Switch to `::file`" if path is .md                                                                                                | yes           |
| `::url <uri>`                                  | fetch failure, unauthorised host (policy), TLS errors                                                      | URL templates from config                                                                                                                               | last-fetch status, cache age                                | —                                                | —                              | byte size, content-type                                           | "Snapshot to local file", "Add `when=`"                                                                                            | yes           |
| `::toc-linking <path>`                         | missing file, no headings                                                                                  | path completion, filter options                                                                                                                         | heading count from raw source                               | Def → file                                       | —                              | inlay listing top headings                                        | "Convert to `::file` with `exclude=`"                                                                                              | yes           |
| `prologue`, `epilogue`                         | same as `::file`                                                                                           | path completion                                                                                                                                         | resolved file                                               | Def → file                                       | rename target                  | content preview                                                   | "Convert to inline `::file`"                                                                                                       | yes           |
| `when=` on directives                          | condition parse errors, undeclared properties (advisory)                                                   | condition DSL identifiers, operators                                                                                                                    | parsed AST + evaluation                                     | —                                                | —                              | `=> included` / `=> skipped`                                      | —                                                                                                                                  | —             |
| `exclude="Heading"`                            | unknown heading in target                                                                                  | heading names from target                                                                                                                               | —                                                           | Def → that heading in target                     | —                              | —                                                                 | —                                                                                                                                  | —             |
| `set=<json5-object>`, `set.NAME=<json5-value>` | invalid JSON5, reassignment without permissive flag, type conflict with target schema, deferred set errors | property names from child's frontmatter, JSON5 value scaffolding                                                                                        | merged effective state for child after override             | Def → child's FM site                            | rename target across overrides | resolved override value                                           | "Enable `--allow invalid-frontmatter-assignment`", "Enable `--allow reassigned-frontmatter-property`", "Move to child frontmatter" | —             |
| `replace=parent\|child\|{…}`                     | invalid JSON5 map, conflicting modes                                                                       | enum + JSON5 map scaffold                                                                                                                               | resolved replacement map                                    | —                                                | —                              | merged effective replace map                                      | —                                                                                                                                  | —             |
| `quotation`, `disclosure`                      | malformed value                                                                                            | enum/string                                                                                                                                             | rendered wrapper preview                                    | —                                                | —                              | —                                                                 | "Toggle quotation/disclosure"                                                                                                      | —             |
| Cycle / max-depth                              | always hard errors with full ancestry chain                                                                | —                                                                                                                                                       | —                                                           | —                                                | —                              | —                                                                 | "Open dependency graph at this node"                                                                                               | —             |
| Heading re-leveling                            | warn on H6 overflow clamp                                                                                  | —                                                                                                                                                       | —                                                           | —                                                | —                              | resolved level offset                                             | —                                                                                                                                  | —             |

### 4.7 Other Body Constructs

| Feature                                                                 | Diagnostics                                            | Completion                  | Hover                         | Inlay         | Code Action                                      |
|-------------------------------------------------------------------------|--------------------------------------------------------|-----------------------------|-------------------------------|---------------|--------------------------------------------------|
| Horizontal-rule `---` with attributes                                   | unknown enum, unknown key, malformed YAML flow mapping | enum values, attribute keys | resolved style + color swatch | color swatch | "Pick from palette", "Move to `style.hr` frontmatter" |
| `YamlBlock` payloads (when authored as fenced YAML with a known marker) | YAML parse errors                                      | —                           | parsed structure preview      | —             | "Convert to typed schema"                        |

### 4.8 Standard Markdown Surface

Darkmatter is a CommonMark/GFM superset, so the LSP must also cover the base Markdown features. These are independent of any DSL directive and apply to every document.

| Feature                                       | Diagnostics                                                                                       | Completion                                                | Hover                                          | Definition / References                                       | Code Action                                          | Other                                                      |
|-----------------------------------------------|---------------------------------------------------------------------------------------------------|-----------------------------------------------------------|------------------------------------------------|---------------------------------------------------------------|------------------------------------------------------|------------------------------------------------------------|
| Inline link `[text](path)` / image `![](…)`   | broken file path, broken `#anchor`, dangling reference-style `[ref]: …`                           | path completion (relative to current file)                | resolved target; for a Markdown document, its title, heading, and frontmatter summary | Def → file or heading; Refs → every link/image to the target  | "Convert to `::file`", "Convert image to `::code`"   | `documentLink` carries the URI                             |
| Inline anchor `[text](#heading)`              | unknown heading, ambiguous heading                                                                | every heading slug in the current document plus targets   | resolved heading text + slug                   | Def → heading line                                            | "Promote to `::toc-linking`"                         | document highlight pairs link ↔ heading                    |
| Reference-style links `[ref]: target`         | duplicate label, unused label, undefined reference                                                | label name when typing `[ref]`                            | resolved target                                | Def → label definition; Refs → every `[ref]` consumer         | "Inline reference", "Convert to inline link"         | rename ref labels across file                              |
| Headings `#` / `##` / …                       | duplicate slug, level skip (`H1` → `H3`), missing `H1`, `H6` overflow (also flagged by re-level)  | none (free-form text)                                     | computed slug + transclusion-safe level offset | Refs → `exclude=`, `[…](#slug)`, `::toc-linking` consumers    | "Renumber sub-tree", "Add anchor"                    | document symbols, folding, semantic tokens                 |
| Code fences with language tag                 | unknown language tag (info), interpolation inside fence without opt-in (warn — see §4.3)          | language identifiers from registered grammars             | language name, syntect theme used              | —                                                             | "Enable `interpolate_code_blocks`", "Inline code"    | folding, semantic tokens (delegated to embedded — see §4.9)|
| Tables (GFM)                                  | malformed alignment row, column count mismatch                                                    | alignment markers (`:--`, `:-:`, `--:`)                   | column count summary                           | —                                                             | "Format table", "Convert to YAML frontmatter"        | folding per row group                                      |
| Task lists `- [ ]` / `- [x]`                  | malformed marker                                                                                  | task marker                                               | —                                              | —                                                             | "Toggle task state"                                  | document symbols (when configured)                         |
| Footnotes (GFM)                               | undefined footnote, unused footnote                                                               | footnote label                                            | resolved footnote body                         | Def → footnote body; Refs → every `[^foot]` consumer          | "Inline footnote"                                    | rename footnote labels                                     |

### 4.9 Embedded Language Support

Code fences with a recognized language tag (`rust`, `ts`, `python`, `bash`, `yaml`, `json`, `toml`, `mermaid`, …) are first-class authoring surfaces. The LSP should provide tiered support without becoming a polyglot server itself.

| Tier  | Strategy                                                                                                                                 | Scope                                                                                                              |
|-------|------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------------------------|
| **0** | Treat the fence body as opaque text. Highlight via `syntect` semantic tokens; fold the fence; surface the language tag in hover.         | Default. Always available.                                                                                         |
| **1** | Parse the body with the embedded grammar (e.g., `serde_yaml_ng` for `yaml`, `serde_json` for `json`, `toml` for `toml`).                 | Diagnostics for parse errors anchored back to fence-body offsets. Required for `yaml`, `json`, `toml`, `json5`.    |
| **2** | Forward LSP requests to a sidecar language server keyed by language tag, translating ranges between virtual document and host document. | Optional, opt-in via `darkmatter.embedded.<lang>.server`. Driven by `workspace/configuration` and dynamic registration.|

`mermaid` fences should additionally surface a code lens to render the diagram via `executeCommand: darkmatter.previewMermaid`, which delegates to `biscuit-visualized`.

### 4.10 Cleanup & Normalization (Inline Post)

| Feature                                 | Capability                                                                                               |
|-----------------------------------------|----------------------------------------------------------------------------------------------------------|
| Cleanup (`style.markdown` rules, frontmatter repair) | `textDocument/formatting` (implemented; whole document only, may decline with a warning). `executeCommand: darkmatter.cleanup` is proposed. |
| Normalization (heading levels)          | `executeCommand: darkmatter.normalizeHeadings`, source action surfaced in code actions.                  |
| Compose preview                         | `executeCommand: darkmatter.composePreview` returning the fully-composed text + `ComposeReport` summary. |
| Migrate deprecated syntax               | `source.fixAll.darkmatter.migrate` source action that rewrites superseded directive forms in place.       |

### 4.11 Schema Slots (implemented)

A schema can take values from data with a `{{ … }}` [slot](../topics/schemas/schema-slots.md), for example `os: enum({{ load_data("../os.yaml", "string[]") }})`. The editor shows those values in completion, hover, and diagnostics without ever making you wait for them or asking you anything: **no request resolves a slot or reads what it names.** Every request is answered from the last resolution kept in memory, and a background slot worker does the resolving after an open, an edit, or a change to something a resolution read (see [Schema slot worker](./architecture.md#schema-slot-worker)).

| State | Diagnostics | Completion and hover |
|---|---|---|
| not resolved yet (just opened) | `dm.schema.slot_pending` (information) at the slot; the frontmatter is not judged | the template's literal parts, marked pending: `enum(Haiku, {{ … }})` offers `Haiku` |
| resolved | ordinary schema diagnostics against the loaded values | the loaded values |
| refreshing after an input changed | the last verdict, plus one `dm.schema.slot_pending` (information) | the last values, marked stale |
| a read needs approval | `schema/not-approved/non-interactive` (warning) at the slot, with quick fixes | the template's literal parts, marked pending |
| a slot failed | the slot's classification, such as `schema/invalid-type`, `data/malformed`, or `expression/runaway`, as an error | the template's literal parts, marked pending |

"Marked" means each completion item's `detail` ends with the note
(*Schema slots stale: refreshing; shown from their last resolution.* or
*Schema slots pending: only the schema's literal parts are known.*), and
hover ends with the same note in italics. The hover of a body `{{ … }}`
expression, which describes the schema's values, is marked too, and an
*Add required key* quick fix whose inserted value comes from the schema
names the note in its title. Labels, inserted text, and the order of
completion items are the same as they would be unmarked.

A template that did not resolve is never validated against, so a schema missing its loaded values never makes a document look valid.

**Approving a read.** Each approval an approval-required diagnostic offers is a quick fix (an LSP code action the editor lists on the diagnostic), titled like *Allow schema slots to read file /repo/data/os.yaml for this session* or *Always allow schema slots to read file /repo/data/os.yaml*. There is no folder, site, or "always deny" quick fix. A quick fix runs a workspace command rather than editing the document. The server advertises two commands in its `initialize` result (`executeCommandProvider`, the list of commands an editor may ask the server to run):

| Command | Argument | What it does |
|---|---|---|
| `dmls.grantSlotRead` | one object: `{ "decision": "allow"\|"deny", "kind": "file"\|"url", "target": "…", "scope": "once"\|"persisted" }` | `once` keeps the approval (or a deny) in the server's memory until it exits; `persisted` (an `allow` of a `file` only) saves the file to the user's `permissions.file-read`, as the terminal prompt's [always allow](../topics/schemas/schema-slots.md#prompts) does, and also keeps it for this session; when it cannot be saved it still applies for the session |
| `dmls.refreshSchemaSlots` | none | resolves every open document's slots again, approving nothing |

Either command, and any configuration change (`workspace/didChangeConfiguration`), marks every resolution stale and re-publishes diagnostics, because a slot may read the environment, which no file event reports. The resolution itself runs on the worker, so the command answers without waiting for it.

The full behavior, including what refreshes a resolution and the editor's smaller work allowance per slot, is in [Schema Slots: In the editor](../topics/schemas/schema-slots.md#in-the-editor).

### 4.12 Observed `load_data` Properties (implemented)

A top-level frontmatter property whose whole value is one `{{ … }}` calling `load_data` without a contract, such as `people: "{{ load_data('people.yaml') }}"`, has a type only its data can tell. The slot worker evaluates such a property in the background, under the same approvals as a slot read and without asking anything, and the editor uses the value it observed:

| Capability | What the observed value adds |
|---|---|
| Diagnostics | the property is judged against the schema as `md compose` judges it; a failure is an error at the `{{ … }}`, with `relatedInformation` and `data.user_event.detail.data_location` point into the data file for a direct load. A missing local data file reports a `transclude/missing-file` warning. |
| Completion | members from the loaded data, for example after `i.` in `{{ map(load_data('people.yaml'), i => i.) }}` |
| Hover | a bounded preview of the observed value after the declared type |

A local read must be pre-approved by `permissions.file-read` or approved in the session, and a URL is answered only from a fresh entry of the transport cache, never fetched. A property that cannot be evaluated is pending and gets no verdict, and a stale observation is withheld until its refresh installs. The full behavior is in [Schema Slots: Observed properties](../topics/schemas/schema-slots.md#observed-properties).

## 5. Cross-Cutting Requirements

### 5.1 Performance / Latency Budgets

- Every DSL feature above must keep keystroke latency under ~50 ms on typical documents. This rules out a pure batch recompose on every `didChange`.
- The server should cache parse/AST/effective-state per URI and invalidate transitively along the dependency graph. Cache hits should also propagate to inlay hints (`Cache hit` lens) and shell directives (skip execution if hash matches and policy permits).
- Long operations (`::url`, `::shell`, full graph rebuild) must be reported via `window/workDoneProgress` so the editor stays responsive.

### 5.2 Configuration Surface

The server needs editor-side configuration for:

- `darkmatter.schemas` — per-glob `$schema` defaults
- shell policy is not an editor setting: it is the `permissions.shell-commands` of `~/.darkmatter.yaml` and `{repo}/.darkmatter.yaml` (see [Configuration](../topics/configuration.md)); the former `shell.policy_path` is retired
- `darkmatter.shell.allowTimeout` — boolean (matches `--allow shell-timeout`)
- `darkmatter.frontmatterOverrides.allowInvalid` — matches `--allow invalid-frontmatter-assignment`
- `darkmatter.frontmatterOverrides.allowReassigned` — matches `--allow reassigned-frontmatter-property`
- `darkmatter.cache.directory`
- `darkmatter.inlay.{interpolation, ctx, env, transclusion, shell, pageBlock}` — per-category toggles
- `darkmatter.env.allowList` / `darkmatter.env.secretPatterns` — control which `env.*` values are exposed in hovers/inlay hints
- `darkmatter.compose.failFast`
- `darkmatter.transclusion.maxDepth`

### 5.3 Security Posture

- `::shell`, `::shell-block`, and frontmatter `$(…)` MUST never execute silently from the LSP. Default mode is "preview only"; execution requires explicit user approval surfaced via `window/showMessageRequest` or a code action.
- `env.*` values shown in hovers/inlay hints MUST be filterable via secret-name patterns (e.g., `*_TOKEN`, `*_KEY`, `*_SECRET`).
- `::url` fetches MUST honour an allowlist of hosts and a kill-switch in configuration.

### 5.4 Diagnostics Anchoring

Every diagnostic must carry a precise byte range that can be translated to LSP `Range`. Concrete anchoring requirements:

- Frontmatter schema errors → byte range of the offending key/value pair inside the YAML block (achievable via a position-aware YAML parse pass keyed by the JSON Pointer that `jsonschema` returns).
- Expression errors → byte range from `{{` to `}}` plus a sub-range when a single token is at fault.
- Directive errors → range covering only the offending option (`when=…`) when possible, falling back to the full directive line.
- Block-pair errors → range from the unmatched opening to end-of-document, with a "related information" link to the unmatched closer (or vice versa).
- Transclusion errors → range covering only the path string, with related information for cycle ancestry chains.

### 5.5 Telemetry / Reporting

The `ComposeReport` already produced by the library should be projected into the editor UI:

- A `darkmatter.composePreview` execute-command result returns the report alongside composed text.
- A `Compose Status` virtual document (or webview) shows aggregate counts (`replacements_applied`, `interpolations_applied`, `transclusions_applied`, `shell_expansions_applied`, …) and warnings.

### 5.6 Cancellation & Long-Running Work

LSP requests can be cancelled by the client at any time via `$/cancelRequest`. Every async path must honour cancellation:

- Compose runs check a `CancellationToken` between phases and between transclusion siblings.
- `::url` fetches are aborted via `reqwest`'s cancellation; partial bodies are dropped.
- `::shell` / `::shell-block` processes are killed (process-group level) when the request that initiated them is cancelled.
- Cancelled requests return `RequestCancelled` (`-32800`); they do not surface as user-visible errors.
- Cached results from a cancelled-but-completed compose are still committed to the cache so the next request benefits.

### 5.7 Capability Negotiation Strategy

The server should not advertise everything statically. Use dynamic registration to keep the editor's UI honest:

- Static capabilities: textDocumentSync, hover, completion, definition, references, document/workspace symbols, formatting, folding, semantic tokens, document links, code lens, inlay hints.
- Dynamically registered: `executeCommand` entries gated on configuration (e.g., `darkmatter.runShellNow` only when a shell policy is bound), schema-driven completion when a `$schema` resolves, embedded-language delegation when a sidecar server is configured.
- Re-evaluate registration on `workspace/didChangeConfiguration` and on `workspace/didChangeWatchedFiles` for policy/schema files.

## 6. Capability Summary (initialize result)

Concretely, the server should advertise the following in its `InitializeResult.capabilities`:

```json
{
  "textDocumentSync": { "openClose": true, "change": "Incremental", "save": { "includeText": false } },
  "completionProvider": { "triggerCharacters": ["{", ".", ":", "=", " ", "$", "(", ","], "resolveProvider": true },
  "signatureHelpProvider": { "triggerCharacters": ["(", ","], "retriggerCharacters": [","] },
  "hoverProvider": true,
  "definitionProvider": true,
  "declarationProvider": true,
  "referencesProvider": true,
  "renameProvider": { "prepareProvider": true },
  "documentSymbolProvider": true,
  "workspaceSymbolProvider": true,
  "documentLinkProvider": { "resolveProvider": true },
  "codeLensProvider": { "resolveProvider": true },
  "inlayHintProvider": { "resolveProvider": true },
  "codeActionProvider": {
    "codeActionKinds": [
      "quickfix",
      "refactor.extract",
      "refactor.inline",
      "refactor.rewrite",
      "source.fixAll.darkmatter",
      "source.fixAll.darkmatter.migrate",
      "source.organizeImports"
    ],
    "resolveProvider": true
  },
  "documentFormattingProvider": true,
  "documentRangeFormattingProvider": true,
  "documentOnTypeFormattingProvider": { "firstTriggerCharacter": "{", "moreTriggerCharacter": ["\n", "}", " "] },
  "foldingRangeProvider": true,
  "documentHighlightProvider": true,
  "linkedEditingRangeProvider": true,
  "selectionRangeProvider": true,
  "semanticTokensProvider": { "legend": { "...": "..." }, "full": true, "range": true },
  "diagnosticProvider": { "interFileDependencies": true, "workspaceDiagnostics": true },
  "executeCommandProvider": {
    "commands": [
      "darkmatter.composePreview",
      "darkmatter.renderTransclusion",
      "darkmatter.approveShellCommand",
      "darkmatter.runShellNow",
      "darkmatter.invalidateCache",
      "darkmatter.cleanup",
      "darkmatter.normalizeHeadings",
      "darkmatter.graph",
      "darkmatter.toggleInlayCategory",
      "darkmatter.previewMermaid",
      "darkmatter.migrateSyntax"
    ]
  },
  "workspace": {
    "workspaceFolders": { "supported": true, "changeNotifications": true },
    "fileOperations": {
      "willRename": { "filters": [{ "pattern": { "glob": "**/*.md" } }] },
      "didRename": { "filters": [{ "pattern": { "glob": "**/*.md" } }] }
    }
  }
}
```

## 7. Implementation Priority

Mapping the [generic Markdown-DSL high-value features](../../../.claude/skills/lsp/features.md#high-value-lsp-features-for-a-markdown-derived-language) (priorities 1–11) onto Darkmatter's surface, and grouping into delivery tiers:

| Tier | Goal                       | Capabilities                                                                                                                                                                                                                                                                                            | Maps to features.md priority |
|------|----------------------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|------------------------------|
| **P0** | Authoring is not painful | Diagnostics (frontmatter parse, expression parse, directive parse, transclusion path missing, cycle, depth); document symbols; folding; semantic tokens; path completion; hover (resolved value, target path); document links.                                                                          | 1, 6, 7, 8, 9                |
| **P1** | Authoring is correct     | Schema-aware frontmatter completion + validation; full interpolation completion (FM/ctx/env paths, helper signatures); directive option-key completion; condition DSL completion; quick fixes (missing required keys, unknown option, broken path); rename across workspace; references.                | 2, 3, 4, 10, 11              |
| **P2** | Authoring is delightful  | Inlay hints (resolved values, transclusion outcomes, shell stdout); code lens (compose preview, run/approve, cache state); compose preview virtual document; mermaid preview; code actions for refactors (extract/inline transclusion, convert directive forms); migrate-deprecated-syntax source action.| (extends 4, 8, 10)           |
| **P3** | Server is production-grade | Full cancellation; dynamic capability registration; embedded-language delegation tier 2; partial-result streaming for workspace symbols/references; pull diagnostics; progress for long composes; secret-pattern masking; URL allowlist enforcement.                                                    | (cross-cutting)              |

This sequencing lets the server be useful after P0, schema-aware after P1, and only then takes on the heavier UX/refactor and infrastructure work.

## 8. Out of Scope (Explicit Non-Goals)

The following LSP features from `features.md` are deliberately not part of the Darkmatter LSP surface, with rationale:

| Feature                          | Rationale                                                                                                                                       |
|----------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------|
| Go to type definition            | The DSL has no static type system distinct from value resolution; hover already shows the inferred type of an expression.                       |
| Go to implementation             | No interface/trait equivalent. The closest analogue (transclusion) is already covered by definition + references.                               |
| Type hierarchy                   | No type system to walk.                                                                                                                         |
| Call hierarchy                   | Replaced by the explicit `darkmatter.graph` dependency-graph view, which is a richer fit for transclusion-style "calls".                        |
| Inline values                    | Debugger-only feature; documents are not stepped through.                                                                                       |
| Monikers                         | Cross-tool symbol indexing (LSIF/SCIP) is not currently a target; revisit if Darkmatter content is ever indexed by Sourcegraph-like tools.      |
| Notebook documents               | Darkmatter is file-oriented; no notebook host is planned.                                                                                       |
| Auto-imports                     | There is nothing analogous to import; closest equivalent ("auto-add missing FM key on undefined `{{ x }}`") is delivered as a quick-fix instead.|
| Organize imports (literal)       | Repurposed: `source.organizeImports` is reserved for "sort frontmatter keys / consolidate `replace:` map" if the user opts in.                  |

## 9. Gaps & Open Questions

These items are not yet decided and warrant follow-up before implementation begins:

1. **Schema discovery rules.** Should `$schema` in frontmatter take precedence over editor-level `darkmatter.schemas` glob mappings, or vice versa? What is the precedence relative to the JSON Schema `$ref` registry?
2. **Approval persistence.** Are approved shell commands cached per-workspace, per-user, or both? How does this map onto the existing `compose::cache` module?
3. **Environment variable exposure.** Should the LSP read `env.*` directly, or proxy through a per-workspace allowlist file? Default secret patterns?
4. **`::url` semantics.** Is `::url` always cached? Does the LSP fetch on `didOpen`, on demand, or only on explicit user action?
5. **Permissive-flag UX.** Should `--allow invalid-frontmatter-assignment` and `--allow reassigned-frontmatter-property` be per-document directives, per-workspace settings, or both?
6. **Multi-root workspaces.** How are dependency graphs scoped across workspace folders? Are `::file` references allowed to cross folder boundaries?
7. **Live preview.** Is there an editor-agnostic mechanism (e.g., a `darkmatter.composePreview` virtual document URI) that all clients can render, or do we ship per-editor preview UI?
8. **Telemetry surface.** Should `ComposeReport` warnings appear as diagnostics, as a separate virtual document, or both?

These questions feed directly into the next planning phase and should be resolved before the protocol-level design (which library, which graph layout, etc.) is locked in.
