# Biscuit File

A Rust library and CLI for working with files and file formats.

## Functional Overview

- **Convert data formats** -- Move data freely between JSON, JSON5, YAML, and TOML
- **Extract PDF content** -- Pull text or Markdown from PDF documents
- [**Write YAML with a chosen indentation**](./docs/topics/yaml-writing.md) -- serialize any value as YAML laid out at the destination's width (four spaces by default), checked to parse back to the same value
- **Read Markdown frontmatter** -- Extract and convert the YAML or TOML metadata block from Markdown files
- [**Analyze and repair YAML source**](./lib/README.md#yaml-source-analysis-and-repair) -- produce span-aware diagnostics, inspect certainty, and safely apply deterministic edits
- **Detect file types** -- Automatically identify files using extensions and magic bytes
- [**Read JSON Lines and CSV/TSV**](./docs/topics/data-readers.md) -- parse one JSON value per line, or strictly read delimited rows (opt-in `delimited` feature), keeping every record's line and byte offsets. Reuse source positions across diagnostics in one file.
- [**Fetch remote content**](./docs/topics/fetch.md) -- one HTTP(S) primitive with deny-all host consent (`FetchPolicy`), blanket consent as an explicit `allow_all()` mode, and redirects never followed (opt-in `fetch` feature)
- [**File Resolution**](./docs/topics/file-references.md) -- resolves the file path of a passed in file using a set of smart and consistent path based logic
- [**Glob references**](./docs/topics/file-references.md#glob-references-globreference) -- match a set of files with a file-reference prefix plus a glob, most local first (`GlobReference::new(["^**/*spec*.md", "!&**/_completed/**"])`)
- [**Portable references**](#portable-references) -- write the link to a file that keeps working when the document, repository, or host moves (`docs/x.md`, `./x.md`, `&docs/x.md`, `~/x.md`, `{{VAR}}/x.md`)
- [**Portable path text**](#portable-path-text) -- render a `Path` as forward-slash text without breaking Windows verbatim, UNC, or device paths

## Packages

| Package                   | Description                                               |
|---------------------------|-----------------------------------------------------------|
| `biscuit-file` (lib)      | Core library with parsers, converters, and file detection |
| `biscuit-file-cli` (`bf`) | Command-line interface for all conversions                |

## Quick Start

```sh
# Install the CLI
cargo install --path cli

# Convert between formats
bf config.toml --yaml
bf data.yaml --json
bf settings.json --toml
bf config.json5 --json

# JSON5 output (unquoted keys, single-quoted strings, trailing commas)
bf data.json --json5

# Compact single-line output (JSON and JSON5)
bf data.json --compact
bf data.json --json5 --compact

# Extract frontmatter from Markdown
bf README.md --json
bf post.md --toml

# Extract text from PDFs
bf document.pdf
bf document.pdf --md

# Pipe through STDIN
cat data.json | bf --input-format json --yaml
```

Prebuilt `bf` binaries for macOS and Linux (archives, a shell installer, Homebrew, and cargo-binstall) are **planned**; see [Distributing prebuilt binaries](../docs/distribution.md).

## Portable References

A `FileResolutionContext` describes a file tree with two directories: `cwd`,
where `./`, `../`, and bare references start (usually the authoring document's
directory), and `base_dir`, the root of the tree (the repository root inside a
repository). Relative references must stay inside `base_dir`, both as written
and through symlinks, unless the reader opts in with
`allow_external_relative()`.

`PortablePath` turns an absolute path, or a link an author wrote, into the
most portable reference that verifiably resolves back to the same file:

```rust,no_run
use biscuit_file::{FileResolutionContext, PortablePath};

let ctx = FileResolutionContext::new("/work/repo/apps/web/docs").with_repository_root("/work/repo");
let found = PortablePath::from_path("/work/repo/foo.md").with_ctx(&ctx).file_reference()?;
assert_eq!(found.reference().raw(), "foo.md");
# Ok::<(), biscuit_file::PortablePathError>(())
```

The default strategy preserves authored intent, then tries implicit
tree-root paths, nearby relative links, the repository root (`&`), a
declared environment root, home, and absolute paths. See
[Portable References](./docs/topics/file-references.md#portable-references-portablepath).

For file and directory values read from launch bases, use
`ImplicitBases::Launch` with `PortabilityPreference::VALUE_STRATEGY`.
See [launch lookup](./docs/topics/file-references.md#implicit-relative-paths)
and [value spelling](./docs/topics/file-references.md#spell-values-for-launch-lookup).

## Portable Path Text

Turning a `Path` into text is a domain boundary, and `.replace('\\', "/")` is
the wrong tool for it: applied to `\\?\C:\CON` it yields `//?/C:/CON`, which is
neither a path nor a URL. Two unfeatured functions own the policy — available
even with `--no-default-features`:

```rust
use std::path::Path;
use biscuit_file::{to_forward_slash_string, try_forward_slash_string};

// Separators are normalized; a safely reducible `\\?\` prefix is removed.
assert_eq!(to_forward_slash_string(Path::new(r"docs\file.md")), "docs/file.md");
```

`to_forward_slash_string` renders portable text when a faithful slash-separated
spelling exists and otherwise returns the **native** spelling unchanged.
`try_forward_slash_string` is the same function with the fallback exposed as `None`
so a caller can act on it.

Reach for `try_forward_slash_string` when a native spelling would be wrong output —
a Markdown link destination, for instance, where CommonMark's backslash escapes
mean `\\server\share\f.md` does not survive a parse. Reach for
`to_forward_slash_string` when native text is still correct for the consumer:
diagnostics, completions, YAML scalars.

A path is declined when it is a Windows UNC, device-namespace, or verbatim path
that `dunce::simplified` would not reduce — including reserved DOS names,
trailing dots or spaces, over-`MAX_PATH` paths, and paths whose `.` or `..`
components are literal filenames under `\\?\`. Nothing is collapsed lexically;
`dunce`'s refusal is authoritative.

Two conversions are lossy and deliberate: non-Unicode path data becomes U+FFFD
via `Path::to_string_lossy`, and on Unix a literal `\` in a filename is rendered
as `/`.

Because rendering is lossy, rendered text is never a comparison key. To ask
"is this path inside that directory?" or "what is the relative route from here
to there?", use `PathIdentity` (feature `file-reference-syntax`), which compares whole
components losslessly:

```rust
use std::path::Path;
use biscuit_file::PathIdentity;

let root = PathIdentity::new(Path::new("/opt/config"));
assert!(!PathIdentity::new(Path::new("/opt/config-old/a.toml")).starts_with(&root));
```

## Canonical Paths and the Home Directory

`canonicalize_simplified` (unfeatured) follows symlinks like
`std::fs::canonicalize` but, on native Windows, returns `C:\work\repo` instead
of the verbatim `\\?\C:\work\repo` whenever both name the same file. Use it
whenever a canonical path is returned, stored, shown, or parsed again; a raw
`canonicalize` belongs only inside a comparison where both sides are
canonicalized the same way.

`home_dir()` (feature `file-reference-syntax`) is the one home reader: `HOME` on macOS
and Linux, `USERPROFILE` on native Windows (setting only `HOME` there changes
nothing), the platform profile lookup when the variable is unset, and `None`
for a relative value. The result is used as spelled, never canonicalized.
`user_cache_dir()` (same feature) names the per-user cache directory from
that home: `<home>/Library/Caches` on macOS, `$XDG_CACHE_HOME` or
`<home>/.cache` elsewhere on Unix, `%LOCALAPPDATA%` on native Windows.

```rust
let home = biscuit_file::home_dir();                       // Option<PathBuf>
let cache = biscuit_file::user_cache_dir();                // Option<PathBuf>
let here = biscuit_file::canonicalize_simplified(std::path::Path::new("."))?;
# let _ = (home, cache, here);
# Ok::<(), std::io::Error>(())
```

See [Home](./docs/topics/file-references.md#home-) and
[Canonicalizing Paths](./docs/topics/file-references.md#canonicalizing-paths).

## Supported Formats

| Format                 | Read | Write |
|------------------------|:----:|:-----:|
| JSON                   | yes  | yes   |
| JSON5                  | yes  | yes   |
| YAML                   | yes  | yes   |
| TOML                   | yes  | yes   |
| Markdown (frontmatter) | yes  | --    |
| PDF                    | yes  | --    |
| JSON Lines (library)   | yes  | --    |
| CSV, TSV (library)     | yes  | --    |

`bf` converts only the first six; it detects JSON Lines, CSV, and TSV and
rejects them. See [Data Formats and Readers](./docs/topics/data-readers.md).
