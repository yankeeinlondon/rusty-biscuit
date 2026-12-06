---
title: 'Style File Is Not a Mapping{{ err.detail.reference ? ": " + err.detail.reference : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(root_not_a_mapping, offset_not_a_mapping, offset_missing; required) -> the failure, as a token a lifecycle handler can match
        reference: string -> the `--style` argument as written
        name: string -> the offset into the file the argument selects
        actual_type: string -> the type of the selected value
        property: string -> the style value judged, `style` for the whole file
        via: enum(file) -> where the style was written
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: style/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: themes.yaml
    detail:
        reason: offset_not_a_mapping
        reference: themes.yaml#print
        name: print
        actual_type: array
        certain: true
---

::block when="err.detail.reason == 'root_not_a_mapping'"
A style file holds a mapping of style keys, but this {{ err.detail.via == 'file' ? "--style file" : "file" }}{{ err.detail.property && err.detail.property != 'style' ? " (at " + err.detail.property + ")" : "" }} holds {{ err.detail.actual_type ? "a " + err.detail.actual_type : "something else" }}. Write the file as a mapping such as `page: { margin-left: 4 }`.
::end-block

::block when="err.detail.reason == 'offset_not_a_mapping'"
`{{ err.detail.reference }}` selects `{{ err.detail.name }}` in its style file, which holds {{ err.detail.actual_type ? "a " + err.detail.actual_type : "something else" }}, not a mapping of style keys. Select a mapping, or correct the offset after `#`.
::end-block

::block when="err.detail.reason == 'offset_missing'"
`{{ err.detail.reference }}` selects `{{ err.detail.name }}`, but its style file has no such key. Correct the offset after `#`, or add the key to the file.
::end-block

::code {{ err.location }}
