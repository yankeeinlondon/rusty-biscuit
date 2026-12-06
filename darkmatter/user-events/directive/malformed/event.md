---
title: 'Malformed Directive{{ err.detail.directive ? ": ::" + err.detail.directive : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(parse_directive, malformed_disclosure, malformed_region, trailing_content, ast_parse, inline_prompt_directive; required) -> the failure, as a token a lifecycle handler can match
        directive: enum(block, end-block, disclosure, toc-linking, file-links) -> the directive that failed, when the producer knows its keyword
        parser_message: string -> the directive parser's own words, quoted
        text: string -> the directive line as written
        value: string -> the text written after the closing directive
        property: string -> the frontmatter property whose text was composed as the prompt
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: directive/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: guide.md
        line: 9
    detail:
        reason: parse_directive
        directive: toc-linking
        parser_message: expected a file reference after `::toc-linking`
        certain: true
---

::block when="err.detail.reason == 'parse_directive'"
{{ err.detail.directive ? "This ::" + err.detail.directive + " directive" : "This directive" }} cannot be read as written. Correct its syntax at the place the parser names; the directive's options are listed in its documentation.
::end-block

::block when="err.detail.reason == 'malformed_disclosure'"
This `::disclosure` region does not follow the disclosure layout: a `::disclosure` line, a summary, a `::details` line, the body, and a closing `::end-disclosure`. Correct the region's structure.
::end-block

::block when="err.detail.reason == 'malformed_region'"
The header of this `::map` or `::filter` region cannot be read. Correct the source reference, its options, or the region's closing directive.
::end-block

::block when="err.detail.reason == 'trailing_content'"
`::{{ err.detail.directive }}` stands alone on its line, but `{{ err.detail.value }}` follows it. Move that text to its own line, or remove it.
::end-block

::block when="err.detail.reason == 'ast_parse'"
The Markdown parser could not read this document into a syntax tree. Correct the Markdown at the place the parser names.
::end-block

::block when="err.detail.reason == 'inline_prompt_directive'"
A directive in the prompt composed from the frontmatter property `{{ err.detail.property }}` cannot be read. Correct the directive in that property's text.
::end-block

::block when="err.detail.text"
The directive as written: `{{ err.detail.text }}`
::end-block

::block when="err.detail.parser_message"
The parser reported: `{{ err.detail.parser_message }}`
::end-block

::code {{ err.location }}
