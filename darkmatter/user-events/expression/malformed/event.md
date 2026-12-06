---
title: 'Malformed Expression{{ err.detail.property ? ": " + err.detail.property : err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(parse, malformed_literal_token, invalid_callback, slot_syntax, invalid_expression, when_expression, action_expression, task_when, loop_expression, loop_action_expression, sequence_expression, call_rejected; required) -> which check refused the expression, as a token a lifecycle handler can match
        expression: string -> the expression as authored
        property: string -> the authored path that holds the expression
        name: string -> the function or template field the refusal concerns
        action: string -> the lifecycle action whose value holds the expression
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        parser_message: string -> the expression parser's own wording, quoted
        description: string -> the callback rule's own wording, quoted
        failure: enum(not_a_token, unterminated, missing_version, unsupported_version, invalid_payload, invalid_utf8, embedded) -> what is wrong with a literal token
        value: string -> the literal token version as written
        actual_type: string -> the type of a `when` value that is not an expression string
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number -> the list row being rendered
            id: string -> that row's identifier
example:
    code: expression/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: parse
        expression: 'title +'
        parser_message: expected an expression after `+` at position 7
        certain: true
---

::block when="err.detail.reason == 'parse' || err.detail.reason == 'loop_expression' || err.detail.reason == 'loop_action_expression' || err.detail.reason == 'sequence_expression'"
The expression{{ err.detail.expression ? " `" + err.detail.expression + "`" : "" }} is not valid expression syntax, so it cannot be evaluated. Check for an unbalanced bracket or quote, a missing operand, or a stray pair of double braces inside the expression.
::end-block

::block when="err.detail.reason == 'when_expression' || (err.detail.reason == 'task_when' && err.detail.parser_message)"
The `when` condition{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} is not valid expression syntax, so the action it guards can never be decided. Write the condition as a single bare expression, such as `ctx.branch == "main"`.
::end-block

::block when="err.detail.reason == 'task_when' && err.detail.actual_type"
The `when` guard at `{{ err.detail.property }}` is {{ err.detail.actual_type }}, not an expression string. Write the condition as a quoted expression, such as `when: "ctx.branch == 'main'"`.
::end-block

::block when="err.detail.reason == 'task_when' && !err.detail.parser_message && !err.detail.actual_type"
The `when` guard at `{{ err.detail.property }}` is empty. Remove the key to run the task unconditionally, or write the condition it should test.
::end-block

::block when="err.detail.reason == 'action_expression'"
The value of the `{{ err.detail.action }}` action{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} holds an expression that is not valid syntax{{ err.detail.expression ? ": `" + err.detail.expression + "`" : "" }}. Correct the expression, or quote the value if it is meant as plain text.
::end-block

::block when="err.detail.reason == 'invalid_callback'"
The inline callback{{ err.detail.name ? " passed to `" + err.detail.name + "`" : "" }} cannot be used here. A callback is written `(item) => expression` in an argument position that accepts one, and its parameters cannot reuse a reserved name such as `ctx`, `fm`, or a declared global.
::end-block

::block when="err.detail.reason == 'malformed_literal_token'"
A `!data:` literal token in the frontmatter is malformed{{ err.detail.failure == 'not_a_token' ? ": the text does not start with the literal token prefix" : err.detail.failure == 'unterminated' ? ": it has no closing braces" : err.detail.failure == 'missing_version' ? ": it names no version" : err.detail.failure == 'unsupported_version' ? ": its version `" + err.detail.value + "` is not one this build reads" : err.detail.failure == 'invalid_payload' ? ": its payload is not URL-safe base64 without padding" : err.detail.failure == 'invalid_utf8' ? ": its payload does not decode to UTF-8 text" : err.detail.failure == 'embedded' ? ": a token must be a whole frontmatter string value, not part of one" : "" }}. Literal tokens are written by Darkmatter itself; restore the value from the tool that wrote it rather than editing the token by hand.
::end-block

::block when="err.detail.reason == 'slot_syntax'"
The schema slot expression{{ err.detail.expression ? " `" + err.detail.expression + "`" : "" }} is not valid expression syntax, so the schema that holds it cannot be prepared. Correct the slot in the schema file.
::end-block

::block when="err.detail.reason == 'invalid_expression'"
The template expression{{ err.detail.property ? " in `" + err.detail.property + "`" : "" }} is not valid expression syntax. Correct it so the event message can be prepared.
::end-block

::block when="err.detail.reason == 'call_rejected'"
The expression{{ err.detail.expression ? " `" + err.detail.expression + "`" : "" }}{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} contains a call that cannot run as written. Correct the call's arguments.
::end-block

::block when="err.detail.via == 'condition'"
The expression is the condition of a `when=` option.
::end-block

::block when="err.detail.parser_message"
The expression parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.description"
The callback check reported: {{ err.detail.description }}
::end-block

::block when="err.detail.list"
The expression is in the template of the list key `{{ err.detail.list.key }}`{{ err.detail.list.id ? ", in the row `" + err.detail.list.id + "`" : "" }}.

::block when="err.detail.list.row"
The failing row is number {{ err.detail.list.row }}.
::end-block
::end-block

::code {{ err.location }}
