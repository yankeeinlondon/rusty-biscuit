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
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        syntax: enum(unexpected_token, unexpected_end, unexpected_character, bare_pipe, bare_equals, unterminated_string, invalid_number, numeric_dot_access, array_spread, trailing_comma, duplicate_object_key, callback_parameter, empty_field_pattern, unsupported_pattern, duplicate_pattern_field) -> the syntax rule the expression breaks
        expected: string -> what the grammar needed where the expression went wrong, as the parser names it
        found: string -> the token, character, literal, or name the syntax rule refused, as written
        failure: enum(not_a_token, unterminated, missing_version, unsupported_version, invalid_payload, invalid_utf8, embedded, syntax, protected_name, not_accepted, position_not_accepted, arguments, pattern_not_an_object, pattern_missing_field) -> what is wrong with a literal token, or which rule refused an inline callback
        binding: string -> the callback parameter name that may not be bound
        protected: enum(reserved_root, null_literal, host_global) -> what the callback parameter name collides with
        field: string -> the field a callback pattern names and its item lacks
        entry_type: string -> the type of the item a callback pattern cannot destructure
        value: string -> the literal token version as written
        actual_type: string -> the type of a `when` value that is not an expression string
        event: string -> the lifecycle event whose action is the call, when a lifecycle action is written as a call
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number(integer) -> the list row being rendered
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
        syntax: unexpected_end
        expected: expression
        certain: true
---

::block when="err.detail.reason == 'parse' || err.detail.reason == 'loop_expression' || err.detail.reason == 'loop_action_expression' || err.detail.reason == 'sequence_expression'"
The expression{{ err.detail.expression ? " `" + err.detail.expression + "`" : "" }} is not valid expression syntax, so it cannot be evaluated.
::end-block

::block when="err.detail.reason == 'when_expression' || (err.detail.reason == 'task_when' && err.detail.syntax)"
The `when` condition{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} is not valid expression syntax, so the action it guards can never be decided. Write the condition as a single bare expression, such as `ctx.branch == "main"`.
::end-block

::block when="err.detail.reason == 'task_when' && err.detail.actual_type"
The `when` guard at `{{ err.detail.property }}` is {{ err.detail.actual_type }}, not an expression string. Write the condition as a quoted expression, such as `when: "ctx.branch == 'main'"`.
::end-block

::block when="err.detail.reason == 'task_when' && !err.detail.syntax && !err.detail.actual_type"
The `when` guard at `{{ err.detail.property }}` is empty. Remove the key to run the task unconditionally, or write the condition it should test.
::end-block

::block when="err.detail.reason == 'action_expression'"
The value of the `{{ err.detail.action }}` action{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} holds an expression that is not valid syntax{{ err.detail.expression ? ": `" + err.detail.expression + "`" : "" }}. Correct the expression, or quote the value if it is meant as plain text.
::end-block

::block when="err.detail.reason == 'invalid_callback'"
The inline callback{{ err.detail.name ? " passed to `" + err.detail.name + "`" : "" }} cannot be used as written.
::end-block

::block when="err.detail.failure == 'protected_name'"
Its parameter `{{ err.detail.binding }}` is {{ err.detail.protected == 'reserved_root' ? "a reserved root, like `fm`, `ctx`, and `env`" : err.detail.protected == 'null_literal' ? "the spelling of the null literal" : "a global the host declares" }}, which a callback may not rebind. Rename the parameter.
::end-block

::block when="err.detail.failure == 'not_accepted'"
This function takes no inline callback. Pass it values only, or use a callback function such as `map` or `filter`.
::end-block

::block when="err.detail.failure == 'position_not_accepted'"
This argument position does not take an inline callback. Move the callback to the position the function's signature gives it.
::end-block

::block when="err.detail.failure == 'arguments'"
A callback function takes the collection first and exactly one inline callback after it. Write it as `map(items, item => item.title)`.
::end-block

