---
title: '{{ err.detail.reason == "unknown_function" ? "Unknown Function: " + err.detail.name : err.detail.reason == "unknown_error_code" ? "Unknown Error Code: " + err.detail.name : err.detail.reason == "unknown_event_value" ? "Unknown Value: " + err.detail.name : "Unknown Name" + (err.detail.name ? ": " + err.detail.name : "") }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unknown_function, reserved_root_path_unknown, unknown_context_variable, unknown_error_code, undeclared_event_member, unknown_event_value, unknown_root, undeclared_member; required) -> what could not be resolved, as a token a lifecycle handler can match
        name: string -> the function, variable, path, or error code as written
        suggestion: string -> the nearest known name, when one is close
        member: string -> the event member compared with a value it never has
        root: string -> the reserved root the path was read under
        host_registered: boolean -> whether the compared codes are the selected host's registered codes rather than Darkmatter's list codes
        property: string -> the authored path that holds the expression
        expression: string -> the expression as authored
        via: enum(body, frontmatter, condition) -> whether the expression sits in the document body, a frontmatter value, or a `when=` condition
        supplier: enum(caller, setter, directive_set, with, lifecycle_action, lifecycle_set, parent, state, default, data) -> the operation that supplied the value, when the document did not write it
        supplier_action: string -> the lifecycle action whose `with:` supplied the value
        supplier_key: string -> the `with:` key that supplied the value
        supplier_event: string -> the lifecycle event whose stack set the value
        setter_argument: string -> the `key=value` setter as written, when one supplied the value
        certain: boolean -> whether the problem is proven rather than predicted by the editor
        list:
            $constraints: {closed: true}
            key: string -> the list key whose template holds the expression
            row: number(integer) -> the list row being rendered
            id: string -> that row's identifier
example:
    code: expression/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: unknown_function
        name: minn
        suggestion: min
        certain: true
---

::block when="err.detail.reason == 'unknown_function'"
No expression function is named `{{ err.detail.name }}`, so the call can never run.{{ err.detail.suggestion ? " Did you mean `" + err.detail.suggestion + "`?" : "" }}

::block when="err.app == 'claudine'"
Claudine documents can call Darkmatter's built-in functions plus the functions Claudine registers as their host. If the function is meant to come from Claudine's registration, run `claudine doctor --fix` to reinstall that registration, then run the document again.
::end-block

::block when="err.app == 'md'"
`md` provides only Darkmatter's built-in functions. A function that a host such as Claudine adds exists only when that host composes the document: run the document through that host (for example `claudine compose`) instead of `md`, or use a built-in function.
::end-block

::block when="err.app == 'dmls'"
Completion inside the expression lists every function the document's selected host provides.
::end-block
::end-block

::block when="err.detail.reason == 'reserved_root_path_unknown'"
`{{ err.detail.name }}` is not a member of the reserved `{{ err.detail.root }}` root, so it can never resolve. `{{ err.detail.root }}` holds the `ctx` variables by name, plus any members the selected host adds; write `{{ err.detail.root }}.branch`, not `{{ err.detail.root }}.ctx.branch`.
::end-block

::block when="err.detail.reason == 'unknown_context_variable'"
`{{ err.detail.name }}` is not a context variable, so it reads as empty.{{ err.detail.suggestion ? " Did you mean `ctx." + err.detail.suggestion + "`?" : "" }} Check the spelling against the list of `ctx` variables.
::end-block

::block when="err.detail.reason == 'unknown_error_code'"
`{{ err.detail.name }}` is not {{ err.detail.host_registered ? "an error code the selected host registers" : "a Darkmatter list error code" }}, so a comparison with it never holds.{{ err.detail.suggestion ? " Did you mean `" + err.detail.suggestion + "`?" : "" }}
::end-block

::block when="err.detail.reason == 'undeclared_event_member'"
`{{ err.detail.name }}` is not declared by the event schema of the codes this handler can receive, so it reads `null`. Narrow the handler with a `when` that compares `err.code`, or read a declared field.
::end-block

::block when="err.detail.reason == 'unknown_event_value'"
`{{ err.detail.member }}` never has the value `{{ err.detail.name }}` here, so the comparison never holds.{{ err.detail.suggestion ? " Did you mean `" + err.detail.suggestion + "`?" : "" }}
::end-block

::block when="err.detail.reason == 'unknown_root'"
The template reads `{{ err.detail.name }}`, but a template can read only the `err` record. Prefix the read with `err.`, such as `err.detail.name`.
::end-block

::block when="err.detail.reason == 'undeclared_member'"
The template reads `{{ err.detail.name }}`, which its `$schema.detail` does not declare. Declare the field, or read one that is declared.
::end-block

::block when="err.detail.property"
The expression is at `{{ err.detail.property }}`{{ err.detail.expression ? ": `" + err.detail.expression + "`" : "" }}.
::end-block

::block when="err.detail.supplier"
The value of `{{ err.detail.property }}` came from {{ err.detail.supplier == "lifecycle_action" ? "the `" + err.detail.supplier_action + "` action's `with." + err.detail.supplier_key + "`" : err.detail.supplier == "lifecycle_set" ? (err.detail.supplier_event ? "a `set` action in the `" + err.detail.supplier_event + "` event" : "a lifecycle `set` earlier in the run") : err.detail.supplier == "directive_set" ? "the including directive's `set` option" : err.detail.supplier == "data" ? "data the caller supplied" : err.detail.supplier == "with" ? (err.detail.supplier_key ? "the task's `with." + err.detail.supplier_key + "`" : "a task's `with:` values") : err.detail.supplier == "setter" ? (err.detail.setter_argument ? "the setter `" + err.detail.setter_argument + "`" : "a setter") : err.detail.supplier == "parent" ? "the including document" : err.detail.supplier == "state" ? "the composition state" : err.detail.supplier == "default" ? "a default the caller supplied" : "the caller" }}, not from the document.
::end-block

::block when="err.detail.via == 'condition'"
The expression is the condition of a `when=` option.
::end-block

::block when="err.detail.list"
The expression is in the template of the list key `{{ err.detail.list.key }}`{{ err.detail.list.id ? ", in the row `" + err.detail.list.id + "`" : "" }}.

::block when="err.detail.list.row"
The failing row is number {{ err.detail.list.row }}.
::end-block
::end-block

::code {{ err.location }}
