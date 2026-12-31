# Project Dependencies

- `claudine-cli` uses `base64` 0.22 to retain invalid UTF-8 stdout losslessly
  in bounded completion observations. This crate already exists in the
  workspace dependency graph; no version or native dependency is added.


## Recent Dependency Notes

- `change-detection/lib` (`change-detection`) and `change-detection/cli`
  (`change-detection-cli`, binary `change`) are new workspace crates
  (2026-11-27): advisory change and blast-radius reports over Git
  comparisons. The library uses `sniff`, `tree-hugger`, `biscuit-file`
  (`toml`, `yaml`, `url`; default features off), `biscuit-hash` (`blake3`,
  `json`; default features off), `gix` `=0.90.0` (`sha1`, `dirwalk`,
  `excludes`, `parallel`; default features off), `cap-primitives` 4.0.3,
  `similar` 2.7, `glob` 0.3, `serde`, and `serde_json`; its dev-dependencies
  add `jsonschema` 0.55. The CLI adds `clap`, `biscuit-terminal`, and
  `renderable`. Every external crate was already in the lockfile, so no new
  crate enters the workspace graph. See
  [`change-detection/docs/dependencies.md`](../change-detection/docs/dependencies.md).
- `ci-planner/lib` (`ci-planner`) and `ci-planner/cli` (`ci-planner-cli`)
  are new workspace crates (2026-11-25), the Rust port of the now retired
  Python planner, `scripts/ci/affected_scope.py`. The library uses `evidence-client`,
  `biscuit-hash` (`xx_hash` and `sha256`; also its build-dependency, for the
  embedded implementation digest), `sniff`, `gix` `=0.90.0` (default features off),
  `toml` 1, `regex` 1, `tempfile` 3, and `thiserror` 2, and its tests `serde_json` 1; the CLI adds `clap`
  and `biscuit-file` (default features off). No new crate enters the
  workspace graph. See [`ci-planner/docs/dependencies.md`](../ci-planner/docs/dependencies.md).
- `ci-planner` adds a path dependency on `tree-hugger` with only the Rust
  grammar (2026-12-26), to find the tests a change to test code reaches. Every
  crate was already in the workspace graph. The root manifest gives
  `tree-hugger` and its parser the same optimization in the dev profile as in
  the test profile, because local callers run the planner's debug build.
- `repo-deps` (`scripts/`) adds `ci-planner` and `biscuit-file`
  (`default-features = false`) to its `local-tools` feature (2026-11-25):
  the pre-push hook (`ci-push`) plans each reviewed push in process, and
  `biscuit-file` spells the planned tree's root as Cargo does. Both were
  already in the workspace graph; `ci-rollup` and the `build-tools` binaries
  link neither.
- `release` uses isolated `gix` 0.90, `globset`, `toml` 1,
  `semver`, `pulldown-cmark`, and `serde` to verify a committed release
  edit. `release-guard` serializes its verdict with `serde_json`.
  `evidence-client-cli` calls the same library before authorization.
  See [release dependencies](../release/docs/dependencies.md).

- `repo-deps` (`scripts/`) adds optional `tokio` 1 (`rt` only) and
  `async-trait` 0.1 to its `local-tools` feature (2026-11-15): `ci-push`
  wraps the async evidence client in one blocking facade, a current-thread
  runtime per push, and implements its `Forge` trait. Its dev-dependencies
  add `bytes` 1 and `futures-core` 0.3 for the in-memory bucket its evidence
  tests publish into. All four were already in the lockfile; `ci-rollup`
  and the `build-tools` binaries link none of them.
- `evidence-client` (library) adds its R2 transport and local durability
  (2026-11-15): `object_store` `=0.14.2` with default features off and
  `aws-base`, `reqwest`, `ring` (never `aws`, which pulls `aws-lc`),
  `reqwest` 0.13.2 (`http2`, `rustls-no-provider`), `rustls` 0.23 (`ring`,
  `std`, `tls12`), `webpki-roots` 1, `http` 1, `tokio` 1 (`time`), and
  `biscuit-file` (path, `file-reference`); Unix `libc` 0.2 and Windows
  `windows` 0.62 check the protected configuration file's owner and access.
  New to the lockfile: `object_store`, `quick-xml` 0.41, `md-5` 0.11, `spin`.
  `aws-lc-rs` is not in either evidence-client package's graph.
- `evidence-client` uses `base64` for pinned GitHub Contents, `tempfile` for atomic authority cache writes, and `serde_json` for GitHub facts.
- `evidence-client` (library) uses `futures-util` 0.3 (default features off, `alloc`)
  for bounded parallel bucket reads; it was already in the lockfile.
- `evidence-client` (library) uses `uuid` 1 with `v4` for one-use revision attempt IDs.
  `biscuit-hash` gains `Sha256Hasher` (incremental SHA-256) in its existing
  `sha256` feature; no new crate.
- `evidence-client` (library) adds `roxmltree` 0.21.1 (`std` only), `zip` 6
  (`deflate-flate2` only), and `flate2` 1.1 (`rust_backend` only), all with
  default features off (2026-11-15): JUnit counts for hook receipts, and the
  GitHub Actions artifact archives hosted ingestion reads, inflated in pure
  Rust on every OS. All three were already in the lockfile; see
  [`evidence-client/docs/dependencies.md`](../evidence-client/docs/dependencies.md).
- `evidence-client` (library) adds `toml` 1 (2026-11-21): an attempt's observed
  build settings tell a neutral Cargo configuration setting outside the
  checkout from one that changes the build. Already in the lockfile, unified
  with the workspace's `toml` 1; see
  [`evidence-client/docs/dependencies.md`](../evidence-client/docs/dependencies.md).
- `evidence-client` (library) adds `quick-xml` 0.38 (2026-11-23): the failure
  reports' strict Nextest JUnit reader, which keeps per-test timings and
  diagnostics and locates a refusal by byte offset. Already in the lockfile
  through `repo-deps`; its `slow-tests` now reads the slow threshold through
  the library's `failure_reports::threshold`. See
  [`evidence-client/docs/dependencies.md`](../evidence-client/docs/dependencies.md).
- `evidence-client/lib` and `evidence-client/cli` are new workspace crates
  (2026-11-15). The library depends on `async-trait` 0.1 (object-safe injected
  storage, Git, and forge traits), `bytes` 1 and `futures-core` 0.3 (streamed
  object bodies), and `thiserror` 2; the CLI on `clap` 4.5 and `serde_json` 1.
  `repo-deps` gains `evidence-client` as an optional dependency of its
  `local-tools` feature only, so `ci-rollup` and the `build-tools` binaries do
  not compile it. Every crate was already in the lockfile; see
  [`evidence-client/docs/dependencies.md`](../evidence-client/docs/dependencies.md).
- `evidence-client` (library) adds `gix` `=0.90.0` with default features off
  and only `sha1` and `parallel` (2026-11-15), for the committed tree entries,
  blobs, and ancestry of the gate-input identity; `tempfile` 3 joins its
  dev-dependencies for throwaway test repositories. Both were already in the
  lockfile at these versions. The embedded `scripts/ci/gate-input-policy.json`
  is read by the crate's own strict JSON loader, so `serde_json` stays a
  dev-dependency.
- `evidence-client` (library) adds `biscuit-hash` (path, `sha256` only) for
  canonical identities and blob digests, and `unicode-general-category` 1.1
  (2026-11-15) to reproduce Python's `str.isprintable` in the frozen
  original-generation problem strings. Both were already in the lockfile.

- `darkmatter` adds a path dependency on `tree-hugger` with only the Core
  grammar tier (2026-12-17), and `tree-hugger` makes each of its sixteen
  `tree-sitter-<language>` grammar crates optional behind a `lang-<name>`
  feature, grouped as `core` and `extended` (the library default).
  `tree-hugger-cli` selects `extended` explicitly. Every crate was already in
  the lockfile; `md`, DMLS, Claudine, and every other package that links
  Darkmatter gain `tree-sitter`, the seven Core grammars, `zstd`, `postcard`,
  and `rusqlite` 0.31 (`libsqlite3-sys` 0.28, already shared by DMLS,
  Claudine, `biscuit-icon`, and `tree-hugger`).
- `tools/test-toolkit` adds `syn` 2 (`full`, `parsing`, `visit`) and
  `proc-macro2` 1 with `span-locations` as regular dependencies (2026-11-20)
  for `serializer_guard`, which parses a package's production source once and
  resolves its `use` declarations to find direct YAML serializer calls; the
  line in each failure needs `span-locations`. Both are already in the
  lockfile, with that feature already enabled by `claudine-cli`,
  `claudine/lib`, and `unchained-ai/model_id`, so no package is added.
  `biscuit-file-cli`, `content-policy`, `model-citizen`, `biscuit-tui`,
  `research`, and `schematic-define` gain `test-toolkit` (and, where missing,
  `biscuit-test-harness`) as development dependencies for their guard tests;
  every crate they bring is already in `Cargo.lock`.
- `repo-deps` (`scripts/`) adds a `ci-push` binary and a library target
  (2026-11-10). Its `local-tools` feature gains optional `gix` (pinned
  `=0.90.0` with sniff's read features, without `merge`), `git2` 0.20 with
  default features off, `chrono` 0.4, `dirs` 6, `tempfile` 3, Unix `libc`
  0.2, and Windows `windows-sys` 0.61 (`Win32_Foundation`, `Win32_Security`,
  `Win32_System_Console`, `Win32_System_JobObjects`,
  `Win32_System_Threading`). gix does the repository reads; git2 covers only
  the writes gix 0.90 has no API for (a detached linked worktree for a
  committed-tree review). `libc` and `windows-sys` let
  `ci-push` own its children's process tree and signals. It carries the
  `libgit2-sys >=0.18.3, <0.18.6` ceiling that sniff and tree-hugger carry,
  because sniff's `hyperpolyglot` links `pcre2-sys` and a newer bundled
  libgit2 collides with it at MSVC link time. Dev-dependencies add
  `biscuit-test-harness` and `test-toolkit` (workspace paths). Every crate
  was already in the lockfile, so no package is added; the
  `--no-default-features` `ci-rollup` build and the `build-tools` binaries
  link none of them.
- `unchained-ai/model_id` drops its `trybuild` dev-dependency (2026-11-10):
  its compile-pass cases are now modules of an ordinary integration test and
  its compile-fail cases run the derive's expansion in-process, so no test
  starts a nested Cargo build. It adds `biscuit-test-harness` (workspace path)
  for `manifest_dir!` and enables `proc-macro2`'s `span-locations` as a
  dev-dependency feature, so a diagnostic's line and column can be compared
  with its `.stderr` file. `trybuild` stays in the lockfile through
  `schematic`; no package is added.
- `biscuit-file/lib` adds optional `csv` 1.3 and `csv-core` 0.1.13
  (2026-11-07) behind its off-by-default `delimited` feature (in `full`), for
  the strict CSV/TSV reader `biscuit_file::delimited`. `csv` decodes the
  records; `csv-core` reports how many source bytes each field consumed, which
  gives each field's raw byte offset (the `csv` crate's own field ranges index
  its unescaped buffer). Both were already in the lockfile through
  `biscuit-tui`'s CLI (it resolves `csv` 1.4.0), so no package is added. Builds
  without `delimited` do not depend on either. `darkmatter/lib` enables
  `delimited`.
- `renderable` adds `json-five` 0.3 (2026-11-05) for structured link titles
  (`renderable::output::link_metadata`): one JSON5 interpretation of a title
  that Prose and Darkmatter share. It is the parser `biscuit-file` already
  uses (the lockfile resolves 0.3.1), so the graph gains one edge and no
  package, and `renderable` does not take a `biscuit-file` dependency.
- `renderable` adds `unicode-width` 0.2 (2026-11-05) so the Markdown fold
  measures display columns when it wraps paragraphs for an output width
  (`Width::Columns`). Many workspace crates already use it (the lockfile
  resolves 0.2.2), so the graph gains one edge and no package.
- `simplified-schema/lib` is a new workspace crate (2026-10-30) that owns the
  SimplifiedSchema language, extracted from Darkmatter. It depends on
  `biscuit-file` (`yaml`, `json5`, `file-reference-syntax`; full
  `file-reference` with its default `file` feature), `serde`, `serde_json`,
  `base64`, `thiserror`, `tracing`, and optionally `sniff`; all were already
  in the workspace graph, so the lockfile gains one package and no external
  crate. `darkmatter` adds a path dependency on it. With the language core
  (2026-10-30, later the same day) it also takes `jsonschema`,
  `fancy-regex`, `regex`, `indexmap`, `serde_yaml_ng`, `biscuit-hash`,
  `chrono` (`std` only), `url`, `renderable`, and an optional
  `biscuit-terminal` (`terminal` feature, enabled by Darkmatter); every one
  was already a Darkmatter dependency, so no external crate is added. See
  `simplified-schema/docs/dependencies.md`.
- `darkmatter-cli`, `dmls`, `claudine`, `claudine-cli`, `claudine-gen`, and
  `messenger` (its `research` feature, optional) add a path dependency on
  `simplified-schema/lib` (2026-10-30): Darkmatter no longer re-exports the
  SimplifiedSchema language, so they import its types from the owning
  crate. It was already in each graph through `darkmatter`; no package is
  added.
- `schematic-define` adds `regex` 1 and `regex-syntax` 0.8 as production
  dependencies (2026-10-23) to decide which constraint patterns a generated
  client can enforce. Both were already in the workspace graph, so the root
  lockfile and `schematic/schema/Cargo.lock` gain edges and no package. See
  `schematic/docs/dependencies.md`.
- `schematic-runtime` adds `num-bigint` 0.4 and `regex` 1 as production
  dependencies (2026-10-23) for its `validate` module: exact decimal numbers
  for numeric constraints, and lazily compiled `pattern` rules. Both were
  already in the workspace graph, so the root lockfile gains edges and no
  package; `schematic/schema/Cargo.lock` gains `num-bigint` and
  `num-integer`. See
  `schematic/docs/dependencies.md`.
- `darkmatter/lib` vendors the MIT-licensed SublimeText/Mermaid syntax
  (2026-10-24, commit `a5c6d45d1b0a99f8d4e0fdb2b5ccd7fd07809859`, Copyright
  (c) 2017 Peng Wang) as one flattened syntax under
  `darkmatter/lib/assets/syntaxes/mermaid/`, with its `LICENSE`; no crate is
  added. `darkmatter/cli` adds a path dependency on `biscuit-visualized` with
  its `clap` feature (2026-10-24) for the shared Mermaid fallback `--feature`
  names; `biscuit-visualized` was already in its graph through darkmatter, and
  `clap` already a dependency.
- `biscuit-visualized` adds, under its `image` feature (2026-10-24),
  `allsorts` 0.17.0 (Apache-2.0; `default-features = false`, feature
  `flate2_rust`, so no C zlib) to subset the font its Mermaid embedded-font
  opt-in puts into HTML pages, plus `roxmltree` 0.21.1 and `simplecss` 0.2.2
  (the versions `usvg` uses, already in the graph) and `base64` 0.22 (already
  in the graph; formerly a development dependency there). `allsorts` brings
  ten new crates into the lockfile: `aliasable` 0.1.3, `bitreader` 0.3.11,
  `glyph-names` 0.2.0, `ouroboros` and `ouroboros_macro` 0.18.5,
  `pathfinder_geometry` 0.5.1, `pathfinder_simd` 0.5.6,
  `proc-macro2-diagnostics` 0.10.1, `unicode-canonical-combining-class` 1.0.0,
  and `unicode-joining-type` 1.0.0.
