# Tree Hugger Diagnostics

Tree Hugger provides three categories of diagnostics: lint (pattern-based),
semantic (symbol analysis), and syntax (parse errors).

## Diagnostic Categories

### Lint Diagnostics

Pattern-based rules defined in `<lang>/lint.scm` queries.

| Language | Rule | Description | Default |
|----------|------|-------------|---------|
| **Rust** | `unwrap-call` | Explicit `.unwrap()` call | off (`restriction`) |
| **Rust** | `expect-call` | Explicit `.expect()` call | off (`restriction`) |
| **Rust** | `dbg-macro` | Debug macro `dbg!()` usage | on |
| **JS/TS** | `debugger-statement` | `debugger;` statement | on |
| **JS/TS** | `eval-call` | Usage of `eval()` | on |
| **Python** | `eval-call` | Usage of `eval()` | on |
| **Python** | `exec-call` | Usage of `exec()` | on |
| **Python** | `breakpoint-call` | Usage of `breakpoint()` | on |
| **PHP** | `eval-call` | `eval()`, any letter case | on |
| **PHP** | `exec-call` | `exec()`/`\exec()`, any letter case; not `Foo\exec()` | on |
| **JS/TS** | `console-log` | `console.log()` call | off |
| **Python** | `print-call` | `print()` call | off |
| **Go** | `fmt-println` | `fmt.Println()` call | off |

The package is `tree-hugger` and its library crate `tree_hugger`
(`use tree_hugger::TreeFile;`); there is no `tree_hugger_lib`.

`unwrap-call` and `expect-call` are `restriction`-category rules: the construct
is
valid and deliberate, so they are silent unless opted in with `--warn <rule>` or
`--deny <rule>` (or `--deny category:restriction`). `--allow` and `--strict`
never
enable an off-by-default rule.

### Semantic Diagnostics

Symbol analysis rules computed at runtime:

| Rule | Severity | Description | Default |
|------|----------|-------------|---------|
| `undefined-symbol` | Warning | Reference to undefined symbol | experimental |
| `undefined-module` | Warning | Reference to undefined module or namespace | experimental |
| `unused-symbol` | Warning | Symbol defined but never used | experimental |
| `unused-import` | Warning | Imported symbol never referenced | off (low confidence) |
| `dead-code` | Warning | Code after unconditional return/throw/panic | on |

`unused-import` is off by default (opt in with `--warn unused-import`): a
syntactic
scan cannot resolve imports used only via trait methods or macros, so it has an
irreducible false-positive rate. Imports forwarded by a re-export report entry (`pub use`, not `pub(self) use`; `ImportSymbol::is_reexport`) and type-position usages
(`fn f(x: T)`, `field: T`) are **not** flagged — those were fixed.

### Syntax Diagnostics

Parse errors detected by tree-sitter (ERROR and MISSING nodes). Each carries
the rule ID `invalid-syntax`: in the registry it is `correctness`, `Error`,
on by default, for every language.

## Getting Diagnostics

### Via Library

```rust
use tree_hugger::TreeFile;

let file = TreeFile::new("src/main.rs")?;

// Individual types
let lint = file.lint_diagnostics();
let syntax = file.syntax_diagnostics();

// Unified format
let all = file.diagnostics();
for d in all {
    println!("{:?}: {} at {}:{}",
        d.kind, d.message,
        d.range.start_line, d.range.start_column);
}
```

### Via CLI

```bash
# All diagnostics
hug lint "src/**/*.rs"

# Lint only (pattern + semantic)
hug lint "src/**/*.rs" --lint-only

# Syntax only (parse errors)
hug lint "src/**/*.rs" --syntax-only

# JSON output
hug lint "src/**/*.rs" --json
```

## Ignore Directives

Suppress diagnostics with comments.

### Line-Level Ignore

Ignores diagnostics on the **next** line:

```rust
// tree-hugger-ignore: unwrap-call
let value = option.unwrap();  // Not reported

// tree-hugger-ignore: unwrap-call, expect-call
let a = x.unwrap();  // Not reported
let b = y.expect("msg");  // Not reported
```

