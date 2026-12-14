# Biscuit File Dependencies

## File References And Remote Fetch

File references are split across two features. `file-reference-syntax` is the
passive grammar: it parses file and glob references and holds the data types
(including `FileResolutionContext`) and needs only `globset` and `url`.
`file-reference` enables `file-reference-syntax` and adds resolution, glob
listing, portable references, and git root discovery, which bring in `gix`
and `walkdir`.

- `url` is enabled by `file-reference-syntax` so `FileReference` can classify HTTP(S)
  descriptors without applying local path normalization to URL syntax.
- `gix` (pure-Rust, `default-features = false` + `sha1`) is gated behind
  `file-reference` and used only for repository-root discovery in
  `find_git_root`. It replaces the former `git2`/libgit2 dependency so the
  crate (and its consumers, e.g. `sniff`) carries no C-linked git backend.
- `globset` is gated behind `file-reference-syntax` and compiles the glob half of a
  `GlobReference` (a file-reference prefix followed by a glob); only the
  `file_reference/glob/` module names it, and only `glob/parse.rs` builds a
  matcher (`roots.rs` holds the compiled `GlobMatcher`). It belongs to the
  syntax feature because `GlobReference::new` compiles each pattern to
  report invalid glob syntax before any context exists. It is a passive
  syntax dependency, not a resolver dependency: it performs no I/O, so a
  consumer that keeps only `file-reference-syntax` (for example
  `simplified-schema` without its `file` feature) still compiles it. Darkmatter already depends on the
  same `0.4` line, so the workspace gains no new crate. Patterns are built
  with explicit options, never the crate defaults: `literal_separator(true)`,
  case-sensitive, and `backslash_escape(false)` on every OS (the default is on
  for Unix and off for Windows), so a literal `[` or `*` is escaped with
  character classes (`globset::escape`), which read the same everywhere.
- `walkdir` is gated behind `file-reference` and walks a `GlobReference`'s
  search directories (`file_reference/glob/list.rs`), which is also how a
  recursive `%` reference searches. It is used with `follow_links(false)`, so
  a directory symlink is never descended; file symlinks are judged
  separately against the relative boundary.
- `dunce` is unconditional and reduces a Windows `\\?\` verbatim path to its
  legacy spelling — but only when the legacy spelling is equivalent — at the
  crate's three boundaries:
  - `canonicalize_simplified` (unfeatured), the crate's only
    `dunce::canonicalize` call. Every filesystem canonicalization in
    biscuit-file, Claudine, and Darkmatter whose result leaves a private
    comparison goes through it, including the resolver's containment check.
  - `simplify_root` (behind `file-reference-syntax`), the resolver's root
    boundary, which context validation also uses to normalize anchors.
    Anchors reach the resolver in both spellings (`std::fs::canonicalize` yields
    verbatim; `gix` and an environment-read home usually yield legacy), and Win32 applies no path
    normalization under the verbatim prefix, so a reference's own `/` separators
    would never resolve.
  - `to_forward_slash_string` / `try_forward_slash_string` / `faithful_path_text`, the path→text boundary, which
    is unfeatured and so cannot depend on an optional crate. `dunce`'s refusal
    to reduce is authoritative there: a declined path keeps its native spelling
    rather than becoming URL-shaped text.

  It is a no-op on every other target and has no transitive dependencies.
- `reqwest`, `bytes`, and `tokio` are gated behind the off-by-default `fetch`
  feature. They provide the shared policy-enforcing HTTP primitive used by
  Darkmatter compose and side-effect network paths.

The default feature set includes URL classification through `file-reference-syntax`,
but it does not compile the HTTP client stack unless `fetch` is enabled.

## Delimited Text

- `csv` (1.3) and `csv-core` (0.1.13) are optional and gated behind the
  off-by-default `delimited` feature (included in `full`); a build without it
  does not depend on either. They serve only `biscuit_file::delimited`.
  - `csv` decodes each record's cells (quotes removed, doubled quotes
    collapsed).
  - `csv-core` runs a second, synchronized pass. Each `read_field` call reports
    how many source bytes it consumed, and a running total gives each field's
    raw start in the source text. The `csv` crate cannot supply that: its field
    ranges index the unescaped record buffer, so after a doubled quote they no
    longer match the source (in `a,"x""y,z",q` the third field starts at byte
    11 of the source, not where the buffer puts it).
  - Both crates accept malformed quoting rather than fail, so the reader checks
    each raw field itself (see the `delimited` rules in
    [Data Readers](./topics/data-readers.md)).

  Both were already in the workspace lockfile; darkmatter's library enables the
  feature.

## Data Locators

- `serde_json` is built with its `raw_value` feature. `locate_json` and
  `locate_jsonl` (`biscuit_file::data_locations`) walk a pointer by
  deserializing each container on the path as `&RawValue`, whose address in
  the source text is the value's byte offset. The crate enables the feature
  itself rather than relying on another workspace member (Darkmatter also
  enables it) to unify it in.
- `locate_toml` uses the `toml` crate's `DeTable::parse` spans and
  `locate_json5` uses `json-five`'s token spans; both crates were already
  dependencies, behind the `toml` and `json5` features.

## Development Only

- `test-toolkit` is a development dependency for the `test_layout` gate and the
  YAML `serializer_guard` in the consolidated `l1` test binary, and of
  `biscuit-file-cli` for its own serializer guard. It adds no crate to the workspace: every crate
  it brings is already in `Cargo.lock`.
