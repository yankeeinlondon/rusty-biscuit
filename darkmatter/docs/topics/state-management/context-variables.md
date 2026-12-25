---
kind: canonical-documentation
---

# Context Variables

Context variables are variables which Darkmatter provides to the **Interpolation** process as a key/value dictionary under the name of `ctx`.

Every variable on this page has a lazy twin at `current.<key>`: the same key and value type, observed when the reference is evaluated rather than captured once at the start of the request. Use `ctx.*` for a stable value across the whole composition and `current.*` when a fact may have changed since launch. See [Namespaces](../darkmatter-expressions.md#namespaces) for the lazy roots' freshness, memo scope, and cost. A registered host can add members of its own to `current`; see [Host members of `current`](#host-members-of-current).

## Overcoming `ctx` Conflicts

- Document authors are strongly discouraged from using the `ctx` frontmatter variable because it collides with Darkmatter's runtime context namespace
- However, when composing a document with `md compose`, if the document DOES have a `ctx` property defined then we will merge the two dictionaries; Darkmatter's runtime values take precedence over the page's when `ctx` keys overlap
- We will report to STDERR this event as a warning with a message of:

    - `Document defines ctx keys that collide with runtime context; runtime values take precedence` (when key collisions occur)
    - No warning when merge succeeds without collisions

- If there is a `ctx` property defined on the page that is _not_ a dictionary then we will:

    - By default return an error and stop composition
    - If the user uses the `--allow ctx-override` CLI switch, downgrade to a warning and proceed with composition using the runtime context

## Timing in Compose

When composing a document graph, Darkmatter uses one request context for the whole graph.

- This is more efficient
- It also ensures that we have the same date/time info throughout the composed document

Context capture is **demand-driven**: a document is scanned for `ctx.*` references and only the groups it references are captured. If a document uses only `{{ ctx.today }}`, no git discovery, OS detection, or hardware probing occurs. Within a captured group, all properties in that group are computed; the laziness is at the group boundary, not per-property.

The scan reads what composition executes. Every frontmatter string counts, however deeply nested. In the body, a mention inside a fenced or indented code block is an example and captures nothing, because body interpolation skips those blocks too:

````md
Run `{{ ctx.os }}`-specific steps.   <- captures the OS group

```md
{{ ctx.dirty_files }}                <- an example; captures nothing
```
````

A document that sets `interpolate_code_blocks: true` interpolates its code blocks, so their mentions count again. An interpolation literal (`{{{ ctx.os }}}`) never counts.

### The request context and its authority

`ComposeOptions` is the context authority for a composition. It carries the captured `ComposeContext` and a `ContextAuthority` that decides whether that context may grow:

| Authority | Constructed by | When a document names a group the context lacks |
|-----------|----------------|--------------------------------------------------|
| `DarkmatterOwned` | `ComposeOptions::new()`; the `md` CLI | Darkmatter captures the missing group at the context's retained anchor and environment |
| `CallerExtended` | a caller with its own retained request evidence (Claudine) | the caller's `ContextExtension` populates the missing group |
| `CallerSupplied` | `ComposeOptions::new_with_context(..)`, `with_context(..)` | nothing; the context is frozen |

Growth happens at a fixed point, never during expression evaluation:

- the root document's referenced groups are added before its first expression stage;
- each transcluded child (local, remote, or nested) has its referenced groups added when it becomes reachable, before its first expression stage and before its cache identity is computed. A child behind a false `when=` condition never becomes reachable and captures nothing.

Growth adds only missing groups and never overwrites a captured one. A group is captured at most once per request, and every document that reads it reads that one capture. Ambient context never re-anchors at the current working directory or re-reads the environment mid-request.

A caller-supplied context never falls back to ambient discovery. If a document reads a known `ctx.*` variable whose group that context never captured, composition fails with `ContextNotCaptured`, naming the variable, its group, and the source document. To avoid it, capture the group up front (for example `ComposeContext::capture_for_document`) or pass an extendable authority with `with_context_authority(..)`.

### Captured absence is not a missing capture

A captured group can legitimately project `null`, `""`, or an empty list: `ctx.branch` outside a repository, `ctx.gpu` on a host with no device. Those values render with their normal semantics and produce no error. Only a group that was never captured is a failure. The other absence states keep their own diagnostics:

- an unknown name such as `ctx.oss` produces the unknown-context-variable warning and its suggestion;
- a requested capture that could not obtain its evidence produces `PartialRuntimeCapture` and a typed empty/null projection;
- a captured group that fails to project one of its cataloged keys is a Darkmatter bug, reported as `ContextProjectionInvariant`.

Cached composition follows the same rules: a cache entry's identity includes the context it was rendered from, so a cache hit cannot hide a missing capture. See [Caching](./caching.md#context-hash).

### Capture Groups

Variables are organized into capture groups. The expensive I/O for each group runs in parallel via `std::thread::scope`; property derivation from the captured data is negligible string formatting.

| Group | Expensive I/O | Properties |
|-------|--------------|------------|
| **DateTime** | `Local::now()` / `Utc::now()` syscalls (near-zero) | `now`, `now_utc`, `today`, `yesterday`, `tomorrow`, all `_utc` date variants, `day`, `day_abbr`, `day_utc`, `day_abbr_utc`, `year`, `year_utc`, `month`, `month_name`, `month_name_abbr`, `day_of_month`, `day_of_month_suffixed`, `time`, `time_military`, `time_utc`, `time_military_utc`, `timezone`, `timezone_offset`, `timezone_iana`, week boundaries, `season`, `timestamp`, `timestamp_ms` |
| **Git** | One `GitRepo::discover` plus branch, worktree, and index-stage reads | `branch`, `worktree`, `merge_conflicts` |
| **GitHistory** | `RecentCommits::collect` (ten commits and their file changes); never demanded by ordinary Git facts | `recent_commits` |
| **Repo** | `GitRepo::discover` + `detect_repo_structure` | `repo`, `repo_root`, `is_monorepo`, `package_root`, `package_area_root`, `packages`, `package_areas`, `current_package`, `current_package_area`, `area`, `area_description`, `area_root`, `current_packages`, `depends_on`, `used_by` |
| **FileChanges** | `GitRepo::file_changes()` | `dirty_files`, `dirty_source_code_files`, `staged_files`, `untracked_files`, `dirty_packages`, `dirty_package_areas`, `staged_packages`, `staged_package_areas`, `current_package_has_*`, `current_package_area_has_*` |
| **Languages** | Reads from already-captured repo info (no additional I/O) | `programming_languages_in_repo`, `programming_language`, `package_manager` |
| **Documents** | `detect_docs_with_packages` | `docs_readme`, `docs_blast_radius`, `docs_drift`, `docs_skill` |
| **OS** | `detect_os_with_request` | `os`, `os_distro`, `os_package_manager`, `os_version`, `hostname` |
| **Hardware** | `detect_hardware_summary` | `memory_total`, `memory_used`, `memory_avail`, `cpu_cores`, `cpu_arch` |
| **GPU** | `detect_gpus` (subprocess on macOS) | `gpu` |
| **Agent** | Reads `AGENT` and `MODEL` env vars | `agent`, `model` |
| **Document** | Projects the retained root document; observes the hostname and Git repository name and draws one execution nonce | `self`, `last_updated`, `hash`, `id`, `sid` |
| **Network** | Interface enumeration plus default-gateway detection | `tailnet`, `gateway`, `gateway_v6` |

## Host members of `current`

Some facts exist only while a host program runs, so Darkmatter cannot observe them itself. A host that has them can add them to `current` in its registration (see [Extending `current`](../host-registration.md#extending-current)), and the documents it runs read them like any other `current` key. Under that host `current` is a superset of `ctx`: every `ctx` key plus the host's members. `ctx` itself is never extended, so `ctx.claudine_pid` names nothing. Claudine adds its own process ID and the ID of the agent process it launched:

```md
Claudine {{ current.claudine_pid }} started agent {{ current.agent_pid }}.
```

- **Only under that host.** A host member exists only for a document [selected](../host-registration.md#selecting-a-documents-host) for the host that declared it, and for the documents it transcludes. In an `md` document, or one another host owns, `current.claudine_pid` is an unknown `current` member and the expression fails, as `current.oss` would.
- **Only the host answers.** The value comes from the host's running program. When nothing answers it, for example under `md compose` of a Claudine document, the read is `null` and composition reports a `PartialRuntimeCapture` warning. Darkmatter never guesses a value or reads it from anywhere else.
- **Bare `current` lists them.** `{{ current }}` names every member admitted for the document, the built-in keys first and then the host's, each with a `null` placeholder; it observes nothing.
- **Typed as declared.** A member declared `required` without `| null` is always present, so `current.claudine_pid > 0` needs no null check. One declared `| null`, like `agent_pid`, can be `null`. A test such as `current.agent_pid != null` does not narrow a later read, because every expression observes the member again.

What Claudine's two members hold, and where in a workflow each one has a value, is described in [Claudine's context variables](claudine/docs/topics/state-management/context-variables.md).

## Information Provided

The per-variable reference below is **generated** from the schema-derived
`ctx.*` catalog — the exact output of `md schema about --verbose`. It is
projected from the built-in `ctx` namespace, `darkmatter/registration/ctx.yaml`
(typed by `darkmatter/registration/partials/context-variables.yaml`), so it can never drift from
validation. Do not hand-edit the block between the markers; a parity test
(`context_variables_doc_matches_generated_catalog`) regenerates it and its
failure message prints the up-to-date block to paste back.

The headings below are **display categories**. Their names and order come from
the `categories:` list in `darkmatter/registration/ctx.yaml`; each member is
declared, with exactly one `category(...)` naming its heading, in
`darkmatter/registration/partials/context-variables.yaml`, and members appear
under their heading in declaration order. To move a variable to another heading,
change its `category(...)`; to add or reorder headings, edit the `categories:`
list. Display categories only arrange the reference: they are not the
[Capture Groups](#capture-groups) above, which decide what is collected. For
example, `ctx.branch` and `ctx.recent_commits` share the Repository heading,
but a document that reads only `ctx.branch` never collects recent commits.

> **Note:** all date and time related information is reported using _local_ time but there will be a `_utc` variant that provides the same utility only using UTC time to resolve.

> **List-valued variables.** Variables typed `string[]` (e.g. `packages`,
> `dirty_files`) or `object[]` (`depends_on`, `used_by`) are captured as real
> arrays. A bare `{{ ctx.foo }}` embedded in text renders an array as **compact
> JSON** — `["a","b","c"]`, and `[]` for an empty array. `as_json(ctx.foo)` is
> the explicit spelling of that default. To render other shapes use the
> list-formatting expression functions: `as_csv`, `as_tsv`,
> `as_space_separated`, `as_line_separated`, `as_unordered_list`,
> `as_ordered_list`, `as_json`, and `as_json5`. The Markdown-list renderers
> auto-nest nested arrays and the `depends_on` / `used_by` object shape. The
> former pre-rendered `_list` twin variables have been removed — replace
> `{{ ctx.dirty_files_list }}` with `{{ as_unordered_list(ctx.dirty_files) }}`.
>
> Only a value embedded in _surrounding text_ is stringified. A frontmatter
> value whose entire content is `"{{ ctx.foo }}"` still resolves to a real
> array — see the
> [whole-value exception](../inline/fm-interpolation.md#whole-values-keep-their-type).
>
> **Migration.** A bare `{{ ctx.foo }}` previously rendered newline-joined. A
> document that relied on that output moves to
> `{{ as_line_separated(ctx.foo) }}`, which is unchanged, or to whichever
> explicit function matches the intent — `as_unordered_list` for Markdown
> bullets, `as_csv` for a prose list, `as_json` / `as_json5` when the structure
> is the point.

> **Note:** the `ctx.*` Repository, File Changes, Languages, and Documents groups
> derive from the directory that _executed_ the `md compose` command (most discovery
> leverages the `sniff` library), **not** the directory where the composed document
> lives. File *reference* resolution is separate: implicit references resolve
> **the source document's directory first, then the repository root** — see
> [magic paths](./magic-paths.md).

<!-- BEGIN GENERATED: ctx catalog (source: md schema about / context_catalog_markdown) -->
### Invocation

- **ctx.cwd** — `string` _(optional)_ — Absolute launch directory captured when the composition request began, or null when ambient capture failed.

### Document

- **ctx.self** — `string` _(optional)_ — Absolute canonical native path of the root document, or null for URL and in-memory roots.
- **ctx.last\_updated** — `datetime` _(optional)_ — Filesystem modification time of the root document, or null when unavailable or for URL and in-memory roots.
- **ctx.hash** — `string` _(optional)_ — The root document's `<frontmatter>-<body>` xxHash of its source as loaded, matching `md hash`, or null for URL and in-memory roots.
- **ctx.id** — `string` — xxHash identifying this execution of the root document: its source, ctx.timestamp_ms, host name, repository name, and a per-execution random nonce.
- **ctx.sid** — `string` — Full hexadecimal BLAKE3 digest of the same inputs as ctx.id. A cryptographic digest, not a secret.

### Date and Time

- **ctx.now** — `datetime` — Local date and time in ISO-8601 format.
- **ctx.now\_utc** — `datetime` — UTC date and time in ISO-8601 format.
- **ctx.today** — `date` — Local date in ISO-8601 format.
- **ctx.today\_utc** — `date` — UTC date in ISO-8601 format.
- **ctx.yesterday** — `date` — Local date for yesterday in ISO-8601 format.
- **ctx.yesterday\_utc** — `date` — UTC date for yesterday in ISO-8601 format.
- **ctx.tomorrow** — `date` — Local date for tomorrow in ISO-8601 format.
- **ctx.tomorrow\_utc** — `date` — UTC date for tomorrow in ISO-8601 format.
- **ctx.day** — `string` — Full day of week name, local time.
- **ctx.day\_utc** — `string` — Full day of week name, UTC.
- **ctx.day\_abbr** — `string` — Abbreviated day of week name, local time.
- **ctx.day\_abbr\_utc** — `string` — Abbreviated day of week name, UTC.
- **ctx.year** — `string` — Current year, local time.
- **ctx.year\_utc** — `string` — Current year, UTC.
- **ctx.month** — `string` — Current month as a zero-padded number, local time.
- **ctx.month\_name** — `string` — Current month name, local time.
- **ctx.month\_name\_abbr** — `string` — Abbreviated current month name, local time.
- **ctx.day\_of\_month** — `string` — Current day of month.
- **ctx.day\_of\_month\_suffixed** — `string` — Current day of month with ordinal suffix.
- **ctx.time** — `string` — Local time in 12-hour format with AM/PM.
- **ctx.time\_military** — `string` — Local time in 24-hour format.
- **ctx.time\_utc** — `string` — UTC time in 12-hour format with AM/PM.
- **ctx.time\_military\_utc** — `string` — UTC time in 24-hour format.
- **ctx.timezone** — `string` _(optional)_ — Local timezone abbreviation, or null when unavailable.
- **ctx.timezone\_offset** — `string` — Local UTC offset.
- **ctx.timezone\_iana** — `string` _(optional)_ — Local IANA timezone name, or null when unavailable.
- **ctx.start\_of\_week\_sun** — `date` — Start of the current Sunday-based week, local time.
- **ctx.end\_of\_week\_sun** — `date` — End of the current Sunday-based week, local time.
- **ctx.start\_of\_week\_mon** — `date` — Start of the current Monday-based week, local time.
- **ctx.end\_of\_week\_mon** — `date` — End of the current Monday-based week, local time.
- **ctx.start\_of\_week\_sun\_utc** — `date` — Start of the current Sunday-based week, UTC.
- **ctx.end\_of\_week\_sun\_utc** — `date` — End of the current Sunday-based week, UTC.
- **ctx.start\_of\_week\_mon\_utc** — `date` — Start of the current Monday-based week, UTC.
- **ctx.end\_of\_week\_mon\_utc** — `date` — End of the current Monday-based week, UTC.
- **ctx.season** — `string` — Current meteorological season.
- **ctx.timestamp** — `number(integer)` — Current Unix timestamp in seconds.
- **ctx.timestamp\_ms** — `number(integer)` — Current Unix timestamp in milliseconds.
- **ctx.utc** — `datetime` — Alias for now_utc.
- **ctx.dow** — `string` — Alias for day.
- **ctx.dow\_abbr** — `string` — Alias for day_abbr.

### Repository

- **ctx.repo** — `string` _(optional)_ — Repository name from the preferred remote URL, or null when unavailable.
- **ctx.repo\_root** — `string` _(optional)_ — Absolute repository root path, or null when unavailable.
- **ctx.branch** — `string` _(optional)_ — Current local Git branch name, or null outside a repository or at detached HEAD.
- **ctx.worktree** — `string` _(optional)_ — Current linked Git worktree name, or null in the main worktree or outside a repository.
- **ctx.recent\_commits** — `string[]` — Recent commits of the captured repository, newest first. Each element is one commit rendered exactly as `sniff repo recent-commits --plain` renders it (a multi-line block). `ctx.recent_commits` holds the last 10, captured at the start of execution; `recent_commits(count)` returns the newest `count`, evaluated at call time. Empty outside a repository.
- **ctx.is\_monorepo** — `boolean` — Whether the current repository is a monorepo.
- **ctx.package\_root** — `string` _(optional)_ — Absolute current package root path, or null when unavailable.
- **ctx.package\_area\_root** — `string` _(optional)_ — Absolute current package area root path, or null when unavailable.
- **ctx.packages** — `string[]` _(optional)_ — Package names, or null when unavailable.
- **ctx.package\_areas** — `string[]` _(optional)_ — Package area names, or null when unavailable.
- **ctx.current\_package** — `string` _(optional)_ — Current package name, or null when unavailable.
- **ctx.current\_package\_area** — `string` _(optional)_ — Current package area, or null when unavailable.
- **ctx.area** — `string` — Scoped area name.
- **ctx.area\_description** — `string` — Human-readable scoped area description.
- **ctx.area\_root** — `string` — Absolute scoped area root path.
- **ctx.current\_packages** — `string[]` — Packages under the current directory.
- **ctx.depends\_on** — `object[]` — Workspace-internal package dependencies. Each item is an object with a `package` (string) field and a `dependencies` (string[]) field listing the packages it depends on.
- **ctx.used\_by** — `object[]` — Workspace-internal package reverse dependencies. Each item is an object with a `package` (string) field and a `users` (string[]) field listing the packages that depend on it.

### File Changes

- **ctx.dirty\_files** — `string[]` — Repository-relative paths (`/` separators, as Git reports them) of files with uncommitted changes; compare a resolved `file` value with `contains(ctx.dirty_files, spec)`.
- **ctx.merge\_conflicts** — `string[]` — Repository-relative paths currently in an unresolved Git index state.
- **ctx.dirty\_source\_code\_files** — `string[]` — Repository-relative paths (`/` separators, as Git reports them) of dirty source-code files.
- **ctx.staged\_files** — `string[]` — Repository-relative paths (`/` separators, as Git reports them) of staged files.
- **ctx.untracked\_files** — `string[]` — Repository-relative paths (`/` separators, as Git reports them) of untracked files.
- **ctx.dirty\_packages** — `string[]` — Dirty package names.
- **ctx.dirty\_package\_areas** — `string[]` — Dirty package area names.
- **ctx.staged\_packages** — `string[]` — Staged package names.
- **ctx.staged\_package\_areas** — `string[]` — Staged package area names.
- **ctx.current\_package\_has\_staged\_files** — `boolean` — Whether the current package has staged files.
- **ctx.current\_package\_area\_has\_staged\_files** — `boolean` — Whether the current package area has staged files.
- **ctx.current\_package\_has\_dirty\_files** — `boolean` — Whether the current package has dirty files.
- **ctx.current\_package\_area\_has\_dirty\_files** — `boolean` — Whether the current package area has dirty files.

### Languages

- **ctx.programming\_languages\_in\_repo** — `string[]` _(optional)_ — Programming languages in the repository, or null when unavailable.
- **ctx.programming\_language** — `string` _(optional)_ — Context-sensitive primary programming language, or null when unavailable.
- **ctx.package\_manager** — `string` _(optional)_ — Context-sensitive package manager, or null when unavailable.

### Documents

- **ctx.docs\_readme** — `string[]` — README paths, scope-filtered.
- **ctx.docs\_blast\_radius** — `string[]` — Docs with blast_radius frontmatter, scope-filtered.
- **ctx.docs\_drift** — `string[]` — Docs at risk of drift from source changes.
- **ctx.docs\_skill** — `string` _(optional)_ — Repo-relative path to the best matching skill file, or null when unavailable.

### Operating System

- **ctx.os** — `string` _(optional)_ — Operating system name, or null when unavailable.
- **ctx.hostname** — `string` _(optional)_ — Host name reported by the operating system, or null when unavailable.
- **ctx.os\_distro** — `string` — Linux distribution name, empty on macOS and Windows.
- **ctx.os\_package\_manager** — `string` _(optional)_ — Primary system package manager, or null when unavailable.
- **ctx.os\_version** — `string` — Operating system version.

### Hardware

- **ctx.memory\_total** — `string` _(optional)_ — Total system memory in bytes, or null when unavailable.
- **ctx.memory\_used** — `string` _(optional)_ — Percentage of memory currently used, or null when unavailable.
- **ctx.memory\_avail** — `string` _(optional)_ — Available system memory in bytes, or null when unavailable.
- **ctx.cpu\_cores** — `number(integer)` _(optional)_ — Number of logical CPU cores, or null when unavailable.
- **ctx.cpu\_arch** — `string` _(optional)_ — CPU architecture, or null when unavailable.
- **ctx.gpu** — `string` _(optional)_ — GPU device names, or null when unavailable.

### Network

- **ctx.tailnet** — `boolean` — Whether any host interface has an address in the CGNAT range 100.64.0.0/10 (Tailscale). Other VPNs and CGNAT ISPs using that range also report true.
- **ctx.gateway** — `string` _(optional)_ — Primary IPv4 gateway address, or null without a default route or when the default route has no gateway address.
- **ctx.gateway\_v6** — `string` _(optional)_ — Primary IPv6 gateway address, with a %scope suffix for link-local gateways, or null without a default route or when the default route has no gateway address.

### Agent

- **ctx.agent** — `string` — The agentic CLI provider being used in the current session.
- **ctx.model** — `string` — Active model identifier. A composing host can set its resolved model on `ComposeContext`. Otherwise the value comes from the trimmed `MODEL` environment variable, with `default` as the fallback.
<!-- END GENERATED: ctx catalog -->

## Notes on Specific Groups

The prose below adds constraints and derivation rules that the per-variable
types above cannot express. Variable names, types, and one-line descriptions
live only in the generated block.

### Repo

Directory-valued variables (`repo_root`, `package_root`, `package_area_root`, `area_root`) are rendered as portable text: `/` separators on every platform, with a safely reducible Windows verbatim prefix (`\\?\`) removed. A native Windows spelling would not survive interpolation into a Markdown body, because CommonMark treats `\` before punctuation (`\.`, `\-`, `\_`) as an escape.

### Languages

**`programming_language` rules:**

- Not in a repo: null
- In monorepo + in a package: that package's primary language
- In monorepo + in a package area: comma-separated unique primary languages across packages in that area
- Not in monorepo: repo's primary language

**`package_manager` rules:**

- Not in a repo: null
- In monorepo + in package: that package's package manager
- In monorepo + in package area: single answer if all packages agree, else null
- Not in monorepo: detected package manager

### Documents

**Scope filtering** (for monorepos):

- In a package: filter to that package
- In a package area: filter to packages in that area
- Otherwise: repo-wide

**`docs_drift` algorithm:** Intersects dirty source code files with markdown docs that have `blast_radius` metadata matching those files.

**`docs_skill` discovery:** Scans `{repo_root}/.claude/skills/*/SKILL.md` and `{repo_root}/.agents/skills/*/SKILL.md`, preferring skills whose directory name matches the current package, area, or repo name.

### Agent

The **Agent** group is captured when `ctx.agent` or `ctx.model` is referenced.
It performs no host probes: it reads the `AGENT` and `MODEL` environment
variables, trims ASCII whitespace, and applies simple defaults.

- Missing or empty values receive the defaults (`"unknown"` for `agent`, `"default"` for `model`).
- Values are trimmed before use.
- There is no model allowlist; any value is accepted as-is.
- The recognized agent names and aliases are: `claude` / `claude_code` /
  `claude-code`, `opencode` / `open_code` / `open-code`, and `codex`.