### Ignore All Rules

Omit rule names to ignore all rules:

```rust
// tree-hugger-ignore
let risky = data.unwrap();  // No diagnostics reported
```

### File-Level Ignore

Ignore a rule for the entire file:

```rust
// tree-hugger-ignore-file: unused-import
// All unused-import diagnostics suppressed in this file
```

### Comment Styles

Supported comment prefixes:

| Style | Languages |
|-------|-----------|
| `//` | Rust, C, C++, Java, JavaScript, TypeScript, Go, Swift, Scala, PHP |
| `#` | Python, Bash, Zsh, Perl |
| `--` | Lua |
| `;` | none of the supported languages; the fallback parser also accepts it, and `(* … *)` blocks |

The tree-based parser reads real comment nodes, so a directive inside a
string is never taken for one; the line-based fallback recognizes the
prefixes above because it has no tree to consult.

### How It Works

The `IgnoreDirectives` parser:

1. Prefers tree-sitter-based parsing (avoids false positives in strings)
2. Falls back to line-based parsing if no comment query available
3. Tracks both line-level and file-level ignores
4. Directives apply to the line **immediately following** the comment

```rust
use tree_hugger::IgnoreDirectives;

// Tree-sitter-based parsing (preferred, avoids false positives in strings)
let directives = IgnoreDirectives::parse_with_tree(&source, &tree, language);

// Line-based fallback parsing
let directives = IgnoreDirectives::parse(&source);

// Check if a diagnostic should be suppressed
directives.should_ignore(42, Some("unwrap-call"))  // specific rule at line 42
directives.should_ignore(42, None)                  // any rule at line 42
directives.has_directives()                         // true if any directives found
```

## Dead Code Detection

Tree Hugger detects unreachable code after terminal statements.

### Terminal Statements by Language

`is_terminal_statement` (`dead_code.rs`) matches a node's exact kind and,
for a call, the exact written text of its callee (`RUST_TERMINAL_FUNCTIONS`
and the per-language lists beside it). `dead_code_ranges` tests every node of
the tree, so a kind the pinned grammar never produces matches nothing: check
the grammar (its `node-types.json`, or parse a sample) before adding one.

