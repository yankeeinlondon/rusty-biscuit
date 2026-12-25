# Release Notes

Changes to Tree Hugger that alter what it reports or how its output looks,
newest first. Each note shows the change with a before/after example where
the output changed; the linked pages describe the current behavior.

## `blast-radius` lists the tests a change reaches

- **Each searched change has a `Tests` block.** The references that make up
  the dependents are followed, within `--depth`, to Rust test entry points
  (`#[test]`, `#[tokio::test]`, `#[rstest]`, `#[rstest::rstest]`), and each
  test is placed in its Cargo target with a nextest filter, or listed as
  unplaced with a reason. A searched change with no tests says
  `(no tests found)` and the limits that may hide one.
- **An import in the declaration's own file is judged by the package
  resolver.** It was dropped as naming something elsewhere, so in
  `src/lib.rs` a `mod tests { use super::helper; … }` that called `helper`
  was neither a dependent of a change to `helper` nor a reason to select its
  test, and no limit said so. It is now `established` when the import binds
  the declaration, `name_only` when the resolver cannot tell, and still
  excluded when it names another declaration. `hug refs` lists such a use
  as resolved.
- **A removed declaration's tests are proven per placement.** In a file
  shared by several Cargo targets, a surviving use of a declaration only
  one target removed starts a test path in that target alone, where
  nothing binds it now and the pinned base bound it in the same placement;
  tests in a target where the use still binds its own declaration are not
  selected, even with `--include name-only-test-paths`. Base proof made in
  a placement the working tree no longer has (a module moved to another
  target, or renamed) gives no selector: such a test is listed unplaced
  with the new reason `unproven_module_route`, and the site counts under
  `unresolved_placement_sites`. Editing unrelated modules in the same
  file keeps a placement's history. A proven reference without a proven
  placement is no longer widened to every placement of its file's targets.
  Beside a proven placement, a placement of the same reference that the
  resolver cannot decide (an ambiguous glob import or a feature-gated
  import in one target, for example) keeps its tests as `name_only`
  candidates with their selectors, for a changed declaration as well as a
  removed one: a test using it directly is listed, and a helper using it
  is followed with `--include name-only-test-paths` and otherwise counted
  under `name_only_helper_sites_unfollowed`. The proven placement's
  strength is never lent to it. The dependent lists are unchanged.
- **`--include name-only-test-paths`** also follows name-only references
  through helpers, for the test lists only.
- **JSON report version 2.** Each symbol change gains `tests` and
  `test_discovery`, a file-level change gains `"tests": null` and its
  `test_discovery`, the envelope's `coverage` gains `test_search`, and every
  `owner` gains `is_test` and `is_runnable_test`.
- **`hug refs --json` owners carry the same two flags.** Every `owner` of an
  `occurrences`, `name_only_suggestions` or `resolved` row and of a
  `coverage` region gains `is_test` and `is_runnable_test`, and the
  `declaration`'s `visibility` holds their computed values (both were
  always `false`); the declaration's file lists `flags` among its
  `completed_capabilities`. Targets and candidates are unchanged, and the
  refs report stays at version 2.

  ```text
  hug --json refs helper    # src/lib.rs: #[test] fn local() { helper(); }
  before: "owner":{"id":"d459…","name":"local","qualified_name":"src/lib.rs#local"}
  after:  "owner":{"id":"d459…","name":"local","qualified_name":"src/lib.rs#local",
                   "is_test":true,"is_runnable_test":true}
  ```
- **Symbol schema 5.4.** Records gain the required
  `visibility.is_runnable_test` flag. Analyses stored by earlier versions
  are recomputed on first use.

Before:

```text
$ hug --plain blast-radius
…
    resolved
      - src/cli.rs#main 3:1 — Call parse 4:5

1 change (1 declaration, 0 file-level); 2 dependents listed, 3 files searched.
```

After:

```text
$ hug --plain blast-radius
…
    resolved
      - src/cli.rs#main 3:1 — Call parse 4:5
    Tests (depth 1)
      (no tests found)
      Limits: 2 helpers at the depth bound not expanded.

1 change (1 declaration, 0 file-level); 2 dependents listed, 3 files searched.
```

