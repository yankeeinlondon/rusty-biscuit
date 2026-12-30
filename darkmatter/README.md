---
hash: ef46db3751d8e999-6078bbc7cf08892c
last_updated: 2026-11-06
---
# Darkmatter

<img src="../assets/darkmatter.png" style="width: 250px" />

- [Compose](./docs/topics/what-is-composition.md) documents together dynamically
    - Export readable Markdown with portable file links and locate [composition warnings and errors](./docs/errors/composition-problems.md)
    - List documents with [`::file-links`](./docs/inline/file-links.md), using directory context labels and terminal-aware icons
- Transform expression collections with [inline callbacks](./docs/topics/darkmatter-expressions.md#inline-collection-callbacks), such as `map(people, p => p.name)` and `filter(people, p -> p.active)`
- [Load data files](./docs/topics/loading-data.md) (YAML, JSON, JSON Lines, CSV, TSV, TOML, JSON5) into an expression, checked against a type in the call (`load_data("hosts.csv", "{ name: string, port: number }[]")`) or by the schema of the frontmatter property that receives it:

  ```yaml
  hosts: "{{ load_data('hosts.csv') }}"
  ```

    - Write rosters as [list documents](./docs/topics/list-documents.md) (`kind: list`): `load_data` returns their rows with template defaults, generated IDs, and per-row `$state` checks applied
- Render to [multiple output formats](./docs/topics/output-formats.md)
    - Render [focused terminal code excerpts](./docs/topics/code-blocks.md) with source line numbers and gap markers in one panel
- Run [lifecycle events](./docs/topics/lifecycle/index.md) (`initialize`, `composed`, `failed`, `cancelled`, `finalize`) from a document's frontmatter around `md compose`, with actions written as mappings or as [calls](./docs/topics/lifecycle/index.md#writing-an-action-as-a-call) such as `set_frontmatter(spec, 'status', 'ready')`, including an [`edit`](./docs/topics/lifecycle/index.md#editing-a-file-edit) action that pauses the run while you write a file in your editor
- Compose supports body `::shell` expansion, `::shell-block` / `::end-block` multi-command blocks, and top-level frontmatter `$(...)` shell expansion with shared approval and timeout controls
- [Shell approval](./docs/inline/preflight-checks.md) supports exact commands and
  reusable typed shapes, such as:

  ```text
  template ls {{ string }}/build
  ```

  Shape-approved commands validate each value and pass its containing word as
  one argument directly to the program; missing values stop composition.
  Section targets must be known before approval.
- YAML frontmatter rejects duplicate keys at every mapping depth; explicit
  document merges continue to use their selected conflict strategy
- [Frontmatter](./docs/topics/frontmatter.md) keeps the key order you wrote at
  every depth, through edits, merges, and [transclusion](./docs/topics/frontmatter-recursion.md);
  the semantic `md hash` ignores key order
- Keep selected frontmatter local with `isolated`. For example,
  `audience: string(isolated)` lets a parent retain its own audience
  when it [includes a child document](./docs/transclusion/fm-transclusion.md#which-values-an-included-document-inherits).
- Validate frontmatter against a [schema](./docs/topics/schemas/definition.md); each problem points at the [offending YAML node](./docs/topics/schemas/definition.md#problem-locations), however deeply nested, and shows the lines you wrote:

  ```text
  - ✗ the document plan.md failed schema validation:
      - start/0/then/1 Additional properties are not allowed ('sya' was unexpected)
          hint: did you mean `say`?
        ▶       - sya: goodbye
                  ^^^^^^^^^^^^
  ```

  Spelling hints use the authored object's available fields. See [Schema validation](./docs/cli/schema.md).

  Schemas are written in the compact [SimplifiedSchema](../simplified-schema/docs/topics/language/types.md#types) grammar. Its types cover text (`string`, `email`, `url`, dates and times), numbers and booleans, files, `enum` and `literal` values, objects, tuples, and unions (`string | number`), content formats (`yaml`, `json`, `expression`, and `shell` for a shell command that is never run), `alphanumeric` for ASCII identifiers with options such as `allow-dashes`, and `unknown` (alias `any`) and `null` for values that may be anything or must be absent. `md schema about` prints the full vocabulary.

  A value that converts to its declared type without changing its meaning is converted (`"4"` against `number` becomes `4`), and [expression functions](./docs/topics/darkmatter-expressions.md#functions) bind their arguments by the same [rules](../simplified-schema/docs/topics/conversion.md#type-coercion). Before composing, Darkmatter rejects a document whose calls its declared types prove can never work, such as `min(flag, 5)` with `flag: boolean(required)`; see [Call Check](./docs/inline/call-check.md).

  Guards narrow what a region may hold: inside `::block when="is_number(count)"` or `count ? min(count, 5) : 0`, `count` is known to be a number, and the call check, shell pre-flight, and DMLS all read the same facts without evaluating anything; see [What a Guard Proves](./docs/topics/darkmatter-expressions.md#what-a-guard-proves). Hosts such as Claudine can add their own [expression functions](./docs/topics/host-functions.md), which get the same checks.

- Validate whole `.yaml`/`.yml` documents too: a document is judged by the `kind: yaml-schema` definition that claims its `kind` (including `kind: expression-schema` and `kind: mutation-schema` callable catalogs, which share Darkmatter's catalog checks), or else by its root `$schema`, with `md schema validate` and in the editor. Expression catalog keys must work as call names. Overload sequences support YAML anchors and aliases, and conflicts report both declarations. See [YAML documents](./docs/topics/schemas/definition.md#yaml-documents)

- One set of [policy verbs](./docs/cli/policy.md) on every command: `--allow <id|all>` to recover from a known problem, `--deny <id|all>` to make diagnostics blocking (for example `md compose doc.md --deny all` in CI), and `--disable <id>` to turn a feature off
- Recover a missing inclusion with `md compose doc.md --allow missing-transclusions`. The report keeps one finding per inclusion. [Compose reporting](./docs/cli/compose.md#reporting)
- Include a file only when it exists, with a guard that is decided before the target is read, while shell approval still sees every child. [Conditional Transclusion](./docs/transclusion/block-transclusion.md#conditional-transclusion)

  ```md
  ::file "{{ focus }}" when="focus && file_exists(focus)"
  ```

- An empty composed document warns and suggests where to supply text. [Empty body diagnostics](./docs/errors/composition-problems.md#an-empty-body-warns)
- One [`--output` and `--width`](./docs/cli/output-and-width.md) on every command: print for a person (`terminal`, `plain`, `markdown`, `markdown-plus`, `html`) or as [data](./docs/cli/data-contracts.md) (`json`, `json5`, `yaml`, `toml`). For example, `md compose --output json` prints one value with the outcome, every diagnostic (with the same codes and positions the editor shows), and the composed document

- Keep file-read, shell, and network [permissions](./docs/topics/permissions.md) in one [configuration file](./docs/topics/configuration.md); `md init` writes `~/.darkmatter.yaml` with every default ([`md init`](./docs/cli/init.md))
- Report on [differences/changes](./docs/topics/delta.md), TOC, graph dependencies, and more
- Provides shell auto-completions in the terminal (bash, elvish, fish, powershell, zsh) and the [DMLS language server](./dmls/README.md) in an editor, with [schema validation for Markdown and registered data documents](./docs/topics/schemas/dmls-schema-support.md).

Classified problems share slash-separated codes, prepared messages and typed
detail across machine reports, lifecycle handlers and human entries. See
[the user-event contract](darkmatter/docs/errors/user-events.md) for report
migration, templates and exact or family conditions. Use `md --timestamps`
to show local occurrence time on human entries.

## Packages

For details, choose one or more of the packages in this package area.

| Type                           | Package &nbsp;&nbsp;&nbsp; | Description                                                                                                                                                                                               |
| ------------------------------ | -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [**Library**](./lib/README.md) | `darkmatter`               | Core library; follow the link for a much deeper functional and technical overview of what Darkmatter provides                                                                                             |
| [**CLI**](./cli/README.md)     | `darkmatter-cli`           | The Darkmatter CLI (binary: `md`); follow the link for what it does, how to install it, a few examples, and the links into each command's reference |
| [**LSP**](./dmls/README.md)    | `dmls`                     | The Darkmatter Language Server (binary: `dmls`); LSP 3.17 over stdio for Markdown + the Darkmatter DSL — schema-aware frontmatter, wiki links, navigation, diagnostics, rename, formatting, semantic tokens |
| **Zed maintenance CLI**        | `zed-dmls-cli`             | Stages the DMLS Zed extension outside worktrees and diagnoses the native binary, dev-extension registration, manifest, and recent Zed log evidence (binary: `zed-dmls`)                       |

## Prebuilt binaries (planned)

Prebuilt `md` and `dmls` binaries for macOS and Linux (archives, a shell installer, Homebrew, and cargo-binstall) are **planned**; see [Distributing prebuilt binaries](../docs/distribution.md).

## Testing

Run package-area checks from `darkmatter/`:

```sh
just test
just lint
just doctest
just test-l2       # real terminal/editor resources
just test-browser  # headless browser protocol
just test-optional-shells  # fish and Elvish script loads; needs both shells, never run by CI
```

Deterministic L1 tests that execute `md` use the per-test
`CliProcessFixture` in `cli/tests/common/fixture.rs`. It pins disposable
CWD/home/config/cache state, Git and rendering inputs, and a portable minimal
PATH. Tests needing a real tool or a fixture-built repository use the named
builder escapes; they do not restore ambient state on the returned command.
`cli/tests/l1/spawn_site_guard.rs` rejects raw `md` spawns, post-build isolation
bypasses, and stale migration exemptions.

L2 and browser tests stay on their canonical recipes because those recipes own
resource setup and cleanup. L3 remains explicit opt-in because it can inject
host OS input and take focus.

## Documentation

- to get details on the **Composition Pipeline** in Darkmatter read: [Darkmatter Composition Pipeline](./docs/darkmatter-compose-pipeline.md)
- to get details on the **Rendering Pipeline** in Darkmatter read: [Darkmatter Render Pipeline](./docs/darkmatter-rendering-pipeline.md)
- for more information on how to use CLI read: [Darkmatter CLI](./docs/cli/index.md)
- to repeat or select content from arrays and objects read: [Map Directive](./docs/inline/map.md), [Filter Directive](./docs/inline/filter.md), and [Iterables](./docs/iterables.md)
- for shell expansion details read: [Body Shell Expansion](./docs/inline/shell-expansion.md), [Shell Blocks](./docs/inline/shell-blocks.md), and [Frontmatter Shell Expansion](./docs/inline/fm-shell-expansion.md)
- Other topics you may be interested in:
    - [What is Composition?](./docs/topics/what-is-composition.md)
    - [Transclusion](./docs/topics/transclusion.md)
    - [Loading Data](./docs/topics/loading-data.md) — `load_data(file, as?, options?)`: formats, optional contracts and destination typing, read options (format, delimiter, CSV column names), CSV rows, optional files, and failures that point into the data file
    - [List Documents](./docs/topics/list-documents.md) — `kind: list` files whose rows `load_data` renders: templates, generated fields, caller requirements, host list kinds, and classified failures such as `list/invalid-type`
    - [Frontmatter](./docs/topics/frontmatter.md) and [Frontmatter and Recursion](./docs/topics/frontmatter-recursion.md) — parsing, key order, merges, and what a transcluded child inherits
    - [Editing Plain YAML Files](./docs/topics/yaml-editing.md) — the library's in-place, comment-preserving edits of a whole `.yaml` file
    - [Configuration Files](./docs/topics/configuration.md) — `~/.darkmatter.yaml` and the repository's `.darkmatter.yaml`: settings, schema defaults, and loading a `ConfigSnapshot`
    - [Permissions](./docs/topics/permissions.md) — the `file-read`, `shell-commands`, and `network` policies, how the user and repository scopes combine, and current-run approvals
    - [Host Registration](./docs/topics/host-registration.md) — how a host such as Claudine publishes a digest-checked format 3 or 4 `darkmatter-host` bundle (triggers, namespaces, expression catalogs with derived `.facts.json` companions, and its lifecycle artifact) so `md` and DMLS can type its documents, render its list kinds, and merge compatible trigger rules, including narrower list item types
    - [The Repository Blast-Radius Report](./docs/topics/blast-radius-report.md) — the version 1 data `darkmatter::blast_radius` defines for "what can this change affect?": changed files and declarations, test brackets, documents to review, and search coverage
    - [Writing Configuration Files Safely](./docs/topics/config-writes.md) — locked, validated, atomic configuration saves shared by every writer, and the receipts that let a migration finish its cleanup
    - [Lifecycle Events](./docs/topics/lifecycle/index.md) and [Lifecycle Error Handling](./docs/topics/lifecycle/error-handling.md) — the frontmatter stacks `md compose` runs, how failure and cancellation route, and the classified events shared by handlers and reports
    - [Rendering Output Formats](./docs/topics/output-formats.md)
    - [Delta Processing](./docs/topics/delta.md)
    - [Markdown Formatting Rules](./docs/topics/markdown-formatting.md) — what `md clean` and DMLS formatting change, the `style.markdown` keys, and why cleanup never changes meaning
    - [Context Variables provided to Composition](docs/topics/state-management/context-variables.md) — date/time, repo/monorepo, file changes, OS, hardware, and document discovery via `sniff`
    - [Error Rendering Conventions](./docs/errors/README.md) — `BlockError` body
      contract, `SourceContext`, snapshot tests
    - [The Error-Message Standard](./docs/errors/message-standard.md) — what every
      error and finding states (what, where, why, and how to fix it), shared with
      Claudine, and the tests that enforce it
    - [Classified User-Event Records](./docs/errors/user-events.md) — shared document-check, execution, provider, and undefined-value occurrences,
      typed facts, embedded templates, and `LogEntry` views for terminal, HTML,
      Markdown, and plain text with one machine record

## License

AGPL-3.0-only