| Language | Statements | Calls that never return |
|----------|------------|-------------------------|
| **Rust** | `return`, `break`, `continue` | `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `process::exit`, `std::process::exit`, `process::abort`, `std::process::abort` |
| **JS/TS** | `return`, `throw`, `break`, `continue` | — |
| **Python** | `return`, `raise`, `break`, `continue` | — |
| **Go** | `return`, `break`, `continue` | `panic`, `os.Exit` |
| **Java, C#** | `return`, `throw`, `break`, `continue` | — |
| **C/C++** | `return`, `break`, `continue` | `exit`, `abort`, `_exit`, `_Exit`, `quick_exit` |
| **PHP** | `return`, `throw`, `break`, `continue`, `exit`, `die` (any letter case) | — |
| **Lua** | `return`, `break` | `error`, `os.exit` |
| **Swift** | `return`, `throw`, `break`, `continue` | `fatalError`, `preconditionFailure`, `assertionFailure` |
| **Scala** | `return`, `throw` | — |
| **Perl** | `return`, `last`, `next`, `redo` | `die`, `exit` |
| **Bash, Zsh** | `return`, `exit`, `break`, `continue` | — |

No exit call is recognized for JS/TS, Python, Java or C#: a
`process.exit()`, `sys.exit()` or `System.exit()` call does not end a block
for this rule.

How a grammar spells these decides the reader:

- **Swift** writes `return`, `throw`, `break` and `continue` as one
  `control_transfer_statement`. **Scala** writes `return` and `throw` as
  `return_expression` and `throw_expression`.
- **Perl** and the **shells** have no statement node for `die`, `exit`,
  `return` or `last`: each is an ordinary call (`die "x"` is a
  `call_expression_with_spaced_args` around a `call_expression_with_bareword`
  whose `function_name` is `die`) or an ordinary `command` whose
  `command_name` is the builtin. `is_perl_terminal` and
  `is_shell_exit_command` count one only through `is_statement_of_block`,
  which climbs to a block through nothing but a listed wrapper
  (`redirected_statement`, `negated_command`). That keeps the conditional
  forms out: `cmd || exit 1` (a `list`), `(exit 1)` (a `subshell`),
  `open … or die …` (a `binary_expression`) and `last if …` (a
  `loop_control_statement` with a second named child).
- **PHP**'s `die` is a `function_call_expression`, or a bare `name` without
  arguments. `is_php_exit_or_die` accepts the bare form only directly under
  an `expression_statement`, because every constant is the same node kind.

`find_dead_code_after` walks up from a terminal to the statements it makes
dead and stops in two places:

- At the nearest statement container
  (`is_block_like_dead_code_container`, `file/extract/classify.rs`): blocks,
  bodies and compound statements by name, plus the kinds that hold statements
  directly without such a name — `program` (the JS/TS/PHP/shell root),
  Swift's `statements`, a shell `do_group` and `case_item`, JS
  `switch_case`, C `case_statement` and C# `switch_section`. A case is a
  block of its own, so a `return` in it ends that case, not the cases after
  it.
- At a control-flow boundary (`is_control_flow_boundary`): branches, arms,
  loops and closures, and boolean or conditional expressions. So
  `let x = ok || panic!();` does not end its statement, while
  `let y = (return);` does.

Not followed into: an exit inside an unbraced shell `if` (the branch's
commands are direct children of `if_statement`) and Lua's `do return end`
group.

Tests: `dead_code::tests` parses each kind the rule reads with its pinned
grammar, the conditional forms included; `tree_file::DEAD_CODE_CASES` pins the
lines every language reports. Add a row to both for a new form.

A call's function may be parenthesized (`(exit)(1)`; Swift `(fatalError)()`);
a sequence such as `(g, exit)(1)` is not a terminal call.

### Example

```rust
fn example() {
    panic!("fatal error");
    println!("unreachable");  // Reported as dead code
    let x = 5;                // Also dead code
}
```

### API

```rust
use tree_hugger::{is_terminal_statement, find_dead_code_after};

// Check if a node is a terminal statement
let is_terminal = is_terminal_statement(node, language, source);

// Find dead code sibling nodes after a terminal statement
let dead_nodes = find_dead_code_after(terminal_node, language);
```

## Builtin Symbol Detection

Semantic rules avoid false positives by recognizing language builtins.

### What's Considered Builtin

| Language | Examples |
|----------|----------|
| **Rust** | `Option`, `Result`, `Vec`, `String`, `println!`, `format!`, `Box`, `Rc`, `Arc` |
| **JavaScript** | `console`, `Array`, `Object`, `Promise`, `JSON`, `Math`, `Date`, `Error`, `Map`, `Set` |
| **TypeScript** | All JS builtins + `Partial`, `Required`, `Pick`, `Omit`, `Record`, `Exclude`, `Extract` |
| **Python** | `print`, `len`, `range`, `str`, `int`, `list`, `dict`, `set`, `open`, `type`, `None`, `True`, `False` |
| **Go** | `make`, `len`, `cap`, `append`, `copy`, `delete`, `panic`, `recover`, `error`, `string`, `int` |
| **Java** | `System`, `String`, `Object`, `Integer`, `Boolean`, `List`, `Map`, `Set`, `Exception` |
| **C#** | `Console`, `String`, `Object`, `List`, `Dictionary`, `Task`, `Exception`, `int`, `bool` |

### Usage

```rust
use tree_hugger::{is_builtin, ProgrammingLanguage};

// Won't report "Option" as undefined in Rust
if !is_builtin(language, &symbol_name) {
    // Report undefined-symbol
}
```

## Source Context

Diagnostics include source context for display:

```rust
pub struct SourceContext {
    pub line_text: String,        // The source line
    pub underline_column: usize,  // Where to start underline
    pub underline_length: usize,  // How long to underline
}
```

CLI output with context:

```
[lint] warning [unwrap-call]: Explicit `.unwrap()` call
  --> src/main.rs:42:15
    |
 42 |     let value = result.unwrap();
    |                        ^^^^^^
