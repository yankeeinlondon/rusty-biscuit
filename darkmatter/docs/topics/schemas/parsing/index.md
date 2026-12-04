# Expression Parsing

Darkmatter has one expression language and one implementation of it. Every
surface listed in
[Availability across every surface](../darkmatter-expressions.md#availability-across-every-surface)
reaches the same code, so a change to the grammar changes every surface at once.

This section documents *how* an expression becomes an AST. For what the
resulting AST **means** — truthiness, operator semantics, the function catalog,
namespaces — see [Darkmatter Expressions](../darkmatter-expressions.md).

## The three stages

```text
document text
    │
    │   Stage 1 — SCANNING          ExpressionFinder
    │   locate {{ … }} regions in text; skip fenced code;
    │   recognize {{{ … }}} interpolation literals
    ▼
expression text  ("count > 0 ? 'yes' : 'no'")
    │
    │   Stage 2 — LEXING            Lexer / lex_spanned
    │   characters → byte-spanned tokens
    ▼
token stream     [Variable("count"), CompOp(>), NumberLiteral(0), …, Eof]
    │
    │   Stage 3 — GRAMMAR           Parser (recursive descent)
    │   tokens → SpannedExpr, erased to Expr for evaluation
    ▼
AST              → evaluation
```

| Stage | Document | Source |
| --- | --- | --- |
| 1. Scanning | [scanning.md](./scanning.md) | Darkmatter [`expression/lexer.rs`](../../../../lib/src/markdown/compose/expression/lexer.rs) (`ExpressionFinder`) over simplified-schema [`expression/scan.rs`](../../../../../simplified-schema/lib/src/expression/scan.rs) |
| 2. Lexing | [lexing.md](./lexing.md) | simplified-schema [`expression/lexer.rs`](../../../../../simplified-schema/lib/src/expression/lexer.rs) (`Lexer`) |
| 3. Grammar | [grammar.md](./grammar.md) | simplified-schema [`expression/parser.rs`](../../../../../simplified-schema/lib/src/expression/parser.rs) |

## Not every surface runs every stage

Stage 1 exists only because some surfaces **embed** expressions inside ordinary
text and something has to find them. Surfaces where the expression *is* the
whole string skip straight to Stage 2.

| Surface | Stage 1 | Starts at |
| --- | --- | --- |
| Body interpolation | yes | markdown-aware scan of the body |
| Frontmatter interpolation | yes | plain scan of each string value |
| `when="…"` conditions | no | the attribute value |
| `$()` ternary condition and branches | no | the token in executed position |
| Public condition API, Claudine loop/hook conditions | no | the caller's string |

## One grammar

Every surface in the table above parses with the same grammar through `parse`
(or `parse_spanned`, which keeps source spans), so an expression means the same
thing wherever it is written. In particular, `a || b` returns the operand that
decided the result — `a` when it is truthy, otherwise `b` — in `{{ … }}` and in
a condition alike, while `&&` returns a boolean. See
[grammar.md](./grammar.md#lowering).

## Failure handling

An expression that cannot be parsed or evaluated is an **authoring error** and
must fail composition, on every surface. A document is not more useful for
having a broken placeholder silently survive into its output; it is less useful,
because the mistake now ships.

| Surface | Parse error | Evaluation error |
| --- | --- | --- |
| Frontmatter interpolation, whole-value and mixed-text | fatal `MarkdownError`; exit 1 | fatal `MarkdownError`; exit 1 |
| `when="…"` conditions | fatal `ConditionError`; exit 1 | fatal `ConditionError`; exit 1 |
| `$()` ternary conditions and branches | fatal; exit 1 | fatal; exit 1 |
| Body interpolation | fatal `MarkdownError`; exit 1 | fatal `MarkdownError`; exit 1 |

The error names the source file, the authored line and column, and the
expression, and no partially composed document is written. `ComposeOptions::with_fail_fast(false)`
does not relax this; it governs recoverable non-expression stages only. Subtree
compose (`compose_subtree`, `SubtreeCompose`) follows the same rule. The public
condition API (`evaluate_condition`) returns its failures as
`Result` errors and leaves their disposition to the caller.

A well-formed identifier that resolves to nothing is **not** a failure: it is an
absent document property, which evaluates to `null` and renders empty. Unless
something declares the name or the author handled its absence, composition adds
the advisory `interpolate/undefined-untyped` or `condition/undefined-untyped`. See
[Interpolation § Missing Variables](../../inline/interpolation.md#missing-variables).

The language server also carries static checks over the same AST, so an author
sees the problem while editing rather than at compose time. Those checks
complement the runtime contract; they do not substitute for it. See
[grammar.md](./grammar.md#what-the-language-server-sees). Diagnostic codes are
shared across surfaces under the
[`dm.*` registry rules](../../../dmls/docs/diagnostics.md#dm-registry-rules).

## Where a span points

Stage 2 and Stage 3 spans are byte offsets **into the expression text**, not
into the document — Stage 1 is what knows the document offset. A consumer that
needs document coordinates adds the interpolation region's inner start to the
expression-relative span. Spans exclude the whitespace between tokens.

## See Also

- [Darkmatter Expressions](../darkmatter-expressions.md) — semantics, operators, functions
- [Interpolation](../../inline/interpolation.md) — the authoring surface and `{{{ … }}}` literals
- [Frontmatter Interpolation](../../inline/fm-interpolation.md) — pass ordering and dependency resolution