- `biscuit-hash` adds an optional `json` feature (2026-10-23) that enables
  optional `serde` 1 and `serde_json` 1 for canonical (key-sorted) JSON
  rendering and hashing. Both crates were already in the workspace graph; no
  version changed. `json` does not request serde_json's `preserve_order`; the
  crate's dev-dependency on `serde_json` does, so its own tests can build maps
  with explicit insertion order.
- `biscuit-hash` adds an optional `sha256` feature (2026-11-15) that enables
  optional `sha2` 0.10.9 for lowercase-hex SHA-256 (`sha256_hash_bytes`,
  `sha256_hash_reader`). `sha2` 0.10.9 was already in the workspace graph
  through `biscuit-terminal-cli`; default features are unchanged.
- `darkmatter` enables `serde_json`'s `preserve_order`, `raw_value`, and
  `float_roundtrip` features (2026-10-22). `preserve_order` unifies into every
  package that links `darkmatter` (Claudine, DMLS, `md`, `messenger`,
  `research`, `sniff-cli`, `playa-cli`, `biscuit-icon-cli`,
  `biscuit-speaks-cli`), so `serde_json` maps there keep insertion order.
  Outputs with an alphabetical-key contract sort explicitly (`sniff`'s JSON
  output, `md schema validate --output json`, the `md hash` frontmatter hash,
  Claudine's OpenCode/Kilo inline config); any new consumer that needs a
  stable order must sort too. Written order is intended elsewhere:
  `md schema detect --output json-schema` and JSON text produced for `json`-typed
  values keep the order the author wrote. No crate is added. See
  `darkmatter/docs/dependencies.md`, which also covers how Darkmatter's
  custom JSON Schema formats read in other validators.
- `biscuit-file` enables `serde_json`'s `raw_value` feature (2026-11-07) for
  its data locators (`biscuit_file::data_locations`), which find a JSON
  pointer's byte offset in source text. See `biscuit-file/docs/dependencies.md`.
- `biscuit-visualized` drops `mermaid-rs-renderer` (2026-10-22): Merman,
  already in the graph under its `image` feature, is now its only Mermaid
  backend. `merman` is a git dependency on Ken's fork
  (`yankeeinlondon/merman`, rev `6e6b1e6554e8`, branch
  `gitgraph-commit-spacing`, which adds the gitGraph `commitSpacing` key),
  with `default-features = false` and features `svg`, `all-diagrams`, and
  `layout-cytoscape`; `png`, `native-fonts`, ELK, and `math` stay off. The
  lockfile drops `mermaid-rs-renderer`; no other package used it.
- `resvg`/`usvg` move to 0.48.1 repo-wide (2026-10-26), in
  `biscuit-terminal` and `biscuit-visualized` (both feature `image`). With
  them `tiny-skia` moves to 0.12, which encodes with `png` 0.18, so
  `biscuit-visualized`'s own `png` dependency moves to 0.18 as well (`ico`
  and `tauri-codegen` keep a separate `png` 0.17). The lockfile keeps one
  copy each of `resvg`, `usvg`, `fontdb` (0.24), `tiny-skia` (0.12),
  `rustybuzz` (0.20.1), and `ttf-parser` (0.25.1). usvg 0.48.1 uses
  `harfrust` 0.12 for drawing; the label measurer retains RustyBuzz and its
  oracle compares widths and glyphs with the rasterizer. `serde_json` resolves to
  1.0.154.
- `biscuit-visualized` adds, under its `image` feature (2026-10-22),
  `rustybuzz` 0.20.1 and `ttf-parser` 0.25.1 (the font-table parser
  RustyBuzz uses), `unicode-bidi` 0.3 and `unicode-script` 0.5 (already in the
  graph through `usvg`), and `fontique` 0.12.0 (`default-features = false`,
  features `system` and `fontconfig-dlopen`) for the OS's generic font
  family. `fontique` brings `read-fonts` 0.41, `font-types` 0.12,
  `parlance`, `linebender_resource_handle`, and, on Linux and FreeBSD,
  `yeslogic-fontconfig-sys` 6, which with `fontconfig-dlopen` loads
  `libfontconfig` at run time, so builds need no fontconfig development
  package and a host without the library skips the OS step. On macOS and Windows it
  uses `objc2-core-text` and `windows` 0.62, both already in the graph.
- `biscuit-visualized` compiles in two font assets (2026-10-22): Inter 4.1
  Regular and Bold (SIL OFL 1.1, about 0.8 MB, every OS) and Noto Emoji
  (SIL OFL 1.1, variable `wght`, about 2.0 MB, Linux builds only). Sources and
  checksums are in `biscuit-visualized/src/assets/fonts/*/README.md`.
- `biscuit-terminal` adds `icy_sixel` 0.7 (2026-10-21) as a normal
  dependency, with no cargo feature, for the Sixel graphics route. It brings
  `quantette` (with `kmeans`) and `palette` into the lockfile, plus second
  copies of `rand` (0.10), `rand_core` (0.10), and `syn` (3.0) next to the
  versions already in the graph.
- The diagram dependency direction flips (2026-10-21): `biscuit-terminal`
  drops `biscuit-visualized`, and its `image` feature now gates only `resvg`
  (SVG images and graphical rules). `biscuit-visualized` gains an optional
  `terminal` feature that depends on `biscuit-terminal` (with `image`) and
  `renderable`, and moves to edition 2024. The diagram components'
  consumers (`biscuit-terminal-cli`, `darkmatter`, `sniff-cli`,
  `worktree-cli`) depend on `biscuit-visualized` with `terminal` directly;
  `worktree-cli`'s former `biscuit-visualized` development dependency is now
  that normal dependency. Packages that depend only on `biscuit-terminal` no
  longer compile a Mermaid renderer. No crate enters or leaves the lockfile.
- Generated REST clients send through `schematic-runtime` (2026-10-12):
  the regenerated `schematic-schema` depends on `schematic-runtime` and no
  longer on `reqwest`, and re-exports the runtime, so its dependents need no
  direct runtime dependency. `homelab`, `eversolo-integration`, and
  `biscuit-speaks` add `wiremock` 0.6 as a **dev-dependency** for local HTTP
  mocks of their generated-client paths; it was already in the graph, so the
  lockfile gains edges and no package. `model-citizen` drops its unused
  `schematic-schema` dependency (it uses `schematic-definitions` only).
