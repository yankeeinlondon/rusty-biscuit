---
title: 'Collection Pattern Does Not Fit Its Items'
severity: error
detail-usage:
    certain: lifecycle
    reason: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(pattern_mismatch; required) -> what is wrong with the collection, as a token a lifecycle handler can match
        failure: enum(not_an_object, missing_field; required) -> whether the value is no object, or lacks one field the pattern names
        role: enum(callback, filter, sort, when, while, until, item, body; required) -> the expression whose pattern failed, or `body` for the pattern a mapped result must satisfy
        field: string -> the field the pattern names and the value lacks
        entry_type: string -> the item's declared type, or the kind of value reached
        certain: boolean -> whether the problem is proven rather than predicted by the editor
example:
    code: collection/invalid-type
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 6
    detail:
        reason: pattern_mismatch
        failure: missing_field
        role: callback
        field: title
        entry_type: string
        certain: true
---

{{ err.detail.role == 'body' ? "The pattern that binds each mapped result" : err.detail.role == 'item' ? "A pattern that binds each item" : "The pattern of the `" + err.detail.role + "` expression" }} lists fields the value cannot supply.

::block when="err.detail.failure == 'not_an_object'"
The value is {{ err.detail.entry_type ? "`" + err.detail.entry_type + "`" : "not an object" }}, and a field pattern needs an object. Bind the whole value to one name, or make the callback return an object.
::end-block

::block when="err.detail.failure == 'missing_field'"
It names the field `{{ err.detail.field }}`, which {{ err.detail.entry_type ? "the type `" + err.detail.entry_type + "` does not declare" : "the value does not have" }}. List only fields every item has, or bind the whole value to one name.
::end-block

::code {{ err.location }}
