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
        failure: enum(missing_target, missing_value, empty_value, unknown_option, repeated_option, option_conflict, requires_option, invalid_value, unquoted_value, unexpected_text, expected, unterminated, unsupported, invalid_source, invalid_expression, summary_line_break, summary_block, summary_nested, unclosed, unopened, crossed_close, misplaced, invalid_shape) -> the grammar rule the directive breaks
        option: string -> the option or operand the rule concerns, as the directive names it
        other_option: string -> the second option of a conflict, or the option another one requires
        expected: string -> what the grammar needed at the point of failure
        found: string -> the authored text the rule refused
        syntax: enum(unexpected_token, unexpected_end, unexpected_character, bare_pipe, bare_equals, unterminated_string, invalid_number, numeric_dot_access, array_spread, trailing_comma, duplicate_object_key, callback_parameter, empty_field_pattern, unsupported_pattern, duplicate_pattern_field) -> the expression syntax rule broken inside an expression option
        parser_message: string -> the Markdown or prompt parser's own words, quoted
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
        failure: missing_target
        certain: true
---

::block when="err.detail.reason == 'parse_directive'"
{{ err.detail.directive ? "This ::" + err.detail.directive + " directive" : "This directive" }} cannot be read as written.
::end-block

::block when="err.detail.reason == 'malformed_disclosure'"
This `::disclosure` region does not follow the disclosure layout: a `::disclosure` line, a one-paragraph summary, a `::details` line, the body, and a closing `::end-disclosure`.
::end-block

::block when="err.detail.reason == 'malformed_region'"
This `::map` or `::filter` region cannot be read as written.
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

::block when="err.detail.failure == 'missing_target'"
It names nothing to act on. Write the target after the directive keyword.
::end-block

::block when="err.detail.failure == 'missing_value'"
{{ err.detail.option ? "The option `" + err.detail.option + "`" : "The last option on the line" }} is written without a value{{ err.detail.expected ? "; it takes a " + err.detail.expected : "" }}. Add the value, or remove the option.
::end-block

::block when="err.detail.failure == 'empty_value'"
{{ err.detail.option ? "The " + err.detail.option : "A value" }} is written but empty. Give it a value, or remove it.
::end-block

::block when="err.detail.failure == 'unknown_option'"
`{{ err.detail.option }}` is not an option this directive defines. Remove it, or correct its spelling.
::end-block

::block when="err.detail.failure == 'repeated_option'"
`{{ err.detail.option }}` is written more than once. Keep one.
::end-block

::block when="err.detail.failure == 'option_conflict'"
`{{ err.detail.option }}` and `{{ err.detail.other_option }}` cannot be used together. Keep one of them.
::end-block

::block when="err.detail.failure == 'requires_option'"
`{{ err.detail.option }}` works only beside `{{ err.detail.other_option }}`, which is not written. Add `{{ err.detail.other_option }}`, or remove `{{ err.detail.option }}`.
::end-block

::block when="err.detail.failure == 'invalid_value' && err.detail.found"
{{ err.detail.option ? "The option `" + err.detail.option + "`" : "The directive" }} does not accept `{{ err.detail.found }}`{{ err.detail.expected ? "; write " + err.detail.expected : "" }}.
::end-block

::block when="err.detail.failure == 'invalid_value' && !err.detail.found"
{{ err.detail.option ? "The option `" + err.detail.option + "`" : "The directive" }} has no value{{ err.detail.expected ? "; write " + err.detail.expected : "" }}.
::end-block

::block when="err.detail.failure == 'unquoted_value'"
The value of `{{ err.detail.option }}` must be quoted. Wrap it in double quotes.
::end-block

::block when="err.detail.failure == 'unexpected_text'"
`{{ err.detail.found }}` has no place {{ err.detail.option ? "after `" + err.detail.option + "`" : "on this line" }}{{ err.detail.expected ? ": the directive takes " + err.detail.expected : "" }}. Remove it, or move it to its own line.
::end-block

