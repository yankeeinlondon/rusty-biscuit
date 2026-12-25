# Expression Evaluation Rules

Detail behind the "Testing and verification" section of [SKILL.md](SKILL.md): the expression grammar gate, inserted-text rules, failure policy, undeclared properties, host bindings, warning identity, and [`load_data`](#load_data-data-files).

The expression-grammar corpus gate is
`lib/tests/prompts/dasherized_identifier_corpus.rs`, opt-in through the
`prompt-tests` feature and run by `just test-prompts all`, never by CI. It walks
root `prompts/`, `.claude/commands/`, `darkmatter/prompts/`, and
`claudine/prompts/` through the library's own extractors: `ExpressionFinder`,
`scan_darkmatter_directives`, `parse_frontmatter_shell_value_spanned`, and
`frontmatter_expression_values`, which finds Expression-typed properties of
any name under each document's passively resolved effective schema, the
classification DMLS uses. Claudine's `when`/`while`/`until` keys stay as a
separate check because Claudine's schema types them as `string` but
evaluates them as lifecycle conditions. The gate requires every extracted
expression to parse. Run it after any lexer or parser
change. A red result names a shipped prompt, and that prompt usually already
fails to compose. Check with `md compose` before blaming the grammar.

Identifiers may contain `-`: `read_variable` joins a `-` only mid-identifier
and only when the next character continues an identifier, so `spec-name` is
one name while `a - b`, `a -b`, `4-2`, and `foo--bar` stay subtraction. The
rule lives in the lexer, never in `is_identifier_char`. Any cursor-side scan
(DMLS completion partials) must call `expression::identifier_prefix_start`
rather than add `-` to a character class, which would merge `foo--bar`.

A `{{ … }}` that cannot be parsed or evaluated fails full-document
composition regardless of `fail_fast`.

**Design-time call check** (`expression/call_check.rs`). One classifier gives
every call argument one of five `ArgumentCategory` values, and composition
and DMLS both read it.
- Composition (`compose/call_precheck.rs`) rejects a document whose surface
  holds a category 5 call before anything evaluates, dead branches included.
  The error is `ExpressionError::CallCheck`; find it with
  `MarkdownError::rejected_call()`.
- **Shared diagnostics** (`expression/diagnostics.rs`): the library owns the
  codes (`INCOMPATIBLE_CALL_CODE`, `UNCERTAIN_CALL_CODE`, plus
  `ALWAYS_FALSE_CALL_CODE`, `INCOMPLETE_ANALYSIS_CODE`), the severity ladder
  (`call_severity`: 5 error, 3 warning, 2/4 warning only when strict), and
  the record (`CallCheck::diagnostics(strict)` / `expression_call_diagnostics`
  → `ExpressionDiagnostic` with expected/actual types; `.locate`/`.at` →
  located `Diagnostic` with one-based line/column). DMLS only ranges records
  (types in LSP `data`); composition is never strict, so the precheck turns
  each category 3, always-false, and incomplete finding into a
  `ComposeWarning` whose `diagnostic` (`Option<Box<_>>`: inline it overflowed
  the 16-level `as_markdown` nesting test's stack) is the located record, and
  `MarkdownError::call_diagnostic()` is a rejection's record. Never build a
  call code, severity, or message outside this module. Parity tests:
  `lib/tests/l1/shared_diagnostics.rs`, DMLS
  `expression_call_diagnostics::shared_fields`.
- **Object spread** (`{ ...base, k: v }`) is checked through the same
  record. A provably non-object, non-null operand is a `CallCheck` named
  `SPREAD_CHECK_NAME` (`...`) with `CallProblem::InvalidSpreadOperand`,
  spanning the operand (`INVALID_SPREAD_OPERAND_CODE`). `check_expression_calls`
  walks every node (`visit_nodes`); `visit_call_nodes` is a filter over that
  walk. So any consumer that iterates checks must tolerate a `...` check that
  has no arguments. Typing folds entries in order
  (`scope::Shape::object_of_entries`, using `projection::spread_fields`); an
  open result gets `<string>: unknown`, which `serialize_property_atom` does
  not print. The runtime failure is `ExpressionError::InvalidSpreadOperand`
  (fatal). Its `SpreadSite` is placed by `evaluate`/`evaluate_observed` as a
  node ordinal in `member_check::expr_nodes`. `report_diagnostics` maps the
  ordinal back through `spread_operand_span` (that is, `spanned_nodes`) to
  narrow an interpolation record to the operand. Reuse that ordinal mirror
  for any other node-level runtime location; never compare an AST by value.
- `CallCheck::always_false` marks a call whose authored literal argument
  is not a well-formed file reference, at a parameter registered with
  `RegistrationBuilder::false_for_malformed_reference` (`file_exists` only;
  `FunctionBinding::false_for_malformed_reference`). Composition's precheck
  turns each into a `expression/arguments/invalid-value` warning
  (`ALWAYS_FALSE_CALL_CODE`, the one definition DMLS also uses); never key it
  on a function name.
- File-reference syntax is `biscuit_file::FileReference::new` alone (the
  passive validator); Darkmatter's `is_well_formed_reference` only adds the
  `file://` adapter (`normalize_path_arg`, which strips the prefix and never
  collapses separators). `is_file_type` (pure, true-implies `file`) and
  `file_exists` (true-implies `file` too; malformed text is `false` before
  any lookup) both use it;
  never add a second reference grammar.
- Build the site over `DeclaredTypes::for_schema(Some(&effective))` (every
  layer: document, triggers, the merged JSON's `RawDeclarations`, layered
  definitions) without static frontmatter: a set value is runtime data.
  `for_schema` holds the schema, not its projection: `RawDeclarations` (about
  a quarter of a release `md compose` when it was eager) is built on the
  first declaration read (`Work::RawDeclarationProjection`,
  `tests/l1/raw_declaration_projection.rs`); keep new readers lazy too.
  `DeclaredTypes::new(simplified)` is the document layer alone (tests,
  callers with no `EffectiveSchema`). Host globals are typed by the host
  catalog (`with_global_catalog`; `EventRegistry::register_global_catalog`
  carries it for `lifecycle_declared_types`).
- Argument types come from `call_check::expression_type`: a call is the union
  of its candidate overloads' `declared_returns`; `x || y` is `x` minus null
  joined with `y` under `x`'s false side; `c ? a : b` joins the narrowed
  branches; other operators are unknown. All joins go through
  `Shape::union` (unknown absorbs, canonical order: messages print
  `number | string`, never authored order).
- Lifecycle surfaces are call-checked at their guarded sites by
  `darkmatter::lifecycle::lifecycle_call_checks` (every surface, with its
  authored `location`; DMLS ranges every stack from it, under the document's
  host from its lifecycle artifact, else md) over
  `walk_stack_scoped`, which shares `branch_scopes`/`scope_after_action` with
  `walk_scoped`. `reject_incompatible_calls` is its first category 5 (md: CLI
  before the run; Claudine: `prepare.rs` after the launch schema). `err` is
  typed by `EventTypeCatalog::builtin(registry.host())`: `TypeScope`'s
  `event_member_shape` asks it with recorded facts only, so just a true `==`
  on `code`/`type`/`subtype`/`kind` selects a record
  (`ScopedType::equal_text`), a member proven present proves its record, and a
  site without such a guard prepares no contract
  (`Work::EventContractPreparation`). A nested or referenced container goes
  through `reject_incompatible_calls_at` with a `LifecycleCallSite` (the owner
  file and property), which locates the finding there. On success
  it returns the surfaces' located warnings (pass the loaded text,
  `Markdown::loaded_text()`), which md and Claudine report first among the
  composition's warnings; error
  `LifecycleError::LifecycleCallRejected` (`rejected_call()`; its located
  shared record is `call_diagnostic()`, which `error_diagnostics` reports),
  Claudine twin `CompositionError::LifecycleCallRejected`
  (`lifecycle_call_diagnostic()`). Where the schema refuses a call scalar
  first, `compose/schema_validation.rs::lifecycle_call_refusals` (parser
  `LifecycleError::Call`, else this check's `every_rejected_call`, one per
  refused surface; the parser stops at its first refused call, so on one
  each event is parsed alone) is the one judge, and
  `classified_call_record` its record: the compose schema stage raises the
  first as `MarkdownError::LifecycleCall { error, diagnostic }` (either
  kind; `MarkdownError::lifecycle_call_refusal()` finds it through a
  child's wrapper), and `DarkmatterSchemas::lifecycle_call_refusals(&md,
  &report)` gives `md schema validate` one `LifecycleCallRefusal` per
  refused scalar (classified record + scalar pointer; `replaces(problem)`
  drops the schema's problems on it).
- An all-literal call is classified by the real `bind_call`, which runs no
  handler.
- An `as_sent` source (`numberlike`, `boolish`) is two representations, the
  native scalar and retained text (`Family::NumberText`/`BooleanText`,
  `source_kinds` adds `Text`); never collapse it to one primitive family, or
  `min(boolish, 5)` becomes a false category 5 and `numberlike → json` a
  false category 1.
- New authored-expression surfaces must be added to both consumers.
  `dmls/tests/l1/call_check_agreement.rs` pins their agreement on one corpus.
- Projection limits are intended, not gaps to patch locally: a root-union
  arm that does not declare a property makes it `unknown`; a raw `$ref`,
  open objects, pattern keys, and dynamic keys are `unknown`; `replace`
  insertions, `::shell` `{{ }}` with body interpolation off, and unparsable
  expressions are not prechecked.
- `SiteScope` boxes its `EffectiveSchema`: stage-dispatch frames are
  re-entered per nested-composition level, and a debug-build
  `self_composition_reaches_the_depth_limit` overflows a 2 MiB test thread
  if they grow.
  User docs: `darkmatter/docs/inline/call-check.md`.

**Undeclared member check** (`expression/member_check.rs`,
`interpolate/undefined-untyped` or `condition/undefined-untyped`, Warning). One passive classifier decides
every constant member selector (dotted variable segment, postfix `.name`,
string-literal bracket key; a bracket key is one key even with dots):
`expression_member_findings(expr, text, &TypeScope)` → `MemberFinding
{ member, subject, span, node_ordinal }`, and `expression_member_diagnostics`
→ `ExpressionDiagnostic`. The library owns the code
(`UNDECLARED_MEMBER_CODE`), message (`MemberFinding::message`: "Member 'x' is
not declared by the known object type of 'subject'."), severity, and span (the
member name; a bracket key's quotes included). Never build them elsewhere.
- **Verdict.** The base is typed by `call_check::expression_type` under the
  read's branch facts, plus one local rule (`base_type`): a constant index or
  member on a value with no variable path (`load_data(…)[0].nmae`) projects
  like a path. `scope/projection.rs::declares_member` walks the base's arms
  (ignoring `null`): `MemberDeclaration::Undeclared` only when every non-null
  arm is a closed object and none declares the name; open, pattern-key,
  scalar, dictionary, unknown, or unresolvable-ref arms keep it silent. A
  chain stops at its first undeclared or unknown step (no cascade). `fm`,
  `local`, reserved namespaces, host globals, and `null` bases are never
  checked; a value selected through `fm`/`local` is.
- **Absence** is the root rules unchanged (`absence::static_member_reads`):
  fallback primary, ternary condition, `| null` direct argument (so `&&`
  operands, which bind `and`'s `unknown | null`), and branch facts silence a
  read; the right-hand side of `||` and comparison operands do not.
- **Types for a site** come from `DeclaredTypes::for_site(&SiteSchema)`
  (`DarkmatterSchemas::site_schema_for`): the resolved effective schema, or,
  while a layer holds unresolved slots, the document **template**
  (`SiteSchema::Template`, `DeclaredTypes::for_template`). Slots never change
  declared properties; a constraint waiting on a slot is unknown, never the
  literals beside it. Trigger/baseline-only properties are unknown in a
  template. The call check uses the same layer.
- Consumers: DMLS checks every branch ([dmls.md](dmls.md#call-diagnostics));
  composition warns only for reached selectors
  ([compose.md](compose.md#undeclared-members-dmexpressionundeclared_member)).
  Tests: `lib/tests/l1/member_check.rs` (type, absence, form rows),
  `lib/tests/l1/compose_member_warnings.rs`, `cli/tests/l1/compose_member_warnings.rs`,
  `dmls/tests/l1/undeclared_member.rs` (editor/library agreement per surface).
  User docs: `darkmatter/docs/topics/darkmatter-expressions.md#misspelled-members`.

**Unknown `current` member check** (`expression/current_member_check.rs`,
`expression/unknown`, Error). Composition fails the read as
`ReservedRootPathUnknown` and `report_diagnostics::evaluation_code` reports it
under the same code (interpolation, `::block`/`::file` `when=` conditions);
`CollectionError::code` keeps it for a `::map`/`::filter` callback (the
iteration trail stays on the record). Which chain carries such a read is one
lookup, `expression::unknown_current_member_in` (each link through
`unknown_current_member_at`, which reads the typed carriers that hide their
cause from `source()`: interpolation, page-block and transclusion
conditions, collection callbacks, `LifecycleExprError`/`LifecycleCause`).
Claudine's `err.code` twin is `expression/unknown`, decided
by `error/render/mod.rs::unknown_current_member_in` (that lookup plus its own
`LoopExpressionCause`/`TaskGuardFailure`) for every `CompositionError`
wrapper and, for a bare evaluation error at the lifecycle envelope,
`DiagnosticSnapshot::select`. It reports a dotted `Variable` read whose
first member `context::current::unknown_current_member(path, catalog)` calls
unknown. The lazy root (`CurrentScope::resolve_current`) admits members by the
same private rule (`current_member_kind`), so the two cannot drift. The
message is the runtime error's `Display`. Placeholder selectors (`(current).x`,
`current['x']`) are not `Variable` reads and are never reported. Tests:
`context/current.rs::the_static_membership_check_agrees_with_the_lazy_root`,
`current_member_check.rs` unit tests.

