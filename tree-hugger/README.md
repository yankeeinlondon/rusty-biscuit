---
name: frontmatter
---

# Tree Hugger

A library (and CLI) for generating diagnostics and symbol summaries across multiple programming languages using Tree-sitter.

<img src="../assets/tree-hugger-512.png" style="width: 250" />

## Packages

```txt
tree-hugger
├── cli - uses `clap` to provide a CLI application (`hug`)
├── lib - library APIs for symbol and diagnostic extraction
```

- [Tree Hugger CLI](./cli/README.md): the `hug` command
- [Tree Hugger Library](./lib/README.md): the `tree-hugger` crate

## Install

```bash
cargo install --path tree-hugger/cli   # from the repository root
just install                           # or, from tree-hugger/
```

Prebuilt `hug` binaries for macOS and Linux (archives, a shell installer, Homebrew, and cargo-binstall) are **planned**; see [Distributing prebuilt binaries](../docs/distribution.md).

## Supported Languages

Tree Hugger reports functions in all 16 languages, and types and imports
where the language has them:

| Language   | Type kinds                             | Imports |
|------------|----------------------------------------|:-------:|
| Rust       | struct, enum, trait, alias             | Yes     |
| TypeScript | type alias, interface, enum, class     | Yes     |
| JavaScript | class                                  | Yes     |
| Go         | type (struct/interface), alias         | Yes     |
| Python     | class                                  | Yes     |
| Java       | class, interface, enum, record         | Yes     |
| C#         | class, struct, interface, enum, record | Yes     |
| C          | struct, union, enum, typedef alias     | -       |
| C++        | class, struct, union, enum, alias      | -       |
| Swift      | type, interface (protocol), alias      | Yes     |
| Scala      | class, trait, module, enum, alias      | Yes     |
| PHP        | class, interface, trait, enum          | Yes     |
| Perl       | package (module)                       | -       |
| Bash       | -                                      | -       |
| Zsh        | -                                      | -       |
| Lua        | -                                      | -       |

Each declaration gets a **kind** (Function, Method, Class, Interface, Enum,
Trait, TypeAlias, Field and so on), kept as distinct as the language allows.
[Symbol Kinds, Visibility and `static`](./docs/symbol-kinds-and-visibility.md)
lists exactly what each language reports.

## Using the CLI

The `hug` binary lists declarations, references, imports and diagnostics, and
finds oversized files:

```bash
hug symbols                         # every declaration in the nearest package
hug functions --changed-files --json      # functions in uncommitted files, as JSON
hug refs parse --callers 'src/**'   # who calls `parse`
hug blast-radius --base default     # this branch's changed declarations, their dependents and tests
hug lint 'src/**/*.rs'              # lint and syntax diagnostics
```

The Rust reference reports preserve the trait as written in each reported
`impl` and resolve member uses through written receiver types, supported
generic defaults, module visibility, and the traits in scope.
The captured Cargo manifest selects Rust crate roots and build scripts.
Each target's edition governs import roots and implicit preludes, including
when a removal is traced through a pinned base.
Rust references in a shared module resolve when every authored placement
agrees on the target. Inline module paths select the source files of
their children.
Written paths in Rust macro arguments appear as usages, with limited
evidence when an argument can introduce a closer binding.
Competing conditional routes and earlier method candidates limit dependency
and callee proof, including when implicit dereferencing can bypass a
feature-gated method or field, or when a reference or standard pointer can
supply an earlier implementation of the same trait. An impl can inherit a
feature gate from its module, and a written type alias in an impl header
can leave its members as possible bindings.
A surviving route into another crate also limits what a removal can prove.
[Rust reference resolution](./docs/references/language-support.md#rust-1)

Repeat runs reuse each file's stored analysis from one SQLite database
(`~/.tree-hugger.db`, or `TREE_HUGGER_DB`), so a warm scan parses only what
changed. [Using the `hug` CLI](./docs/cli.md) is the reference for every
command and option.

## Documentation

The [`docs/`](./docs/) pages are the reference; this README is only an
overview.

- [Tree Hugger Overview](./docs/overview.md): **start here**: what Tree Hugger
  does, its core ideas, and which page to read next
- [Using the `hug` CLI](./docs/cli.md): every command, option, output format
  and exit status
- [Using the Tree Hugger Library](./docs/library.md): the Rust API
- [Symbol Reports](./docs/symbol-reports.md): the declaration commands in depth
- [Symbol Records](./docs/symbol-records.md): what each record holds
- [Symbol Kinds, Visibility and `static`](./docs/symbol-kinds-and-visibility.md)
- [Scope-Aware References](./docs/references.md): occurrences and `hug refs`
- [Blast Radius](./docs/blast-radius.md): changed declarations and what
  depends on them, with member evidence tied to the receiver visible at each use,
  and the Rust tests they reach as nextest filters
- [Re-exports](./docs/reexports.md): what each language forwards, and how
  complete the report is
- [Declared Type Relations](./docs/type-relations.md) and
  [Cyclomatic Complexity](./docs/cyclomatic-complexity.md)
- [Tree Hugger's Persistent Symbol Cache](./docs/cache-design.md)
- [Grammar Tiers](./docs/grammar-tiers.md): which grammars a build
  carries (`core`, `extended`, `lang-*` features)
- [Tree-sitter Queries](./docs/queries.md): the query files behind every
  report, and what is vendored from nvim-treesitter
- [Testing Tree Hugger](./docs/testing.md): running the tests, for
  contributors
- [Release Notes](./docs/release-notes.md): what changed, with before/after
  examples
