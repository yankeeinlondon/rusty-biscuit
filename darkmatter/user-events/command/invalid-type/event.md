---
title: '{{ err.detail.reason == "not_markdown" ? "Not a Markdown Document" : "Invalid Command Argument Type: " + err.detail.option }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_markdown, set_not_object; required) -> which argument had the wrong type, as a token a lifecycle handler can match
        reference: string -> the file as named on the command line
        option: string -> the command-line option whose value has the wrong type
        expected_type: string -> the type the option accepts
        actual_type: string -> the type the option received
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: command/invalid-type
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: set_not_object
        option: --set
        expected_type: object
        actual_type: array
---

::block when="err.detail.reason == 'not_markdown'"
`{{ err.detail.reference }}` is not a Markdown document. Name a file that ends in `.md` or `.markdown`.
::end-block

::block when="err.detail.reason == 'set_not_object'"
`{{ err.detail.option }}` takes {{ err.detail.expected_type == "object" ? "an object" : err.detail.expected_type }}, such as `{"name": "Alice"}`, but it received {{ err.detail.actual_type == "array" ? "an array" : err.detail.actual_type == "object" ? "an object" : "a " + err.detail.actual_type }}. Pass the values as one object, or use `key=value` setters after the file.
::end-block