- `schematic-runtime` joins the workspace at `schematic/runtime/`
  (2026-10-12): the hand-written request runtime that generated REST clients
  will share. Its dependencies (`bytes`, `futures-core`, `http`, `tokio` with
  `time`, `url`) and dev-dependencies (`futures-util`, `trybuild`, and
  `tokio`'s `test-util`) were already in the graph, so the lockfile gains no
  package. See `schematic/docs/dependencies.md`.
- `schematic-runtime` adds managed sends (2026-10-12): production
  dependencies `reqwest` 0.13 (`rustls` only), `rustls` 0.23 (error type
  only), `base64` 0.22, `futures-util`, `serde`, and `serde_json`, and
  dev-dependencies `wiremock`, `rcgen`, and `tokio-rustls` for local HTTP and
  TLS mocks. All were already in the workspace graph and in
  `schematic/schema/Cargo.lock`; the lockfile gains no package.
- `darkmatter` adds `content-policy` as a normal dependency with
  `default-features = false` (2026-10-12). It is a workspace member, so the
  lockfile gains one edge and no package. The runtime baseline imports its
  `EDITOR_SCHEMA` to type `content_policy`, and Darkmatter's tests compare
  Content Policy's declaration parser with that typing. The edge runs from
  Darkmatter to Content Policy only; Content Policy's `just deps-check` still
  forbids the reverse, and `file-adapter` stays off.

- `tree-hugger-cli` adds a direct local `renderable` edge for the render-tree
  node types of biscuit-terminal's `InlineProse::to_render_nodes`, which its
  Markdown and plain Prose exports read. biscuit-terminal already depends on
  `renderable`, so this adds no new package. See
  [tree-hugger dependencies](../tree-hugger/docs/dependencies.md).

- `tree-hugger` adds a local `sniff` edge with `default-features = false`
  (2026-11-26) for the changed-file checkout and changed-source capture, and
  a direct `jsonc-parser` 0.33 edge for its strict `package.json` loader
  and its `tsconfig.json`/`jsconfig.json` loader (already in the graph through
  sniff, so no new package). Library fixtures
  add the same dev-only `git2`/`libgit2-sys` pins as the CLI.
  `tree-hugger-cli`'s changed-file selection now goes through the library; its
  own `sniff` edge remains for stats package discovery. See
  [tree-hugger dependencies](../tree-hugger/docs/dependencies.md).

- `tree-hugger-cli` adds a local `sniff` edge with `default-features = false`
  for path-only Git changed-file selection. It requests no `network`,
  `remote`, or `metrics` feature and reuses sniff's pinned gix backend without
  adding gix features. CLI fixtures add dev-only `git2` 0.20.3 (default
  features off), with `libgit2-sys >=0.18.3, <0.18.6` matching sniff's MSVC
  pin. See [tree-hugger dependencies](../tree-hugger/docs/dependencies.md)
  and [sniff dependencies](../sniff/docs/dependencies.md).

- `tree-hugger` adds `rusqlite` 0.31 (`bundled`), `postcard` 1.1
  (`default-features = false`, `alloc`) and `zstd` 0.13 (2026-11-26) for the
  persistent symbol cache, now one SQLite database of postcard-encoded,
  zstd-compressed sections. `rusqlite` and `postcard` were already in the
  lockfile; `zstd` adds `zstd`, `zstd-safe` and `zstd-sys` (bundled C
  library). See
  [tree-hugger dependencies](../tree-hugger/docs/dependencies.md).

- `tree-hugger` adds a direct `regex-syntax = "0.8"` edge (2026-12-16) to
  escape `rstest` family names in the nextest selectors blast radius emits
  (already in the graph; no new package), and `nextest-filtering = "=0.21.3"`
  as a **dev-dependency**, the filterset parser of nextest 0.9.140, to check
  those selectors against a frozen nextest listing. The dev-dependency adds
  `guppy`, `nextest-metadata`, `target-spec`, `miette` and their dependencies
  to the lockfile, and raises the workspace's `regex` (1.12.4),
  `regex-syntax` (0.8.11) and `winnow` (1.0.3) to the patch releases it
  requires. Its tests also name `guppy` and `nextest-metadata` as
  dev-dependencies (at the versions `nextest-filtering` already brings in;
  no new package) to compile filtersets against a fixture package graph.
  See `tree-hugger/docs/dependencies.md`.

- `tree-hugger` adds a direct `unicode-normalization = "0.1"` edge for Rust
  identifier NFC comparison. It was already present in the workspace graph;
  this adds no new package. JS/TS identity decodes Unicode escapes without
  normalization. See `tree-hugger/docs/dependencies.md`.

- `renderable` adds `pulldown-cmark` 0.13 as a **dev-dependency** with
  `default-features = false` (2026-10-03). It was already in the graph through
  `darkmatter`, so the lockfile gains one edge and no package. Its tests parse
  the output of `renderable::markdown::code_span` with a real CommonMark
  parser to prove every value round-trips as one code span.
- `observed-mqtt`, `observed-mqtt-cli`, `observed-mqtt-daemon`, and `observed-mqtt-mcp` join the workspace
  (2026-12-24). Behind `observed-mqtt`'s off-by-default `engine` feature are two MQTT
  clients, `rumqttc-next` and `rumqttc-v4-next` (both `=0.35.0`, with rustls on
  `ring`), and `sqlx`
  `=0.8.0`, the version `research` already locks and the one whose
  `libsqlite3-sys` 0.28 matches `rusqlite` 0.31, so the workspace still links one
  SQLite. `observed-mqtt-mcp` adds `rmcp` `=3.17.0` beside the 0.13 that `rig-core` pins.
  The lockfile gains 18 third-party packages, all under permissive licenses, and
  moves no existing version. The `engine` feature also takes `fs4` 0.13,
  `futures-util`, `async-tungstenite` 0.35, `rustls-native-certs` 0.8, and
  `tracing`, and its tests take `rcgen` and `tokio-rustls`. The default build
  holds the client of a running `mqttd`, so it takes `biscuit-hash`, `dirs`,
  `sniff`, `tokio`, and on Windows `windows` 0.62. `observed-mqtt-daemon` adds `tokio`,
  `tracing`, and `tracing-subscriber` without `tracing-log`, because the MQTT
  clients write payloads to the `log` crate. `observed-mqtt-cli` adds `biscuit-terminal`,
  `renderable`, `clap_complete`, `tempfile`, `base64`, `tokio`, `biscuit-tui`, `biscuit-file`,
  and `crossterm` 0.29, and its tests
  `csv`, `insta`, and `simplified-schema`. `observed-mqtt-mcp` also takes `tokio`,
  `tokio-util`, `tracing`, and `tracing-subscriber` without `tracing-log`, and its
  tests `jsonschema`, `insta`, and rmcp's client. The container tests of
  `observed-mqtt-daemon` read YAML and TOML with `serde_yaml_ng` and `toml`. The default build of `observed-mqtt` also takes
  `rustls` 0.23 (checks certificate files), `toml_edit` 0.25 (edits the
  configuration), `zeroize` 1.8, `biscuit-file` without default features, and on Unix
  `rustix` 1.1 (2026-12-26). The `engine` feature also names `rumqttc-core-next` `=0.35.0`
  and `tokio-rustls`, which its MQTT clients already use. `observed-mqtt-daemon` takes `plist`,
  `roxmltree`, `sniff`, `zeroize`, and on Windows `windows` 0.62 to run as a background
  service, and `observed-mqtt-mcp` takes `base64` and rmcp's `elicitation` feature. `biscuit-tui` takes `zeroize` for its masked input. All were
  already in the graph. `just deps-check` in
  `observed-mqtt/` fails the lint when a
  front end links the engine or the daemon links a user interface. See
  `observed-mqtt/docs/dependencies.md`.
- `content-policy` (library) and `content-policy-cli` join the workspace
  (2026-09-29). No crate is new to the graph. The
  library takes `biscuit-file` with `default-features = false` and only `yaml`,
  so a policy check never builds Biscuit File's PDF crates, and its
  off-by-default `file-adapter` feature adds only `biscuit-file/file-reference`.
  `just deps-check` in `content-policy/` fails the lint when either feature set
  reaches a PDF crate or a Darkmatter crate. See
  `content-policy/docs/dependencies.md`.
- `biscuit-test-harness` adds a Linux-only `x11rb = "0.13.2"` edge with
  `default-features = false` and only the `xtest` feature (2026-09-28). The
  crate is pure Rust and was already in the graph through `clipboard-rs`, so
  the lockfile gains one edge and no package. `src/xvfb.rs` uses it to focus a
  window and press keys through XTEST on a private `Xvfb` display, which
  avoids depending on an installed `xdotool`.
- `sniff` uses `rustls` 0.23 with `ring` and `rustls-platform-verifier` 0.7
  for Windows WAN IP lookups under the optional `network` feature. Both
  crates were already in the lockfile. See `sniff/docs/dependencies.md`.
- `sniff` moves `tempfile` 3 from a dev-dependency to a regular one
  (2026-11-24) for the private profile folder of a Windows PowerShell shell
  probe. It was already in sniff's graph through `gix-odb`, so no package is
  added. See `sniff/docs/dependencies.md`.
- `sniff` adds `jsonc-parser` 0.33.2 (`serde` feature) (2026-09-26,
  `2026-09-26-lockfile-corroboration`) for `bun.lock`, `rush.json`, and Rush
  configuration, all JSON with comments. It is the only new crate in the
  graph. It streams, so peak memory stays flat for large lockfiles.
  `json-five`, already present through `biscuit-file`, was rejected because it
  builds a full AST. See `sniff/docs/dependencies.md`.

- Every `reqwest` edge in the workspace sets `default-features = false` and
  re-lists `default-tls`, `charset`, and `http2`. The one default this drops is
  `system-proxy` (`hyper-util/client-proxy-system`), which removed
  `system-configuration`, `system-configuration-sys`, `windows-registry`, and
  `core-foundation 0.9` from the graph. **`default-tls` is re-listed
  deliberately** — it resolves to rustls (with `rustls-platform-verifier`, so
  the OS trust store) under reqwest 0.13 and to native-tls under 0.12, so
  dropping it would silently switch a TLS backend. `messenger/lib` moved to
  0.13 on 2026-10-03, which took native-tls out of the workspace graph and
  OpenSSL out of every shipped CLI on every target; that is what lets
  `claudine-cli` build for Linux, musl included, with no `libssl`.
  `openssl-sys` remains only on Linux, through `git2`'s HTTPS transport, a
  dev-dependency of `darkmatter` (check with
  `cargo tree --workspace --target all -e normal,build,dev -i openssl-sys`). reqwest 0.12 remains only in
  `biscuit-location`, `schematic-oauth` (pinned by `oauth2 5.0`), and
  `chromiumoxide 0.7`, all on rustls. What `system-proxy` provided was narrow: a *manually* configured
  HTTP/HTTPS `host:port` from macOS System Settings or the Windows
  `Internet Settings` registry key. It never read PAC/auto-configuration, WPAD,
  SOCKS, Keychain credentials, or — on macOS only — the system bypass list, so
  it could route a host the user had explicitly excluded through a proxy.
  `HTTP_PROXY`/`HTTPS_PROXY`/`ALL_PROXY`/`NO_PROXY` and explicit
  `ClientBuilder::proxy` are unaffected, and Linux never had the system path at
  all. It also cost ~3 s per process on macOS: the `SCDynamicStore` probe walks
  the executable's own directory via `CFBundleGetMainBundle`, which is
  pathological for test binaries in `target/debug/deps`. A crate that adds
  `reqwest` should copy this shape rather than take the defaults.
- `claudine-cli` adds a direct `sysinfo = "0.38.2"` edge (2026-09-17, research
  metadata pipeline Phase 5). The crate was already in the graph through
  `sniff`, so the lockfile gains one edge and no package. Process-start
  identity uses it to check a recorded worker's process start time before
  signaling that PID. See [`claudine/docs/dependencies.md`](claudine/docs/dependencies.md).
- `scripts/` (package `repo-deps`) is a **root Cargo workspace member**. It
  carried a nested `[workspace]` stanza and its own `scripts/Cargo.lock` until
  the 2026-09-13 cicd-redundancies fix; both are deleted, `"scripts"` is in the
  root `members` list, and the package now resolves against the one root
  `Cargo.lock`, the one root `target/`, and the root `.config/nextest.toml`
  whether Cargo is invoked from the repository root or from `scripts/`. **No
  dependency version changed to make this possible** — `rstest 0.23`,
  `quick-xml 0.38`, and `toml 1.0` unified with what the root already resolved.
  Build output that used to land in `scripts/target/` is stale; it is gitignored
  and no recipe cleans it up. Call sites select the package rather than its
  manifest: `-p repo-deps`, not `--manifest-path scripts/Cargo.toml`.
- `repo-deps` keeps `publish = false`, so root-workspace membership does not
  enroll it in release-plz or the maintenance audit. Its bins are split across
  three feature levels: `build-tools` carries `biscuit-hash`,
  `biscuit-terminal`, `object`, and `find-msvc-tools`; the default `local-tools`
  includes `build-tools` and adds `cargo_metadata`, `ctrlc`, and `sniff`, plus
  `ci-push`'s `gix`, `git2`, `chrono`, `dirs`, `tempfile`, `tokio`,
  `async-trait`, `libc`, and `windows-sys`; and
  the always-runs merge-gate build stays
  `cargo build -p repo-deps --no-default-features --bin ci-rollup`, which links
  none of them.
- `repo-deps` gains a path dependency on `biscuit-hash`. The `ci-build`
  compiler-work counter names its event files by an xxHash digest of the rustc
  command line, and the Python planner (`scripts/ci/affected_scope.py`, since
  retired) computed every planned build key through the same boundary — two
  hashing implementations in one contract is how digests silently diverge.
  The Rust `ci-planner` now calls the same `biscuit_hash::planned_build_key`
  in-process. No crate was added for this; `biscuit-hash` and
  `biscuit-terminal` moved into the `build-tools` feature that `local-tools` now
  includes. The split exists because the Python planner called `ci-build` on every scope
  calculation, including the pre-push hook's: gating it at `local-tools` would
  make resolving a plan compile sniff's duckdb and gix closure to answer a hash.
  `ci-rollup`, the always-runs merge-gate binary, still links none of the
  monorepo's crates: it is built `--no-default-features`, which deselects both
  features. That `biscuit-hash` dependency now enables its `blake3` feature as
  well: `ci-build produce` checksums the archives and sidecars it emits with
  BLAKE3 (a cryptographic digest, for artifacts crossing a machine boundary)
  while xxHash stays the fast identity hash for plan keys and counter events.
  `biscuit-hash` gained `blake3_hash_reader` for it, so a multi-hundred-megabyte
  archive is streamed rather than read into memory, and no second hashing
  boundary enters the contract. `blake3` was already an optional `biscuit-hash`
  dependency; no crate was added.
- `worktree` uses `cap-std` 4 to keep source and destination directory handles
  through included-file copying, so a link swap cannot redirect a copy outside
  either checkout. It uses `reflink-copy` 0.1.30 for handle-based block clones
  on Linux and Windows, and the macOS `fclonefileat` API for cloning from an
  open source handle. Filesystems without cloning support use a byte copy.
- `tools/test-audit` is a TypeScript pnpm-workspace member (registered in the
  root `pnpm-workspace.yaml`, pinned through the root `pnpm-lock.yaml`), not a
  Cargo package. It depends on `fast-xml-parser` (JUnit reports),
  `web-tree-sitter` + `tree-sitter-rust` (prebuilt wasm; source-side test
  attribute scans), and `zod` (area configuration validation), with
  `typescript`, `tsx`, and `vitest` as dev dependencies. Node is provisioned
  only for `test-toolkit`'s `ubuntu-latest` companion-suite cells, which own
  the tool's typecheck and Vitest suites; Rust test legs never do.
- `tools/evidence-store` is a TypeScript pnpm-workspace member (registered in
  the root `pnpm-workspace.yaml`, pinned through the root `pnpm-lock.yaml`),
  not a Cargo package. It depends on `jose` 6.2.17 (GitHub OIDC JWT
  verification); SHA-256 comes from the runtime (`node:crypto`, which the
  Worker gets through `nodejs_compat`, and Web Crypto), with `wrangler` 4.160.1,
  `@cloudflare/vitest-plugin` 1.7.0 (Workers-runtime tests; it replaces the
  deprecated `vitest-pool-workers`), `@cloudflare/workers-types`, `vitest`
  4.1.12 (newer than `test-audit`'s 3.2.4 because the plugin requires
  Vitest 4), `typescript`, `tsx`, `yaml`, and `@types/node` as dev
  dependencies. No CI cell runs it and no job provisions Node for it; its
  checks run locally through `just evidence-store <recipe>`.
- `biscuit-test-harness` uses `tempfile` as a regular dependency for the
  private directories its Kitty and Xvfb instances own for their lifetime.
- `playa/lib` uses `fs4` for its private cross-process spool locks,
  `biscuit-hash` for stable user/cache fingerprints, `chrono` for protocol
  deadlines, and `windows-sys` for atomic replacement on Windows (its
  detached-child setup moved to `sniff::process::configure_detached_child`,
  so it no longer enables `Win32_System_Console`; `sniff`'s `windows`
  dependency enables it instead). `playa-cli`
  uses the `biscuit-file` file-reference and portable-path authorities at the
  CLI boundary; the library remains independent of CLI path syntax.
- `biscuit-speaks/lib`'s optional `playa` feature enables
  `playa/native-playback`; Linux CI therefore provisions `libasound2-dev`
  alongside `espeak-ng`. It uses `biscuit-hash` xxHash for content-addressed
  TTS audio cache names. See
  [`biscuit-speaks/docs/dependencies.md`](./biscuit-speaks/docs/dependencies.md).
- `tools/test-toolkit` uses `fs4` for `LockedAudioSpool`, the one publication
  fixture for Playa's detached spool. It takes Playa's `worker.lock` and
  `queue.lock` in the scheduler's order so a test cannot release worker
  ownership over a record a publisher committed during cleanup. `fs4` is an
  unconditional dependency rather than feature-gated like the crate's binary-only
  `clap`/`sysinfo`: it resolves to `rustix`/`windows-sys`, which every
  dev-dependent already builds. Its adopters — `playa-cli`, `biscuit-speaks/lib`,
  `claudine/lib`, and `claudine-cli` — dropped their own `fs4` dev dependencies
  and their divergent local copies of the guard. `serde_json` is a regular
  rather than a development dependency because `fake_editor` writes and reads
  its JSON report from library code; the crate's existing
  `biscuit-test-harness` dependency already builds it, so the graph is
  unchanged. `toml` 1.x is a regular dependency for `test_layout`, the layout
  gate each consolidated package's Level 1 binary calls to read its
  `Cargo.toml` (`autotests` and every `[[test]]` path). `unicode-ident` is a
  regular dependency for the same gate, which must recognize identifiers by
  Rust's Unicode (XID) rules so a macro named `café` cannot expose a dormant
  `mod`; `proc-macro2` already builds it, so the graph is unchanged. `libc`
  is a Unix-only regular dependency for `fake_editor`, which ignores `SIGTERM`
  on request; `biscuit-test-harness` already builds it, so the graph is
  unchanged.
  `expectrl` 0.8 is a unix-only development dependency for
  `kache_init_contracts`, which answers `_ensure-kache`'s below-floor `[y/N]`
  prompt through a PTY (the prompt appears only when stdin is a terminal).
  `claudine-cli`, `sniff-detection-cli`, `biscuit-tui-cli`, and `biscuit-terminal`
  already build the same version.
  `biscuit-hash` (default `xx_hash` feature) is a unix-only development
  dependency for the kache fixture, which keys the fake executables it
  shares across fixtures by content; it is the repository's hashing
  authority, so the fixture uses it rather than `DefaultHasher`.
- `biscuit-speaks-cli` uses `fs4` and `sysinfo` as development dependencies
  to wait for detached audio test ownership and terminate only fixture-owned
  executables when cooperative cleanup times out.
- Both Claudine crates explicitly enable `playa/native-playback`; their Linux
  native policy includes `libasound2-dev`. Their direct `biscuit-file` and
  `biscuit-hash` edges remain composition/MCP/session authorities rather than
  substitutes for Playa's spool path and fingerprint authorities.
- `unchained-ai/lib` aliases `xpty` as `portable-pty` so the existing
  cross-platform PTY API remains stable while Windows ConPTY sessions avoid
  cursor inheritance, whose open-time handshake cannot be answered through
  `portable-pty` before its pipe handles are returned.
- `messenger/lib` uses `test-toolkit` only as a development dependency so its
  desktop-stub resolver tests restore `MESSENGER_STUB_BIN_DIR` safely while
  serializing process-environment mutation.
- `biscuit-file` uses `test-toolkit` only as a development dependency, for the
  `test_layout` gate in its consolidated `l1` test binary. It adds no crate to
  the workspace: every crate it brings is already in `Cargo.lock`.
- `biscuit-terminal-cli` keeps its optional `terminal-tests` dependency on
  `test-toolkit` and also declares it as a development dependency, for the
  `test_layout` gate in its consolidated `l1` test binary. It adds no crate to
  the workspace: every crate it brings is already in `Cargo.lock`.
- `claudine-gen` keeps its optional `terminal-tests` dependency on
  `test-toolkit` and also declares it as a development dependency, for the
  `test_layout` gate in its consolidated `l1` test binary. It adds no crate to
  the workspace: every crate it brings is already in `Cargo.lock`.
- `schematic-gen` keeps its optional `terminal-tests` dependency on
  `test-toolkit` and also declares it as a development dependency, for the
  `test_layout` gate in its consolidated `l1` test binary. It adds no crate to
  the workspace: every crate it brings is already in `Cargo.lock`.
- `worktree/lib` uses `test-toolkit` only as a development dependency, for
  `EnvGuard`, which restores `WT`, `HOME`, and `USERPROFILE` after the
  base-directory precedence tests even when one panics. It adds no crate to the
  workspace: every crate it brings is already in `Cargo.lock`.
- `tree-hugger` uses `test-toolkit` only as a development dependency, for the
  `test_layout` gate in its consolidated `l1` test binary. It adds no crate to
  the workspace: every crate it brings is already in `Cargo.lock`.
- `tree-hugger-cli` depends on `rayon` (the same `1.10` requirement as
  `tree-hugger`) to analyze scanned files on worker threads; output order is
  still file order. The lockfile gains one edge and no package.
- `tree-hugger-cli` uses `biscuit-hash` (`blake3` feature) only as a
  development dependency, so its cache-upgrade test can compute the
  persistent-cache key `hug` used before the extractor revision existed
  without calling the code under test. `tree-hugger` already depends on
  `biscuit-hash` with the same feature, so the lockfile gains one edge and no
  package.
- `biscuit-tui-cli` keeps its optional `terminal-tests` dependency on the
  workspace `biscuit-test-harness` and also declares it as a development
  dependency, so the `test_layout` gate in its feature-less `l1` test binary
  resolves the crate through `manifest_dir!()` on the WSL2 nextest-archive leg.
  `Cargo.lock` is unchanged: the edge already existed.
- `messenger/lib` depends on `darkmatter`, `biscuit-file` (only
  `file-reference`), `biscuit-hash`, and `serde_path_to_error` only through its
  opt-in `research` feature (`messenger::research`: typed loading and semantic
  validation of the provider research contract). Darkmatter is also a
  development dependency with `effects-instrumentation`, so
  `tests/research_corpus.rs` can assert that research validation builds no
  effect engine and attempts no network access. Ordinary send builds
  (no-default, default, and `desktop` features) depend on none of them.
  `research` also enables the library's existing optional `sniff` dependency
  (already used by `desktop`), whose Git work-tree discovery lets `prepare`
  refuse a research root below the Git top level; no crate was added.
- `messenger/lib` adds an optional `sysinfo = "0.38.2"` edge through its
  `research` feature (and as a development dependency): the research runner
  finds and kills a stopped sequence's descendant processes, checking each
  PID's start time before signaling it. The crate was already in the graph
  through `sniff`, so the lockfile gains one edge and no package.
- `messenger/lib` also uses the workspace `biscuit-test-harness` as a
  development dependency for `manifest_dir!()`, so its research fixture tests
  resolve the corpus at run time and still find it on the WSL2 nextest-archive
  leg. No new external crate was added.
- `messenger/cli` enables `messenger`'s `research` feature unconditionally for
  the `messenger research` maintenance commands, so the `messenger` binary
  carries those four crates; the library's send-only builds are unchanged. Its
  `tests/research_cli.rs` uses the workspace `biscuit-test-harness` as a
  development dependency for `bin_exe!`, so the binary resolves on the WSL2
  nextest-archive leg. No new external crate was added. It also names
  `biscuit-file` (only `file-reference`) directly, already in the tree through
  that feature, so `messenger research validate` resolves its document
  arguments with `FileReference`.
- `worktree/lib` uses `biscuit-hash` for the SHA-pair cache file name. The cache
  stores deterministic ahead/behind and clean-merge results under the user cache
  directory, keyed by canonical repo-root xxHash plus the compared pair of tip
  SHAs (target and branch). The fork-origin records
  (`<repo hash>.fork-origins.json`) share that directory and key, as do
  `wt list`'s 60-second open-PR store (`<repo hash>.prs.json`, fetched through
  `sniff`'s blocking `open_pull_requests`) and `wt remove`'s ten-minute handoff
  records (`<repo hash>.handoff-<token>.json`, which name the saved removal's
  operation id). The handoff token is 128 bits from `getrandom` 0.4, and the
  removal store's per-worktree lock file name is BLAKE3 through
  `biscuit-hash`'s `blake3` feature. `worktree/lib` also enables `sniff`'s
  `remote` feature for the blocking PR lookup behind `wt remove`'s Safe tier,
  and uses `biscuit-file` (no default features, `file-reference` only) for
  `canonicalize_simplified` and for `home_dir()`, the environment-first home
  lookup behind `~/.worktree.json` and the setup candidates. Both crates pin
  `gix = "=0.90.0"`, so the feature builds no second `gix`.
  It uses `fs4` 0.13 (already in the workspace graph through `playa`) for the
  nonblocking lock on `<repo hash>.prs.lock`, which lets only one background
  refresh of the PR store make a request; the PR store binds its answer to a
  `biscuit-hash` BLAKE3 digest of `origin`'s URL.
  `wt remove`'s recovery store (`<common-git-dir>/wt-removal/`) reuses `fs4`
  for its per-worktree operation lock, `getrandom` for its operation IDs, and
  `sniff`'s `NativeString` and `FileIdentity` for lossless paths and native
  identities (and `PathUsageReport` to read an earlier `wt`'s record when it
  is migrated). On Unix it adds a
  direct `libc` 0.2 dependency (already in the workspace graph) for `geteuid`
  in the store's owner check, `O_NOFOLLOW` when reading a record, and plain
  `fsync` on Apple platforms, where std's `sync_all` issues the much slower
  `F_FULLFSYNC`. The same `libc` supplies the quarantine move's
  no-replacement renames, `renameat2(RENAME_NOREPLACE)` on Linux and
  `renamex_np(RENAME_EXCL)` on macOS. On Windows the move uses `windows-sys`
  0.61 (the workspace's version; `Win32_Foundation`,
  `Win32_Storage_FileSystem`, and `Win32_Security`, which `CreateFileW`
  needs) for `SetFileInformationByHandle(FileRenameInfo)` without
  replacement and `FileIdInfo` directory identities; the same features serve
  the deletion engine's handle-relative deletes and the mount table's volume
  enumeration. `std::fs::rename` is not used for the move because it may
  replace an existing destination. `wt remove` watches no filesystem
  activity, so it depends on no watcher crate (`notify`, `inotify`,
  `fsevent-sys`).
- `worktree/lib` uses `chrono` 0.4 (no default features; `clock` and `std`,
  as `worktree/cli` already builds it) to show a process's start time in local
  time in `wt remove`'s warnings (`remove::facts`). Sniff reports the time as a
  `chrono` UTC value; no crate was added to the lockfile.
- `worktree/lib` uses `gix` (pinned `=0.90.0`, the version `sniff` builds, with
  `sha1`, `revision`, and `parallel`, all of which `sniff` already enables) to
  read repository metadata in-process: `origin`'s URL, the default branch,
  branch-name validity, `core.sshCommand`, ref targets, every branch tip, and
  the `wt list` graph's commit history (shared by the gather's threads, hence
  `parallel`). Each read replaced a git process, which costs ~47 ms on Windows.
