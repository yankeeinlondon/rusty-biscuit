---
title: 'Data Does Not Match Its Contract{{ err.detail.contract ? ": " + err.detail.contract : "" }}'
severity: error
detail-usage:
    certain: lifecycle
    data_location.file: report
    data_location.line: report
    data_location.column: report
    data_location.byte_offset: report
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_a_container, contract_mismatch; required) -> the failure, as a token a lifecycle handler can match
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        contract: string(required) -> the `as` contract as written
        name: string -> the function whose call was checked before it ran
        file: string -> the data file, local path or URL, as the read set names it
        format: enum(yaml, json, json5, jsonl, toml, csv, tsv, markdown, pdf, text) -> the format the file was read as
        expected_type: string -> the type the contract expects at the failing value
        actual_type: string -> what the data holds there
        violation: enum(wrong_type, malformed_text, number_not_admitted, constraint, missing_required, unexpected_element, unexpected_property, ambiguous_union, conflicting_declarations, no_option_accepts, assertion_failed, resource_limit) -> which rule of the contract the value at the data location broke
        constraint: string -> the broken constraint as the contract writes it, such as `min(0)`
        certain: boolean -> whether the failure is proven rather than inferred
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number(integer)
            column: number(integer)
            byte_offset: number(integer)
example:
    code: data/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: report.md
        line: 4
    detail:
        reason: contract_mismatch
        contract: '{ name: string, age: number }[]'
        file: data/people.yaml
        format: yaml
        expected_type: number
        actual_type: string
        violation: wrong_type
        certain: true
        data_location:
            file: data/people.yaml
            pointer: /1/age
            line: 5
            column: 8
---

::block when="err.detail.reason == 'not_a_container'"
The contract `{{ err.detail.contract }}` does not describe a container. `load_data()` returns an array, a tuple, an object, or a dictionary, so write its `as` contract as one, such as `string[]` or `{ <string>: number }`.
::end-block

::block when="err.detail.reason == 'contract_mismatch' && err.detail.expected_type"
`{{ err.detail.file }}` does not match its contract `{{ err.detail.contract }}`{{ err.detail.data_location.pointer ? " at " + err.detail.data_location.pointer : "" }}: {{ err.detail.violation == "missing_required" ? "the contract requires " + err.detail.expected_type + " there, and the data has no value. Add the value, or make it optional in the contract" : err.detail.violation == "unexpected_property" ? "the data has a property the contract does not declare. Remove it from the data, or declare it in the contract" : err.detail.violation == "unexpected_element" ? "the data has more elements than the contract allows. Remove the extra element, or widen the contract" : err.detail.violation == "constraint" ? "the value is " + err.detail.actual_type + ", but it fails `" + err.detail.constraint + "` of " + err.detail.expected_type + ". Change the value to satisfy the constraint, or relax the constraint in the contract" : err.detail.violation == "malformed_text" ? "the data holds text that cannot be read as " + err.detail.expected_type + ". Write a value of that type there, or change the contract" : err.detail.violation == "number_not_admitted" ? "the number there is not one " + err.detail.expected_type + " admits. Write a number that type can hold" : err.detail.violation == "ambiguous_union" || err.detail.violation == "conflicting_declarations" ? "the value matches more than one alternative of " + err.detail.expected_type + " with different results. Narrow the contract so that one alternative accepts it" : err.detail.violation == "no_option_accepts" ? "no alternative of " + err.detail.expected_type + " accepts the " + err.detail.actual_type + " there. Change the value to match one alternative, or add one to the contract" : err.detail.violation == "assertion_failed" ? "the value fails a check " + err.detail.expected_type + " declares. Change the value so the check holds" : err.detail.violation == "resource_limit" ? "the data nests deeper than a contract check follows. Flatten the data" : "the contract expects " + err.detail.expected_type + ", and the data holds " + (err.detail.actual_type == "missing" ? "no value" : err.detail.actual_type) + ". Correct the data, or the contract, so they agree" }}.
::end-block

::block when="err.detail.reason == 'contract_mismatch' && !err.detail.expected_type"
`{{ err.detail.file }}` has more values that do not match its contract `{{ err.detail.contract }}` than are listed. Correct the listed values first, then check again.
::end-block

::block when="err.detail.format"
The file was read as {{ err.detail.format }}.
::end-block

::block when="err.detail.name"
The call was checked before `{{ err.detail.name }}()` ran.
::end-block

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.expression && err.detail.via == 'frontmatter'"
The call is in `{{ err.detail.expression }}`, the value of `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'condition'"
The call is in the `when=` condition `{{ err.detail.expression }}`.
::end-block

::block when="err.detail.expression && err.detail.via == 'body'"
The call is in `{{ err.detail.expression }}`.
::end-block

::code {{ err.location }}
