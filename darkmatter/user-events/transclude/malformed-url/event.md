---
title: 'Malformed URL for Transclusion{{ err.detail.reference ? ": " + err.detail.reference : err.detail.targets ? ": " + first(err.detail.targets) : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(invalid_url, url_parse, invalid_reference, unsupported_scheme, unresolved_target; required) -> what was wrong with the URL, as a token a lifecycle handler can match
        reference: string -> the URL as written
        construct: string -> the construct that wrote the URL, such as `::file`
        name: string -> the function that read the URL
        expression: string -> the expression that made the call
        via: enum(body, frontmatter, condition) -> where the expression was written, in the document body, a frontmatter value, or a `when=` condition
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the call
            row: number -> the list row being rendered
            id: string -> that row's identifier
        property: string -> the authored path that holds the expression, such as a frontmatter key
        directive: string -> the directive that names the target, such as `toc-linking`
        failure: string -> the resolver's class of failure, such as `unsupported-remote`
        targets: string[] -> every alternative the directive tried, in order
        parser_message: string -> the URL parser's own words, quoted
        provider_message: string -> the remote runtime's own words, quoted
        supplier: string -> who supplied the value, when the document did not write it
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: transclude/malformed-url
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: invalid_url
        reference: 'https://exa mple.com/guide.md'
        construct: '::file'
        parser_message: invalid domain character
        certain: true
---

::block when="err.detail.reference"
The URL `{{ err.detail.reference }}`{{ err.detail.construct ? " in " + err.detail.construct : err.detail.directive ? " in ::" + err.detail.directive : err.detail.name ? " read by " + err.detail.name + "()" : "" }} cannot be fetched as written.
::end-block

::block when="!err.detail.reference"
The URL{{ err.detail.construct ? " in " + err.detail.construct : err.detail.directive ? " in ::" + err.detail.directive : err.detail.name ? " read by " + err.detail.name + "()" : "" }} cannot be fetched as written.
::end-block

::block when="err.detail.reason == 'invalid_url' || err.detail.reason == 'url_parse' || err.detail.reason == 'invalid_reference'"
It is not a valid `http` or `https` URL. Correct its spelling.
::end-block

::block when="err.detail.reason == 'unsupported_scheme'"
Its scheme is not one a transclusion can fetch. Use an `http` or `https` URL, or a local path.
::end-block

::block when="err.detail.reason == 'unresolved_target'"
None of its alternatives resolved: the resolver reported `{{ err.detail.failure }}`.

::map err.detail.targets
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.parser_message"
The URL parser reported: {{ err.detail.parser_message }}
::end-block

::block when="err.detail.provider_message"
The remote runtime reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.supplier"
The reference came from {{ err.detail.supplier }}, not from the document.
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

::block when="err.detail.list"
The call is in the template of the list key `{{ err.detail.list.key }}`.
::end-block

::block when="err.detail.list.id"
The failing row is `{{ err.detail.list.id }}`.
::end-block

::block when="err.detail.list.row && !err.detail.list.id"
The failing row is number {{ err.detail.list.row }}.
::end-block

::code {{ err.location }}
