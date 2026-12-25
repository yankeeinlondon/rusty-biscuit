# Darkmatter Dependencies

## `serde_json` Features

`darkmatter` declares three `serde_json` features itself rather than relying
on feature unification from other crates:

- `preserve_order` keeps every JSON map in written (insertion) order, so
  frontmatter values, `with:` overlays, expression results such as
  `as_json5`, and SimplifiedSchema → JSON Schema output keep the order the
  author wrote. Cargo unifies the feature into every package that links
  `darkmatter`. Outputs that publish alphabetical keys sort explicitly:
  `md schema validate --output json`, Claudine's OpenCode/Kilo inline config,
  and `sniff`'s JSON output. Hashes that must ignore key order (see
  [Canonical JSON Hashing](#canonical-json-hashing)) sort through
  `biscuit-hash` instead. Insertion order is not always source order: a map a function
  builds keeps the order it was built in. A new consumer that needs a stable
  order sorts explicitly rather than relying on the map.
  - Written order is intentional where a reader sees it:
    `md schema detect --output json-schema` lists properties in the order the
    documents wrote them (with `$schema` first), a mapping converted to text
    for a `json`/`yaml` property or a `json` parameter keeps its key order
    (`{ b: 1, a: 2 }` becomes `{"b":1,"a":2}`), and `keys()`/`values()`
    return a map's entries in that order.
  - Interoperability: the compiled JSON Schema is standard Draft 2020-12
    plus Darkmatter's custom `format`s (`darkmatter-numberlike`,
    `darkmatter-boolish`, `darkmatter-json`, `darkmatter-yaml`, and others)
    and the `x-darkmatter-integer` keyword. Key order does not change what a
    schema means, so another validator reads it the same way, but a
    validator that ignores unknown formats and keywords accepts more than
    Darkmatter does.
- `raw_value` and `float_roundtrip` let the JSON loaders read each number's
  written text and parse it exactly, which numeric admission needs (see
  [Numbers](./topics/numbers.md)).

## Canonical JSON Hashing