- `worktree/cli` uses `ctrlc` 3.4 (already built for `repo-deps`), with its
  `termination` feature, so Ctrl-C, Ctrl-Break, `SIGTERM`, or `SIGHUP` stops
  `wt remove` at the next deletion entry boundary with a saved
  report instead of killing it. `signal-hook` (used by `claudine-cli`) was
  not chosen because it does not handle Windows console control events.
- `worktree/cli` uses `insta` as a development dependency to snapshot the shell
  wrappers `wt --completions` generates and the `wt list` table, and
  `serde_json` (development) to seed the PR store and edit a handoff record in
  its tests. `base64` and `image` (PNG only), both development, decode the
  graph image `wt` transmits and the Kitty window screenshot in
  `level2_graph_in_kitty.rs`. No new external crate was added; both were
  already in the workspace graph. `xpty` 0.3.6 is a Windows-only development
  dependency that opens the ConPTY pseudoconsole `level2_powershell_remove.rs`
  runs PowerShell in; `unchained-ai/lib` already builds it (as `portable-pty`),
  and `claudine-cli` uses it the same way for a typed Ctrl+C test.
  `sysinfo` 0.38 (development) finds the detached `wt internal-refresh`
  worker in `list_prs.rs` and reads its working directory on every OS;
  `sniff` already builds the same version. On Windows it is also a normal
  dependency: `wt remove` reads its own parent process (PID and name),
  which std exposes only on Unix, so the caller's shell is not listed as a
  program using the worktree and is named when it blocks the removal. The workspace's own
  `biscuit-visualized` (`terminal` feature, a normal dependency for the
  `GitGraph` component) also gives the graph tests
  `MermaidDiagram::gitgraph_geometry`, the laid-out graph the image is drawn
  from, so they can check merge parents and tag bounds without reading pixels.
- `claudine/contract` (`claudine-contract`) implements
  `biscuit_contract::inference::InferenceAdapter` over a Claudine
  non-interactive, tool-free agentic-CLI session. It is the one crate that
  depends on **both** `biscuit-contract` and `claudine` (lib); it must not
  depend on `claudine-cli`. Beyond those two it adds `async-trait`, `tokio`,
  `serde_json`, `jsonschema` (`0.55`, the workspace-wide pin, for adapter-owned
  Draft 2020-12 validation), `tempfile` (isolated session CWD), `thiserror`,
  and `tracing`. See
  [`claudine/contract/docs/dependencies.md`](./claudine/contract/docs/dependencies.md).
- `unchained-ai/contract` (`unchained-ai-contract`) implements
  `biscuit_contract::inference::InferenceAdapter` over the `unchained-ai`
  single-turn execution surface and capability-based model resolver. It is the
  one crate that depends on **both** `biscuit-contract` and `unchained-ai`
  (lib); it must not depend on `unchained-ai-cli`. Beyond those two it adds
  `async-trait`, `tokio`, `serde_json`, `jsonschema` (`0.55`, the workspace-wide
  pin, for adapter-owned Draft 2020-12 validation), `thiserror`, and `tracing`.
  See
  [`unchained-ai/contract/docs/dependencies.md`](./unchained-ai/contract/docs/dependencies.md).
- `biscuit-contract/lib` is a provider-neutral inference contract crate. It
  depends only on `async-trait` (object-safety for `Arc<dyn
  InferenceAdapter>`), `serde_json` (JSON Schema + structured payloads), and
  `thiserror` (error impl). `tokio` is permitted in `[dev-dependencies]` only
  for `#[tokio::test]`. See
  [`biscuit-contract/docs/dependencies.md`](./biscuit-contract/docs/dependencies.md)
  for the full rationale and forbidden-class list.
- `biscuit-terminal/lib` reads terminal-app config values via its `app_metadata`
  module. Structured formats (TOML/YAML/JSON5) are parsed through a
  `default-features = false` path dependency on `biscuit-file`
  (`features = ["toml","yaml","json5"]`), which normalizes each to a single
  `serde_json::Value` so one shared dot-path resolver reads them all — the
  underlying `toml` / `serde_yaml_ng` / `json-five` parsers stay *indirect*. The
  only structured parser added **directly** is `plist` (v1), for iTerm2 / Apple
  Terminal XML+binary property lists. It also uses `url` (v2.5) to convert
  filesystem paths into portable OSC8/file-link targets. No dependency cycle:
  `biscuit-file` does not depend on `biscuit-terminal`.
- `biscuit-terminal/cli` adds a path dependency on `sniff/lib` for
  `bt about [APP]` install detection. The library remains sniff-free; this
  dependency is CLI-only._
- `biscuit-terminal/cli` adds a path dependency on `darkmatter/lib` (which has
  no default features) and installs its syntax-highlighting code renderer in
  every command that renders code blocks, so `bt` and `md` highlight
  identically. Neither `biscuit-terminal/lib` nor `biscuit-visualized` depends
  on darkmatter or syntect (`cargo tree -p biscuit-visualized -p
  biscuit-terminal` lists neither), so the chain `bt` → darkmatter →
  biscuit-visualized → biscuit-terminal has no cycle.
- `biscuit-file/lib` uses `url` for HTTP(S) file-reference classification and
  gates `reqwest`, `bytes`, and `tokio` behind the off-by-default `fetch`
  feature for policy-enforced HTTP access.
- `biscuit-file/lib` gates `csv` and `csv-core` behind the off-by-default
  `delimited` feature for its strict CSV/TSV reader.
- `darkmatter/lib` enables `biscuit-file/fetch` and uses `reqwest`, `tokio`,
  and `url` for remote URL composition, persistent remote cache revalidation,
  and side-effect `http_post` host-policy enforcement.
- `claudine-gen` uses `biscuit-file`'s `file-reference` feature to resolve
  schema-constrained empirical research fixtures relative to their topic.
- `darkmatter/lib` enables `biscuit-hash`'s `blake3` feature for the `ctx.sid`
  digest, and takes direct `ipnet` (CIDR filters and ICMP grants, already
  resolved through `sniff`) and `getrandom` (the `ctx.id`/`ctx.sid` execution
  nonce) dependencies.
- `darkmatter/lib` takes a direct `fancy-regex` dependency (already in the tree
  transitively via `jsonschema`) so SimplifiedSchema pattern-key literal
  precedence (Feature C) can emit negative-lookahead `patternProperties`: such
  schemas opt into `jsonschema`'s backtracking `fancy-regex` engine, while every
  lookaround-free schema stays on the linear (ReDoS-safe) `regex` engine.
- `darkmatter/lib` takes a direct `base64` dependency (already in the tree) for
  the payload of the `{{!data:v1:…}}` literal token, which stores one
  frontmatter string as data (unpadded URL-safe alphabet).