**Function binding** (`expression/call_binding/`). Ordinary value calls bind
through the shared coercion engine before their handler runs; handlers are
`PureFn = fn(&BoundCall) -> Result<Value, String>` and
`ContextFn = fn(&BoundCall, &ResolutionContext)`, and read only `BoundArgs`
accessors and `overload()`. Never re-check types, parse, or convert inside a
handler: the catalog signature in `registration/partials/functions.yaml` is the
whole contract, and a handler that needs the caller's original form declares
`numberlike`/`boolish`/`any` instead. A binding failure is
`ExpressionError::Call(CallBindingError)`; only `ImplementationContract` (a
handler returning a value outside its declared `returns`, checked by
`check_return` without conversion) is authoring-fatal. Null reaches a
parameter only through an explicit `| null`. `and`/`or`/`try` are lazy:
the precheck visits every argument, the runtime binds only the ones it
evaluates. Each lazy name maps explicitly to a `functions::LazyKind`
(`All`, `Any`, `Recover`) with no default arm, so a new lazy binding must add
its own kind (`functions::lazy_function` maps `try` to `Recover`, the third
lazy kind). `and`/`or` bind through `LazyCall`; `try` (`Recover`) is
`expression/mod.rs::evaluate_recovery` and, for lifecycle template operands,
`lifecycle/executor.rs::call_recovery`: it binds only the selected operand
(`bind_callback_value` at its index, then `check_lazy_return`), and only
`is_recoverable_read_failure()` selects the fallback (a template operand's
`Compose` failure propagates). `try` is not a guard (`scope/facts.rs`
returns the scope unchanged) and its `unknown | null` operands do not handle
absence (`absence.rs::is_recovery`), so undeclared-property warnings inside
it remain. Its static type (`call_check.rs::try_type`) is the union of both
operands, except that an authored `[]` adds nothing when the other operand's
type provably accepts `[]` (`alternative_accepts_in` with the scope's
definitions). Callback registrations bind the source through the same
engine; the evaluator owns item frames and body execution, with no eager
callback handler. User docs: "Function Calls: Bind, Then Compute" in
`simplified-schema/docs/topics/conversion.md`.

