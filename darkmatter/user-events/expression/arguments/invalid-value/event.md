---
title: 'Invalid Argument Value{{ err.detail.name ? ": " + err.detail.name : err.detail.action ? ": " + err.detail.action : "" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(contract_violation, function_error, arity, always_false, evaluation_failed, nullable_match, uncertain, unknown, incompatible, invalid_arguments, wrong_arity, invalid_args, invalid_glob, malformed_prefix, no_positive_pattern; required) -> which check refused the call, as a token a lifecycle handler can match
        name: string -> the function called
        action: string -> the lifecycle action whose arguments are invalid
        rule: enum(arity, single_string, break_code, break_reason, prep_target_empty, prep_target_type, edit_file_blank, retry_backoff, delay_type, missing_parameter, flag_type) -> which rule of the action grammar the arguments break
        subject: string -> the flag the rule is about
        parameters: string[] -> the parameter names the rule lists
        value: string -> the authored literal the rule refuses
        actual_type: string -> the type that was written
        count: number(integer) -> how many arguments were written
        minimum: number(integer) -> the fewest arguments the action takes
        maximum: number(integer) -> the most arguments the action takes; absent when there is no upper bound
        accepted: string -> the forms the action accepts, as the grammar displays them
        fault: enum(internal_defect, context_required, host_runtime_required, host_failed, pure_only, effect_in_list_template, compose_only, nested_failed, remote_url, url_needs_label, not_portable, invalid_url, markdown_parse, scan_failed, invalid_skill_name, schema_unusable, out_of_range, wrong_type, empty_value, unknown_option, unsupported_combination, invalid_identifier, invalid_query, no_remote, invalid_date, invalid_duration, overflow, not_numeric, not_finite, division_by_zero, remainder_by_zero, invalid_address, probe_failed, git_failed, template_failed) -> which rule of the function the call broke, or which step of its work failed
        parameter: string -> the parameter the rule is about
        position: number(integer) -> the 1-based argument the rule is about
        expected_type: string -> the type the parameter takes
        allowed: string[] -> the values the parameter accepts
        conflicts_with: string -> the parameter the refused value cannot be combined with
        identifier_form: enum(canonical_url, provider_native) -> the non-numeric form of identifier the function also accepts
        duration_fault: enum(no_number, bad_count, missing_unit, unknown_unit, overflow) -> what is wrong with a duration
        unit: string -> the duration unit that is not one
        defect: enum(argument_unbound, evaluator_only, worker_panicked, roster_binding, repository_topology, lock_poisoned, provider_cache) -> which Darkmatter defect stopped the function
        analysis_incomplete: boolean -> whether the host's description of its function is also incomplete
        stage: enum(frontmatter, command_gate, composition) -> where a nested composition stopped
        probe: enum(budget, not_permitted, unknown_scope, send, unsupported) -> why an ICMP probe could not run
        target: string -> the address the probe was sent to
        scope: string -> the interface zone the address names
        path: string -> the path the function could not use
        repository: string -> the repository Git was asked about
        branch: string -> the branch Git was asked about
        host_error: string -> the host tool's own message for its function, quoted
        os_error: string -> the operating system's own message, quoted
        git_error: string -> Git's own message, quoted
        provider_error: string -> the provider client's own message, quoted
        reference: string -> the glob reference the function was given, as written
        parser_message: string -> the glob compiler's or the URL parser's own message, quoted
        argument_count: number(integer) -> how many arguments the call supplied
        signatures: string[] -> each signature the function declares, as written
        arguments: "{ signature: string, parameter: string, position: number(integer; required), expected_type: string, actual_type: string, problem: enum(source_excluded, null_not_admitted, conversion) }[] -> each argument that does not fit, in order"
        property: string -> the authored path that holds the call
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
    code: expression/arguments/invalid-value
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: function_error
        name: date
        fault: invalid_date
        value: next week
        certain: true
---

::block when="err.detail.reason == 'contract_violation' && !err.detail.fault"
`{{ err.detail.name }}` was called with a value outside what it accepts, so the document is rejected. Correct the argument.
::end-block

::block when="err.detail.reason == 'function_error' && !err.detail.fault"
`{{ err.detail.name }}` could not produce a value from the arguments it was given. Check the arguments against the function's description.
::end-block

::block when="err.detail.fault == 'out_of_range'"
`{{ err.detail.parameter }}` is `{{ err.detail.value }}`, which is outside the range `{{ err.detail.name }}` accepts{{ err.detail.minimum && err.detail.maximum ? " (" + err.detail.minimum + " to " + err.detail.maximum + ")" : err.detail.minimum ? " (at least " + err.detail.minimum + ")" : err.detail.maximum ? " (at most " + err.detail.maximum + ")" : "" }}. Write a value in range.
::end-block