```

## Adding New Lint Rules

1. **Add pattern to lint.scm**:
   ```scheme
   ; Example: detect todo!() macro in Rust
   (macro_invocation
     macro: (identifier) @_macro
     (#eq? @_macro "todo")
   ) @diagnostic.todo-macro
   ```

2. **Register the rule** in `rule_registry.rs` with its `languages` and
   `default_severity`. The registry is the only severity table: every
   diagnostic is stamped with its rule's `default_severity` (an unregistered
   ID gets `Info`). A rule emitted by Rust code instead of a query also goes
   in `SEMANTIC_RULE_IDS` (`file/tree_file.rs`). `rule_registry_consistency`
   fails if a query capture, registry entry or message arm is missing on one
   side, and `lint_severity_registry` needs an emitting case for the rule.
   Any registry or emitted-diagnostic change also bumps `EXTRACTOR_REVISION`.

3. **Add message formatting** (optional):
   ```rust
   // In queries/mod.rs — format_rule_message()
   "todo-macro" => "Unfinished `todo!()` macro".to_string(),
   ```

4. **Test the rule**:
   ```rust
   #[test]
   fn detects_todo_macro() {
       let file = TreeFile::new(fixture_path("lint_samples.rs"))?;
       let diagnostics = file.lint_diagnostics();
       assert!(diagnostics.iter().any(|d| d.rule.as_deref() == Some("todo-macro")));
   }
   ```

## Diagnostic Metadata

Every diagnostic now carries stable metadata for policy and display:
- **Category**: `correctness`, `suspicious`, `style`, `performance`, `pedantic`,
  `restriction`, `experimental`
- **Confidence**: `high`, `medium`, `low`, `experimental`
- **Source**: `tree-sitter-query`, `semantic-analysis`, `syntax-parser`,
  `external-tool`
- **Severity**: `default_severity` and `effective_severity` (after policy)
- **Flags**: `is_enabled_by_default` and `requires_experimental_semantics`;
  `false` is written by omitting the key, so an absent key reads as `false`

## Rule Registry

Built-in rules are registered in `RuleRegistry` with metadata:
- Rule id, version, title, category, default severity, confidence
- Language support, default enablement, examples, caveats
- `requires_experimental_semantics` gates low-confidence semantic rules
- `RuleRegistry::builtin()` is the shared, process-wide registry (a `LazyLock`;
  the registry has no mutators). Use it instead of `RuleRegistry::new()` in
  per-diagnostic or per-file code.
- The CLI applies `apply_lint_policy` once per diagnostic list (native in
  `summarize_file`, external in `add_external_lint_diagnostics`); rendering does
  not re-apply it. It is idempotent, pinned by
  `lint_policy_applied_twice_equals_once`.

Default-off pattern rules are silent unless opted in with `--warn <rule>` or
`--deny <rule>` (the registry's `enabled_by_default` flag is enforced by the CLI
policy layer, `apply_lint_policy`):
- Debug artifacts: `console-log`, `print-call`, `fmt-println`.
- `restriction` category: `unwrap-call`, `expect-call` — valid, deliberate
  constructs, not anomalies. Enable per-rule or via `--deny
  category:restriction`. `--allow`/`--strict` never enable an off-by-default
  rule.

Experimental rules (`undefined-symbol`, `unused-symbol`, `undefined-module`) are
disabled by default. Enable with `TreeFile::experimental_semantics = true` or
`--experimental-semantics` in the CLI.

## Dead Code Block Scope

Dead code is detected only within the same block as the terminal statement
(`return`, `panic!`, `break`, etc.). A terminal statement inside a nested
control-flow construct (an `if` branch, a `match` arm or a closure), or used
as an operand of a boolean or conditional expression (`ok || panic!()`), does
not propagate dead-code detection to the enclosing function or method body.

## CLI Policy

Policy selectors target rules by ID or category (`category:correctness`);
`all` matches every rule:
- `--deny <rule>`: promote to error
- `--warn <rule>`: promote to warning
- `--allow <rule>`: demote to info
- `--strict`: promote all warnings to errors (does not enable experimental
  rules)
- A matching `--warn` or `--deny` selector (including `all`) is also what
  opts an off-by-default rule in (`apply_lint_policy` in `cli/src/main.rs`);
  experimental rules still need `--experimental-semantics`
- `--list-rules`: print the registry and exit (a JSON array with `--json`)
- Syntax diagnostics are always errors and always fail the exit code
- An unknown rule ID (not `has_rule`, which accepts aliases) is kept as a
  selector that matches nothing; `main::warn_unknown_rules` prints
  `warning: unknown rule '<name>'` (neutralized) once per distinct name,
  right after `Command::kind()` builds the selectors, not in
  `parse_selectors`. `RuleSelector::parse` stays non-validating. Status is
  unchanged. Tests: `cli/tests/command_feedback.rs`.

## Resolver and Adapter Architecture

### Semantic Resolvers

The `resolver` module defines interfaces for project-level semantic analysis:
- `ProjectContext`: Root path, manifests, language configs, dependency hints,
  generated-file markers, target environment
- `SemanticResolver` trait: Reports confidence and supported-scope metadata,
  returns `ResolverOutput` with diagnostics and resolved imports
- `ResolverScope`: `FileLocal`, `Module`, `Project`, `Workspace`

Resolvers are gated until corpus precision is measured. Low-confidence
resolver-backed diagnostics use `DiagnosticConfidence::Low` or `Experimental`.

### External Diagnostic Adapters

The `adapter` module defines interfaces for delegating to external tools:
- `ExternalDiagnosticAdapter` trait: `name()`, `version()`, `is_available()`,
  `supported_languages()`, `run()`
- `AdapterConfig`: Tool path, config path, extra args, environment, strict mode,
  timeout
- `AdapterResult`: Normalized diagnostics + `AdapterMetadata` (tool name,
  version, config files, exit status, elapsed time, cache status, fix
  availability)
- `AdapterError`: `ToolNotFound`, `IncompatibleVersion`, `ExecutionFailed`,
  `ParseFailed`, `UnsupportedLanguage`, `ConfigError`

Adapters preserve source tool rule IDs and report fix availability without
applying fixes.

### Oxlint Adapter

`OxlintAdapter` is the first external adapter for JavaScript/TypeScript:
- Discovers `oxlint` via explicit config -> project-local
  `node_modules/.bin/oxlint` -> `PATH`
- Parses Oxlint JSON output into normalized `Diagnostic` values with
  `DiagnosticSource::ExternalTool`
- Maps Oxlint severity and categories to Tree Hugger equivalents
- Falls back to native diagnostics when Oxlint is unavailable
- In non-strict mode, missing tools produce empty results with metadata rather
  than errors

## Corpus and Default-On Gates

The `corpus` module provides infrastructure for measuring rule precision against
real-world code:

### Corpus Harness

- **`CorpusManifest`**: Defines repositories/fixtures with metadata (SHA,
  license, paths, rules, oracles)
- **`CorpusTier`**: `Smoke` (fast PR checks), `Expanded` (scheduled CI),
  `Benchmark` (performance timing)
- **`CorpusResult`**: Analysis output with per-rule threshold reports
- **`ThresholdReport`**: Tracks diagnostic counts against rule thresholds
  (`Zero`, `Budget(n)`, `Unlimited`)

### Snapshot Stabilization

- **`redact_snapshot_text()`**: Redacts absolute paths, temp dirs, tool
  locations
- **`normalize_diagnostics()`**: Sorts and deduplicates for stable comparison
- **`compact_diagnostic_text()`**: Produces compact stable representations
- **`strip_ansi_codes()`**: Removes terminal escape sequences

High-confidence syntax rules require `Threshold::Zero` corpus false positives.
Experimental semantic rules use `Threshold::Unlimited` until resolver-backed
precision is proven.