- `darkmatter/dmls` (`darkmatter-lsp`) is the Darkmatter Language Server. Protocol
  stack: `lsp-server` (stdio framing, in-memory test connections) +
  `lsp-types` (LSP 3.17 types) + `crossbeam-channel` (the channel family
  `lsp-server` exposes; worker pool later). `line-index` (rust-analyzer's
  crate) backs the source-map module and never leaks past it; `rlsp-yaml-parser`
  (lossless byte-span YAML) backs the Phase-7 `FrontmatterAst` overlay and
  likewise never leaks past it; `url` supplies
  file-URI ↔ path conversion (`lsp-types` 0.97's `Uri` has none); `toml`
  parses `.dmls.toml`; `tracing`/`tracing-subscriber` log to stderr or
  `--log-file` only (stdout is reserved for LSP framing). Workspace discovery
  (Phase 3) uses `ignore` (gitignore-aware walk, symlinks not followed) +
  `globset` (include/exclude globs). Wiki-link resolution (Phase 5 / R-8) uses
  `unicode-normalization` for NFC so a vault resolves identically across OSes.
  Semantic authorities: `darkmatter` (lib),
  `biscuit-file` (`file-reference` feature, default features off), and
  `biscuit-hash` (xxHash content-hash identity for graph invalidation).
  `rusqlite` (`bundled`) holds the persistent per-file facts store. See
  [`darkmatter/docs/dependencies.md`](./darkmatter/docs/dependencies.md).
- `darkmatter/dmls/zed-dmls-cli` (`zed-dmls-cli`) stages the Zed extension in
  a stable per-user data directory and diagnoses the native binary, dev
  registration, manifest, and bounded Zed log tail. It uses `sniff` for one
  request-scoped host/executable observation, `dirs` for platform data roots,
  and `biscuit-terminal` for `TerminalRenderable` output.

## Structure

This is a Rust workspace with the following modules:

- `Cargo.toml` - Root workspace configuration
- `biscuit-contract/lib/Cargo.toml` - Shared provider-neutral inference contract (async-trait, serde_json, thiserror)
- `biscuit-file/lib/Cargo.toml` - File format utilities (PDF, TOML, YAML)
- `biscuit-file/cli/Cargo.toml` - File utilities CLI (`bf`)
- `biscuit-hash/lib/Cargo.toml` - Hashing library (xxHash, BLAKE3, Argon2id)
- `evidence-client/lib/Cargo.toml` - CI evidence in R2: qualification and recording (async-trait, biscuit-file, biscuit-hash, bytes, flate2, futures-core, gix, http, object_store, quick-xml, reqwest, roxmltree, rustls, thiserror, tokio, unicode-general-category, uuid, webpki-roots, zip)
- `evidence-client/cli/Cargo.toml` - Evidence client CLI (`evidence-client`) (async-trait, biscuit-terminal, clap, renderable, reqwest, serde_json, tokio)
- `biscuit-hash/cli/Cargo.toml` - Hashing CLI (`bh`)
- `change-detection/lib/Cargo.toml` - Advisory change and blast-radius reports over Git comparisons (sniff, tree-hugger, biscuit-file, biscuit-hash, gix, cap-primitives, similar, glob, serde, serde_json)
- `change-detection/cli/Cargo.toml` - Change report CLI (`change`) (clap, biscuit-terminal, renderable, serde_json)
- `content-policy/lib/Cargo.toml` - Content policy evaluation and renewal for Markdown frontmatter (serde, serde_json, chrono, biscuit-hash, biscuit-file with only `yaml`)
- `content-policy/cli/Cargo.toml` - Content policy CLI (`policy`) (clap, clap_complete, biscuit-terminal, chrono)
- `biscuit-icon/lib/Cargo.toml` - Curated offline domain icons + on-demand Iconify lookup (renderable, biscuit-terminal, rusqlite bundled, reqwest, strum)
- `biscuit-icon/cli/Cargo.toml` - Icon CLI (`icon`) (clap, clap_complete unstable-dynamic, color-eyre)
- `biscuit-speaks/lib/Cargo.toml` - Cross-platform TTS library (native-first Playa feature, xxHash audio cache, detached preparation)
- `biscuit-terminal/lib/Cargo.toml` - Terminal detection, image rendering, diagrams
- `biscuit-terminal/cli/Cargo.toml` - Terminal inspector CLI (`bt`) (darkmatter for code highlighting)
- `claudine/lib/Cargo.toml` - Universal hook/event handler for agentic CLIs
- `claudine/contract/Cargo.toml` - InferenceAdapter over tool-free agentic-CLI sessions (biscuit-contract, claudine, jsonschema, tempfile)
- `claudine/cli/Cargo.toml` - Hook manager CLI (`claudine`)
- `darkmatter/lib/Cargo.toml` - Markdown parsing, rendering, syntax highlighting (ignore for missing-reference basename suggestions)
- `darkmatter/cli/Cargo.toml` - Markdown renderer CLI (`md`)
- `darkmatter/dmls/Cargo.toml` - Darkmatter Language Server (`darkmatter-lsp`) (lsp-server, lsp-types, line-index, rlsp-yaml-parser, ignore, globset, unicode-normalization, biscuit-hash, rusqlite bundled)
- `darkmatter/dmls/zed-dmls-cli/Cargo.toml` - Stable Zed extension staging and diagnostics (`zed-dmls`) (sniff, dirs, biscuit-terminal, clap, toml)
- `homelab/lib/Cargo.toml` - Homelab device control library
- `homelab/cli/Cargo.toml` - Homelab CLI (`homey`)
- `model-citizen/lib/Cargo.toml` - Local LLM model management library
- `model-citizen/cli/Cargo.toml` - Model management CLI (`model`)
- `unchained-ai/model_id/Cargo.toml` - Proc-macro for model ID derivation
- `observed-mqtt/lib/Cargo.toml` - MQTT history contract, configuration editor, and `mqttd` client (tokio, sniff, rustls, toml_edit, zeroize), plus collection and storage behind `engine` (rumqttc-next, rumqttc-v4-next, sqlx, toml, uuid)
- `observed-mqtt/cli/Cargo.toml` - MQTT history CLI (`mqtt`) (clap, clap_complete, biscuit-terminal, renderable, tempfile, tokio)
- `observed-mqtt/daemon/Cargo.toml` - MQTT collector daemon (`mqttd`) (clap, tokio, tracing-subscriber, plist, roxmltree, sniff)
- `observed-mqtt/mcp/Cargo.toml` - MQTT history MCP server (`mqtt-mcp`) (clap, rmcp, tokio, tracing-subscriber)
- `playa/lib/Cargo.toml` - Native-first audio playback, host-player fallback, metadata probing, and completion reports
- `playa/cli/Cargo.toml` - Audio player CLI (`playa`)
- `queue/lib/Cargo.toml` - TUI command scheduler library
- `queue/cli/Cargo.toml` - TUI command scheduler CLI (`queue`)
- `research/lib/Cargo.toml` - AI-powered library research
- `research/cli/Cargo.toml` - Research CLI (`research`)
- `schematic/define/Cargo.toml` - REST API definition primitives
- `schematic/definitions/Cargo.toml` - Pre-built API definitions
- `schematic/gen/Cargo.toml` - REST API code generator CLI (`schematic-gen`)
- `schematic/runtime/Cargo.toml` - Request runtime shared by generated REST clients
- `schematic/schema/Cargo.toml` - Generated REST API clients (auto-generated)
- `sniff/lib/Cargo.toml` - System discovery (OS, hardware, network, programs)
- `sniff/cli/Cargo.toml` - System discovery CLI (`sniff`)
- `biscuit-speaks/cli/Cargo.toml` - TTS CLI (`so-you-say`)
- `tabby/Cargo.toml` - Future module (no dependencies)
- `tabby/ui/Cargo.toml` - Future UI module
- `tree-hugger/lib/Cargo.toml` - Tree-sitter symbol extraction (16 languages)
- `tree-hugger/cli/Cargo.toml` - Symbol extraction CLI (`hug`)
- `biscuit-tui/lib/Cargo.toml` - TUI chrome (input components built on Ratatui)
- `biscuit-tui/cli/Cargo.toml` - TUI input CLI (`question`)
- `unchained-ai/lib/Cargo.toml` - LLM pipeline primitives and provider integrations
- `unchained-ai/gen/Cargo.toml` - Provider model enum generator (`gen-models`)
- `unchained-ai/cli/Cargo.toml` - Future AI CLI (`unchained`)
- `worktree/lib/Cargo.toml` - Git worktree business logic (git subprocess orchestration, SHA-pair status cache, the `wt list` pipeline, graph gathering, and `--perf` timings; no terminal dependency)
- `worktree/cli/Cargo.toml` - Worktree CLI (`wt`)
- `tools/test-toolkit/Cargo.toml` - Shared test lifecycle helpers
- `biscuit-test-harness/Cargo.toml` - Real-terminal test harness (WezTerm, Kitty, tmux, Apple Terminal)
- `biscuit-browser-harness/Cargo.toml` - Headless browser test harness (Chrome/Chromium)

## Workspace Packages

- [biscuit-contract](./biscuit-contract) _v0.1.0_

    _Shared provider-neutral contract for one text-inference operation. Defines the object-safe `InferenceAdapter` trait, request/response types, and `InferenceError` categories. Depends only on `async-trait`, `serde_json`, and `thiserror`; see [`biscuit-contract/docs/dependencies.md`](./biscuit-contract/docs/dependencies.md)._

    _Tags: workspace, library, contract, ai, inference_

- [biscuit-file](./biscuit-file) _v0.1.0_

    _File format utilities for PDF, TOML, and YAML with multiple PDF backends._

    _Tags: workspace, library, files, pdf_

- [biscuit-file-cli](./biscuit-file/cli) _v0.1.0_

    _CLI tool for file format inspection and conversion._

    _Tags: workspace, cli, files_

- [biscuit-hash](./biscuit-hash) _v0.1.0_

    _Hashing trifecta: xxHash (fast non-crypto), BLAKE3 (fast crypto), Argon2id (passwords)._

    _Tags: workspace, library, hashing_

- [biscuit-hash-cli](./biscuit-hash/cli) _v0.1.0_

    _CLI tool for hashing files and strings._

    _Tags: workspace, cli, hashing_

- [change-detection](./change-detection/lib) _v0.1.0_

    _Advisory change detection and blast-radius reports over Git comparisons: changed files, configuration keys, Rust declarations, Cargo dependencies and tests, with declared and possible effects and the limits of the analysis. Runs no `git` process or repository code; see [`change-detection/docs/dependencies.md`](./change-detection/docs/dependencies.md)._

    _Tags: workspace, library, git, change-detection_

- [change-detection-cli](./change-detection/cli) _v0.1.0_

    _CLI (`change`) for change reports as text or JSON._

    _Tags: workspace, cli, git, change-detection_

- [content-policy](./content-policy/lib) _v0.1.0_

    _Declares, evaluates, and renews content policies carried in Markdown frontmatter. Its dependency graph has no PDF crate and no path to Darkmatter; see [`content-policy/docs/dependencies.md`](./content-policy/docs/dependencies.md)._

    _Tags: workspace, library, markdown, policy_

- [content-policy-cli](./content-policy/cli) _v0.1.0_

    _CLI (`policy`) for checking and renewing a document's content policy._

    _Tags: workspace, cli, markdown, policy_

- [biscuit-speaks](./biscuit-speaks) _v0.1.0_

    _Cross-platform TTS with multi-provider support (ElevenLabs, Say, eSpeak, Kokoro)._

    _Tags: workspace, library, tts, audio_

- [biscuit-terminal](./biscuit-terminal) _v0.1.0_

    _Terminal detection, image rendering, mermaid diagrams, and capability queries._

    _Tags: workspace, library, terminal_

- [biscuit-terminal-cli](./biscuit-terminal/cli) _v0.1.0_

    _Terminal inspector and diagram renderer CLI._

    _Tags: workspace, cli, terminal_

- [biscuit-visualized](./biscuit-visualized) _v0.1.0_

    _Diagrams for every target: Mermaid and graph artifacts in pure Rust, plus (with `terminal`) the `MermaidDiagram`, `GraphExpression`, and `GitGraph` components. Depends on `biscuit-terminal`, never the reverse._

    _Tags: workspace, library, visualization_

- [biscuit-tui](./biscuit-tui/lib) _v0.1.0_

    _TUI input components (text input, toggle, choice, text area, grid) built on Ratatui. Embeddable widgets and a standalone runner._

    _Tags: workspace, library, tui, inputs_

- [biscuit-tui-cli](./biscuit-tui/cli) _v0.1.0_

    _Interactive prompt CLI (`question`) exposing biscuit-tui components as subcommands with raw/json/null output modes._

    _Tags: workspace, cli, tui, inputs_

- [claudine](./claudine) _v0.1.0_

    _Universal hook/event handler for agentic CLIs (Claude, Codex, Gemini, Goose, etc.)._

    _Tags: workspace, library, hooks, events_

- [claudine-cli](./claudine/cli) _v0.1.0_

    _Hook manager CLI for agentic tool integration. Uses the rendezvous client/core crates on every target to record lifecycle `requeue(...)` deferred-execution entries (UDS on Unix, named pipe on Windows) and falls back to a local durable JSONL queue when the daemon is unreachable._

    _Tags: workspace, cli, hooks_

- [claudine-contract](./claudine/contract) _v0.1.0_

    _`InferenceAdapter` backed by a Claudine non-interactive, tool-free, filesystem-isolated agentic-CLI session. Bridges `biscuit-contract` and `claudine` for deterministic consumers (Reaper, Darkmatter); see [`claudine/contract/docs/dependencies.md`](./claudine/contract/docs/dependencies.md)._

    _Tags: workspace, library, inference, adapter_

- [darkmatter](./darkmatter) _v0.1.0_

    _Markdown parsing, rendering, mermaid diagrams, and syntax highlighting._

    _Tags: workspace, library, markdown, rendering_

- [darkmatter-cli](./darkmatter/cli) _v0.1.0_

    _Themed markdown renderer for terminal and HTML output._

    _Tags: workspace, cli, markdown_

- [darkmatter-lsp](./darkmatter/dmls) _v0.1.0_

    _Darkmatter Language Server: LSP 3.17 over stdio for Markdown, Darkmatter DSL, and SimplifiedSchema frontmatter._

    _Tags: workspace, cli, lsp, markdown_

- [zed-dmls-cli](./darkmatter/dmls/zed-dmls-cli) _v0.1.0_

    _Stable staging and diagnostics for the DMLS Zed extension._

    _Tags: workspace, cli, lsp, zed_

- [evidence-client](./evidence-client) _v0.1.0_

    _Reads, qualifies, and records CI evidence in the repository's private R2 bucket, over injected storage, Git, and forge traits._

    _Tags: workspace, library, ci, evidence_

- [evidence-client-cli](./evidence-client/cli) _v0.1.0_

    _CLI for the evidence client (`evidence-client`)._

    _Tags: workspace, cli, ci, evidence_

- [homelab](./homelab) _v0.1.0_

    _Homelab device control library for AV receivers and smart home devices._

    _Tags: workspace, library, homelab, iot_

- [homey](./homelab/cli) _v0.1.0_

    _Homelab device control CLI._

    _Tags: workspace, cli, homelab_

- [model-citizen](./model-citizen) _v0.1.0_

    _Local LLM model management across Ollama, LM Studio, and Llama.cpp._

    _Tags: workspace, library, llm, models_

- [model-citizen-cli](./model-citizen/cli) _v0.1.0_

    _CLI for managing local LLM models._

    _Tags: workspace, cli, llm_

- [model_id](./model_id) _v0.1.0_

    _Proc-macro for deriving model ID types._

    _Tags: workspace, proc-macro_

- [observed-mqtt](../observed-mqtt/lib) _v0.1.0_

    _MQTT history: broker profiles, topic semantics, the request contract, and (with `engine`) collection and storage. The default build links no database or MQTT client; see [`observed-mqtt/docs/dependencies.md`](../observed-mqtt/docs/dependencies.md)._

    _Tags: workspace, library, mqtt_

- [observed-mqtt-cli](../observed-mqtt/cli) _v0.1.0_

    _CLI (`mqtt`) for querying collected MQTT history._

    _Tags: workspace, cli, mqtt_

- [observed-mqtt-daemon](../observed-mqtt/daemon) _v0.1.0_

    _Headless collector (`mqttd`) that owns the history archive._

    _Tags: workspace, daemon, mqtt_

- [observed-mqtt-mcp](../observed-mqtt/mcp) _v0.1.0_

    _MCP stdio server that gives an agent collected MQTT history._

    _Tags: workspace, mcp, mqtt_

- [playa](./playa) _v0.1.0_

    _Native-first audio playback with host CLI fallback, format and metadata detection, completion reports, and embedded sound effects._

    _Tags: workspace, library, audio, playback_

- [playa-cli](./playa/cli) _v0.1.0_

    _Audio player CLI with sound effects._

    _Tags: workspace, cli, audio_

- [queue](./queue) _v0.1.0_

    _TUI command scheduler core library with persistence and async execution._

    _Tags: workspace, library, tui, scheduler_

- [queue-cli](./queue/cli) _v0.1.0_

    _TUI-based command scheduler application._

    _Tags: workspace, cli, tui_

- [research](./research) _v0.1.0_

    _AI-powered library research with two-phase LLM pipeline._

    _Tags: workspace, library, ai, research_

- [research-cli](./research/cli) _v0.1.0_

    _CLI for AI-powered library research._

    _Tags: workspace, cli, research_

- [schematic-define](./schematic/define) _v0.1.0_

    _REST API definition primitives (RestApi, Endpoint, AuthStrategy), plus provider-neutral typed registration using schemars v1 and unconditional serde_json v1, and url v2 for builder base-URL validation._

    _Tags: workspace, library, api, codegen_

- [schematic-definitions](./schematic/definitions) _v0.1.0_

    _Pre-built API definitions (OpenAI, Ollama, ElevenLabs, HuggingFace, etc.)._

    _Tags: workspace, library, api, definitions_

- [schematic-gen](./schematic/gen) _v0.1.0_

    _Code generator for REST API client code from schematic definitions._

    _Tags: workspace, cli, codegen_

- [schematic-runtime](./schematic/runtime) _v0.1.0_

    _Request runtime shared by generated REST clients: managed client and typed send, response envelope, errors, redaction, credentials, deadline, codecs, request-side constraint checks._

    _Tags: workspace, library, api, http_

- [schematic-schema](./schematic/schema) _v0.1.0_

    _Generated REST API clients (auto-generated, do not edit)._

    _Tags: workspace, library, api, generated_

- [sniff](./sniff) _v0.1.0_

    _System discovery: OS, hardware, network interfaces, programs, and services._

    _Tags: workspace, library, system, detection_

- [sniff-detection-cli](./sniff/cli) _v0.1.0_

    _System discovery CLI._

    _Tags: workspace, cli, system_

- [biscuit-speaks-cli](./biscuit-speaks/cli) _v0.1.0_

    _TTS CLI wrapping biscuit-speaks (binary: `so-you-say`)._

    _Tags: workspace, cli, tts_

- [tree-hugger](./tree-hugger) _v0.1.0_

    _Tree-sitter based symbol extraction for 16 programming languages._

    _Tags: workspace, library, parsing, symbols_

- [tree-hugger-cli](./tree-hugger/cli) _v0.1.0_

    _CLI for exploring symbols, imports, and exports._

    _Tags: workspace, cli, parsing_

- [unchained-ai](./unchained-ai) _v0.1.0_

    _LLM pipeline primitives, provider registry, model catalogs, and rig-core integration._

    _Tags: workspace, library, ai, llm_

- [unchained-ai-gen](./unchained-ai/gen) _v0.1.0_

    _Provider model enum generator binary._

    _Tags: workspace, cli, codegen_

- [unchained-ai-contract](./unchained-ai/contract) _v0.1.0_

    _`InferenceAdapter` backed by the `unchained-ai` single-turn execution surface and capability-based model resolver. Bridges `biscuit-contract` and `unchained-ai` for deterministic consumers (Reaper, Darkmatter); see [`unchained-ai/contract/docs/dependencies.md`](./unchained-ai/contract/docs/dependencies.md)._

    _Tags: workspace, library, inference, adapter_

- [messenger](./messenger/lib) _v0.1.0_

    _Unified outbound messaging library for Rust (Discord, Slack, Signal, WhatsApp, Telegram, desktop OS notifications)._

    _Tags: workspace, library, messaging, notifications_

- [messenger-cli](./messenger/cli) _v0.1.0_

    _Messenger CLI binary (`messenger`) with route config, receipts, and interactive setup._

    _Tags: workspace, cli, messaging, notifications_

- [test-toolkit](./tools/test-toolkit) _v0.1.0_

    _Shared test lifecycle helpers, including tracing phase spans and environment-variable guards. The optional `leak-sweep` feature adds a cross-platform post-run orphan-process detector binary (pulls `clap` + `sysinfo`, gated off by default so dev-dependency consumers do not inherit them)._

    _Tags: workspace, library, testing_

- [biscuit-test-harness](./biscuit-test-harness) _v0.1.0_

    _Real-terminal test harness with backends for WezTerm, Kitty, tmux, and Apple Terminal. Provides `SharedHarness`, `TerminalHarness` trait, and capture utilities._

    _Tags: workspace, library, testing, terminal_

- [biscuit-browser-harness](./biscuit-browser-harness) _v0.1.0_

    _Headless browser test harness wrapping `chromiumoxide`. Provides `BrowserHarness` trait, `ChromeHarness` implementation, and skip-clean contract for CI._

    _Tags: workspace, library, testing, browser_

## Production Dependencies

### AI & LLM

- [rig-core](https://github.com/0xplaygrounds/rig) _v0.31.0_ [📄](https://docs.rig.rs/)

    _Opinionated library for building modular and scalable LLM-powered applications with abstractions for completion models, embeddings, and RAG systems._

    _Tags: llm, ai, agents, rag_

### Async & Concurrency

- [async-trait](https://github.com/dtolnay/async-trait) _v0.1_ [📄](https://docs.rs/async-trait)

    _Type erasure for async trait methods enabling async fn in dyn traits. Provides #[async_trait] macro for traits and impls._

    _Tags: async, traits_

- [futures](https://github.com/rust-lang/futures-rs) _v0.3_ [📄](https://docs.rs/futures)

    _Zero-cost asynchronous programming library providing Stream trait and async utilities._

    _Tags: async, futures, streams_

- [dashmap](https://github.com/xacrimon/dashmap) _v6.1_ [📄](https://docs.rs/dashmap)

    _Concurrent hash map with sharded locking, used for low-contention run-local caches in Darkmatter._

    _Tags: concurrency, hashmap, performance_

- [rayon](https://github.com/rayon-rs/rayon) _v1.11.0_

    _Data parallelism library using work-stealing thread pool for parallel processing._

    _Tags: parallelism, performance, concurrency_

- [tokio](https://github.com/tokio-rs/tokio) _v1.49.0_ [📄](https://tokio.rs/)

    _Asynchronous runtime providing multithreaded task scheduler, reactor, and async I/O primitives for TCP, UDP, and timers._

    _Tags: async, runtime, concurrency, io_

### CLI & Terminal

- [clap](https://github.com/clap-rs/clap) _v4.5.54_ [📄](https://docs.rs/clap)

    _Command-line argument parser with derive API for declarative CLI definitions._

    _Tags: cli, argument-parsing_

- [clap_complete](https://github.com/clap-rs/clap) _v4.5_ [📄](https://docs.rs/clap_complete)

    _Generate shell completion scripts for clap Command. Supports bash, zsh, fish, and PowerShell._

    _Tags: cli, completions, shell_

- [color-eyre](https://github.com/eyre-rs/color-eyre) _v0.6_

    _Colorful error reports with panic hooks, backtraces, and span traces._

    _Tags: errors, cli, diagnostics_

- [colored](https://github.com/mackwic/colored) _v3.0_

    _Terminal color and styling library using ANSI escape codes._

    _Tags: terminal, colors, cli_

- [comfy-table](https://github.com/Nukesor/comfy-table) _v7.1_ [📄](https://docs.rs/comfy-table)

    _Build beautiful terminal tables with automatic content wrapping, ANSI styling, and customizable borders._

    _Tags: table, terminal, formatting_

- [ctrlc](https://github.com/Detegr/rust-ctrlc) _v3.4_ [📄](https://docs.rs/ctrlc)

    _Cross-platform Ctrl-C handler (one per process, run on its own thread). `worktree-cli` enables `termination` so `SIGTERM` and `SIGHUP` are caught too, and installs it only when `wt remove` starts its destructive steps; `repo-deps` uses it in its local tools._

    _Tags: cli, signals, cross-platform_

- [crossterm](https://github.com/crossterm-rs/crossterm) _v0.29_ [📄](https://docs.rs/crossterm)

    _Cross-platform terminal manipulation library for colors, cursor movement, keyboard input, and terminal control._

    _Tags: terminal, cli, cross-platform_

- [indicatif](https://github.com/console-rs/indicatif) _v0.17_ [📄](https://docs.rs/indicatif)

    _Progress bar and CLI reporting library with spinners and color support._

    _Tags: cli, progress, terminal_

- [inquire](https://github.com/mikaelmello/inquire) _v0.9_ [📄](https://docs.rs/inquire)

    _Library for building interactive CLI prompts with text, select, multiselect, date, editor, and password prompts._

    _Tags: cli, interactive, prompts_

- [heck](https://github.com/withoutboats/heck) _v0.5_ [📄](https://docs.rs/heck)

    _Case conversion helpers used by the `question` CLI naming-convention flags._

    _Tags: cli, strings, case-conversion_

- [owo-colors](https://github.com/owo-colors/owo-colors) _v4.2_ [📄](https://docs.rs/owo-colors)

    _Zero-allocation no_std-compatible terminal color library. Drop-in replacement for colored with color detection support._

    _Tags: terminal, formatting, colors, no-std_

- [ratatui](https://github.com/ratatui/ratatui) _v0.30_ [📄](https://docs.rs/ratatui)

    _Terminal user interface framework with modular architecture. Provides widgets, layouts, styling for interactive console applications._

    _Tags: tui, terminal, ui_

- [tabled](https://github.com/zhiburt/tabled) _v0.18_ [📄](https://docs.rs/tabled)

    _Pretty print tables of Rust structs and enums with derive macros, builder pattern, and styling._

    _Tags: cli, formatting, tables_

### Configuration & Environment

- [dotenvy](https://github.com/allan2/dotenvy) _v0.15.7_ [📄](https://docs.rs/dotenvy)

    _Well-maintained fork of dotenv for loading environment variables from .env files._

    _Tags: environment, configuration, dotenv_

- [plist](https://github.com/ebarnard/rust-plist) _v1_ [📄](https://docs.rs/plist)

    _Apple property-list (XML and binary) reader/writer. Used by biscuit-terminal's
    app-metadata value extractor to read iTerm2 / Apple Terminal config settings,
    and (macOS only) by sniff's path-usage query to read an app bundle's name._

    _Tags: configuration, plist, macos, parsing_

- [shellexpand](https://github.com/netvl/shellexpand) _v3_ [📄](https://docs.rs/shellexpand)

    _Shell-like variable expansion ($VAR, ${VAR}) and tilde (~) expansion with default value support._

    _Tags: shell, expansion, environment_

### Data Structures

- [bytes](https://github.com/tokio-rs/bytes) _v1_ [📄](https://docs.rs/bytes)

    _Efficient byte buffer types for zero-copy network programming with reference counting._

    _Tags: data-structures, network, buffers_

- [indexmap](https://github.com/indexmap-rs/indexmap) _v2_ [📄](https://docs.rs/indexmap)

    _Hash table with consistent insertion order and fast iteration. Drop-in compatible with HashMap._

    _Tags: data-structures, collections, hashmap_

- [lazy_static](https://github.com/rust-lang-nursery/lazy-static.rs) _v1.5_ [📄](https://docs.rs/lazy_static)

    _Macro for declaring lazily evaluated statics with runtime initialization. Consider std::sync::OnceLock for newer code._

    _Tags: initialization, static, lazy_

### Date & Time

- [chrono](https://github.com/chronotope/chrono) _v0.4.43_ [📄](https://docs.rs/chrono)

    _Date and time library providing timezone-aware types and operations in the proleptic Gregorian calendar._

    _Tags: date, time, timezone_

### Encoding

- [base64](https://github.com/marshallpierce/rust-base64) _v0.22_ [📄](https://docs.rs/base64)

    _Fast base64 encoding/decoding with support for multiple alphabets and URL-safe variants. `biscuit-visualized` (feature `image`) encodes its embedded Mermaid font with it._

    _Tags: encoding, base64, data_

- [urlencoding](https://github.com/bt/rust_urlencoding) _v2.1_ [📄](https://docs.rs/urlencoding)

    _URL percentage encoding library. Treats + as literal during decoding, not as space._

    _Tags: encoding, url, web_

### Error Handling

- [thiserror](https://github.com/dtolnay/thiserror) _v2.0_

    _Derive macro for std::error::Error trait._

    _Tags: errors, macros_

### File Type Detection

- [infer](https://github.com/bojand/infer) _v0.19_ [📄](https://docs.rs/infer)

    _Infer file and MIME type by checking magic number signatures. No magic file database required, supports no_std._

    _Tags: file-type, mime, magic-bytes_

### Filesystem

- [cap-primitives](https://github.com/bytecodealliance/cap-std) _v4.0_ [📄](https://docs.rs/cap-primitives)

    _Capability-based filesystem primitives: opens beneath an anchored directory handle without following symbolic links. Used by `change-detection` for worktree capture._

    _Tags: filesystem, security, io_

- [dirs](https://github.com/dirs-dev/dirs-rs) _v6.0_ [📄](https://docs.rs/dirs)

    _Platform-specific standard directories for config, cache, and data on Linux, Windows, and macOS._

    _Tags: filesystem, directories, paths_

- [fs2](https://github.com/danburkert/fs2-rs) _v0.4_ [📄](https://docs.rs/fs2)

    _Cross-platform file locks and file duplication via flock(2) on Unix and LockFile on Windows._

    _Tags: filesystem, locking, io_

- [glob](https://github.com/rust-lang/glob) _v0.3_

    _Pattern matching for file paths supporting glob syntax._

    _Tags: filesystem, patterns_

- [globset](https://github.com/BurntSushi/ripgrep) _v0.4_

    _Cross-platform glob matching library from ripgrep supporting multiple patterns simultaneously._

    _Tags: filesystem, patterns, glob_

- [ignore](https://github.com/BurntSushi/ripgrep) _v0.4_

    _Fast recursive directory iterator respecting .gitignore and file type filters._

    _Tags: filesystem, gitignore, filtering_

- [walkdir](https://github.com/BurntSushi/walkdir) _v2.5_ [📄](https://docs.rs/walkdir)

    _Efficient recursive directory traversal with symlink control and pruning capabilities._

    _Tags: filesystem, directory, traversal_

- [which](https://github.com/harryfei/which-rs) _v7.0_ [📄](https://docs.rs/which)

    _Find executable binaries in PATH, similar to the Unix `which` command._

    _Tags: path, executable, search_

### Git

- [gix](https://github.com/GitoxideLabs/gitoxide) _v0.90.0_ [📄](https://docs.rs/gix)

    _Pure-Rust Git repository inspection library (status, diff, history, refs, remotes, config, worktrees)._

    _Tags: git, vcs, development-tools_

### Hashing

- [argon2](https://github.com/RustCrypto/password-hashes) _v0.5.3_ [📄](https://docs.rs/argon2)

    _Pure Rust implementation of Argon2 password hashing (Argon2d, Argon2i, Argon2id). PHC winner with no_std support._

    _Tags: password, hashing, cryptography_

- [blake3](https://github.com/BLAKE3-team/BLAKE3) _v1.8.3_ [📄](https://docs.rs/blake3)

    _Official Rust implementation of BLAKE3 cryptographic hash with SIMD optimizations and optional multithreading._

    _Tags: hashing, cryptography, blake3_

- [xxhash-rust](https://github.com/DoumanAsh/xxhash-rust) _v0.8.15_ [📄](https://docs.rs/xxhash-rust)

    _Pure Rust implementation of xxHash algorithms (xxh32, xxh64, xxh3) with SIMD optimizations._

    _Tags: hashing, xxhash, performance_

### HTTP & Web

- [reqwest](https://github.com/seanmonstar/reqwest) _v0.13.2_ [📄](https://docs.rs/reqwest)

    _Convenient HTTP client with async/blocking support, JSON, proxies, cookies, and TLS._

    _Tags: http, client, async_

- [scraper](https://github.com/rust-scraper/scraper) _v0.25_ [📄](https://docs.rs/scraper)

    _HTML parsing and querying with CSS selectors built on html5ever._

    _Tags: html, parsing, web-scraping_

- [url](https://github.com/servo/rust-url) _v2.5_ [📄](https://docs.rs/url)

    _Implementation of the URL Standard for parsing and manipulating URLs._

    _Tags: url, parsing, web_

### Image Processing

- [resvg](https://github.com/linebender/resvg) _v0.48.1_ [📄](https://docs.rs/resvg)

    _SVG rendering and rasterization (with its `usvg` 0.48.1 parser, `fontdb` 0.24, and `tiny-skia` 0.12 backend). Used by `biscuit-terminal` and `biscuit-visualized` under their `image` features._

    _Tags: image, svg, rasterization_

- [rustybuzz](https://github.com/harfbuzz/rustybuzz) _v0.20.1_ [📄](https://docs.rs/rustybuzz)

    _Pure-Rust HarfBuzz port for text shaping. `biscuit-visualized` (feature `image`) shapes diagram labels with it, on the version `usvg` uses._

    _Tags: fonts, text, shaping_

- [ttf-parser](https://github.com/harfbuzz/ttf-parser) _v0.25.1_ [📄](https://docs.rs/ttf-parser)

    _Zero-allocation TrueType/OpenType font parser. `biscuit-visualized` (feature `image`) reads font names and tables with it, on the version `usvg` uses._

    _Tags: fonts, parsing_

- [fontique](https://github.com/linebender/parley) _v0.12.0_ [📄](https://docs.rs/fontique)

    _System font enumeration and generic-family fallback through fontconfig, CoreText, or DirectWrite. Used by `biscuit-visualized` (feature `image`) with `default-features = false` and features `system` and `fontconfig-dlopen` (loads `libfontconfig` at run time)._

    _Tags: fonts, system_

- [merman](https://github.com/yankeeinlondon/merman) _v0.9.1, git rev `6e6b1e6554e8`_

    _Pure-Rust Mermaid parser, layout engine, and SVG renderer modeling Mermaid.js 12.2.0 (MIT OR Apache-2.0). Used by `biscuit-visualized` (feature `image`) as a git dependency on Ken's fork of [Latias94/merman](https://github.com/Latias94/merman), pinned to rev `6e6b1e6554e8e75d468c1f991652c1c53a85bace` on branch `gitgraph-commit-spacing`, with `default-features = false` and features `svg`, `ascii` (the text target drawn when a terminal cannot show images), `all-diagrams`, and `layout-cytoscape` (no `png`, `native-fonts`, ELK, or `math`: biscuit rasterizes with its own `resvg` and measures with its own font chain). The fork exists because it adds the gitGraph `commitSpacing` setting that `biscuit-visualized`'s tag spacing writes; when upstream Merman merges or releases a commit-spacing setting, the dependency moves back to upstream in its own change, the goldens are re-reviewed, and the fork is no longer referenced. `merman-core` enables `serde_json`'s `preserve_order` and `float_roundtrip` features, which Cargo unifies into every build reaching `biscuit-visualized`'s `image` feature. See [biscuit-visualized dependencies](../biscuit-visualized/docs/dependencies.md)._

    _Tags: image, diagrams, svg_

- **Bundled fonts** (not crates): [Inter](https://github.com/rsms/inter) 4.1 Regular and Bold (SIL Open Font License 1.1, every OS) and the monochrome [Noto Emoji](https://fonts.google.com/noto/specimen/Noto+Emoji) (SIL Open Font License 1.1, compiled in on Linux only)

    _Compiled into `biscuit-visualized` (feature `image`) from `biscuit-visualized/src/assets/fonts/`, which holds each font's license text and checksums. Inter is matched only by name (`MERMAID_FONT=Inter` gives the same layout on every host); Noto Emoji is the last fallback face for emoji._

    _Tags: fonts, assets_

- [allsorts](https://github.com/yeslogic/allsorts) _v0.17.0_ [📄](https://docs.rs/allsorts)

    _Pure-Rust font parser, shaper, and subsetter by YesLogic (Apache-2.0). Used by `biscuit-visualized` (feature `image`, `default-features = false` with `flate2_rust`) to subset the face a Mermaid static SVG page embeds, keeping the `cmap`, `OS/2`, and `name` tables. See [biscuit-visualized dependencies](../biscuit-visualized/docs/dependencies.md)._

    _Tags: fonts, subsetting_

- [roxmltree](https://github.com/RazrFalcon/roxmltree) _v0.21.1_ and [simplecss](https://github.com/linebender/simplecss) _v0.2.2_ [📄](https://docs.rs/roxmltree)

    _Read-only XML tree and a small CSS parser, both used by `usvg`. `biscuit-visualized` (feature `image`) uses them, on `usvg`'s versions, to read which characters a static SVG draws in each font family._

    _Tags: xml, css, svg_

- [image](https://github.com/image-rs/image) _v0.25_ [📄](https://docs.rs/image)

    _Imaging library providing basic image processing and native Rust encoders/decoders for common formats._

    _Tags: image, processing, encoding_

### Internationalization

- [gender_guesser](https://github.com/ozkriff/gender_guesser) _v0.2_ [📄](https://docs.rs/gender_guesser)

    _Guess gender from first names using a Detector struct and name databases._

    _Tags: gender, name, prediction_

- [unicode-bidi](https://github.com/servo/unicode-bidi) _v0.3_ [📄](https://docs.rs/unicode-bidi) and [unicode-script](https://github.com/unicode-rs/unicode-script) _v0.5_ [📄](https://docs.rs/unicode-script)

    _Unicode bidirectional runs and script property. `biscuit-visualized` (feature `image`) splits labels into shaping runs with them, as `usvg`'s text layout does._

    _Tags: i18n, unicode, text_

- [unic-langid](https://github.com/zbraniecki/unic-locale) _v0.9.6_ [📄](https://docs.rs/unic-langid)

    _Parse, manipulate, and serialize Unicode Language Identifiers (UTS #35)._

    _Tags: i18n, unicode, locale_

### Language Detection

- [ec4rs](https://github.com/TheDaemoness/ec4rs) _v1_ [📄](https://docs.rs/ec4rs)

    _EditorConfig core library in safe Rust for editors, formatters, and style linters._

    _Tags: editorconfig, parsing, development-tools_

- [hyperpolyglot](https://github.com/monkslc/hyperpolyglot) _v0.1.7_ [📄](https://docs.rs/hyperpolyglot)

    _Fast programming language detector based on GitHub's Linguist using filename, extension, and heuristics._

    _Tags: detection, parsing, languages_

### Logging & Tracing

- [tracing](https://github.com/tokio-rs/tracing) _v0.1_ [📄](https://docs.rs/tracing)

    _Structured, async-aware logging framework with spans and events._

    _Tags: logging, tracing, observability_

- [tracing-subscriber](https://github.com/tokio-rs/tracing) _v0.3_ [📄](https://docs.rs/tracing-subscriber)

    _Utilities for implementing and composing tracing subscribers._

    _Tags: logging, tracing, formatting_

### Markdown

- [markdown](https://github.com/wooorm/markdown-rs) _v1.0.0-alpha.22_ [📄](https://docs.rs/markdown)

    _CommonMark compliant parser with AST support and extensions (GFM, MDX, math, frontmatter)._

    _Tags: parser, commonmark, markdown_

- [pulldown-cmark](https://github.com/pulldown-cmark/pulldown-cmark) _v0.13.0_

    _Efficient CommonMark/Markdown parser using pull-parsing approach._

    _Tags: markdown, parsing_

- [pulldown-cmark-to-cmark](https://github.com/Byron/pulldown-cmark-to-cmark) _v22.0.0_ [📄](https://docs.rs/pulldown-cmark-to-cmark)

    _Converts pulldown-cmark Events back to markdown strings, enabling markdown transformation filters._

    _Tags: markdown, serialization, filters_

### Multimedia

- [symphonia](https://github.com/pdeljanov/Symphonia) _v0.5.5_ [📄](https://docs.rs/symphonia)

    _Pure Rust multimedia format demuxing, tag reading, and audio decoding. Supports 12+ formats with performance within 15% of FFmpeg._

    _Tags: audio, decoding, multimedia_

### OpenAPI & Schema

- [openapiv3](https://github.com/glademiller/openapiv3) _v2_ [📄](https://docs.rs/openapiv3)

    _Data structures representing OpenAPI v3.0.x specification with serde support and 100% round-trip fidelity._

    _Tags: openapi, api, serialization_

- [schemars](https://github.com/GREsau/schemars) _v1_ [📄](https://docs.rs/schemars)

    _Generate JSON Schema documents from Rust code using derive macros. Compatible with serde attributes._

    _Tags: json-schema, serialization, validation_

### PDF

- [lopdf](https://github.com/J-F-Liu/lopdf) _v0.36_ [📄](https://docs.rs/lopdf)

    _PDF document manipulation with object streams support (PDF 1.5+). Handles reading, parsing, and creating PDF files._

    _Tags: pdf, manipulation, document_

- [pdf-extract](https://github.com/jrmuizel/pdf-extract) _v0.7_ [📄](https://docs.rs/pdf-extract)

    _Pure Rust library to extract text content from PDF files._

    _Tags: pdf, text-extraction, parsing_

- [pdfium-render](https://github.com/ajrcarey/pdfium-render) _v0.8_ [📄](https://docs.rs/pdfium-render)

    _High-level Rust wrapper around PDFium (Chromium's PDF library) for rendering and editing. Optional feature._

    _Tags: pdf, rendering, pdfium_

### Notifications & Messaging

- [notify-rust](https://github.com/hoodie/notify-rust) _v4_ [📄](https://docs.rs/notify-rust)

    _Cross-platform desktop notifications via the freedesktop.org D-Bus Notifications interface. Used by `messenger`'s Linux desktop backend._

    _Tags: notifications, dbus, linux, desktop_

- [winrt-notification](https://github.com/allenbenz/winrt-notification) _v0.5_ [📄](https://docs.rs/winrt-notification)

    _Thin wrapper around the WinRT toast notification API. Used by `messenger`'s Windows desktop backend for unpackaged Win32 apps._

    _Tags: notifications, winrt, windows, toast_

- [objc2-user-notifications](https://github.com/madsmtm/objc2) _v0.3_ [📄](https://docs.rs/objc2-user-notifications)

    _Safe Rust bindings to Apple's `UserNotifications.framework`. Used as the opt-in native path for `messenger`'s macOS desktop backend._

    _Tags: notifications, macos, objc, framework_

- [objc2-foundation](https://github.com/madsmtm/objc2) _v0.3_ [📄](https://docs.rs/objc2-foundation)

    _Safe Rust bindings to Apple's Foundation framework (NSString, NSError, NSDictionary). Companion crate to `objc2-user-notifications` in the macOS desktop backend._

    _Tags: foundation, macos, objc, bindings_

### Platform-Specific

- [coreaudio-sys](https://crates.io/crates/coreaudio-sys) _v0.2_

    _Rust bindings to Apple's Core Audio API. macOS-only, optional for audio ducking._

    _Tags: audio, macos, platform_

- [libc](https://github.com/rust-lang/libc) _v0.2_ [📄](https://docs.rs/libc)

    _Raw FFI bindings to platform APIs and C standard library. `worktree` uses it (Unix only) for the removal recovery store's owner check, no-follow reads, and Apple `fsync`, and for the quarantine move's no-replacement renames (`renameat2`, `renamex_np`)._

    _Tags: ffi, bindings, system_

- [metal](https://github.com/gfx-rs/metal-rs) _v0.33_ [📄](https://docs.rs/metal)

    _Rust bindings for Apple's Metal 3D Graphics API. macOS-only for GPU detection._

    _Tags: graphics, gpu, macos_

- [windows-sys](https://github.com/microsoft/windows-rs) _v0.61_ [📄](https://docs.rs/windows-sys)

    _Raw Win32 console API bindings (`CreateFileW`, `GetStdHandle`, `SetStdHandle`, `CloseHandle`) used by `biscuit-tui` to redirect captured stdout to `CONOUT$` for interactive prompts on Windows. Console detection gates on `GetConsoleMode` via `std::io::IsTerminal`. `worktree` uses it for `wt remove`'s no-replacement quarantine move (`SetFileInformationByHandle` with `FileRenameInfo`), `FileIdInfo` directory identities, deletion by handle, and its mount table. Target-scoped to `[target.'cfg(windows)'.dependencies]`; Unix builds never pull it in._

    _Tags: ffi, windows, platform_

### Proc-Macro Utilities

- [proc-macro2](https://github.com/dtolnay/proc-macro2) _v1.0_ [📄](https://docs.rs/proc-macro2)

    _Substitute implementation of compiler's proc_macro API enabling unit testing._

    _Tags: proc-macro, tokens, compiler_

- [quote](https://github.com/dtolnay/quote) _v1.0_ [📄](https://docs.rs/quote)

    _Quasi-quoting macro for turning Rust syntax trees into source code tokens._

    _Tags: proc-macro, code-generation, tokens_

- [syn](https://github.com/dtolnay/syn) _v2.0_ [📄](https://docs.rs/syn)

    _Parsing library for Rust tokens into syntax trees. Foundation for procedural macros._

    _Tags: ast, parsing, proc-macro_

### Random

- [getrandom](https://github.com/rust-random/getrandom) _v0.4_ [📄](https://docs.rs/getrandom)

    _Operating-system CSPRNG access with a typed error. Draws `darkmatter`'s per-execution `ctx.id`/`ctx.sid` nonce and `worktree`'s `wt remove` handoff token and removal operation IDs._

    _Tags: random, csprng, system_

- [rand](https://github.com/rust-random/rand) _v0.8_ [📄](https://docs.rs/rand)

    _Random number generators with fast implementations and broad distribution support._

    _Tags: random, rng, generation_

- [uuid](https://github.com/uuid-rs/uuid) _v1_ [📄](https://docs.rs/uuid)

    _Universally unique identifier (UUID) generation and parsing. Used by `messenger`'s desktop backends to synthesize stable `notification_id` values on macOS (AppleScript/native) and Windows (WinRT toast)._

    _Tags: uuid, identifiers, random_

### Regex & Text Processing

- [html-escape](https://github.com/magiclen/html-escape) _v0.2_

    _HTML entity encoding for safe HTML output generation._

    _Tags: html, escaping, security_

- [memchr](https://github.com/BurntSushi/memchr) _v2.7_ [📄](https://docs.rs/memchr)

    _Fast substring and byte search routines (memmem, memchr, memrchr) with SIMD acceleration. Used by `tree-hugger` for zero-allocation newline counting during god-file candidate screening._

    _Tags: text-processing, performance, search_

- [regex](https://github.com/rust-lang/regex) _v1.11_ [📄](https://docs.rs/regex)

    _Fast regular expression engine with Unicode support and linear-time guarantees._

    _Tags: regex, text-processing_

- [similar](https://github.com/mitsuhiko/similar) _v2.6_ [📄](https://docs.rs/similar)

    _Dependency-free diffing library implementing Myers and Patience algorithms. Supports inline diffs and byte slices._

    _Tags: diff, text, algorithms_

- [textwrap](https://github.com/mgeisler/textwrap) _v0.16_ [📄](https://docs.rs/textwrap)

    _Word wrapping and indenting text with optimal-fit algorithm. Supports Unicode, emojis, and hyphenation._

    _Tags: text, wrapping, formatting_

- [unicode-normalization](https://crates.io/crates/unicode-normalization) _v0.1_

    _Unicode normalization forms (NFC/NFD/NFKC/NFKD). DMLS normalizes wiki-link targets and logical paths to NFC for cross-platform-identical resolution._

- [unicode-ident](https://crates.io/crates/unicode-ident) _v1_

    _Unicode XID_Start/XID_Continue predicates, the identifier rules Rust itself uses. `test-toolkit`'s layout gate tokenizes Rust source with them._

    _Tags: unicode, identifiers, parsing_

- [unicode-segmentation](https://crates.io/crates/unicode-segmentation) _v1_

    _Splits text into grapheme clusters (user-perceived characters). `biscuit-tui` clips static table cells on cluster boundaries so a combining accent or joined emoji is never split._

    _Tags: unicode, text, terminal_

- [unicode-width](https://crates.io/crates/unicode-width) _v0.2_

    _Determine displayed width of Unicode characters for terminal rendering._

    _Tags: unicode, text, terminal_

### Schema Validation

- [jsonschema](https://github.com/Stranger6667/jsonschema-rs) _v0.55_ [📄](https://docs.rs/jsonschema)

    _High-performance JSON Schema validator with reusable validators and fancy-regex support. Optional feature._

    _Tags: json-schema, validation, json_

### Serialization

- [serde](https://github.com/serde-rs/serde) _v1.0_ [📄](https://serde.rs)

    _Industry-standard serialization framework providing derive macros for automatic trait implementation._

    _Tags: serialization, json_

- [serde_json](https://github.com/serde-rs/json) _v1.0_

    _Fast JSON serialization/deserialization using serde. Any build that reaches `biscuit-visualized`'s `image` feature also gets `preserve_order` (an insertion-ordered `Map`) and `float_roundtrip`, enabled by `merman-core` and unified by Cargo._

    _Tags: json, serialization_

- [csv](https://github.com/BurntSushi/rust-csv) _v1.3_ [📄](https://docs.rs/csv)

    _RFC 4180 CSV reader and writer. `biscuit-file` decodes CSV/TSV records with it behind the optional `delimited` feature._

    _Tags: csv, parsing, serialization_

- [csv-core](https://github.com/BurntSushi/rust-csv/tree/master/csv-core) _v0.1.13_ [📄](https://docs.rs/csv-core)

    _Allocation-free CSV parser underneath `csv`. `biscuit-file`'s `delimited` feature uses its per-field consumed-byte counts for raw source offsets._

    _Tags: csv, parsing_

- [jsonc-parser](https://github.com/dprint/jsonc-parser) _v0.33.2_ [📄](https://docs.rs/jsonc-parser)

    _JSON-with-comments parser with a streaming serde deserializer; Sniff reads `bun.lock` and Rush configuration with it under strict options._

    _Tags: json, parsing, serialization_

- [serde_path_to_error](https://github.com/dtolnay/path-to-error) _v0.1_ [📄](https://docs.rs/serde_path_to_error)

    _Reports the JSON path of a Serde deserialization failure. Used by `messenger`'s `research` feature to point strict-scalar findings at the offending field._

    _Tags: serde, diagnostics_

- [serde_yaml](https://github.com/dtolnay/serde-yaml) _v0.9_

    _YAML data format for Serde. DEPRECATED (no longer maintained as of v0.9.34) - migrate to serde_yaml_ng._

    _Tags: yaml, serialization, deprecated_

- [serde_yaml_ng](https://github.com/acatton/serde-yaml-ng) _v0.10_ [📄](https://docs.rs/serde_yaml_ng)

    _Strongly typed YAML library using Serde. Fork and continuation of serde-yaml with YAML 1.1 support._

    _Tags: yaml, serialization, serde_

- [strum](https://github.com/Peternator7/strum) _v0.27_ [📄](https://docs.rs/strum)

    _Derive macros for enums providing string conversion, iteration, and property access._

    _Tags: enums, derive, macros_

- [toml](https://github.com/toml-rs/toml) _v0.9_ [📄](https://docs.rs/toml)

    _Native Rust encoder and decoder of TOML-formatted files with serde integration._

    _Tags: serialization, config, toml_

- [toml_edit](https://github.com/toml-rs/toml) _v0.22_ [📄](https://docs.rs/toml_edit)

    _Format-preserving TOML parser and editor. Preserves comments, whitespace, and item order._

    _Tags: toml, parser, formatting_

- [quick-xml](https://github.com/tafia/quick-xml) _v0.39_ [📄](https://docs.rs/quick-xml)

    _Fast streaming XML reader/writer. Used by `darkmatter/lib` to allowlist-sanitize the promoted Mermaid static `<svg>` before it is emitted as raw HTML, stripping `<script>`/`<foreignObject>`/event-handler/external-ref payloads._

    _Tags: xml, parsing, sanitization, security_

### SQL & Database

- [rusqlite](https://github.com/rusqlite/rusqlite) _v0.31_ [📄](https://docs.rs/rusqlite)

    _Ergonomic SQLite bindings for Rust used by Claudine's local reporting index, biscuit-icon's icon cache, DMLS's per-file facts store, and Tree Hugger's persistent symbol cache._

    _Tags: database, sqlite, embedded_

- [sqlx](https://github.com/launchbadge/sqlx) _v0.8_ [📄](https://docs.rs/sqlx)

    _Async, pure Rust SQL toolkit with compile-time checked queries. Supports PostgreSQL, MySQL, and SQLite._

    _Tags: database, async, sql_

### Syntax Highlighting

- [syntect](https://github.com/trishume/syntect) _v5.2_ [📄](https://docs.rs/syntect)

    _Syntax highlighting using Sublime Text/TextMate definitions with high performance._

    _Tags: syntax-highlighting, terminal, html_

- [two-face](https://github.com/CosmicHorrorDev/two-face) _v0.5_ [📄](https://docs.rs/two-face)

    _Extra syntect syntaxes and themes curated by bat. Includes TOML, TypeScript, Dockerfile, and more._

    _Tags: syntax, highlighting, themes_

- [SublimeText/Mermaid](https://github.com/SublimeText/Mermaid) _vendored at `a5c6d45d1b0a`_

    _The Mermaid syntax definition, not a crate: `darkmatter/lib` vendors it, flattened into one self-contained `.sublime-syntax` (`darkmatter/lib/assets/syntaxes/mermaid/`), so `mermaid` and `mmd` code blocks are highlighted. MIT license, Copyright (c) 2017 Peng Wang; the license text and the flattening notes sit beside the file. See [darkmatter dependencies](../darkmatter/docs/dependencies.md#vendored-mermaid-syntax)._

    _Tags: syntax, highlighting, mermaid, vendored_

### System Information

- [sysinfo](https://github.com/GuillaumeGomez/sysinfo) _v0.37.2_ [📄](https://docs.rs/sysinfo)

    _Cross-platform library for system information including processes, CPUs, disks, and networks._

    _Tags: system, information, monitoring_

### Terminal Detection & Capabilities

- [supports-hyperlinks](https://github.com/zkat/supports-hyperlinks) _v3.2.0_ [📄](https://docs.rs/supports-hyperlinks)

    _Detect whether the current terminal supports rendering hyperlinks._

    _Tags: terminal, hyperlinks, detection_

- [termbg](https://github.com/dalance/termbg) _v0.6_ [📄](https://docs.rs/termbg)

    _Cross-platform terminal background color detection using xterm sequences or COLORFGBG._

    _Tags: terminal, detection, colors_

- [terminal_size](https://github.com/eminence/terminal-size) _v0.4.3_ [📄](https://docs.rs/terminal_size)

    _Cross-platform terminal dimension detection._

    _Tags: terminal, size, cli_

- [termini](https://github.com/meh/rust-termini) _v1.0_ [📄](https://docs.rs/termini)

    _Minimal terminfo library providing access to terminal capability databases._

    _Tags: terminfo, terminal, capabilities_

### Tree-sitter Grammars

- [tree-sitter](https://github.com/tree-sitter/tree-sitter) _v0.26.3_

    _Incremental parsing system for creating syntax trees of source code._

    _Tags: parsing, syntax-tree, incremental_

- [tree-sitter-bash](https://github.com/tree-sitter/tree-sitter-bash) _v0.25.1_

    _Bash grammar for tree-sitter._

    _Tags: parsing, bash, grammar_

- [tree-sitter-c](https://github.com/tree-sitter/tree-sitter-c) _v0.24.1_

    _C grammar for tree-sitter._

    _Tags: parsing, c, grammar_

- [tree-sitter-c-sharp](https://github.com/tree-sitter/tree-sitter-c-sharp) _v0.23.1_

    _C# grammar for tree-sitter._

    _Tags: parsing, c-sharp, grammar_

- [tree-sitter-cpp](https://github.com/tree-sitter/tree-sitter-cpp) _v0.23.4_

    _C++ grammar for tree-sitter._

    _Tags: parsing, cpp, grammar_

- [tree-sitter-go](https://github.com/tree-sitter/tree-sitter-go) _v0.25.0_

    _Go grammar for tree-sitter._

    _Tags: parsing, go, grammar_

- [tree-sitter-java](https://github.com/tree-sitter/tree-sitter-java) _v0.23.5_

    _Java grammar for tree-sitter._

    _Tags: parsing, java, grammar_

- [tree-sitter-javascript](https://github.com/tree-sitter/tree-sitter-javascript) _v0.25.0_

    _JavaScript grammar for tree-sitter._

    _Tags: parsing, javascript, grammar_

- [tree-sitter-lua](https://github.com/Azganoth/tree-sitter-lua) _v0.4.1_

    _Lua grammar for tree-sitter._

    _Tags: parsing, lua, grammar_

- [tree-sitter-perl](https://github.com/ganezdragon/tree-sitter-perl) _v1.1.2_

    _Perl grammar for tree-sitter._

    _Tags: parsing, perl, grammar_

- [tree-sitter-php](https://github.com/tree-sitter/tree-sitter-php) _v0.24.2_

    _PHP grammar for tree-sitter._

    _Tags: parsing, php, grammar_

- [tree-sitter-python](https://github.com/tree-sitter/tree-sitter-python) _v0.25.0_

    _Python grammar for tree-sitter._

    _Tags: parsing, python, grammar_

- [tree-sitter-rust](https://github.com/tree-sitter/tree-sitter-rust) _v0.24.0_

    _Rust grammar for tree-sitter._

    _Tags: parsing, rust, grammar_

- [tree-sitter-scala](https://github.com/tree-sitter/tree-sitter-scala) _v0.24.0_

    _Scala grammar for tree-sitter._

    _Tags: parsing, scala, grammar_

- [tree-sitter-swift](https://github.com/alex-pinkus/tree-sitter-swift) _v0.7.1_

    _Swift grammar for tree-sitter._

    _Tags: parsing, swift, grammar_

- [tree-sitter-typescript](https://github.com/tree-sitter/tree-sitter-typescript) _v0.23.2_

    _TypeScript grammar for tree-sitter._

    _Tags: parsing, typescript, grammar_

- [tree-sitter-zsh](https://github.com/zsh-users/tree-sitter-zsh) _v0.52.0_

    _Zsh grammar for tree-sitter._

    _Tags: parsing, zsh, grammar_

### URL & Web Utilities

- [open](https://github.com/Byron/open-rs) _v5_ [📄](https://docs.rs/open)

    _Open paths or URLs using default system applications. Nonblocking operation._

    _Tags: system, desktop, urls_

### Versioning

- [semver](https://github.com/dtolnay/semver) _v1.0_ [📄](https://docs.rs/semver)

    _Parser and evaluator for Cargo's flavor of Semantic Versioning._

    _Tags: parsing, versioning_

### Code Generation

- [prettyplease](https://github.com/dtolnay/prettyplease) _v0.2_ [📄](https://docs.rs/prettyplease)

    _Minimal syn syntax tree pretty-printer producing rustfmt-quality code formatting._

    _Tags: formatting, code-generation, syn_

### Network

- [getifaddrs](https://github.com/mmastrac/getifaddrs) _v0.6.0_ [📄](https://docs.rs/getifaddrs)

    _Cross-platform library for retrieving network interface addresses and indices._

    _Tags: network, system_

- [ipnet](https://github.com/krisprice/ipnet) _v2_ [📄](https://docs.rs/ipnet)

    _IPv4 and IPv6 network (CIDR) types with containment checks._

    _Tags: network, parsing_

- [socket2](https://github.com/rust-lang/socket2) _v0.6_ [📄](https://docs.rs/socket2)

    _Low-level socket construction beyond `std::net`, used for unprivileged datagram ICMP sockets (Unix)._

    _Tags: network, system_

## Development Dependencies

### Testing

- [assert_cmd](https://github.com/assert-rs/assert_cmd) _v2.0_

    _CLI integration testing helpers for running binaries and asserting on outputs._

    _Tags: testing, cli, integration-tests_

- [chromiumoxide](https://github.com/mattsse/chromiumoxide) _v0.7_ [📄](https://docs.rs/chromiumoxide)

    _Headless-browser automation over the Chrome DevTools Protocol. Used by `darkmatter/lib` browser-render tests to assert on browser-computed styles of HTML/CSS output and to screenshot renders. Skips cleanly when no Chrome/Chromium is present._

    _Tags: testing, browser, html, css_

- [futures-util](https://github.com/rust-lang/futures-rs) _v0.3_ [📄](https://docs.rs/futures-util)

    _Async stream/future combinators. Used in `darkmatter/lib` browser-render tests to pump the `chromiumoxide` CDP handler stream._

    _Tags: testing, async, browser_

- [insta](https://github.com/mitsuhiko/insta) _v1.41_ [📄](https://insta.rs)

    _Snapshot testing library with VS Code integration and beautiful diffs._

    _Tags: testing, snapshots, tdd_

- [criterion](https://github.com/bheisler/criterion.rs) _v0.5_ [📄](https://docs.rs/criterion)

    _Statistics-driven micro-benchmarking framework for Rust with HTML reports and regression detection. Used by `sniff/lib/benches/perf.rs`._

    _Tags: testing, benchmarking, performance_

- [predicates](https://github.com/assert-rs/predicates-rs) _v3.1_

    _Boolean-valued predicate functions for flexible assertions._

    _Tags: testing, assertions, predicates_

- [proptest](https://github.com/proptest-rs/proptest) _v1.5_

    _Property-based testing framework generating arbitrary inputs and shrinking failing cases._

    _Tags: testing, property-testing, fuzzing_

- [rstest](https://github.com/la10736/rstest) _v0.25_

    _Fixture-based and parameterized testing framework used for new and modified Claudine tests._

    _Tags: testing, fixtures, parameterized-tests_

- [serial_test](https://github.com/palfrey/serial_test) _v3.2_

    _Run tests serially using attribute macro to avoid race conditions._

    _Tags: testing, serial-execution, synchronization_

- [tempfile](https://github.com/Stebalien/tempfile) _v3.15_

    _Secure cross-platform temporary file/directory creation with automatic cleanup._

    _Tags: testing, filesystem, cleanup_

- [trybuild](https://github.com/dtolnay/trybuild) _v1.0_ [📄](https://docs.rs/trybuild)

    _Test harness for UI tests of compiler diagnostics, commonly used for procedural macro testing._

    _Tags: testing, development-tools, macros_

- [wiremock](https://github.com/LukeMathWalker/wiremock-rs) _v0.6_ [📄](https://docs.rs/wiremock)

    _HTTP mocking library for black-box testing of applications that interact with third-party APIs._

    _Tags: testing, http, mocking_

### Tracing (Test)

- [tracing-test](https://github.com/tokio-rs/tracing) _v0.2_ [📄](https://docs.rs/tracing-test)

    _Helper macros for testing tracing output with automatic subscriber initialization and log assertions._

    _Tags: testing, tracing, logging_

## Single-owner review corrections (2026-09-15)

- `repo-deps`'s `build-tools` feature adds `object` 0.37 for native Windows PE
  import inspection and `find-msvc-tools` 0.1 for locating the actual MSVC linker.
  Neither enters the no-default-features rollup binary.
- `scripts/ci/artifacts/` pins `@actions/artifact` 2.3.2 and its transitive Node
  dependencies with `package-lock.json`. Hosted owners use it to upload multiple
  package-keyed artifacts from a shared compilation job.

- `schematic-gen` uses `biscuit-hash` with the `blake3` feature as a dev dependency for canonical definition and schema baseline fingerprints. This adds no runtime dependency or new external crate.

The production evidence client lives in `evidence-client/` and shares the
workspace's Rust dependencies. Its [dependency guide](../evidence-client/docs/dependencies.md)
describes the storage, Git, and proof-parsing boundaries. The TypeScript
demonstration service remains available during the protected cutover.