::block when="err.detail.fault == 'wrong_type'"
`{{ err.detail.parameter }}` of `{{ err.detail.name }}` takes a {{ err.detail.expected_type }}{{ err.detail.actual_type ? ", and a " + err.detail.actual_type + " is written" : "" }}. Write a {{ err.detail.expected_type }}.
::end-block

::block when="err.detail.fault == 'empty_value'"
`{{ err.detail.parameter }}` of `{{ err.detail.name }}` is empty. Give it a value.
::end-block

::block when="err.detail.fault == 'unknown_option'"
`{{ err.detail.parameter }}` is `{{ err.detail.value }}`, which `{{ err.detail.name }}` does not accept. Use one of:

::map err.detail.allowed
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.fault == 'unsupported_combination'"
`{{ err.detail.parameter }}` of `{{ err.detail.name }}` cannot be combined with `{{ err.detail.conflicts_with }}` set to `{{ err.detail.value }}`. Remove one of the two.
::end-block

::block when="err.detail.fault == 'invalid_identifier'"
`{{ err.detail.name }}` takes a positive whole number or {{ err.detail.identifier_form == 'canonical_url' ? "a full URL" : "the provider's own identifier" }}. Write one of those.
::end-block

::block when="err.detail.fault == 'invalid_date'"
`{{ err.detail.value }}` is not a date `{{ err.detail.name }}` can read. Write an ISO date such as `2026-01-31`, or an ISO date and time.
::end-block

::block when="err.detail.fault == 'invalid_duration'"
`{{ err.detail.value }}` is not a duration `{{ err.detail.name }}` can read: {{ err.detail.duration_fault == 'no_number' ? "it does not start with a number" : err.detail.duration_fault == 'bad_count' ? "its count is not a whole number" : err.detail.duration_fault == 'missing_unit' ? "it has no unit" : err.detail.duration_fault == 'unknown_unit' ? "`" + err.detail.unit + "` is not a unit" : "it is too large" }}. Write a count and a unit, such as `3 days`.
::end-block

::block when="err.detail.fault == 'overflow'"
The date arithmetic in `{{ err.detail.name }}` leaves the range of dates it can represent. Use a smaller duration.
::end-block

::block when="err.detail.fault == 'not_numeric'"
`{{ err.detail.name }}` was given `{{ err.detail.value }}`, which is not a number. Give it a number or numeric text.
::end-block

::block when="err.detail.fault == 'not_finite'"
{{ err.detail.value ? "The number `" + err.detail.value + "` is outside what `" + err.detail.name + "` can compute with" : "The result of `" + err.detail.name + "` is not a finite number" }}. Use smaller values.
::end-block

::block when="err.detail.fault == 'division_by_zero' || err.detail.fault == 'remainder_by_zero'"
The expression {{ err.detail.fault == 'division_by_zero' ? "divides" : "takes a remainder" }} by zero. Guard the divisor.
::end-block

::block when="err.detail.fault == 'remote_url'"
`{{ err.detail.name }}` does not accept an HTTP(S) URL. Give it a local path.
::end-block

::block when="err.detail.fault == 'url_needs_label'"
`{{ err.detail.name }}` with one argument does not accept an HTTP(S) URL. Write `{{ err.detail.name }}(target, desc)`.
::end-block

::block when="err.detail.fault == 'invalid_url'"
`{{ err.detail.value }}` is not a valid URL. Correct it; the URL parser reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.fault == 'not_portable'"
`{{ err.detail.name }}` cannot write `{{ err.detail.path }}` as a Markdown destination, because that path has no portable spelling. Name a file a relative path can reach.
::end-block

::block when="err.detail.fault == 'markdown_parse'"
`{{ err.detail.name }}` could not parse `{{ err.detail.reference }}` as Markdown. Correct that file.
::end-block

::block when="err.detail.fault == 'schema_unusable'"
`{{ err.detail.name }}` could not use the schema `{{ err.detail.reference }}`. Correct the schema.
::end-block

::block when="err.detail.fault == 'scan_failed'"
`{{ err.detail.name }}` could not list the directory `{{ err.detail.path }}`. The operating system reported: `{{ err.detail.os_error }}`
::end-block

::block when="err.detail.fault == 'invalid_skill_name'"
`{{ err.detail.name }}` takes a skill's name without path separators. Write the name alone.
::end-block

::block when="err.detail.fault == 'invalid_address'"
`{{ err.detail.value }}` is not an IP address `{{ err.detail.name }}` can use. Write an IPv4 or IPv6 literal.
::end-block