::block when="err.detail.failure == 'expected'"
The grammar needs {{ err.detail.expected }} {{ err.detail.found ? "where `" + err.detail.found + "` is written" : "before the line ends" }}. Write it there.
::end-block

::block when="err.detail.failure == 'unterminated'"
The line ends before the {{ err.detail.expected }} that finishes a value. Add it.
::end-block

::block when="err.detail.failure == 'unsupported'"
{{ err.detail.option ? "`" + err.detail.option + "=`" : "`" + err.detail.found + "`" }} is not supported here{{ err.detail.expected ? ". Use a " + err.detail.expected + " instead" : ". Use a single name without a dotted path" }}.
::end-block

::block when="err.detail.failure == 'invalid_source'"
`{{ err.detail.found }}` is not a source the region can read. Write a dotted variable path such as `fm.items`, without quotes, double braces, calls, operators, or brackets.
::end-block

::block when="err.detail.failure == 'invalid_expression'"
The expression given to `{{ err.detail.option }}` is not valid syntax{{ err.detail.syntax == 'unexpected_token' ? ": the parser expected " + err.detail.expected + " and found `" + err.detail.found + "`" : err.detail.syntax == 'unexpected_end' ? ": it ends early, where the parser expected " + err.detail.expected : err.detail.syntax == 'unexpected_character' ? ": `" + err.detail.found + "` cannot appear outside a quoted string" : err.detail.syntax == 'bare_pipe' ? ": a single `|` is not an operator, so write `||`" : err.detail.syntax == 'bare_equals' ? ": a single `=` is not an operator, so write `==`" : err.detail.syntax == 'unterminated_string' ? ": a quoted string is never closed" : err.detail.syntax == 'invalid_number' ? ": `" + err.detail.found + "` is not a number" : err.detail.syntax == 'numeric_dot_access' ? ": a list item is read with brackets, as in `items[0]`" : err.detail.syntax == 'array_spread' ? ": a spread is accepted only inside an object literal" : err.detail.syntax == 'trailing_comma' ? ": a comma sits directly before a closing bracket" : err.detail.syntax == 'duplicate_object_key' ? ": the key `" + err.detail.found + "` is written twice" : "" }}. Correct the expression inside the quotes.
::end-block

::block when="err.detail.failure == 'summary_line_break'"
The summary holds a hard line break. Keep the summary on one line.
::end-block

::block when="err.detail.failure == 'summary_block'"
The summary holds a paragraph break or a block element such as a heading or list. Keep the summary to one paragraph of inline text.
::end-block

::block when="err.detail.failure == 'summary_nested'"
Another `::disclosure` opens inside the summary. Put a nested disclosure in the body, after `::details`.
::end-block

::block when="err.detail.failure == 'unclosed'"
`{{ err.detail.found }}` is never closed{{ err.detail.expected ? ". Add `" + err.detail.expected + "` after its body" : ". Add its closing directive after the body" }}.
::end-block

::block when="err.detail.failure == 'unopened'"
`{{ err.detail.found }}` closes a region that was never opened. Remove it, or add the opening directive above it.
::end-block

::block when="err.detail.failure == 'crossed_close'"
`{{ err.detail.found }}` meets the still-open region `{{ err.detail.expected }}`. Close the inner region first; regions cannot overlap.
::end-block

::block when="err.detail.failure == 'misplaced'"
`{{ err.detail.found }}` cannot be written here; it belongs {{ err.detail.expected }}. Move it.
::end-block

::block when="err.detail.failure == 'invalid_shape'"
The frontmatter value that supplies this inclusion is not a file reference or a list of them. Write one reference, or a list of references.
::end-block

::block when="err.detail.text"
The directive as written: `{{ err.detail.text }}`
::end-block

::block when="err.detail.parser_message"
The parser reported: `{{ err.detail.parser_message }}`
::end-block

::code {{ err.location }}