::block when="err.detail.failure == 'pattern_not_an_object'"
The callback's pattern lists fields, but each item is `{{ err.detail.entry_type }}`, not an object. Bind the whole item to one name instead.
::end-block

::block when="err.detail.failure == 'pattern_missing_field'"
The callback's pattern names the field `{{ err.detail.field }}`, which {{ err.detail.entry_type ? "the item type `" + err.detail.entry_type + "` does not declare" : "an item does not have" }}. List only fields every item has, or bind the whole item to one name.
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

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.event"
The expression is a lifecycle action in the `{{ err.detail.event }}` event. An action written as text is one call, such as `info('done')`.
::end-block

::block when="err.detail.via == 'condition'"
The expression is the condition of a `when=` option.
::end-block

::block when="err.detail.syntax == 'unexpected_token'"
The parser expected {{ err.detail.expected }} here and found `{{ err.detail.found }}`. Remove or replace that token, or add what is missing before it.
::end-block

::block when="err.detail.syntax == 'unexpected_end'"
The expression ends early, where the parser expected {{ err.detail.expected }}. Complete it: an operator needs a value after it, and every opening bracket needs its closing one.
::end-block

::block when="err.detail.syntax == 'unexpected_character'"
`{{ err.detail.found }}` is not a character an expression can hold outside a quoted string. Remove it, or quote the text it belongs to.
::end-block

::block when="err.detail.syntax == 'bare_pipe'"
A single `|` is not an operator. Write `||` to fall back to another value.
::end-block

::block when="err.detail.syntax == 'bare_equals'"
A single `=` is not an operator. Write `==` to compare two values, or `=>` to begin a callback body.
::end-block

::block when="err.detail.syntax == 'unterminated_string'"
A quoted string is never closed. Add its closing quote.
::end-block

::block when="err.detail.syntax == 'invalid_number'"
`{{ err.detail.found }}` is not a number an expression accepts. Write a finite decimal number, or quote it if it is text.
::end-block

::block when="err.detail.syntax == 'numeric_dot_access'"
A list item is not read with a dot. Write `items[0]` in place of `items.0`.
::end-block

::block when="err.detail.syntax == 'array_spread'"
A spread is accepted only inside an object literal, not inside a list literal. List the items individually.
::end-block

::block when="err.detail.syntax == 'trailing_comma'"
A comma directly before a closing bracket is not accepted. Remove the last comma.
::end-block

::block when="err.detail.syntax == 'duplicate_object_key'"
The object literal writes the key `{{ err.detail.found }}` more than once. Keep one of them.
::end-block

::block when="err.detail.syntax == 'callback_parameter'"
The callback parameter `{{ err.detail.found }}` is not a single name. Name the item with one identifier, as in `item => item.title`, or list its fields in braces.
::end-block

::block when="err.detail.syntax == 'empty_field_pattern'"
The callback's field pattern names no field. List at least one field between the braces, or bind the whole item to one name.
::end-block

::block when="err.detail.syntax == 'unsupported_pattern'"
A callback's field pattern lists plain field names only, and `{{ err.detail.found }}` is not one. Aliases, rest patterns, defaults, dotted names, and trailing commas are not supported.
::end-block

::block when="err.detail.syntax == 'duplicate_pattern_field'"
The callback's field pattern names `{{ err.detail.found }}` twice. Name each field once.
::end-block

::block when="err.detail.reason == 'parse' && !err.detail.syntax"
Check for an unbalanced bracket or quote, a missing operand, or a stray pair of double braces inside the expression.
::end-block

::block when="err.detail.list"
The expression is in the template of the list key `{{ err.detail.list.key }}`{{ err.detail.list.id ? ", in the row `" + err.detail.list.id + "`" : "" }}.

::block when="err.detail.list.row"
The failing row is number {{ err.detail.list.row }}.
::end-block
::end-block

::code {{ err.location }}
