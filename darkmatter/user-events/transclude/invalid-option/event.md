---
title: 'Invalid Option for Transclusion{{ err.detail.option ? ": " + err.detail.option : err.detail.file ? ": " + err.detail.file : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_line_range, unsupported_file_type, non_text_code_source, assignment_not_json5, assignment_not_object, invalid_assignment, json_option; required) -> what was wrong, as a token a lifecycle handler can match
        option: string -> the directive option involved, such as `set` or `lines`
        value: string -> the option's value as written
        file: string -> the included file that cannot be used this way
        construct: enum(prologue:, epilogue:) -> the frontmatter key that names the file, `prologue:` or `epilogue:`; absent for a body directive
        binary: boolean -> whether the file is not UTF-8 text, so `::code` cannot show it either
        parser_message: string -> the JSON5 or JSON parser's own words, quoted
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/invalid-option
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: assignment_not_object
        option: set
        value: '"draft"'
        certain: true
---

::block when="err.detail.reason == 'invalid_line_range'"
The `{{ err.detail.option }}` option does not name a valid line range. Write a range such as `3-7`, a single line such as `5`, or a list such as `1,4-6`.
::end-block

::block when="err.detail.reason == 'unsupported_file_type' && err.detail.construct"
`{{ err.detail.file }}` is not a Markdown file, so `{{ err.detail.construct }}` cannot include it. Point `{{ err.detail.construct }}` at a Markdown file (`.md` or `.markdown`){{ err.detail.binary ? "" : ", or write its text inline" }}.
::end-block

::block when="err.detail.reason == 'unsupported_file_type' && !err.detail.construct && err.detail.binary"
`{{ err.detail.file }}` is not a file type that can be transcluded as Markdown, and it is not UTF-8 text, so `::code` cannot show it either. Point the directive at a Markdown file (`.md` or `.markdown`).
::end-block

::block when="err.detail.reason == 'unsupported_file_type' && !err.detail.construct && !err.detail.binary"
`{{ err.detail.file }}` is not a file type that can be transcluded as Markdown. Include it with `::code` instead, or point the directive at a Markdown file.
::end-block

::block when="err.detail.reason == 'non_text_code_source'"
`{{ err.detail.file }}` is not UTF-8 text, so `::code` cannot show it. Point the directive at a text file.
::end-block

::block when="err.detail.reason == 'assignment_not_json5' || err.detail.reason == 'assignment_not_object' || err.detail.reason == 'invalid_assignment'"
The `{{ err.detail.option }}=` value{{ err.detail.value ? " " + err.detail.value : "" }} {{ err.detail.reason == "assignment_not_json5" ? "is not valid JSON5" : err.detail.reason == "assignment_not_object" ? "is not an object of properties" : "cannot be applied" }}. Write an object such as `set={ title: "Draft" }`, or assign one property with `set.title="Draft"`.
::end-block

::block when="err.detail.reason == 'json_option'"
An option value of the directive is not valid JSON.
::end-block

::block when="err.detail.parser_message"
The parser reported: {{ err.detail.parser_message }}
::end-block

::code {{ err.location }}
