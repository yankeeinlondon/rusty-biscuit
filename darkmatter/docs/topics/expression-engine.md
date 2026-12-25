---
kind: canonical-doc
---
# Darkmatter's Expression Engine

## Introduction

An incredibly important part of Darkmatter's functionality is it's inclusion of an **Expression Engine** which allows for a rich set of _safe functions_ and _comparison operators_ to be used to produce rich logical expressions as well as mutate variables to the author's intended shape.

This expression engine also allows _callers_ of the library to use this expression engine -- and as we'll see at the end of this document -- to _extend_ the expressions which are provided.

Let's start with a few simple examples of how you might leverage the expression engine:

### 

## Advanced Features

### Type Aware Parsing

One important attribute of Darkmatter's expression engine is that it is _type aware_ and can not only know what type a variable was when it was first defined but also has the ability to understand when a union type has been "narrowed" because a guard such as `::block when="is_string(x)"` encloses the place it is read. See [What a Guard Proves](./darkmatter-expressions.md#what-a-guard-proves).

Equality takes part in that narrowing. `==` and `!=` are strict: they compare evaluated values by runtime type and value, and a missing value is `null`, which equals only `null`. So `::block when="x != null"` proves `x` is present inside the block, `::block when="x == 'debug'"` narrows `x` to that string, and `::block when="x != ''"` proves nothing about presence, because a missing `x` is `null` and `null != ''` holds. The analysis reads the guard without running it, using the same comparison the evaluator uses. See [Equality and Inequality](./darkmatter-expressions.md#equality-and-inequality).

### Parsed-once Interpolation

A host that checks one piece of authored text several ways can scan and parse its `{{ … }}` occurrences once with `PreparedInterpolation` and read the retained syntax (including located failures) through views, rather than parsing per check. The collection holds syntax only; evaluation always reads current values. The text APIs remain and share the same analysis bodies.

### Callbacks and Local Scopes

Use `map(people, p => p.name)` to produce an array of names, or
`filter(people, p -> p.active)` to retain active people. Both functions take an
inline callback as their second argument. The [`::map`](../inline/map.md) and
[`::filter`](../inline/filter.md) directives use the same callback grammar and
lexical bindings. See [Inline collection callbacks](./darkmatter-expressions.md#inline-collection-callbacks)
for syntax, null handling, budgets, and errors.
The parameter, or a shallow `{ a, b } =>` pattern, becomes an immutable binding
in the reserved `local` namespace, visible by bare name or as `local.item`. A
local shadows a frontmatter property of the same name even when it is null;
`fm.item` still reads the document. Guards narrow the types of a local in the
same way they narrow document values.

Every callback of one directive names the same original item, so a fact one
selection predicate proves holds in the later callbacks and the body whatever
spelling they use: `filter="p => is_array(p.members)"` proves that a
destructured `{members}` binding is an array, and
`filter="{members} => is_array(members)"` proves `p.members`. A map body binds
the mapped result, which is a new binding typed by its mapping expression:
`"{members} => {members}"` keeps the proven type, while a result field that
only shares an input field's name, as in `"{members, other} => {members: other}"`,
does not.


### Callback execution and passive analysis

Ordinary calls bind evaluated value arguments before computing a result.
Three functions are **lazy** instead: the evaluator, not an eager handler,
decides which arguments to evaluate. `and` and `or` short-circuit, stopping at
the first operand that decides the answer. `try(expr, fallback)` evaluates
`expr`, and evaluates `fallback` only when `expr` failed with a recoverable
read failure (see
[Recovering from read failures](./darkmatter-expressions.md#recovering-from-read-failures)).
Only the selected argument is evaluated and bound against the signature, so
`try(load_data(f, "string[]"), [])` never builds the `[]` when the file loads.
A call path that holds only argument values, not their expressions, cannot
run a lazy function: it rejects the call as a contract violation
(`ExpressionError::ContractViolation`) saying the function is called only by
the evaluator. That error is fatal on every surface and `try` never recovers
it. A host function cannot be registered as lazy, and the name `try` is
reserved. `map` and `filter` instead bind the iterable once and evaluate the
callback serially for each item; a value-only call of either, such as
`map(items, 1)` with no inline callback, is rejected the same way. A callback is an argument,
never a stored or returned value. Neither callback function is a lifecycle verb;
use it inside an expression operand or condition.

The shared spanned parser represents these calls with `CallArgument::Value` or
`CallArgument::Callback`; value-only calls retain their ordinary AST shape.
`parse_callback` and `parse_callback_spanned` also serve directive callbacks.
`LexicalScope` retains immutable runtime frames, while `ItemFrame` and
`branch_scope` provide their passive type projection. Registered callback
signatures drive both call checking and execution; there is no second editor
checker. A schema-declared array, tuple, or object supplies item types; map
projects its body result and filter preserves the retained item type.

Validation and DMLS inspect every callback body, including bodies with empty or
null sources, without invoking it or resolving file contents. Guards on an
outer document property do not narrow a shadowing callback local. `fm.name`
continues to denote that document property. Evaluation inherits the request's
context, permissions, and shared iteration counter; failures keep each original
index/key and the underlying typed cause.

## Extending Expressions with Host Catalogs

Darkmatter declares its built-in expressions in `darkmatter/registration/partials/functions.yaml` (`kind: expression-schema`) and its signature-backed lifecycle actions in `darkmatter/registration/partials/mutations.yaml` (`kind: mutation-schema`). A host that embeds Darkmatter can declare its own expression functions in a `kind: expression-schema` catalog, bind their eager Rust handlers with `HostFunctions::builder`, generate the catalog's deterministic `.facts.json` companion (`functions.facts_artifact()`), and publish both through a format 3 [host registration](./host-registration.md).

The scope boundary is strict:

- **Declaration.** Simplified Schema validates the catalog envelope and type syntax. `md schema validate`, DMLS, and host registration share Darkmatter's callable checks for categories, overload agreement, local helpers, and reserved built-in expression names. Host registration also checks names and aliases across the catalogs in the bundle. Neither catalog kind allows `when`. Lifecycle event availability stays in the host's [lifecycle artifact](./lifecycle/host-artifact.md).
- **Selected-document analysis**: Only documents matched by the registered host's triggers see its functions in DMLS and `md compose` passive checks. Unselected documents and other hosts see none of them.
- **Host-only evaluation**: `md compose` never runs host handlers; a call that reaches evaluation fails with `host function <name>() requires the host runtime`. Only the host's own Rust process executes the bound handler. Hosts cannot register `mutation-schema` catalogs (`host-defined actions are not supported`).

See [Host Expression Functions](./host-functions.md) for the full catalog format, Rust binding example, and facts companion rules.
