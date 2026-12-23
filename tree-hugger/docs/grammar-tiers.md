# Grammar Tiers

Tree Hugger parses source with Tree-sitter grammars, one per language. The
grammar tables are large: all sixteen add about 30 MB to a binary. This page
explains how a program that links the `tree-hugger` library chooses which
grammars it carries, and what happens to a file whose grammar was left out.

## Choosing grammars

Each grammar is its own Cargo feature, named `lang-<name>`. Two features
group them into tiers; a tier is only a list of `lang-*` features and has no
other meaning in the code.

| Feature | Languages | Grammar size |
| --- | --- | --- |
| `core` | Rust, Python, Bash, JavaScript, TypeScript, Lua, Go | about 6 MB |
| `extended` (the default) | `core` plus Zsh, PHP, C, C++, C#, Java, Scala, Swift, Perl | about 30 MB |

The per-language features are `lang-rust`, `lang-python`, `lang-bash`,
`lang-javascript`, `lang-typescript` (which also carries TSX), `lang-lua`,
`lang-go`, `lang-zsh`, `lang-php`, `lang-c`, `lang-cpp`, `lang-csharp`,
`lang-java`, `lang-scala`, `lang-swift`, and `lang-perl`.

A caller that names no feature gets `extended`. To carry less, turn the
default off and name what you want:

```toml
[dependencies]
# Only the Core tier.
tree-hugger = { path = "../../tree-hugger/lib", default-features = false, features = ["core"] }

# Core plus one more language.
tree-hugger = { path = "../../tree-hugger/lib", default-features = false, features = ["core", "lang-java"] }
```

In this repository `hug` carries `extended`, and Darkmatter (and so `md`,
DMLS, and Claudine) carries `core`.

Cargo merges the features every package asks for into one build. A workspace
build that compiles `hug` and `md` together therefore gives both every
grammar. Building one package on its own, as an install or a release archive
does, keeps that package's tier.

## Files whose grammar is missing

Recognizing a language never depends on its grammar.
`ProgrammingLanguage::from_path("include/point.hpp")` is `Some(Cpp)` in every
build. Only parsing needs the grammar:

- `ProgrammingLanguage::tree_sitter_language()` and `grammar_for_path()`
  return a `GrammarUnavailable` error that names the language and its
  feature, and `grammar_available()` answers the same question as a `bool`.
- `SourceFile::parse()`, and every analysis built on it, fails with
  `TreeHuggerError::GrammarUnavailable { path, source }`. `hug` reports the
  file in `errors` with the kind `grammar_unavailable`, as it does any other
  file it could not analyze.
- `ProgrammingLanguage::detect()` and `tree_sitter_language_for_extension()`
  return `None`, as they do for an extension no language claims.
- A package resolver whose language has no grammar finds no facts in its
  files. A Swift package's `Package.swift` is reported as a configuration
  limit that says the build omits the Swift grammar.

Each extension follows its own language's feature. A `.h` header is always
C, so it needs `lang-c` even in a C++ project; Bash and Zsh share one
reference family, but a `.zsh` file needs `lang-zsh` and a `.sh` file needs
`lang-bash`.

## The shared cache

Builds with different tiers can use the same cache database
(`~/.tree-hugger.db`, or `TREE_HUGGER_DB`). An analysis is stored under a
fingerprint of the Tree Hugger version and extractor revision, the identity
of the one grammar that parsed the file, and that language's query text
([Tree Hugger's Persistent Symbol Cache](./cache-design.md)). Which other
grammars the build carries is not part of it. A Rust file that `md` (Core)
analyzed is therefore a cache hit for `hug` (Extended), and the other way
round.
