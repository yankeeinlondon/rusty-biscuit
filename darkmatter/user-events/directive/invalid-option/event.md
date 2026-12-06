---
title: 'Invalid Directive Option{{ err.detail.option ? ": " + err.detail.option : err.detail.name ? ": " + err.detail.name : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(missing_value, invalid_value, unknown_option, invalid_sort_key, mixed_sort_keys, invalid_cleanup_service, invalid_level, invalid_glob, malformed_prefix, no_positive_pattern, invalid_depth, not_a_directory, ignore_rules, duplicate_option, invalid_context, invalid_source, missing_condition, invalid_target; required) -> the failure, as a token a lifecycle handler can match
        directive: string -> the directive whose option failed
        option: string -> the option as written
        value: string -> the option's value as written
        reference: string -> the path or glob reference the option names
        actual_type: string -> the type of the value that was refused
        expected_type: string -> the type the earlier sort keys have
        parser_message: string -> the glob compiler's or ignore-file reader's own words, quoted
        property: string -> the event template's field that holds the directive
        name: string -> the event template's option or directive involved
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: directive/invalid-option
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: index.md
        line: 3
    detail:
        reason: invalid_depth
        directive: file-links
        option: depth
        value: deep
        certain: true
---

::block when="err.detail.reason == 'missing_value'"
The `{{ err.detail.option }}` option of `{{ err.detail.directive }}` has no value. Write `{{ err.detail.option }}=true` or `{{ err.detail.option }}=false`.
::end-block

::block when="err.detail.reason == 'invalid_value'"
`{{ err.detail.value }}` is not a value the `{{ err.detail.option }}` option accepts. Write `true` or `false`.
::end-block

::block when="err.detail.reason == 'unknown_option' && !err.detail.property"
`{{ err.detail.option }}` is not an option of `{{ err.detail.directive }}`. Correct its spelling, or remove it.
::end-block

::block when="err.detail.reason == 'invalid_sort_key'"
A `sort` key here is {{ err.detail.actual_type }}, and a key must be a number or a string. Sort by a field every item holds as a number or a string.
::end-block

::block when="err.detail.reason == 'mixed_sort_keys'"
A `sort` key here is a {{ err.detail.actual_type }}, but the earlier keys are {{ err.detail.expected_type }}s. Sort by a field that has one type in every item.
::end-block

::block when="err.detail.reason == 'invalid_cleanup_service'"
`{{ err.detail.value }}` is not a cleanup service `::toc-linking` knows. Correct the `cleanup` value, or remove it.
::end-block

::block when="err.detail.reason == 'invalid_level'"
`{{ err.detail.value }}` is not a heading level. Write a `level` from 1 to 6.
::end-block

::block when="err.detail.reason == 'invalid_glob'"
`{{ err.detail.value ? err.detail.value : err.detail.reference }}` is not a valid glob pattern. Correct the pattern; the glob compiler reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'malformed_prefix'"
The prefix of the glob reference `{{ err.detail.reference }}` is malformed. Correct the part of the pattern before its first wildcard.
::end-block

::block when="err.detail.reason == 'no_positive_pattern'"
Every pattern of this glob reference is a `!` exclusion, so it selects nothing. Add at least one pattern that names files to include.
::end-block

::block when="err.detail.reason == 'invalid_depth'"
`{{ err.detail.value }}` is not a depth. Write `depth` as a whole number of zero or more.
::end-block

::block when="err.detail.reason == 'not_a_directory'"
`{{ err.detail.reference }}` exists but is not a directory, so `::file-links` cannot list it. Point `dir` at a directory.
::end-block

::block when="err.detail.reason == 'ignore_rules'"
`::file-links` could not read the ignore rules of the directory it lists. Correct the ignore file; its reader reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'unknown_option' && err.detail.property"
`{{ err.detail.name }}` is not an option a directive in an event template accepts (in its `{{ err.detail.property }}`). `::block` takes only `when`, and `::code` only `context`.
::end-block

::block when="err.detail.reason == 'duplicate_option'"
The `{{ err.detail.name }}` option appears twice on one directive in this event template's `{{ err.detail.property }}`. Keep one.
::end-block

::block when="err.detail.reason == 'invalid_context'"
An excerpt's `context` in this event template's `{{ err.detail.property }}` is a nonnegative whole number of lines. Correct its value.
::end-block

::block when="err.detail.reason == 'invalid_source'"
A `::map` in this event template's `{{ err.detail.property }}` iterates `{{ err.detail.name }}`, which is not a declared list. Map a list declared under `err.detail`, or `err.related`.
::end-block

::block when="err.detail.reason == 'missing_condition'"
A `::block` in this event template's `{{ err.detail.property }}` has no `when` condition. Write `::block when="…"`.
::end-block

::block when="err.detail.reason == 'invalid_target'"
A `::code` excerpt in this event template's `{{ err.detail.property }}` names a site it cannot place. An excerpt names `err.location`, one `err.related` entry by number, or `err.cause.location`, inside an expression.
::end-block

::code {{ err.location }}
