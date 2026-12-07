---
title: 'Invalid Argument Value{{ err.detail.name ? ": " + err.detail.name : err.detail.action ? ": " + err.detail.action : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(contract_violation, function_error, arity, always_false, evaluation_failed, nullable_match, uncertain, unknown, incompatible, invalid_arguments, wrong_arity, invalid_args, invalid_glob, malformed_prefix, no_positive_pattern; required) -> which check refused the call, as a token a lifecycle handler can match
        name: string -> the function called
        action: string -> the lifecycle action whose arguments are invalid
        description: string -> the function's or action grammar's own wording, quoted
        reference: string -> the glob reference the function was given, as written
        parser_message: string -> the glob compiler's own message, quoted
        argument_count: number -> how many arguments the call supplied
        signatures: string[] -> each signature the function declares, as written
        arguments: "{ signature: string, parameter: string, position: number(required), expected_type: string, actual_type: string, problem: enum(source_excluded, null_not_admitted, conversion) }[] -> each argument that does not fit, in order"
        property: string -> the authored path that holds the call
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number -> the list row being rendered
            id: string -> that row's identifier
example:
    code: expression/arguments/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: contract_violation
        name: pr_list
        description: count must be at least 1
        certain: true
---

::block when="err.detail.reason == 'contract_violation'"
`{{ err.detail.name }}` was called with a value outside what it accepts, so the document is rejected. Correct the argument.
::end-block

::block when="err.detail.reason == 'function_error'"
`{{ err.detail.name }}` could not produce a value from the arguments it was given. Check the arguments against the function's description.
::end-block

::block when="err.detail.reason == 'arity'"
No signature of `{{ err.detail.name }}` takes {{ err.detail.argument_count }} argument{{ err.detail.argument_count == 1 ? "" : "s" }}. Match one of the declared signatures.
::end-block

::block when="err.detail.reason == 'always_false'"
An argument of `{{ err.detail.name }}` is not a well-formed file reference, so this call is always `false`. Correct the reference, or remove the call if the result is not needed.
::end-block

::block when="err.detail.reason == 'evaluation_failed'"
An expression in the document could not be evaluated, so its text was left as written. Correct the expression's arguments.
::end-block

::block when="err.detail.reason == 'nullable_match' || err.detail.reason == 'uncertain' || err.detail.reason == 'unknown' || err.detail.reason == 'incompatible'"
An argument of `{{ err.detail.name }}` might not bind to its parameter{{ err.detail.reason == 'nullable_match' ? ", because it may be null" : err.detail.reason == 'unknown' ? ", because its type is not known until the document runs" : "" }}. Convert the value explicitly or guard the call.
::end-block

::block when="err.detail.reason == 'invalid_arguments'"
The template calls `{{ err.detail.name }}` with arguments it does not accept. Correct the call in the template.
::end-block

::block when="err.detail.reason == 'wrong_arity' || err.detail.reason == 'invalid_args'"
The `{{ err.detail.action }}` action{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} was given {{ err.detail.reason == 'wrong_arity' ? "the wrong number of arguments" : "an argument it cannot use" }}. Correct the action's arguments.
::end-block

::block when="err.detail.reason == 'invalid_glob'"
`{{ err.detail.name }}` was given `{{ err.detail.reference }}`, which is not a valid glob pattern. Correct the pattern; the glob compiler reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'malformed_prefix'"
`{{ err.detail.name }}` was given the glob reference `{{ err.detail.reference }}`, whose prefix is malformed. Correct the part of the pattern before its first wildcard.
::end-block

::block when="err.detail.reason == 'no_positive_pattern'"
Every pattern `{{ err.detail.name }}` was given is a `!` exclusion, so the call selects nothing. Add at least one pattern that names files to include.
::end-block

::block when="err.detail.description"
The reported rule: {{ err.detail.description }}
::end-block

::map err.detail.arguments
- argument {{ i.position }}{{ i.parameter ? " (`" + i.parameter + "`)" : "" }}{{ i.expected_type ? " expects " + i.expected_type : "" }}{{ i.actual_type ? " but is " + i.actual_type : "" }}{{ i.problem == 'source_excluded' ? "; this function does not accept that type here" : i.problem == 'null_not_admitted' ? "; the parameter does not accept null" : i.problem == 'conversion' ? "; the value does not convert" : "" }}{{ i.signature ? " (in `" + i.signature + "`)" : "" }}
::end-map

::block when="err.detail.signatures"
`{{ err.detail.name }}` declares:

::map err.detail.signatures
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.property"
The call is at `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression"
The expression is `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.via == 'condition'"
The expression is the condition of a `when=` option.
::end-block

::block when="err.detail.list"
The expression is in the template of the list key `{{ err.detail.list.key }}`{{ err.detail.list.id ? ", in the row `" + err.detail.list.id + "`" : "" }}.

::block when="err.detail.list.row"
The failing row is number {{ err.detail.list.row }}.
::end-block
::end-block

::code {{ err.location }}
