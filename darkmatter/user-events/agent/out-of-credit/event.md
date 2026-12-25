---
title: Agent Credit Exhausted
severity: error
detail-usage:
    reason: lifecycle
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(no_funds, billing_error, payment_required, credit_balance_too_low, cap_billing; required) -> the provider's billing verdict, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        url: string -> where the provider says credit can be added
example:
    code: agent/out-of-credit
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: no_funds
        provider: claude
        provider_message: 'Credit balance is too low'
        url: https://console.anthropic.com/settings/billing
---

{{ err.detail.provider ? err.detail.provider : "The provider" }} reported that the account has no billing credit left. Add credit or fix the account's billing, then run again. Waiting does not help: credit does not return when a usage window resets.

::block when="err.detail.url"
Add credit at {{ err.detail.url }}
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