`biscuit-hash` with the `json` feature renders a JSON value with its object
keys sorted at every depth (array order kept) and hashes those bytes. Every
Darkmatter hash that must not depend on key order goes through it: the
non-strict frontmatter hash behind `md hash`, the TOC's normalized
frontmatter hash, the schema validator cache keys, and the compose cache
keys. Because the renderer is shared, these identities cannot drift from one
another, and `preserve_order` (above) cannot leak into them. Strict
`md hash` deliberately hashes the author's order instead; see
[Key Order and Stored Baselines](./cli/hash.md#key-order-and-stored-baselines).

## Remote URL Referencing

- `biscuit-file` with the `fetch` feature supplies the shared HTTP fetch
  primitive and host allowlist policy used by compose remote reads and
  side-effect network writes.
- `reqwest` provides the shared HTTP client for compose remote fetches and the
  side-effect `http_post` verb.
- `tokio` runs remote fetch tasks and the blocking wrapper used by synchronous
  callers.
- `url` parses and normalizes HTTP(S) references before policy checks.

These dependencies are required so every network egress path goes through the
same scheme validation and deny-all-by-default host policy.

## Tier-only Test Dependencies

- `browser-tests` enables `biscuit-browser-harness`, `chromiumoxide`, and
  `futures-util` for the headless-browser and OS-input browser targets.
- `terminal-tests` enables `image` for the real-terminal image fixtures. The
  shared terminal harness remains available to L1 because `render_invariants`
  uses its pure layout-invariant helpers without opening a terminal.
- The CLI's separate `terminal-tests` feature enables its terminal harness.
- The CLI's `test-fixtures` feature enables `test-toolkit` as an optional
  dependency for two fixture binaries: `darkmatter-argv-recorder`
  (`test_toolkit::argv_recorder`), which the shell template tests run as a
  native program, and `darkmatter-fake-editor` (`test_toolkit::fake_editor`),
  a native fake editor that editor tests point `EDITOR` at. `just test` and CI
  enable it; `md`'s install never builds either. It adds no crate:
  `test-toolkit` is already a dev dependency.

The corresponding integration targets declare `required-features`, so an L1
filter does not first compile binaries and native/browser dependencies that it
will never execute. CI enables the tier features for its reusable all-tier
build; `just test-l2`, `just test-l3`, and `just test-browser` enable only the
features their tier requires.

## Windows Console Test Dependency

- `xpty` (development, Windows only, `darkmatter-cli`) opens the windowless
  ConPTY pseudoconsole that PowerShell's real Tab test types into. The workspace
  already builds it for `worktree-cli`, `claudine-cli`, and `biscuit-terminal`.

## Real-terminal Hyperlink Expectations

- `url` (development, `darkmatter-cli`) — the Level-2 error tests spell the
  `file://` hyperlink they expect with `Url::from_file_path`, the same
  conversion the renderer uses, so a Windows drive path is expected as
  `file:///C:/…` rather than a hand-built `file://C:\…`. The library already
  depends on it.

## Source-guard Test Dependencies

- `toml` (test-only, `darkmatter` and `darkmatter-cli`) — the shared
  `path_lookup_guard` engine reads each package's `[lib]`, `[[bin]]`, and
  `[package].build` with a real TOML parser, so every spelling Cargo accepts
  selects the same sources and a malformed manifest fails the guard. Every
  other package that includes the engine already depends on `toml`.

## Content Policy Schema Dependency

- `content-policy` (`darkmatter`, `default-features = false`) — supplies
  `EDITOR_SCHEMA`, the Content Policy editor schema that the runtime baseline
  imports to type `content_policy`. The library compiles it in beside the
  baseline, so an installed binary prepares the baseline without schema files
  on disk. Tests also run the shared Content Policy declaration cases through
  `Policy::from_declaration` and the baseline validator, so each case states
  where the parser and the editor schema agree and where they differ. The
  dependency runs one way: Content Policy never depends on Darkmatter, and
  `just deps-check` in `content-policy/` fails if it ever does. The
  `file-adapter` feature stays off.

## Missing-reference Suggestions

- `ignore` (`darkmatter`) walks a repository for files that share a missing
  reference's file name (`findings::reference::basename_matches`). It honors
  `.gitignore`, never follows a directory symlink, and lets the host prune
  subtrees by name. Claudine uses it for an explicit prompt or sequence file
  that matched nothing. The crate was already in the tree through `sniff`
  and DMLS.

## Execution Identity and Network Context

- `biscuit-hash` with the `blake3` feature computes `ctx.sid`, the full BLAKE3
  digest of the same length-prefixed inputs `ctx.id` hashes with xxHash.
- `getrandom` draws the 16-byte per-execution nonce shared by `ctx.id` and
  `ctx.sid` from the OS CSPRNG. It reports failure as a typed error, so an
  entropy failure becomes a compose error instead of a weaker nonce.
- `ipnet` parses and matches CIDRs for the `ipv4`/`ipv6` filters and the ICMP
  address grants. It is already in the tree through `sniff`.

## Login-shell Probes

- Each `has_alias`/`has_builtin_function`/`has_user_function`/`can_execute`
  shell query, and each editor an `edit` action opens, is owned by
  `sniff::process::ProcessTree`, so a profile or editor cannot leave processes
  running after it ends: a new session or process group on Unix, and on
  Windows a kill-on-close Job Object the child is assigned to before it runs.
  Darkmatter needs no platform crate for this; see
  `sniff/docs/topics/process-trees.md`.
- `windows` (Windows only, `Win32_Foundation`) supplies the error codes
  `atomic_replace.rs` matches when Windows refuses a rename.

## Compose Text Replacement

- `aho-corasick` powers the `replace:` map matcher in
  `markdown/compose/replacement.rs`: a `MatchKind::LeftmostLongest` automaton
  gives a single linear pass with the same leftmost / non-overlapping /
  longest-key-wins / no-rescan contract the previous hand-rolled per-character
  scanner had, but without its `O(content × rules × keylen)` cost. Already
  compiled transitively via `regex`, so it adds no build cost.

## Literal Tokens

- The `{{!data:v1:…}}` literal-token codec lives in `simplified-schema`
  (`simplified_schema::pending`, which uses `base64` for the payload);
  Darkmatter re-exports it as `markdown::literal_token`. The token stores one
  frontmatter string as data, so a later compose never scans it. The unpadded
  URL-safe alphabet holds no brace, quote, `$`, `:`, or whitespace, so the
  token cannot close early, open `$(`, or need YAML escaping. Canonical
  decoding rejects padding and stray trailing bits, so each string has exactly
  one token. Darkmatter keeps its own `base64` dependency for SVG sanitizing.

## Tree Hugger

- `tree-hugger` (path dependency, `default-features = false`,
  `features = ["core"]`) supplies the code facts behind the repository
  blast-radius report (`darkmatter::blast_radius`) and the symbol expression
  functions. Only the Core grammar tier is compiled in: Rust, Python, Bash,
  JavaScript, TypeScript, Lua, and Go, about 6 MB of grammar tables against
  about 30 MB for every grammar. A file in any other recognized language is
  still reported as changed; its declarations are not analyzed
  (`tree-hugger/docs/grammar-tiers.md`).
- It brings `tree-sitter` and the seven Core grammar crates, `rusqlite` 0.31
  with `libsqlite3-sys` 0.28 (`bundled`), `zstd`, `postcard`, and
  `gix-imara-diff` into `md`, DMLS, and Claudine. DMLS and Claudine already
  link the same `rusqlite`/`libsqlite3-sys` pair, and Cargo allows one
  `libsqlite3-sys` per binary, so those packages must move their `rusqlite`
  versions together.

## SimplifiedSchema

- `simplified-schema` (path dependency, `terminal` feature) owns the
  SimplifiedSchema language: parsing, named-type resolution, conversion,
  JSON Schema lowering, validation, the numeric model, and the passive
  expression syntax. Darkmatter builds on it for document-, trigger-, and
  composition-aware schema work, and callers import the language's types
  from `simplified_schema` directly. Darkmatter re-exports only the span
  vocabulary (`markdown::span`), the literal-token codec
  (`markdown::literal_token`), and the expression syntax items its
  composition API names (`compose::expression::{Expr, Lexer, parse, …}`).

## Expression List Serialization

- `biscuit-file` with the `json5` feature supplies `json5::to_json5_compact`,
  which backs the `as_json5(…)` expression function. The feature is named
  explicitly in `lib/Cargo.toml` rather than relied on through
  `biscuit-file`'s defaults, so the call site survives a change to that
  default set. JSON output uses `serde_json` directly; no second JSON5
  implementation is carried here.

## Data Loading (`load_data`)

- `biscuit-file` with the `delimited` feature supplies the strict CSV/TSV
  reader (`read_delimited`) behind `load_data`. That feature is off in
  `biscuit-file`'s defaults and brings in `csv` and `csv-core`, so it is named
  explicitly in `lib/Cargo.toml`.
- The other readers and locators need no extra feature: `read_json_lines`,
  `detect_from_extension`, `source_position`, and `locate_json`,
  `locate_jsonl`, `locate_toml`, and `locate_json5` (the last two through the
  `toml` and `json5` features already enabled). Finding where a value was
  written belongs to `biscuit-file`, beside each format's parser; Darkmatter
  only asks for an offset and turns it into a line and column. YAML positions
  come from `simplified-schema`'s position map instead, because the YAML loader
  is shared with frontmatter.

## Shell Directive Execution

- `shared_child` backs the child-process wait in
  `markdown/compose/shell_expansion/executor.rs`. Both executor variants block
  on an OS wait event (a helper thread calls `SharedChild::wait`, the caller
  consumes it with `recv_timeout`) instead of the previous 10 ms
  `try_wait`/`sleep` poll loop, so a fast command's completion is observed
  immediately rather than up to one poll interval later. `SharedChild` is what
  makes the timeout arm safe: it can kill and reap through the same handle the
  waiter thread is blocked on, which `std::process::Child` cannot express.
  Depended on with `default-features = false` — the default `timeout` feature's
  `wait_timeout` is built on a process-wide SIGCHLD handler (pulling
  `sigchld`/`signal-hook`), and Darkmatter is a library that must not hijack a
  host application's signal disposition. The ungated `wait`/`kill` core we use
  is `waitid`/`WaitForSingleObject`-based and installs nothing, so Darkmatter
  carries no platform split of its own.
- `libc` (Unix only) supplies the terminal checks in `editor/surface.rs` and
  `markdown/compose/shell_expansion/probe.rs`. The editor's terminal-foreground
  handoff comes from Sniff (`sniff::process::ForegroundHandoff`). The login-shell query's new
  session is applied through Sniff's session mode
  (`sniff::process::TreeConfig::session`), not a `setsid` call of Darkmatter's
  own. A session is needed because the lookup must run the shell interactively
  to see rc-file aliases, and an interactive shell left on the caller's
  controlling terminal stops itself with `SIGTTIN` whenever it is not the
  terminal's foreground process group — a hang, not an error. A new session is
  the only thing that detaches the controlling terminal; a new process group
  alone does not. Raw syscalls, so the binding rather than a wrapper crate.

## Mermaid Diagram Components

- `biscuit-visualized` with the `terminal` feature supplies the
  `MermaidDiagram` component (`mermaid::render_terminal`, SVG for
  `render_tree::code_renderer`) and `TerminalDiagramRenderer`, the diagram
  hook the render-tree terminal path installs. `biscuit-terminal` no longer
  carries diagrams, so darkmatter depends on `biscuit-visualized` directly; it
  was already in the build through `biscuit-terminal`'s former `image` feature.
- The CLI depends on `biscuit-visualized` with its `clap` feature for
  `MermaidFallbackFeature`, the shared value enum behind `md --feature`'s three
  Mermaid fallback names, and `MermaidFallbackPolicy::from_features`, the fold
  that combines them.

## Vendored Mermaid Syntax

`lib/assets/syntaxes/mermaid/Mermaid.sublime-syntax` is the Mermaid syntax
definition from [SublimeText/Mermaid](https://github.com/SublimeText/Mermaid)
at commit `a5c6d45d1b0a99f8d4e0fdb2b5ccd7fd07809859`, flattened into one
self-contained syntax that syntect loads (`SOURCE.md` beside it lists every
change from upstream). It is embedded with `include_str!` and highlights
`mermaid` and `mmd` code blocks in terminal and HTML output. It adds no crate.

- **License:** MIT, Copyright (c) 2017 Peng Wang. The full text is
  `lib/assets/syntaxes/mermaid/LICENSE`.
- **Why vendored:** neither syntect nor two-face ships a Mermaid syntax, and
  the upstream package's `extends`-based files do not load in syntect as
  shipped.
- **Why a separate syntax set:** the syntax lives in a small set of its own
  rather than in two-face's set. Adding it to two-face's set relinks every
  syntax, which loads all of their lazily stored contexts: about 0.5 s per
  process in a debug build, against about 25 ms for two-face's set alone and
  about 6 ms for the Mermaid set.

## DMLS (`darkmatter/dmls`)

The Darkmatter Language Server keeps its dependency surface small and
protocol-focused:

- `lsp-server` — stdio framing, the synchronous `Connection` loop, and
  `Connection::memory()` for in-memory L2 session tests.
- `lsp-types` — LSP 3.17 protocol types (0.97; its `Uri` carries no
  file-path conversion).
- `crossbeam-channel` — the channel family `lsp-server`'s `Connection`
  exposes; also the worker-pool channel from Phase 3 on.
- `line-index` — rust-analyzer's line/offset index behind the `source_map`
  module; its types never leak past that module.
- `rlsp-yaml-parser` — lossless, byte-span YAML 1.2 parse behind the Phase-7
  `overlay::frontmatter::FrontmatterAst` facade (AD-4 / R-3); its types never
  leak past that module.
- `url` — battle-tested `file://` URI ↔ path conversion (percent decoding,
  Windows drive letters) that `lsp-types` 0.97 lacks.
- `toml` — `.dmls.toml` config parsing.
- `serde` / `serde_json` — LSP payloads and the config overlay merge.
- `thiserror` — error types.
- `tracing` / `tracing-subscriber` — logging to stderr or `--log-file`
  only; stdout is reserved for LSP framing.
- `ignore` — gitignore-aware workspace discovery walk (Phase 3); symlinks
  are not followed (the R-8 v1 policy).
- `globset` — include/exclude glob matching over discovered paths (Phase 3).
- `unicode-normalization` — NFC normalization of wiki-link targets and logical
  paths (Phase 5 / R-8), so a vault resolves identically on macOS, Windows, and
  Linux. Already in the tree transitively via `url`/`idna`.
- `rusqlite` (`bundled`) — the persistent per-file facts store that
  references, rename, file rename, and workspace symbols narrow their
  candidates with. Bundled SQLite gives every OS the same 3.45 build, which
  supports `STRICT` tables; the same version and feature `claudine/lib` uses.
- `darkmatter` (lib) — the semantic authority (span vocabulary,
  frontmatter block extraction, single-document reference extraction, and the
  later-phase parsing surfaces).
- `biscuit-file` (`file-reference` feature, default features off) —
  file-reference resolution conventions, and the Git discovery that keys the
  per-repository context cache.
- `biscuit-hash` — xxHash content-hash identity for the Phase 3 invalidation
  engine (`WorkspaceIndex`) and the rescan's package-manifest fingerprints.
- `sniff` — `PACKAGE_MANIFEST_FILE_NAMES`, the manifest names DMLS watches so
  adding a package rebuilds the repository's context. Already compiled through
  `darkmatter`.
- `wait-timeout` (test-only) — bounded, cross-platform reaping for the real
  `dmls` stdio subprocess lifecycle test.
- `tracing-test` (test-only) — scoped log capture for the context-build
  failure log.

## DMLS Zed CLI (`darkmatter/dmls/zed-dmls-cli`)

- `sniff` captures the host OS and the `dmls` executable lookup once per
  invocation.
- `dirs` supplies cross-platform per-user data and log directory roots.
- `biscuit-terminal` supplies `TerminalRenderable` output for staging and
  diagnostics.
- `clap` defines the `stage` and `doctor` command surface.
- `toml` validates the staged and registered extension manifests and reads the
  DMLS package version for the helper's build-time compatibility contract.
- `wait-timeout` bounds the `dmls --version` probe.
- `thiserror` and `color-eyre` provide typed library and CLI error reporting.

## CLI (`darkmatter/cli`)

- `serde` (`derive`) — the `md clean --output json` diagnostic envelope. The
  per-diagnostic body is `biscuit_file::YamlDiagnostic`'s own `Serialize`, so
  the wire format stays pinned to the shared diagnostic vocabulary; the derive
  is only needed for the CLI-local envelope and stage tag that wrap it.
- `ctrlc` — the Ctrl-C handler of a lifecycle `md compose` run: the first
  interrupt cancels the run so its `cancelled` and `finalize` stacks still run
  and it exits 130, and a second one exits at once. Installed only for a
  document that authors a lifecycle event.
