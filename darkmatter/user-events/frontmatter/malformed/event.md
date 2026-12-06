---
title: 'Malformed Frontmatter{{ err.detail.key ? ": " + err.detail.key : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(yaml_syntax, source_yaml_syntax, json5_syntax, json_line_syntax, fence_mismatch, duplicate_key, merge_conflict, unsafe_text_edit, frontmatter_parse, frontmatter_assembly, sequence_state_schema, read_failed, unresolved_source; required) -> the failure, as a token a lifecycle handler can match
        parser_message: string -> the parser's own words, quoted
        value: string -> the fence line as written
        key: string -> the repeated key, or the key a refused text edit could not place
        property: string -> the object holding the repeated key
        indent: number -> how many spaces the top-level keys are indented, when that is what blocked the edit
        cause: enum(unmanaged_value_changed, unsupported_value_form, repeated_key) -> what a refused text edit could not place, alongside `key`
        os_error: string -> the operating system's own words, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: frontmatter/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: notes.md
        line: 2
    detail:
        reason: yaml_syntax
        parser_message: 'mapping values are not allowed in this context at line 2 column 10'
        certain: true
---

::block when="err.detail.reason == 'yaml_syntax'"
The frontmatter is not valid YAML, so none of its properties could be read. The YAML parser reported: `{{ err.detail.parser_message }}`

A plain value that contains `: ` or ` #`, or starts with a character such as `@` or `*`, must be quoted.
::end-block

::block when="err.detail.reason == 'source_yaml_syntax'"
The file is not valid YAML, so none of its values could be read. The YAML parser reported: `{{ err.detail.parser_message }}`

A plain value that contains `: ` or ` #`, or starts with a character such as `@` or `*`, must be quoted.
::end-block

::block when="err.detail.reason == 'json5_syntax'"
The file is not valid JSON or JSON5, so none of its values could be read. The parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'json_line_syntax'"
A record of this line-delimited JSON file does not parse. The JSON parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'fence_mismatch'"
The document opens with `{{ err.detail.value }}`, but a frontmatter fence must be exactly `---`. Change the fence lines to `---`.
::end-block

::block when="err.detail.reason == 'duplicate_key'"
The key `{{ err.detail.key }}` appears twice in {{ err.detail.property ? "the object at " + err.detail.property : "the top-level object" }}. A JSON parser would silently keep the last value, so the file is refused; keep one.
::end-block

::block when="err.detail.reason == 'merge_conflict'"
Two frontmatter sources set the same key, and this merge refuses to choose between them. Remove the key from one of them.
::end-block

::block when="err.detail.reason == 'unsafe_text_edit' && err.detail.indent"
The frontmatter's top-level keys are indented by {{ err.detail.indent }} {{ err.detail.indent == 1 ? 'space' : 'spaces' }}, so it could not be edited safely in place and nothing was written. Top-level keys must start at column 0: run `md clean --save` on the file to move them.
::end-block

::block when="err.detail.reason == 'unsafe_text_edit' && err.detail.cause == 'unmanaged_value_changed'"
The edit would also change the value of `{{ err.detail.key }}`, which it does not manage, so nothing was written. An alias there most likely resolves to an anchor the edit replaced; give that anchor a name no other key declares, or edit the frontmatter by hand.
::end-block

::block when="err.detail.reason == 'unsafe_text_edit' && err.detail.cause == 'unsupported_value_form'"
`{{ err.detail.key }}` is written in a form that cannot be rewritten in place (a YAML anchor or tag, a sequence or mapping, or a block or multi-line value), so nothing was written. Write it as a plain one-line value, or edit it by hand.
::end-block

::block when="err.detail.reason == 'unsafe_text_edit' && err.detail.cause == 'repeated_key'"
The top-level key `{{ err.detail.key }}` occurs more than once, so the edit cannot tell which to change and nothing was written. Keep one.
::end-block

::block when="err.detail.reason == 'unsafe_text_edit' && !err.detail.indent && !err.detail.cause"
The frontmatter could not be edited safely in place, so nothing was written. Simplify the frontmatter around the edited key, or edit it by hand.
::end-block

::block when="err.detail.reason == 'frontmatter_parse'"
The frontmatter could not be read, so none of its properties are available. Correct the frontmatter.
::end-block

::block when="err.detail.reason == 'frontmatter_assembly'"
A step's frontmatter could not be assembled from its values. This is a defect of the program; report it.
::end-block

::block when="err.detail.reason == 'sequence_state_schema'"
The sequence's step-state schema could not be prepared. Correct the sequence's `$schema` declaration.
::end-block

::block when="err.detail.reason == 'read_failed'"
The file could not be read. The operating system reported: `{{ err.detail.os_error }}`
::end-block

::block when="err.detail.reason == 'unresolved_source'"
The sequence source does not resolve to a file. Check the reference.
::end-block

::code {{ err.location }}
