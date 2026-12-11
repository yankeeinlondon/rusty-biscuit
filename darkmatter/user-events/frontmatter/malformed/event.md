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
        rule: enum(number_inexact, number_not_finite, number_underflow, non_string_key, nesting_depth, anchor_count, alias_expansion, circular_alias, undefined_alias, unresolved_scalar, unexpected_end, unreadable) -> which rule the YAML broke, when the reader refused it and the YAML parser reported nothing
        number: string -> the number as written
        alias: string -> the alias as written
        value: string -> the fence line as written
        key: string -> the repeated key, or the key a refused text edit could not place
        property: string -> the object holding the repeated key
        indent: number(integer) -> how many spaces the top-level keys are indented, when that is what blocked the edit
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

::block when="err.detail.reason == 'yaml_syntax' && !err.detail.rule"
The frontmatter is not valid YAML, so none of its properties could be read. The YAML parser reported: `{{ err.detail.parser_message }}`

A plain value that contains `: ` or ` #`, or starts with a character such as `@` or `*`, must be quoted.
::end-block

::block when="err.detail.rule"
{{ err.detail.reason == "yaml_syntax" ? "The frontmatter" : "The file" }} cannot be read as {{ err.detail.reason == "json5_syntax" ? "JSON or JSON5" : "YAML" }}, so none of its values could be read.

{{ err.detail.rule == "number_inexact" ? "The number `" + err.detail.number + "` cannot be held exactly. Quote it to keep it as text, or write a number that can be." : err.detail.rule == "number_not_finite" ? "The number `" + err.detail.number + "` is not finite. Quote it to keep it as text, or write a finite number." : err.detail.rule == "number_underflow" ? "The number `" + err.detail.number + "` is too small to hold and would become 0. Quote it to keep it as text, or write `0`." : err.detail.rule == "non_string_key" ? "A mapping key is not a string. Quote the key to keep it as text." : err.detail.rule == "nesting_depth" ? "It nests deeper than the reader allows. Flatten the structure." : err.detail.rule == "anchor_count" ? "It defines more anchors than the reader allows. Write some of the anchored values out in full." : err.detail.rule == "alias_expansion" ? "Its aliases expand to more data than the reader allows. Write the repeated values out in full." : err.detail.rule == "circular_alias" ? "The alias `" + err.detail.alias + "` refers to itself. Remove the alias from the value its anchor marks." : err.detail.rule == "undefined_alias" ? "The alias `" + err.detail.alias + "` names no anchor. Define the anchor before the alias, or correct the name." : err.detail.rule == "unresolved_scalar" ? "A tagged value does not have the form its tag requires. Correct the value or remove the tag." : err.detail.rule == "unexpected_end" ? "It ends before a value is complete. Finish the last value." : err.detail.reason == "json5_syntax" ? "Rewrite it as one JSON value." : "Rewrite it as one YAML mapping." }}
::end-block

::block when="err.detail.reason == 'source_yaml_syntax' && !err.detail.rule"
The file is not valid YAML, so none of its values could be read. The YAML parser reported: `{{ err.detail.parser_message }}`

A plain value that contains `: ` or ` #`, or starts with a character such as `@` or `*`, must be quoted.
::end-block

::block when="err.detail.reason == 'json5_syntax' && !err.detail.rule"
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
