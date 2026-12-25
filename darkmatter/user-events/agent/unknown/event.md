---
title: '{{ err.detail.reason == "model_catalog_drift" ? "Agent Model List Changed" : err.detail.value ? "Unknown Agent: " + err.detail.value : "Unknown Agent Selection" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(model_catalog_drift, agent_hint_invalid, single_invalid; required) -> what was not recognized, as a token a lifecycle handler can match
        provider: string -> the provider whose model list was read
        count: number(integer) -> how many models differ from the list Claudine knows
        value: string -> the name that is not a known provider
        property: string -> the setting that holds the name
        task: string -> the sequence task that names the provider
        suggestion: string -> the known provider with the nearest name
        real_run: enum(asks_to_choose, fails_non_interactive, fails_before_tasks) -> what a real run does about this finding, reported by a dry run
        consulted: "{ source: string(required), state: enum(not_given, not_set, chosen, at_launch, unusable; required), value: string, why: enum(no_provider, unknown_provider, not_installed, multiple_installed, none_installed), binary: string, see: string }[] -> each place a dry run read for the provider, in order, the value it wrote, why an unusable value selects no provider (with the `binary` a provider that is not installed runs as), and, as `see`, the task key the message explains above, when the task wrote its value there and not in this place"
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/unknown
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: single_invalid
        value: cluade
        property: agent
        suggestion: claude
---

::block when="err.detail.reason == 'model_catalog_drift'"
The models {{ err.detail.provider ? err.detail.provider : "the provider" }} offers no longer match the list Claudine knows: {{ err.detail.count }} differ. A model named in a document may be unavailable, and a new one may be missing from suggestions. Update Claudine to refresh its list.
::end-block

::block when="err.detail.reason != 'model_catalog_drift' && err.detail.property"
`{{ err.detail.value }}`, set by `{{ err.detail.property }}`{{ err.detail.task ? " in " + err.detail.task : "" }}, is not a provider Claudine knows.
::end-block

::block when="err.detail.reason != 'model_catalog_drift' && !err.detail.property"
`{{ err.detail.value }}` is not a provider Claudine knows.
::end-block

::block when="err.detail.suggestion"
Did you mean `{{ err.detail.suggestion }}`?
::end-block

::block when="err.detail.reason != 'model_catalog_drift' && !err.detail.suggestion"
Check the spelling against the provider names Claudine accepts, such as `claude` or `codex`.
::end-block

::block when="err.detail.consulted"
The places read for a provider, in order:
::end-block

::map err.detail.consulted
- {{ i.source }}: {{ i.state == 'not_given' ? "not given" : i.state == 'not_set' ? "not set" : i.state == 'chosen' ? "chosen" : i.state == 'at_launch' ? "decided when the task runs" : i.why == 'no_provider' ? "names no provider" : i.why == 'unknown_provider' ? "not a known provider" : i.why == 'not_installed' ? "not installed, since `" + i.binary + "` is not on PATH" : i.why == 'multiple_installed' ? "more than one listed provider is installed, so a run asks" : i.why == 'none_installed' ? "no listed provider is installed" : "not usable" }}{{ i.value ? " (" + i.value + ")" : "" }}{{ i.see ? ", see `" + i.see + ":` above" : "" }}
::end-map

::block when="err.detail.real_run == 'asks_to_choose'"
An interactive run asks you to choose a provider here.
::end-block

::block when="err.detail.real_run == 'fails_non_interactive'"
A non-interactive run fails here.
::end-block

::block when="err.detail.real_run == 'fails_before_tasks'"
The run fails before any task starts.
::end-block
