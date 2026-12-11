---
title: '{{ err.detail.provider ? "Agent Is Not Installed: " + err.detail.provider : "Agent Is Not Installed" }}'
severity: error
detail-usage:
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_installed, provider_unavailable, composition_provider_not_installed, provider_not_available, single_not_installed, zero_installed_list, binary_missing; required) -> how the missing provider was found, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        line_shown: boolean -> the provider's own message was already shown in its output
        executable: string -> the provider's executable that is not on `PATH`
        url: string -> the provider's installation documentation
        property: string -> the setting that names the provider
        task: string -> the sequence task that needs the provider
        providers: string[] -> the listed providers, none of which is installed
        unrecognized: string[] -> the listed names that are not providers
        real_run: enum(asks_to_choose, fails_non_interactive, fails_before_tasks, fails_at_launch) -> what a real run does about this finding, reported by a dry run
        consulted: "{ source: string(required), state: enum(not_given, not_set, chosen, at_launch, unusable; required), value: string, why: enum(no_provider, unknown_provider, not_installed, multiple_installed, none_installed), binary: string, see: string }[] -> each place a dry run read for the provider, in order, the value it wrote, why an unusable value selects no provider (with the `binary` a provider that is not installed runs as), and, as `see`, the task key the message explains above, when the task wrote its value there and not in this place"
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/not-installed
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: binary_missing
        provider: codex
        executable: codex
        url: https://developers.openai.com/codex/cli
---

::block when="err.detail.reason != 'zero_installed_list' && err.detail.provider && err.detail.executable"
The `{{ err.detail.provider }}` provider is not installed: `{{ err.detail.executable }}` is not on `PATH`. Install it, or choose an installed provider.
::end-block

::block when="err.detail.reason != 'zero_installed_list' && err.detail.provider && !err.detail.executable"
The `{{ err.detail.provider }}` provider is not installed. Install it, or choose an installed provider.
::end-block

::block when="err.detail.reason != 'zero_installed_list' && !err.detail.provider"
The selected provider is not installed. Install it, or choose an installed provider.
::end-block

::block when="err.detail.reason == 'zero_installed_list' && err.detail.property"
None of the providers listed in `{{ err.detail.property }}` is installed. Install one of them, or choose an installed provider.
::end-block

::block when="err.detail.reason == 'zero_installed_list' && !err.detail.property"
None of the listed providers is installed. Install one of them, or choose an installed provider.
::end-block

::map err.detail.providers
- `{{ i }}` is not installed
::end-map

::map err.detail.unrecognized
- `{{ i }}` is not a known provider
::end-map

::block when="err.detail.task"
It is needed by {{ err.detail.task }}.
::end-block

::block when="err.detail.property && err.detail.reason != 'zero_installed_list'"
`{{ err.detail.property }}` names it.
::end-block

::block when="err.detail.url"
Installation instructions: {{ err.detail.url }}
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

::block when="err.detail.real_run == 'fails_at_launch'"
The run fails when it launches the provider.
::end-block

::block when="err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported the problem in its output above.
::end-block

::block when="err.detail.provider_message && !err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
