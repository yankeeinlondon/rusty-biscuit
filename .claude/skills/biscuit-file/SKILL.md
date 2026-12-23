---
name: biscuit-file
description: >
  Expert knowledge for the biscuit-file Rust library and CLI (`bf`) providing format conversion (TOML/YAML/JSON/JSON5), PDF extraction, file type detection, and file reference resolution. Use when working in the `biscuit-file/` package area, using biscuit-file types (Toml, Yaml, Json5, Pdf, FileReference, FileResolutionContext, PortablePath, PortabilityPreference, PortablePathError, BaseDirOrigin, PathPosition, MagicPathTier, LaunchScope, ImplicitBases, EntryKind, PlannedTarget, SelectedLocalTarget, StoredReferenceError, ShadowCache, ShadowProbe, GlobReference, GlobReferenceError, GlobListing, SkippedEntry, FileType, DataFormat, FileReferenceError, JsonLines, DelimitedData, Indentation, IndentStyle, to_yaml_string), adding the biscuit-file dependency, implementing file resolution, resolving file references, writing portable links or cleaning up relative links, converting between data formats, extracting PDF content, reading markdown frontmatter, reading JSON Lines or CSV/TSV, writing YAML with a chosen indentation, or detecting file types.
---

- Read [references/format-conversion.md](references/format-conversion.md) when converting between TOML, YAML, JSON, JSON5, or PDF formats
- Read [references/file-references.md](references/file-references.md) when resolving file references (`@`, `&`, `^`, `vault:`, `%`, `{{ENV}}`), including the local-before-home `@` tiers, launch `@` scope, and `GlobReference` (native order, `take_first`, `GlobReferenceError`, `SkippedEntry`)
- Read [references/cli.md](references/cli.md) when working with the `bf` CLI tool
- Read [references/detect.md](references/detect.md) when using file type detection (`detect_file_type`, `detect_file_type_from_bytes`, `FileType`)
- Read [references/api.md](references/api.md) for full API surface of all types (Toml, Yaml, Json5, Pdf, FileReference, FileType, DataFormat, detect, PdfConfig)
- Rendering a `Path` as text? Use `biscuit_file::to_forward_slash_string` / `try_forward_slash_string` (unfeatured) — never write another `.replace('\\', "/")`. Text that must select the same path when read back (a selected file's spelling, a stored reference) uses `faithful_path_text`, which never renames. See [references/api.md](references/api.md#portable-path-text)
- Canonicalizing a path whose result leaves a private comparison (returned, stored, shown, hashed into a shared key, reparsed)? Use `biscuit_file::canonicalize_simplified` (unfeatured), never `std::fs::canonicalize`, `.canonicalize()`, or `dunce::canonicalize`. In biscuit-file, Claudine, and Darkmatter (lib and CLI) a source guard fails on any other direct call unless it is listed, by file, enclosing item, and operation, as a private-comparison exception in that package's `tests/l1/path_lookup_guard.rs` (biscuit-file-cli: `tests/cli_tests.rs`); the engine is `darkmatter/cli/tests/common/path_lookup_guard.rs`
- Need the user's home? Call `biscuit_file::home_dir()` (`file-reference-syntax`), qualified: `HOME` on POSIX, `USERPROFILE` on native Windows (`HOME` alone does not relocate it), relative home → `None`, never canonicalized. Never `dirs::home_dir` / `std::env::home_dir`; Claudine's guard rejects them, and a bare `home_dir()` imported from elsewhere is an unresolved candidate. Request-scoped code captures it once and passes it down (`PolicyContext`, `SensitivePathChecker::home_dir()`); a new read also needs a `biscuit_file::home_dir` entry in that package's `context_construction_guard.rs`
- Need a per-user cache directory? Call `biscuit_file::user_cache_dir()` (`file-reference-syntax`), never `dirs::cache_dir`: macOS `<home>/Library/Caches`, other Unix absolute `$XDG_CACHE_HOME` else `<home>/.cache`, native Windows absolute `%LOCALAPPDATA%` else `None`; empty/relative variables count as unset, home is `home_dir()`, `None` means run without a persistent cache; code holding a request snapshot calls `user_cache_dir_from(env, home)` instead. See [references/api.md](references/api.md#canonicalization-and-home)
- Writing YAML text from a value? New output uses `biscuit_file::to_yaml_string(&value, indentation)` (or `Yaml::to_yaml_string`) rather than `serde_yaml_ng::to_string`: pass the destination's `Indentation` (resolved by Sniff) or `Indentation::default()` (four spaces) when there is no destination. The writer walks the backend's parsed value (never its text), keeps each scalar's backend spelling, indents lists one level under their key with compact `- key:` items aligned two columns past the dash, falls back to a JSON-escaped double-quoted string only where a literal block cannot carry the content (indicator above 9, root indicator, only line breaks, CR/BOM/NEL/LS/PS), and reparses and compares (order included) before returning. See [the topic doc](../../../biscuit-file/docs/topics/yaml-writing.md)
- Comparing paths (`starts_with`, relative route)? Use `biscuit_file::PathIdentity` — the one lexical, lossless, Windows-aware identity. See [references/api.md](references/api.md#path-identity)
- Context has two directories: `cwd()` (where explicit relative paths and default implicit lookup start) and `base_dir()` (tree root + relative boundary; read `base_dir_origin()` / `base_dir_is_boundary()`, never compare it with `cwd()`). Reader opt-in: `allow_external_relative()`. See [references/file-references.md](references/file-references.md)
- Opt in to `ImplicitBases::Launch` at the request boundary. Derived contexts keep the mode and frozen launch tree. `LaunchScope::bases()` also supplies completion, implicit glob, and recursive search order. `resolve_detailed_as` selects file or directory entries. `plan_target` uses an existing parent on a launch-mode miss. To keep the entry a reference selected (not its text), use `DetailedResolution::selected_local_target()` or the unprobed `FileReference::plan_local_target(&ctx)`; the `SelectedLocalTarget` rechecks the selecting context's boundary with `check_containment()` / `probe_file()`.
- Spell file and directory values with `PortablePath` and `PortabilityPreference::VALUE_STRATEGY`, with one request-scoped `ShadowCache` for batches. Supply known other checkout roots with `with_foreign_checkouts`. The `to_forward_slash_string` helpers rewrite separators for display. Use `PortablePath` for verified references.
- Matching a **set** of files with a prefix plus glob (`^**/*spec*.md`, `!&**/_completed/**`)? Use `biscuit_file::GlobReference` (`list_files`, `take_first`, `matches`, `roots`; `lists_file` for a caller that walks `roots` itself with its own filters and must offer exactly what `list_files` would — or `prepare(&ctx)` to resolve once for such a walk, whose `may_list_below` lets it skip folders no pattern reaches — `matches` judges a file symlink where it sits, `lists_file` also drops one whose target leaves the tree; `matches_without_context` for a caller with no request, which judges an absolute path by bare and absolute patterns only) — the only prefix-plus-glob implementation; never split a sigil from a glob or call `globset` yourself. `FileReference` never reads glob syntax. See the "Glob References" section of [../docs/topics/file-references.md](../../../biscuit-file/docs/topics/file-references.md)
- Asking whether text is a well-formed file reference without touching the host (no filesystem, environment, or network)? `FileReference::new(s).is_ok()` is the passive structural validator, identical on every OS: it rejects `""`, NULs, hostless or malformed URLs (`https://`), recursive URLs, and empty or rooted vault paths. Darkmatter's `is_file_type` and `file_exists`'s malformed-text `false` both reach it through `resolve_ctx::is_well_formed_reference`; never add a second syntax check. Corpus: `biscuit-file/lib/tests/l1/structural_validation.rs`. See [the topic doc](../../../biscuit-file/docs/topics/file-references.md#structural-validation)
- Writing a link to a file (portable `./`, `&`, `~`, `{{VAR}}`, absolute)? Use `biscuit_file::PortablePath` — never hand-roll a relative or env-rooted spelling. See [references/api.md](references/api.md#portable-references-portablepath)
- Need the `{{VAR}}` names a reference uses, or the portable variables a context declares through `PORTABLE_ENV_VARIABLES`? Call `FileReference::env_variables()` and `FileResolutionContext::portable_variables()`; never scan the text yourself. Darkmatter's config loader uses both to refuse a `permissions` entry rooted at an undeclared variable.

- Fetching a URL? Use the `fetch` feature's `fetch`/`post` with a `PolicyClient` (never follows redirects) and a `FetchPolicy`: `default()`/`deny_all()` allow nothing, `allow_host` one exact host, `HostPattern::Wildcard` subdomains only, and `allow_all()` every host as an explicit mode (`allows_every_host()`), never a wildcard hostname. No policy relaxes the HTTP(S)-only scheme check or redirect blocking; a caller that follows a redirect or serves a cached body asks `is_allowed` again. See [the topic doc](../../../biscuit-file/docs/topics/fetch.md)

- Read [references/architecture.md](references/architecture.md) for module layout, feature flags, and re-exports

- Read [../docs/topics/file-references.md](../../../biscuit-file/docs/topics/file-references.md) for the authoritative file reference topic doc
- Read [biscuit-file/docs/dependencies.md](../../../biscuit-file/docs/dependencies.md) for dependency versions reference

 |

## Package Area Structure

```
biscuit-file/
├── lib/                    # Core library (biscuit-file crate)
├── cli/                    # CLI binary `bf`
├── docs/                   # Documentation
```

Optimization info: effective when targeted: `biscuit-file`, `biscuit-file lib`, `bf`, `FileReference`, `Toml`, `Yaml`, `Json5`, `Pdf`, `FileType`, `DataFormat`, `detect_file_type`
 in code or docs

 | CLI help | installed binary

 | Key Commands: `just build`, `just lint`, `just test`, `just install` (run from package area root)
 | Test from anywhere in the package area via `just test` (no subcommand needed)
  | The `bf` binary is installed to `~/.cargo/bin/`
  Key source: `src/lib/mod.rs` (public API surface) and `src/file_reference/mod.rs` (internal + re-exports)
  Source file | Key Types Exported |
  ---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  `lib.rs` | `Toml`, `TomlError`, `TomlSource` | `yaml/mod.rs` | `Yaml`, `YamlError`, `YamlSource` | `json5/mod.rs` | `Json5`, `Json5Error`, `Json5Source` | `json5/format.rs` | `to_json5_pretty`, `to_json5_compact` | `pdf/mod.rs` | `Pdf`, `PdfConfig`, `PdfError` | `pdf/types.rs` | `PdfMarkdown`, `PdfToc`, `PageRange`, etc. |
  `detect.rs` | `FileType`, `detect_file_type`, `detect_file_type_from_bytes` | `format.rs` | `DataFormat` | `error.rs` | `BiscuitFileError` | `file_reference/mod.rs` | `FileReference`, `PathPosition` | `FileReferenceError` |
  `file_reference/parse.rs` | Parsing logic (internal) | `file_reference/resolve.rs` | Resolution logic (internal) | `file_reference/context.rs` | `FileResolutionContext`, `BaseDirOrigin`, `LaunchScope` | `file_reference/portable/` | `PortablePath`, `PortableReference`, `PortabilityPreference`, `PortablePathError`, `PathIdentity` |

## Feature Flags

See [Cargo.toml](../../../biscuit-file/lib/Cargo.toml) for the full list. Key defaults: `toml`, `yaml`, `json5`, `extract`, `lopdf`, `file-reference`.

`file-reference` implies `file-reference-syntax`: the passive grammar (`FileReference::new`/`class`/`payload`, `GlobReference::new`, the error types, `FileResolutionContext` as data, `PathIdentity`) with `globset` and `url` but no `gix` or `walkdir`. A crate that only parses or classifies references enables `file-reference-syntax`; anything that calls a `resolve*`, `candidate_plan*`, `complete_partial*` method, lists or matches a glob, or uses `PortablePath` or `find_git_root` needs `file-reference`. The `l1` binary builds with `--no-default-features --features file-reference-syntax,yaml` (`just lint` and `just test` check it), so a test that resolves belongs in a module gated on `file-reference` in `tests/l1/main.rs`. See [references/architecture.md](references/architecture.md#feature-flags)

Reading JSON Lines or CSV/TSV? `json_lines::read_json_lines(text) -> Result<JsonLines { values, line_offsets: Vec<JsonLineRecord { line, offset, text: Range } > }, JsonLinesError>` is unfeatured; `delimited::read_delimited(text, b',' | b'\t') -> Result<DelimitedData { headers: Option<DelimitedRecord>, rows }, DelimitedError>` needs the opt-in `delimited` feature (`csv` + `csv-core`, not in `default`). Every record keeps its line and byte offset and every delimited field its raw source offset; quote violations and ragged rows are typed errors. Row-to-object mapping and header-name checks belong to the caller. `detect_from_extension(&Path)` is public. See [the topic doc](../../../biscuit-file/docs/topics/data-readers.md)

Locating a value for a diagnostic? `data_locations::{locate_json, locate_jsonl, locate_toml (toml), locate_json5 (json5)}(text, pointer) -> Option<usize>` give the byte offset of the value at an RFC 6901 pointer (last duplicate key wins; `None` = report the pointer only, so locate the parent for a missing child); use `locate_json5_key` for a JSON or JSON5 member name and `locate_jsonl_key` for a JSON Lines member name (both require `json5`); CSV/TSV field offsets need no locator. Convert any byte offset with `source_position(text, offset) -> Option<(line, char column)>` (LF/CRLF break lines, lone CR does not; locate against BOM-stripped text). `json5_parse_error_offset` (json5) gives the byte offset where a JSON5 text fails to read: its syntax error, or a grammatical token that cannot become a value (oversized number, bad escape). Never pass a parser's own column through. See [the topic doc](../../../biscuit-file/docs/topics/data-readers.md#source-positions-and-data-locators)

`biscuit_file::frontmatter` (feature `yaml`) locates a Markdown document's leading `---` block without parsing it or depending on a Markdown crate: `extract_frontmatter_block(source)` returns `Ok(Some(FrontmatterExtraction))` (YAML text, `yaml_span`/`block_span`/`body_span`, `yaml_base_line`), `Ok(None)` when there is no block, or `Err(FrontmatterEnvelopeError::FenceMismatch)` for a near-miss fence such as `----`; `line_spans`/`LineSpan` and `detect_near_miss_fence` are its line helpers. `simplified-schema` reads Markdown `$schema` through it. See [references/api.md](references/api.md#frontmatter-envelope)

Consumers of the split: `simplified-schema` depends on `file-reference-syntax` (plus `yaml`, `json5`) and enables full `file-reference` only through its own default `file` feature, so its text-only build carries no `gix` or `walkdir`.

To add: `schema` (JSON Schema validation) or `pdfium` (high-fidelity PDF). Use `full` in enable everything.

In `Cargo.toml`:
```toml
[dependencies]
biscuit-file = { path = ".../biscuit-file/lib", features = ["toml", "yaml", "file-reference"] }
```

## Code Conventions
- **No `unwrap()` or `expect()` in production code paths**
- Library code uses `thiserror` for error types; CLI uses `color-eyre`
- Use `tracing` for instrumentation (already integrated)
- `assert!` for assertions in tests only
- Avoid explicit `# Heading` (H1) inside `///` docblocks; use `## Heading` (H2) for sections
- Recommended section order: summary, `## Examples`, `## Returns`, `## Errors`, `## Panics`, `## Safety`, `## Notes`
- When adding new deps: `biscuit-file` uses existing version of `infer` crate for file type detection
- When adding docs, update READMEs, Cargo.toml, docs/dependencies.md, and skill files in sync
- Do not create documentation files unless explicitly requested
- `just` runner commands: `just build`, `just lint`, `just test`, `just install` always from package area root.
- Test runner uses `just test` (or underlying `cargo test`/`cargo nextest`).
- Wiremock for HTTP mocking; tempfile for temp dirs; serial_test for test isolation. Re-exported types from `biscuit-file` (e.g., `biscuit_file::serde_yaml_ng::Value`) avoid direct crate dependencies.
- Check `docs/dependencies.md` before adding deps to confirm availability and version.

For many JSON5 or JSON Lines positions in one source, reuse `JsonLocations` for pointer offsets and `SourcePositions` for line/column conversion. `yaml::YamlLocations` retains the lexical map for exact block lookups.
