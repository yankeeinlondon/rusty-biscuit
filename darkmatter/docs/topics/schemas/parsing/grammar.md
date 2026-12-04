# Stage 3 — Grammar

The parser is a hand-written recursive descent over the token stream, one
function per precedence level. It produces a `SpannedExpr`; the span-erased
`Expr` the evaluator consumes is derived from it by `SpannedExpr::erase`, so
there is one grammar and the two AST forms can never disagree.

Implemented in the `simplified-schema` library's
[`expression/parser.rs`](../../../../../simplified-schema/lib/src/expression/parser.rs) (`simplified_schema::expression`);
the AST lives in
[`expression/ast.rs`](../../../../../simplified-schema/lib/src/expression/ast.rs). Darkmatter re-exports both under
`darkmatter::markdown::compose::expression`.

## The ladder

Each rule delegates to the next-tighter one, so the call order *is* the
precedence table. Loosest at the top:

```text
expression      := ternary

ternary         := logical_or ( "?" ternary ":" ternary )?
logical_or      := logical_and ( "||" logical_and )*
logical_and     := comparison ( "&&" comparison )*
comparison      := additive ( comp_op additive )?
additive        := multiplicative ( ( "+" | "-" ) multiplicative )*
multiplicative  := unary ( ( "*" | "/" | "%" ) unary )*
unary           := "!" unary | "-" unary | postfix
postfix         := primary ( "[" expression "]" | "." IDENT )*
primary         := STRING | NUMBER | BOOL
                 | IDENT | IDENT "(" ( expression ( "," expression )* )? ")"
                 | "(" expression ")"
                 | array_literal | object_literal
```

Binary operators are **left-associative** (`a - b - c` is `(a - b) - c`); the
ternary is **right-associative**, and its branches recurse into `ternary`, so
`a ? b : c ? d : e` is `a ? b : (c ? d : e)` and nested ternaries need no
parentheses.

### Comparison does not chain

`comparison` takes an **optional single** operator, not a repetition. `a < b < c`
is therefore a parse error — "Expected end of expression, found '<'" — rather
than a silently wrong `(a < b) < c`. Use `a < b && b < c`.

`&&` binds **tighter** than `||`, because `logical_and` sits below
`logical_or`: `a || b && c` is `a || (b && c)`.

There is one grammar for every surface. `parse` and `parse_spanned` are its
entry points, whether the string is a `{{ … }}` body, a `when="…"` condition,
or a Claudine lifecycle `when:`.

## Lowering

Infix `||` builds the `LogicalOr` node (fields `left`/`right`); `&&` lowers to
`and(…)`. The two differ in what they return:

| Operator | AST | Result |
| --- | --- | --- |
| `a \|\| b` | `LogicalOr { left: a, right: b }` | the deciding operand: `a` when truthy, otherwise `b` |
| `a && b` | `FunctionCall { name: "and", args: [a, b] }` | a boolean |

There is no `SpannedExprKind::And`. Anything that walks the AST — the
evaluator, DMLS diagnostics, context-variable collection — sees `&&` as a
two-argument `and` call. `||` stays a distinct node because its left operand is
an absence check (a missing `x` in `x || "d"` raises no undeclared-property
advisory) and because it returns an operand rather than a boolean, which an
`or(…)` call does not.

One consequence worth knowing when mapping spans: a lowered call's span starts
at its **left operand**, not at a name token, because no name token exists in the
source. Code that resolves "is the cursor on a function name" filters these out
by checking that the source text at the name span actually equals the name.

## Postfix chains

`postfix` loops over `[ … ]` and `.` suffixes after a primary.

- **Bracket access** takes a full expression as the index, so
  `items[-1]`, `config[key]`, and `items[n + 1]` all parse. The closing `]` is
  required.
