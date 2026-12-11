---
title: '{{ err.detail.reason == "transclusion_depth" ? "Transclusion Nested Too Deeply" : "Expression Work Limit Exceeded" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(iteration_limit, transclusion_depth; required) -> which allowance ran out, as a token a lifecycle handler can match
        limit_kind: enum(visits, expansion_bytes) -> which collection allowance ran out
        limit: number(integer; required) -> the configured allowance
        used: number(integer) -> how much was consumed before the failing step
        requested: number(integer) -> how much the failing step needed
        expression: string -> the expression as authored
        property: string -> the frontmatter key that holds the expression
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
    code: expression/runaway
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 7
    detail:
        reason: iteration_limit
        limit_kind: visits
        limit: 100000
        used: 100000
        requested: 1
        certain: true
---

::block when="err.detail.reason == 'iteration_limit'"
The document's collections used up their allowance of {{ err.detail.limit }} {{ err.detail.limit_kind == 'expansion_bytes' ? "bytes of expanded output" : "item visits" }}: {{ err.detail.used }} were already used and the next step needed {{ err.detail.requested }} more. Nothing recovers from this limit. Narrow the collections with a `filter`, read a smaller source, or avoid mapping over the same data repeatedly.
::end-block

::block when="err.detail.reason == 'transclusion_depth'"
Transclusions are nested more than {{ err.detail.limit }} levels deep. Flatten the chain of `::file` directives, or check for a document that includes itself through other documents.
::end-block

::block when="err.detail.expression"
The expression is `{{ err.detail.expression }}`{{ err.detail.property ? ", in the frontmatter key `" + err.detail.property + "`" : "" }}.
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
