---
title: 'Internal Error: {{ err.detail.invariant }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        invariant: string(required) -> the internal check that failed, as a snake_case token to quote in a report
        operation: string -> what the tool was doing, as a snake_case token
        name: string -> the function, variable, or code the check concerns
        expression: string -> the expression being evaluated
        command: string -> the shell command as authored
        property: string -> the property being processed
        group: string -> the context group the check concerns
        certain: boolean -> whether the failure is proven rather than inferred
example:
    code: internal/bug
    origin: internal
    disposition: unrecoverable
    at: '2026-11-30T09:37:00Z'
    detail:
        invariant: schema_failure_without_problems
        operation: schema_validation
        certain: true
---

{{ err.app == "claudine" ? "Claudine" : err.app == "dmls" ? "The Darkmatter language server" : "Darkmatter" }} reached a state it should never reach: its `{{ err.detail.invariant }}` check failed{{ err.detail.operation ? " during `" + err.detail.operation + "`" : "" }}. This is a defect in the tool, not in your document.

::block when="err.detail.name || err.detail.expression || err.detail.command || err.detail.property || err.detail.group"
It concerns{{ err.detail.name ? " `" + err.detail.name + "`" : "" }}{{ err.detail.expression ? " the expression `" + err.detail.expression + "`" : "" }}{{ err.detail.command ? " the command `" + err.detail.command + "`" : "" }}{{ err.detail.property ? " the property `" + err.detail.property + "`" : "" }}{{ err.detail.group ? " the `" + err.detail.group + "` context group" : "" }}.
::end-block

Report it to the maintainers with the command and input that produced it and the name of the check above. Running again with the same input is likely to fail the same way.

::code {{ err.location }}