::block when="err.detail.fault == 'probe_failed'"
`{{ err.detail.name }}` could not send its probe: {{ err.detail.probe == 'budget' ? "the timeout or attempt count is outside the supported range" : err.detail.probe == 'not_permitted' ? "this host does not permit ICMP echo" : err.detail.probe == 'unknown_scope' ? "`" + err.detail.target + "` names the unknown interface `" + err.detail.scope + "`" : err.detail.probe == 'send' ? "the request to `" + err.detail.target + "` could not be sent" : "this platform has no ICMP transport" }}.{{ err.detail.os_error ? " The operating system reported: `" + err.detail.os_error + "`" : "" }}
::end-block

::block when="err.detail.fault == 'git_failed'"
`{{ err.detail.name }}` could not read the repository `{{ err.detail.repository }}`{{ err.detail.branch ? " for the branch `" + err.detail.branch + "`" : "" }}. Git reported: `{{ err.detail.git_error }}`
::end-block

::block when="err.detail.fault == 'no_remote'"
`{{ err.detail.name }}` needs a Git remote, and the repository has none it can use. Configure a remote, or name one in the call.
::end-block

::block when="err.detail.fault == 'invalid_query'"
The provider client refused the query `{{ err.detail.name }}` built from its arguments. It reported: `{{ err.detail.provider_error }}`
::end-block

::block when="err.detail.fault == 'pure_only'"
Only pure built-in functions may be called here, and `{{ err.detail.name }}` is not one. Remove the call, or use a function that reads nothing outside its arguments.
::end-block

::block when="err.detail.fault == 'effect_in_list_template'"
A list template may not call a function with an effect, and `{{ err.detail.name }}` has one. Move the call out of the template.
::end-block

::block when="err.detail.fault == 'template_failed'"
A template default of the list could not be evaluated. Correct the template.
::end-block

::block when="err.detail.fault == 'compose_only'"
`{{ err.detail.name }}` works only while a document is being composed. Remove the call from this surface.
::end-block

::block when="err.detail.fault == 'nested_failed'"
The content `{{ err.detail.name }}` was given could not be composed: {{ err.detail.stage == 'frontmatter' ? "its frontmatter is not valid" : err.detail.stage == 'command_gate' ? "a shell command in it is not pre-approved" : "its composition failed" }}. Correct the content.
::end-block

::block when="err.detail.fault == 'context_required'"
`{{ err.detail.name }}` reads the document's surroundings, and this call has no document to resolve against. Call it from a composed document.
::end-block

::block when="err.detail.fault == 'host_runtime_required'"
`{{ err.detail.name }}` is a host function, and it runs only inside the tool that registered it.{{ err.detail.analysis_incomplete ? " That tool's description of the function is also incomplete." : "" }} Run the document with that tool.
::end-block

::block when="err.detail.fault == 'host_failed'"
`{{ err.detail.name }}` is a host function, and its host refused the call. The host reported: `{{ err.detail.host_error }}`
::end-block

::block when="err.detail.fault == 'internal_defect'"
`{{ err.detail.name }}` stopped on a defect in Darkmatter (`{{ err.detail.defect }}`{{ err.detail.position ? ", argument " + err.detail.position : "" }}), not on anything the document wrote. Report it.
::end-block

::block when="err.detail.reason == 'contract_violation' && err.detail.fault"
No fallback value is used for this call, so the document is rejected.
::end-block

::block when="err.detail.reason == 'arity'"
No signature of `{{ err.detail.name }}` takes {{ err.detail.argument_count }} argument{{ err.detail.argument_count == 1 ? "" : "s" }}. Match one of the declared signatures.
::end-block

::block when="err.detail.reason == 'always_false'"
An argument of `{{ err.detail.name }}` is not a well-formed file reference, so this call is always `false`. Correct the reference, or remove the call if the result is not needed.
::end-block

::block when="err.detail.reason == 'evaluation_failed'"
An expression in the document could not be evaluated, so its text was left as written. Correct the expression's arguments.
::end-block

::block when="err.detail.reason == 'nullable_match' || err.detail.reason == 'uncertain' || err.detail.reason == 'unknown' || err.detail.reason == 'incompatible'"
An argument of `{{ err.detail.name }}` might not bind to its parameter{{ err.detail.reason == 'nullable_match' ? ", because it may be null" : err.detail.reason == 'unknown' ? ", because its type is not known until the document runs" : "" }}. Convert the value explicitly or guard the call.
::end-block

::block when="err.detail.reason == 'invalid_arguments'"
The template calls `{{ err.detail.name }}` with arguments it does not accept. Correct the call in the template.
::end-block

