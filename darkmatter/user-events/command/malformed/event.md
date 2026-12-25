---
title: '{{ err.detail.reason == "duplicate_key" ? "Duplicate Key in Setter: " + err.detail.key : "Malformed Command Argument: " + err.detail.option }}'
severity: error
detail-usage:
    certain: lifecycle
    via: lifecycle
    file: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(duplicate_key, set_malformed; required) -> which argument could not be read, as a token a lifecycle handler can match
        key: string -> the key written twice in the setter's value
        property: string -> the property the setter writes
        value: string -> the setter as written
        via: enum(with, setter, directive_set, lifecycle_set, lifecycle_action, parent, state, default, data, caller, schema-default, frontmatter, body, condition, composition, environment, config) -> how the value was supplied
        file: string -> the document the setter applies to
        option: string -> the command-line option whose value could not be read
        parser_message: string -> the JSON5 parser's own message, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: command/malformed
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: duplicate_key
        key: width
        property: style
        value: 'style={ width: 4, width: 6 }'
        via: setter
        certain: true
---

::block when="err.detail.reason == 'duplicate_key'"
The setter `{{ err.detail.value }}` writes the key `{{ err.detail.key }}` twice in the value it gives `{{ err.detail.property }}`. Keep one of them.
::end-block

::block when="err.detail.reason == 'set_malformed'"
The value of `{{ err.detail.option }}` is not valid JSON or JSON5. The parser reported: `{{ err.detail.parser_message }}`. Correct the value and check its shell quoting.
::end-block