See [Tests a change reaches](./blast-radius.md#tests-a-change-reaches).

## `dead-code` reads every language's exits and keeps reachable code

- **Swift, Scala, Perl, Bash and Zsh report dead code.** The rule looked for
  parse nodes those grammars never produce, so a Perl or shell file got no
  findings and Swift and Scala only some calls and `throw`. Their `return`,
  `break`, `continue` and `throw`, Perl's `last`, `next`, `redo`, `die` and
  `exit`, and a script's `exit` and `return` now end a block. PHP `die`, in
  any letter case, is reported like `exit`.
- **A conditional exit is left alone.** `cmd || exit 1`, `(exit 1)`,
  `open … or die …` and `last if …` do not make the statements after them
  dead.
- **A `switch` case ends at its own `return`.** JavaScript, TypeScript, C,
  C++ and C# reported every case after one that returns as unreachable.
  They now report the statements after the `return` inside that case.
- **A short-circuit operand is not an exit.** `let x = ok || panic!();` in
  Rust no longer makes the next statement unreachable.
- **Top-level exits are reported.** A `throw` at the top of a JavaScript or
  TypeScript file and `exit` at the top of a PHP file or a shell script now
  make the rest of the file unreachable.

Before:

```text
$ hug lint --plain deploy.sh
(nothing reported)
```

After:

```text
$ hug lint --plain deploy.sh
deploy.sh (Bash)
[semantic] warning [dead-code]: Unreachable code after unconditional exit
  --> deploy.sh:5:3
     |
 5 |   echo "done"
   |   ^^^^^^^^^^^
```

See [Diagnostics](./library/diagnostics.md#dead-code).

## Package resolution in every language

- **A Rust impl is the evidence of the type its own path names.** Every
  `impl Shape for …` whose self type ended in the same name was given to
  one type of that name, whichever was declared first, and the trait was
  bound across all those impls at once, so an impl of another trait spelled
  `Shape` (after its own `use`) made the real one `name_only` with
  `ambiguous_binding`. Now each impl belongs to the declaration its
  self-type path resolves to from where it is written (`other::Kid`,
  `super::Kid`, an alias), its trait is bound from that position, and
  `--depth 2` follows each type to its own users. A Rust constructor's
  return type is resolved the same way before it types a local. With
  `src/holder.rs` holding `pub struct Kid; pub mod other { pub struct Kid; }`
  and `impl Shape for other::Kid {}` then `impl Shape for Kid {}`:

  ```text
  hug blast-radius   (doc comment added to Shape in src/api.rs)
  before: - src/holder.rs#Kid 2:1 — Implements Shape 4:6, Implements Shape 5:6
  after:  - src/holder.rs#Kid 2:1 — Implements Shape 5:6
          - src/holder.rs#other::Kid 3:17 — Implements Shape 4:6
  ```

- **A file with a syntax error limits every lookup it could change.** A
  removed declaration was marked dangling when its use went through a
  forwarder now pointing at a module that ends in an unfinished
  declaration, through an `export *` barrel whose other branch is damaged,
  or beside a damaged file of the same Go, Swift, Scala, Java, C#, PHP,
  C/C++, shell or Perl package; a kept declaration was proven through such
  a barrel. These uses are now `name_only` with `incomplete_sources`, and
  every file of a searched language that parsed with recovery is listed
  under `limited_files`, wherever its damage is. With `src/entry.ts`
  holding `export * from './api'; export * from './replacement';` and
  `src/replacement.ts` ending in `function writing(`:

  ```text
  hug blast-radius   (gone removed from src/api.ts)
  before: - src/use.ts#run 3:1 dangling — Call gone 4:10
  after:  - src/use.ts#run 3:1 — Call gone 4:10 (incomplete_sources)
          1 file parsed only with recovery; its references were not searched:
            - src/replacement.ts
  ```

- **A base clause's evidence is at the base's own name.** A relation was
  placed at the first token of the header spelled like the base, and a
  base written with generic arguments, a qualifier or a comment
  (`Shape<string>`, `Kid(Shape[int])`, `impl Shape<u8> for Kid`,
  `Geo /* docs */ . Shape`) was not identified as the relation at all. Now
  every base written as a name path records the token of its last name as
  its `source_span` (in every language, where only Swift recorded one
  before), the relation is that token and is identified by it, a generic
  constraint or template default that names the type stays a `usage`, and
  a qualifier spelled like the type (`Shape.Shape`) is not listed once the
  clause is proven. With `src/kid.ts` holding
  `export class Kid<T extends Shape> extends Shape {}`:

  ```text
  hug blast-radius   (Shape edited in src/api.ts)
  before: - src/kid.ts#Kid 3:8 — Extends Shape 3:28, Usage Shape 3:43
  after:  - src/kid.ts#Kid 3:8 — Usage Shape 3:28, Extends Shape 3:43
  ```

  `impl Shape<u8> for Kid` is now `Implements Shape<u8>` owned by `Kid`,
  so `--depth 2` reaches the users of `Kid`; before, it was a `Usage` of
  code without a declaration owner. `hug refs` keeps calling these rows
  usages and leaves them out of `--callers`. Cached analyses from earlier
  builds are recomputed. See
  [Blast Radius](./blast-radius.md#evidence).

- **`hug refs` lists every use its package resolver proves in the
  declaration's own file.** Only field uses were listed there before; a
  method called through a typed receiver, a type or function the
  file-local lookup left name-only (a Python base `class B(A)`, a
  qualified `A.norm(self)`, a Java `new C<String>()`), and the other uses
  `hug blast-radius` already counted as `established` stayed name-only
  suggestions, so `--callers` showed no proven caller while `--callees`
  named the target. Each is now one `resolved` row, in place of its
  suggestion, in JSON and text; a site already established is not
  repeated. With `src/lib.rs` holding `struct P`, `P::norm` and
  `fn run(p: P) -> u32 { p.norm() }`:

  ```text
  hug refs 'src/lib.rs#P::norm' --callers 'src/**'
  before: Name-only suggestions (same name, not proven to refer to this declaration)
            src/lib.rs#run 7:1
              - Call p.norm 8:7 — NameOnly, candidates: src/lib.rs#P::norm
  after:  Resolved (proven by package resolution)
            src/lib.rs#run 7:1
              - Call p.norm 8:7
  ```

  A Rust `impl Tr for Q` written apart from `struct Q` no longer adds
  `Usage Tr` rows at the names `Q` and `t`; the written `Tr` is the row,
  owned by `Q`. `hug blast-radius` likewise lists one `Implements Tr` at
  the written `Tr`, owned by `Q`, where it listed a site at `Q` and
  another at `t` (and `--depth 2` no longer follows `Q` from those).
  The JSON shape is unchanged (the refs report stays at version 2).
  See [`hug refs`](./references/hug-refs.md#what-is-listed).

- **A use written inside a declaration without a body belongs to that
  declaration.** In `hug blast-radius` and in `hug refs`' rows from the
  package, a field's or enum variant's type, a property annotation, a type
  alias's right-hand side, a static's initializer, a bodiless method
  signature and a C# unclassified first base were code without a
  declaration owner (the whole file), so `--depth 2` stopped there. Each is
  now owned by the innermost declaration that writes it, and depth goes on
  to that declaration's users:

  ```text
  pub struct Held(pub Box<dyn Shape>);
  before: src/holder.rs code without a declaration owner [1:1–4:1] — Usage Shape 3:29
  after:  src/holder.rs#Held 3:1 — Usage Shape 3:29
          src/build.rs#keep 3:1 (2 steps) — Usage Held 3:19, Usage Held 3:28
  ```

  The trait of an `impl Tr for other::Q` in a file that does not declare
  `Q` is one site of code without a declaration owner, where it was owned
  by the impl's first member. `hug refs` groups its established rows in
  the declaration's own file under the same owners (`src/lib.rs#Same` for
  `pub struct Same(pub Box<dyn Shape>);` beside the trait, `src/lib.rs#Kid`
  for `impl Shape for Kid` beside `struct Kid`, where both were
  `file-level code`), in text and in the JSON row's `owner` and
  `owner_span`. See [Dependents](./blast-radius.md#dependents).

- **Locals taken from a literal `require` are followed.** A call through
  `const { read } = require("./api")`, the renamed `const { read: parse } =
  …`, or `const parse = require("./api").read` (also `["read"]`) is now a
  `resolved` dependent of the `read` that `api.js` exports, in JavaScript
  and TypeScript, with and without the cache; `hug refs` lists it and
  `hug refs --callees` gives its target. A default value or nested pattern
  in the destructuring, a reassigned `let`/`var`, or a shadowed `require`
  keeps the use `name_only` with its reason. With `use.js` calling
  `parse()` after `const { read: parse } = require("./api")`:

  ```text
  before: (no dependent)
  after:  resolved
            - use.js#run 3:1 — Call parse 4:10
  ```

- **Documentation and imports are capabilities of their own.** A JSON
  report now lists `documentation` among `completed_capabilities`, and
  `hug refs --json` also lists `imports`, because those reports print doc
  comments and resolve through imports:

  ```text
  hug --json functions
  before: "completed_capabilities": ["declarations", "flags"]
  after:  "completed_capabilities": ["declarations", "flags", "documentation"]
  ```

  The cache stores documentation and metrics in sections of their own, so a
  warm `hug functions --count` decodes the item records alone, and damage to
  the documentation, metrics or imports of a stored analysis no longer stops
  a listing that does not show them from being served. In the library, a
  query that does not ask for `Capability::Documentation` returns records
  with empty `docs`, and one that does not ask for `Capability::Imports`
  returns empty `imports` and `exports`. See
  [Which sections a query reads](./cache-design/lookup.md#which-sections-a-query-reads).

- **Rust field uses are occurrences (schema 5.3).** A field read or write
  (`p.x`, `p.x = 2`), a struct-literal field (`Point { x: 1 }`) and a
  struct-pattern field (`let Point { x, .. } = p;`) are each an occurrence
  of the field's name with the new `field_use` (`access` and the
  `receiver` as written), so `hug --json-full` lists them and the cache
  serves them warm. A shorthand `Point { x }` is two occurrences at one
  span: the read of the local `x`, then the field use. `hug refs` of a
  field now lists the uses in its own file that the package resolver proves
  from the written type, under the renamed `Resolved` heading:

  ```text
  hug refs 'src/lib.rs#Point::x' 'src/**'
  before: (no references)
  after:  Resolved (proven by package resolution)
            src/lib.rs#write 7:1
              - Usage p.x 8:7
  ```

  The heading was `Resolved (proven from other files of the package)`, and
  the boundary line now says the own file is read "by file-local lookup and
  written types". A field's `hug refs` resolved rows and `hug blast-radius`
  evidence carry `field_access` (`Read`/`Write`/`Initializer`/`Pattern` in
  `hug refs`, `read`/`write`/`initializer`/`pattern` in `blast-radius`),
  so a read and a write of `p.x` are told apart. See
  [Field uses](./references.md#field-uses).

- **Go, C and C++ field uses are occurrences too.** A Go selector field
  (`p.X`, `p.X = 1`, `p.X++`) and composite literal key (`Point{X: 1}`), and
  a C or C++ field access (`p.x`, `p->x = 1`, `(*p).x`, `c->origin.x`), is
  an occurrence with a `field_use`, so `hug --json-full` and the warm cache
  list them, and `hug refs` of a field lists the proven ones in the field's
  own file:

  ```text
  hug refs x point.h
  before: Resolved (proven by package resolution)
            use.c#far 2:5
              - Usage p.x 2:36
  after:  Resolved (proven by package resolution)
            point.h#set 4:20
              - Usage p->x 4:46
            use.c#far 2:5
              - Usage p.x 2:36
  ```

  A Go key under a named type (`Point{X: 1}`) stays a value read as well;
  package resolution keeps the one the literal's type proves, and
  `hug blast-radius` now writes a Go literal key with its type
  (`Usage Point{X` instead of `Usage X`). A package-qualified value
  (`geo.Max`) is an ordinary occurrence, and a called function-pointer field
  (`o->cb()`) stays a call. See [Field uses](./references.md#field-uses).

- **`hug refs` shows what limited its package search, in every
  direction.** `--callees` used to report empty package coverage: an
  unusable `compilerOptions.paths` left an alias call unproven with no
  reason, and an unreadable source reached `errors` but not
  `coverage.inaccessible`. Every direction now fills `coverage`, and the
  text report lists parse-limited files, located configuration limits and
  unreadable files after its rows, as `hug blast-radius` does:

  ```text
  hug refs caller --callees 'src/**'      # tsconfig.json: "paths": null
  before: - Call serve 2:35 — Scoped to an import (outside this file, no ID)
  after:  - Call serve 2:35 — Scoped to an import (outside this file, no ID)

          Package configuration limited import resolution; uses depending on it are name_only:
            - tsconfig.json:1:43 /compilerOptions/paths — must be an object
  ```

  In `--json`, `coverage.limited_files` entries are now
  `{"file", "reasons"}` objects (they were bare paths), matching
  `hug blast-radius`; the refs report stays at version 2, which this
  release introduces. Each `hug blast-radius --jsonl` line now carries the
  package `coverage` object of `--json`.
  `package_targets` returns `PackageTargets`, the targets with that
  coverage.
- **Go and Swift package configuration is checked before it proves a
  route.** A `go.mod` entry without its directive's arguments, inline or in
  a block (`replace example.com/other` with no `=>` target, `require
  example.com/b` with no version), now disables the Go resolver with a
  located limit instead of being ignored. A `go.work` at the package root
  or above it is read on both the current and base sides: its `replace`
  directives are located limits and the import paths they cover are
  `unsupported_config`, and a malformed one disables the resolver. In
  Swift, `exclude:` and `resources:` limit like `path:` and `sources:`,
  and a label spelled `path :`, across lines, or with a comment before its
  colon is recognized. A repeated `go` or `toolchain` directive and a
  version token Go rejects (`go sometime`, `toolchain stable`, `require
  example.com/dep banana`), in `go.mod` or `go.work`, are located limits
  too, and so is a `Package.swift` that parses only with syntax recovery
  (a target list missing its `])`). With `go.work` holding `replace
  example.com/demo/geo => ./fork`:

  ```text
  before: resolved
            - app/use.go#app.Run 5:1 — Call geo.Add 5:29
  after:  name_only
            - app/use.go#app.Run 5:1 — Call geo.Add 5:29
          Package configuration limited import resolution; uses depending on it are name_only:
            - go.work:5:9 replace — replaces `example.com/demo/geo` for the workspace, a redirection that is not supported
  ```

  See [Go](./references/language-support.md#go) and
  [Swift](./references/language-support.md#swift).
- **Every supported language now has a package resolver.** Go, Swift,
  Scala, C, C++, Java, C#, PHP, Perl, Lua, Bash and Zsh join Rust,
  TypeScript, JavaScript and Python: `hug refs` lists a use in another file
  and `hug blast-radius` reports it `resolved` when that language's import,
  include, `source` or module rules prove it. With `app/use.go` importing
  `example.com/demo/geo` and calling `geo.Add`:

  ```text
  before: name_only
            - app/use.go#app.Run 5:1 — Call geo.Add 5:29
  after:  resolved
            - app/use.go#app.Run 5:1 — Call geo.Add 5:29
  ```

  The `cross_file_resolver_unavailable` limit, and the listing's line
  saying import resolution covers only four languages, are gone. The
  `hug refs` boundary line now reads "… by its language's import, include
  and path rules." An invalid `go.mod` or a `Package.swift` with a custom
  target layout is reported under `config_limits`. See
  [Package resolution](./references/language-support.md#package-resolution).
- **An unreadable or damaged source no longer proves a use dangling.** If
  a source of the language cannot be read or analyzed, or parses only with
  recovery, a surviving use of a removed declaration stays `name_only` with
  the new limit `incomplete_sources`; while a source cannot be read, no
  target in another file is proven either. With `src/entry.ts` (which
  forwarded the deleted `gone`) left as invalid UTF-8:

  ```text
  before: resolved
            - src/caller.ts#main 3:1 dangling — Call gone 4:10
  after:  name_only
            - src/caller.ts#main 3:1 — Call gone 4:10
  ```

  A file whose import or re-export syntax is damaged is now listed under
  `limited_files` even when it does not mention the changed name. See
  [Dangling uses](./blast-radius.md#dangling-uses-of-a-removed-declaration).
- **A removed Rust test is classified by the base commit's layout.** A
  base-side declaration in `tests/` is test code when the base commit had a
  `Cargo.toml` above it, whatever the checkout holds now, so
  `--tests-only` and `--exclude-tests` select it the same way cold, warm and
  uncached. With `Cargo.toml` and `tests/old.rs` committed and both deleted:

  ```text
  hug blast-radius --count --tests-only
  before: 0
  after:  1
  ```

  Library callers pass the base tree's layout to
  `SourceFile::from_historical_bytes`, which now takes a fourth argument,
  and a reused result (`narrowed`) keeps the classification its source was
  read with. See
  [Test flags](./cache-design/lookup.md#test-flags-source-facts-are-stored-file-wide-rules-are-not).

## References followed through the package

- **`hug refs` searches the declaration's package**, not only its file. For
  Rust, TypeScript, JavaScript and Python a use in another file is listed
  when its import, re-export or module path proves it; a same-named use that
  nothing proves is still never listed. With `src/other.ts` importing and
  calling `parse` from `./app`:

  ```text
  before: (no rows from src/other.ts)
  after:  Resolved (proven from other files of the package)
            other.ts#main 2:1
              - Call parse 2:19
  ```

  The boundary line changed, a scope line follows it, and a `--callees` row
  a resolver proves names its target (`→ src/a.rs#helper`). `--json` is
  report version 2: `scope`, a top-level `coverage`, `resolved` rows, and
  `resolved_target` on callee rows. `--verbose` adds a `package search:`
  line. See [`hug refs`](./references/hug-refs.md#the-package-boundary).
- **`hug blast-radius` proves cross-file dependents** (`resolved`), marks a
  surviving use of a removed declaration `dangling`, and follows proven
  dependents with `--depth N`. Evidence carries `route` or `limit`, and
  unusable package configuration is listed under `config_limits`. See
  [Blast Radius](./blast-radius.md).
- **Rust glob imports through `super`, `crate` or `self`** (`use super::*;`)
  are recorded with their whole module path. Extractor revision 58
  re-analyzes cached files once.

## `--changed` selects changed declarations

- **`--changed[=BASE]` lists only the declarations added or modified
  against BASE**; it used to list every declaration of a changed file,
  which `--changed-files` still does. With only `area`'s body edited:

  ```text
  $ hug functions --changed-files
    - public method create(size: number): Shape [in class Shape] geometry.ts:14:3
    - public method area(scale: number): Area [in class Shape] geometry.ts:18:3
    - public function buildShape(): Shape geometry.ts:23:8
  $ hug functions --changed
    - public method area(scale: number): Area [in class Shape] geometry.ts:18:3
  ```

  Comment- and layout-only edits are not changes. `--json` adds
  `changes_by_id`, `--jsonl` adds `change`, and `--json-full` now rejects
  `--changed`. See
  [Changed declarations](./symbol-reports/changed-files.md#changed-declarations).

## Whole-member spans for fields and enum variants

- **A field's or enum variant's `source.declaration_span` covers the whole
  member**, so an edit to its type or payload lands inside it; `name_span`
  is still the name token. For `pub size: u32` in a struct body:

  ```text
  before: declaration_span = `size`               listed at rust.rs:5:9
  after:  declaration_span = `pub size: u32`      listed at rust.rs:5:5
  ```

  Listings, ctags and Markdown locations of such members move to the
  member's start. A consumer that highlights members by `declaration_span`
  should highlight `name_span` to mark the name alone. Names declared
  together (`int a, b;`) share one span and are listed in written order.
  Extractor revision 57 re-analyzes cached files once. See
  [Fields](./symbol-records/fields.md#member-spans-fields-and-enum-variants).

## Query licenses, readable command errors, unknown rule warnings

- **Tree Hugger's own queries are labeled `AGPL-3.0-only`**, the
  repository's license, in their provenance records; they were labeled
  `MIT`. Vendored nvim-treesitter queries keep `Apache-2.0`. See
  [Tree-sitter Queries](./queries.md#provenance).
- **A failing command prints a readable error.** It used to print the
  error's internal structure:

  ```text
  $ hug god-files nope-dir
  Error: Io { path: "nope-dir", source: Custom { kind: Other, error: "god-files scan directory does not exist" } }
  ```

  Now it prints one line, still with exit status `1`:

  ```text
  $ hug god-files nope-dir
  error: Failed to read `nope-dir`: god-files scan directory does not exist
  ```

- **Unknown rule names are accepted with a warning.** `--deny`, `--warn` and
  `--allow` values that name no registered rule, including the removed
  `unused-variable`, `shadowed-variable` and `deprecated-syntax`, print
  `warning: unknown rule '<name>'` once per run and leave the exit status
  unchanged. See [Using the `hug` CLI](./cli.md#lint).

## Unused library APIs removed

- **`TreeFile::reexported_symbols()` is removed.** It always returned an
  empty list. Use `TreeFile::reexports()` for the forwarding report, or
  filter `imported_symbols()` on `ImportSymbol::is_reexport`.
- **`is_reexport` and `unused-import` follow the re-export report.** The flag
  is decided from forwarding entries in every language, not from a Rust
  `visibility_modifier`, so a Rust `pub(self) use` is no longer a re-export
  and loses its `unused-import` exemption.
- **The query drift module is removed** (`check_query_drift`,
  `check_all_drift`, `summarize_drift`, `expected_upstream_revisions`,
  `DriftReport`, `DriftItem`). It only compared two revision strings.
  Each vendored query's provenance still records its upstream revision; see
  [Tree-sitter Queries](./queries.md#refreshing-a-vendored-query).

## Lint severities follow the rule registry; PHP `exec` and `EVAL` reported

- **One severity.** A library diagnostic now carries its rule's registry
  default severity. `undefined-symbol` was returned by the library as
  `Error` while `hug lint --experimental-semantics` showed a `Warning`; both
  now say `Warning`. Cached entries from earlier builds are recomputed.
- **Rules that never fired are gone.** `unused-variable`,
  `shadowed-variable` and `deprecated-syntax` are no longer registered or
  listed by `hug lint --list-rules`. Use `unused-symbol` for unused locals.
- **PHP `exec()` is reported** under `exec-call` (now titled "Dynamic code
  or command execution (exec)"), including `EXEC()` and the global
  `\exec()`, but not `Foo\exec()`. `--deny exec-call` therefore also fails on
  PHP files.
- **PHP `eval` matches in any letter case**, so `EVAL(...)` and similar
  spellings gain new `eval-call` findings. Python stays case-sensitive.

Before:

```text
$ hug lint --plain run.php   # exec('ls'); EVAL('1;');
(nothing reported)
```

After:

```text
$ hug lint --plain run.php
run.php (PHP)
[lint] warning [exec-call]: Dynamic code or command execution via exec() is discouraged
...
[lint] warning [eval-call]: Use of eval() is discouraged
...
```

See [Diagnostics](./library/diagnostics.md).

## Automatic package sections in stats

`hug functions|types|symbols|classes --stats` now prints overall totals followed
by package sections. Counts and documentation coverage keep their meanings.

Before:

```text
Kind / Count, Visibility / Count, Language / Count tables
Doc coverage: 1 of 3 documented (33.3%); 0 unavailable
```

After (tables abbreviated):

```text
All selected declarations
Kind / Count, Visibility / Count, Language / Count tables
Doc coverage: 1 of 3 documented (33.3%); 0 unavailable

utils (crates/utils)
Kind / Count, Visibility / Count, Language / Count tables
Doc coverage: 1 of 2 documented (50.0%); 0 unavailable

Unassigned
Kind / Count, Visibility / Count, Language / Count tables
Doc coverage: 0 of 1 documented (0.0%); 0 unavailable
```

JSON retains overall `stats` and report version 1, adding `package_root_dir`
and `groups`. Group paths resolve against the discovery root, which can differ
from the scan root. See [Package Stats](./symbol-reports/package-stats.md).

The intentional snapshot changes are `symbols.stats` (overall heading and
Unassigned section) and `symbols-stats.json` (discovery root and one null-package
group with the same stats as the overall totals). Both cover the existing
16-language fixture corpus; no declaration counts changed.

## Scope-aware references and `hug refs`

References are now resolved through each file's lexical scopes instead of
being bound to the first declaration with the same name:

- **Occurrences with a confidence.** Every reference is an occurrence with
  its owner, kind (`Call`/`Usage`) and confidence: `Scoped` (one proven
  binding), `NameOnly` (same-named candidates, none proven) or `Unresolved`.
  Rust, TypeScript and JavaScript resolve; every other language reports
  occurrences with `Limited` coverage and never claims a binding.
- **Honest summaries.** `relations.references`, `dependencies`,
  `referenced_by` and `semantics.is_recursive` come only from `Scoped`
  occurrences, so a shadowed local or `other.parse()` no longer links to
  `fn parse`, and a direct self-call makes `is_recursive` `Yes`:

  ```rust
  fn parse() {}
  fn run() { let parse = || 1; parse(); } // before: run -> fn parse; now: run -> the local
  ```

- **`hug refs`** lists one declaration's references, callers or callees,
  grouped by owner, with name-only suggestions kept apart:

  ```sh
  hug refs parse 'src/**'
  hug refs --id <ID> --callees 'src/**' --json
  ```

  Resolution never leaves a file, and every report says so.

Records move to schema **5.0** (a change of meaning, not of layout). Cache
entries written by earlier versions are re-analyzed once. The rules, the
language table and the recursion decision are in
[Scope-Aware References](./references.md).

## Generics, base types, modifiers, attributes and body lines

Records now fill fields that were declared but empty, all read from the
syntax tree in the same single parse (no compiler, no extra pass):

- **Generic parameters** (`type_info.generic_params`): name, kind (`Type`,
  `Lifetime`, `Const`), bounds and default as written, variance and position,
  for Rust, TypeScript, Go, Python, Java, C#, C++, Swift and Scala.
  Requirements on anything other than a declared parameter (`where T::Item:
  Copy`, a C++ `requires` clause) go to `type_info.constraints`.
- **Base types** (`relations.extends`, `relations.implements`, `relations.unclassified_bases`): each base as
  written, with a same-file `id` only when the name names exactly one
  declaration. A Rust trait impl adds its trait to its members and to the
  type it implements. C#, Swift and Scala preserve ambiguous bases in `relations.unclassified_bases`.
- **Modifiers and attributes**: `const fn`, `unsafe`, `mut`, `readonly`,
  `abstract`, `final`, `override`, `virtual`, `sealed`, `mutating`, in one
  fixed order; `attributes` lists the declaration's own attributes,
  annotations and decorators with their raw arguments.
- **Body size**: `metrics.lines` counts the lines of a function, method or
  constructor's body (`null` for other kinds and bodiless declarations).
- **Cyclomatic complexity**: `metrics.cyclomatic` is 1 plus one per decision
  (`if`, a conditional loop, a ternary, `&&`/`||`, a non-default arm, a
  guard, a `catch`) in that same body, nested functions and types left out.
  Rust, JavaScript and TypeScript have counting rules; every other language,
  a bodyless declaration and a body with a syntax error report `null`, which
  never means zero. The rules, with an example each, are in
  [Cyclomatic Complexity](./cyclomatic-complexity.md).
- **Outline rows show bases**: `hug types --tree` and `hug symbols --tree`
  end a type's row with them.

  ```text
  - class Square extends Base<number>; implements Shape, Comparable<Square> [3:1]
  ```

These facts arrived with record schemas **4.2** and **4.3** (unclassified bases, relation source spans and the required cyclomatic metric). Cache entries written by
earlier versions are re-analyzed once. Records converted to the older
`SymbolInfo` model lose these facts, since that model has no field for them.

## Precise, filterable symbol reports

The declaration commands (`functions`, `types`, `symbols`, `classes`) gain
record selectors and new report shapes. Two changes alter existing output.

- **Name filters use smart case.** A pattern without an uppercase letter now
  ignores case; any uppercase letter makes it case-sensitive. Add `!` or
  `--exact` to match a whole name.

  ```text
  # before: `hug functions parse` was case-sensitive
    - public function parse_config(path: &str) -> Config src/parse.rs:1:1
  # after: `parse` also finds ParseError; `Parse` still finds only ParseError
    - public function parse_config(path: &str) -> Config src/parse.rs:1:1
    - public function ParseError() src/parse.rs:6:1
  ```

- **`hug symbols` hides locals.** Parameters, function-local variables and
  nested functions are `local` scope and are no longer listed by default
  (over this package, 4,635 of the old 16,681 lines remain).
  `--all-scopes` or `--scope local` brings them back; `functions` and `types`
  still list every scope.

  ```text
  # before: hug symbols src/parse.rs
    - public function parse_config(path: &str) -> Config src/parse.rs:1:1
    - parameter path src/parse.rs:1:21
    - let parsed src/parse.rs:2:9
    - public function ParseError() -> () src/parse.rs:6:1
  # after (add --all-scopes for the old list)
    - public function parse_config(path: &str) -> Config src/parse.rs:1:1
    - public function ParseError() src/parse.rs:6:1
  ```

- **New selectors:** `--kind`, `--scope`/`--all-scopes`, `--visibility`,
  `--exported`, `--in`, `--exclude-tests`/`--tests-only`, `--undocumented`,
  `--deprecated`, `--async`, `--returns`, `--param-type`, `--min-params`, and
  `--file`/`--name`/`--exact` to say what a filter is. One selector path
  serves every command and output; a filtered run reuses the cache entry an
  unfiltered run wrote.
- **New outputs:** `--jsonl` (one self-describing line per declaration),
  `--count`, `--stats` (tables, or `--stats --json`), `--format plain|table`,
  `--tree` (members under their type) and `--signatures full|short|none`.
  Exactly one output mode is accepted per run (`--stats` composes with
  `--json` or a `--format`); `--json --json-full` together is now an argument
  error instead of silently meaning `--json-full`.
- **Records carry more facts.** Every record has a `scope` (`Item`, `Member`,
  `Local`), an `Async` modifier where declared, and a `qualified_name` in the
  language's own spelling (`.` for Java, `::` for Rust, …), prefixed with the
  file's path from the scan root (`src/shapes.rs#Point::norm`) unless a
  namespace or package roots it. `--json` and `--jsonl` always compute
  `is_test` and `is_deprecated`. Because IDs hash the qualified name, some
  record IDs changed; existing cache entries are re-analyzed once.
- **Interactive output wraps** at the terminal width with a hanging indent
  (`COLUMNS` overrides the width). Forced color (`CLICOLOR_FORCE=1`) counts as
  interactive, so it wraps too; `--plain`, `--format plain` and redirected
  output never wrap.
- **Source text cannot style the terminal.** Control characters in names,
  signatures and comments print as `\u{..}` escapes.

## Record-native symbol reports

The declaration commands (`functions`, `types`, `symbols`, `classes`) now
read the library's schema 4.0 records directly and analyze only what they
show.

- **Faster.** No listing runs lint, references or semantic analysis, files
  are analyzed in parallel, and a warm cache hit parses nothing. On this
  package, `hug functions --no-cache` went from 1.86 s to 0.12 s and a warm
  `hug functions` from 1.08 s to 0.04 s; peak memory of `hug symbols` over
  the whole monorepo fell from 3.48 GB to 1.95 GB.
- **New default order.** Declarations are listed by file, then source
  position, instead of alphabetically. `--sort name` and `--sort kind` give
  the other orders; `--sort-by-kind` and `--sort-by-module` are removed.

  ```text
  # before: alphabetical across files
    - public method area(self) -> f64 [in type Circle] src/shapes.rs:12:5
    - public struct Circle { radius: f64 } src/shapes.rs:3:1
  # after (default --sort file): file, then position
    - public struct Circle { radius: f64 } src/shapes.rs:3:1
    - public method area(self) -> f64 [in type Circle] src/shapes.rs:12:5
  ```

- **New JSON shape.** `--json` prints a versioned report holding only the
  command's records, with paths relative to `root_dir` and a trailing
  `errors` array. The old shape carried every file's full index, timestamps
  and absolute paths (39 MB for `hug --json functions` on this package, now
  2.7 MB on the same files), and its output changed on every run.

  ```text
  # before: {"schema_version":…,"files":[…],"symbol_indexes":[…every record…],…}
  # after:  {"report_schema_version":1,"schema_version":{"major":4,"minor":0},
  #          "root_dir":"…","files":[{"file":"src/shapes.rs","symbols":[…]}],"errors":[]}
  ```

- **`--json-full`** prints every file's complete index when you need it.
- **Labels come from the source's keyword.** `struct Meter`, `my $queue`,
  `local M` replace guesses such as `type Meter` or `= MAX_SIZE`.
- **A failed file no longer aborts the run.** It is printed to stderr, listed
  in `errors`, and makes `hug` exit `1`; the other files are still reported.
- **Quiet by default.** Cache problems are recoverable and silent;
  `--verbose` reports them with a cache and work stats line.

## Related pages

- [Using the `hug` CLI](./cli.md): every command and option as it works today
- [Symbol Reports](./symbol-reports.md)
- [Scope-Aware References](./references.md)
