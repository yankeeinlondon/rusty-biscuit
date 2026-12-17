# Dependencies

The persistent symbol cache is one SQLite database. The `tree-hugger` library
uses `rusqlite` 0.31 with the `bundled` feature, so the same SQLite version is
compiled into every build on macOS, Linux and Windows and no system library is
needed; `biscuit-icon` and DMLS already use it the same way, so it adds no
package. Each stored section is encoded with `postcard` 1.1
(`default-features = false`, `alloc`), a compact positional serde format that
needs no field names and was already in the workspace graph, and compressed
with `zstd` 0.13 at level 3. `zstd` is new to the lockfile (with
`zstd-safe` and `zstd-sys`, which builds the bundled C library). Measured over
a cache of this whole repository, compressing each file's analysis cut the
database to about a tenth of its uncompressed size (131 MB against 1,362 MB)
and made reading every analysis back faster (1.1–1.2 s against 1.7–2.1 s),
because there are fewer bytes to read.

`unicode-normalization` 0.1 supplies Rust identifier NFC comparison. Its pure
Rust implementation works across supported platforms, and it was already in
the workspace dependency graph. ECMAScript identifiers use a separate escape
decoder because literal composed and decomposed Unicode identifiers are distinct.

The sixteen `tree-sitter-<language>` grammar crates are optional. Each is
enabled by its own `lang-<name>` feature, and the `core` and `extended`
features are lists of them (see [Grammar tiers](./grammar-tiers.md)). The
library's default is `extended`, so a caller that names no feature keeps every
grammar. `tree-hugger-cli` asks for `extended` explicitly with
`default-features = false`; `darkmatter` asks for `core`. A workspace build
that compiles both unifies the features and carries every grammar; a single
package's build (an install or a release archive) keeps its own tier.

The `tree-hugger` library depends on `sniff` via `../../sniff/lib` with
`default-features = false` for the changed-file checkout
(`package::checkout`): `GitRepo::discover`, `GitRepo::changed_paths` and
`observe_changed_paths(ChangedBase)`, `committed_tree_at`, and the
`GitPath`/`CommittedTreeSnapshot` byte-native reads the changed-source capture
uses. No `network`, `remote`, or `metrics` feature is requested; the API uses
sniff's existing pinned gix backend for local status, direct commit-tip
comparison and object reads, and adds no Git subprocess or new gix feature.

`tree-hugger-cli` keeps its own `sniff` edge (same features) only for the
stats-only `detect_repo_structure_or_root_package`, `PackageNameSource` and
`PackageOwnershipLookup`. Stats captures one catalog and lookup; it requests no
inventory or lockfile enrichment. Its changed-file selection goes through the
library and no longer names sniff.

The library's strict `package.json` loader (`package::manifest`) uses
`jsonc-parser` 0.33 for its ranged AST, with every parser extension
(comments, trailing commas, loose keys) disabled so only standard JSON loads,
and duplicate keys rejected with their location. The TypeScript resolver's
`tsconfig.json`/`jsconfig.json` loader uses the same AST with comments and
trailing commas allowed, as TypeScript reads those files. It was already in
the workspace graph through sniff, so it adds no package.

Changed-file fixtures in both the CLI and the library use `git2` 0.20.3 with
default features off as a dev-dependency for commits, gitlinks, branch
checkout, and linked worktrees without host signing or credentials. The
`libgit2-sys >=0.18.3, <0.18.6` constraint matches sniff's Windows MSVC
compatibility pin. Neither is a production Git backend.

Blast-radius test discovery emits nextest selectors. An `rstest` family's
test matcher is a regular expression, so the library escapes the family name
with `regex-syntax` 0.8 (`regex_syntax::escape`), the escaping the `regex`
engine behind nextest's matcher defines. It was already in the workspace
graph, so it adds no package.

The library's tests parse every emitted selector with `nextest-filtering`
`=0.21.3`, a dev-dependency pinned to the parser shipped by nextest 0.9.140,
and evaluate it against a frozen `cargo nextest list` of a fixture package, so
no L1 test compiles a nested Cargo package. It adds `guppy`,
`nextest-metadata`, `target-spec`, `miette` and their dependencies to the
lockfile for tests only, and raises the workspace's `regex` to 1.12.4,
`regex-syntax` to 0.8.11 and `winnow` to 1.0.3, the minimums it declares.
`nextest-filtering` matches only compiled filtersets, and compiling one needs
a package graph, so the tests also name `guppy` 0.17 (the graph type) and
`nextest-metadata` 0.14 (binary and test-name types) as dev-dependencies, at
the versions `nextest-filtering` already brings in; they add no package.

The CLI uses `pulldown-cmark` 0.13 as a dev-dependency to parse Markdown export
output in integration tests. Runtime Markdown writing uses the CLI's escaping
adapter and adds no parser dependency to the shipped binary.

`tree-hugger-cli` depends on the workspace `renderable` crate (path
`../../renderable`, default features) for the render-tree node types
(`renderable::tree::{RenderNode, NodeKind}`) that biscuit-terminal's
`InlineProse::to_render_nodes` returns. The Markdown export and plain Prose export
read the listing's generated Prose markup through those nodes instead of
scanning text. biscuit-terminal already depends on `renderable`, so the
build graph gains no new crate; the repository-wide `renderable` Markdown
renderer is not used.
