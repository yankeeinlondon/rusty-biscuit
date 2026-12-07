---
title: Conflicting Session Settings
severity: error
detail-usage:
    reason: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(interactive_timeout_conflict; required) -> which settings conflict, as a token a lifecycle handler can match
        interactive_source: enum(no_interactive_flag, interactive_flag, frontmatter, default) -> what made the session interactive
        option: string -> the timeout that an interactive session cannot honor
        interactive_origin:
            - "{ file: string(required), key: string(required), line: number(integer; min(1); required), column: number(integer; min(1); required) }"
            - "{ supplier: string(required) }"
        timeout_origin:
            - "{ file: string(required), key: string(required), line: number(integer; min(1); required), column: number(integer; min(1); required) }"
            - "{ supplier: string(required) }"
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: session/conflict
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: interactive_timeout_conflict
        interactive_source: interactive_flag
        option: --timeout
---

`{{ err.detail.option }}` cannot apply to an interactive session, which never ends on a timer.

::block when="err.detail.interactive_source == 'interactive_flag'"
Drop the timeout, or run it without `--interactive`.
::end-block

::block when="err.detail.interactive_source != 'interactive_flag'"
Drop the timeout, or run it non-interactively (`--no-interactive`, or `interactive: false`).
::end-block

::block when="err.detail.interactive_origin.supplier"
The interactive setting was supplied by {{ err.detail.interactive_origin.supplier }}.
::end-block

::block when="err.detail.timeout_origin.supplier"
The timeout was supplied by {{ err.detail.timeout_origin.supplier }}.
::end-block
