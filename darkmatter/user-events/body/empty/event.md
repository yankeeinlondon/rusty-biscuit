---
title: '{{ err.detail.input ? "Empty Inline Prompt" : "Empty Document Body" }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(authored_empty, whitespace, excluded_blocks, empty_rendered; required) -> why the body is empty, as a token a lifecycle handler can match
        blocks: "{ line: number(integer; required), authored_column: number(integer), condition: string(required) }[]"
        input: enum(frontmatter, caller, overlay, lifecycle_overlay, task_with) -> what supplied the inline prompt that composed to nothing
        overrides: string[] -> the top-level keys the caller supplied
        certain: boolean -> false when a passive check predicts the body would be empty
detail-usage:
    blocks[].line: report
    blocks[].authored_column: report
example:
    code: body/empty
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: prompt.md
        line: 3
    detail:
        reason: excluded_blocks
        blocks:
            - line: 3
              authored_column: 1
              condition: env == "prod"
        certain: true
---

::block when="!err.detail.input"
{{ err.detail.certain == false ? "The body would be empty" : "The body is empty" }}, so there is nothing to render or send.
::end-block

::block when="err.detail.input"
{{ err.detail.certain == false ? "The inline prompt would be empty" : "The inline prompt is empty" }}, so there is nothing to send.
::end-block

::block when="err.detail.reason == 'authored_empty' && !err.detail.input"
Nothing is written after the frontmatter. Write the body text.
::end-block

::block when="err.detail.reason == 'whitespace' && !err.detail.input"
The body holds only whitespace. Write the body text.
::end-block

::block when="err.detail.reason == 'authored_empty' && err.detail.input"
The inline prompt holds no text.
::end-block

::block when="err.detail.reason == 'whitespace' && err.detail.input"
The inline prompt holds only whitespace.
::end-block

::block when="err.detail.reason == 'excluded_blocks'"
Every block was left out because its condition was false:

::map err.detail.blocks
- `{{ i.condition }}`{{ err.detail.input ? " in the inline prompt" : "" }}
::end-map

Supply values that make a condition true, or add text outside the conditional blocks.
::end-block

::block when="err.detail.reason == 'empty_rendered' && err.detail.input"
The inline prompt rendered to nothing visible. Check that its transclusions and expressions produce content.
::end-block

::block when="err.detail.reason == 'empty_rendered' && !err.detail.input"
The body rendered to nothing visible. Add text to the body, `prologue:`, or `epilogue:`, or check that its transclusions and expressions produce content.
::end-block

::block when="err.detail.input == 'frontmatter'"
Write prompt text in the frontmatter `prompt:` value.
::end-block

::block when="err.detail.input == 'caller'"
Write prompt text in the supplied `prompt=` or `--set` value.
::end-block

::block when="err.detail.input == 'overlay'"
Write prompt text in the supplying overlay's `prompt` value.
::end-block

::block when="err.detail.input == 'lifecycle_overlay'"
Write prompt text in the lifecycle overlay's `prompt` value.
::end-block

::block when="err.detail.input == 'task_with'"
Write prompt text in the task's `with.prompt` value.
::end-block

::block when="err.detail.overrides"
The caller supplied:

::map err.detail.overrides
- `{{ i }}`
::end-map
::end-block

::code {{ err.location }}
