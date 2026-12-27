# Input routes and recipes

This page explains two libraries that answer questions about one commit:

- **Routes**: which Cargo targets compile a given file, is it compiled only
  for tests, and which conditions is it compiled under?
- **Recipes**: what does a set of `just` recipes run?

Read it before you change `evidence_client::git_inputs::routes` or
`evidence_client::git_inputs::just`, or when you want to know why a file or
recipe was judged the way it was.

Both read *committed* Git objects. They never look at a checkout, run Cargo or
`just`, or evaluate anything, so an old commit can be read as easily as the
current one, on any operating system.

The [gate-input identity](input-identity.md) uses both to decide whether two
commits tested the same thing, and the CI planner writes what the identity
leaves out into its plan. The planner also uses routes to find
[every package that compiles a changed file](docs/cicd/test-inputs.md#a-file-that-a-package-compiles).

## Which targets compile a file

Cargo builds *targets*: a library, a program, a test binary, a benchmark, an
example, or a build script. Each starts at one root file, such as
`src/lib.rs`, and reaches other files from there. `RouteIndex` follows every
target of every workspace package and records each way it reaches a file, a
*route*.

```mermaid
flowchart LR
    lib[Target: library<br/>src/lib.rs] -->|mod schema;| schema[src/schema.rs]
    schema -->|"#[cfg(test)] mod tests;"| tests[src/schema/tests.rs]
    schema -->|include_str!| data[src/default.yaml]
    test[Target: test binary<br/>tests/l1/main.rs] -->|mod helpers;| helpers[tests/l1/helpers.rs]
```

```rust,ignore
let view = GitTreeView::open(&git, &commit).await??;
let index = RouteIndex::build(&view).await??;

index.routes("claudine/lib/src/composition/schema/tests.rs");
index.classify("claudine", "claudine/lib/src/composition/schema/tests.rs");
```

The two `?` are two kinds of failure: the outer one means Git could not
answer, the inner one names an object the repository does not have (a shallow
clone, for example).

### What the index follows

| Written in the source | Reaches |
| --- | --- |
| `mod name;` | `name.rs` or `name/mod.rs`, where rustc looks for it |
| `#[path = "x.rs"] mod name;` | that file |
| `include!("x.rs")` | that file, which is read as source too |
| `include_str!("x.txt")`, `include_bytes!("x.png")` | that file, which is not read further |
| any include of `concat!(env!("CARGO_MANIFEST_DIR"), "/x.txt")` | the file in the package's directory |

Only these forms are followed. A file that code opens while it runs, and a
file that a build script or a derive macro reads while compiling (for example
a `rust_embed` folder), has no route.

### What a file is to a package

`classify(package, file)` gives one of four answers. The same file can have a
different answer for another package.

| Answer | Meaning |
| --- | --- |
| `Shipped` | a build other than a test build compiles it |
| `TestOnly` | only test builds compile it |
| `NotCompiled` | no target of the package compiles it |
| `Unknown(reason)` | the package may compile it in a way the index cannot see |

A route counts as a test route in two cases: the target is a test binary, or
something on the route has a `cfg` condition that only a test build meets.
Benchmarks, examples, and build scripts count as shipped.

| Condition | Test route? |
| --- | --- |
| `cfg(test)`, `cfg(all(test, unix))` | yes |
| `cfg(any(test, all(test, unix)))` | yes, every alternative needs `test` |
| `cfg(any(test, unix))` | no, an ordinary Unix build meets it |
| `cfg(not(test))`, `cfg(feature = "test")` | no |
| `cfg_attr(…)` | no |

A single file holding both shipped code and `#[cfg(test)] mod tests { … }` is
`Shipped`, even when only its tests changed.

### When the answer is `Unknown`

Some code cannot be followed by reading it. Each case marks the target
**incomplete**, with the file, line, and reason:

- a path that is computed, such as
  `include!(concat!(env!("OUT_DIR"), "/table.rs"))`, because the build script
  decides what the generated file contains
- a `mod name;` that a macro produces
- an `include_str!` in a macro that other files can call, because its path is
  relative to the caller
- a file that is missing, ambiguous, a symlink, or not valid Rust
- a manifest that cannot be read

One incomplete target makes the whole package cautious. A file in the
package's directory, or one that some other target compiles, is `Unknown`
unless a shipped route to it is already known. For example, while a library
includes generated code, none of its test files is reported as `TestOnly`.

To make such a package precise again, write the path as a plain string, or
declare the module outside the macro. `Incomplete::test_only` tells you
whether only tests are affected, and `Incomplete::in_macro` whether the cause
is written in a macro, so that it matters only if that macro is called and
compiles it.

### What a change to a file affects

`classify` is for deciding which inputs to leave out, so any doubt covers the
whole package. To decide what a change to a file must run, use
`file_use(package, file)`. It charges a doubt only to the target that has it,
and only when that target could mean this file:

| Answer | Meaning |
| --- | --- |
| `Shipped` | a build other than a test build compiles it |
| `Unknown(reason)` | a build other than a test build may compile it |
| `Tests(targets)` | only these targets' tests use it; one with `unresolved` set may also use it in a way the index cannot see, so only its whole test binary covers a change |
| `NotCompiled` | no target uses it |

For example, a test macro contains
`include_str!(concat!("samples/", $name, ".yaml"))`. `classify` calls every
test file of the package `Unknown`. `file_use` does not, because no Rust file's
path ends in `.yaml`. Without the final `".yaml"` it would report that test
binary as `unresolved`.

For a file that is not Rust, such as a document or an image, ask
`embedders(file)` instead. It answers for every package at once, with only
those that embed the file or may:

```rust,ignore
index.embedders("docs/guide.md");
// {"beta": Shipped}
```

It is stricter about doubt than `file_use`. An include that cannot be followed
counts only when its written path ends like the file:

| Include that cannot be followed | `embedders("alpha/data/table.txt")` |
| --- | --- |
| `include_str!(concat!(env!("OUT_DIR"), "/table.txt"))` | `alpha` is `Unknown` |
| `include_str!(env!("TABLE"))` | not listed: it could name any file, so every document would count |
| `include!(concat!(env!("OUT_DIR"), "/table.rs"))` | not listed: it names a Rust file |

A package's manifest can also show that CI never compiles a target: its
`required-features` are not all enabled by `[package.metadata.ci.tests]`. Such
a target has `disabled_in_ci` set.

### See the index for a commit

From `evidence-client/`:

```sh
just route-index              # the current commit
just route-index HEAD HEAD~1  # two commits, as a comparison reads them
```

It prints the number of packages, targets, files, and routes, the targets CI
never compiles, every incomplete target with its reasons, and the time taken.

### What a package can ignore

`refine(package, input_paths)` turns the answers into two lists: files of
other packages this one can ignore, and files outside `input_paths` it
compiles. It returns nothing at all when a manifest leaves the workspace in
doubt.

```rust,ignore
let refinement = index.refine("beta", &["alpha".into(), "beta".into()]);
// Some(Refinement { exclusions: ["alpha/tests/l1/main.rs"], additions: [] })
```

A dependency whose *own tests* cannot be followed can still be refined,
because no other package builds those tests. One whose shipped code cannot be
followed is never refined. [The package's
code](input-identity.md#the-packages-code) lists the exact conditions.

## What a condition is on a target

`cfg_uses(source)` lists every `cfg`, `cfg_attr`, and `cfg!` condition in a
Rust file with its line, including those in macro bodies.
`Predicate::on(target)` says what one comes to, without running rustc:

```rust,ignore
let linux = TargetFacts::of("x86_64-unknown-linux-gnu")?;

Predicate::parse("unix")?.on(linux);                         // Ok(Always(true))
Predicate::parse("all(unix, feature = \"x\")")?.on(linux);   // Ok(Depends("feature = \"x\""))
Predicate::parse("any(unix, tokio_unstable)")?.on(linux);    // Err("tokio_unstable")
```

`Depends` holds what the build, not the target, decides. Two targets that give
an equal result compile the guarded code alike in every build. A custom
option is always an error, even beside one that would decide the result, and a
condition that cannot be read is listed with no predicate.
`TargetFacts::applies` answers the same for a manifest's `[target.…]` key.
The planner uses these to find [the packages that lint the same
everywhere](ci-planner/docs/overview.md#which-packages-lint-the-same-everywhere).

## What a recipe runs

CI starts from a few recipes in the repository's `justfile`. `just::resolve`
collects everything that decides what those recipes run, as a list of lines.
Two commits with the same lines run the same thing.

```rust,ignore
let graph = JustGraph::load(&view, "justfile").await??;
match resolve(&graph, &["_lint"]) {
    Closure::Refined(lines) => { /* compare the lines */ }
    Closure::Whole { files, reason } => { /* compare every Just file */ }
}
```

For this file, starting from `check`:

```just
export RUST_LOG := "warn"
color := "red"
unused := "x"

# Check one package
[group('ci')]
check pkg: _prepare
    echo {{ color }}
    just _report {{ pkg }}

_prepare:
    mkdir -p out

_report pkg:
    cargo clippy -p {{ pkg }}

release:
    cargo publish
```

the lines cover `check`, its dependency `_prepare`, the `_report` recipe it
calls, `color`, and `RUST_LOG`. They leave out `unused`, `release`, the
comment, and the group.

| Counts | Does not count |
| --- | --- |
| a reached recipe's name, parameters, defaults, dependencies, and body | recipes, aliases, and imports nothing reaches |
| every attribute not listed on the right, even an unknown one | the attributes `group`, `doc`, and `private` |
| every setting, and every exported variable | variables that are neither exported nor read |
| every variable a counted line reads, and the variables its value reads | comments and blank lines between recipes |
| every line of a script, and `#` lines of an ordinary recipe | `#` lines that `set ignore-comments` drops |

An `eager` variable counts like an exported one, because `just` evaluates it
whichever recipe runs. When a name is defined twice, the definition `just`
would use counts. A recipe in a module is written `module::name` and sees only
that module's names.

### When every file counts

A recipe can call `just` again in a way that cannot be read from the text, for
example `just "$name"`, `just --justfile other.just build`, or a call after
`cd`. In that case the answer is `Whole`: the SHA-256 of every Just file the
root imports, and the reason. The same happens when a file has a syntax error,
an import is missing, a name is not defined, or a definition differs by
operating system. A difference anywhere in those files then counts, which may
repeat a check but never skips one.

The lines do not cover a script file that a recipe starts, a file its
expressions `read()`, or the environment it runs in. A caller that depends on
those must compare them separately.