**Inserted text is data.** Every authored span is scanned once. Produced text
is never scanned again. This covers expression results, file reads, shell
output, `{{{ }}}` results, data overrides, decoded tokens, and values a parent
passes to a child. There is intentionally no fixed point:
`note: "fixed {{{ area }}}"` renders `{{ note }}` as `fixed {{ area }}`. A
template that relied on a rescan is rewritten at the source. Rules to keep:

- Origin travels beside values. Frontmatter uses `compose/value_origin.rs`,
  and the body uses `DataRanges`. A directive scanner reads
  `parse_utils::structural_view`.
- Frontmatter `$( … )` runs only when its *authored source* is a whole value.
- Guards judge authored syntax, never flattened text.
- `--set` (`with_set_overrides`) stays an authored template, and its failures
  name the override (`SourceRef::Supplied`). Callers pass produced values
  with `with_data_overrides` or `with_override_layers`.
- A stored `"{{!data:v1:<base64url>}}"` (`markdown::literal_token`) is a data
  string. Loaders keep it encoded, and readers call `decode_literal_tokens`.
- A malformed token is a located, authoring-fatal `MalformedLiteralToken`.
- Data is never schema-pending (`holds_pending_syntax`).
- `hash::locate_frontmatter_leaves` finds a leaf's bytes for an in-place
  write.