::block when="err.detail.rule == 'arity'"
The `{{ err.detail.action }}` action was given {{ err.detail.count }} argument{{ err.detail.count == 1 ? "" : "s" }}, and it takes {{ err.detail.maximum == 0 ? "none" : err.detail.maximum ? (err.detail.minimum == err.detail.maximum ? "exactly " + err.detail.maximum : err.detail.minimum + " to " + err.detail.maximum) : "at least " + err.detail.minimum }}. Write that many.
::end-block

::block when="err.detail.rule == 'single_string'"
The `{{ err.detail.action }}` action takes one string, and a list is written. Write `{{ err.detail.action }}: "…"`, or use its long form with named parameters.
::end-block

::block when="err.detail.rule == 'break_code'"
`break.code` takes a whole number from 0 to 255, and {{ err.detail.value ? "`" + err.detail.value + "`" : "a " + err.detail.actual_type }} is written. Write the exit code as a plain number.
::end-block

::block when="err.detail.rule == 'break_reason'"
`break.reason` takes text, and `{{ err.detail.value }}` is written. Quote the reason.
::end-block

::block when="err.detail.rule == 'prep_target_empty'"
`prep.target` is empty. Name the document, group, or sequence to run.
::end-block

::block when="err.detail.rule == 'prep_target_type'"
`prep.target` takes a file reference written as a string, and `{{ err.detail.value }}` is written. Quote the path of the document to run.
::end-block

::block when="err.detail.rule == 'edit_file_blank'"
`edit.file` is blank. Name the file to open.
::end-block

::block when="err.detail.rule == 'retry_backoff'"
`{{ err.detail.action }}.backoff` is `{{ err.detail.value }}`, and it takes `fixed` or `exponential` written out. Write one of the two.
::end-block

::block when="err.detail.rule == 'delay_type'"
`{{ err.detail.action }}.delay` takes a duration written as text, and a {{ err.detail.actual_type }} is written. Write a number with its unit, such as `delay: "30s"` or `delay: "2 min"`.
::end-block

::block when="err.detail.rule == 'missing_parameter'"
The `{{ err.detail.action }}` action is missing a required parameter. Add:
::end-block

::block when="err.detail.rule == 'flag_type'"
`{{ err.detail.subject }}` is a true-or-false flag, and a {{ err.detail.actual_type }} is written. Write `true` or `false`.
::end-block

::map err.detail.parameters
- `{{ i }}`
::end-map

::block when="err.detail.accepted"
It accepts: `{{ err.detail.accepted }}`
::end-block

::block when="(err.detail.reason == 'wrong_arity' || err.detail.reason == 'invalid_args') && !err.detail.rule"
The `{{ err.detail.action }}` action{{ err.detail.property ? " at `" + err.detail.property + "`" : "" }} was given {{ err.detail.reason == 'wrong_arity' ? "the wrong number of arguments" : "an argument it cannot use" }}. Correct the action's arguments.
::end-block

::block when="err.detail.reason == 'invalid_glob'"
`{{ err.detail.name }}` was given `{{ err.detail.reference }}`, which is not a valid glob pattern. Correct the pattern; the glob compiler reported: `{{ err.detail.parser_message }}`
::end-block

::block when="err.detail.reason == 'malformed_prefix'"
`{{ err.detail.name }}` was given the glob reference `{{ err.detail.reference }}`, whose prefix is malformed. Correct the part of the pattern before its first wildcard.
::end-block

::block when="err.detail.reason == 'no_positive_pattern'"
Every pattern `{{ err.detail.name }}` was given is a `!` exclusion, so the call selects nothing. Add at least one pattern that names files to include.
::end-block

::map err.detail.arguments
- argument {{ i.position }}{{ i.parameter ? " (`" + i.parameter + "`)" : "" }}{{ i.expected_type ? " expects " + i.expected_type : "" }}{{ i.actual_type ? " but is " + i.actual_type : "" }}{{ i.problem == 'source_excluded' ? "; this function does not accept that type here" : i.problem == 'null_not_admitted' ? "; the parameter does not accept null" : i.problem == 'conversion' ? "; the value does not convert" : "" }}{{ i.signature ? " (in `" + i.signature + "`)" : "" }}
::end-map

::block when="err.detail.signatures"
`{{ err.detail.name }}` declares:

::map err.detail.signatures
- `{{ i }}`
::end-map
::end-block

::block when="err.detail.property"
The call is at `{{ err.detail.property }}`.
::end-block

::block when="err.detail.expression"
The expression is `{{ err.detail.expression }}`.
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
