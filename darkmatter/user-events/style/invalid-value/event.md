---
title: 'Invalid Style Value{{ err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_a_mapping, structure, invalid_length, invalid_percent, invalid_color, invalid_name, invalid_rule, strict, spelling_conflict, undecodable, setter_not_style, setter_open_object, duplicate_key, invalid_number, setter_path, unsupported_format, highlight_failed, invalid_value, malformed_css_import; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the style property judged, `style.`-prefixed
        value: string -> the value as written
        expected_type: string -> the type the property accepts
        actual_type: string -> the type it was given
        first: string -> the spelling met first, as written
        second: string -> the other spelling, as written
        name: string -> the setter path segment or open object involved
        key: string -> the key a setter value repeats
        validator_message: string -> the style validator's statement of what it accepts, quoted
        parser_message: string -> the decoder's, path parser's, or highlighter's own words, quoted
        reference: string -> the `--style` argument as written, or the malformed CSS `@import` target
        file: string -> the file the argument opened
        via: enum(frontmatter, file, caller) -> where the value was written
        argument: string -> the setter argument that wrote it
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: style/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 4
    detail:
        reason: invalid_length
        property: style.page
        value: 2px
        validator_message: 'unsupported unit `px`; allowed: ch, %'
        via: frontmatter
        certain: true
---

::block when="err.detail.reason == 'not_a_mapping'"
`style` holds {{ err.detail.actual_type ? "a " + err.detail.actual_type : "a value" }}, but it must be a mapping of style keys such as `style: { page: { margin-left: 4 } }`.
::end-block

::block when="err.detail.reason == 'structure'"
`{{ err.detail.property }}` must be {{ err.detail.expected_type }}, but it is {{ err.detail.actual_type }}. Correct its value.
::end-block

::block when="err.detail.reason == 'invalid_length'"
`{{ err.detail.value }}` is not a length `{{ err.detail.property }}` accepts. Write a length in a supported unit.
::end-block

::block when="err.detail.reason == 'invalid_percent'"
`{{ err.detail.value }}` is not a percentage from 0 to 100, which `{{ err.detail.property }}` requires.
::end-block

::block when="err.detail.reason == 'invalid_color'"
`{{ err.detail.value }}` is not a color `{{ err.detail.property }}` accepts. Write a named color or a hex value.
::end-block

::block when="err.detail.reason == 'invalid_name'"
`{{ err.detail.value }}` is not a name `{{ err.detail.property }}` accepts. Choose one of its names.
::end-block

::block when="err.detail.reason == 'invalid_rule'"
A formatting rule under `{{ err.detail.property }}` is invalid. Correct the rule.
::end-block

::block when="err.detail.reason == 'strict'"
Strict style checking turned the style warnings for `{{ err.detail.property }}` into an error. Correct or remove the unknown and deprecated keys.
::end-block

::block when="err.detail.reason == 'spelling_conflict'"
`{{ err.detail.first }}` and `{{ err.detail.second }}` both set `{{ err.detail.property }}`. Keep one.
::end-block

::block when="err.detail.reason == 'undecodable'"
The merged style cannot be read as a style. Correct the values the decoder names.
::end-block

::block when="err.detail.reason == 'setter_not_style'"
A style setter's path starts with `style`, not `{{ err.detail.name }}`. Write the setter as `style.<key>=<value>`.
::end-block

::block when="err.detail.reason == 'setter_open_object'"
`{{ err.detail.name }}` takes a whole object, so a setter cannot set one of its members. Set the object at once, such as `{{ err.detail.name }}='{ … }'`.
::end-block

::block when="err.detail.reason == 'duplicate_key'"
The setter's value repeats the key `{{ err.detail.key }}`. Write each key once.
::end-block

::block when="err.detail.reason == 'invalid_number'"
The setter's value holds a number that cannot be read exactly. Write the number as a finite decimal, or quote it to keep it as text.
::end-block

::block when="err.detail.reason == 'setter_path'"
The style setter key `{{ err.detail.property }}` is not a property path. Write it as dot-separated keys, such as `style.page.margin-left`.
::end-block

::block when="err.detail.reason == 'unsupported_format'"
`{{ err.detail.reference }}` opened `{{ err.detail.file }}`, which is not a style file. A style file is JSON, JSON5, YAML (`.yaml`, `.yml`), or TOML.
::end-block

::block when="err.detail.reason == 'malformed_css_import'"
The CSS `@import` of `{{ err.detail.reference }}` is malformed. Write it as `@import url("…");` or `@import "…";`.
::end-block

::block when="err.detail.reason == 'highlight_failed'"
Syntax highlighting failed while rendering a code block. Check the code block's language and the highlighting theme.
::end-block

::block when="err.detail.reason == 'invalid_value'"
The style value at `{{ err.detail.property }}` was refused. Correct it.
::end-block

::block when="err.detail.validator_message"
The style validator reported: `{{ err.detail.validator_message }}`
::end-block

::block when="err.detail.parser_message"
{{ err.detail.reason == 'highlight_failed' ? "The highlighter" : "The parser" }} reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.argument"
The value comes from the setter `{{ err.detail.argument }}`.
::end-block

::block when="err.detail.via == 'file'"
The value is written in a `--style` file.
::end-block

::code {{ err.location }}