- **Dot access** here only fires on a `Token::Dot`, which the lexer emits solely
  where a dot could not be folded into a variable — after `)`, `]`, or `}`. A
  plain `a.b.c` arrives as one `Variable` token and never reaches this loop. See
  [lexing.md § Dotted paths fold into one token](./lexing.md#dotted-paths-fold-into-one-token).
- A `.` followed by a number produces the dedicated error "Numeric dot access is
  not supported (use bracket indexing for arrays)".

## Literals

### Arrays

`[1, 2, three]`. Elements are full expressions. Trailing commas are a parse
error, deliberately — "trailing commas are not supported".

### Objects

`{ key: value, "quoted-key": computed, shorthand, ...base }`.

```text
object_literal  := "{" ( entry ( "," entry )* )? "}"
entry           := "..." expression | key ":" expression | IDENT
key             := IDENT | STRING
```

- A **bare** key must be a single `Variable` token containing no `.`, starting
  with an ASCII letter or `_`.
- A **quoted** key may be any string, which is the way to write a key the bare
  form cannot express.
- A **shorthand** entry `id` means `id: id`; only an identifier key has one.
- A **spread** entry `...expression` copies every field of the operand's
  value at that point in the order. Its operand is a whole expression,
  running to the next `,` or `}`. `...` anywhere else, including an array
  literal, is a parse error.
- Duplicate written keys are a parse error, even when a spread separates
  them, reported at the offending key's offset.
- Trailing commas are a parse error, after a spread as after a field.

What a spread does at evaluation time is described in
[Object literals and spread](../../../../../simplified-schema/docs/topics/expression-syntax.md#object-literals-and-spread).

### `...` in a schema type string is a different grammar

A SimplifiedSchema type string such as `"{ ...events, price: number }"` looks
like an object literal but is not an expression and is never parsed by this
grammar. There, `...name` copies the **declared members** of a named object
type into the inline object, and a YAML schema mapping can do the same with a
`$extends` directive. The type grammar's rules for it are:

```text
inline_object   := "{" ws* member_list? ws* "}" postfix?
member_list     := member ( "," ws* member )* ","?
member          := property_def | "..." operand
operand         := identifier ( "@" fileref )?
                   (no constraint list, "[]", "->" description, or "{{ }}" slot)

extends_value   := operand                       (one YAML string)
                 | "[" operand ( "," operand )* "]"
                                                 (a nonempty YAML flow or block sequence)
```

| | Expression object literal | Schema inline object |
| --- | --- | --- |
| spread operand | any expression: `...a \|\| b` | a named type: `...events`, `...events@./types.yaml` |
| copies | a runtime value's fields | a type's declared properties and pattern keys |
| trailing comma | parse error | allowed: `{ ...events, }` |
| YAML mapping form | none | `$extends: events` or `$extends: [events, audit]` |

The full rules (scope, replacement order, eligible targets, errors, and
export) are in
[Object Composition](../../../../../simplified-schema/docs/topics/language/objects-and-named-types.md#object-composition-name-and-extends).

## Function calls

A `Variable` token immediately followed by `(` becomes a `FunctionCall`. The
parser does **not** check the name against the catalog and does not check
arity — an unknown function is a parse success and an evaluation-time failure.
Name resolution is case-insensitive, but that too happens during evaluation.

## Everything must be consumed

After parsing one expression, the parser requires `Token::Eof`. Leftover tokens
produce "Expected end of expression, found 'x'". This is what catches two
expressions jammed together, a chained comparison, and most typo'd numbers.

## Spans

Every node carries a byte range into the expression text. Composite nodes span
from their leftmost token to their rightmost: a binary node covers
`left.start..right.end`, a parenthesized node covers the parentheses themselves,
a function call covers `name(` through `)`.

`ParseError` carries a `position` — the byte offset of the token where parsing
failed — plus a message. Lexer errors are converted into the same shape, so a
caller cannot tell (and does not need to) whether a failure was lexical or
grammatical.

## What the language server sees

DMLS parses with the same `parse_spanned` entry point, so the editor's AST is byte-for-byte the compose pipeline's AST. It
reports three diagnostics over that AST:

| Diagnostic code | Severity | Fires on |
| --- | --- | --- |
| `expression/malformed` | Warning | a `ParseError`, ranged from the error position to the end of the interpolation |
| `interpolate/undefined-untyped` or `condition/undefined-untyped` | Warning (advisory) | a variable whose root is an undeclared document property: no frontmatter key, schema property, or function names it, and it is not a reserved namespace (a runtime-context name such as `repo` is a document property, not `ctx.repo`) |
| `expression/unknown` | Error | a call to a function outside the closed function catalog, in any branch |

The undeclared-property check visits **every** variable in the expression, each
at its own span: a bare variable, the root of a member or index chain, a binary
operand, both ternary branches, a function argument, and a fallback's right-hand
side. It runs over body interpolations and over Expression-typed frontmatter
values alike. The walk is the library's `expression::static_variable_reads`,
the static twin of the runtime classifier, so the editor suppresses exactly what
compose suppresses — a fallback primary, a ternary condition and the branches it
guards, and a direct argument to a parameter that declares `| null`, unless
the call is itself another call's argument (`is_null(x)`, `trim(x)`, but not
`is_empty(trim(x))`; see
[interpolation](../../../inline/interpolation.md)). The one difference is
reachability: compose warns only for the branch it evaluates, while the editor
checks both. A document without frontmatter is exempt, because its names may
come from `--set` values the editor cannot see.

A subtraction chain that spells a known key — `foo--bar` when the frontmatter
has `foo--bar` — is reported once as a dash-separated key, with a quick-fix that
rewrites it to a reference the grammar can read, such as `fm['foo--bar']`.

These editor diagnostics are the earliest place an authoring mistake surfaces.
They are not the last: a malformed or unevaluatable expression also fails
composition on every surface, and an undeclared property also raises the
`interpolate/undefined-untyped` or `condition/undefined-untyped` advisory at compose time — see
[index.md § Failure handling](./index.md#failure-handling).
