# Change Detection

Change Detection describes what a Git change touched and what it *may*
affect. Point it at a comparison (your uncommitted work, your staged
commit, or two commits) and it reports the changed files, what changed
inside them, which other packages and documents may be affected and why,
and what it could not analyze.

It understands the things a Rust monorepo is made of:

- **Configuration**: TOML, JSON, and YAML are compared as values, so a
  reordered table is not a change and a changed key is named exactly.
- **Cargo**: which package owns each file, dependency declarations,
  `Cargo.lock` rows, and which packages depend on a changed one through
  direct or inherited paths.
  Rejected dependency tables produce analysis limits while usable tables
  still contribute facts. Manifest and lockfile diagnostics locate authored values
  when their spans are available. Valid cross-package `source-inputs`
  declarations identify possible test inputs on each side.
- **Rust source**: which declarations changed, and how (body, signature,
  visibility, attributes, documentation), which re-exports may be affected,
  and which tests changed. Test identities and source roles use side-specific
  Cargo targets and Rust module placements.
- **Documentation**: documents that declare, in their `blast_radius`
  frontmatter, the files whose change should prompt a review of them.

The report is **advisory**. It selects no CI work and proves nothing passed,
and every gap in the analysis is listed as a limit, so "no effects found"
is never mistaken for "nothing is affected". It never contains
configuration values or source text, and the same inputs analyzed the same way
produce the same JSON on any machine.

## Packages

| Package | What it is |
|---|---|
| [`change-detection`](lib/) | The library: `analyze(&AnalysisRequest) -> Report` |
| [`change-detection-cli`](cli/) | The `change` command, a thin renderer over the library |

## Install

```sh
just -f change-detection/justfile install   # from the repository root; installs `change`
```

## Examples

```sh
change                                       # HEAD vs. the working tree
change repo --staged                         # HEAD vs. the index: what the next commit holds
change repo --base origin/main --head HEAD   # two commits: what this branch changes
change repo --base v1 --head v2 --json       # one JSON report, for scripts
```

```text
Changes comparing commit v1 with commit v2

2 changed files: 2 modified.

- modified config.yaml
- modified parser/src/lib.rs
...
Effects

- package parser (parser/Cargo.toml) -> package app (app/Cargo.toml) (cargo_declared, new side)
- path parser/src/lib.rs -> document docs/parsing.md (documentation_declared, new side)
```

From Rust:

```rust
use change_detection::{AnalysisRequest, Comparison, analyze};

let report = analyze(&AnalysisRequest::new(".", Comparison::Staged));
println!("{} changed files, exit {}", report.files.len(), report.exit_code());
```

## Documentation

- [How change detection works](docs/overview.md): comparison modes, how a
  report is built, outcomes, and what the evidence means
- [The `change` command](docs/cli.md): invocations, options, output, and
  exit codes
- [The change report](docs/report.md): every field of the schema-version-1
  report, with examples ([JSON Schema](docs/change-report-v1.schema.json))
- [Dependencies](docs/dependencies.md)
