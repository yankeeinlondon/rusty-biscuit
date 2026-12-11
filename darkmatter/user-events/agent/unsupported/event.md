---
title: Agent Does Not Support This Request
severity: error
detail-usage:
    option: lifecycle
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(unsupported_protocol_version, provider_overlay_unsupported, provider_tail_mismatch, inline_interactive_unsupported; required) -> what the provider cannot honor, as a token a lifecycle handler can match
        provider: string -> the provider that cannot honor the request
        version: string -> the protocol version the provider speaks
        supported: string[] -> the protocol versions Claudine supports
        activation: enum(repo_resources, repo_prompt, mcp) -> what the launch asked the provider to isolate
        selector: string -> the provider's own variable that would have carried the overlay
        option: string -> the forwarded switch that does not fit
        argument: string -> the forwarded argument as written
        failure: enum(missing_value, extra_value, too_few_values, attached_only) -> how the forwarded argument misfits the switch
        provider_command: string -> the provider command the switch belongs to
        setter: string -> the declared parameter that followed the switch instead of a value
        minimum: number(integer) -> the fewest values the switch takes
        count: number(integer) -> how many values were forwarded
        interactive_source: enum(no_interactive_flag, interactive_flag, frontmatter, default) -> what made the session interactive
        interactive_origin:
            - "{ file: string(required), key: string(required), line: number(integer; min(1); required), column: number(integer; min(1); required) }"
            - "{ supplier: string(required) }"
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: agent/unsupported
    origin: caller
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: provider_tail_mismatch
        provider: codex
        option: --sandbox
        argument: --sandbox
        failure: missing_value
---

::block when="err.detail.reason == 'unsupported_protocol_version'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} speaks protocol version `{{ err.detail.version }}`, which this version of Claudine does not support. Update Claudine, or install a provider version that speaks a supported one.
::end-block

::block when="err.detail.reason == 'unsupported_protocol_version' && err.detail.supported"
Supported versions:
::end-block

::map err.detail.supported
- `{{ i }}`
::end-map

::block when="err.detail.reason == 'provider_overlay_unsupported'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} offers no setting of its own that Claudine can use to isolate this run, and Claudine does not replace the provider's home to fake one.
::end-block

::block when="err.detail.activation == 'repo_resources'"
Run it without `--repo`, or choose a provider that supports repository-scoped isolation.
::end-block

::block when="err.detail.activation == 'repo_prompt'"
Run it without repository prompt discovery, or choose a provider that has its own prompt root.
::end-block

::block when="err.detail.activation == 'mcp'"
Run it without `--mcp` and `--use`, or export the servers with `claudine mcp export`.
::end-block

::block when="err.detail.selector"
The provider's `{{ err.detail.selector }}` variable cannot carry it.
::end-block

::block when="err.detail.reason == 'provider_tail_mismatch'"
The forwarded argument `{{ err.detail.argument }}`, supplied on the command line before `--`, does not fit {{ err.detail.provider ? err.detail.provider : "the provider" }}: {{ err.detail.failure == 'missing_value' ? "the switch takes a value, and none was forwarded with it" : err.detail.failure == 'extra_value' ? "the switch takes no value, but one was forwarded with it" : err.detail.failure == 'too_few_values' ? "the switch takes more values than were forwarded" : "the switch takes its value attached to it with an equals sign, not as a separate argument" }}. Pass the provider arguments after `--` to forward them as written.
::end-block

::block when="err.detail.setter"
The `{{ err.detail.setter }}` setter written after the switch is a parameter the document declares, so it stays Claudine's and is never the switch's value. Give the switch a separate provider value.
::end-block

::block when="err.detail.provider_command"
The switch belongs to the provider's `{{ err.detail.provider_command }}` command.
::end-block

::block when="err.detail.minimum"
It takes at least {{ err.detail.minimum }} values; {{ err.detail.count }} were forwarded.
::end-block

::block when="err.detail.reason == 'inline_interactive_unsupported'"
`inline-compose` cannot run {{ err.detail.provider ? err.detail.provider : "the provider" }} interactively: an interactive session of that provider does not return its final message, which `inline-compose` writes into the document.
::end-block

::block when="err.detail.reason == 'inline_interactive_unsupported' && err.detail.interactive_source == 'interactive_flag'"
Run it without `--interactive`, or choose another provider.
::end-block

::block when="err.detail.reason == 'inline_interactive_unsupported' && err.detail.interactive_source != 'interactive_flag'"
Run it non-interactively (`--no-interactive`, or `interactive: false`), or choose another provider.
::end-block

::block when="err.detail.interactive_origin.supplier"
The interactive setting was supplied by {{ err.detail.interactive_origin.supplier }}.
::end-block