Details are in [compose.md](compose.md#inserted-text-is-data) and
[frontmatter.md](frontmatter.md#literal-tokens).

`interpolate_text`/`interpolate_value` take an explicit
`ExpressionFailurePolicy`. Pass `Strict` from document stages. Use `Lenient`
only for preflight discovery (see
[compose.md](compose.md#error-handling)). The error carries the authored
span (`SourceRef::OnDiskSpan`) whenever it is provable, including after an
earlier stage rewrote the body and inside block (`|`, `>`), multi-line,
tagged, anchored, or aliased frontmatter scalars. `interpolation_block` renders the file and
authored line and column for every cause, and
`interpolation/fatality_characterization.rs` is the drift guard.

A well-formed identifier that resolves to nothing is an absent document
property (`null`); a bare name never falls back to `ctx`. Compose reports it as
the advisory `interpolate/undefined-untyped` or `condition/undefined-untyped` (once per root per document)
unless the author handled its absence (`x || d`, `x ? …`, `is_null(x)`) or the
root is declared by the final state, a caller input, or the effective schema.
Read
[compose.md](compose.md#undeclared-properties-dmexpressionundeclared_property)
before changing a runtime evaluation surface: new surfaces must observe
through the shared `AbsenceScope`, not a new walk. DMLS reports the same
`interpolate/undefined-untyped` or `condition/undefined-untyped` at `WARNING` through the static twin,
`expression::static_variable_reads`, classified by `BindingView::baseline()`,
and an unknown function as the `ERROR` `expression/unknown` through
`expression::validate_expression` (see
[dmls.md](dmls.md#undeclared-properties-and-unknown-functions)).
Frontmatter interpolation leaves a `{{ … }}` inside a `::map`/`::filter`
region body of a string value as written when it reads that region's (or
an enclosing one's) item binding (`frontmatter_interpolation.rs::
collection_item_scopes`/`reads_item_binding`, passed to
`interpolate_value_traced` as its `SpanSelection`): an inline `prompt:` is
expanded only as a body, so the read is the collection's, never an
undeclared property (`unknown_identifier_warning.rs::a_frontmatter_collection_body_reading_its_item_is_left_for_the_collection`).

**Static read inventory for hosts.** `expression::static_access_reads(&Expr)`
lists every variable read (all branches, operands, call arguments, index
expressions; source order) as a `StaticAccessRead`: the authored `variable`
plus the `AccessStep`s applied to it through parentheses (`Member`, string
`Key`, or `Index` with its `access` node); `static_path()` is the dotted
prefix up to the first `Index`. A host that rejects or collects names
(Claudine's retired `_loop_*`/sequence names, loop control variables,
target-identity roots) filters these reads; it never walks `Expr` itself.
Claudine's `type_scope_ownership_guard.rs` fails on an unreviewed
`Expr::Variable(`/`SpannedExprKind::Variable(` match in `claudine/lib/src`.

**Type scope** (`expression/scope/`). `TypeScope` is the one source of
static presence and type at a site: `DeclaredTypes` (built once per owner
from `EffectiveSchema.simplified`, static frontmatter, and host roots or a
`BindingView`) refined by guards. `TypeScope::assume(&Expr, Polarity)` is the
only fact producer. It handles `!`, parentheses, `and`/`or`/`&&`/`||`
(`&&` lowers to an `and(...)` `FunctionCall`; `||` is the `LogicalOr` node,
treated as `or(...)` when used as a truth test; both matched through the
registry), ternaries,
`==`/`!=` by strict typed equality (`Shape::equal_to`/`differs_from`, and
`finite_values` for subject-to-subject), and each predicate's
`NarrowingFact` (`call_binding/registration.rs`: `FactKind::{TrueIff,
TrueImplies, FalseImplies}` × `FactType::{NonNull, Type(text)}`), read
through `functions::inspect_registration`. The fact is declared in the
function's signature by `narrows(param: T; kind)` / `narrows(param; kind)`
(`file_exists` and `is_file_type` are `true-implies` `file`; `is_empty` is
presence-only `false-implies`) and compiled at registration, so a built-in, a
test function, and a host function narrow alike. Declaration validity is
schema-owned (`simplified-schema/lib/src/simplified/narrowing.rs`: `clause_problem`,
`declaration_problem`, `overload_arms_problem`, plus the pure family
predicates `scope/shape.rs` imports); the grammar, catalog loading, and
`compile_declared_fact` all apply it, and registration only lowers. Never add
a fact rule in registration or scope alone. `scope/facts.rs::assume` applies
a fact only when `call_check::call_is_rejected` is false (the passive call
check typed in the current scope; unknown/uncertain/nullable arguments do not
reject), so a binding failure or wrong arity proves neither side; `and`/`or`
bind any value, so their arity check is their acceptance. There is no Rust-side
`narrows` setter on `RegistrationBuilder`; never key a fact on a name. Host functions (`expression::host`): `HostFunctions::builder(HostFunctionCatalog)`
validates names, catalog parity, eagerness, and facts at `build`. A
signature refuses `string(no-coerce)` (`translate.rs::text`, `InvalidConstraint`);
a text-only parameter is `reject_sources(param, &[ValueKind::Number])` on the
registration, carried to the editor as the facts' `source_exclusions`;
`expression::is_callable_name` requires the lexer token the parser uses for
call names, with its text matching exactly. Expression catalog keys, builder
names and aliases, and facts aliases all use it. The installed loader keeps
the key or JSON element as the refusal site.
`install_host_functions` (process-wide) or `HostFunctions::enter` (thread
guard, DMLS) make a set visible; lookup order is test hooks → entered →
installed → built-ins in `functions/mod.rs`. The editor rebuilds registrations from the catalog; `<stem>.facts.json`
(`facts_artifact` / `analysis_only`) is derived, and the reader compares its
`facts` with the catalog-compiled fact (absence included; `format_version`
stays 1), so a mismatch makes that function incomplete; a function it cannot
trust is *incomplete* (dispatchable, no registration) and
`incomplete_host_calls` reports it. Catalog descriptors own their data
(`Box<str>`, boxed slices, an owned `FunctionType`); `load_catalog` leaks
nothing. `&'static` views come only from the static owners
(`expression_function_descriptors()`, `effect_function_descriptors()`,
lifecycle signatures); `descriptors_for`, `HostFunctionCatalog::function_names`,
and `Described` borrow from `&self`. `Described::example()` returns an
`Example<'_>` view (an expression descriptor derives it from its first inline
call); there is no descriptor `example` field. A `HostFunctionCatalog`
shares its data through an `Arc`, freed with the last catalog clone,
`HostFunctions`, or `HostFunctionScope`; only `install_host_functions` keeps
one for the process. There is no process-wide catalog cache:
`config::registration::load_functions` loads each `kind: expression-schema`
member once per verified revision (`HostFunctionCatalog::load`, then
`HostFunctions::analysis_only_at` over its derived `.facts.json` companion),
and the profile owners (`MdRequest::registered_hosts`, DMLS
`HostRegistrations`) keep the result. Bad facts give `Ok` with incomplete
functions; only a load failure or built-in collision is `Err`; the
registration loader refuses a set with any incomplete function. Docs: `darkmatter/docs/topics/host-functions.md`. A `Ref` arm is classified by its definition body's top level through
`DeclaredTypes::definitions()` (one level, never expanded); an impossible
guard returns the incoming type. `invalidate(&WriteSet)` (`WriteSet::destination` for a
`set` path) and `TypeScope::join` keep facts from leaking past writes or
regions. There is no `Default`; an unguarded site calls
`TypeScope::unguarded`. Only `ScopedType::guard_presence` (not a
declaration) may excuse a discovery-time null, and `ScopedType::admits`
checks a live value against the refinement. `template::project_hole(expr,
&TypeScope)` reads the declaration from the scope's `DeclaredTypes` and, when
a guard refined the subject, approves the narrowed type and records it as
`HoleType::refinement`. Its consumers: shell candidates, body `::block`
guards (`page_blocks::BodyGuards`, the one body-region helper; DMLS reuses
it), transclusion targets (`directive_targets::classify_target_nullability`
and `analyze_directive_targets`' `narrowed_paths` read the scope), and
`AbsenceScope`'s branch facts. `expression::branch_scope(expr, span, site)`
gives the scope at one node inside an expression (ternary/`&&`/`||` sides,
same routing as `walk_static`); DMLS hover uses it. Never add another guard walker.
`lib/tests/l1/type_scope_ownership_guard.rs` (and the DMLS twin) fails on an
unlisted `TypeScope::unguarded` site, a stale allowlist entry, or a retired
classifier; the site × guard-case matrix is `lib/tests/l1/scope_site_conformance.rs`
over `lib/tests/common/type_scope_cases.rs`. Equality follows the evaluator:
both use `expression/equality.rs::values_equal` (same runtime type and value,
exact numeric value across `i64`/`u64`/`f64`, recursive containers, a missing
key differs from a `null` entry). A missing operand is `null`, which equals
only `null`, so `x != null` proves presence and `x != ''` does not. Never
compare `Value`s with `==` or through rendered text for an expression
`==`/`!=`; ordering (`<`, `>=`, …) still coerces to numbers. User docs:
[What a Guard Proves](../../../darkmatter/docs/topics/darkmatter-expressions.md#what-a-guard-proves).

Numbers enter Darkmatter only through `simplified_schema::numeric` (`admit_number_spelling`
for loader/lexer text, `admit_number_text` for the one lenient text parser,
`admit_json_number`/`admit_f64` for values without a spelling). A whole number
must be exact in every spelling, decimals round, underflow and non-finite are
errors. Expression literals, frontmatter YAML, raw schemas, and SimplifiedSchema
metadata are admitted at load; operators compute in `f64` with no integer
casts, and a non-finite result (overflow, `/ 0`, `% 0`) is an error. Store an
admitted number with `numeric::json_number` and render it with
`numeric::format_number`; never `as i64`. User docs:
[Numbers](../../../darkmatter/docs/topics/numbers.md).

Hosts add globals (Claudine's `err`, `timing`, `group`) through the binding
model in `expression/binding.rs`, never through a lookup override. A root
resolves as reserved namespace → registered global (available, possibly
`null`, or unavailable with a namespaced reason) → nearest local binding
(inside a `::map`/`::filter` scope or callback) → document property. Declare
globals in an immutable `BindingView`, pair them with runtime entries through
`EvaluationSession::associate` (rejects reserved names, omissions, and
contradictions before any provider runs), check authored text passively with
`prepare_value` + `validate_prepared` (every branch, no provider), and evaluate
with `evaluate_prepared` or `SubtreeCompose::with_binding_view`. A whole
composition takes globals through `ComposeOptions::with_host_globals`
(`HostGlobals::associate`): the frontmatter seed state and the body's
`ResolvingLookup` consult them after the reserved roots, a transcluded child
inherits them, a bare read of one is exempt from the deferred-key (DM1a) check,
and an unavailable read is a fatal transclusion failure
(`MarkdownError::unavailable_binding`). Claudine declares `loop` and the retired
`_loop_*` names this way. An entry is `Eager`, `Lazy` (whole root on first
read, cached per session), `Members { member, whole }` (a dotted
`root.name.rest` asks `member(name)` and selects `rest`; a bare or bracketed
read runs the cached `whole`; `member` must agree with `whole`), or
`Unavailable`; every match on `RuntimeBinding` (`read_global`, `kind`,
`identity`, `check_agreement`, `subtree::undeclared_view`) handles all four.
There is no
strict mode and no root-membership hook. See
[Host Bindings](../../../darkmatter/docs/topics/darkmatter-expressions.md#host-bindings).

Each issue is reported once. A coded `ComposeWarning` family declares its
identity in its constructor (`from_schema_advisory`,
`unknown_context_variable`, `expression_failure`). `add_warning` and
`merge` collapse warnings whose `(source, code, subject)` match, and never
compare messages. Schema advisories key on the referenced path. Root and
expression subjects are per source document:
`run_compose_pipeline_node` calls `attribute_to_document` before a child
report merges upward. Push new warnings through `add_warning`/`add_warnings`,
not `report.warnings.push`. Membership is O(1) through a private
`WarningIndex` cache: it indexes direct pushes lazily and rebuilds when the
vector shrinks, but an element replaced in place is not seen.
`interpolate_text` scans once, so a failed span
is reported once. A new coded family, such as
`interpolate/undefined-untyped` or `condition/undefined-untyped`, adds a `WarningSubject` constructor
rather than a message-based check.

`expression::PreparedInterpolation::new(text)` scans and parses every `{{ }}`
occurrence once, retaining each as a `PreparedPlaceholder` (range, trimmed
text, spanned syntax or located `PreparationError`, cached `expr()`); never key
it by text. `view(range)` translates coordinates to a sub-range (a `set`
wrapper's inner command from `authored_shell_command`). Parsed counterparts
share the text functions' analysis bodies: `validate_interpolation`,
`parse_authored_prepared`, `CommandTemplate::project_types_prepared`,
`project_hole_expr`, `DeferredShellRoots::late_roots_of_expr`,
`lifecycle::shell_template::placeholder_guard_expr`. It holds syntax only;
a host keeps it on the stack for one analysis and never stores it.

## Callbacks and the `local` namespace

`parse_callback` / `parse_callback_spanned` parse `pattern => body` and
`pattern -> body`; a pattern is an identifier or a nonempty shallow
`{ a, b }` field list (no alias, rest, or default). Callbacks are not values:
the ordinary `parse` rejects an arrow. Quoted callback text is decoded once with
a decoded-to-authored offset map so errors and DMLS ranges point at authored
bytes. Locals resolve before document lookup, shadow even at null, and never
fall through for a missing member; `local.x` and bare `x` are the same subject,
`fm.x` stays the document. A pattern name may not collide with a reserved
root, `null`, or a registered global, and a host may not register `local`.
Expression-level `map()`/`filter()` ship through the authoritative catalog.
They accept an array, tuple, object, or null plus one inline callback; both
return arrays, and objects visit insertion-ordered `{key, value}` entries.
`map` keeps body results (including null); `filter` retains original entries
using ordinary truthiness. Missing/null/empty sources produce `[]` without
executing the body, but passive checking still visits it. Quoted callback text
is for directive syntax, not expression function arguments. Whole-value
frontmatter interpolation preserves typed arrays before schema coercion;
callback-produced text remains data. Ordinary shadowing earns no advisory.

## Inline callback argument infrastructure

`Expr::CallbackCall` / `SpannedExprKind::CallbackCall` hold `CallArgument` /
`SpannedCallArgument` (`Value` or `Callback`); ordinary value-only calls keep
`FunctionCall`. Both arrows use the existing shared pattern parser. Callbacks
are never value expressions. `SpannedCallback` keeps `pattern_span`, `arrow`,
and body spans. `ParseError::diagnostic_code()` identifies callback syntax errors.

`call_check::callback_scope` enters an `ItemFrame` projected from the iterable;
`branch_scope` applies it before typing nested bodies. Free-read inventories
exclude bound bare and `local.*` reads, retaining explicit `fm.*` captures.
The registry’s callback evaluation mode permits direct function parameters and
rejects stored/nested callable values and function returns. Catalog descriptors’
`accepts_value_arguments()` excludes callback-taking functions from lifecycle verbs.
`evaluate_callback_function` executes registered callbacks serially after binding
the iterable with `bind_callback_value`; callbacks never become JSON placeholders.
`ScopedLookup` retains locals and forwards the request authority. Evaluation passes
one `IterationBudget` through recursion; `EvaluationSession` shares it across calls,
and pipeline-installed resolution contexts use the request counter (discovery
counters charge nothing). Expression arrays charge visits, never rendered bytes.
`ExpressionError::Callback` retains each original index/key and typed source;
`without_callbacks` exposes the underlying cause without discarding the wrappers.
DMLS cursor scopes use `branch_scope`, including projected callback locals;
completion prioritizes locals only in the body, hover names the callback owner,
and semantic tokens project patterns and either arrow through scalar mappings.

Passive callback frames retain declaration locations through
`ItemFrame::enter_spanned`, `TypedLocal::with_span`, and
`LexicalTypes::span_of_name`. These are expression-relative byte ranges and
survive dropping the parsed callback; a shadowing binding without a span does
not borrow an outer binding’s location.

## Function registration facts and the captured clock

Every `FunctionBinding` (`functions/mod.rs`) carries a `SlotClass`
(`Pure`, `InputReading`, `Captured`, `Volatile`, `Rejected`) and, for an
input reader, a `ReadFact { kind: Content | Probe | Listing, remote }`
(`.reads(..)`, `.reads_or_fetches(..)`, `.slot(..)`). `pure(..)` is `Pure`,
`lazy`/`callback` `Pure` (their operands decide), a `context(..)` handler must
declare one or the registry refuses to build; `the_call_table_covers_every_input_reading_function`
and `every_binding_declares_its_slot_class` guard the table. `read_fact`/`slot_class`
resolve a name as dispatch does (case folded, alias, a test or host function
shadows the built-in and is `Pure`). `compose/remote.rs::fetches_url` (URL
pre-fetch discovery, `calls_read_side_function`) derives from `ReadFact::remote`;
there is no hand-kept list.

The date functions are `FunctionBinding::clock(..)` handlers
(`ClockFn(&BoundCall, &ClockReading)`): they read the request's one
`context::capture::ClockReading` (`CapturedObservations::clock()`, seeded from
the capture that formatted `ctx.now`; a `DocumentSeed::clock` keeps it across
later group captures), never `Local::now`; offsets convert with the captured
fixed offset. Without a resolution context a call reads the clock once.
`has_command`/`has_binary` search the captured environment's `PATH`
(`which::which_in`). `no_handler_source_reads_the_live_clock_or_process_state`
greps the handler sources.

## `load_data` (data files)

`load_data(file: file | null, as?: type-definition(container) | null, options?:
{format, delimiter, header} | null)` reads YAML, JSON, JSONL/NDJSON, CSV, TSV,
TOML, or JSON5. The bound root is normalized first (`load.rs::bind_source`:
arrays/objects kept, `null` → `[]`, any other scalar → a one-element array,
`LoadedData::wrapped`), then converted to `as` when one is given; an omitted
and a `null` `as` are the same call (empty contract key in the bind memo) and
return the value unconverted, so CSV cells stay text until the destination
schema converts them. A partial value is never returned. `options` is a closed inline object in the
catalog (`registration/partials/functions.yaml`): `format` is an `enum` of the
seven names plus the aliases `yml`/`ndjson` (normalized to `yaml`/`jsonl` in
`options.rs::format_from_name`, so they share memo entries and messages name
the canonical format); `delimiter` is one ASCII byte other than `"`, CR, LF
(`delimiter_byte`); TSV accepts only a tab, and a tab on CSV stays CSV;
`delimiter`/`header` (even `header: true`) on a non-tabular format is
`data/invalid-option`. Unknown keys, wrong value types, and bad format
names are the binder's `expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` at argument 2.
A computed options value's `invalid_options` is located at the whole call
(execution keeps no per-argument position); a literal one is always caught
passively first, at argument 2. Catalog examples read
`catalog/example_data/` (`EXAMPLE_DATA_FILES`), which now includes an
extensionless `fixture-export` (fenced as `text` on the generated page). User docs:
`darkmatter/docs/topics/loading-data.md` (behavior) and
`docs/cli/data-contracts.md` (`detail.data_location`, `read_set`, the `data/*`
codes). Code: `compose/expression/data/` (`load.rs` is the function;
`contract.rs`, `parse.rs`, `locate.rs`, `runtime.rs`, `error.rs`). The
command-scoped memo and read set are in [requests.md](requests.md#data-runtime-and-read-set).

- **One loader for every surface.** Composition, schema slots, and DMLS
  property observations all run the same `load.rs` handler over one
  `DataRuntime` memo (requests.md); there is no editor-only parser or
  shape pass. Editor mode is only `ResolutionContext::editor`
  (`expression/editor_reads.rs`, set by `SlotSession::observe_properties`):
  local candidates are gated before each probe, URLs come from a fresh
  transport-cache entry only, bytes are charged before parsing, and a
  refusal is `ExpressionError::ObservationPending`, which no `try`/`||`
  recovers. Keep new loader behavior on the shared path so compose and the
  editor cannot disagree. Behavior:
  [With or without `as`](../../../darkmatter/docs/topics/loading-data.md#with-or-without-as),
  [Typing data with the destination schema](../../../darkmatter/docs/topics/loading-data.md#typing-data-with-the-destination-schema).
- **Uncontracted means unconverted, not unchecked.** With no `as` the call
  still parses strictly, binds options, normalizes the root, normalizes header
  keys, and records reads; only contract preparation and conversion are
  skipped (no `PreparedContract`, empty bind-memo contract key). Conversion is left
  to frontmatter validation (`compose/schema_validation.rs`), so never convert in the
  loader "to help" an uncontracted call. Header-name failures (camelCase
  collision, empty key) and an explicit list of the wrong width are
  `DataError::Malformed` and stay `try`-recoverable
  (`load_data_uncontracted::malformed_names_are_recovered_like_other_malformed_data`);
  an invalid `header` list is `invalid_options` and is not.
- **Recoverable read failures** (`error.rs::ExpressionError::is_recoverable_read_failure`):
  the one classifier the `try(expr, fallback)` special form uses. True only for a
  `FileReference` (or `Data(DataError::FileReference)`) miss that is
  `NotFound`/`FoundElsewhere` with no cause or an `Io` cause,
  `DataError::Malformed`, `DataError::ContractMismatch`, and `RemoteRead`
  with `RemoteReadKind::Transport`. Everything else is false, including
  `unsupported_format`, `invalid_options`, `ContractImport`, `NestedData`,
  `SlotReadRefused`, tree escapes and missing anchors (also labeled
  `NotFound`), and `Provider`. The match is exhaustive (no `_` arm), so a new
  variant must be classified on purpose, and it defaults to `false` unless it
  is a typed missing-file or transport failure of the data source; it is
  independent of `is_authoring_fatal`. `Callback { source }` delegates to its
  cause. Every other wrapper that turns a failure into data (`try_frontmatter`'s
  `{ ok: false }`) first propagates `ExpressionError::withholds_result()`
  (`Unavailable`, `ObservationPending`, `SlotReadRefused`: no result yet), so a
  dry run's approval or created-file deferral is never settled as a failed
  read; a new recovery site uses that one rule
  (`lib/tests/l1/recovery_wrappers.rs`). Never recover by function name or message, and never by matching the
  generic `Other` variant (always `false`): give a recoverable failure its own
  typed variant. Callers: `expression/mod.rs::evaluate_recovery` (every
  composition surface) and `lifecycle/executor.rs::call_recovery` (lifecycle
  operands, `md` and Claudine); pinned by the variant table
  `every_variant_is_classified_and_callbacks_delegate` in `error.rs` and
  `data/provenance_tests.rs`. Behavior:
  [Recovering from read failures](../../../darkmatter/docs/topics/darkmatter-expressions.md#recovering-from-read-failures).
- **Call order** (`load.rs`): a `null` file returns `null` before anything
  else (options included); read the options (`options.rs::DataOptions`,
  aliases `yml`/`ndjson` normalized there); prepare the contract; resolve the
  file, run the slot gate, record it in the read set; then the request
  checks in `load.rs::plan_read`, the one helper both a present and a missing
  source use: pick the effective
  format (`options.format`, else `load.rs::data_format_of` on the extension,
  a URL's path included, shared with the call check); `check_applicability`
  (`delimiter`/`header` only on CSV/TSV, TSV tab only); pick the CSV/TSV row
  mode and, for `header: false`, `require_positional_rows`. A local miss runs
  `plan_read` first (`check_absent_request`) against every resolution
  candidate's extension (a `%` search: the authored text's) and reports the
  first refusal unless some candidate accepts, so an invalid request is never
  a miss `try` absorbs; it reads, probes, and canonicalizes nothing extra.
  Then fetch a URL
  through `fetch_remote_text` (host policy before any memo layer); then the
  raw, parse, and bind memo layers. Observe the read once per call after the
  parse layer (the raw entry's hash, `None` on a read or parse failure).
- **Options passively** (`call_check.rs::load_data_problem`): in execution
  order — a literal bad `delimiter`, the contract, applicability to the
  *provable* format (a literal `format`, else a literal file's extension
  when no computed member can set `format`), the row rules. An object
  literal mixing literal and computed members is
  `ArgumentType::PartialObject` (classified as `Typed`), so its literal
  members are still judged. `data/invalid-option` is ranged at argument
  2; options the binder refuses get no data problem, and when it refuses the
  file or `as`, only a step-2 contract problem may replace its error. An
  unknown (computed) `as` skips the contract and row steps only: the
  delimiter and applicability checks never depend on it, so never return
  early on one unknown argument. Every message comes
  from `options::invalid_options_message`, so passive and execution text
  match. Only `tuple([…])[]` gives list rows: nested arrays (`string[][]`)
  are not in the grammar.
- **Contract** (`contract.rs::prepare_contract`): `as` is a quoted string
  parsed by `parse_property_definition`; a document-local name (`Name`,
  `Name@this`) at any depth is `data/not-allowed`, while imported
  types may recurse internally. The definition is wrapped in a synthetic
  one-property `SchemaRoot`, expanded with `expand_named_types` against the
  document's schema roots, and translated with
  `shape_from_property_def_with_definitions`. The bare shape is bound (no
  optional-null wrapper), so `string[]` rejects `null`. A malformed schema or
  unknown exported type is `DataError::ContractSchema { written, source }`
  (projected as `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/not-allowed`, `expression/unknown`); a missing import stays in
  the file-reference family, naming the import.
- **Container checking is the library's.** Passively and at execution the
  verdict comes from simplified-schema: `narrowing::container_admission`
  on the text (named imports `Provisional`), then `denotes_container` on the
  resolved definition. A computed scalar `as` reaches `data/invalid-type`
  (`detail.reason: not_a_container`) through `FunctionBinding::refining_binding_errors`
  (`load.rs::refine_binding_error`), not the binder's type error. Every `as`
  carrier goes through `contract.rs::written_contract` (a string as written;
  a list or mapping, from frontmatter or an expression literal, as its
  canonical text) and `parse_type_definition_value`, so `"[string, number]"`,
  `t: [string, number]`, and `["string", "number"]` are all the union
  `string | number` and fail with `not_a_container`. A computed `as` the
  checker types as string literals (a callback over a literal list) is judged
  passively per literal (`call_check.rs::load_data_problem`).
- **CSV/TSV rows** (`contract.rs::classify_rows`, `RowMode::{Object, List}`):
  every non-null arm and array/tuple element must agree; object/dictionary
  elements read rows by header, list/tuple elements by position (header row
  skipped); anything else, or a tuple with no elements, is
  `data/ambiguous`. `header` is `options.rs::HeaderMode`
  (`FirstRecord` default, `None` for `false`, `Names(Arc<[String]>)` for a
  list, validated by `options::header_names`: non-empty, no empty or repeated
  name, never trimmed); the bind memo keys on it, names included. Without a
  contract the mode picks the rows (`load.rs::select_row_mode`); with one,
  `contract::require_header_rows` (shared with the passive check) refuses
  object rows for `None` (`HeaderlessObjectRows`) and list rows for `Names`
  (`NamedListRows`). Header-record keys are `functions::strings::to_camel_case`
  of each name (`load.rs::header_keys`: an empty key or a collision is
  `data/malformed` naming the original headers, even with no data rows);
  explicit names must equal the first record's width
  (`load.rs::tabular_source`). `TabularSource::keys` carries each column's
  key, and `locate.rs::table_offset` finds a cell by it. Rows are built per
  contract and mode at bind time from the memoized table.
- **Numbers and formats** (`parse.rs`): JSON/JSONL through
  `numeric::admit_json_text_numbers`, JSON5 through `admit_json5_text_numbers`
  and `reject_non_finite_json5`, TOML by walking `Toml::value()` with
  `admit_integer`/`admit_f64` (biscuit-file's lenient `Toml::as_json_value` is
  untouched), YAML through `simplified_schema::yaml_documents::load_yaml_document`
  with custom tags rejected on this path only. An inadmissible number is
  `data/malformed`, located where the parser proves it. One UTF-8 BOM is
  stripped before parsing and locating.
- **Codes** (`data/error.rs`, `DATA_DIAGNOSTIC_CODES`, all errors and
  authoring-fatal, never in the warning-only `COMPOSE_DIAGNOSTIC_CODES`):
  `data/invalid-option`, `row_shape_conflict`, `this_import_rejected`,
  `unsupported_format`, `malformed`, `contract_mismatch`, `invalid_options`
  (never has a `data_location`: it is decided before any read). File failures stay
  `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/not-allowed`, `expression/unknown` with the file-reference fields (a failed
  allowed-host fetch is `ExpressionError::RemoteRead`: `unreachable`/`io`). A literal
  file plus literal contract is checked passively (`CallCheck::data_problem`).
- **Mismatch records** come only from
  `ConversionError::located_failures()` (null arms dropped, one reachable arm
  descended, ambiguous or same-kind unions one record, JSON Pointer paths).
  Projection (`report_diagnostics.rs`) caps them at `CONTRACT_RECORD_CAP` (20)
  plus one overflow record at the call site with no `data_location`. Order:
  level by level by source offset (YAML by authored index), then unlocated
  values, then missing members, engine order breaking ties.
- **Locating is biscuit-file's** (`data/locate.rs` only asks): `locate_json`,
  `locate_jsonl`, `locate_toml`, `locate_json5`, `json5_parse_error_offset`,
  raw `DelimitedField::offset` for CSV/TSV, then `source_position` for the
  1-based line and character column. YAML uses simplified-schema's
  `PositionMap::byte_range`, never its top-level fallback: an alias and
  everything below it is placed at its `*name` token, a flow collection
  spanning lines is located, and only a layout the map cannot prove (an
  anchored key `&k a: 1`) reports pointers only. `<<` is a literal key; an
  unexpected `<<` record's message adds `report_diagnostics::MERGE_KEY_HINT`
  (YAML only). A missing
  value keeps its own pointer but is positioned at its parent. Pointer-only
  is for contract mismatches alone: a YAML refusal made after parsing (second
  document, non-string key, tag) is located by
  `simplified-schema/lib/src/yaml_documents/marks.rs`, an event-mark pass that follows aliases.
- **Typed literal returns** (`call_check.rs::expression_type`): a literal
  `as` types the call as its bare shape (named references `unknown`, explicit
  null arms kept, `| null` added when `file` may be null, `null` for a literal
  `null` file), which flows into `map`/`filter` callback locals. An
  uncontracted call is provisional (`call_check.rs::uncontracted_type`): an
  open object (`<string>: unknown`, which proves no member absent) or
  `unknown[]`, narrowed for a provable CSV/TSV read to open-object rows or
  `unknown[][]` for `header: false`.
- **Destination provenance** (`expression/trace.rs`): a whole-value
  frontmatter `{{ … }}` is evaluated under `trace::traced`
  (`interpolation/rewrite.rs::interpolate_value_traced`); `evaluate_expr`
  clears the origin after every node except a parenthesized expression, a
  ternary (its last child is the selected arm), and a `load_data` call, whose
  handler records a `LoadOrigin` (identity, format, text, table, wrap flag).
  `frontmatter_interpolation.rs` stores it per top-level key as
  `value_origin::ExpressionOrigin` on `FrontmatterProvenance`; both schema
  passes (`schema_validation::run_with_registry`, `validate_typed_shell_values`)
  turn it into `MarkdownError::SchemaValidationFailed::expression_origins`
  (`ExpressionMetadata`), and `report_diagnostics::ExpressionProjector` (used
  by the records and the status block alike) places each problem at the
  expression with the data file's `detail.data_location`. DMLS gets the same
  projection through the public `report_diagnostics::data_locations`, so the
  CLI and the editor name one position. Never match provenance by value
  equality. Behavior and the forwarding table:
  [Where a destination failure points](../../../darkmatter/docs/topics/loading-data.md#where-a-destination-failure-points). The
  **Undeclared member check** above applies to these shapes as to any typed
  value: `h.nmae` against `{ name: string }[]` elements warns; a named
  reference (`unknown`) or a computed `as` stays silent.
- Tests: `lib/tests/l1/load_data_{execution,diagnostics,passive,runtime,uncontracted,destination}.rs`,
  `cli/tests/l1/load_data.rs`; biscuit-file's opt-in readers in its
  `l1-delimited` target.
