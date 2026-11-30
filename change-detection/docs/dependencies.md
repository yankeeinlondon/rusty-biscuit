# change-detection Dependencies

Change detection reads two captured sides of a repository and never runs a
`git` process or repository code, so its dependencies are readers: Git
objects and the index, structured documents, Rust syntax, and hashing.
`lib/Cargo.toml` and `cli/Cargo.toml` are the source of truth. None of these
crates brought a new crate into the workspace graph.

## Library (`change-detection`)

| Crate | Why |
| --- | --- |
| `sniff` (path) | Repository discovery, pinned commit trees, the pinned index, untracked-file enumeration, worktree settings, package-area derivation, and `blast_radius` interpretation (`parse_blast_radius_detailed`), so a document's declarations mean the same here as in `sniff blast-radius` |
| `tree-hugger` (path) | Literal Rust `mod` declarations for placements and detailed declarations, occurrences, attributes, doc comments, and macro invocations for changed files. Both projections use trees parsed from captured bytes. |
| `biscuit-file` (path; `toml`, `yaml`, `url`; default features off) | The spanned TOML parser, strict single-document YAML, frontmatter extraction, JSON/YAML value locators, and `url` for sanitizing Cargo source locators. No PDF backend |
| `biscuit-hash` (path; `blake3`, `json`; default features off) | BLAKE3 entry digests and key-order-insensitive canonical-JSON identities (identity generation 1) |
| `gix` `=0.90.0` (`sha1`, `dirwalk`, `excludes`, `parallel`; default features off) | Object reads, the index, and the ignore-aware directory walk. Pinned with `sniff`, whose handles it shares; `parallel` makes a repository handle `Send + Sync` |
| `cap-primitives` 4.0.3 | Anchored, no-follow worktree reads, so a symbolic link is never followed and a path cannot escape the worktree. Already in the graph through `cap-std` |
| `memchr` 2.7 | Finds the first CR or LF of each Markdown header line in one forward search, fast even in unoptimized builds. Already in the graph through `tree-hugger` |
| `similar` 2.7 | Myers line diff for the changed line ranges inside a declaration |
| `glob` 0.3 | Cargo `workspace.members` and `exclude` patterns, matched the way Cargo matches them |
| `serde` 1 (`derive`), `serde_json` 1 | The report types and the JSON report |

The `test-fixtures` feature adds no dependency; it exposes capture-boundary
injection seams and a per-analysis parse log for the package's own tests.

Dev-dependencies add `change-detection` itself with `test-fixtures`,
`biscuit-test-harness`, `jsonschema` 0.55 (the workspace-wide pin, to
validate emitted reports against `change-report-v1.schema.json`),
`tempfile` 3, and `test-toolkit` (the test-layout gate).

## CLI (`change-detection-cli`)

| Crate | Why |
| --- | --- |
| `change-detection` (path) | `analyze` and the report types |
| `clap` 4.5 (`derive`, `wrap_help`) | Argument parsing |
| `serde` 1, `serde_json` 1 | Pretty-printed `--json` output |
| `biscuit-terminal` (path) | Text output through `Prose` and `UnorderedList`, with plain rendering and per-stream terminal detection |
| `renderable` (path) | `OutputOptions`, `TerminalProfile`, and `Width`, which build the plain and degraded terminals the components render on |

Dev-dependencies add `biscuit-test-harness`, `test-toolkit`, and `tempfile` 3.
